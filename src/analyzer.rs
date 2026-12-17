use crate::schema::{
    normalize_rel_path, ArchSpec, BlockSpec, CheckFinding, CheckReport, ObservedDoc, ObservedFile,
    Severity, UnmappedFileMode, ZoneSpec,
};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::collections::{BTreeMap, BTreeSet};

#[path = "analyzer_api.rs"]
mod analyzer_api;
#[path = "analyzer_diff.rs"]
mod analyzer_diff;
#[path = "analyzer_docs.rs"]
mod analyzer_docs;
#[path = "analyzer_graph.rs"]
mod analyzer_graph;
#[path = "analyzer_init.rs"]
mod analyzer_init;
#[path = "analyzer_layout.rs"]
mod analyzer_layout;
#[path = "analyzer_layout_edges.rs"]
mod analyzer_layout_edges;
#[path = "analyzer_lenses.rs"]
mod analyzer_lenses;
#[path = "analyzer_patch.rs"]
mod analyzer_patch;
#[path = "analyzer_path.rs"]
mod analyzer_path;
#[path = "analyzer_query.rs"]
mod analyzer_query;
#[path = "analyzer_resolve.rs"]
mod analyzer_resolve;
#[path = "analyzer_resolve_cs.rs"]
mod analyzer_resolve_cs;
#[path = "analyzer_resolve_py.rs"]
mod analyzer_resolve_py;
#[path = "analyzer_resolve_rs.rs"]
mod analyzer_resolve_rs;
#[path = "analyzer_resolve_ts.rs"]
mod analyzer_resolve_ts;
#[path = "analyzer_rules.rs"]
mod analyzer_rules;
#[path = "analyzer_types.rs"]
mod analyzer_types;

pub use analyzer_api::{
    compute_api_report, compute_block_contracts_bundle, ApiFileContracts, ApiReport,
    ContractsBundle,
};
pub use analyzer_diff::{
    compute_arch_diff, ArchDiffReport, BlockDiffEntry, EdgeDiffEntry, GhostBlock,
};
pub use analyzer_init::generate_initial_arch;
pub use analyzer_layout::compute_ui_model;
pub use analyzer_lenses::{
    compute_flow_report, compute_matrix_report, FlowItem, FlowReport, FlowStepReport,
    MatrixCellReport, MatrixCellStatus, MatrixEntry, MatrixReport,
};
pub use analyzer_patch::{
    apply_block_add, apply_block_update, apply_drift_approve_file, apply_drift_reject_file,
    apply_matrix_set, apply_proposal, BlockAddInput, BlockUpdateInput, MatrixSetInput, PatchResult,
};
pub use analyzer_types::{
    AnalyzerError, ArchitectureAnalysis, BlockEdge, DocFindMatch, EdgeKind, FileEdge, FindMatch,
    FindReport, FocusDoc, FocusFile, FocusReport, ImpactEntry, ImpactReport, InitDiscovery,
    InitDocCandidate, OverviewBlock, OverviewReport, OverviewZone, PathDecision, PathReason,
    TransitiveReduction, UiBlock, UiBlockEdge, UiBlockFile, UiDoc, UiMatrixCheck, UiModel, UiRect,
    UiUnmappedFile, UiZone, UiZoneEdge,
};

struct CompiledRule {
    block_id: String,
    is_exact: bool,
    literal_len: usize,
    glob: globset::Glob,
}

pub struct BlockMatcher {
    rule_blocks: Vec<String>,
    glob_set: GlobSet,
}

impl BlockMatcher {
    pub fn new(spec: &ArchSpec) -> Result<Self, AnalyzerError> {
        let mut rules = Vec::new();
        for block in &spec.blocks {
            for pat in &block.paths {
                let norm = normalize_rel_path(pat);
                let is_exact = !norm.contains('*') && !norm.contains('?') && !norm.contains('[');
                let literal_len = norm
                    .chars()
                    .filter(|c| !matches!(c, '*' | '?' | '[' | ']'))
                    .count();
                let glob = GlobBuilder::new(&norm)
                    .literal_separator(true)
                    .build()
                    .map_err(|e| {
                        AnalyzerError::new(format!(
                            "Ogiltigt globmönster '{norm}' i kloss '{}': {e}",
                            block.id
                        ))
                    })?;
                rules.push(CompiledRule {
                    block_id: block.id.clone(),
                    is_exact,
                    literal_len,
                    glob,
                });
            }
        }
        // Deterministisk specificitetsordning: exakt sökväg > fler bokstavliga tecken > alfabetiskt block_id.
        rules.sort_by(|a, b| {
            b.is_exact
                .cmp(&a.is_exact)
                .then_with(|| b.literal_len.cmp(&a.literal_len))
                .then_with(|| a.block_id.cmp(&b.block_id))
        });
        let mut builder = GlobSetBuilder::new();
        let mut rule_blocks = Vec::with_capacity(rules.len());
        for rule in rules {
            builder.add(rule.glob);
            rule_blocks.push(rule.block_id);
        }
        let glob_set = builder
            .build()
            .map_err(|e| AnalyzerError::new(format!("Kunde inte kompilera GlobSet: {e}")))?;
        Ok(Self {
            rule_blocks,
            glob_set,
        })
    }

