use super::schema_contracts::ContractItem;
use super::schema_dupes::FunctionFingerprint;
use serde::{Deserialize, Serialize};
use std::fmt;

pub const OBSERVED_SCANNER_VERSION: u32 = 15;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct CanonicalHit {
    pub canonical_id: String,
    pub pattern_index: usize,
    pub line: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedCsProject {
    pub path: String,
    pub dir: String,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "is_zero_u128")]
    pub mtime_ns: u128,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub global_usings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed_usings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_refs: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedSolution {
    pub path: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedTestFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub lines: usize,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "is_zero_u128")]
    pub mtime_ns: u128,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedDoc {
    pub path: String,
    pub exists: bool,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub lines: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentioned_paths: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedSnapshot {
    pub schema_version: u32,
    #[serde(default)]
    pub scanner_version: u32,
    pub project: String,
    #[serde(default)]
    pub files: Vec<ObservedFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<ObservedDoc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unindexed_docs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cs_projects: Vec<ObservedCsProject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub solutions: Vec<ObservedSolution>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub test_files: Vec<ObservedTestFile>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub canonical_rules_hash: String,
}

fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_zero_u128(v: &u128) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum StateSignalKind {
    GlobalMutable,
    GlobalShared,
    EnvClockRandom,
    FlagCluster,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct StateSignal {
    pub kind: StateSignalKind,
    pub line: usize,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedFile {
    pub path: String,
    pub lines: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "is_zero_u128")]
    pub mtime_ns: u128,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reexports: Vec<ReexportRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<ModuleDecl>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<ContractItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<FunctionFingerprint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state_signals: Vec<StateSignal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canonical_hits: Vec<CanonicalHit>,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub ignored_test_items: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parse_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModuleDecl {
    pub name: String,
    pub is_pub: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_attr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReexportRef {
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanResult {
    pub path: String,
    pub language: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reexports: Vec<ReexportRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<ModuleDecl>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<ContractItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<FunctionFingerprint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state_signals: Vec<StateSignal>,
    #[serde(default)]
    pub ignored_test_items: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanError {
    pub path: String,
    pub message: String,
}

impl ScanError {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for ScanError {}
