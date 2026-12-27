use super::analyzer_types::ArchitectureAnalysis;
use crate::schema::ContractKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TableAccessEntry {
    pub table: String,
    pub writers: Vec<String>,
    pub readers: Vec<String>,
    pub multi_writer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AxamlBindingCheck {
    pub file: String,
    pub block_id: Option<String>,
    pub data_type: String,
    pub property: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DataflowReport {
    pub tables: Vec<TableAccessEntry>,
    pub axaml_bindings: Vec<AxamlBindingCheck>,
}

pub fn compute_dataflow_report(analysis: &ArchitectureAnalysis) -> DataflowReport {
    let mut table_access: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    let mut type_members: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for f in &analysis.files {
        let owner = f.block_id.as_deref().unwrap_or(f.path.as_str());
        for imp in &f.imports {
            if let Some(tbl) = imp.strip_prefix("sql_write::") {
                let key = tbl.to_ascii_lowercase();
                if !key.is_empty() {
                    table_access
                        .entry(key)
                        .or_default()
                        .0
                        .insert(owner.to_string());
                }
            } else if let Some(tbl) = imp.strip_prefix("sql_read::") {
                let key = tbl.to_ascii_lowercase();
                if !key.is_empty() {
                    table_access
                        .entry(key)
                        .or_default()
                        .1
                        .insert(owner.to_string());
                }
            }
        }

        if f.language.as_deref() != Some("axaml") {
            for c in &f.contracts {
                if !matches!(
                    c.kind,
                    ContractKind::Class
                        | ContractKind::Struct
                        | ContractKind::Record
                        | ContractKind::Interface
                ) {
                    continue;
                }
                let entry = type_members.entry(c.name.clone()).or_default();
                for m in &c.members {
                    if !m.name.is_empty() {
                        entry.insert(m.name.clone());
                    }
                }
            }
        }
    }

    let tables = table_access
        .into_iter()
        .map(|(table, (writers_set, readers_set))| {
            let writers: Vec<String> = writers_set.into_iter().collect();
            let readers: Vec<String> = readers_set.into_iter().collect();
            let multi_writer = writers.len() > 1;
            TableAccessEntry {
                table,
                writers,
                readers,
                multi_writer,
            }
        })
        .collect();

    let mut binding_set: BTreeSet<(String, Option<String>, String, String, String)> =
        BTreeSet::new();
    for f in &analysis.files {
        for imp in &f.imports {
            let Some(rest) = imp.strip_prefix("axaml_binding::") else {
                continue;
            };
            let Some((data_type, property)) = rest.split_once("::") else {
                continue;
            };
            if data_type.is_empty() || property.is_empty() {
                continue;
            }
            let status = match type_members.get(data_type) {
                None => "unknown_type",
                Some(members) if members.contains(property) => "ok",
                Some(_) => "missing",
            };
            binding_set.insert((
                f.path.clone(),
                f.block_id.clone(),
                data_type.to_string(),
                property.to_string(),
                status.to_string(),
            ));
        }
    }

    let axaml_bindings = binding_set
        .into_iter()
        .map(|(file, block_id, data_type, property, status)| AxamlBindingCheck {
            file,
            block_id,
            data_type,
            property,
            status,
        })
        .collect();

    DataflowReport {
        tables,
        axaml_bindings,
    }
}
