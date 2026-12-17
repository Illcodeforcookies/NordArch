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
fn schema_module_has_zero_internal_or_io_dependencies() {
    for file in ["schema.rs", "schema_validate.rs"] {
        let schema_src = std::fs::read_to_string(repo_root().join("src").join(file))
            .expect("schema-fil måste finnas");
        for forbidden in ["crate::storage", "std::fs", "std::net", "std::process"] {
            assert!(
                !schema_src.contains(forbidden),
                "src/{file} får inte referera till {forbidden}"
            );
        }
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
