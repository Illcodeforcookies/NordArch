use nordarch::schema::ArchSpec;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn docs_arch_json_is_valid() {
    let raw = std::fs::read_to_string(repo_root().join("docs").join("arch.json"))
        .expect("docs/arch.json måste finnas");
    let spec = ArchSpec::from_json_str(&raw).expect("docs/arch.json måste klara validate()");
    assert_eq!(spec.meta.project, "NordArch");
}

#[test]
fn pure_modules_have_zero_io_or_storage_dependencies() {
    for file in [
        "schema.rs",
        "schema_contracts.rs",
        "schema_types.rs",
        "schema_validate.rs",
        "scanner_cs.rs",
        "scanner_cs_axaml.rs",
        "scanner_cs_contracts.rs",
        "scanner_cs_lexer.rs",
        "scanner_cs_proj.rs",
        "scanner_cs_refs.rs",
        "scanner_py.rs",
        "scanner_py_contracts.rs",
        "scanner_py_refs.rs",
        "scanner_rs.rs",
        "scanner_rs_attrs.rs",
        "scanner_rs_contracts.rs",
        "scanner_rs_refs.rs",
        "scanner_ts.rs",
        "scanner_ts_contracts.rs",
        "analyzer.rs",
        "analyzer_api.rs",
        "analyzer_diff.rs",
        "analyzer_types.rs",
        "analyzer_docs.rs",
        "analyzer_init.rs",
        "analyzer_refs.rs",
        "analyzer_resolve.rs",
        "analyzer_resolve_cs.rs",
        "analyzer_resolve_py.rs",
        "analyzer_resolve_rs.rs",
        "analyzer_resolve_ts.rs",
        "analyzer_rules.rs",
        "analyzer_graph.rs",
        "analyzer_layout.rs",
        "analyzer_layout_edges.rs",
        "analyzer_lenses.rs",
        "analyzer_patch.rs",
        "analyzer_query.rs",
        "analyzer_path.rs",
        "agent_format.rs",
        "agent_format_i18n.rs",
        "agent_format_lenses.rs",
        "agent_format_write.rs",
    ] {
        let path = repo_root().join("src").join(file);
        let src = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("Kunde inte läsa src/{file}: {e}"));
        for forbidden in ["crate::storage", "std::fs", "std::net", "std::process"] {
            assert!(
                !src.contains(forbidden),
                "Ren modul src/{file} får inte referera till {forbidden}"
            );
        }
    }
}

#[test]
fn cargo_lock_contains_no_lgpl_malachite_or_disallowed_crates() {
    let lock = std::fs::read_to_string(repo_root().join("Cargo.lock"))
        .expect("Cargo.lock måste finnas");
    for forbidden in [
        "name = \"malachite",
        "name = \"elk",
        "name = \"graphviz",
        "name = \"cc\"",
        "name = \"tree-sitter",
    ] {
        assert!(
            !lock.contains(forbidden),
            "Cargo.lock får aldrig dra in förbjuden LGPL/EPL-crate ({forbidden})"
        );
    }
}

#[test]
fn all_rust_source_and_test_files_stay_within_600_lines() {
    fn check_dir(dir: &Path) {
        if !dir.exists() {
            return;
        }
        for entry in std::fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                check_dir(&p);
            } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                let count = text.lines().count();
                assert!(
                    count <= 600,
                    "{} har {} rader (max 600)",
                    p.display(),
                    count
                );
            }
        }
    }
    check_dir(&repo_root().join("src"));
    check_dir(&repo_root().join("tests"));
}
