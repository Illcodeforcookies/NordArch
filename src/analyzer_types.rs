use crate::schema::{
    ArchSpec, BlockStatus, CanonicalSeverity, CheckFinding, CheckReport, FlowSpec, MatrixSpec,
    ObservedDoc, ObservedFile, ProposalSpec,
};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzerError {
    pub message: String,
}

impl AnalyzerError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for AnalyzerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AnalyzerError {}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    DirectImport,
    ReexportLink,
    ReexportResolved,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileEdge {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via_reexport: Vec<String>,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockEdge {
    pub from: String,
    pub to: String,
    pub redundant: bool,
    pub file_edge_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransitiveReduction {
    pub reduced_edges: Vec<(String, String)>,
    pub redundant_edges: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InitDocCandidate {
    pub path: String,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InitDiscovery {
    pub project: String,
    pub languages: Vec<String>,
    pub roots: Vec<String>,
    pub files: Vec<ObservedFile>,
    pub docs: Vec<InitDocCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchitectureAnalysis {
    pub spec: ArchSpec,
    pub files: Vec<ObservedFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<ObservedDoc>,
    pub file_edges: Vec<FileEdge>,
    pub block_edges: Vec<BlockEdge>,
    pub cycles: Vec<Vec<String>>,
    pub report: CheckReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OverviewBlock {
    pub id: String,
    pub status: BlockStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub file_count: usize,
    pub total_lines: usize,
    pub red_count: usize,
    pub yellow_count: usize,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OverviewZone {
    pub id: String,
    pub name: String,
    pub layer: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_deps: Vec<String>,
    pub blocks: Vec<OverviewBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OverviewReport {
    pub project: String,
    pub file_count: usize,
    pub block_count: usize,
    pub red_count: usize,
    pub yellow_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unmapped_files: Vec<String>,
    pub zones: Vec<OverviewZone>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FindMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
    pub score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocFindMatch {
    pub doc_id: String,
    pub path: String,
    pub title: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<String>,
    pub exists: bool,
    pub score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalFindMatch {
    pub id: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_symbols: Vec<String>,
    pub severity: CanonicalSeverity,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
    pub score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FindReport {
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_filter: Option<String>,
    pub matches: Vec<FindMatch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doc_matches: Vec<DocFindMatch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canonical_matches: Vec<CanonicalFindMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FocusDoc {
    pub id: String,
    pub path: String,
    pub title: String,
    pub summary: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FocusFile {
    pub path: String,
    pub lines: usize,
    pub max_lines: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FocusReport {
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_file: Option<String>,
    #[serde(default)]
    pub depth: usize,
    pub block_id: String,
    pub zone_id: String,
    pub layer: u32,
    pub status: BlockStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<String>,
    pub summary: String,
    pub files: Vec<FocusFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub callers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flows: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matrix_checks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<FocusDoc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<BlockTestLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<CheckFinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImpactEntry {
    pub id: String,
    pub depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImpactReport {
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_depth: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub direct: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub indirect: Vec<ImpactEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affected_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flows: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PathReason {
    pub rule: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PathDecision {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_block: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_block: Option<String>,
    pub allowed: bool,
    pub already_exists: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<PathReason>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_via: Vec<String>,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CycleCutCandidate {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_block: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_block: Option<String>,
    pub ref_count: usize,
    pub via_reexport: bool,
    pub has_rule_violation: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sample_symbols: Vec<String>,
    pub score: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CycleCutAdvice {
    pub cycle: Vec<String>,
    pub best_cut: CycleCutCandidate,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<CycleCutCandidate>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum TestMatchKind {
    MatrixDeclared,
    ImportMatch,
    SymbolMatch,
    NameMatch,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockTestLink {
    pub path: String,
    pub match_kind: TestMatchKind,
    pub lines: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct UiRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiBlockFile {
    pub path: String,
    pub lines: usize,
    pub max_lines: usize,
    pub is_facade: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiMatrixCheck {
    pub matrix_id: String,
    pub cell: String,
    pub expect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiBlock {
    pub id: String,
    pub zone: String,
    pub layer: u32,
    pub status: BlockStatus,
    pub health: String,
    pub tags: Vec<String>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<String>,
    pub symbols: Vec<String>,
    #[serde(default)]
    pub contract_count: usize,
    pub files: Vec<UiBlockFile>,
    pub file_count: usize,
    pub total_lines: usize,
    pub max_file_lines: usize,
    pub findings: Vec<CheckFinding>,
    pub callers: Vec<String>,
    pub dependencies: Vec<String>,
    pub flows: Vec<String>,
    pub matrix_checks: Vec<UiMatrixCheck>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub learnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<BlockTestLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cycle_cuts: Vec<CycleCutAdvice>,
    pub forbid_summary: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub forbid_summary_en: String,
    pub impact_count: usize,
    pub is_bus: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port_code: Option<String>,
    pub bus_ports: Vec<String>,
    pub rel_x: f64,
    pub rel_y: f64,
    pub w: f64,
    pub h: f64,
    pub rect: UiRect,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiZone {
    pub id: String,
    pub name: String,
    pub layer: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    pub is_bus: bool,
    pub allowed_deps: Vec<String>,
    pub health: String,
    pub block_count: usize,
    pub file_count: usize,
    pub red_count: usize,
    pub yellow_count: usize,
    pub rect: UiRect,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiBlockEdge {
    pub from: String,
    pub to: String,
    pub redundant: bool,
    pub has_violation: bool,
    pub file_edge_count: usize,
    pub is_bus_edge: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiZoneEdge {
    pub from_zone: String,
    pub to_zone: String,
    pub block_edge_count: usize,
    pub file_edge_count: usize,
    pub has_violation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiUnmappedFile {
    pub path: String,
    pub lines: usize,
    #[serde(default)]
    pub rejected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiDoc {
    pub id: String,
    pub path: String,
    pub title: String,
    pub summary: String,
    pub blocks: Vec<String>,
    pub tags: Vec<String>,
    pub headings: Vec<String>,
    pub lines: usize,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiSolutionProject {
    pub name: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiSolution {
    pub path: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<UiSolutionProject>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiModel {
    pub project: String,
    pub default_zoom: String,
    pub read_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    pub max_file_lines: usize,
    pub file_count: usize,
    pub block_count: usize,
    pub red_count: usize,
    pub yellow_count: usize,
    pub redundant_edge_count: usize,
    pub zones: Vec<UiZone>,
    pub blocks: Vec<UiBlock>,
    pub block_edges: Vec<UiBlockEdge>,
    pub zone_edges: Vec<UiZoneEdge>,
    pub unmapped_files: Vec<UiUnmappedFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matrices: Vec<MatrixSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flows: Vec<FlowSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proposals: Vec<ProposalSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<UiDoc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub solutions: Vec<UiSolution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_base_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored_cycles: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_paths: Vec<String>,
    pub findings: Vec<CheckFinding>,
}

pub(super) fn score_text(haystack: &str, needle: &str, exact: u8, prefix: u8, contains: u8) -> u8 {
    let lower = haystack.to_lowercase();
    if lower == needle {
        exact
    } else if lower.starts_with(needle) {
        prefix
    } else if lower.contains(needle) {
        contains
    } else {
        0
    }
}
