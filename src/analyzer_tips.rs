use super::analyzer_refs::{
    build_edges_by_target, file_reexports_symbol, find_references_fast, ContractUsage,
    ContractUsageStatus, SymbolRefIndex,
};
use super::analyzer_types::ArchitectureAnalysis;
use crate::schema::{ArchSpec, BlockSpec, BlockStatus, CheckFinding, ObservedFile, Severity};
use std::collections::{BTreeMap, BTreeSet};

const GENERIC_DUP_NAMES: &[&str] = &[
    "main", "init", "setup", "run", "start", "stop", "open", "close", "read", "write", "load",
    "save", "parse", "format", "render", "update", "reset", "clear", "check", "validate", "build",
    "create", "delete", "new", "default", "from", "into", "clone", "copy", "test", "Error",
    "Result", "Config", "Options", "State", "Context", "Handler", "Service", "Client", "Server",
    "App", "Main", "Index", "Props", "Theme",
];

pub(super) const ENTRYPOINT_SYMBOLS: &[&str] = &[
    "main",
    "Main",
    "Program",
    "App",
    "Startup",
    "BuildAvaloniaApp",
    "default",
    "__init__",
];

const ENTRYPOINT_FILENAMES: &[&str] = &[
    "main.rs",
    "lib.rs",
    "main.py",
    "__main__.py",
    "__init__.py",
    "program.cs",
    "app.cs",
    "app.axaml.cs",
    "index.ts",
    "index.js",
    "index.tsx",
    "index.jsx",
    "app.js",
    "main.ts",
];

pub(super) struct UsagesContext<'a> {
    edges_by_target: BTreeMap<&'a str, Vec<&'a super::analyzer_types::FileEdge>>,
    block_zone: BTreeMap<&'a str, &'a str>,
    ref_index: SymbolRefIndex<'a>,
}

pub(super) fn compute_contract_usage_for_file(
    analysis: &ArchitectureAnalysis,
    file: &ObservedFile,
    block: Option<&BlockSpec>,
    ctx: &UsagesContext<'_>,
) -> Vec<ContractUsage> {
    if file.contracts.is_empty() {
        return Vec::new();
    }
    let facade_path = block.and_then(|b| b.facade.as_deref());
    let is_facade_file = facade_path == Some(file.path.as_str());
    let facade_file = facade_path.and_then(|fp| analysis.files.iter().find(|f| f.path == fp));
    let is_entry_file = is_entrypoint_file(&file.path);

    let mut out = Vec::with_capacity(file.contracts.len());
    for c in &file.contracts {
        let refs = find_references_fast(
            analysis,
            &file.path,
            file.block_id.as_deref(),
            &c.name,
            &ctx.block_zone,
            &ctx.edges_by_target,
            &ctx.ref_index,
        );
        let ref_count = refs.len();
        let mut caller_set = BTreeSet::new();
        for r in &refs {
            if let Some(bid) = &r.block_id {
                caller_set.insert(bid.clone());
            }
        }
        let caller_blocks: Vec<String> = caller_set.into_iter().collect();

        let reexported_by_facade = facade_file.is_some_and(|ff| file_reexports_symbol(ff, &c.name));
        let declared_in_block = block.is_some_and(|b| b.symbols.iter().any(|s| s == &c.name));

        let allowed_unused =
            is_symbol_allowed_unused(&analysis.spec.rules.allow_unused, file.block_id.as_deref(), &c.name);

        let status = if ref_count > 0 {
            ContractUsageStatus::Used
        } else if is_facade_file || reexported_by_facade || declared_in_block {
            ContractUsageStatus::Facade
        } else if is_entry_file
            || matches!(c.kind, crate::schema::ContractKind::Index | crate::schema::ContractKind::Trigger)
            || ENTRYPOINT_SYMBOLS.contains(&c.name.as_str())
        {
            ContractUsageStatus::Entrypoint
        } else if allowed_unused {
            ContractUsageStatus::Allowed
        } else {
            ContractUsageStatus::PossiblyUnused
        };

        out.push(ContractUsage {
            name: c.name.clone(),
            line: c.line,
            ref_count,
            caller_blocks,
            status,
        });
    }
    out
}

pub(super) fn compute_usages_context<'a>(
    analysis: &'a ArchitectureAnalysis,
) -> UsagesContext<'a> {
    let edges_by_target = build_edges_by_target(&analysis.file_edges);
    let block_zone: BTreeMap<&str, &str> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b.zone.as_str()))
        .collect();
    let ref_index = SymbolRefIndex::build(&analysis.files);
    UsagesContext {
        edges_by_target,
        block_zone,
        ref_index,
    }
}

pub(super) fn check_possible_duplicates(
    spec: &ArchSpec,
    files: &[ObservedFile],
    findings: &mut BTreeSet<CheckFinding>,
) {
    let active_blocks: BTreeSet<&str> = spec
        .blocks
        .iter()
        .filter(|b| b.status == BlockStatus::Active)
        .map(|b| b.id.as_str())
        .collect();
    let allow_list: BTreeSet<&str> = spec
        .rules
        .allow_duplicate_symbols
        .iter()
        .map(String::as_str)
        .collect();

    let mut occurrences: BTreeMap<String, BTreeMap<String, (String, usize)>> = BTreeMap::new();
    for f in files {
        let Some(bid) = f.block_id.as_deref() else {
            continue;
        };
        if !active_blocks.contains(bid) {
            continue;
        }
        for c in &f.contracts {
            if c.kind == crate::schema::ContractKind::Const
                || c.name.chars().count() < 4
                || GENERIC_DUP_NAMES.contains(&c.name.as_str())
            {
                continue;
            }
            if allow_list.contains(c.name.as_str())
                || allow_list.contains(format!("{bid}:{}", c.name).as_str())
            {
                continue;
            }
            if file_reexports_symbol(f, &c.name) {
                continue;
            }
            occurrences
                .entry(c.name.clone())
                .or_default()
                .entry(bid.to_string())
                .or_insert_with(|| (f.path.clone(), c.line));
        }
    }

    for (sym_name, by_block) in occurrences {
        if by_block.len() < 2 {
            continue;
        }
        let block_list: Vec<String> = by_block.keys().cloned().collect();
        let first_loc = by_block.values().next().map(|(p, _)| p.clone());
        let first_bid = block_list.first().cloned();
        let locs: Vec<String> = by_block
            .iter()
            .map(|(bid, (path, line))| format!("{bid} ({path}:{line})"))
            .collect();
        findings.insert(CheckFinding {
            severity: Severity::Yellow,
            rule: "possible_duplicate".to_string(),
            message: format!(
                "Möjlig dubblettsymbol '{sym_name}' i flera klossar: {}",
                locs.join(", ")
            ),
            path: first_loc,
            block_id: first_bid,
        });
    }
}

pub(super) fn is_symbol_allowed_unused(
    allow_list: &[String],
    block_id: Option<&str>,
    sym_name: &str,
) -> bool {
    let scoped = block_id.map(|bid| format!("{bid}::{sym_name}"));
    allow_list.iter().any(|entry| {
        let e = entry.trim();
        e == sym_name || scoped.as_deref() == Some(e)
    })
}

pub(super) fn is_entrypoint_file(path: &str) -> bool {
    let fname = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    ENTRYPOINT_FILENAMES.contains(&fname.as_str())
}
