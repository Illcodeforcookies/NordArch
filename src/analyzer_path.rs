use super::analyzer_graph::{build_adjacency, shortest_path};
use super::analyzer_query::{bfs_multi_within, bfs_within, resolve_target};
use super::analyzer_rules::{check_facade_bypass, check_forbid_tag_deps, check_zone_dep};
use super::analyzer_types::{
    AnalyzerError, ArchitectureAnalysis, ImpactEntry, ImpactReport, PathDecision, PathReason,
};
use crate::schema::{ArchSpec, BlockSpec, BlockStatus, ZoneSpec};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn compute_impact(
    analysis: &ArchitectureAnalysis,
    target: &str,
    depth: Option<usize>,
) -> Result<ImpactReport, AnalyzerError> {
    let resolved = resolve_target(analysis, target)?;
    let max_depth = depth.map(|d| d.max(1));

    let mut rev_file_adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for edge in &analysis.file_edges {
        rev_file_adj
            .entry(edge.to.clone())
            .or_default()
            .insert(edge.from.clone());
        for mid in &edge.via_reexport {
            rev_file_adj
                .entry(mid.clone())
                .or_default()
                .insert(edge.from.clone());
        }
    }

    let seed_files: Vec<String> = if let Some(fp) = &resolved.file_path {
        let mut seeds = vec![fp.clone()];
        if let Some(target_file) = analysis.files.iter().find(|f| f.path == *fp) {
            let partial_keys: BTreeSet<&str> = target_file
                .modules
                .iter()
                .filter(|m| m.path_attr.as_deref() == Some("cs_partial"))
                .map(|m| m.name.as_str())
                .collect();
            if !partial_keys.is_empty() {
                for other in &analysis.files {
                    if other.path != *fp
                        && other.block_id == target_file.block_id
                        && other.modules.iter().any(|m| {
                            m.path_attr.as_deref() == Some("cs_partial")
                                && partial_keys.contains(m.name.as_str())
                        })
                    {
                        seeds.push(other.path.clone());
                    }
                }
            }
        }
        seeds
    } else if let Some(bid) = &resolved.block_id {
        analysis
            .files
            .iter()
            .filter(|f| f.block_id.as_deref() == Some(bid.as_str()))
            .map(|f| f.path.clone())
            .collect()
    } else {
        Vec::new()
    };

    let seed_file_set: BTreeSet<String> = seed_files.iter().cloned().collect();
    let affected_file_depths = bfs_multi_within(&rev_file_adj, &seed_files, max_depth);
    let affected_files: Vec<String> = affected_file_depths
        .keys()
        .filter(|p| !seed_file_set.contains(*p))
        .cloned()
        .collect();

    // Vid fil-mål härleds `direct`, `indirect` och `flows` strikt ur filgrafens faktiska sprängradie (aldrig hela klossens).
    let (direct, indirect, affected_block_ids) = if resolved.file_path.is_some() {
        let mut dir = Vec::new();
        let mut ind = Vec::new();
        let mut affected_set = BTreeSet::new();
        if let Some(bid) = &resolved.block_id {
            affected_set.insert(bid.clone());
        }
        for (path, d) in &affected_file_depths {
            if seed_file_set.contains(path) {
                continue;
            }
            if let Some(f) = analysis.files.iter().find(|f| &f.path == path) {
                if let Some(bid) = &f.block_id {
                    affected_set.insert(bid.clone());
                }
            }
            if *d == 1 {
                dir.push(path.clone());
            } else {
                ind.push(ImpactEntry {
                    id: path.clone(),
                    depth: *d,
                });
            }
        }
        dir.sort();
        ind.sort_by(|a, b| a.depth.cmp(&b.depth).then_with(|| a.id.cmp(&b.id)));
        (dir, ind, affected_set)
    } else if let Some(bid) = &resolved.block_id {
        let rev_block_pairs: Vec<(String, String)> = analysis
            .block_edges
            .iter()
            .map(|e| (e.to.clone(), e.from.clone()))
            .collect();
        let rev_blocks = build_adjacency(&rev_block_pairs);
        let visited = bfs_within(&rev_blocks, bid, max_depth);
        let mut dir = Vec::new();
        let mut ind = Vec::new();
        let mut affected_set = BTreeSet::new();
        affected_set.insert(bid.clone());
        for (id, d) in visited {
            affected_set.insert(id.clone());
            if d == 1 {
                dir.push(id);
            } else {
                ind.push(ImpactEntry { id, depth: d });
            }
        }
        dir.sort();
        ind.sort_by(|a, b| a.depth.cmp(&b.depth).then_with(|| a.id.cmp(&b.id)));
        (dir, ind, affected_set)
    } else {
        (Vec::new(), Vec::new(), BTreeSet::new())
    };

    let mut flows = Vec::new();
    for flow in &analysis.spec.flows {
        if flow
            .steps
            .iter()
            .any(|s| affected_block_ids.contains(&s.block))
        {
            flows.push(flow.id.clone());
        }
    }
    flows.sort();

    Ok(ImpactReport {
        target: target.trim().to_string(),
        block_id: resolved.block_id,
        file_path: resolved.file_path,
        max_depth,
        direct,
        indirect,
        affected_files,
        flows,
    })
}

