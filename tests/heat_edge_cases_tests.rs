mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{estimate_tokens, format_heat, FormatOptions, OutputLang};
use nordarch::analyzer::{
    compute_heat_report, evaluate_architecture_full, GitCommitTouch, GitFileTouch,
    DEFAULT_MIN_SHARED_COMMITS, MAX_HEAT_COMMITS,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::storage::{load_arch_spec, load_or_scan_project};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::Command;
use std::time::Duration;

fn http_get(port: u16, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP header separator");
    let head = String::from_utf8_lossy(&raw[..split]);
    let status: u16 = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let body = String::from_utf8(raw[split + 4..].to_vec()).expect("UTF-8");
    (status, body)
}

fn write_simple_fixture(dir: &TempDirGuard) {
    let r = dir.path();
    write_utf8(
        &r.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": { "project": "HeatEdge", "languages": ["python"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "alpha", "zone": "core", "status": "active", "summary": "Alpha", "paths": ["src/alpha/*.py"] }
  ]
}"#,
    );
    write_utf8(&r.join("src/alpha/mod.py"), "def f() -> int:\n    return 1\n");
}

#[test]
fn empty_git_repo_zero_commits_works_cleanly_in_cli_and_http_read_only() {
    let tmp = TempDirGuard::new("heat_empty_git_repo");
    write_simple_fixture(&tmp);
    let init = Command::new("git")
        .arg("-C")
        .arg(tmp.path())
        .arg("init")
        .output()
        .expect("git init");
    assert!(
        init.status.success(),
        "git init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    let snap_before = snapshot_tree(tmp.path());
    let exe = env!("CARGO_BIN_EXE_nordarch");
    let root = tmp.path().to_str().unwrap();

    let out_json = Command::new(exe)
        .args(["heat", "--root", root, "--days", "30", "--json"])
        .output()
        .unwrap();
    assert!(
        out_json.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out_json.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!(v["total_commits"], 0);
    assert_eq!(v["analyzed_commits"], 0);
    assert_eq!(v["blocks"].as_array().unwrap().len(), 0);
    assert_eq!(v["hidden_couplings"].as_array().unwrap().len(), 0);
    assert_eq!(v["commit_limit"], MAX_HEAT_COMMITS);
    assert_eq!(v["commit_limit_reached"], false);

    let out_sv = Command::new(exe)
        .args(["heat", "--root", root, "--days", "30", "--lang", "sv"])
        .output()
        .unwrap();
    assert!(out_sv.status.success());
    let sv_txt = String::from_utf8_lossy(&out_sv.stdout);
    assert!(sv_txt.contains("Inga källkodsändringar hittades"), "{sv_txt}");
    assert!(!sv_txt.contains("OBS:"));

    let out_en = Command::new(exe)
        .args(["heat", "--root", root, "--days", "30", "--lang", "en"])
        .output()
        .unwrap();
    assert!(out_en.status.success());
    let en_txt = String::from_utf8_lossy(&out_en.stdout);
    assert!(en_txt.contains("No source changes found"), "{en_txt}");
    assert!(!en_txt.contains("NOTE:"));

    let handle = start_ui_server(UiServerConfig {
        project_root: tmp.path().to_path_buf(),
        arch_path: tmp.path().join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    })
    .unwrap();
    let (status, body) = http_get(handle.port(), "/api/heat?days=30");
    handle.shutdown();

    assert_eq!(status, 200);
    let hv: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(hv["available"], true);
    assert_eq!(hv["report"]["total_commits"], 0);
    assert_eq!(hv["report"]["commit_limit"], MAX_HEAT_COMMITS);
    assert_eq!(hv["report"]["commit_limit_reached"], false);
    assert_eq!(snapshot_tree(tmp.path()), snap_before);
}

#[test]
fn commit_limit_cap_triggers_notice_in_report_and_cli_sv_en() {
    let tmp = TempDirGuard::new("heat_commit_limit_cap");
    write_simple_fixture(&tmp);
    let spec = load_arch_spec(&tmp.path().join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();

    let commits: Vec<GitCommitTouch> = (0..=MAX_HEAT_COMMITS)
        .map(|i| GitCommitTouch {
            hash: format!("h{i:04}"),
            date: "2026-12-10".to_string(),
            files: vec![GitFileTouch {
                path: "src/alpha/mod.py".to_string(),
                added: 1,
                deleted: 0,
            }],
        })
        .collect();

    let capped =
        compute_heat_report(&analysis, &commits, 30, DEFAULT_MIN_SHARED_COMMITS, None, false)
            .unwrap();
    assert_eq!(capped.total_commits, MAX_HEAT_COMMITS);
    assert_eq!(capped.commit_limit, MAX_HEAT_COMMITS);
    assert!(capped.commit_limit_reached);

    let sv_out = format_heat(
        &capped,
        &FormatOptions {
            max_tokens: 200,
            json: false,
            lang: OutputLang::Sv,
        },
    );
    assert!(sv_out.contains("OBS:") && sv_out.contains("2000"), "{sv_out}");

    let en_out = format_heat(
        &capped,
        &FormatOptions {
            max_tokens: 200,
            json: false,
            lang: OutputLang::En,
        },
    );
    assert!(en_out.contains("NOTE:") && en_out.contains("2000"), "{en_out}");

    let tight_en = format_heat(
        &capped,
        &FormatOptions {
            max_tokens: 60,
            json: false,
            lang: OutputLang::En,
        },
    );
    assert!(estimate_tokens(&tight_en) <= 60, "tight_en={tight_en}");

    let uncapped = compute_heat_report(
        &analysis,
        &commits[..3],
        30,
        DEFAULT_MIN_SHARED_COMMITS,
        None,
        false,
    )
    .unwrap();
    assert!(!uncapped.commit_limit_reached);
    let sv_plain = format_heat(
        &uncapped,
        &FormatOptions {
            max_tokens: 200,
            json: false,
            lang: OutputLang::Sv,
        },
    );
    assert!(!sv_plain.contains("OBS:"), "{sv_plain}");
    let en_plain = format_heat(
        &uncapped,
        &FormatOptions {
            max_tokens: 200,
            json: false,
            lang: OutputLang::En,
        },
    );
    assert!(!en_plain.contains("NOTE:"), "{en_plain}");
}
