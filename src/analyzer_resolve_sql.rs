use super::analyzer_types::{EdgeKind, FileEdge};
use crate::schema::ObservedFile;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct SqlIndex {
    table_to_files: BTreeMap<String, Vec<String>>,
}

impl SqlIndex {
    pub(super) fn build(files: &[ObservedFile]) -> Self {
        let mut table_to_files: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for f in files {
            if f.language.as_deref() != Some("sql")
                && !f.path.to_ascii_lowercase().ends_with(".sql")
            {
                continue;
            }
            for m in &f.modules {
                if matches!(m.path_attr.as_deref(), Some("sql_table" | "sql_view")) {
                    table_to_files
                        .entry(m.name.to_ascii_lowercase())
                        .or_default()
                        .push(f.path.clone());
                }
            }
        }
        for list in table_to_files.values_mut() {
            list.sort();
            list.dedup();
        }
        Self { table_to_files }
    }
}

pub(super) fn collect_sql_edges(
    file: &ObservedFile,
    idx: &SqlIndex,
    edges: &mut BTreeSet<FileEdge>,
) {
    for imp in &file.imports {
        let Some(tbl) = imp.strip_prefix("sql_ref::") else {
            continue;
        };
        let Some(targets) = idx.table_to_files.get(&tbl.to_ascii_lowercase()) else {
            continue;
        };
        for target in targets {
            if target != &file.path {
                edges.insert(FileEdge {
                    from: file.path.clone(),
                    to: target.clone(),
                    via_reexport: Vec::new(),
                    kind: EdgeKind::DirectImport,
                });
            }
        }
    }
}
