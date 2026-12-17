use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

#[path = "schema_validate.rs"]
mod schema_validate;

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
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetaSpec {
    pub project: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub roots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RulesSpec {
    pub max_file_lines: usize,
    pub allow_cycles: bool,
    pub unmapped_file_mode: UnmappedFileMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbid_tag_deps: Vec<ForbidTagRule>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LayoutSpec {
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedSnapshot {
    pub schema_version: u32,
    pub project: String,
    #[serde(default)]
    pub files: Vec<ObservedFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservedFile {
    pub path: String,
    pub lines: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reexports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Yellow,
    Red,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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

impl ArchSpec {
    pub fn from_json_str(raw: &str) -> Result<Self, SchemaError> {
        let clean = strip_utf8_bom(raw);
        let spec: ArchSpec = serde_json::from_str(clean)
            .map_err(|e| SchemaError::new(format!("Ogiltig arch.json: {e}")))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.schema_version != 1 {
            return Err(SchemaError::new(format!(
                "Stödjer bara schema_version == 1 (fick {}).",
                self.schema_version
            )));
        }
        if self.meta.project.trim().is_empty() {
            return Err(SchemaError::new("meta.project får inte vara tomt."));
        }
        if self.meta.roots.is_empty() || self.meta.roots.iter().any(|r| r.trim().is_empty()) {
            return Err(SchemaError::new("meta.roots måste innehålla minst en giltig rotmapp."));
        }
        if self.rules.max_file_lines == 0 {
            return Err(SchemaError::new("rules.max_file_lines måste vara större än 0."));
        }
        for rule in &self.rules.forbid_tag_deps {
            if rule.from_tag.trim().is_empty()
                || rule.to_tags.is_empty()
                || rule.to_tags.iter().any(|t| t.trim().is_empty())
            {
                return Err(SchemaError::new(
                    "forbid_tag_deps kräver giltig from_tag och minst en to_tag.",
                ));
            }
        }

        let zone_ids = schema_validate::validate_zones(&self.zones)?;
        let block_ids = schema_validate::validate_blocks(&self.blocks, &zone_ids)?;
        schema_validate::validate_flows(&self.flows, &block_ids)?;
        schema_validate::validate_matrices(&self.matrices, &block_ids)?;
        Ok(())
    }

    pub fn normalized(&self) -> Self {
        let mut includes: Vec<String> = self
            .includes
            .iter()
            .map(|p| normalize_rel_path(p))
            .collect();
        sort_dedup(&mut includes);

        let mut languages: Vec<String> =
            self.languages_trimmed();
        sort_dedup(&mut languages);

        let mut roots: Vec<String> = self
            .meta
            .roots
            .iter()
            .map(|r| normalize_rel_path(r))
            .collect();
        sort_dedup(&mut roots);

        let mut forbid_tag_deps: Vec<ForbidTagRule> = self
            .rules
            .forbid_tag_deps
            .iter()
            .map(|r| {
                let mut to_tags: Vec<String> =
                    r.to_tags.iter().map(|t| t.trim().to_string()).collect();
                sort_dedup(&mut to_tags);
                ForbidTagRule {
                    from_tag: r.from_tag.trim().to_string(),
                    to_tags,
                    reason: r.reason.trim().to_string(),
                }
            })
            .collect();
        forbid_tag_deps.sort();
        forbid_tag_deps.dedup();

        let mut zones: Vec<ZoneSpec> = self
            .zones
            .iter()
            .map(|z| {
                let mut deps: Vec<String> =
                    z.allowed_deps.iter().map(|d| d.trim().to_string()).collect();
                sort_dedup(&mut deps);
                ZoneSpec {
                    id: z.id.trim().to_string(),
                    name: z.name.trim().to_string(),
                    layer: z.layer,
                    allowed_deps: deps,
                    display: z.display.as_ref().map(|d| d.trim().to_string()),
                }
            })
            .collect();
        zones.sort_by(|a, b| (a.layer, &a.id).cmp(&(b.layer, &b.id)));

        let mut blocks: Vec<BlockSpec> = self
            .blocks
            .iter()
            .map(|b| {
                let mut tags: Vec<String> =
                    b.tags.iter().map(|t| t.trim().to_string()).collect();
                sort_dedup(&mut tags);
                let mut paths: Vec<String> =
                    b.paths.iter().map(|p| normalize_rel_path(p)).collect();
                sort_dedup(&mut paths);
                let mut symbols: Vec<String> =
                    b.symbols.iter().map(|s| s.trim().to_string()).collect();
                sort_dedup(&mut symbols);
                BlockSpec {
                    id: b.id.trim().to_string(),
                    zone: b.zone.trim().to_string(),
                    status: b.status,
                    tags,
                    summary: b.summary.trim().to_string(),
                    paths,
                    facade: b.facade.as_ref().map(|f| normalize_rel_path(f)),
                    symbols,
                }
            })
            .collect();
        blocks.sort_by(|a, b| a.id.cmp(&b.id));

        // Bevarar ordningen i flow.steps och matrix.rows/cols eftersom de är meningsbärande sekvenser.
        let mut flows: Vec<FlowSpec> = self.flows.clone();
        flows.sort_by(|a, b| a.id.cmp(&b.id));

        let mut matrices: Vec<MatrixSpec> = self.matrices.clone();
        matrices.sort_by(|a, b| a.id.cmp(&b.id));

        ArchSpec {
            schema_version: self.schema_version,
            includes,
            meta: MetaSpec {
                project: self.meta.project.trim().to_string(),
                languages,
                roots,
            },
            rules: RulesSpec {
                max_file_lines: self.rules.max_file_lines,
                allow_cycles: self.rules.allow_cycles,
                unmapped_file_mode: self.rules.unmapped_file_mode,
                forbid_tag_deps,
            },
            zones,
            blocks,
            flows,
            matrices,
        }
    }

    pub fn to_canonical_json(&self) -> Result<String, SchemaError> {
        self.validate()?;
        let norm = self.normalized();
        let mut json = serde_json::to_string_pretty(&norm)
            .map_err(|e| SchemaError::new(format!("Kunde inte serialisera arch.json: {e}")))?;
        json.push('\n');
        Ok(json)
    }

    fn languages_trimmed(&self) -> Vec<String> {
        self.meta
            .languages
            .iter()
            .map(|l| l.trim().to_string())
            .collect()
    }
}

fn sort_dedup(items: &mut Vec<String>) {
    items.sort();
    items.dedup();
}
