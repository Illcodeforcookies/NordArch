mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{format_cleanup, FormatOptions, OutputLang};
use nordarch::analyzer::{
    apply_allow_unused_toggle, compute_api_report, compute_cleanup_report,
    evaluate_architecture_full, ContractUsageStatus,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::schema::ArchSpec;
use nordarch::storage::{
    load_arch_spec, load_arch_spec_in_root, load_or_scan_project, mutate_arch_atomic_in_root,
};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn http_req(
    port: u16,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in extra_headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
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
    let body_str = String::from_utf8(raw[split + 4..].to_vec()).expect("UTF-8");
    (status, body_str)
}

fn base_rust_arch(extra_blocks: &str, extra_rules: &str) -> String {
    format!(
        r#"{{
  "schema_version": 1,
  "meta": {{
    "project": "CleanupDemo",
    "languages": ["rust"],
    "roots": ["src"]
  }},
  "rules": {{
    "max_file_lines": 600,
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine"{extra_rules}
  }},
  "zones": [
    {{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }},
    {{ "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }}
  ],
  "blocks": [
    {{
      "id": "engine",
      "zone": "core",
      "status": "active",
      "summary": "Core logic",
      "paths": ["src/engine.rs", "src/used_helper.rs", "src/orphan.rs"],
      "facade": "src/engine.rs"
    }},
    {{
      "id": "app",
      "zone": "app",
      "status": "active",
      "summary": "Entrypoint",
      "paths": ["src/main.rs", "src/tool_bin.rs"],
      "facade": "src/main.rs"
    }}{extra_blocks}
  ]
}}"#
    )
}

fn write_demo_project(dir: &TempDirGuard, extra_blocks: &str, extra_rules: &str) {
    let r = dir.path();
    write_utf8(&r.join("docs/arch.json"), &base_rust_arch(extra_blocks, extra_rules));
    write_utf8(
        &r.join("src/engine.rs"),
        "#[path = \"used_helper.rs\"]\nmod used_helper;\npub use used_helper::active_fn;\n",
    );
    write_utf8(
        &r.join("src/used_helper.rs"),
        "pub fn active_fn() -> i32 { 1 }\npub fn stale_fn() -> i32 { 2 }\n",
    );
    write_utf8(
        &r.join("src/orphan.rs"),
        "pub fn forgotten_fn() -> i32 { 3 }\n",
    );
    write_utf8(
        &r.join("src/main.rs"),
        "mod engine;\nfn main() { let _ = engine::active_fn(); }\n",
    );
    write_utf8(
        &r.join("src/tool_bin.rs"),
        "fn main() {}\n",
    );
}

#[test]
fn detects_unused_files_ignores_entries_and_deduplicates_symbols() {
    let tmp = TempDirGuard::new("cleanup_detect");
    write_utf8(
        &tmp.path().join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": {
    "project": "PolyDemo",
    "languages": ["rust", "sql", "csharp"],
    "roots": ["src"]
  },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [
    { "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] },
    { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
  ],
  "blocks": [
    {
      "id": "engine",
      "zone": "core",
      "status": "active",
      "summary": "Core",
      "paths": ["src/engine.rs", "src/used_helper.rs", "src/orphan.rs", "src/schema.sql", "src/View.axaml"],
      "facade": "src/engine.rs"
    },
    {
      "id": "app",
      "zone": "app",
      "status": "active",
      "summary": "App",
      "paths": ["src/main.rs", "src/tool_bin.rs"],
      "facade": "src/main.rs"
    }
  ]
}"#,
    );
    write_utf8(
        &tmp.path().join("src/engine.rs"),
        "#[path = \"used_helper.rs\"]\nmod used_helper;\npub use used_helper::active_fn;\n",
    );
    write_utf8(
        &tmp.path().join("src/used_helper.rs"),
        "pub fn active_fn() -> i32 { 1 }\npub fn stale_fn() -> i32 { 2 }\n",
    );
    write_utf8(
        &tmp.path().join("src/orphan.rs"),
        "pub fn forgotten_fn() -> i32 { 3 }\n",
    );
    write_utf8(
        &tmp.path().join("src/main.rs"),
        "mod engine;\nfn main() { let _ = engine::active_fn(); }\n",
    );
    write_utf8(&tmp.path().join("src/tool_bin.rs"), "fn main() {}\n");
    write_utf8(
        &tmp.path().join("src/schema.sql"),
        "CREATE TABLE items (id INTEGER PRIMARY KEY);\n",
    );
    write_utf8(
        &tmp.path().join("src/View.axaml"),
        "<UserControl xmlns=\"https://github.com/avaloniaui\" x:Class=\"Demo.View\"></UserControl>\n",
    );

    let spec = load_arch_spec(&tmp.path().join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();
    let report = compute_cleanup_report(&analysis, None, None).unwrap();

    // Endast src/orphan.rs ska flaggas som oanvänd fil (inte facade, main.rs, tool_bin.rs, .sql, .axaml).
    let file_paths: Vec<&str> = report.unused_files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(file_paths, vec!["src/orphan.rs"]);

    // Endast stale_fn i använd fil och oanvänd SQL-tabell items ska flaggas — forgotten_fn i orphan.rs dedupliceras bort.
    let sym_names: Vec<&str> = report.unused_symbols.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(sym_names, vec!["items", "stale_fn"]);
}

#[test]
fn reports_deprecated_blocks_with_ready_to_delete_status() {
    let tmp = TempDirGuard::new("cleanup_deprecated");
    write_utf8(
        &tmp.path().join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": { "project": "DepDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "old_used", "zone": "core", "status": "deprecated", "summary": "Old used", "paths": ["src/old_used.rs"], "facade": "src/old_used.rs" },
    { "id": "old_free", "zone": "core", "status": "deprecated", "summary": "Old free", "paths": ["src/old_free.rs"], "facade": "src/old_free.rs" },
    { "id": "app", "zone": "core", "status": "active", "summary": "App", "paths": ["src/main.rs"], "facade": "src/main.rs" }
  ]
}"#,
    );
    write_utf8(&tmp.path().join("src/old_used.rs"), "pub fn legacy() {}\n");
    write_utf8(&tmp.path().join("src/old_free.rs"), "pub fn unused_legacy() {}\n");
    write_utf8(
        &tmp.path().join("src/main.rs"),
        "#[path = \"old_used.rs\"]\nmod old_used;\nfn main() { old_used::legacy(); }\n",
    );

    let spec = load_arch_spec(&tmp.path().join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();
    let report = compute_cleanup_report(&analysis, None, None).unwrap();

    assert_eq!(report.deprecated_block_count, 2);
    // Redo att radera sorteras först.
    assert_eq!(report.deprecated_blocks[0].id, "old_free");
    assert!(report.deprecated_blocks[0].ready_to_delete);
    assert_eq!(report.deprecated_blocks[0].caller_count, 0);

    assert_eq!(report.deprecated_blocks[1].id, "old_used");
    assert!(!report.deprecated_blocks[1].ready_to_delete);
    assert_eq!(report.deprecated_blocks[1].caller_count, 1);
    assert_eq!(report.deprecated_blocks[1].callers, vec!["app"]);
}

