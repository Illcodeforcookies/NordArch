use crate::schema::{
    normalize_rel_path, ArchSpec, BlockSpec, CheckFinding, CheckReport, Lang, MissionSpec,
    ObservedDoc, ObservedFile, ObservedSnapshot, ObservedTestFile, PerfReport,
    PortfolioProjectCard, Severity, UnmappedFileMode, ZoneSpec,
};
use std::collections::{BTreeMap, BTreeSet};

#[path = "analyzer_api.rs"]
mod analyzer_api;
#[path = "analyzer_brief.rs"]
mod analyzer_brief;
#[path = "analyzer_cleanup.rs"]
mod analyzer_cleanup;
#[path = "analyzer_cycle_cut.rs"]
mod analyzer_cycle_cut;
#[path = "analyzer_dataflow.rs"]
mod analyzer_dataflow;
#[path = "analyzer_diff.rs"]
mod analyzer_diff;
#[path = "analyzer_doc_health.rs"]
mod analyzer_doc_health;
#[path = "analyzer_docs.rs"]
mod analyzer_docs;
#[path = "analyzer_dupes.rs"]
mod analyzer_dupes;
#[path = "analyzer_edge_why.rs"]
mod analyzer_edge_why;
#[path = "analyzer_graph.rs"]
mod analyzer_graph;
#[path = "analyzer_guard.rs"]
mod analyzer_guard;
#[path = "analyzer_guard_hook.rs"]
mod analyzer_guard_hook;
#[path = "analyzer_guard_rules.rs"]
mod analyzer_guard_rules;
#[path = "analyzer_guard_strip.rs"]
mod analyzer_guard_strip;
#[path = "analyzer_guard_strip_ctx.rs"]
mod analyzer_guard_strip_ctx;
#[path = "analyzer_guard_strip_misc.rs"]
mod analyzer_guard_strip_misc;
#[path = "analyzer_heat.rs"]
mod analyzer_heat;
#[path = "analyzer_hotspots.rs"]
mod analyzer_hotspots;
#[path = "analyzer_init.rs"]
mod analyzer_init;
#[path = "analyzer_init_blocks.rs"]
mod analyzer_init_blocks;
#[path = "analyzer_layout.rs"]
mod analyzer_layout;
#[path = "analyzer_layout_edges.rs"]
mod analyzer_layout_edges;
#[path = "analyzer_lenses.rs"]
mod analyzer_lenses;
#[path = "analyzer_matcher.rs"]
mod analyzer_matcher;
#[path = "analyzer_mission.rs"]
mod analyzer_mission;
#[path = "analyzer_patch.rs"]
mod analyzer_patch;
#[path = "analyzer_patch_rules.rs"]
mod analyzer_patch_rules;
#[path = "analyzer_path.rs"]
mod analyzer_path;
#[path = "analyzer_portfolio.rs"]
mod analyzer_portfolio;
#[path = "analyzer_query.rs"]
mod analyzer_query;
#[path = "analyzer_refs.rs"]
mod analyzer_refs;
#[path = "analyzer_remediate.rs"]
mod analyzer_remediate;
#[path = "analyzer_resolve.rs"]
mod analyzer_resolve;
#[path = "analyzer_resolve_cs.rs"]
mod analyzer_resolve_cs;
#[path = "analyzer_resolve_py.rs"]
mod analyzer_resolve_py;
#[path = "analyzer_resolve_rs.rs"]
mod analyzer_resolve_rs;
#[path = "analyzer_resolve_sql.rs"]
mod analyzer_resolve_sql;
#[path = "analyzer_resolve_ts.rs"]
mod analyzer_resolve_ts;
#[path = "analyzer_review.rs"]
mod analyzer_review;
#[path = "analyzer_rules.rs"]
mod analyzer_rules;
#[path = "analyzer_setup.rs"]
mod analyzer_setup;
#[path = "analyzer_split.rs"]
mod analyzer_split;
#[path = "analyzer_state.rs"]
mod analyzer_state;
#[path = "analyzer_svg.rs"]
mod analyzer_svg;
#[path = "analyzer_task.rs"]
mod analyzer_task;
#[path = "analyzer_tests_map.rs"]
mod analyzer_tests_map;
#[path = "analyzer_tips.rs"]
mod analyzer_tips;
#[path = "analyzer_trend.rs"]
mod analyzer_trend;
#[path = "analyzer_types.rs"]
mod analyzer_types;
#[path = "analyzer_whatif.rs"]
mod analyzer_whatif;

