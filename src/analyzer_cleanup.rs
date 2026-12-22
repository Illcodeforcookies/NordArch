use super::analyzer_refs::{contract_kind_str, ContractUsageStatus};
use super::analyzer_tips::{
    compute_contract_usage_for_file, compute_usages_context, is_entrypoint_file, ENTRYPOINT_SYMBOLS,
};
use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{normalize_allow_unused_key, BlockSpec, BlockStatus, ObservedFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const EXTRA_ENTRY_FILENAMES: &[&str] = &[
    "mod.rs",
    "setup.py",
    "conftest.py",
    "assemblyinfo.cs",
    "globalusings.cs",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnusedFileCandidate {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    pub lines: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub allow_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnusedSymbolCandidate {
    pub name: String,
    pub kind: String,
    pub path: String,
    pub line: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    pub signature: String,
    pub allow_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeprecatedBlockStatus {
    pub id: String,
    pub zone: String,
    pub file_count: usize,
    pub caller_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub callers: Vec<String>,
    pub ready_to_delete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CleanupReport {
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_filter: Option<String>,
    pub unused_file_count: usize,
    pub unused_symbol_count: usize,
    pub deprecated_block_count: usize,
    pub suppressed_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unused_files: Vec<UnusedFileCandidate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unused_symbols: Vec<UnusedSymbolCandidate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deprecated_blocks: Vec<DeprecatedBlockStatus>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_unused: Vec<String>,
}

pub fn compute_cleanup_report(
    analysis: &ArchitectureAnalysis,
    zone_filter: Option<&str>,
    block_filter: Option<&str>,
) -> Result<CleanupReport, AnalyzerError> {
    let zone_filter = zone_filter.map(str::trim).filter(|s| !s.is_empty());
    let block_filter = block_filter.map(str::trim).filter(|s| !s.is_empty());

    if let Some(zf) = zone_filter {
        if !analysis.spec.zones.iter().any(|z| z.id == zf) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zf}'.")));
        }
    }
    if let Some(bf) = block_filter {
        if !analysis.spec.blocks.iter().any(|b| b.id == bf) {
            return Err(AnalyzerError::new(format!("Okänd byggkloss: '{bf}'.")));
        }
    }

    let block_map: BTreeMap<&str, &BlockSpec> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b))
        .collect();
    let incoming_targets = collect_incoming_targets(analysis);
    let allow_set: BTreeSet<String> = analysis
        .spec
        .rules
        .allow_unused
        .iter()
        .map(|s| normalize_allow_unused_key(s).unwrap_or_else(|| s.trim().to_string()))
        .collect();

    let mut suppressed_count = 0usize;
    let mut unused_files: Vec<UnusedFileCandidate> = Vec::new();
    let mut flagged_unused_files: BTreeSet<&str> = BTreeSet::new();

    for f in &analysis.files {
        let block = f.block_id.as_deref().and_then(|bid| block_map.get(bid).copied());
        let zone_id = block.map(|b| b.zone.as_str());
        if !matches_scope(f.block_id.as_deref(), zone_id, zone_filter, block_filter) {
            continue;
        }
        if block.is_some_and(|b| b.status == BlockStatus::Planned) {
            continue;
        }
        if incoming_targets.contains(f.path.as_str()) {
            continue;
        }
        if block.is_some_and(|b| b.facade.as_deref() == Some(f.path.as_str())) {
            continue;
        }
        if is_cleanup_ignored_file(f) {
            continue;
        }
        if allow_set.contains(f.path.as_str()) {
            flagged_unused_files.insert(f.path.as_str());
            suppressed_count += 1;
            continue;
        }
        flagged_unused_files.insert(f.path.as_str());
        unused_files.push(UnusedFileCandidate {
            path: f.path.clone(),
            block_id: f.block_id.clone(),
            zone_id: zone_id.map(str::to_string),
            lines: f.lines,
            language: f.language.clone(),
            allow_key: f.path.clone(),
        });
    }

    let usages_ctx = compute_usages_context(analysis);
    let mut unused_symbols: Vec<UnusedSymbolCandidate> = Vec::new();

    for f in &analysis.files {
        if flagged_unused_files.contains(f.path.as_str()) {
            continue;
        }
        let block = f.block_id.as_deref().and_then(|bid| block_map.get(bid).copied());
        let zone_id = block.map(|b| b.zone.as_str());
        if !matches_scope(f.block_id.as_deref(), zone_id, zone_filter, block_filter) {
            continue;
        }
        if block.is_some_and(|b| b.status == BlockStatus::Planned) {
            continue;
        }
        let usages = compute_contract_usage_for_file(analysis, f, block, &usages_ctx);
        for (c, u) in f.contracts.iter().zip(usages.iter()) {
            match u.status {
                ContractUsageStatus::Allowed => {
                    suppressed_count += 1;
                }
                ContractUsageStatus::PossiblyUnused => {
                    let allow_key = match &f.block_id {
                        Some(bid) => format!("{bid}::{}", c.name),
                        None => c.name.clone(),
                    };
                    unused_symbols.push(UnusedSymbolCandidate {
                        name: c.name.clone(),
                        kind: contract_kind_str(c.kind).to_string(),
                        path: f.path.clone(),
                        line: c.line,
                        block_id: f.block_id.clone(),
                        zone_id: zone_id.map(str::to_string),
                        signature: c.signature.clone(),
                        allow_key,
                    });
                }
                _ => {}
            }
        }
    }

    let mut deprecated_blocks = collect_deprecated_blocks(analysis, zone_filter, block_filter);

    unused_files.sort_by(|a, b| (&a.block_id, &a.path).cmp(&(&b.block_id, &b.path)));
    unused_symbols.sort_by(|a, b| {
        (&a.block_id, &a.path, a.line, &a.name).cmp(&(&b.block_id, &b.path, b.line, &b.name))
    });
    deprecated_blocks.sort_by(|a, b| (!a.ready_to_delete, &a.id).cmp(&(!b.ready_to_delete, &b.id)));

    let allowed_unused = analysis.spec.rules.allow_unused.clone();

    Ok(CleanupReport {
        project: analysis.spec.meta.project.clone(),
        zone_filter: zone_filter.map(str::to_string),
        block_filter: block_filter.map(str::to_string),
        unused_file_count: unused_files.len(),
        unused_symbol_count: unused_symbols.len(),
        deprecated_block_count: deprecated_blocks.len(),
        suppressed_count,
        unused_files,
        unused_symbols,
        deprecated_blocks,
        allowed_unused,
    })
}

fn collect_incoming_targets(analysis: &ArchitectureAnalysis) -> BTreeSet<&str> {
    let mut targets = BTreeSet::new();
    for edge in &analysis.file_edges {
        targets.insert(edge.to.as_str());
        for mid in &edge.via_reexport {
            targets.insert(mid.as_str());
        }
    }
    targets
}

fn collect_deprecated_blocks(
    analysis: &ArchitectureAnalysis,
    zone_filter: Option<&str>,
    block_filter: Option<&str>,
) -> Vec<DeprecatedBlockStatus> {
    let mut file_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &analysis.files {
        if let Some(bid) = f.block_id.as_deref() {
            *file_counts.entry(bid).or_default() += 1;
        }
    }
    let mut callers_by_block: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for edge in &analysis.block_edges {
        if edge.from != edge.to {
            callers_by_block
                .entry(edge.to.as_str())
                .or_default()
                .insert(edge.from.clone());
        }
    }

    let mut out = Vec::new();
    for b in &analysis.spec.blocks {
        if b.status != BlockStatus::Deprecated {
            continue;
        }
        if !matches_scope(Some(b.id.as_str()), Some(b.zone.as_str()), zone_filter, block_filter) {
            continue;
        }
        let callers: Vec<String> = callers_by_block
            .get(b.id.as_str())
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();
        let caller_count = callers.len();
        out.push(DeprecatedBlockStatus {
            id: b.id.clone(),
            zone: b.zone.clone(),
            file_count: file_counts.get(b.id.as_str()).copied().unwrap_or(0),
            caller_count,
            callers,
            ready_to_delete: caller_count == 0,
        });
    }
    out
}

fn matches_scope(
    block_id: Option<&str>,
    zone_id: Option<&str>,
    zone_filter: Option<&str>,
    block_filter: Option<&str>,
) -> bool {
    if let Some(zf) = zone_filter {
        if zone_id != Some(zf) {
            return false;
        }
    }
    if let Some(bf) = block_filter {
        if block_id != Some(bf) {
            return false;
        }
    }
    true
}

fn is_cleanup_ignored_file(file: &ObservedFile) -> bool {
    if is_entrypoint_file(&file.path) {
        return true;
    }
    let lower = file.path.to_ascii_lowercase();
    let fname = lower.rsplit('/').next().unwrap_or(&lower);
    if EXTRA_ENTRY_FILENAMES.contains(&fname) {
        return true;
    }
    if file
        .symbols
        .iter()
        .any(|s| ENTRYPOINT_SYMBOLS.contains(&s.as_str()))
    {
        return true;
    }
    if matches!(file.language.as_deref(), Some("sql" | "axaml")) {
        return true;
    }
    if lower.ends_with(".html") || lower.ends_with(".css") || lower.ends_with(".svg") {
        return true;
    }
    is_test_like_path(&lower)
}

fn is_test_like_path(lower_path: &str) -> bool {
    let fname = lower_path.rsplit('/').next().unwrap_or(lower_path);
    lower_path.starts_with("tests/")
        || lower_path.contains("/tests/")
        || lower_path.starts_with("__tests__/")
        || lower_path.contains("/__tests__/")
        || fname.contains("_test.")
        || fname.contains(".test.")
        || fname.contains(".spec.")
        || fname.ends_with("tests.cs")
}
