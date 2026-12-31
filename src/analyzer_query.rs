use super::analyzer_graph::build_adjacency;
use super::analyzer_resolve::reexport_exported_name;
use super::analyzer_types::{
    score_text, AnalyzerError, ArchitectureAnalysis, FindMatch, FindReport, FocusFile, FocusReport,
    OverviewBlock, OverviewReport, OverviewZone,
};
use crate::schema::{normalize_rel_path, ObservedTestFile, Severity};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone)]
pub(super) struct ResolvedTarget {
    pub(super) display: String,
    pub(super) block_id: Option<String>,
    pub(super) file_path: Option<String>,
}

pub(super) fn compute_overview(
    analysis: &ArchitectureAnalysis,
    zone_filter: Option<&str>,
) -> Result<OverviewReport, AnalyzerError> {
    if let Some(zf) = zone_filter {
        if !analysis.spec.zones.iter().any(|z| z.id == zf) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zf}'.")));
        }
    }

    let mut files_per_block: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut unmapped_files = Vec::new();
    for f in &analysis.files {
        if let Some(bid) = f.block_id.as_deref() {
            let entry = files_per_block.entry(bid).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += f.lines;
        } else {
            unmapped_files.push(f.path.clone());
        }
    }
    unmapped_files.sort();

    let mut block_counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for finding in &analysis.report.findings {
        if let Some(bid) = finding.block_id.as_deref() {
            let entry = block_counts.entry(bid).or_insert((0, 0));
            match finding.severity {
                Severity::Red => entry.0 += 1,
                Severity::Yellow => entry.1 += 1,
                Severity::Info => {}
            }
        }
    }

    let mut zones = Vec::new();
    for zone in &analysis.spec.zones {
        if let Some(zf) = zone_filter {
            if zone.id != zf {
                continue;
            }
        }
        let mut blocks = Vec::new();
        for block in &analysis.spec.blocks {
            if block.zone != zone.id {
                continue;
            }
            let (file_count, total_lines) = files_per_block
                .get(block.id.as_str())
                .copied()
                .unwrap_or((0, 0));
            let (red_count, yellow_count) = block_counts
                .get(block.id.as_str())
                .copied()
                .unwrap_or((0, 0));
            blocks.push(OverviewBlock {
                id: block.id.clone(),
                status: block.status,
                tags: block.tags.clone(),
                file_count,
                total_lines,
                red_count,
                yellow_count,
                summary: block.summary.clone(),
            });
        }
        zones.push(OverviewZone {
            id: zone.id.clone(),
            name: zone.name.clone(),
            layer: zone.layer,
            display: zone.display.clone(),
            allowed_deps: zone.allowed_deps.clone(),
            blocks,
        });
    }

    Ok(OverviewReport {
        project: analysis.spec.meta.project.clone(),
        file_count: analysis.report.file_count,
        block_count: analysis.report.block_count,
        red_count: analysis.report.red_count,
        yellow_count: analysis.report.yellow_count,
        unmapped_files,
        zones,
    })
}