    pub fn match_path(&self, rel_path: &str) -> Option<String> {
        let norm = normalize_rel_path(rel_path);
        self.glob_set
            .matches(&norm)
            .into_iter()
            .min()
            .map(|idx| self.rule_blocks[idx].clone())
    }
}

pub fn evaluate_architecture(
    spec: &ArchSpec,
    raw_files: &[ObservedFile],
    strict: bool,
) -> Result<ArchitectureAnalysis, AnalyzerError> {
    evaluate_architecture_with_docs(spec, raw_files, &[], strict)
}

pub fn evaluate_architecture_with_docs(
    spec: &ArchSpec,
    raw_files: &[ObservedFile],
    raw_docs: &[ObservedDoc],
    strict: bool,
) -> Result<ArchitectureAnalysis, AnalyzerError> {
    spec.validate()
        .map_err(|e| AnalyzerError::new(e.to_string()))?;
    let norm_spec = spec.normalized();
    let matcher = BlockMatcher::new(&norm_spec)?;

    let mut files_by_path: BTreeMap<String, ObservedFile> = BTreeMap::new();
    for raw in raw_files {
        let mut f = raw.clone();
        f.path = normalize_rel_path(&f.path);
        f.block_id = matcher.match_path(&f.path);
        f.imports.sort();
        f.imports.dedup();
        f.reexports.sort();
        f.reexports.dedup();
        f.modules.sort();
        f.modules.dedup();
        f.symbols.sort();
        f.symbols.dedup();
        files_by_path.insert(f.path.clone(), f);
    }
    let files: Vec<ObservedFile> = files_by_path.into_values().collect();

    let file_edges = analyzer_resolve::build_file_edges(&norm_spec, &files);
    let file_pairs: Vec<(String, String)> = file_edges
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let cycles = analyzer_graph::find_cycles(&file_pairs);

    let file_map: BTreeMap<&str, &ObservedFile> =
        files.iter().map(|f| (f.path.as_str(), f)).collect();
    let zone_map: BTreeMap<&str, &ZoneSpec> =
        norm_spec.zones.iter().map(|z| (z.id.as_str(), z)).collect();
    let block_map: BTreeMap<&str, &BlockSpec> =
        norm_spec.blocks.iter().map(|b| (b.id.as_str(), b)).collect();

    let block_edges = build_block_edges(&file_edges, &file_map);

    let mut findings: BTreeSet<CheckFinding> = BTreeSet::new();
    check_files(&norm_spec, &files, strict, &mut findings);
    analyzer_rules::check_missing_symbols(&norm_spec, &files, strict, &mut findings);
    analyzer_docs::check_missing_docs(&norm_spec, raw_docs, strict, &mut findings);
    if !norm_spec.rules.allow_cycles {
        for cycle in &cycles {
            let first_path = cycle.first().cloned();
            let first_block = first_path
                .as_deref()
                .and_then(|p| file_map.get(p))
                .and_then(|f| f.block_id.clone());
            findings.insert(CheckFinding {
                severity: Severity::Red,
                rule: "cycle".to_string(),
                message: format!("Cirkelberoende: {}", cycle.join(" -> ")),
                path: first_path,
                block_id: first_block,
            });
        }
    }
    check_edge_rules(
        &norm_spec,
        &file_edges,
        &file_map,
        &zone_map,
        &block_map,
        &mut findings,
    );

    let mut ordered_findings: Vec<CheckFinding> = findings.into_iter().collect();
    ordered_findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.rule.cmp(&b.rule))
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.block_id.cmp(&b.block_id))
            .then_with(|| a.message.cmp(&b.message))
    });

    let red_count = ordered_findings
        .iter()
        .filter(|f| f.severity == Severity::Red)
        .count();
    let yellow_count = ordered_findings
        .iter()
        .filter(|f| f.severity == Severity::Yellow)
        .count();

    let report = CheckReport {
        project: norm_spec.meta.project.clone(),
        strict,
        file_count: files.len(),
        block_count: norm_spec.blocks.len(),
        red_count,
        yellow_count,
        findings: ordered_findings,
    };

    Ok(ArchitectureAnalysis {
        spec: norm_spec,
        files,
        docs: raw_docs.to_vec(),
        file_edges,
        block_edges,
        cycles,
        report,
    })
}

