use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaError {
    pub message: String,
}

impl SchemaError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for SchemaError {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchSpec {
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<String>,
    pub meta: MetaSpec,
    pub rules: RulesSpec,
    pub zones: Vec<ZoneSpec>,
    pub blocks: Vec<BlockSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flows: Vec<FlowSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matrices: Vec<MatrixSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<DocSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canonical_blocks: Vec<CanonicalBlockSpec>,
}

fn default_schema_version() -> u32 {
    1
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn default_true() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_default_severity(s: &CanonicalSeverity) -> bool {
    *s == CanonicalSeverity::Block
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum CanonicalSeverity {
    Warn,
    Ratchet,
    #[default]
    Block,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ForbidPatternSpec {
    pub regex: String,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub strip_comments: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strip_strings: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalBlockSpec {
    pub id: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<String>,
    #[serde(default)]
    pub owner_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_symbols: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbid_patterns: Vec<ForbidPatternSpec>,
    #[serde(default, skip_serializing_if = "is_default_severity")]
    pub severity: CanonicalSeverity,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchIncludeSpec {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbid_tag_deps: Vec<ForbidTagRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rejected_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_duplicate_symbols: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_duplicate_pairs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_unused: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored_cycles: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sql_allowed_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub forbid_pure_implicit_state: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<ZoneSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<BlockSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flows: Vec<FlowSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matrices: Vec<MatrixSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<DocSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canonical_blocks: Vec<CanonicalBlockSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocSpec {
    pub id: String,
    pub path: String,
    pub title: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetaSpec {
    pub project: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RulesSpec {
    pub max_file_lines: usize,
    pub allow_cycles: bool,
    pub unmapped_file_mode: UnmappedFileMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbid_tag_deps: Vec<ForbidTagRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rejected_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_duplicate_symbols: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_duplicate_pairs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_unused: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored_cycles: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sql_allowed_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub forbid_pure_implicit_state: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnmappedFileMode {
    WarnQuarantine,
    Error,
    Ignore,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ForbidTagRule {
    pub from_tag: String,
    #[serde(default)]
    pub to_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZoneSpec {
    pub id: String,
    pub name: String,
    pub layer: u32,
    #[serde(default)]
    pub allowed_deps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockSpec {
    pub id: String,
    pub zone: String,
    pub status: BlockStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub summary: String,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BlockStatus {
    Planned,
    Active,
    Deprecated,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FlowSpec {
    pub id: String,
    pub name: String,
    pub trigger: String,
    pub budget_ms: u64,
    #[serde(default)]
    pub steps: Vec<FlowStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FlowStep {
    pub block: String,
    pub action: String,
    pub budget_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub rows: Vec<String>,
    #[serde(default)]
    pub cols: Vec<String>,
    #[serde(default)]
    pub cells: BTreeMap<String, MatrixCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixCell {
    pub expect: String,
    pub owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProposalSpec {
    pub schema_version: u32,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    pub payload: ProposalPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProposalPayload {
    BlockAdd {
        block: BlockSpec,
    },
    DriftMap {
        path: String,
        block: String,
    },
    MatrixSet {
        matrix: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        cell: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        row: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        col: Option<String>,
        expect: String,
        owner: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        test: Option<String>,
    },
    AllowDuplicate {
        symbol: String,
    },
    LearningAdd {
        block: String,
        rule: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        doc_path: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LayoutSpec {
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collapsed_zones: Vec<String>,
    #[serde(default)]
    pub zones: BTreeMap<String, ZonePos>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ZonePos {
    pub x: f64,
    pub y: f64,
}

pub fn is_valid_browser_choice(browser: &str) -> bool {
    matches!(browser, "auto" | "edge" | "chrome" | "system")
}

pub fn is_valid_theme_name(theme: &str) -> bool {
    matches!(
        theme,
        "default"
            | "dark"
            | "obsidian_charcoal"
            | "nordic_pine"
            | "nordic_slate"
            | "nordic_blueprint"
            | "nordic_paper"
            | "high_contrast"
            | "colorblind"
    )
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Yellow,
    Red,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckFinding {
    pub severity: Severity,
    pub rule: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckReport {
    pub project: String,
    pub strict: bool,
    pub file_count: usize,
    pub block_count: usize,
    pub red_count: usize,
    pub yellow_count: usize,
    #[serde(default)]
    pub findings: Vec<CheckFinding>,
}

pub fn normalize_rel_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed == "." {
        return ".".to_string();
    }
    let replaced = trimmed.replace('\\', "/");
    let mut parts = Vec::new();
    for seg in replaced.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

pub fn strip_utf8_bom(raw: &str) -> &str {
    raw.strip_prefix('\u{FEFF}').unwrap_or(raw)
}

pub fn is_safe_rel_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && !trimmed.starts_with('/')
        && !trimmed.starts_with('\\')
        && !trimmed.split(['/', '\\']).any(|seg| seg == "..")
        && trimmed.as_bytes().get(1) != Some(&b':')
}

pub fn is_valid_id(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 80
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn normalize_cycle_key(raw: &str) -> Option<String> {
    let mut segs = Vec::new();
    for part in raw.split("->") {
        let trimmed = part.trim();
        if trimmed.is_empty() || !is_safe_rel_path(trimmed) {
            return None;
        }
        segs.push(normalize_rel_path(trimmed));
    }
    if segs.len() < 2 {
        return None;
    }
    if segs.first() == segs.last() {
        segs.pop();
    }
    if segs.is_empty() {
        return None;
    }
    let min_idx = segs
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.cmp(b))
        .map_or(0, |(idx, _)| idx);
    segs.rotate_left(min_idx);
    segs.push(segs[0].clone());
    Some(segs.join(" -> "))
}

pub fn normalize_allow_unused_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    if let Some((block, sym)) = trimmed.split_once("::") {
        if !is_valid_id(block)
            || sym.is_empty()
            || sym.contains('/')
            || sym.contains('\\')
        {
            return None;
        }
        return Some(format!("{block}::{sym}"));
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('.') {
        if !is_safe_rel_path(trimmed) {
            return None;
        }
        return Some(normalize_rel_path(trimmed));
    }
    Some(trimmed.to_string())
}
