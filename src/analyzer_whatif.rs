use super::analyzer_path::{check_path, compute_impact};
use super::analyzer_tests_map::compute_block_tests;
use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis, BlockEdge};
use crate::schema::{
    localize_finding_msg, localize_path_reason, normalize_rel_path, tr, ArchSpec, BlockSpec,
    CheckFinding, Lang, ObservedDoc, ObservedFile, ObservedTestFile, Severity,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type EvalFn = fn(
    &ArchSpec,
    &[ObservedFile],
    &[ObservedDoc],
    &[String],
    bool,
) -> Result<ArchitectureAnalysis, AnalyzerError>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum WhatIfOp {
    MoveBlock { block: String, to_zone: String },
    AddEdge { from: String, to: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WhatIfReport {
    pub ok: bool,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op: Option<WhatIfOp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_zone: Option<String>,
    pub delta_red: isize,
    pub delta_yellow: isize,
    pub new_findings: Vec<String>,
    pub resolved_findings: Vec<String>,
    pub affected_blocks: Vec<String>,
    pub affected_tests: Vec<String>,
    pub new_cycles: Vec<String>,
}

pub(super) fn simulate_whatif_with(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    op: &WhatIfOp,
    lang: Lang,
    eval_fn: EvalFn,
) -> Result<WhatIfReport, AnalyzerError> {
    let mut sim_spec = analysis.spec.clone();
    let mut sim_files = analysis.files.clone();
    let unindexed_docs: Vec<String> = analysis
        .report
        .findings
        .iter()
        .filter(|f| f.rule == "orphan_doc")
        .filter_map(|f| f.path.clone())
        .collect();
    let before_findings: BTreeSet<String> = analysis
        .report
        .findings
        .iter()
        .map(|f| format_finding_key(f, lang))
        .collect();
    let before_cycles: BTreeSet<String> = analysis.cycles.iter().map(|c| c.join(" -> ")).collect();

    let (op_desc, from_zone_opt, seed_blocks, fallback_edge) = match op {
        WhatIfOp::MoveBlock { block, to_zone } => {
            let (block_id, zone_id) = (block.trim(), to_zone.trim());
            if !sim_spec.zones.iter().any(|z| z.id == zone_id) {
                return Err(AnalyzerError::new(tr(lang, "err.unknown_zone", &[("zone", zone_id)])));
            }
            let Some(blk) = sim_spec.blocks.iter_mut().find(|b| b.id == block_id) else {
                return Err(AnalyzerError::new(tr(lang, "err.unknown_block", &[("block", block_id)])));
            };
            let from_zone = std::mem::replace(&mut blk.zone, zone_id.to_string());
            let desc = tr(lang, "whatif.op_move_desc", &[("block", block_id), ("from_zone", &from_zone), ("to_zone", zone_id)]);
            (desc, Some(from_zone), vec![block_id.to_string()], None)
        }
        WhatIfOp::AddEdge { from, to } => {
            let (from_id, to_id) = (from.trim(), to.trim());
            let Some(from_blk) = sim_spec.blocks.iter().find(|b| b.id == from_id).cloned() else {
                return Err(AnalyzerError::new(tr(lang, "err.unknown_block", &[("block", from_id)])));
            };
            let Some(to_blk) = sim_spec.blocks.iter().find(|b| b.id == to_id).cloned() else {
                return Err(AnalyzerError::new(tr(lang, "err.unknown_block", &[("block", to_id)])));
            };
            let pair = inject_synthetic_edge(&sim_spec, &mut sim_files, &from_blk, &to_blk);
            let desc = tr(lang, "whatif.op_edge_desc", &[("from", from_id), ("to", to_id)]);
            (desc, None, vec![from_id.to_string(), to_id.to_string()], Some((from_id.to_string(), to_id.to_string(), pair)))
        }
    };

    let mut sim_analysis = eval_fn(
        &sim_spec,
        &sim_files,
        &analysis.docs,
        &unindexed_docs,
        analysis.report.strict,
    )?;

    let mut after_findings: BTreeSet<String> = sim_analysis
        .report
        .findings
        .iter()
        .map(|f| format_finding_key(f, lang))
        .collect();
    let mut after_cycles: BTreeSet<String> =
        sim_analysis.cycles.iter().map(|c| c.join(" -> ")).collect();
    let mut extra_red = 0isize;

    if let Some((from_id, to_id, injected_pair)) = fallback_edge {
        let edge_exists = injected_pair.is_some_and(|(ff, tf)| {
            sim_analysis
                .file_edges
                .iter()
                .any(|e| e.from == ff && e.to == tf)
        });
        if !edge_exists && from_id != to_id {
            // Fallback för tomma/planerade klossar eller tvärspråkliga kanter utan AST-import.
            let decision = check_path(analysis, &from_id, &to_id)?;
            for reason in &decision.reasons {
                let detail = localize_path_reason(lang, &reason.rule, &reason.detail);
                let msg = format!(
                    "RED [{}] {from_id}: {from_id} -> {to_id}: {detail}",
                    reason.rule
                );
                if !before_findings.contains(&msg) && after_findings.insert(msg) {
                    extra_red += 1;
                }
                if reason.rule == "cycle" {
                    after_cycles.insert(format!("{from_id} -> {to_id}"));
                }
            }
            sim_analysis.block_edges.push(BlockEdge {
                from: from_id,
                to: to_id,
                redundant: false,
                file_edge_count: 1,
            });
            sim_analysis.block_edges.sort();
            sim_analysis.block_edges.dedup();
        }
    }

    let new_findings: Vec<String> = after_findings.difference(&before_findings).cloned().collect();
    let resolved_findings: Vec<String> = before_findings.difference(&after_findings).cloned().collect();
    let new_cycles: Vec<String> = after_cycles.difference(&before_cycles).cloned().collect();
    let delta_red =
        (sim_analysis.report.red_count as isize + extra_red) - analysis.report.red_count as isize;
    let delta_yellow =
        sim_analysis.report.yellow_count as isize - analysis.report.yellow_count as isize;
    let ok = delta_red <= 0 && (sim_analysis.spec.rules.allow_cycles || new_cycles.is_empty());

    let affected_blocks = collect_affected_blocks(
        analysis,
        &sim_analysis,
        &seed_blocks,
        &before_findings,
        &after_findings,
        &new_cycles,
    );
    let affected_tests = collect_affected_tests(&sim_analysis, test_files, &affected_blocks);
    let (dr, dy, cyc_count) = (format!("{delta_red:+}"), format!("{delta_yellow:+}"), new_cycles.len().to_string());
    let summary = tr(lang, "whatif.summary", &[("op", &op_desc), ("delta_red", &dr), ("delta_yellow", &dy), ("cycles", &cyc_count)]);
    Ok(WhatIfReport {
        ok,
        summary,
        op: Some(op.clone()),
        from_zone: from_zone_opt,
        delta_red,
        delta_yellow,
        new_findings,
        resolved_findings,
        affected_blocks,
        affected_tests,
        new_cycles,
    })
}

fn format_finding_key(f: &CheckFinding, lang: Lang) -> String {
    let sev = match f.severity {
        Severity::Red => "RED",
        Severity::Yellow => "YELLOW",
        Severity::Info => "INFO",
    };
    let target = f.path.as_deref().or(f.block_id.as_deref()).unwrap_or("-");
    let msg = localize_finding_msg(lang, &f.rule, &f.message);
    format!("{sev} [{}] {target}: {msg}", f.rule)
}

fn pick_block_file(files: &[ObservedFile], block: &BlockSpec) -> Option<usize> {
    if let Some(fac) = &block.facade {
        let norm_fac = normalize_rel_path(fac);
        if let Some(idx) = files.iter().position(|f| f.path == norm_fac) {
            return Some(idx);
        }
    }
    files
        .iter()
        .enumerate()
        .filter(|(_, f)| f.block_id.as_deref() == Some(block.id.as_str()))
        .min_by(|(_, a), (_, b)| a.path.cmp(&b.path))
        .map(|(idx, _)| idx)
}

fn inject_synthetic_edge(
    spec: &ArchSpec,
    files: &mut [ObservedFile],
    from_blk: &BlockSpec,
    to_blk: &BlockSpec,
) -> Option<(String, String)> {
    let from_idx = pick_block_file(files, from_blk)?;
    let to_idx = pick_block_file(files, to_blk)?;
    let (from_path, to_path) = (files[from_idx].path.clone(), files[to_idx].path.clone());
    if from_path == to_path {
        return Some((from_path, to_path));
    }
    let (from_lang, to_lang) = (detect_lang(&files[from_idx]), detect_lang(&files[to_idx]));
    let synthetic = if to_lang == Some("sql") {
        files[to_idx]
            .modules
            .iter()
            .find(|m| matches!(m.path_attr.as_deref(), Some("sql_table" | "sql_view")))
            .map(|m| format!("sql_ref::{}", m.name))
    } else if from_lang == Some("rust") && to_lang == Some("rust") {
        synthesize_rust_import(spec, files, &from_path, &to_path)
    } else if from_lang == Some("python") && to_lang == Some("python") {
        synthesize_python_import(&from_path, &to_path)
    } else if matches!(from_lang, Some("typescript" | "javascript"))
        && matches!(to_lang, Some("typescript" | "javascript"))
    {
        Some(relative_module_path(&from_path, &to_path))
    } else if matches!(from_lang, Some("csharp" | "axaml")) && to_lang == Some("csharp") {
        synthesize_csharp_import(&files[to_idx])
    } else {
        None
    };
    if let Some(imp) = synthetic {
        files[from_idx].imports.push(imp);
    }
    Some((from_path, to_path))
}

fn detect_lang(file: &ObservedFile) -> Option<&'static str> {
    if let Some(lang) = file.language.as_deref() {
        return match lang {
            "rust" => Some("rust"),
            "python" => Some("python"),
            "typescript" => Some("typescript"),
            "javascript" => Some("javascript"),
            "csharp" => Some("csharp"),
            "axaml" => Some("axaml"),
            "sql" => Some("sql"),
            _ => None,
        };
    }
    let lower = file.path.to_ascii_lowercase();
    if lower.ends_with(".rs") { Some("rust") }
    else if lower.ends_with(".py") { Some("python") }
    else if lower.ends_with(".cs") { Some("csharp") }
    else if lower.ends_with(".axaml") { Some("axaml") }
    else if lower.ends_with(".sql") { Some("sql") }
    else if [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs", ".d.ts"]
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        Some("typescript")
    } else {
        None
    }
}

fn synthesize_rust_import(
    spec: &ArchSpec,
    files: &[ObservedFile],
    from_path: &str,
    to_path: &str,
) -> Option<String> {
    let rs_map: BTreeMap<&str, &ObservedFile> = files
        .iter()
        .filter(|f| detect_lang(f) == Some("rust"))
        .map(|f| (f.path.as_str(), f))
        .collect();
    let mut file_to_crate: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    let mut crate_names: BTreeMap<usize, String> = BTreeMap::new();
    let mut roots: Vec<(String, bool)> = rs_map
        .keys()
        .filter_map(|p| {
            if *p == "src/lib.rs" || p.ends_with("/src/lib.rs") || *p == "lib.rs" {
                Some(((*p).to_string(), true))
            } else if *p == "src/main.rs" || p.ends_with("/src/main.rs") || *p == "main.rs" {
                Some(((*p).to_string(), false))
            } else {
                None
            }
        })
        .collect();
    roots.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let (mut next_id, mut lib_dirs) = (0usize, BTreeMap::new());
    for (root, is_lib) in roots {
        let cid = next_id;
        next_id += 1;
        if is_lib {
            crate_names.insert(cid, infer_crate_name(&root, &spec.meta.project));
            if let Some((dir, _)) = root.rsplit_once('/') {
                lib_dirs.insert(dir.to_string(), cid);
            }
        }
        let mut visited = BTreeSet::new();
        walk_rs_mods(cid, &root, Vec::new(), &rs_map, &mut file_to_crate, &mut visited);
    }

    let mut fallback_dirs: BTreeMap<String, usize> = BTreeMap::new();
    for path in rs_map.keys() {
        if file_to_crate.contains_key(*path) {
            continue;
        }
        let src_dir = if let Some(idx) = path.find("/src/") {
            path[..idx + 4].to_string()
        } else if path.starts_with("src/") {
            "src".to_string()
        } else {
            path.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_else(|| ".".to_string())
        };
        let cid = *lib_dirs.get(&src_dir).unwrap_or_else(|| {
            fallback_dirs.entry(src_dir.clone()).or_insert_with(|| {
                let id = next_id;
                next_id += 1;
                id
            })
        });
        let rel = if src_dir == "." { *path } else { path.strip_prefix(&format!("{src_dir}/")).unwrap_or(*path) };
        let mut segs: Vec<String> = rel.strip_suffix(".rs").unwrap_or(rel).split('/').filter(|s| !s.is_empty()).map(str::to_string).collect();
        if segs.last().map(String::as_str) == Some("mod") {
            segs.pop();
        }
        file_to_crate.insert((*path).to_string(), (cid, segs));
    }

    let (from_cid, _) = file_to_crate.get(from_path)?;
    let (to_cid, to_mods) = file_to_crate.get(to_path)?;
    if to_mods.is_empty() { return None; }
    if from_cid == to_cid {
        Some(format!("crate::{}", to_mods.join("::")))
    } else {
        Some(format!("{}::{}", crate_names.get(to_cid)?, to_mods.join("::")))
    }
}

fn walk_rs_mods(
    cid: usize,
    file_path: &str,
    mod_path: Vec<String>,
    rs_map: &BTreeMap<&str, &ObservedFile>,
    file_to_crate: &mut BTreeMap<String, (usize, Vec<String>)>,
    visited: &mut BTreeSet<String>,
) {
    if !visited.insert(file_path.to_string()) { return; }
    file_to_crate.entry(file_path.to_string()).or_insert_with(|| (cid, mod_path.clone()));
    let Some(file) = rs_map.get(file_path) else { return; };
    let dir = file_path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let fname = file_path.rsplit('/').next().unwrap_or(file_path);
    let stem = fname.strip_suffix(".rs").unwrap_or(fname);
    let is_root = matches!(fname, "lib.rs" | "main.rs" | "mod.rs");

    for decl in &file.modules {
        let sub = if is_root { dir.to_string() } else if dir.is_empty() { stem.to_string() } else { format!("{dir}/{stem}") };
        let child = if let Some(attr) = decl.path_attr.as_deref() {
            let direct = join_rel(dir, attr);
            if rs_map.contains_key(direct.as_str()) {
                Some(direct)
            } else if !is_root {
                let nested = join_rel(&sub, attr);
                rs_map.contains_key(nested.as_str()).then_some(nested)
            } else {
                None
            }
        } else {
            [
                join_rel(&sub, &format!("{}.rs", decl.name)),
                join_rel(&sub, &format!("{}/mod.rs", decl.name)),
                join_rel(dir, &format!("{}.rs", decl.name)),
            ]
            .into_iter()
            .find(|c| rs_map.contains_key(c.as_str()))
        };
        if let Some(child_path) = child {
            let mut next_mods = mod_path.clone();
            next_mods.push(decl.name.clone());
            walk_rs_mods(cid, &child_path, next_mods, rs_map, file_to_crate, visited);
        }
    }
}

fn infer_crate_name(lib_path: &str, project_name: &str) -> String {
    let raw = lib_path
        .strip_suffix("/src/lib.rs")
        .and_then(|s| s.rsplit('/').next())
        .filter(|s| !s.is_empty())
        .unwrap_or(project_name);
    raw.trim().to_lowercase().chars().map(|c| if c == '-' || c == ' ' { '_' } else { c }).collect()
}

fn synthesize_python_import(from_path: &str, to_path: &str) -> Option<String> {
    let from_dir = from_path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let from_segs: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let mut to_segs: Vec<&str> = to_path.strip_suffix(".py")?.split('/').filter(|s| !s.is_empty()).collect();
    if to_segs.last() == Some(&"__init__") { to_segs.pop(); }
    let common = from_segs.iter().zip(to_segs.iter()).take_while(|(a, b)| a == b).count();
    let dots = ".".repeat(from_segs.len().saturating_sub(common) + 1);
    Some(format!("{dots}{}", to_segs[common..].join(".")))
}

fn relative_module_path(from_path: &str, to_path: &str) -> String {
    let from_dir = from_path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let from_segs: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let to_segs: Vec<&str> = to_path.split('/').filter(|s| !s.is_empty()).collect();
    let common = from_segs.iter().zip(to_segs.iter()).take_while(|(a, b)| a == b).count();
    let mut parts = vec![".."; from_segs.len().saturating_sub(common)];
    parts.extend_from_slice(&to_segs[common..]);
    let joined = parts.join("/");
    if joined.starts_with("..") { joined } else { format!("./{joined}") }
}

fn synthesize_csharp_import(to_file: &ObservedFile) -> Option<String> {
    let ns = to_file.modules.iter().find(|m| m.path_attr.as_deref() == Some("cs_ns")).map(|m| m.name.as_str());
    let sym = to_file.symbols.first().map(String::as_str);
    match (ns, sym) {
        (Some(n), Some(s)) if !n.is_empty() => Some(format!("ref::{n}.{s}")),
        (_, Some(s)) => Some(format!("type::{s}")),
        (Some(n), None) if !n.is_empty() => Some(format!("using::{n}")),
        _ => None,
    }
}

fn join_rel(base_dir: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = if base_dir.is_empty() || base_dir == "." {
        Vec::new()
    } else {
        base_dir.split('/').filter(|s| !s.is_empty() && *s != ".").collect()
    };
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => { parts.pop(); }
            other => parts.push(other),
        }
    }
    if parts.is_empty() { ".".to_string() } else { normalize_rel_path(&parts.join("/")) }
}

