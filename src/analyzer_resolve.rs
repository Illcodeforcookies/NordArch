use super::analyzer_resolve_py::PyIndex;
use super::analyzer_resolve_rs::RsIndex;
use super::analyzer_types::{EdgeKind, FileEdge};
use crate::schema::{ArchSpec, ObservedFile, ReexportRef};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn build_file_edges(spec: &ArchSpec, files: &[ObservedFile]) -> Vec<FileEdge> {
    let file_map: BTreeMap<&str, &ObservedFile> =
        files.iter().map(|f| (f.path.as_str(), f)).collect();
    let py_index = PyIndex::build(spec, files);
    let rs_index = RsIndex::build(spec, files);

    let mut edges: BTreeSet<FileEdge> = BTreeSet::new();

    for file in files {
        match detect_language(file) {
            Some("python") => collect_python_edges(file, &file_map, &py_index, &mut edges),
            Some("rust") => collect_rust_edges(file, &file_map, &rs_index, &mut edges),
            _ => {}
        }
    }

    edges.into_iter().collect()
}

pub(super) fn reexport_exported_name(reexp: &ReexportRef) -> Option<&str> {
    if let Some(alias) = reexp.alias.as_deref() {
        return Some(alias);
    }
    if let Some(sym) = reexp.symbol.as_deref() {
        if sym == "*" {
            return None;
        }
        return Some(sym);
    }
    reexp
        .source
        .rsplit(['.', ':'])
        .find(|seg| !seg.is_empty())
}