#[test]
fn allow_unused_syncs_with_api_and_preserves_include_ownership() {
    let tmp = TempDirGuard::new("cleanup_allow_inc");
    write_utf8(
        &tmp.path().join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "includes": ["docs/frag_rules.json"],
  "meta": { "project": "IncDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [
    { "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] },
    { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
  ],
  "blocks": [
    { "id": "engine", "zone": "core", "status": "active", "summary": "Core", "paths": ["src/engine.rs", "src/used_helper.rs", "src/orphan.rs"], "facade": "src/engine.rs" },
    { "id": "app", "zone": "app", "status": "active", "summary": "App", "paths": ["src/main.rs"], "facade": "src/main.rs" }
  ]
}"#,
    );
    write_utf8(
        &tmp.path().join("docs/frag_rules.json"),
        r#"{
  "schema_version": 1,
  "allow_unused": ["src/orphan.rs"]
}"#,
    );
    write_utf8(
        &tmp.path().join("src/engine.rs"),
        "#[path = \"used_helper.rs\"]\nmod used_helper;\npub use used_helper::active_fn;\n",
    );
    write_utf8(
        &tmp.path().join("src/used_helper.rs"),
        "pub fn active_fn() -> i32 { 1 }\npub fn stale_fn() -> i32 { 2 }\n",
    );
    write_utf8(&tmp.path().join("src/orphan.rs"), "pub fn forgotten_fn() -> i32 { 3 }\n");
    write_utf8(&tmp.path().join("src/main.rs"), "mod engine;\nfn main() { let _ = engine::active_fn(); }\n");

    let arch_path = tmp.path().join("docs/arch.json");
    mutate_arch_atomic_in_root(tmp.path(), &arch_path, |spec| {
        apply_allow_unused_toggle(spec, "engine::stale_fn", true).map_err(|e| e.to_string())
    })
    .unwrap();

    // Fragmentägarskapet för src/orphan.rs ska vara intakt i frag_rules.json.
    let frag_raw = std::fs::read_to_string(tmp.path().join("docs/frag_rules.json")).unwrap();
    assert!(frag_raw.contains("src/orphan.rs"));
    assert!(!frag_raw.contains("engine::stale_fn"));

    let root_raw = std::fs::read_to_string(&arch_path).unwrap();
    assert!(root_raw.contains("engine::stale_fn"));

    let spec = load_arch_spec_in_root(tmp.path(), &arch_path).unwrap();
    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();
    let report = compute_cleanup_report(&analysis, None, None).unwrap();
    assert_eq!(report.unused_file_count, 0);
    assert_eq!(report.unused_symbol_count, 0);
    assert_eq!(report.suppressed_count, 2);

    let api = compute_api_report(&analysis, "src/used_helper.rs").unwrap();
    assert_eq!(api.possibly_unused_count, 0);
    let stale_usage = api.files[0]
        .usages
        .iter()
        .find(|u| u.name == "stale_fn")
        .unwrap();
    assert_eq!(stale_usage.status, ContractUsageStatus::Allowed);
}

