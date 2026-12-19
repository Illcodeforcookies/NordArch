use super::analyzer_refs::file_reexports_symbol;
use super::analyzer_resolve::reexport_exported_name;
use super::analyzer_rules::{
    check_facade_bypass, check_forbid_tag_deps, check_zone_dep, entry_file_in_block,
};
use super::analyzer_types::{ArchitectureAnalysis, CycleCutAdvice, CycleCutCandidate, FileEdge};
use crate::schema::{BlockSpec, ObservedFile, ZoneSpec};
use std::collections::{BTreeMap, BTreeSet};

const MAX_SAMPLE_SYMBOLS: usize = 4;
const MAX_ALTERNATIVES: usize = 2;

pub fn compute_cycle_cuts(analysis: &ArchitectureAnalysis) -> Vec<CycleCutAdvice> {
    if analysis.cycles.is_empty() {
        return Vec::new();
    }

    let file_map: BTreeMap<&str, &ObservedFile> = analysis
        .files
        .iter()
        .map(|f| (f.path.as_str(), f))
        .collect();
    let zone_map: BTreeMap<&str, &ZoneSpec> = analysis
        .spec
        .zones
        .iter()
        .map(|z| (z.id.as_str(), z))
        .collect();
    let block_map: BTreeMap<&str, &BlockSpec> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b))
        .collect();
    let mut edges_by_pair: BTreeMap<(&str, &str), Vec<&FileEdge>> = BTreeMap::new();
    for edge in &analysis.file_edges {
        edges_by_pair
            .entry((edge.from.as_str(), edge.to.as_str()))
            .or_default()
            .push(edge);
    }

    let mut ordered_cycles: Vec<Vec<String>> = analysis.cycles.clone();
    ordered_cycles.sort();
    ordered_cycles.dedup();

    let mut out = Vec::new();
    for cycle in ordered_cycles {
        if cycle.len() < 2 {
            continue;
        }
        let mut candidates = Vec::new();
        for pair in cycle.windows(2) {
            let u = pair[0].as_str();
            let v = pair[1].as_str();
            let matching_edges = edges_by_pair
                .get(&(u, v))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            candidates.push(score_cycle_edge(
                analysis,
                u,
                v,
                matching_edges,
                &file_map,
                &zone_map,
                &block_map,
            ));
        }

        if candidates.is_empty() {
            continue;
        }

        candidates.sort_by(|a, b| {
            (
                a.score,
                !a.has_rule_violation,
                a.ref_count,
                &a.from,
                &a.to,
            )
                .cmp(&(
                    b.score,
                    !b.has_rule_violation,
                    b.ref_count,
                    &b.from,
                    &b.to,
                ))
        });

        let best_cut = candidates.remove(0);
        let alternatives: Vec<CycleCutCandidate> =
            candidates.into_iter().take(MAX_ALTERNATIVES).collect();
        out.push(CycleCutAdvice {
            cycle,
            best_cut,
            alternatives,
        });
    }

    out
}

pub fn cycle_cuts_for_block(
    analysis: &ArchitectureAnalysis,
    block_id: &str,
) -> Vec<CycleCutAdvice> {
    let block_files: BTreeSet<&str> = analysis
        .files
        .iter()
        .filter(|f| f.block_id.as_deref() == Some(block_id))
        .map(|f| f.path.as_str())
        .collect();
    if block_files.is_empty() {
        return Vec::new();
    }
    compute_cycle_cuts(analysis)
        .into_iter()
        .filter(|advice| {
            advice
                .cycle
                .iter()
                .any(|path| block_files.contains(path.as_str()))
        })
        .collect()
}