pub(super) fn check_path(
    analysis: &ArchitectureAnalysis,
    from_target: &str,
    to_target: &str,
) -> Result<PathDecision, AnalyzerError> {
    let from = resolve_target(analysis, from_target)?;
    let to = resolve_target(analysis, to_target)?;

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

    let block_pairs: Vec<(String, String)> = analysis
        .block_edges
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let block_adj = build_adjacency(&block_pairs);
    let file_pairs: Vec<(String, String)> = analysis
        .file_edges
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let file_adj = build_adjacency(&file_pairs);

    let already_exists = match (&from.file_path, &to.file_path, &from.block_id, &to.block_id) {
        (Some(ff), Some(tf), _, _) => analysis
            .file_edges
            .iter()
            .any(|e| e.from == *ff && e.to == *tf),
        (_, _, Some(fb), Some(tb)) => analysis
            .block_edges
            .iter()
            .any(|e| e.from == *fb && e.to == *tb),
        _ => false,
    };

    let mut reasons = Vec::new();
    let mut cycle_reported = false;

    if let (Some(fb_id), Some(tb_id)) = (from.block_id.as_deref(), to.block_id.as_deref()) {
        if fb_id != tb_id {
            if let (Some(fb), Some(tb)) = (block_map.get(fb_id), block_map.get(tb_id)) {
                if let Some(v) = check_zone_dep(&zone_map, fb, tb) {
                    reasons.push(PathReason {
                        rule: v.rule.to_string(),
                        detail: v.detail,
                    });
                }
                for v in check_forbid_tag_deps(&analysis.spec, fb, tb) {
                    reasons.push(PathReason {
                        rule: v.rule.to_string(),
                        detail: v.detail,
                    });
                }
            }
            if !analysis.spec.rules.allow_cycles {
                if let Some(back_path) = shortest_path(&block_adj, tb_id, fb_id) {
                    reasons.push(PathReason {
                        rule: "cycle".to_string(),
                        detail: format!("Sluter cirkel: {} -> {}", back_path.join(" -> "), tb_id),
                    });
                    cycle_reported = true;
                }
            }
        }
    }

    // Fasadkontroll gäller även när avsändaren är en omappad fil (`from.block_id == None`).
    if let (Some(to_file), Some(tb_id)) = (to.file_path.as_deref(), to.block_id.as_deref()) {
        if let Some(tb) = block_map.get(tb_id) {
            if let Some(v) = check_facade_bypass(from.block_id.as_deref(), tb, to_file) {
                reasons.push(PathReason {
                    rule: v.rule.to_string(),
                    detail: v.detail,
                });
            }
        }
    }

    // Kontrollera alltid filnivåcirkel (inkl. genom omappade filer) när båda ändpunkterna är filer.
    if !cycle_reported && !analysis.spec.rules.allow_cycles {
        if let (Some(ff), Some(tf)) = (from.file_path.as_deref(), to.file_path.as_deref()) {
            if ff != tf {
                if let Some(back_path) = shortest_path(&file_adj, tf, ff) {
                    reasons.push(PathReason {
                        rule: "cycle".to_string(),
                        detail: format!("Sluter filcirkel: {} -> {}", back_path.join(" -> "), tf),
                    });
                }
            }
        }
    }

    let allowed = reasons.is_empty();
    let only_facade_bypass = !reasons.is_empty() && reasons.iter().all(|r| r.rule == "facade_bypass");
    let same_block = from.block_id.is_some() && from.block_id == to.block_id;
    let allowed_via = if allowed || only_facade_bypass || same_block {
        Vec::new()
    } else if let (Some(fb_id), Some(tb_id)) = (from.block_id.as_deref(), to.block_id.as_deref()) {
        suggest_allowed_via(
            &analysis.spec,
            &zone_map,
            &block_map,
            &block_adj,
            fb_id,
            tb_id,
        )
    } else {
        Vec::new()
    };

    Ok(PathDecision {
        from: from.display,
        to: to.display,
        from_block: from.block_id,
        to_block: to.block_id,
        allowed,
        already_exists,
        reasons,
        allowed_via,
    })
}