fn collect_affected_blocks(
    before: &ArchitectureAnalysis,
    after: &ArchitectureAnalysis,
    seed_blocks: &[String],
    before_findings: &BTreeSet<String>,
    after_findings: &BTreeSet<String>,
    new_cycles: &[String],
) -> Vec<String> {
    let mut affected = BTreeSet::new();
    for seed in seed_blocks {
        affected.insert(seed.clone());
        for edge in &before.block_edges {
            if edge.from == *seed { affected.insert(edge.to.clone()); }
            else if edge.to == *seed { affected.insert(edge.from.clone()); }
        }
        if let Ok(impact) = compute_impact(after, seed, None) {
            affected.extend(impact.direct);
            affected.extend(impact.indirect.into_iter().map(|e| e.id));
        }
    }
    for f in before_findings.symmetric_difference(after_findings) {
        if let Some(target) = f.split("] ").nth(1).and_then(|s| s.split(": ").next()) {
            if after.spec.blocks.iter().any(|b| b.id == target) {
                affected.insert(target.to_string());
            } else if let Some(bid) = after.files.iter().find(|fl| fl.path == target).and_then(|fl| fl.block_id.as_ref()) {
                affected.insert(bid.clone());
            }
        }
    }
    let file_block: BTreeMap<&str, &str> = after
        .files
        .iter()
        .filter_map(|f| Some((f.path.as_str(), f.block_id.as_deref()?)))
        .collect();
    for cyc in new_cycles {
        for part in cyc.split(" -> ") {
            if let Some(bid) = file_block.get(part) {
                affected.insert((*bid).to_string());
            }
        }
    }
    affected.into_iter().collect()
}

fn collect_affected_tests(
    analysis: &ArchitectureAnalysis,
    test_files: &[ObservedTestFile],
    affected_blocks: &[String],
) -> Vec<String> {
    if test_files.is_empty() && analysis.spec.matrices.is_empty() { return Vec::new(); }
    let block_tests = compute_block_tests(analysis, test_files);
    let mut out = BTreeSet::new();
    for bid in affected_blocks {
        if let Some(links) = block_tests.get(bid) {
            out.extend(links.iter().map(|l| l.path.clone()));
        }
    }
    out.into_iter().collect()
}
