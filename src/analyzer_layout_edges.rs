use super::analyzer_rules::{
    check_facade_bypass, check_forbid_tag_deps, check_zone_dep, entry_file_in_block,
};
use super::analyzer_types::{
    ArchitectureAnalysis, FileEdge, UiBlockEdge, UiModel, UiSolution, UiSolutionProject, UiZoneEdge,
};
use crate::schema::{
    ArchSpec, BlockSpec, ObservedCsProject, ObservedFile, ObservedSolution, ObservedTestFile,
    ZoneSpec,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn assign_port_codes(
    blocks: &[BlockSpec],
    bus_ids: &BTreeSet<String>,
) -> BTreeMap<String, String> {
    let mut ordered: Vec<&BlockSpec> = blocks
        .iter()
        .filter(|b| bus_ids.contains(&b.id))
        .collect();
    ordered.sort_by(|a, b| a.zone.cmp(&b.zone).then_with(|| a.id.cmp(&b.id)));

    let mut used = BTreeSet::new();
    let mut map = BTreeMap::new();
    for b in ordered {
        let code = make_unique_port_code(&b.id, &used);
        used.insert(code.clone());
        map.insert(b.id.clone(), code);
    }
    map
}

fn make_unique_port_code(id: &str, used: &BTreeSet<String>) -> String {
    let parts: Vec<&str> = id.split(['_', '-']).filter(|s| !s.is_empty()).collect();
    let letters: Vec<char> = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();

    let mut candidates = Vec::new();
    if parts.len() >= 2 {
        let c1 = parts[0].chars().next().unwrap_or('P').to_ascii_uppercase();
        let c2 = parts[1].chars().next().unwrap_or('X').to_ascii_uppercase();
        candidates.push(format!("{c1}{c2}"));
    }
    if letters.len() >= 2 {
        candidates.push(format!("{}{}", letters[0], letters[1]));
        for &ch in letters.iter().skip(2) {
            candidates.push(format!("{}{}", letters[0], ch));
        }
    } else if let Some(&first) = letters.first() {
        candidates.push(first.to_string());
    }
    let base = candidates.first().cloned().unwrap_or_else(|| "P".to_string());
    for cand in candidates {
        if !used.contains(&cand) {
            return cand;
        }
    }
    for n in 2..1000usize {
        let cand = format!("{base}{n}");
        if !used.contains(&cand) {
            return cand;
        }
    }
    base
}

pub(super) fn build_forbid_summary(
    spec: &ArchSpec,
    zone: Option<&ZoneSpec>,
    block: &BlockSpec,
) -> String {
    build_forbid_summary_lang(spec, zone, block, false)
}

pub(super) fn build_forbid_summary_en(
    spec: &ArchSpec,
    zone: Option<&ZoneSpec>,
    block: &BlockSpec,
) -> String {
    build_forbid_summary_lang(spec, zone, block, true)
}

fn build_forbid_summary_lang(
    spec: &ArchSpec,
    zone: Option<&ZoneSpec>,
    block: &BlockSpec,
    is_en: bool,
) -> String {
    let mut parts = Vec::new();
    if !spec.rules.allow_cycles {
        parts.push(if is_en { "No cycles" } else { "Inga cirklar" }.to_string());
    }
    if let Some(z) = zone {
        let forbidden_zones: Vec<&str> = spec
            .zones
            .iter()
            .filter(|other| other.id != z.id && !z.allowed_deps.iter().any(|a| a == &other.id))
            .map(|other| other.id.as_str())
            .collect();
        if !forbidden_zones.is_empty() {
            let text = if forbidden_zones.len() <= 3 {
                forbidden_zones.join(", ")
            } else {
                format!(
                    "{}, {} (+{} {})",
                    forbidden_zones[0],
                    forbidden_zones[1],
                    forbidden_zones.len() - 2,
                    if is_en { "more" } else { "övriga" }
                )
            };
            parts.push(format!(
                "{} {text}",
                if is_en { "MUST NOT call" } else { "får EJ anropa" }
            ));
        }
    }
    let mut forbidden_tags = BTreeSet::new();
    for rule in &spec.rules.forbid_tag_deps {
        if block.tags.iter().any(|t| t == &rule.from_tag) {
            for t in &rule.to_tags {
                forbidden_tags.insert(t.as_str());
            }
        }
    }
    if !forbidden_tags.is_empty() {
        let tag_list: Vec<&str> = forbidden_tags.into_iter().collect();
        parts.push(format!(
            "{} [{}]",
            if is_en { "MUST NOT depend on" } else { "får EJ dra in" },
            tag_list.join(", ")
        ));
    }
    if parts.is_empty() {
        if is_en { "Follow zone boundaries and facade" } else { "Följ zongränser och fasad" }.to_string()
    } else {
        format!("{}.", parts.join("; "))
    }
}

pub(super) fn collect_cycle_block_pairs(
    cycles: &[Vec<String>],
    file_map: &BTreeMap<&str, &ObservedFile>,
) -> BTreeSet<(String, String)> {
    let mut pairs = BTreeSet::new();
    for cycle in cycles {
        for win in cycle.windows(2) {
            let Some(fb) = file_map.get(win[0].as_str()).and_then(|f| f.block_id.as_ref()) else {
                continue;
            };
            let Some(tb) = file_map.get(win[1].as_str()).and_then(|f| f.block_id.as_ref()) else {
                continue;
            };
            if fb != tb {
                pairs.insert((fb.clone(), tb.clone()));
            }
        }
    }
    pairs
}

pub(super) fn collect_facade_bypass_pairs(
    file_edges: &[FileEdge],
    file_map: &BTreeMap<&str, &ObservedFile>,
    block_map: &BTreeMap<&str, &BlockSpec>,
) -> BTreeSet<(String, String)> {
    let mut pairs = BTreeSet::new();
    for edge in file_edges {
        let Some(from_bid) = file_map.get(edge.from.as_str()).and_then(|f| f.block_id.as_deref())
        else {
            continue;
        };
        let Some(to_bid) = file_map.get(edge.to.as_str()).and_then(|f| f.block_id.as_deref()) else {
            continue;
        };
        if from_bid == to_bid {
            continue;
        }
        let Some(to_block) = block_map.get(to_bid) else {
            continue;
        };
        let entry = entry_file_in_block(&edge.via_reexport, &edge.to, file_map, to_bid);
        if check_facade_bypass(Some(from_bid), to_block, entry).is_some() {
            pairs.insert((from_bid.to_string(), to_bid.to_string()));
        }
    }
    pairs
}

pub(super) fn is_edge_violating(
    spec: &ArchSpec,
    zone_map: &BTreeMap<&str, &ZoneSpec>,
    block_map: &BTreeMap<&str, &BlockSpec>,
    cycle_pairs: &BTreeSet<(String, String)>,
    facade_pairs: &BTreeSet<(String, String)>,
    from_id: &str,
    to_id: &str,
) -> bool {
    if !spec.rules.allow_cycles && cycle_pairs.contains(&(from_id.to_string(), to_id.to_string())) {
        return true;
    }
    if facade_pairs.contains(&(from_id.to_string(), to_id.to_string())) {
        return true;
    }
    let (Some(fb), Some(tb)) = (block_map.get(from_id), block_map.get(to_id)) else {
        return false;
    };
    check_zone_dep(zone_map, fb, tb).is_some()
        || !check_forbid_tag_deps(spec, fb, tb).is_empty()
}

pub(super) fn build_zone_edges(
    block_edges: &[UiBlockEdge],
    block_map: &BTreeMap<&str, &BlockSpec>,
) -> Vec<UiZoneEdge> {
    let mut agg: BTreeMap<(String, String), (usize, usize, bool)> = BTreeMap::new();
    for e in block_edges {
        let (Some(fb), Some(tb)) = (block_map.get(e.from.as_str()), block_map.get(e.to.as_str()))
        else {
            continue;
        };
        if fb.zone == tb.zone {
            continue;
        }
        let entry = agg
            .entry((fb.zone.clone(), tb.zone.clone()))
            .or_insert((0, 0, false));
        entry.0 += 1;
        entry.1 += e.file_edge_count;
        entry.2 |= e.has_violation;
    }
    agg.into_iter()
        .map(
            |((from_zone, to_zone), (block_edge_count, file_edge_count, has_violation))| {
                UiZoneEdge {
                    from_zone,
                    to_zone,
                    block_edge_count,
                    file_edge_count,
                    has_violation,
                }
            },
        )
        .collect()
}

pub fn attach_block_tests(
    model: &mut UiModel,
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
) {
    let by_block = super::analyzer_tests_map::compute_block_tests(analysis, test_files);
    for blk in &mut model.blocks {
        if let Some(links) = by_block.get(&blk.id) {
            blk.tests = links.clone();
        }
    }
}

pub fn attach_block_learnings(
    model: &mut UiModel,
    learnings: &BTreeMap<String, Vec<String>>,
) {
    for blk in &mut model.blocks {
        if let Some(items) = learnings.get(&blk.id) {
            blk.learnings = items.clone();
        }
    }
}

pub fn attach_solutions(
    model: &mut UiModel,
    solutions: &[ObservedSolution],
    cs_projects: &[ObservedCsProject],
) {
    let proj_refs_by_path: BTreeMap<&str, &[String]> = cs_projects
        .iter()
        .map(|p| (p.path.as_str(), p.project_refs.as_slice()))
        .collect();
    let proj_name = |path: &str| -> String {
        let base = path.rsplit('/').next().unwrap_or(path);
        base.strip_suffix(".csproj")
            .or_else(|| base.strip_suffix(".CSPROJ"))
            .unwrap_or(base)
            .to_string()
    };
    model.solutions = solutions
        .iter()
        .map(|sln| {
            let projects = sln
                .projects
                .iter()
                .map(|p| {
                    let refs = proj_refs_by_path
                        .get(p.as_str())
                        .map(|list| list.iter().map(|r| proj_name(r)).collect())
                        .unwrap_or_default();
                    UiSolutionProject {
                        name: proj_name(p),
                        path: p.clone(),
                        refs,
                    }
                })
                .collect();
            UiSolution {
                path: sln.path.clone(),
                name: sln.name.clone(),
                projects,
            }
        })
        .collect();
}
