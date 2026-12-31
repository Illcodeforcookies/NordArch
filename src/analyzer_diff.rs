use super::analyzer_layout::group_files_by_block;
use super::analyzer_layout_edges::{
    collect_cycle_block_pairs, collect_facade_bypass_pairs, is_edge_violating,
};
use super::analyzer_lenses::build_block_health_map;
use super::analyzer_types::ArchitectureAnalysis;
use crate::schema::{BlockSpec, BlockStatus, CheckFinding, ObservedFile, ZoneSpec};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GhostBlock {
    pub id: String,
    pub zone: String,
    pub status: BlockStatus,
    pub summary: String,
    pub file_count: usize,
    pub total_lines: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockDiffEntry {
    pub id: String,
    pub zone: String,
    pub base_health: String,
    pub current_health: String,
    pub file_delta: i64,
    pub line_delta: i64,
    pub base_lines: usize,
    pub current_lines: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EdgeDiffEntry {
    pub from: String,
    pub to: String,
    pub has_violation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchDiffReport {
    pub base_ref: String,
    pub base_file_count: usize,
    pub current_file_count: usize,
    pub file_delta: i64,
    pub red_delta: i64,
    pub yellow_delta: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks_added: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks_removed: Vec<GhostBlock>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks_changed: Vec<BlockDiffEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges_added: Vec<EdgeDiffEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges_removed: Vec<EdgeDiffEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings_added: Vec<CheckFinding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings_resolved: Vec<CheckFinding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canonical_regressions: Vec<super::analyzer_guard_rules::CanonicalRatchetEntry>,
}

struct BlockMetrics {
    zone: String,
    status: BlockStatus,
    summary: String,
    health: String,
    file_count: usize,
    total_lines: usize,
}

fn collect_metrics(analysis: &ArchitectureAnalysis) -> BTreeMap<String, BlockMetrics> {
    let files_by_block = group_files_by_block(&analysis.files);
    let health_map = build_block_health_map(analysis);
    let mut map = BTreeMap::new();
    for b in &analysis.spec.blocks {
        let b_files = files_by_block
            .get(b.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let total_lines = b_files.iter().map(|f| f.lines).sum();
        let health = health_map
            .get(&b.id)
            .cloned()
            .unwrap_or_else(|| "green".to_string());
        map.insert(
            b.id.clone(),
            BlockMetrics {
                zone: b.zone.clone(),
                status: b.status,
                summary: b.summary.clone(),
                health,
                file_count: b_files.len(),
                total_lines,
            },
        );
    }
    map
}

fn collect_edge_violations(analysis: &ArchitectureAnalysis) -> BTreeMap<(String, String), bool> {
    let spec = &analysis.spec;
    let zone_map: BTreeMap<&str, &ZoneSpec> =
        spec.zones.iter().map(|z| (z.id.as_str(), z)).collect();
    let block_map: BTreeMap<&str, &BlockSpec> =
        spec.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
    let file_map: BTreeMap<&str, &ObservedFile> =
        analysis.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let cycle_pairs = collect_cycle_block_pairs(&analysis.cycles, &file_map);
    let facade_pairs = collect_facade_bypass_pairs(&analysis.file_edges, &file_map, &block_map);

    let mut edges = BTreeMap::new();
    for e in &analysis.block_edges {
        let viol = is_edge_violating(
            spec,
            &zone_map,
            &block_map,
            &cycle_pairs,
            &facade_pairs,
            &e.from,
            &e.to,
        );
        edges.insert((e.from.clone(), e.to.clone()), viol);
    }
    edges
}

fn diff_finding_multisets(
    base: &[CheckFinding],
    current: &[CheckFinding],
) -> (Vec<CheckFinding>, Vec<CheckFinding>) {
    let mut base_counts: BTreeMap<&CheckFinding, usize> = BTreeMap::new();
    for f in base {
        *base_counts.entry(f).or_insert(0) += 1;
    }
    let mut cur_counts: BTreeMap<&CheckFinding, usize> = BTreeMap::new();
    for f in current {
        *cur_counts.entry(f).or_insert(0) += 1;
    }

    let keys: BTreeSet<&CheckFinding> = base_counts
        .keys()
        .chain(cur_counts.keys())
        .copied()
        .collect();
    let mut added = Vec::new();
    let mut resolved = Vec::new();

    for key in keys {
        let bc = base_counts.get(key).copied().unwrap_or(0);
        let cc = cur_counts.get(key).copied().unwrap_or(0);
        if cc > bc {
            for _ in 0..(cc - bc) {
                added.push(key.clone());
            }
        } else if bc > cc {
            for _ in 0..(bc - cc) {
                resolved.push(key.clone());
            }
        }
    }
    (added, resolved)
}

pub fn compute_arch_diff(
    base_ref: &str,
    base: &ArchitectureAnalysis,
    current: &ArchitectureAnalysis,
) -> ArchDiffReport {
    let base_blocks = collect_metrics(base);
    let cur_blocks = collect_metrics(current);

    let mut blocks_added = Vec::new();
    let mut blocks_removed = Vec::new();
    let mut blocks_changed = Vec::new();

    for (id, bm) in &base_blocks {
        if !cur_blocks.contains_key(id) {
            blocks_removed.push(GhostBlock {
                id: id.clone(),
                zone: bm.zone.clone(),
                status: bm.status,
                summary: bm.summary.clone(),
                file_count: bm.file_count,
                total_lines: bm.total_lines,
            });
        }
    }

    for (id, cm) in &cur_blocks {
        match base_blocks.get(id) {
            None => blocks_added.push(id.clone()),
            Some(bm) => {
                let file_delta = (cm.file_count as i64) - (bm.file_count as i64);
                let line_delta = (cm.total_lines as i64) - (bm.total_lines as i64);
                if bm.zone != cm.zone
                    || bm.health != cm.health
                    || file_delta != 0
                    || line_delta != 0
                {
                    blocks_changed.push(BlockDiffEntry {
                        id: id.clone(),
                        zone: cm.zone.clone(),
                        base_health: bm.health.clone(),
                        current_health: cm.health.clone(),
                        file_delta,
                        line_delta,
                        base_lines: bm.total_lines,
                        current_lines: cm.total_lines,
                    });
                }
            }
        }
    }

    let base_edges = collect_edge_violations(base);
    let cur_edges = collect_edge_violations(current);
    let mut edges_added = Vec::new();
    let mut edges_removed = Vec::new();

    for ((from, to), &viol) in &cur_edges {
        if !base_edges.contains_key(&(from.clone(), to.clone())) {
            edges_added.push(EdgeDiffEntry {
                from: from.clone(),
                to: to.clone(),
                has_violation: viol,
            });
        }
    }
    for ((from, to), &viol) in &base_edges {
        if !cur_edges.contains_key(&(from.clone(), to.clone())) {
            edges_removed.push(EdgeDiffEntry {
                from: from.clone(),
                to: to.clone(),
                has_violation: viol,
            });
        }
    }

    let base_filtered: Vec<CheckFinding> = base
        .report
        .findings
        .iter()
        .filter(|f| f.rule != "canonical_violation")
        .cloned()
        .collect();
    let cur_filtered: Vec<CheckFinding> = current
        .report
        .findings
        .iter()
        .filter(|f| f.rule != "canonical_violation")
        .cloned()
        .collect();
    let (findings_added, findings_resolved) =
        diff_finding_multisets(&base_filtered, &cur_filtered);
    let canonical_regressions = super::analyzer_guard_rules::compute_canonical_ratchet(base, current);

    ArchDiffReport {
        base_ref: base_ref.to_string(),
        base_file_count: base.report.file_count,
        current_file_count: current.report.file_count,
        file_delta: (current.report.file_count as i64) - (base.report.file_count as i64),
        red_delta: (current.report.red_count as i64) - (base.report.red_count as i64),
        yellow_delta: (current.report.yellow_count as i64) - (base.report.yellow_count as i64),
        blocks_added,
        blocks_removed,
        blocks_changed,
        edges_added,
        edges_removed,
        findings_added,
        findings_resolved,
        canonical_regressions,
    }
}