fn score_cycle_edge(
    analysis: &ArchitectureAnalysis,
    u: &str,
    v: &str,
    matching_edges: &[&FileEdge],
    file_map: &BTreeMap<&str, &ObservedFile>,
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    block_map: &BTreeMap<&str, &BlockSpec>,
) -> CycleCutCandidate {
    let u_file = file_map.get(u).copied();
    let v_file = file_map.get(v).copied();
    let from_block = u_file.and_then(|f| f.block_id.clone());
    let to_block = v_file.and_then(|f| f.block_id.clone());

    let via_reexport = !matching_edges.is_empty()
        && matching_edges.iter().all(|e| !e.via_reexport.is_empty());

    let matched_symbols = collect_referenced_symbols(u_file, v_file);
    let ref_count = matched_symbols.len().max(1);
    let sample_symbols: Vec<String> = matched_symbols
        .into_iter()
        .take(MAX_SAMPLE_SYMBOLS)
        .collect();

    let has_rule_violation = edge_has_rule_violation(
        analysis,
        u,
        v,
        from_block.as_deref(),
        to_block.as_deref(),
        matching_edges,
        file_map,
        zone_map,
        block_map,
    );

    let intra_block = from_block.is_some() && from_block == to_block;
    let mut score = ref_count.max(1).saturating_mul(10);
    if has_rule_violation {
        score = score.saturating_sub(8);
    }
    if via_reexport {
        score = score.saturating_add(5);
    }
    if intra_block {
        score = score.saturating_add(3);
    }

    CycleCutCandidate {
        from: u.to_string(),
        to: v.to_string(),
        from_block,
        to_block,
        ref_count,
        via_reexport,
        has_rule_violation,
        sample_symbols,
        score,
    }
}

pub(super) fn collect_referenced_symbols(
    u_file: Option<&ObservedFile>,
    v_file: Option<&ObservedFile>,
) -> BTreeSet<String> {
    let (Some(u), Some(v)) = (u_file, v_file) else {
        return BTreeSet::new();
    };

    let mut exported: BTreeSet<&str> = BTreeSet::new();
    for c in &v.contracts {
        if !c.name.is_empty() {
            exported.insert(c.name.as_str());
        }
    }
    for s in &v.symbols {
        if !s.is_empty() {
            exported.insert(s.as_str());
        }
    }
    for reexp in &v.reexports {
        if let Some(name) = reexport_exported_name(reexp) {
            if !name.is_empty() {
                exported.insert(name);
            }
        }
    }

    let u_refs: BTreeSet<&str> = u.refs.iter().map(String::as_str).collect();
    let mut matched = BTreeSet::new();
    for sym in exported {
        let in_refs = u_refs.contains(sym);
        let in_imports = u.imports.iter().any(|imp| import_mentions_symbol(imp, sym));
        let in_reexports = file_reexports_symbol(u, sym);
        if in_refs || in_imports || in_reexports {
            matched.insert(sym.to_string());
        }
    }
    matched
}

fn import_mentions_symbol(imp: &str, sym: &str) -> bool {
    imp == sym
        || imp.rsplit("::").next() == Some(sym)
        || imp.rsplit('.').next() == Some(sym)
        || imp.rsplit('/').next() == Some(sym)
}

#[allow(clippy::too_many_arguments)]
fn edge_has_rule_violation(
    analysis: &ArchitectureAnalysis,
    u: &str,
    v: &str,
    from_block: Option<&str>,
    to_block: Option<&str>,
    matching_edges: &[&FileEdge],
    file_map: &BTreeMap<&str, &ObservedFile>,
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    block_map: &BTreeMap<&str, &BlockSpec>,
) -> bool {
    if let (Some(fb_id), Some(tb_id)) = (from_block, to_block) {
        if fb_id != tb_id {
            if let (Some(&fb), Some(&tb)) = (block_map.get(fb_id), block_map.get(tb_id)) {
                if check_zone_dep(zone_map, fb, tb).is_some() {
                    return true;
                }
                if !check_forbid_tag_deps(&analysis.spec, fb, tb).is_empty() {
                    return true;
                }
            }
        }
    }

    if let Some(tb_id) = to_block {
        if let Some(&tb) = block_map.get(tb_id) {
            if matching_edges.is_empty() {
                if check_facade_bypass(from_block, tb, v).is_some() {
                    return true;
                }
            } else {
                for edge in matching_edges {
                    let entry = entry_file_in_block(&edge.via_reexport, &edge.to, file_map, tb_id);
                    if check_facade_bypass(from_block, tb, entry).is_some() {
                        return true;
                    }
                }
            }
        }
    }

    let arrow = format!("{u} -> {v}");
    analysis.report.findings.iter().any(|f| {
        matches!(
            f.rule.as_str(),
            "zone_dep" | "forbid_tag_dep" | "facade_bypass"
        ) && f.path.as_deref() == Some(u)
            && (f.message.contains(&arrow) || f.message.contains(v))
    })
}
