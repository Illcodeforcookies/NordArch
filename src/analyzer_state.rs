use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis};
use crate::schema::{BlockSpec, StateSignalKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_STATE_LIMIT: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateKindFilter {
    Default,
    Global,
    Env,
    Flags,
    All,
}

impl StateKindFilter {
    pub fn from_str_opt(raw: Option<&str>) -> Result<Self, AnalyzerError> {
        let Some(text) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(Self::Default);
        };
        match text.to_ascii_lowercase().as_str() {
            "default" => Ok(Self::Default),
            "global" => Ok(Self::Global),
            "env" => Ok(Self::Env),
            "flags" => Ok(Self::Flags),
            "all" => Ok(Self::All),
            other => Err(AnalyzerError::new(format!(
                "Ogiltig --kind: '{other}' (använd default, global, env, flags eller all)."
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Global => "global",
            Self::Env => "env",
            Self::Flags => "flags",
            Self::All => "all",
        }
    }

    pub fn matches(self, kind: StateSignalKind) -> bool {
        match self {
            Self::Default => matches!(
                kind,
                StateSignalKind::GlobalMutable
                    | StateSignalKind::GlobalShared
                    | StateSignalKind::EnvClockRandom
            ),
            Self::Global => matches!(
                kind,
                StateSignalKind::GlobalMutable | StateSignalKind::GlobalShared
            ),
            Self::Env => matches!(kind, StateSignalKind::EnvClockRandom),
            Self::Flags => matches!(kind, StateSignalKind::FlagCluster),
            Self::All => true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StateFindingEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    pub is_pure: bool,
    pub path: String,
    pub line: usize,
    pub kind: StateSignalKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub count: usize,
    pub is_pure_violation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StateBlockSummary {
    pub block_id: String,
    pub zone_id: String,
    pub is_pure: bool,
    pub global_count: usize,
    pub env_count: usize,
    pub flag_cluster_count: usize,
    pub pure_violation_count: usize,
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StateReport {
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_filter: Option<String>,
    pub kind_filter: String,
    pub pure_only: bool,
    pub total_global: usize,
    pub total_env: usize,
    pub total_flags: usize,
    pub total_pure_violations: usize,
    pub total_matched: usize,
    pub truncated: bool,
    pub blocks: Vec<StateBlockSummary>,
    pub findings: Vec<StateFindingEntry>,
}

fn is_zero(v: &usize) -> bool {
    *v == 0
}

pub fn compute_state_report(
    analysis: &ArchitectureAnalysis,
    block_filter: Option<&str>,
    zone_filter: Option<&str>,
    kind_filter: StateKindFilter,
    pure_only: bool,
    limit: usize,
) -> Result<StateReport, AnalyzerError> {
    let block_map: BTreeMap<&str, &BlockSpec> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b))
        .collect();

    let norm_block = block_filter.map(str::trim).filter(|s| !s.is_empty());
    if let Some(bid) = norm_block {
        if !block_map.contains_key(bid) {
            return Err(AnalyzerError::new(format!("Okänd byggkloss: '{bid}'.")));
        }
    }

    let norm_zone = zone_filter.map(str::trim).filter(|s| !s.is_empty());
    if let Some(zid) = norm_zone {
        if !analysis.spec.zones.iter().any(|z| z.id == zid) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zid}'.")));
        }
    }

    let mut total_global = 0usize;
    let mut total_env = 0usize;
    let mut total_flags = 0usize;
    let mut total_pure_violations = 0usize;

    let mut block_acc: BTreeMap<String, StateBlockSummary> = BTreeMap::new();
    let mut matched: Vec<StateFindingEntry> = Vec::new();

    for f in &analysis.files {
        if f.state_signals.is_empty() {
            continue;
        }
        let block = f.block_id.as_deref().and_then(|id| block_map.get(id).copied());
        let bid = block.map(|b| b.id.as_str());
        let zid = block.map(|b| b.zone.as_str());
        let is_pure = block.is_some_and(|b| b.tags.iter().any(|t| t == "pure"));

        if let Some(req_block) = norm_block {
            if bid != Some(req_block) {
                continue;
            }
        }
        if let Some(req_zone) = norm_zone {
            if zid != Some(req_zone) {
                continue;
            }
        }
        if pure_only && !is_pure {
            continue;
        }

        for sig in &f.state_signals {
            let is_pure_violation = is_pure && sig.kind != StateSignalKind::FlagCluster;
            match sig.kind {
                StateSignalKind::GlobalMutable | StateSignalKind::GlobalShared => {
                    total_global += 1;
                }
                StateSignalKind::EnvClockRandom => total_env += 1,
                StateSignalKind::FlagCluster => total_flags += 1,
            }
            if is_pure_violation {
                total_pure_violations += 1;
            }

            if let Some(b) = block {
                let entry = block_acc.entry(b.id.clone()).or_insert_with(|| StateBlockSummary {
                    block_id: b.id.clone(),
                    zone_id: b.zone.clone(),
                    is_pure,
                    global_count: 0,
                    env_count: 0,
                    flag_cluster_count: 0,
                    pure_violation_count: 0,
                    total_count: 0,
                });
                match sig.kind {
                    StateSignalKind::GlobalMutable | StateSignalKind::GlobalShared => {
                        entry.global_count += 1;
                    }
                    StateSignalKind::EnvClockRandom => entry.env_count += 1,
                    StateSignalKind::FlagCluster => entry.flag_cluster_count += 1,
                }
                if is_pure_violation {
                    entry.pure_violation_count += 1;
                }
                entry.total_count += 1;
            }

            if kind_filter.matches(sig.kind) {
                matched.push(StateFindingEntry {
                    block_id: bid.map(str::to_string),
                    zone_id: zid.map(str::to_string),
                    is_pure,
                    path: f.path.clone(),
                    line: sig.line,
                    kind: sig.kind,
                    name: sig.name.clone(),
                    detail: sig.detail.clone(),
                    count: sig.count,
                    is_pure_violation,
                });
            }
        }
    }

    matched.sort_by(|a, b| {
        b.is_pure_violation
            .cmp(&a.is_pure_violation)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.name.cmp(&b.name))
    });

    let total_matched = matched.len();
    let cap = limit.max(1);
    let truncated = matched.len() > cap;
    matched.truncate(cap);

    let mut blocks: Vec<StateBlockSummary> = block_acc.into_values().collect();
    blocks.sort_by(|a, b| {
        b.pure_violation_count
            .cmp(&a.pure_violation_count)
            .then_with(|| b.global_count.cmp(&a.global_count))
            .then_with(|| b.env_count.cmp(&a.env_count))
            .then_with(|| b.flag_cluster_count.cmp(&a.flag_cluster_count))
            .then_with(|| a.block_id.cmp(&b.block_id))
    });

    Ok(StateReport {
        project: analysis.spec.meta.project.clone(),
        block_filter: norm_block.map(str::to_string),
        zone_filter: norm_zone.map(str::to_string),
        kind_filter: kind_filter.as_str().to_string(),
        pure_only,
        total_global,
        total_env,
        total_flags,
        total_pure_violations,
        total_matched,
        truncated,
        blocks,
        findings: matched,
    })
}
