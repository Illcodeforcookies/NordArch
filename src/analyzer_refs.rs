use super::analyzer_types::{AnalyzerError, ArchitectureAnalysis, FileEdge};
use crate::schema::ObservedFile;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(super) struct SymbolRefIndex<'a> {
    by_symbol: HashMap<&'a str, Vec<usize>>,
    path_to_idx: HashMap<&'a str, usize>,
}

impl<'a> SymbolRefIndex<'a> {
    pub(super) fn build(files: &'a [ObservedFile]) -> Self {
        let mut by_symbol: HashMap<&'a str, Vec<usize>> = HashMap::new();
        let mut path_to_idx: HashMap<&'a str, usize> = HashMap::with_capacity(files.len());
        let mut add_key = |sym: &'a str, idx: usize| {
            let list = by_symbol.entry(sym).or_default();
            if list.last().copied() != Some(idx) {
                list.push(idx);
            }
        };

        for (idx, f) in files.iter().enumerate() {
            path_to_idx.insert(f.path.as_str(), idx);
            for r in &f.refs {
                add_key(r.as_str(), idx);
            }
            for re in &f.reexports {
                if let Some(sym) = re.symbol.as_deref() {
                    add_key(sym, idx);
                }
                if let Some(alias) = re.alias.as_deref() {
                    add_key(alias, idx);
                }
                if re.symbol.is_none() {
                    if let Some(tail) = re.source.rsplit(['.', ':']).next() {
                        add_key(tail, idx);
                    }
                }
            }
            for imp in &f.imports {
                add_key(imp.as_str(), idx);
                if let Some(tail) = imp.rsplit("::").next() {
                    add_key(tail, idx);
                }
                if let Some(tail) = imp.rsplit('.').next() {
                    add_key(tail, idx);
                }
            }
        }
        Self {
            by_symbol,
            path_to_idx,
        }
    }

    fn candidates(&self, symbol_name: &str) -> &[usize] {
        self.by_symbol.get(symbol_name).map(Vec::as_slice).unwrap_or(&[])
    }

    fn is_cs_family(&self, files: &[ObservedFile], def_path: &str) -> bool {
        self.path_to_idx
            .get(def_path)
            .and_then(|&idx| files.get(idx))
            .is_some_and(|f| matches!(f.language.as_deref(), Some("csharp" | "axaml")))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum RefKind {
    Import,
    Reexport,
    Usage,
    Axaml,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ContractUsageStatus {
    Used,
    Facade,
    Entrypoint,
    Allowed,
    PossiblyUnused,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SymbolDefinition {
    pub name: String,
    pub kind: String,
    pub path: String,
    pub line: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    pub signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SymbolReference {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<String>,
    pub ref_kind: RefKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via_reexport: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RefsReport {
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_filter: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub definitions: Vec<SymbolDefinition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<SymbolReference>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caller_blocks: Vec<String>,
    pub total_references: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContractUsage {
    pub name: String,
    pub line: usize,
    pub ref_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caller_blocks: Vec<String>,
    pub status: ContractUsageStatus,
}

pub fn compute_refs_report(
    analysis: &ArchitectureAnalysis,
    raw_query: &str,
    zone_filter: Option<&str>,
) -> Result<RefsReport, AnalyzerError> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return Err(AnalyzerError::new("Ange ett symbolnamn att slå upp."));
    }
    if let Some(zf) = zone_filter {
        if !analysis.spec.zones.iter().any(|z| z.id == zf) {
            return Err(AnalyzerError::new(format!("Okänd zon: '{zf}'.")));
        }
    }

    let (block_filter, symbol_query) = match trimmed.split_once("::") {
        Some((b, s)) if !b.trim().is_empty() && !s.trim().is_empty() => {
            let bid = b.trim().to_string();
            if !analysis.spec.blocks.iter().any(|blk| blk.id == bid) {
                return Err(AnalyzerError::new(format!("Okänd byggkloss: '{bid}'.")));
            }
            (Some(bid), s.trim().to_string())
        }
        _ => (None, trimmed.to_string()),
    };

    let block_zone: BTreeMap<&str, &str> = analysis
        .spec
        .blocks
        .iter()
        .map(|b| (b.id.as_str(), b.zone.as_str()))
        .collect();

    let mut definitions = collect_definitions(
        analysis,
        &symbol_query,
        block_filter.as_deref(),
        zone_filter,
        &block_zone,
        true,
    );
    if definitions.is_empty() {
        definitions = collect_definitions(
            analysis,
            &symbol_query,
            block_filter.as_deref(),
            zone_filter,
            &block_zone,
            false,
        );
    }

    let edges_by_target = build_edges_by_target(&analysis.file_edges);
    let ref_index = SymbolRefIndex::build(&analysis.files);
    let mut ref_map: BTreeMap<String, SymbolReference> = BTreeMap::new();
    for def in &definitions {
        let refs_for_def = find_references_fast(
            analysis,
            &def.path,
            def.block_id.as_deref(),
            &def.name,
            &block_zone,
            &edges_by_target,
            &ref_index,
        );
        for r in refs_for_def {
            ref_map.entry(r.path.clone()).or_insert(r);
        }
    }

    let references: Vec<SymbolReference> = ref_map.into_values().collect();
    let mut caller_blocks_set = BTreeSet::new();
    for r in &references {
        if let Some(bid) = &r.block_id {
            caller_blocks_set.insert(bid.clone());
        }
    }
    let caller_blocks: Vec<String> = caller_blocks_set.into_iter().collect();
    let total_references = references.len();

    Ok(RefsReport {
        query: trimmed.to_string(),
        block_filter,
        definitions,
        references,
        caller_blocks,
        total_references,
    })
}

fn collect_definitions(
    analysis: &ArchitectureAnalysis,
    symbol_query: &str,
    block_filter: Option<&str>,
    zone_filter: Option<&str>,
    block_zone: &BTreeMap<&str, &str>,
    exact_case: bool,
) -> Vec<SymbolDefinition> {
    let matches_name = |candidate: &str| -> bool {
        if exact_case {
            candidate == symbol_query
        } else {
            candidate.eq_ignore_ascii_case(symbol_query)
        }
    };

    let mut defs = Vec::new();
    for f in &analysis.files {
        if let Some(bf) = block_filter {
            if f.block_id.as_deref() != Some(bf) {
                continue;
            }
        }
        let z_id = f
            .block_id
            .as_deref()
            .and_then(|bid| block_zone.get(bid).copied())
            .map(str::to_string);
        if let Some(zf) = zone_filter {
            if z_id.as_deref() != Some(zf) {
                continue;
            }
        }

        let mut found_in_contracts = false;
        for c in &f.contracts {
            if matches_name(&c.name) {
                found_in_contracts = true;
                defs.push(SymbolDefinition {
                    name: c.name.clone(),
                    kind: contract_kind_str(c.kind).to_string(),
                    path: f.path.clone(),
                    line: c.line,
                    block_id: f.block_id.clone(),
                    zone_id: z_id.clone(),
                    signature: c.signature.clone(),
                    owner_name: None,
                });
            }
            for m in &c.members {
                if matches_name(&m.name) {
                    found_in_contracts = true;
                    defs.push(SymbolDefinition {
                        name: m.name.clone(),
                        kind: contract_kind_str(m.kind).to_string(),
                        path: f.path.clone(),
                        line: m.line,
                        block_id: f.block_id.clone(),
                        zone_id: z_id.clone(),
                        signature: m.signature.clone(),
                        owner_name: Some(c.name.clone()),
                    });
                }
            }
        }

        if !found_in_contracts {
            for sym in &f.symbols {
                if matches_name(sym) {
                    defs.push(SymbolDefinition {
                        name: sym.clone(),
                        kind: "symbol".to_string(),
                        path: f.path.clone(),
                        line: 1,
                        block_id: f.block_id.clone(),
                        zone_id: z_id.clone(),
                        signature: sym.clone(),
                        owner_name: None,
                    });
                }
            }
        }
    }

    defs.sort_by(|a, b| (&a.path, a.line, &a.name).cmp(&(&b.path, b.line, &b.name)));
    defs
}

pub(super) fn build_edges_by_target(
    file_edges: &[FileEdge],
) -> BTreeMap<&str, Vec<&FileEdge>> {
    let mut map: BTreeMap<&str, Vec<&FileEdge>> = BTreeMap::new();
    for edge in file_edges {
        map.entry(edge.to.as_str()).or_default().push(edge);
        for mid in &edge.via_reexport {
            map.entry(mid.as_str()).or_default().push(edge);
        }
    }
    map
}

pub(super) fn find_references_fast(
    analysis: &ArchitectureAnalysis,
    def_path: &str,
    def_block: Option<&str>,
    symbol_name: &str,
    block_zone: &BTreeMap<&str, &str>,
    edges_by_target: &BTreeMap<&str, Vec<&FileEdge>>,
    ref_index: &SymbolRefIndex<'_>,
) -> Vec<SymbolReference> {
    let candidates = ref_index.candidates(symbol_name);
    if candidates.is_empty() {
        return Vec::new();
    }
    let mut edges_by_from: BTreeMap<&str, Vec<&FileEdge>> = BTreeMap::new();
    if let Some(list) = edges_by_target.get(def_path) {
        for edge in list {
            edges_by_from.entry(edge.from.as_str()).or_default().push(*edge);
        }
    }
    let def_is_cs_family = ref_index.is_cs_family(&analysis.files, def_path);

    let mut out = Vec::new();
    for &idx in candidates {
        let f = &analysis.files[idx];
        if f.path == def_path {
            continue;
        }
        let matching_edges = edges_by_from.get(f.path.as_str());
        let is_axaml = f.language.as_deref() == Some("axaml");
        let allow_same_block = is_axaml
            || (def_is_cs_family && f.language.as_deref() == Some("csharp"));
        let same_block =
            allow_same_block && def_block.is_some() && f.block_id.as_deref() == def_block;
        if matching_edges.is_none() && !same_block {
            continue;
        }

        let has_ref_ident = f.refs.binary_search_by(|r| r.as_str().cmp(symbol_name)).is_ok();
        let has_reexport = file_reexports_symbol(f, symbol_name);
        let has_import = file_imports_symbol(f, symbol_name);
        if !has_ref_ident && !has_reexport && !has_import {
            continue;
        }

        let ref_kind = if is_axaml {
            RefKind::Axaml
        } else if has_reexport {
            RefKind::Reexport
        } else if has_import {
            RefKind::Import
        } else {
            RefKind::Usage
        };

        let via_reexport = matching_edges
            .and_then(|list| list.iter().find(|e| !e.via_reexport.is_empty()))
            .map(|e| e.via_reexport.clone())
            .unwrap_or_default();
        let zone_id = f
            .block_id
            .as_deref()
            .and_then(|bid| block_zone.get(bid).copied())
            .map(str::to_string);

        out.push(SymbolReference {
            path: f.path.clone(),
            block_id: f.block_id.clone(),
            zone_id,
            ref_kind,
            via_reexport,
        });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

pub(super) fn file_reexports_symbol(file: &ObservedFile, sym: &str) -> bool {
    file.reexports.iter().any(|r| {
        r.symbol.as_deref() == Some(sym)
            || r.alias.as_deref() == Some(sym)
            || (r.symbol.is_none()
                && r.source.rsplit(['.', ':']).next() == Some(sym))
    })
}

fn file_imports_symbol(file: &ObservedFile, sym: &str) -> bool {
    file.imports.iter().any(|imp| {
        imp == sym
            || imp.rsplit("::").next() == Some(sym)
            || imp.rsplit('.').next() == Some(sym)
    })
}

pub(super) fn contract_kind_str(kind: crate::schema::ContractKind) -> &'static str {
    use crate::schema::ContractKind;
    match kind {
        ContractKind::Function => "function",
        ContractKind::Class => "class",
        ContractKind::Struct => "struct",
        ContractKind::Enum => "enum",
        ContractKind::Interface => "interface",
        ContractKind::Trait => "trait",
        ContractKind::Record => "record",
        ContractKind::Type => "type",
        ContractKind::Const => "const",
        ContractKind::Method => "method",
        ContractKind::Property => "property",
        ContractKind::Field => "field",
        ContractKind::Table => "table",
        ContractKind::View => "view",
        ContractKind::Trigger => "trigger",
        ContractKind::Index => "index",
    }
}
