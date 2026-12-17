use super::analyzer_graph::build_adjacency;
use super::analyzer_layout_edges::{
    assign_port_codes, build_forbid_summary, build_forbid_summary_en, build_zone_edges,
    collect_cycle_block_pairs, collect_facade_bypass_pairs, is_edge_violating,
};
use super::analyzer_query::bfs_within;
use super::analyzer_resolve::reexport_exported_name;
use super::analyzer_types::{
    ArchitectureAnalysis, UiBlock, UiBlockEdge, UiBlockFile, UiMatrixCheck, UiModel, UiRect,
    UiSolution, UiSolutionProject, UiUnmappedFile, UiZone,
};
use crate::schema::{
    BlockSpec, CheckFinding, LayoutSpec, MatrixSpec, ObservedCsProject, ObservedFile,
    ObservedSolution, ObservedTestFile, Severity, ZoneSpec,
};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

const BLOCK_W: f64 = 196.0;
const BLOCK_H: f64 = 84.0;
const BLOCK_GAP_X: f64 = 16.0;
const BLOCK_GAP_Y: f64 = 12.0;
const ZONE_PAD_X: f64 = 18.0;
const ZONE_HEADER_H: f64 = 44.0;
const ZONE_PAD_BOTTOM: f64 = 16.0;
const ZONE_GAP_X: f64 = 48.0;
const LAYER_GAP_Y: f64 = 44.0;