#[test]
fn patch_toggle_and_cli_cleanup_commands_work() {
    let tmp = TempDirGuard::new("cleanup_cli");
    write_demo_project(&tmp, "", "");

    let spec = load_arch_spec(&tmp.path().join("docs/arch.json")).unwrap();
    let (added, r1) = apply_allow_unused_toggle(&spec, "src\\orphan.rs", true).unwrap();
    assert!(r1.changed);
    assert_eq!(added.rules.allow_unused, vec!["src/orphan.rs"]);
    let (_, r_dup) = apply_allow_unused_toggle(&added, "src/orphan.rs", true).unwrap();
    assert!(!r_dup.changed);
    let (restored, r_rem) = apply_allow_unused_toggle(&added, "src/orphan.rs", false).unwrap();
    assert!(r_rem.changed);
    assert!(restored.rules.allow_unused.is_empty());
    assert!(apply_allow_unused_toggle(&spec, "../evil.rs", true).is_err());

    let exe = env!("CARGO_BIN_EXE_nordarch");
    let out = Command::new(exe)
        .args(["cleanup", "--root", tmp.path().to_str().unwrap(), "--lang", "sv"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("STÄDKOLL CleanupDemo"));
    assert!(stdout.contains("src/orphan.rs"));
    assert!(stdout.contains("stale_fn"));

    let json_out = Command::new(exe)
        .args(["cleanup", "--root", tmp.path().to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(json_out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(v["unused_file_count"], 1);
    assert_eq!(v["unused_symbol_count"], 1);

    let allow_out = Command::new(exe)
        .current_dir(tmp.path())
        .args(["cleanup", "allow", "src/orphan.rs", "--json"])
        .output()
        .unwrap();
    assert!(allow_out.status.success());

    let after_out = Command::new(exe)
        .current_dir(tmp.path())
        .args(["cleanup", "--json"])
        .output()
        .unwrap();
    assert!(after_out.status.success());
    let after: serde_json::Value = serde_json::from_slice(&after_out.stdout).unwrap();
    assert_eq!(after["unused_file_count"], 0);

    let restore_out = Command::new(exe)
        .current_dir(tmp.path())
        .args(["cleanup", "restore", "src/orphan.rs", "--json"])
        .output()
        .unwrap();
    assert!(restore_out.status.success());
    let spec_after = ArchSpec::from_json_str(
        &std::fs::read_to_string(tmp.path().join("docs/arch.json")).unwrap(),
    )
    .unwrap();
    assert!(spec_after.rules.allow_unused.is_empty());
}

#[test]
fn server_exposes_cleanup_get_and_guards_allow_post() {
    let tmp = TempDirGuard::new("cleanup_http");
    write_demo_project(&tmp, "", "");

    let handle_rw = start_ui_server(UiServerConfig {
        project_root: tmp.path().to_path_buf(),
        arch_path: tmp.path().join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: true,
        default_base_ref: None,
        port: 0,
    })
    .unwrap();
    let origin = format!("http://127.0.0.1:{}", handle_rw.port());
    let (s_get, b_get) = http_req(handle_rw.port(), "GET", "/api/cleanup", &[], "");
    assert_eq!(s_get, 200);
    let rep: serde_json::Value = serde_json::from_str(&b_get).unwrap();
    assert_eq!(rep["unused_file_count"], 1);
    assert_eq!(rep["unused_symbol_count"], 1);

    let (s_bad_orig, _) = http_req(
        handle_rw.port(),
        "POST",
        "/api/cleanup/allow",
        &[("Origin", "http://evil.example"), ("Content-Type", "application/json")],
        r#"{"key":"src/orphan.rs","restore":false}"#,
    );
    assert_eq!(s_bad_orig, 403);

    let (s_ok, _) = http_req(
        handle_rw.port(),
        "POST",
        "/api/cleanup/allow",
        &[("Origin", &origin), ("Content-Type", "application/json")],
        r#"{"key":"src/orphan.rs","restore":false}"#,
    );
    assert_eq!(s_ok, 200);
    let (s_get2, b_get2) = http_req(handle_rw.port(), "GET", "/api/cleanup", &[], "");
    assert_eq!(s_get2, 200);
    let rep2: serde_json::Value = serde_json::from_str(&b_get2).unwrap();
    assert_eq!(rep2["unused_file_count"], 0);
    handle_rw.shutdown();

    let snap_before = snapshot_tree(tmp.path());
    let handle_ro = start_ui_server(UiServerConfig {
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
    let origin_ro = format!("http://127.0.0.1:{}", handle_ro.port());
    let (s_ro_get, _) = http_req(handle_ro.port(), "GET", "/api/cleanup", &[], "");
    assert_eq!(s_ro_get, 200);
    let (s_ro_post, _) = http_req(
        handle_ro.port(),
        "POST",
        "/api/cleanup/allow",
        &[("Origin", &origin_ro), ("Content-Type", "application/json")],
        r#"{"key":"src/orphan.rs","restore":true}"#,
    );
    assert_eq!(s_ro_post, 403);
    handle_ro.shutdown();
    assert_eq!(snapshot_tree(tmp.path()), snap_before);
}

#[test]
fn nordarch_self_has_zero_cleanup_findings() {
    let root = repo_root();
    let spec = load_arch_spec_in_root(&root, &root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(&root, &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();
    let report = compute_cleanup_report(&analysis, None, None).unwrap();

    let formatted = format_cleanup(
        &report,
        &FormatOptions {
            max_tokens: 400,
            json: false,
            lang: OutputLang::Sv,
        },
    );
    assert_eq!(
        report.unused_file_count, 0,
        "Oväntade oanvända filer i NordArch:\n{formatted}"
    );
    assert_eq!(
        report.unused_symbol_count, 0,
        "Oväntade oanvända symboler i NordArch:\n{formatted}"
    );
    assert_eq!(
        report.deprecated_block_count, 0,
        "Oväntade utgående klossar i NordArch:\n{formatted}"
    );
}