pub(super) fn find_matches(
    analysis: &ArchitectureAnalysis,
    query: &str,
    zone_filter: Option<&str>,
) -> Result<FindReport, AnalyzerError> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Err(AnalyzerError::new(
            "Sökordet till `find` får inte vara tomt.",
        ));
    }
    if let Some(zf) = zone_filter {
        if !analysis.spec.zones.iter().any(|z| z.id == zf) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zf}'.")));
        }
    }

    let mut matches: Vec<FindMatch> = Vec::new();
    for block in &analysis.spec.blocks {
        if let Some(zf) = zone_filter {
            if block.zone != zf {
                continue;
            }
        }
        let mut best_score = 0u8;
        best_score = best_score.max(score_text(&block.id, &needle, 100, 85, 70));
        best_score = best_score.max(score_text(&block.summary, &needle, 65, 60, 50));
        for tag in &block.tags {
            best_score = best_score.max(score_text(tag, &needle, 75, 65, 55));
        }

        let mut hit_symbols: BTreeSet<String> = BTreeSet::new();
        for sym in &block.symbols {
            let sc = score_text(sym, &needle, 95, 80, 68);
            if sc > 0 {
                best_score = best_score.max(sc);
                hit_symbols.insert(sym.clone());
            }
        }

        let mut hit_files: BTreeSet<String> = BTreeSet::new();
        for file in analysis
            .files
            .iter()
            .filter(|f| f.block_id.as_deref() == Some(block.id.as_str()))
        {
            let f_sc = score_text(&file.path, &needle, 85, 75, 60);
            if f_sc > 0 {
                best_score = best_score.max(f_sc);
                hit_files.insert(file.path.clone());
            }
            for sym in &file.symbols {
                let s_sc = score_text(sym, &needle, 95, 80, 68);
                if s_sc > 0 {
                    best_score = best_score.max(s_sc);
                    hit_symbols.insert(sym.clone());
                    hit_files.insert(file.path.clone());
                }
            }
            for reexp in &file.reexports {
                if let Some(exp_name) = reexport_exported_name(reexp) {
                    let s_sc = score_text(exp_name, &needle, 90, 76, 64);
                    if s_sc > 0 {
                        best_score = best_score.max(s_sc);
                        hit_symbols.insert(exp_name.to_string());
                        hit_files.insert(file.path.clone());
                    }
                }
            }
        }

        if best_score > 0 {
            if hit_files.is_empty() {
                for file in analysis
                    .files
                    .iter()
                    .filter(|f| f.block_id.as_deref() == Some(block.id.as_str()))
                {
                    hit_files.insert(file.path.clone());
                }
            }
            matches.push(FindMatch {
                block_id: Some(block.id.clone()),
                zone_id: Some(block.zone.clone()),
                summary: Some(block.summary.clone()),
                files: hit_files.into_iter().collect(),
                symbols: hit_symbols.into_iter().collect(),
                score: best_score,
            });
        }
    }

    if zone_filter.is_none() {
        for file in analysis.files.iter().filter(|f| f.block_id.is_none()) {
            let mut best = score_text(&file.path, &needle, 80, 70, 55);
            let mut hit_syms = BTreeSet::new();
            for sym in &file.symbols {
                let sc = score_text(sym, &needle, 90, 75, 62);
                if sc > 0 {
                    best = best.max(sc);
                    hit_syms.insert(sym.clone());
                }
            }
            for reexp in &file.reexports {
                if let Some(exp_name) = reexport_exported_name(reexp) {
                    let sc = score_text(exp_name, &needle, 88, 74, 60);
                    if sc > 0 {
                        best = best.max(sc);
                        hit_syms.insert(exp_name.to_string());
                    }
                }
            }
            if best > 0 {
                matches.push(FindMatch {
                    block_id: None,
                    zone_id: None,
                    summary: None,
                    files: vec![file.path.clone()],
                    symbols: hit_syms.into_iter().collect(),
                    score: best,
                });
            }
        }
    }

    matches.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.block_id.cmp(&b.block_id))
            .then_with(|| a.files.cmp(&b.files))
    });

    let doc_matches = super::analyzer_docs::find_doc_matches(analysis, &needle, zone_filter);
    let canonical_matches =
        super::analyzer_guard_rules::find_canonical_matches(analysis, &needle, zone_filter);

    Ok(FindReport {
        query: query.trim().to_string(),
        zone_filter: zone_filter.map(str::to_string),
        matches,
        doc_matches,
        canonical_matches,
    })
}

