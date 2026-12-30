use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn parse_version_key(name: &str) -> Vec<u32> {
    name.split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect()
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(explicit) = env::var("WINSDK_RC") {
        let p = PathBuf::from(explicit.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if kits_bin.is_dir() {
        let mut versions: Vec<(Vec<u32>, PathBuf)> = Vec::new();
        if let Ok(entries) = fs::read_dir(kits_bin) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let rc = path.join("x64").join("rc.exe");
                if rc.is_file() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    versions.push((parse_version_key(&name), rc));
                }
            }
        }
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((_, rc)) = versions.into_iter().next() {
            return Some(rc);
        }
    }
    None
}

fn compile_windows_resources() {
    let Some(manifest_dir) = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        return;
    };
    let Some(out_dir) = env::var_os("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let packaging_dir = manifest_dir.join("packaging");
    let rc_file = packaging_dir.join("nordarch.rc");
    let ico_file = packaging_dir.join("nordarch.ico");
    if !rc_file.is_file() || !ico_file.is_file() {
        println!(
            "cargo:warning=Saknar packaging/nordarch.rc eller packaging/nordarch.ico; hoppar över Win32-resurser."
        );
        return;
    }
    let Some(rc_exe) = find_rc_exe() else {
        println!(
            "cargo:warning=Hittade inte rc.exe (Windows SDK); bygger utan inbäddad ikon och versionsinfo."
        );
        return;
    };
    let res_path = out_dir.join("nordarch.res");
    let output = Command::new(&rc_exe)
        .current_dir(&packaging_dir)
        .args(["/nologo", "/c", "65001", "/fo"])
        .arg(&res_path)
        .arg(&rc_file)
        .output()
        .unwrap_or_else(|e| panic!("Kunde inte starta {}: {e}", rc_exe.display()));
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!(
            "rc.exe misslyckades (exit {:?}):\nstdout:\n{stdout}\nstderr:\n{stderr}",
            output.status.code()
        );
    }
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}

fn extract_placeholders(template: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(rel_end) = template[i + 1..].find('}') {
                let inner = &template[i + 1..i + 1 + rel_end];
                if !inner.is_empty()
                    && inner
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
                {
                    set.insert(inner.to_string());
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    set
}

fn load_locale(path: &Path) -> BTreeMap<String, String> {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {e}", path.display()));
    serde_json::from_str::<BTreeMap<String, String>>(&raw)
        .unwrap_or_else(|e| panic!("Invalid flat JSON object in {}: {e}", path.display()))
}

fn write_table(out: &mut String, name: &str, map: &BTreeMap<String, String>) {
    out.push_str(&format!("pub(super) const {name}: &[(&str, &str)] = &[\n"));
    for (k, v) in map {
        out.push_str(&format!("    ({k:?}, {v:?}),\n"));
    }
    out.push_str("];\n\n");
}

fn generate_locales() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let sv_path = manifest_dir.join("locales").join("sv.json");
    let en_path = manifest_dir.join("locales").join("en.json");

    println!("cargo:rerun-if-changed={}", sv_path.display());
    println!("cargo:rerun-if-changed={}", en_path.display());

    let sv = load_locale(&sv_path);
    let en = load_locale(&en_path);
    let sv_keys: BTreeSet<&String> = sv.keys().collect();
    let en_keys: BTreeSet<&String> = en.keys().collect();
    let only_sv: Vec<_> = sv_keys.difference(&en_keys).collect();
    let only_en: Vec<_> = en_keys.difference(&sv_keys).collect();
    assert!(
        only_sv.is_empty() && only_en.is_empty(),
        "Locale key mismatch! only in sv.json: {only_sv:?}; only in en.json: {only_en:?}"
    );
    for (k, sv_val) in &sv {
        let en_val = &en[k];
        let sv_ph = extract_placeholders(sv_val);
        let en_ph = extract_placeholders(en_val);
        assert_eq!(
            sv_ph, en_ph,
            "Locale placeholder mismatch for '{k}': sv={sv_ph:?} ({sv_val:?}) vs en={en_ph:?} ({en_val:?})"
        );
    }

    let mut generated = String::new();
    write_table(&mut generated, "SV_LOCALE", &sv);
    write_table(&mut generated, "EN_LOCALE", &en);
    generated.push_str(&format!(
        "pub(super) const SV_LOCALE_JSON: &str = {:?};\n",
        serde_json::to_string(&sv).expect("serialize sv json")
    ));
    generated.push_str(&format!(
        "pub(super) const EN_LOCALE_JSON: &str = {:?};\n",
        serde_json::to_string(&en).expect("serialize en json")
    ));

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(out_dir.join("locales_generated.rs"), generated)
        .expect("Failed to write locales_generated.rs");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/nordarch.rc");
    println!("cargo:rerun-if-changed=packaging/nordarch.ico");

    generate_locales();

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        println!("cargo:rustc-link-arg=/STACK:8388608");
    }
    if target_os == "windows" && target_env == "msvc" {
        compile_windows_resources();
    }
}