pub fn compute_ui_model(
    analysis: &ArchitectureAnalysis,
    saved_layout: Option<&LayoutSpec>,
) -> UiModel {
    let spec = &analysis.spec;
    let zone_map: BTreeMap<&str, &ZoneSpec> =
        spec.zones.iter().map(|z| (z.id.as_str(), z)).collect();
    let block_map: BTreeMap<&str, &BlockSpec> =
        spec.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
    let file_map: BTreeMap<&str, &ObservedFile> =
        analysis.files.iter().map(|f| (f.path.as_str(), f)).collect();

    let fwd_pairs: Vec<(String, String)> = analysis
        .block_edges
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let rev_pairs: Vec<(String, String)> = analysis
        .block_edges
        .iter()
        .map(|e| (e.to.clone(), e.from.clone()))
        .collect();
    let fwd_adj = build_adjacency(&fwd_pairs);
    let rev_adj = build_adjacency(&rev_pairs);

    let mut bus_ids: BTreeSet<String> = BTreeSet::new();
    for b in &spec.blocks {
        let in_bus_zone = zone_map
            .get(b.zone.as_str())
            .is_some_and(|z| z.display.as_deref() == Some("bus"));
        let in_deg = rev_adj.get(&b.id).map_or(0, BTreeSet::len);
        if in_bus_zone || in_deg >= 6 {
            bus_ids.insert(b.id.clone());
        }
    }
    let port_codes = assign_port_codes(&spec.blocks, &bus_ids);

    let files_by_block = group_files_by_block(&analysis.files);
    let rejected_set: BTreeSet<&str> = spec
        .rules
        .rejected_paths
        .iter()
        .map(String::as_str)
        .collect();
    let unmapped_files: Vec<UiUnmappedFile> = analysis
        .files
        .iter()
        .filter(|f| f.block_id.is_none())
        .map(|f| UiUnmappedFile {
            path: f.path.clone(),
            lines: f.lines,
            rejected: rejected_set.contains(f.path.as_str()),
        })
        .collect();

    let all_cycle_cuts = super::analyzer_cycle_cut::compute_cycle_cuts(analysis);
    let mut blocks = Vec::with_capacity(spec.blocks.len());
    for b in &spec.blocks {
        let zone = zone_map.get(b.zone.as_str()).copied();
        let layer = zone.map_or(0, |z| z.layer);
        let b_files = files_by_block
            .get(b.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let block_file_paths: BTreeSet<&str> = b_files.iter().map(|f| f.path.as_str()).collect();
        let block_findings =
            collect_block_findings(&analysis.report.findings, &b.id, &block_file_paths);
        let health = health_from_findings(&block_findings);
        let ui_files: Vec<UiBlockFile> = b_files
            .iter()
            .map(|f| UiBlockFile {
                path: f.path.clone(),
                lines: f.lines,
                max_lines: spec.rules.max_file_lines,
                is_facade: b.facade.as_deref() == Some(f.path.as_str()),
            })
            .collect();
        let total_lines = b_files.iter().map(|f| f.lines).sum();
        let max_file_lines = b_files.iter().map(|f| f.lines).max().unwrap_or(0);
        let symbols = collect_block_symbols(b, b_files);
        let contract_count: usize = b_files.iter().map(|f| f.contracts.len()).sum();
        let callers: Vec<String> = rev_adj
            .get(&b.id)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();
        let dependencies: Vec<String> = fwd_adj
            .get(&b.id)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();
        let mut bus_ports: Vec<String> = dependencies
            .iter()
            .filter_map(|dep| port_codes.get(dep).cloned())
            .collect();
        bus_ports.sort();
        bus_ports.dedup();
        let flows: Vec<String> = spec
            .flows
            .iter()
            .filter(|fl| fl.steps.iter().any(|s| s.block == b.id))
            .map(|fl| fl.id.clone())
            .collect();
        let matrix_checks = collect_matrix_checks(&spec.matrices, &b.id);
        let docs: Vec<String> = spec
            .docs
            .iter()
            .filter(|d| d.blocks.iter().any(|bid| bid == &b.id))
            .map(|d| d.id.clone())
            .collect();
        let forbid_summary = build_forbid_summary(spec, zone, b);
        let forbid_summary_en = build_forbid_summary_en(spec, zone, b);
        let impact_count = bfs_within(&rev_adj, &b.id, None).len();

        blocks.push(UiBlock {
            id: b.id.clone(),
            zone: b.zone.clone(),
            layer,
            status: b.status,
            health,
            tags: b.tags.clone(),
            summary: b.summary.clone(),
            facade: b.facade.clone(),
            symbols,
            contract_count,
            file_count: ui_files.len(),
            files: ui_files,
            total_lines,
            max_file_lines,
            findings: block_findings,
            callers,
            dependencies,
            flows,
            matrix_checks,
            docs,
            tests: Vec::new(),
            cycle_cuts: all_cycle_cuts
                .iter()
                .filter(|adv| adv.cycle.iter().any(|p| block_file_paths.contains(p.as_str())))
                .cloned()
                .collect(),
            forbid_summary,
            forbid_summary_en,
            impact_count,
            is_bus: bus_ids.contains(&b.id),
            port_code: port_codes.get(&b.id).cloned(),
            bus_ports,
            rel_x: 0.0,
            rel_y: 0.0,
            w: BLOCK_W,
            h: BLOCK_H,
            rect: UiRect {
                x: 0.0,
                y: 0.0,
                w: BLOCK_W,
                h: BLOCK_H,
            },
        });
    }
    blocks.sort_by(|a, b| a.zone.cmp(&b.zone).then_with(|| a.id.cmp(&b.id)));

    let mut zones = build_ui_zones(&spec.zones, &blocks);
    apply_layout(&mut zones, &mut blocks, saved_layout);

    let cycle_block_pairs = collect_cycle_block_pairs(&analysis.cycles, &file_map);
    let facade_bypass_pairs =
        collect_facade_bypass_pairs(&analysis.file_edges, &file_map, &block_map);
    let block_edges: Vec<UiBlockEdge> = analysis
        .block_edges
        .iter()
        .map(|e| {
            let has_violation = is_edge_violating(
                spec,
                &zone_map,
                &block_map,
                &cycle_block_pairs,
                &facade_bypass_pairs,
                &e.from,
                &e.to,
            );
            UiBlockEdge {
                from: e.from.clone(),
                to: e.to.clone(),
                redundant: e.redundant,
                has_violation,
                file_edge_count: e.file_edge_count,
                is_bus_edge: bus_ids.contains(&e.from) || bus_ids.contains(&e.to),
            }
        })
        .collect();

    let zone_edges = build_zone_edges(&block_edges, &block_map);
    let redundant_edge_count = block_edges
        .iter()
        .filter(|e| e.redundant && !e.has_violation)
        .count();
    let default_zoom = if blocks.len() > 40 {
        "system".to_string()
    } else {
        "city".to_string()
    };

    let docs = super::analyzer_docs::build_ui_docs(analysis);
    let lang = saved_layout.and_then(|l| l.lang.clone());
    let theme = saved_layout.and_then(|l| l.theme.clone());

    UiModel {
        project: spec.meta.project.clone(),
        default_zoom,
        read_only: false,
        lang,
        theme,
        max_file_lines: spec.rules.max_file_lines,
        file_count: analysis.report.file_count,
        block_count: analysis.report.block_count,
        red_count: analysis.report.red_count,
        yellow_count: analysis.report.yellow_count,
        redundant_edge_count,
        zones,
        blocks,
        block_edges,
        zone_edges,
        unmapped_files,
        matrices: spec.matrices.clone(),
        proposals: Vec::new(),
        docs,
        solutions: Vec::new(),
        flows: spec.flows.clone(),
        git_base_ref: None,
        findings: analysis.report.findings.clone(),
    }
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

pub(super) fn group_files_by_block<'a>(files: &'a [ObservedFile]) -> BTreeMap<&'a str, Vec<&'a ObservedFile>> {
    let mut map: BTreeMap<&'a str, Vec<&'a ObservedFile>> = BTreeMap::new();
    for f in files {
        if let Some(bid) = f.block_id.as_deref() {
            map.entry(bid).or_default().push(f);
        }
    }
    map
}

pub(super) fn collect_block_findings(
    all_findings: &[CheckFinding],
    block_id: &str,
    file_paths: &BTreeSet<&str>,
) -> Vec<CheckFinding> {
    all_findings
        .iter()
        .filter(|f| {
            f.block_id.as_deref() == Some(block_id)
                || f.path.as_deref().is_some_and(|p| file_paths.contains(p))
                || (f.rule == "cycle"
                    && f.message
                        .trim_start_matches("Cirkelberoende: ")
                        .split(" -> ")
                        .any(|seg| file_paths.contains(seg)))
        })
        .cloned()
        .collect()
}

pub(super) fn health_from_findings(findings: &[CheckFinding]) -> String {
    if findings.iter().any(|f| f.severity == Severity::Red) {
        "red".to_string()
    } else if findings.iter().any(|f| f.severity == Severity::Yellow) {
        "yellow".to_string()
    } else {
        "green".to_string()
    }
}

fn collect_block_symbols(block: &BlockSpec, files: &[&ObservedFile]) -> Vec<String> {
    let mut syms: BTreeSet<String> = block.symbols.iter().cloned().collect();
    for f in files {
        for s in &f.symbols {
            syms.insert(s.clone());
        }
        for r in &f.reexports {
            if let Some(name) = reexport_exported_name(r) {
                syms.insert(name.to_string());
            }
        }
    }
    syms.into_iter().collect()
}

fn collect_matrix_checks(matrices: &[MatrixSpec], block_id: &str) -> Vec<UiMatrixCheck> {
    let mut out = Vec::new();
    for m in matrices {
        for (cell_key, cell) in &m.cells {
            if cell.owner == block_id {
                out.push(UiMatrixCheck {
                    matrix_id: m.id.clone(),
                    cell: cell_key.clone(),
                    expect: cell.expect.clone(),
                    test: cell.test.clone(),
                });
            }
        }
    }
    out
}

fn build_ui_zones(zones: &[ZoneSpec], blocks: &[UiBlock]) -> Vec<UiZone> {
    let mut out = Vec::with_capacity(zones.len());
    for z in zones {
        let z_blocks: Vec<&UiBlock> = blocks.iter().filter(|b| b.zone == z.id).collect();
        let red_count = z_blocks
            .iter()
            .map(|b| b.findings.iter().filter(|f| f.severity == Severity::Red).count())
            .sum();
        let yellow_count = z_blocks
            .iter()
            .map(|b| b.findings.iter().filter(|f| f.severity == Severity::Yellow).count())
            .sum();
        let health = if red_count > 0 || z_blocks.iter().any(|b| b.health == "red") {
            "red"
        } else if yellow_count > 0 || z_blocks.iter().any(|b| b.health == "yellow") {
            "yellow"
        } else {
            "green"
        };
        let file_count = z_blocks.iter().map(|b| b.file_count).sum();
        out.push(UiZone {
            id: z.id.clone(),
            name: z.name.clone(),
            layer: z.layer,
            display: z.display.clone(),
            is_bus: z.display.as_deref() == Some("bus"),
            allowed_deps: z.allowed_deps.clone(),
            health: health.to_string(),
            block_count: z_blocks.len(),
            file_count,
            red_count,
            yellow_count,
            rect: UiRect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
        });
    }
    out.sort_by(|a, b| {
        a.is_bus
            .cmp(&b.is_bus)
            .then_with(|| b.layer.cmp(&a.layer))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

fn apply_layout(zones: &mut [UiZone], blocks: &mut [UiBlock], saved_layout: Option<&LayoutSpec>) {
    let mut zone_block_indices: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, b) in blocks.iter().enumerate() {
        zone_block_indices.entry(b.zone.clone()).or_default().push(idx);
    }

    let mut layer_zone_counts: BTreeMap<(bool, u32), usize> = BTreeMap::new();
    for z in zones.iter() {
        *layer_zone_counts.entry((z.is_bus, z.layer)).or_insert(0) += 1;
    }

    for zone in zones.iter_mut() {
        let indices = zone_block_indices.get(&zone.id).map(Vec::as_slice).unwrap_or(&[]);
        let count = indices.len();
        let alone_in_layer = layer_zone_counts
            .get(&(zone.is_bus, zone.layer))
            .copied()
            .unwrap_or(1)
            == 1;
        let cols = if count == 0 {
            1
        } else if zone.is_bus || (alone_in_layer && count <= 6) {
            count.clamp(1, 6)
        } else {
            (count as f64).sqrt().ceil().clamp(1.0, 8.0) as usize
        };
        let rows = if count == 0 { 1 } else { count.div_ceil(cols) };
        let grid_w = (cols as f64) * BLOCK_W + ((cols.saturating_sub(1)) as f64) * BLOCK_GAP_X;
        let min_w = (zone.name.len().max(16) as f64) * 9.0 + 130.0;
        zone.rect.w = (grid_w + 2.0 * ZONE_PAD_X).max(min_w);
        let grid_h = if count == 0 {
            BLOCK_H * 0.7
        } else {
            (rows as f64) * BLOCK_H + ((rows.saturating_sub(1)) as f64) * BLOCK_GAP_Y
        };
        zone.rect.h = ZONE_HEADER_H + grid_h + ZONE_PAD_BOTTOM;

        for (pos, &b_idx) in indices.iter().enumerate() {
            let col = pos % cols;
            let row = pos / cols;
            blocks[b_idx].rel_x = ZONE_PAD_X + (col as f64) * (BLOCK_W + BLOCK_GAP_X);
            blocks[b_idx].rel_y = ZONE_HEADER_H + (row as f64) * (BLOCK_H + BLOCK_GAP_Y);
        }
    }

    let mut rows_by_layer: BTreeMap<(bool, Reverse<u32>), Vec<usize>> = BTreeMap::new();
    for (idx, z) in zones.iter().enumerate() {
        rows_by_layer
            .entry((z.is_bus, Reverse(z.layer)))
            .or_default()
            .push(idx);
    }

    let mut max_row_w = 0.0_f64;
    let mut row_dims: Vec<(Vec<usize>, f64, f64)> = Vec::new();
    for (_, z_indices) in rows_by_layer {
        let sum_w: f64 = z_indices.iter().map(|&i| zones[i].rect.w).sum();
        let gaps = (z_indices.len().saturating_sub(1) as f64) * ZONE_GAP_X;
        let row_w = sum_w + gaps;
        let row_h = z_indices
            .iter()
            .map(|&i| zones[i].rect.h)
            .fold(0.0_f64, f64::max);
        max_row_w = max_row_w.max(row_w);
        row_dims.push((z_indices, row_w, row_h));
    }

    let mut cur_y = 40.0_f64;
    for (z_indices, row_w, row_h) in row_dims {
        let mut cur_x = 40.0 + ((max_row_w - row_w) * 0.5).max(0.0);
        for z_idx in z_indices {
            zones[z_idx].rect.x = cur_x;
            zones[z_idx].rect.y = cur_y;
            cur_x += zones[z_idx].rect.w + ZONE_GAP_X;
        }
        cur_y += row_h + LAYER_GAP_Y;
    }

    if let Some(layout) = saved_layout {
        for z in zones.iter_mut() {
            if let Some(pos) = layout.zones.get(&z.id) {
                if pos.x.is_finite() && pos.y.is_finite() {
                    z.rect.x = pos.x;
                    z.rect.y = pos.y;
                }
            }
        }
    }

    let zone_pos_map: BTreeMap<String, (f64, f64)> = zones
        .iter()
        .map(|z| (z.id.clone(), (z.rect.x, z.rect.y)))
        .collect();
    for b in blocks.iter_mut() {
        if let Some(&(zx, zy)) = zone_pos_map.get(&b.zone) {
            b.rect.x = zx + b.rel_x;
            b.rect.y = zy + b.rel_y;
        }
    }
}