pub(super) fn compute_focus(
    analysis: &ArchitectureAnalysis,
    target: &str,
    depth: Option<usize>,
) -> Result<FocusReport, AnalyzerError> {
    let resolved = resolve_target(analysis, target)?;
    let block_id = resolved.block_id.ok_or_else(|| {
        AnalyzerError::new(format!(
            "Filen '{}' tillhör ingen byggkloss i arch.json.",
            resolved.display
        ))
    })?;
    let block = analysis
        .spec
        .blocks
        .iter()
        .find(|b| b.id == block_id)
        .ok_or_else(|| AnalyzerError::new(format!("Okänd byggkloss: '{block_id}'.")))?;
    let zone = analysis
        .spec
        .zones
        .iter()
        .find(|z| z.id == block.zone)
        .ok_or_else(|| AnalyzerError::new(format!("Okänd zon: '{}'.", block.zone)))?;

    let hops = depth.unwrap_or(1).max(1);
    let block_pairs: Vec<(String, String)> = analysis
        .block_edges
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let fwd = build_adjacency(&block_pairs);
    let rev_pairs: Vec<(String, String)> = analysis
        .block_edges
        .iter()
        .map(|e| (e.to.clone(), e.from.clone()))
        .collect();
    let rev = build_adjacency(&rev_pairs);

    let callers: Vec<String> = bfs_within(&rev, &block.id, Some(hops))
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let dependencies: Vec<String> = bfs_within(&fwd, &block.id, Some(hops))
        .into_iter()
        .map(|(id, _)| id)
        .collect();

    let mut files = Vec::new();
    let mut symbols: BTreeSet<String> = block.symbols.iter().cloned().collect();
    for f in analysis
        .files
        .iter()
        .filter(|f| f.block_id.as_deref() == Some(block.id.as_str()))
    {
        files.push(FocusFile {
            path: f.path.clone(),
            lines: f.lines,
            max_lines: analysis.spec.rules.max_file_lines,
        });
        for s in &f.symbols {
            symbols.insert(s.clone());
        }
        for r in &f.reexports {
            if let Some(name) = reexport_exported_name(r) {
                symbols.insert(name.to_string());
            }
        }
    }

    let mut flows = Vec::new();
    for flow in &analysis.spec.flows {
        if flow.steps.iter().any(|s| s.block == block.id) {
            flows.push(flow.id.clone());
        }
    }
    flows.sort();

    let mut matrix_checks = Vec::new();
    for m in &analysis.spec.matrices {
        for (key, cell) in &m.cells {
            if cell.owner == block.id {
                matrix_checks.push(format!("{}[{}]: {}", m.id, key, cell.expect));
            }
        }
    }

    let block_file_paths: BTreeSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
    let findings = analysis
        .report
        .findings
        .iter()
        .filter(|f| {
            f.block_id.as_deref() == Some(block.id.as_str())
                || f.path
                    .as_deref()
                    .is_some_and(|fp| block_file_paths.contains(fp))
                || (f.rule == "cycle"
                    && block_file_paths
                        .iter()
                        .any(|fp| f.message.contains(fp)))
                || resolved
                    .file_path
                    .as_deref()
                    .is_some_and(|fp| f.path.as_deref() == Some(fp))
        })
        .cloned()
        .collect();

    let docs = super::analyzer_docs::collect_focus_docs(analysis, &block.id);

    Ok(FocusReport {
        target: target.trim().to_string(),
        target_file: resolved.file_path,
        depth: hops,
        block_id: block.id.clone(),
        zone_id: zone.id.clone(),
        layer: zone.layer,
        status: block.status,
        tags: block.tags.clone(),
        facade: block.facade.clone(),
        summary: block.summary.clone(),
        files,
        callers,
        dependencies,
        symbols: symbols.into_iter().collect(),
        flows,
        matrix_checks,
        docs,
        tests: Vec::new(),
        findings,
    })
}

pub fn attach_focus_tests(
    report: &mut FocusReport,
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
) {
    let by_block = super::analyzer_tests_map::compute_block_tests(analysis, test_files);
    if let Some(links) = by_block.get(&report.block_id) {
        report.tests = links.clone();
    }
}