fn can_depend_cleanly(
    spec: &ArchSpec,
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    block_adj: &BTreeMap<String, BTreeSet<String>>,
    from_block: &BlockSpec,
    to_block: &BlockSpec,
) -> bool {
    if from_block.id == to_block.id {
        return true;
    }
    if check_zone_dep(zone_map, from_block, to_block).is_some() {
        return false;
    }
    if !check_forbid_tag_deps(spec, from_block, to_block).is_empty() {
        return false;
    }
    if !spec.rules.allow_cycles && shortest_path(block_adj, &to_block.id, &from_block.id).is_some()
    {
        return false;
    }
    true
}

fn suggest_allowed_via(
    spec: &ArchSpec,
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    block_map: &BTreeMap<&str, &BlockSpec>,
    block_adj: &BTreeMap<String, BTreeSet<String>>,
    from_id: &str,
    to_id: &str,
) -> Vec<String> {
    let (Some(&from_b), Some(&to_b)) = (block_map.get(from_id), block_map.get(to_id)) else {
        return Vec::new();
    };
    let mut active_scored: Vec<(u8, String)> = Vec::new();
    let mut planned_scored: Vec<(u8, String)> = Vec::new();

    for cand in &spec.blocks {
        if cand.id == from_id || cand.id == to_id || cand.status == BlockStatus::Deprecated {
            continue;
        }
        let is_coordinator = can_depend_cleanly(spec, zone_map, block_adj, cand, from_b)
            && can_depend_cleanly(spec, zone_map, block_adj, cand, to_b);
        let is_bridge = can_depend_cleanly(spec, zone_map, block_adj, from_b, cand)
            && can_depend_cleanly(spec, zone_map, block_adj, cand, to_b);
        if !is_coordinator && !is_bridge {
            continue;
        }
        let has_from = block_adj.get(&cand.id).is_some_and(|n| n.contains(from_id));
        let has_to = block_adj.get(&cand.id).is_some_and(|n| n.contains(to_id));
        let mut priority = 0u8;
        if has_from && has_to {
            priority += 40;
        } else if has_from || has_to {
            priority += 20;
        }
        if is_bridge {
            priority += 5;
        }
        if cand.status == BlockStatus::Active {
            active_scored.push((priority, cand.id.clone()));
        } else {
            planned_scored.push((priority, cand.id.clone()));
        }
    }

    // Föredra alltid aktiva byggklossar framför planerade när aktiva alternativ finns.
    let mut chosen = if !active_scored.is_empty() {
        active_scored
    } else {
        planned_scored
    };
    chosen.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    chosen.into_iter().take(3).map(|(_, id)| id).collect()
}