fn detect_language(file: &ObservedFile) -> Option<&str> {
    if let Some(lang) = file.language.as_deref() {
        return Some(lang);
    }
    if file.path.ends_with(".py") {
        Some("python")
    } else if file.path.ends_with(".rs") {
        Some("rust")
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn record_import_and_reexports<F>(
    from_path: &str,
    direct_file: &str,
    sym_opt: Option<&str>,
    direct_kind: EdgeKind,
    skip_ancestor_namespace_hop: bool,
    file_map: &BTreeMap<&str, &ObservedFile>,
    resolve_step: &F,
    edges: &mut BTreeSet<FileEdge>,
) where
    F: Fn(&str, &ReexportRef) -> Option<(String, Option<String>)>,
{
    if sym_opt.is_none()
        || file_map
            .get(direct_file)
            .is_none_or(|f| f.reexports.is_empty())
    {
        if direct_file != from_path {
            edges.insert(FileEdge {
                from: from_path.to_string(),
                to: direct_file.to_string(),
                via_reexport: Vec::new(),
                kind: direct_kind,
            });
        }
        return;
    }

    let mut visited = BTreeSet::new();
    visited.insert((from_path.to_string(), sym_opt.unwrap_or_default().to_string()));
    let origins = resolve_reexport_origins(direct_file, sym_opt, file_map, resolve_step, &mut visited);
    let resolved_elsewhere = origins.iter().any(|(_, via)| !via.is_empty());

    // Behåll direktkanten till mellanhanden — utom när en barnmodul i samma Rust-crate
    // bara passerar sin egen föräldermoduls (`lib.rs`/`mod.rs`) pub use-namnrymd till syskon/sig själv.
    if direct_file != from_path && !(skip_ancestor_namespace_hop && resolved_elsewhere) {
        edges.insert(FileEdge {
            from: from_path.to_string(),
            to: direct_file.to_string(),
            via_reexport: Vec::new(),
            kind: direct_kind,
        });
    }

    for (origin, mut via) in origins {
        if origin == from_path || via.is_empty() {
            continue;
        }
        if skip_ancestor_namespace_hop && via.first().is_some_and(|m| m == direct_file) {
            via.remove(0);
        }
        edges.insert(FileEdge {
            from: from_path.to_string(),
            to: origin,
            via_reexport: via,
            kind: EdgeKind::ReexportResolved,
        });
    }
}

fn collect_python_edges(
    file: &ObservedFile,
    file_map: &BTreeMap<&str, &ObservedFile>,
    py_index: &PyIndex,
    edges: &mut BTreeSet<FileEdge>,
) {
    for raw_imp in &file.imports {
        let Some((direct_file, sym_opt)) = py_index.resolve_import(&file.path, raw_imp) else {
            continue;
        };
        record_import_and_reexports(
            &file.path,
            &direct_file,
            sym_opt.as_deref(),
            EdgeKind::DirectImport,
            false,
            file_map,
            &|cur, reexp| resolve_py_reexport(cur, reexp, py_index),
            edges,
        );
    }
}

fn collect_rust_edges(
    file: &ObservedFile,
    file_map: &BTreeMap<&str, &ObservedFile>,
    rs_index: &RsIndex,
    edges: &mut BTreeSet<FileEdge>,
) {
    for raw_imp in &file.imports {
        let Some((direct_file, sym_opt)) = rs_index.resolve_path(&file.path, raw_imp) else {
            continue;
        };
        let skip_hop = rs_index.same_crate(&file.path, &direct_file)
            && rs_index.is_mod_ancestor(&direct_file, &file.path);
        record_import_and_reexports(
            &file.path,
            &direct_file,
            sym_opt.as_deref(),
            EdgeKind::DirectImport,
            skip_hop,
            file_map,
            &|cur, reexp| resolve_rs_reexport(cur, reexp, rs_index),
            edges,
        );
    }

    for reexp in &file.reexports {
        let Some((direct_file, sym_opt)) = resolve_rs_reexport(&file.path, reexp, rs_index) else {
            continue;
        };
        if direct_file == file.path {
            continue;
        }
        // Crate-rot/föräldermodul som enbart exponerar sin egen barnmodul i samma crate (`lib.rs` -> `vec3.rs`)
        // är ren namnrymdsexponering (även när barnen ligger i separata klossar) och skapar ingen falsk cirkelkant.
        if rs_index.same_crate(&file.path, &direct_file)
            && rs_index.is_mod_ancestor(&file.path, &direct_file)
        {
            continue;
        }

        record_import_and_reexports(
            &file.path,
            &direct_file,
            sym_opt.as_deref(),
            EdgeKind::ReexportLink,
            false,
            file_map,
            &|cur, r| resolve_rs_reexport(cur, r, rs_index),
            edges,
        );
    }
}

fn resolve_py_reexport(
    current_file: &str,
    reexp: &ReexportRef,
    py_index: &PyIndex,
) -> Option<(String, Option<String>)> {
    let query = match &reexp.symbol {
        Some(sym) => format!("{}::{sym}", reexp.source),
        None => reexp.source.clone(),
    };
    py_index.resolve_import(current_file, &query)
}

fn resolve_rs_reexport(
    current_file: &str,
    reexp: &ReexportRef,
    rs_index: &RsIndex,
) -> Option<(String, Option<String>)> {
    let query = match &reexp.symbol {
        Some(sym) => format!("{}::{sym}", reexp.source),
        None => reexp.source.clone(),
    };
    rs_index.resolve_path(current_file, &query)
}

fn resolve_reexport_origins<F>(
    target_path: &str,
    symbol_opt: Option<&str>,
    file_map: &BTreeMap<&str, &ObservedFile>,
    resolve_step: &F,
    visited: &mut BTreeSet<(String, String)>,
) -> Vec<(String, Vec<String>)>
where
    F: Fn(&str, &ReexportRef) -> Option<(String, Option<String>)>,
{
    let Some(sym) = symbol_opt else {
        return vec![(target_path.to_string(), Vec::new())];
    };
    let Some(target_file) = file_map.get(target_path) else {
        return vec![(target_path.to_string(), Vec::new())];
    };
    if sym != "*" && target_file.symbols.iter().any(|s| s == sym) {
        return vec![(target_path.to_string(), Vec::new())];
    }

    let visit_key = (target_path.to_string(), sym.to_string());
    if !visited.insert(visit_key) {
        return vec![(target_path.to_string(), Vec::new())];
    }

    let mut out = Vec::new();
    for reexp in &target_file.reexports {
        if !reexport_matches_symbol(reexp, sym) {
            continue;
        }
        let Some((next_file, next_sym)) = resolve_step(target_path, reexp) else {
            continue;
        };
        let forwarded_sym = if reexp.symbol.as_deref() == Some("*") {
            Some(sym.to_string())
        } else {
            next_sym
        };
        let sub_origins = resolve_reexport_origins(
            &next_file,
            forwarded_sym.as_deref(),
            file_map,
            resolve_step,
            visited,
        );
        for (orig, mut sub_via) in sub_origins {
            let mut chain = vec![target_path.to_string()];
            chain.append(&mut sub_via);
            out.push((orig, chain));
        }
    }

    if out.is_empty() {
        vec![(target_path.to_string(), Vec::new())]
    } else {
        out
    }
}

fn reexport_matches_symbol(reexp: &ReexportRef, wanted: &str) -> bool {
    if wanted == "*" || reexp.symbol.as_deref() == Some("*") {
        return true;
    }
    reexport_exported_name(reexp) == Some(wanted)
}