pub use analyzer_api::{
    compute_api_report, compute_block_contracts_bundle, ApiFileContracts, ApiReport,
    ContractsBundle,
};
pub use analyzer_brief::{
    attach_brief_learnings, compute_brief_report, BriefMatrixItem, BriefNeighborContracts,
    BriefReport,
};
pub use analyzer_cleanup::{
    compute_cleanup_report, CleanupReport, DeprecatedBlockStatus, UnusedFileCandidate,
    UnusedSymbolCandidate,
};
pub use analyzer_cycle_cut::{compute_cycle_cuts, cycle_cuts_for_block};
pub use analyzer_dataflow::{AxamlBindingCheck, DataflowReport, TableAccessEntry};
pub use analyzer_doc_health::{
    check_doc_health, default_learning_doc_path, parse_learning_bullets,
};
pub use analyzer_dupes::{
    compute_dupes_from_files, compute_dupes_report, qualified_fn_name, DupeFnRef, DupeMatchKind,
    DupePair, DupesOptions, DupesReport, DEFAULT_DUPE_LIMIT, DEFAULT_DUPE_STRICT_THRESHOLD_PCT,
    DEFAULT_DUPE_THRESHOLD_PCT,
};
pub use analyzer_edge_why::{compute_edge_detail, EdgeDetailReport, EdgeFileLink, EdgeSymbolHit};
pub use analyzer_guard::{
    evaluate_guard_batch_deltas, evaluate_guard_file_delta, CanonicalCompiledRules, GuardReport,
    GuardViolation,
};
pub use analyzer_guard_rules::{BriefCanonicalBlock, CanonicalRatchetEntry};
pub use analyzer_guard_hook::{
    format_antigravity_hook_response, parse_hook_stdin_json, reconstruct_edited_source,
    HookEditOp, HookProtocol, ParsedHookRequest,
};
pub use analyzer_guard_strip::{detect_guard_language, sanitize_source};
pub use analyzer_heat::{
    compute_heat_report, BlockHeatEntry, GitCommitTouch, GitFileTouch, HeatReport,
    HiddenCouplingEntry, HotFileEntry, DEFAULT_HEAT_DAYS, DEFAULT_MIN_SHARED_COMMITS,
    MAX_HEAT_COMMITS,
};
pub use analyzer_hotspots::{
    compute_hotspots_report, HotspotBlockEntry, HotspotScoringMode, HotspotsReport, RiskLevel,
    DEFAULT_HOTSPOTS_LIMIT,
};
pub use analyzer_tests_map::compute_block_tests;
pub use analyzer_diff::{
    compute_arch_diff, ArchDiffReport, BlockDiffEntry, EdgeDiffEntry, GhostBlock,
};
pub use analyzer_init::generate_initial_arch;
pub use analyzer_layout::compute_ui_model;
pub use analyzer_layout_edges::{attach_block_learnings, attach_block_tests, attach_solutions};
pub use analyzer_matcher::{BlockMatcher, ExcludeMatcher};
pub use analyzer_mission::MissionCheckReport;
pub use analyzer_query::attach_focus_tests;
pub use analyzer_remediate::{RemediationPlanReport, RemediationStep};
pub use analyzer_task::{TaskBlockHit, TaskContextReport};
pub use analyzer_setup::{
    plan_project_setup, plan_project_setup_with_hooks, SetupExistingState, SetupFileAction,
    SetupPlan, SetupStepStatus,
};
pub use analyzer_state::{
    compute_state_report, StateBlockSummary, StateFindingEntry, StateKindFilter, StateReport,
    DEFAULT_STATE_LIMIT,
};
pub use analyzer_svg::render_ui_model_svg;
pub use analyzer_trend::{
    build_trend_report, trend_point_from_analysis, TrendPoint, TrendReport,
};
pub use analyzer_lenses::{
    compute_flow_report, compute_matrix_report, FlowItem, FlowReport, FlowStepReport,
    MatrixCellReport, MatrixCellStatus, MatrixEntry, MatrixReport,
};
pub use analyzer_split::{SplitGroup, SplitReport};
pub use analyzer_whatif::{WhatIfOp, WhatIfReport};
pub use analyzer_patch::{
    apply_block_add, apply_block_update, apply_drift_approve_file, apply_drift_reject_file,
    apply_proposal, BlockAddInput, BlockUpdateInput,
};
pub use analyzer_patch_rules::{
    apply_allow_duplicate, apply_allow_duplicate_pair_toggle, apply_allow_unused_toggle,
    apply_exclude_path_toggle, apply_ignored_cycle_toggle, apply_matrix_set, MatrixSetInput,
    PatchResult,
};
pub use analyzer_refs::{
    compute_refs_report, ContractUsage, ContractUsageStatus, RefKind, RefsReport, SymbolDefinition,
    SymbolReference,
};
pub use analyzer_review::{
    compute_review_report, ContractChangeEntry, ContractChangeImpact, ContractChangeKind,
    ReviewBlockTests, ReviewReport, ReviewVerdict,
};
pub use analyzer_types::{
    AnalyzerError, ArchitectureAnalysis, BlockEdge, BlockTestLink, CanonicalFindMatch,
    CycleCutAdvice, CycleCutCandidate, DocFindMatch, EdgeKind, FileEdge, FindMatch, FindReport,
    FocusDoc, FocusFile, FocusReport, ImpactEntry, ImpactReport, InitDiscovery, InitDocCandidate,
    OverviewBlock, OverviewReport, OverviewZone, PathDecision, PathReason, TestMatchKind,
    TransitiveReduction, UiBlock, UiBlockEdge, UiBlockFile, UiDoc, UiMatrixCheck, UiModel, UiRect,
    UiSolution, UiSolutionProject, UiUnmappedFile, UiZone, UiZoneEdge,
};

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
    evaluate_architecture_full(spec, raw_files, raw_docs, &[], strict)
}