pub fn transitive_reduction(edges: &[(String, String)]) -> TransitiveReduction {
    analyzer_graph::compute_transitive_reduction(edges)
}

pub fn compute_overview(
    analysis: &ArchitectureAnalysis,
    zone_filter: Option<&str>,
) -> Result<OverviewReport, AnalyzerError> {
    analyzer_query::compute_overview(analysis, zone_filter)
}

pub fn find_matches(
    analysis: &ArchitectureAnalysis,
    query: &str,
    zone_filter: Option<&str>,
) -> Result<FindReport, AnalyzerError> {
    analyzer_query::find_matches(analysis, query, zone_filter)
}

pub fn compute_focus(
    analysis: &ArchitectureAnalysis,
    target: &str,
    depth: Option<usize>,
) -> Result<FocusReport, AnalyzerError> {
    analyzer_query::compute_focus(analysis, target, depth)
}

pub fn compute_impact(
    analysis: &ArchitectureAnalysis,
    target: &str,
    depth: Option<usize>,
) -> Result<ImpactReport, AnalyzerError> {
    analyzer_path::compute_impact(analysis, target, depth)
}

pub fn check_path(
    analysis: &ArchitectureAnalysis,
    from_target: &str,
    to_target: &str,
) -> Result<PathDecision, AnalyzerError> {
    analyzer_path::check_path(analysis, from_target, to_target)
}

fn build_block_edges(
    file_edges: &[FileEdge],
    file_map: &BTreeMap<&str, &ObservedFile>,
) -> Vec<BlockEdge> {
    let mut distinct_pairs: BTreeMap<(String, String), BTreeSet<(String, String)>> = BTreeMap::new();
    for edge in file_edges {
        let Some(from_bid) = file_map.get(edge.from.as_str()).and_then(|f| f.block_id.as_ref())
        else {
            continue;
        };
        if let Some(to_bid) = file_map.get(edge.to.as_str()).and_then(|f| f.block_id.as_ref()) {
            if from_bid != to_bid {
                distinct_pairs
                    .entry((from_bid.clone(), to_bid.clone()))
                    .or_default()
                    .insert((edge.from.clone(), edge.to.clone()));
            }
        }
        for mid in &edge.via_reexport {
            if let Some(mid_bid) = file_map.get(mid.as_str()).and_then(|f| f.block_id.as_ref()) {
                if from_bid != mid_bid {
                    distinct_pairs
                        .entry((from_bid.clone(), mid_bid.clone()))
                        .or_default()
                        .insert((edge.from.clone(), mid.clone()));
                }
            }
        }
    }

    let raw_pairs: Vec<(String, String)> = distinct_pairs.keys().cloned().collect();
    let tr = analyzer_graph::compute_transitive_reduction(&raw_pairs);
    let redundant_set: BTreeSet<(String, String)> = tr.redundant_edges.into_iter().collect();

    distinct_pairs
        .into_iter()
        .map(|((from, to), file_pairs)| {
            let redundant = redundant_set.contains(&(from.clone(), to.clone()));
            BlockEdge {
                from,
                to,
                redundant,
                file_edge_count: file_pairs.len(),
            }
        })
        .collect()
}

