use std::path::{Path, PathBuf};
use std::process::Command;

fn parse_version_key(name: &str) -> Vec<u32> {
    name.split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect()
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("WINSDK_RC") {
        let p = PathBuf::from(explicit.trim());
        if p.is_file() {
            return Some(p);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if kits_bin.is_dir() {
        let mut versions: Vec<(Vec<u32>, PathBuf)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(kits_bin) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let rc = path.join("x64").join("rc.exe");
                if !rc.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                versions.push((parse_version_key(&name), rc));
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
    let manifest_dir = match std::env::var_os("CARGO_MANIFEST_DIR") {
        Some(v) => PathBuf::from(v),
        None => return,
    };
    let out_dir = match std::env::var_os("OUT_DIR") {
        Some(v) => PathBuf::from(v),
        None => return,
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

    let rc_exe = match find_rc_exe() {
        Some(p) => p,
        None => {
            println!(
                "cargo:warning=Hittade inte rc.exe (Windows SDK); bygger utan inbäddad ikon och versionsinfo."
            );
            return;
        }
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

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/nordarch.rc");
    println!("cargo:rerun-if-changed=packaging/nordarch.ico");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "msvc" {
        println!("cargo:rustc-link-arg=/STACK:8388608");
    }
    if target_os == "windows" && target_env == "msvc" {
        compile_windows_resources();
    }
}
