use nordarch::analyzer::BlockMatcher;
use nordarch::schema::ArchSpec;
use std::collections::{BTreeMap, BTreeSet};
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
    let raw = std::fs::read_to_string(repo_root().join("docs").join("arch.json"))
        .expect("docs/arch.json måste finnas");
    let spec = ArchSpec::from_json_str(&raw).expect("docs/arch.json måste klara validate()");
    let matcher = BlockMatcher::new(&spec).expect("BlockMatcher");
    let pure_blocks: BTreeSet<&str> = spec
        .blocks
        .iter()
        .filter(|b| b.tags.iter().any(|t| t == "pure"))
        .map(|b| b.id.as_str())
        .collect();

    let mut checked_count = 0usize;
    for entry in std::fs::read_dir(repo_root().join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let fname = path.file_name().unwrap().to_str().unwrap();
        let rel = format!("src/{fname}");
        let Some(bid) = matcher.match_path(&rel) else {
            continue;
        };
        if !pure_blocks.contains(bid.as_str()) {
            continue;
        }
        checked_count += 1;
        let src = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("Kunde inte läsa {rel}: {e}"));
        for forbidden in ["crate::storage", "std::fs", "std::net", "std::process"] {
            assert!(
                !src.contains(forbidden),
                "Ren modul {rel} (kloss '{bid}') får inte referera till {forbidden}"
            );
        }
    }
    assert!(
        checked_count >= 35,
        "Dynamisk pure-kontroll borde ha täckt minst 35 moduler, fick {checked_count}"
    );
}

#[test]
fn ui_i18n_sv_and_en_keys_and_placeholders_match() {
    let mut sv_all = BTreeMap::new();
    let mut en_all = BTreeMap::new();
    for rel in [
        "ui/i18n.js",
        "ui/i18n_lenses.js",
        "ui/i18n_heat.js",
        "ui/i18n_fas7.js",
        "ui/i18n_v2.js",
    ] {
        let text = std::fs::read_to_string(repo_root().join(rel))
            .unwrap_or_else(|e| panic!("Kunde inte läsa {rel}: {e}"));
        let (sv, en) = parse_js_i18n_sections(&text);
        assert!(!sv.is_empty() && !en.is_empty(), "{rel} måste ha både sv och en");
        sv_all.extend(sv);
        en_all.extend(en);
    }

    let sv_keys: BTreeSet<&String> = sv_all.keys().collect();
    let en_keys: BTreeSet<&String> = en_all.keys().collect();
    let only_sv: Vec<_> = sv_keys.difference(&en_keys).collect();
    let only_en: Vec<_> = en_keys.difference(&sv_keys).collect();
    assert!(only_sv.is_empty(), "Nycklar bara i SV: {only_sv:?}");
    assert!(only_en.is_empty(), "Nycklar bara i EN: {only_en:?}");

    for (k, sv_val) in &sv_all {
        let en_val = &en_all[k];
        assert_eq!(
            extract_placeholders(sv_val),
            extract_placeholders(en_val),
            "Placeholder-avvikelse för i18n-nyckel '{k}': sv='{sv_val}' vs en='{en_val}'"
        );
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

fn parse_js_i18n_sections(src: &str) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut sv = BTreeMap::new();
    let mut en = BTreeMap::new();
    let mut cur: Option<&str> = None;
    for line in src.lines() {
        let trimmed = line.trim();
        if trimmed == "sv: {" {
            cur = Some("sv");
            continue;
        }
        if trimmed == "en: {" {
            cur = Some("en");
            continue;
        }
        if cur.is_some() && (trimmed == "}," || trimmed == "}") {
            cur = None;
            continue;
        }
        if let Some(lang) = cur {
            if let Some(rest) = trimmed.strip_prefix('"') {
                if let Some((key, after_key)) = rest.split_once("\":") {
                    let val = after_key.trim().trim_end_matches(',').trim().to_string();
                    if lang == "sv" {
                        sv.insert(key.to_string(), val);
                    } else {
                        en.insert(key.to_string(), val);
                    }
                }
            }
        }
    }
    (sv, en)
}

fn extract_placeholders(raw: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = raw;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            let ph = &after[..close];
            if !ph.is_empty() && ph.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                out.insert(ph.to_string());
            }
            rest = &after[close + 1..];
        } else {
            break;
        }
    }
    out
}