fn check_files(
    spec: &ArchSpec,
    files: &[ObservedFile],
    strict: bool,
    findings: &mut BTreeSet<CheckFinding>,
) {
    let max_lines = spec.rules.max_file_lines;
    let rejected_set: BTreeSet<&str> = spec
        .rules
        .rejected_paths
        .iter()
        .map(String::as_str)
        .collect();
    for f in files {
        if let Some(err) = &f.parse_error {
            findings.insert(CheckFinding {
                severity: Severity::Red,
                rule: "parse_error".to_string(),
                message: format!("Kunde inte parsa AST: {err}"),
                path: Some(f.path.clone()),
                block_id: f.block_id.clone(),
            });
        }

        if f.lines > max_lines {
            findings.insert(CheckFinding {
                severity: Severity::Red,
                rule: "file_lines_limit".to_string(),
                message: format!("{}/{} rader (över taket)", f.lines, max_lines),
                path: Some(f.path.clone()),
                block_id: f.block_id.clone(),
            });
        } else if f.lines.saturating_mul(10) >= max_lines.saturating_mul(9) {
            findings.insert(CheckFinding {
                severity: Severity::Yellow,
                rule: "file_lines_warn".to_string(),
                message: format!("{}/{} rader (närmar sig taket)", f.lines, max_lines),
                path: Some(f.path.clone()),
                block_id: f.block_id.clone(),
            });
        }

        if f.block_id.is_none() {
            if rejected_set.contains(f.path.as_str()) {
                findings.insert(CheckFinding {
                    severity: Severity::Red,
                    rule: "rejected_drift".to_string(),
                    message: format!(
                        "Avslagen drift-fil finns kvar på disk: {} (ta bort filen eller godkänn till en kloss)",
                        f.path
                    ),
                    path: Some(f.path.clone()),
                    block_id: None,
                });
                continue;
            }
            match spec.rules.unmapped_file_mode {
                UnmappedFileMode::Ignore => {}
                UnmappedFileMode::Error => {
                    findings.insert(CheckFinding {
                        severity: Severity::Red,
                        rule: "unmapped_file".to_string(),
                        message: "Fil saknar byggkloss i arch.json".to_string(),
                        path: Some(f.path.clone()),
                        block_id: None,
                    });
                }
                UnmappedFileMode::WarnQuarantine => {
                    findings.insert(CheckFinding {
                        severity: if strict {
                            Severity::Red
                        } else {
                            Severity::Yellow
                        },
                        rule: "unmapped_file".to_string(),
                        message: "Okänd fil utanför byggklossarna (drift-inkorg)".to_string(),
                        path: Some(f.path.clone()),
                        block_id: None,
                    });
                }
            }
        }
    }
}

fn check_edge_rules(
    spec: &ArchSpec,
    file_edges: &[FileEdge],
    file_map: &BTreeMap<&str, &ObservedFile>,
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    block_map: &BTreeMap<&str, &BlockSpec>,
    findings: &mut BTreeSet<CheckFinding>,
) {
    for edge in file_edges {
        let Some(to_file) = file_map.get(edge.to.as_str()) else {
            continue;
        };
        let Some(to_bid) = to_file.block_id.as_deref() else {
            continue;
        };
        let Some(to_block) = block_map.get(to_bid) else {
            continue;
        };
        let from_bid = file_map
            .get(edge.from.as_str())
            .and_then(|f| f.block_id.as_deref());
        let via_suffix = if edge.via_reexport.is_empty() {
            String::new()
        } else {
            format!(" (via {})", edge.via_reexport.join(" -> "))
        };

        if let Some(fb_id) = from_bid {
            if fb_id == to_bid {
                continue;
            }
            if let Some(from_block) = block_map.get(fb_id) {
                if let Some(v) = analyzer_rules::check_zone_dep(zone_map, from_block, to_block) {
                    findings.insert(CheckFinding {
                        severity: Severity::Red,
                        rule: v.rule.to_string(),
                        message: format!(
                            "{}[{}] -> {}[{}] ej tillåten ({} -> {}){}",
                            from_block.id,
                            from_block.zone,
                            to_block.id,
                            to_block.zone,
                            edge.from,
                            edge.to,
                            via_suffix
                        ),
                        path: Some(edge.from.clone()),
                        block_id: Some(from_block.id.clone()),
                    });
                }

                for v in analyzer_rules::check_forbid_tag_deps(spec, from_block, to_block) {
                    findings.insert(CheckFinding {
                        severity: Severity::Red,
                        rule: v.rule.to_string(),
                        message: format!(
                            "{} -> {} förbjuden: {} ({} -> {}){}",
                            from_block.id,
                            to_block.id,
                            v.detail,
                            edge.from,
                            edge.to,
                            via_suffix
                        ),
                        path: Some(edge.from.clone()),
                        block_id: Some(from_block.id.clone()),
                    });
                }
            }
        }

        // Fasadkontroll: första hoppet som går in i `to_block` måste vara klossens deklarerade `facade`.
        let entry_in_to_block = analyzer_rules::entry_file_in_block(
            &edge.via_reexport,
            &edge.to,
            file_map,
            to_bid,
        );

        if let Some(v) = analyzer_rules::check_facade_bypass(from_bid, to_block, entry_in_to_block)
        {
            findings.insert(CheckFinding {
                severity: Severity::Red,
                rule: v.rule.to_string(),
                message: format!(
                    "{} kringgår fasaden i '{}': {}{}",
                    edge.from, to_block.id, v.detail, via_suffix
                ),
                path: Some(edge.from.clone()),
                block_id: from_bid.map(str::to_string),
            });
        }
    }
}