pub(super) fn resolve_target(
    analysis: &ArchitectureAnalysis,
    raw_target: &str,
) -> Result<ResolvedTarget, AnalyzerError> {
    let trimmed = raw_target.trim();
    if trimmed.is_empty() {
        return Err(AnalyzerError::new("Målet får inte vara tomt."));
    }
    if let Some(block) = analysis.spec.blocks.iter().find(|b| b.id == trimmed) {
        return Ok(ResolvedTarget {
            display: block.id.clone(),
            block_id: Some(block.id.clone()),
            file_path: None,
        });
    }
    let norm = normalize_rel_path(trimmed);
    if let Some(file) = analysis.files.iter().find(|f| f.path == norm) {
        return Ok(ResolvedTarget {
            display: file.path.clone(),
            block_id: file.block_id.clone(),
            file_path: Some(file.path.clone()),
        });
    }

    let mut file_hits: Vec<&crate::schema::ObservedFile> = analysis
        .files
        .iter()
        .filter(|f| {
            let fname = f.path.rsplit('/').next().unwrap_or(&f.path);
            let stem = fname.rsplit_once('.').map(|(s, _)| s).unwrap_or(fname);
            fname == norm || stem == trimmed
        })
        .collect();
    file_hits.sort_by(|a, b| a.path.cmp(&b.path));
    if file_hits.len() == 1 {
        let f = file_hits[0];
        return Ok(ResolvedTarget {
            display: f.path.clone(),
            block_id: f.block_id.clone(),
            file_path: Some(f.path.clone()),
        });
    }
    if file_hits.len() > 1 {
        let opts: Vec<&str> = file_hits.iter().map(|f| f.path.as_str()).collect();
        return Err(AnalyzerError::new(format!(
            "Tvetydigt mål '{trimmed}' matchar flera filer: {}. Ange full sökväg.",
            opts.join(", ")
        )));
    }
    Err(AnalyzerError::new(format!(
        "Hittade varken byggkloss eller fil som matchar '{trimmed}'."
    )))
}

pub(super) fn bfs_within(
    adj: &BTreeMap<String, BTreeSet<String>>,
    start: &str,
    max_depth: Option<usize>,
) -> Vec<(String, usize)> {
    let mut visited: BTreeMap<String, usize> = BTreeMap::new();
    let mut queue: VecDeque<(String, usize)> = VecDeque::new();
    visited.insert(start.to_string(), 0);
    queue.push_back((start.to_string(), 0));

    while let Some((curr, d)) = queue.pop_front() {
        if max_depth.is_some_and(|limit| d >= limit) {
            continue;
        }
        if let Some(neighbors) = adj.get(&curr) {
            for next in neighbors {
                if !visited.contains_key(next) {
                    visited.insert(next.clone(), d + 1);
                    queue.push_back((next.clone(), d + 1));
                }
            }
        }
    }
    visited.remove(start);
    let mut out: Vec<(String, usize)> = visited.into_iter().collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    out
}

pub(super) fn bfs_multi_within(
    adj: &BTreeMap<String, BTreeSet<String>>,
    starts: &[String],
    max_depth: Option<usize>,
) -> BTreeMap<String, usize> {
    let mut visited: BTreeMap<String, usize> = BTreeMap::new();
    let mut queue: VecDeque<(String, usize)> = VecDeque::new();
    for s in starts {
        if visited.insert(s.clone(), 0).is_none() {
            queue.push_back((s.clone(), 0));
        }
    }
    while let Some((curr, d)) = queue.pop_front() {
        if max_depth.is_some_and(|limit| d >= limit) {
            continue;
        }
        if let Some(neighbors) = adj.get(&curr) {
            for next in neighbors {
                if !visited.contains_key(next) {
                    visited.insert(next.clone(), d + 1);
                    queue.push_back((next.clone(), d + 1));
                }
            }
        }
    }
    visited
}
