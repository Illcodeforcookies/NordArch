use super::analyzer_query::resolve_target;
use super::analyzer_refs::{ContractUsage, ContractUsageStatus};
use super::analyzer_tips::{compute_contract_usage_for_file, compute_usages_context, UsagesContext};
use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{ContractItem, ObservedFile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiFileContracts {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub is_facade: bool,
    pub lines: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<ContractItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usages: Vec<ContractUsage>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiReport {
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<String>,
    pub contract_count: usize,
    pub member_count: usize,
    #[serde(default)]
    pub possibly_unused_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<ApiFileContracts>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContractsBundle {
    pub block: ApiReport,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neighbors: Vec<ApiReport>,
}

pub fn compute_api_report(
    analysis: &ArchitectureAnalysis,
    target: &str,
) -> Result<ApiReport, AnalyzerError> {
    let ctx = compute_usages_context(analysis);
    compute_api_report_with_ctx(analysis, target, &ctx)
}

fn compute_api_report_with_ctx(
    analysis: &ArchitectureAnalysis,
    target: &str,
    ctx: &UsagesContext<'_>,
) -> Result<ApiReport, AnalyzerError> {
    let resolved = resolve_target(analysis, target)?;
    let block = resolved
        .block_id
        .as_deref()
        .and_then(|bid| analysis.spec.blocks.iter().find(|b| b.id == bid));
    let facade = block.and_then(|b| b.facade.clone());
    let zone_id = block.map(|b| b.zone.clone());

    let mut matched_files: Vec<&ObservedFile> = if let Some(fp) = &resolved.file_path {
        analysis
            .files
            .iter()
            .filter(|f| &f.path == fp)
            .collect()
    } else if let Some(bid) = &resolved.block_id {
        analysis
            .files
            .iter()
            .filter(|f| f.block_id.as_deref() == Some(bid.as_str()))
            .collect()
    } else {
        Vec::new()
    };

    matched_files.sort_by(|a, b| {
        let a_facade = facade.as_deref() == Some(a.path.as_str());
        let b_facade = facade.as_deref() == Some(b.path.as_str());
        b_facade
            .cmp(&a_facade)
            .then_with(|| a.path.cmp(&b.path))
    });

    let mut contract_count = 0usize;
    let mut member_count = 0usize;
    let mut possibly_unused_count = 0usize;
    let mut files = Vec::with_capacity(matched_files.len());
    for f in matched_files {
        contract_count += f.contracts.len();
        member_count += f.contracts.iter().map(|c| c.members.len()).sum::<usize>();
        let f_block = f
            .block_id
            .as_deref()
            .and_then(|bid| analysis.spec.blocks.iter().find(|b| b.id == bid));
        let usages = compute_contract_usage_for_file(analysis, f, f_block, ctx);
        possibly_unused_count += usages
            .iter()
            .filter(|u| u.status == ContractUsageStatus::PossiblyUnused)
            .count();
        files.push(ApiFileContracts {
            path: f.path.clone(),
            language: f.language.clone(),
            is_facade: facade.as_deref() == Some(f.path.as_str()),
            lines: f.lines,
            contracts: f.contracts.clone(),
            usages,
        });
    }

    Ok(ApiReport {
        target: target.trim().to_string(),
        block_id: resolved.block_id,
        zone_id,
        target_file: resolved.file_path,
        facade,
        contract_count,
        member_count,
        possibly_unused_count,
        files,
    })
}

pub fn compute_block_contracts_bundle(
    analysis: &ArchitectureAnalysis,
    target: &str,
    include_neighbors: bool,
) -> Result<ContractsBundle, AnalyzerError> {
    let ctx = compute_usages_context(analysis);
    let block = compute_api_report_with_ctx(analysis, target, &ctx)?;
    let mut neighbors = Vec::new();

    if include_neighbors {
        if let Some(bid) = &block.block_id {
            let mut deps = BTreeSet::new();
            let mut callers = BTreeSet::new();
            for edge in &analysis.block_edges {
                if &edge.from == bid && &edge.to != bid {
                    deps.insert(edge.to.clone());
                } else if &edge.to == bid && &edge.from != bid {
                    callers.insert(edge.from.clone());
                }
            }
            let mut seen = BTreeSet::new();
            for nid in deps.into_iter().chain(callers) {
                if seen.insert(nid.clone()) {
                    if let Ok(rep) = compute_api_report_with_ctx(analysis, &nid, &ctx) {
                        neighbors.push(rep);
                    }
                }
            }
        }
    }

    Ok(ContractsBundle { block, neighbors })
}