pub fn evaluate_architecture_full(
    spec: &ArchSpec,
    raw_files: &[ObservedFile],
    raw_docs: &[ObservedDoc],
    unindexed_docs: &[String],
    strict: bool,
) -> Result<ArchitectureAnalysis, AnalyzerError> {
    spec.validate()
        .map_err(|e| AnalyzerError::new(e.to_string()))?;
    let norm_spec = spec.normalized();
    let matcher = BlockMatcher::new(&norm_spec)?;
    let exclude = ExcludeMatcher::new(&norm_spec)?;

    let mut files_by_path: BTreeMap<String, ObservedFile> = BTreeMap::new();
    for raw in raw_files {
        let norm_path = normalize_rel_path(&raw.path);
        if exclude.is_excluded(&norm_path) {
            continue;
        }
        let mut f = raw.clone();
        f.path = norm_path;
        f.block_id = matcher.match_path(&f.path);
        f.imports.sort();
        f.imports.dedup();
        f.reexports.sort();
        f.reexports.dedup();
        f.modules.sort();
        f.modules.dedup();
        f.symbols.sort();
        f.symbols.dedup();
        f.functions.sort();
        f.functions.dedup();
        f.refs.sort();
        f.refs.dedup();
        f.state_signals.sort();
        f.state_signals.dedup();
        // Behåll multipla träffar på samma rad (ingen .dedup()).
        f.canonical_hits.sort();
        files_by_path.insert(f.path.clone(), f);
    }
    let files: Vec<ObservedFile> = files_by_path.into_values().collect();

    let file_edges = analyzer_resolve::build_file_edges(&norm_spec, &files);
    let file_pairs: Vec<(String, String)> = file_edges
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let mut cycles = analyzer_graph::find_cycles(&file_pairs);
    if !norm_spec.rules.ignored_cycles.is_empty() {
        let ignored: BTreeSet<&str> = norm_spec
            .rules
            .ignored_cycles
            .iter()
            .map(String::as_str)
            .collect();
        cycles.retain(|c| !ignored.contains(c.join(" -> ").as_str()));
    }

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
    analyzer_doc_health::check_doc_health(&norm_spec, &files, raw_docs, unindexed_docs, &mut findings);
    analyzer_tips::check_possible_duplicates(&norm_spec, &files, &mut findings);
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
    analyzer_rules::check_edge_rules(
        &norm_spec,
        &file_edges,
        &file_map,
        &zone_map,
        &block_map,
        &mut findings,
    );
    analyzer_rules::check_sql_rules(&norm_spec, &files, &block_map, &mut findings);
    analyzer_rules::check_pure_state_rules(&norm_spec, &files, &block_map, strict, &mut findings);
    analyzer_guard_rules::check_canonical_blocks(&norm_spec, &files, strict, &mut findings);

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

pub fn transitive_reduction(edges: &[(String, String)]) -> TransitiveReduction { analyzer_graph::compute_transitive_reduction(edges) }
pub fn compute_overview(analysis: &ArchitectureAnalysis, zone_filter: Option<&str>) -> Result<OverviewReport, AnalyzerError> { analyzer_query::compute_overview(analysis, zone_filter) }
pub fn find_matches(analysis: &ArchitectureAnalysis, query: &str, zone_filter: Option<&str>) -> Result<FindReport, AnalyzerError> { analyzer_query::find_matches(analysis, query, zone_filter) }
pub fn compute_focus(analysis: &ArchitectureAnalysis, target: &str, depth: Option<usize>) -> Result<FocusReport, AnalyzerError> { analyzer_query::compute_focus(analysis, target, depth) }
pub fn compute_impact(analysis: &ArchitectureAnalysis, target: &str, depth: Option<usize>) -> Result<ImpactReport, AnalyzerError> { analyzer_path::compute_impact(analysis, target, depth) }
pub fn check_path(analysis: &ArchitectureAnalysis, from_target: &str, to_target: &str) -> Result<PathDecision, AnalyzerError> { analyzer_path::check_path(analysis, from_target, to_target) }
pub fn evaluate_mission_check(mission: &MissionSpec, analysis: &ArchitectureAnalysis, changed_files: &[String], review: Option<&ReviewReport>) -> MissionCheckReport { analyzer_mission::evaluate_mission_check(mission, analysis, changed_files, review) }
pub fn compute_task_context(analysis: &ArchitectureAnalysis, test_files: &[ObservedTestFile], learnings: &BTreeMap<String, Vec<String>>, query: &str, max_blocks: usize) -> TaskContextReport { analyzer_task::compute_task_context(analysis, test_files, learnings, query, max_blocks) }
pub fn compute_remediation_plan(analysis: &ArchitectureAnalysis, max_steps: usize) -> RemediationPlanReport { analyzer_remediate::compute_remediation_plan(analysis, max_steps) }
pub fn compute_remediation_plan_lang(analysis: &ArchitectureAnalysis, max_steps: usize, lang: Lang) -> RemediationPlanReport { analyzer_remediate::compute_remediation_plan_lang(analysis, max_steps, lang) }
pub fn compute_block_split(analysis: &ArchitectureAnalysis, block_id: &str, target_groups: usize) -> Result<SplitReport, AnalyzerError> { analyzer_split::compute_block_split(analysis, block_id, target_groups) }
pub fn compute_dataflow_report(analysis: &ArchitectureAnalysis) -> DataflowReport { analyzer_dataflow::compute_dataflow_report(analysis) }
pub fn attach_flow_perf(report: &mut FlowReport, perf: &PerfReport) { analyzer_lenses::attach_flow_perf(report, perf); }

pub fn build_portfolio_project_card(
    name: &str,
    root: &str,
    is_current: bool,
    spec: &ArchSpec,
    snapshot: Option<&ObservedSnapshot>,
    pending_proposals: usize,
    active_mission: Option<String>,
) -> PortfolioProjectCard {
    let eval = snapshot.map(|snap| {
        evaluate_architecture_full(spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
    });
    let eval_ref = eval.as_ref().map(|res| res.as_ref());
    analyzer_portfolio::build_portfolio_project_card_from_analysis(
        name, root, is_current, spec, eval_ref, pending_proposals, active_mission,
    )
}

pub fn simulate_whatif(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    op: &WhatIfOp,
) -> Result<WhatIfReport, AnalyzerError> {
    simulate_whatif_lang(analysis, test_files, op, Lang::En)
}

pub fn simulate_whatif_lang(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    op: &WhatIfOp,
    lang: Lang,
) -> Result<WhatIfReport, AnalyzerError> {
    analyzer_whatif::simulate_whatif_with(analysis, test_files, op, lang, evaluate_architecture_full)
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
