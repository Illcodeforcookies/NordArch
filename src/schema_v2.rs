use super::schema_types::{is_safe_rel_path, is_valid_id, normalize_rel_path, SchemaError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissionSpec {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub allowed_blocks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_paths: Vec<String>,
    #[serde(default = "default_true")]
    pub forbid_breaking_contracts: bool,
    #[serde(default = "default_true")]
    pub forbid_new_red: bool,
    #[serde(default)]
    pub forbid_new_edges_out: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_ref: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FlowPerfMeasurement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps_ms: Vec<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub by_block_ms: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PerfReport {
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_at: Option<String>,
    #[serde(default)]
    pub flows: BTreeMap<String, FlowPerfMeasurement>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortfolioProjectCard {
    pub name: String,
    pub root: String,
    pub is_current: bool,
    pub health: String,
    pub red_count: usize,
    pub yellow_count: usize,
    pub block_count: usize,
    pub file_count: usize,
    pub pending_proposals: usize,
    pub cached: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_risk_block: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_mission: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortfolioReport {
    pub current_root: String,
    #[serde(default)]
    pub projects: Vec<PortfolioProjectCard>,
}

pub(super) fn validate_mission(spec: &MissionSpec) -> Result<(), SchemaError> {
    if spec.schema_version != 1 {
        return Err(SchemaError::new(format!(
            "Stödjer bara schema_version == 1 i mission.json (fick {}).",
            spec.schema_version
        )));
    }
    if !is_valid_id(&spec.id) {
        return Err(SchemaError::new(format!(
            "Ogiltigt uppdrags-id '{}'.",
            spec.id
        )));
    }
    if spec.title.trim().is_empty() {
        return Err(SchemaError::new("mission.title får inte vara tomt."));
    }
    if spec.allowed_blocks.is_empty() && spec.allowed_paths.is_empty() {
        return Err(SchemaError::new(
            "Uppdraget måste ange minst en tillåten kloss eller sökväg.",
        ));
    }
    for block_id in &spec.allowed_blocks {
        if !is_valid_id(block_id) {
            return Err(SchemaError::new(format!(
                "Ogiltigt kloss-id '{block_id}' i allowed_blocks."
            )));
        }
    }
    for path in &spec.allowed_paths {
        if !is_safe_rel_path(path) {
            return Err(SchemaError::new(format!(
                "Ogiltig relativ sökväg '{path}' i allowed_paths."
            )));
        }
    }
    if let Some(base_ref) = &spec.base_ref {
        if base_ref.trim().is_empty() {
            return Err(SchemaError::new(
                "mission.base_ref får inte vara tomt om det anges.",
            ));
        }
    }
    Ok(())
}

pub(super) fn normalize_mission(spec: &MissionSpec) -> MissionSpec {
    let mut allowed_blocks: Vec<String> = spec
        .allowed_blocks
        .iter()
        .map(|b| b.trim().to_string())
        .filter(|b| !b.is_empty())
        .collect();
    allowed_blocks.sort();
    allowed_blocks.dedup();

    let mut allowed_paths: Vec<String> = spec
        .allowed_paths
        .iter()
        .map(|p| normalize_rel_path(p))
        .collect();
    allowed_paths.sort();
    allowed_paths.dedup();

    MissionSpec {
        schema_version: spec.schema_version,
        id: spec.id.trim().to_string(),
        title: spec.title.trim().to_string(),
        allowed_blocks,
        allowed_paths,
        forbid_breaking_contracts: spec.forbid_breaking_contracts,
        forbid_new_red: spec.forbid_new_red,
        forbid_new_edges_out: spec.forbid_new_edges_out,
        base_ref: spec
            .base_ref
            .as_ref()
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty()),
    }
}

fn validate_non_neg_ms(value: f64, label: &str) -> Result<(), SchemaError> {
    if !value.is_finite() || value < 0.0 {
        return Err(SchemaError::new(format!(
            "Ogiltig tidsmätning '{label}' ({value}): måste vara ett ändligt icke-negativt tal."
        )));
    }
    Ok(())
}

pub fn slugify_mission_id(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        let mapped = match ch {
            'å' | 'ä' | 'Å' | 'Ä' => Some('a'),
            'ö' | 'Ö' => Some('o'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            '_' => Some('_'),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "mission".to_string()
    } else {
        trimmed
    }
}

pub(super) fn validate_perf(report: &PerfReport) -> Result<(), SchemaError> {
    if report.schema_version != 1 {
        return Err(SchemaError::new(format!(
            "Stödjer bara schema_version == 1 i perf.json (fick {}).",
            report.schema_version
        )));
    }
    for (flow_id, meas) in &report.flows {
        if !is_valid_id(flow_id) {
            return Err(SchemaError::new(format!(
                "Ogiltigt flödes-id '{flow_id}' i perf.json."
            )));
        }
        if let Some(total) = meas.total_ms {
            validate_non_neg_ms(total, &format!("{flow_id}.total_ms"))?;
        }
        for (idx, step) in meas.steps_ms.iter().enumerate() {
            validate_non_neg_ms(*step, &format!("{flow_id}.steps_ms[{idx}]"))?;
        }
        for (block_id, ms) in &meas.by_block_ms {
            if !is_valid_id(block_id) {
                return Err(SchemaError::new(format!(
                    "Ogiltigt kloss-id '{block_id}' i perf.json ({flow_id}.by_block_ms)."
                )));
            }
            validate_non_neg_ms(*ms, &format!("{flow_id}.by_block_ms.{block_id}"))?;
        }
    }
    Ok(())
}
