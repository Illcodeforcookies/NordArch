mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::analyzer::{
    compute_flow_report, compute_matrix_report, compute_arch_diff, evaluate_architecture_with_docs,
    MatrixCellStatus,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::storage::{load_arch_spec, load_git_baseline, load_or_scan_project, validate_git_ref};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

fn run_git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("git ska kunna köras");
    assert!(
        out.status.success(),
        "git {:?} misslyckades: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn init_git_repo(root: &Path) {
    let status = Command::new("git")
        .args(["init", "-b", "main"])
        .arg(root)
        .output()
        .expect("git init");
    assert!(
        status.status.success(),
        "git init misslyckades: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    run_git(root, &["config", "user.name", "NordArch Test"]);
    run_git(root, &["config", "user.email", "test@nordarch.local"]);
}

fn http_req(port: u16, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split_pos = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP separator");
    let head = String::from_utf8_lossy(&raw[..split_pos]);
    let status: u16 = head
        .split("\r\n")
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let body_str = String::from_utf8(raw[split_pos + 4..].to_vec()).expect("utf8");
    (status, body_str)
}

fn write_base_git_project(root: &Path) {
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "GhostProj", "languages": ["python"], "roots": ["src"] },
          "includes": ["arch/extra.json"],
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": [
              { "from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren kärna." }
            ]
          },
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Datamodell", "paths": ["src/model.py"] },
            { "id": "legacy", "zone": "app", "status": "active", "tags": ["io"], "summary": "Gammal modul", "paths": ["src/legacy.py"] }
          ],
          "flows": [
            {
              "id": "fast_path",
              "name": "Snabbt flöde",
              "trigger": "run fast",
              "budget_ms": 50,
              "steps": [
                { "block": "legacy", "action": "Läs indata", "budget_ms": 20 },
                { "block": "model", "action": "Validera", "budget_ms": 25 }
              ]
            },
            {
              "id": "slow_path",
              "name": "Övertrampat flöde",
              "trigger": "run slow",
              "budget_ms": 30,
              "steps": [
                { "block": "legacy", "action": "Tung I/O", "budget_ms": 25 },
                { "block": "model", "action": "Tung logik", "budget_ms": 15 }
              ]
            }
          ],
          "matrices": [
            {
              "id": "edges",
              "name": "Kantfallsmatris",
              "rows": ["Tom indata", "Ogiltig fil"],
              "cols": ["Standard", "Strikt"],
              "cells": {
                "0:0": { "expect": "Säkert tomt svar", "owner": "model", "test": "tests/t.py" },
                "0:1": { "expect": "Saknar testfall", "owner": "legacy" }
              }
            }
          ]
        }"#,
    );
    write_utf8(
        &root.join("docs/arch/extra.json"),
        r#"{
          "schema_version": 1,
          "blocks": [
            { "id": "cli", "zone": "app", "status": "active", "tags": ["io"], "summary": "CLI", "paths": ["src/cli.py"] }
          ]
        }"#,
    );
    write_utf8(&root.join("src/model.py"), "def ok():\n    return 1\n");
    write_utf8(&root.join("src/legacy.py"), "import model\n");
    write_utf8(&root.join("src/cli.py"), "import model\n");
    write_utf8(&root.join("tests/t.py"), "def test_ok(): assert True\n");
}

#[test]
fn flow_and_matrix_cli_and_reports_work_with_gaps_json_and_sv_en() {
    let repo = TempDirGuard::new("lenses_cli");
    let root = repo.path();
    write_base_git_project(root);

    let spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, None).unwrap();
    let analysis = evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, false).unwrap();

    let all_flows = compute_flow_report(&analysis, None).unwrap();
    assert_eq!(all_flows.flows.len(), 2);
    let slow = compute_flow_report(&analysis, Some("slow_path")).unwrap();
    assert_eq!(slow.flows.len(), 1);
    assert!(slow.flows[0].over_budget);
    assert_eq!(slow.flows[0].steps_sum_ms, 40);
    assert!(compute_flow_report(&analysis, Some("finns_ej")).is_err());

    let m_all = compute_matrix_report(&analysis, None, false).unwrap();
    assert_eq!(m_all.total_green, 1);
    assert_eq!(m_all.total_yellow, 1);
    assert_eq!(m_all.total_red, 2);
    let m_gaps = compute_matrix_report(&analysis, Some("edges"), true).unwrap();
    assert_eq!(m_gaps.matrices[0].cells.len(), 3);
    assert!(m_gaps.matrices[0]
        .cells
        .iter()
        .all(|c| c.status != MatrixCellStatus::Green));
    let m_block = compute_matrix_report(&analysis, Some("model"), false).unwrap();
    assert_eq!(m_block.total_green, 1);

    let out_flow = Command::new(bin())
        .args(["--root"])
        .arg(root)
        .args(["--no-cache", "flow", "slow_path", "--lang", "sv"])
        .output()
        .unwrap();
    assert!(out_flow.status.success());
    let flow_txt = String::from_utf8_lossy(&out_flow.stdout);
    assert!(flow_txt.contains("slow_path") && flow_txt.contains("40/30"), "{flow_txt}");

    let out_flow_json = Command::new(bin())
        .args(["--root"])
        .arg(root)
        .args(["--no-cache", "flow", "fast_path", "--json"])
        .output()
        .unwrap();
    assert!(out_flow_json.status.success());
    let parsed_flow: serde_json::Value = serde_json::from_slice(&out_flow_json.stdout).unwrap();
    assert_eq!(parsed_flow["flows"][0]["id"], "fast_path");

    let out_mat_gaps = Command::new(bin())
        .args(["--root"])
        .arg(root)
        .args(["--no-cache", "matrix", "--gaps", "--lang", "en"])
        .output()
        .unwrap();
    assert!(out_mat_gaps.status.success());
    let mat_txt = String::from_utf8_lossy(&out_mat_gaps.stdout);
    assert!(mat_txt.contains("edges") && mat_txt.contains("RED") && mat_txt.contains("YELLOW"), "{mat_txt}");

    let out_mat_set = Command::new(bin())
        .current_dir(root)
        .args([
            "matrix", "set", "edges", "1:0", "--expect", "Tydligt fel", "--owner", "cli",
            "--test", "tests/t.py", "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out_mat_set.status.success(),
        "{}",
        String::from_utf8_lossy(&out_mat_set.stderr)
    );
}

#[test]
fn git_diff_catches_added_removed_blocks_edges_and_findings_read_only() {
    let repo = TempDirGuard::new("git_diff");
    let root = repo.path();
    init_git_repo(root);
    write_base_git_project(root);
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "baslinje"]);

    // Ändra arbetskopian utan att röra main: ta bort legacy, lägg till storage [io] och låt model [pure] importera storage.
    std::fs::remove_file(root.join("src/legacy.py")).unwrap();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "GhostProj", "languages": ["python"], "roots": ["src"] },
          "includes": ["arch/extra.json"],
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": [
              { "from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren kärna." }
            ]
          },
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Datamodell", "paths": ["src/model.py"] },
            { "id": "store", "zone": "app", "status": "active", "tags": ["io"], "summary": "Ny lagring", "paths": ["src/store.py"] }
          ]
        }"#,
    );
    write_utf8(&root.join("src/store.py"), "DATA = 1\n");
    write_utf8(&root.join("src/model.py"), "import store\n");

    let before_snap = snapshot_tree(root);
    let (_, base_spec, base_obs) =
        load_git_baseline(root, &root.join("docs/arch.json"), "main").unwrap();
    let base_eval = evaluate_architecture_with_docs(&base_spec, &base_obs.files, &base_obs.docs, false).unwrap();
    let cur_spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let cur_obs = load_or_scan_project(root, &cur_spec, None).unwrap();
    let cur_eval = evaluate_architecture_with_docs(&cur_spec, &cur_obs.files, &cur_obs.docs, false).unwrap();
    let diff = compute_arch_diff("main", &base_eval, &cur_eval);

    assert_eq!(diff.blocks_added, vec!["store".to_string()]);
    assert_eq!(diff.blocks_removed.len(), 1);
    assert_eq!(diff.blocks_removed[0].id, "legacy");
    assert!(diff.edges_added.iter().any(|e| e.from == "model" && e.to == "store" && e.has_violation));
    assert!(diff.edges_removed.iter().any(|e| e.from == "legacy" && e.to == "model"));
    assert!(diff.findings_added.iter().any(|f| f.rule == "forbid_tag_dep"));

    let diff_cli = Command::new(bin())
        .args(["--root"])
        .arg(root)
        .args(["--no-cache", "diff", "--base", "main", "--strict", "--json"])
        .output()
        .unwrap();
    assert_eq!(diff_cli.status.code(), Some(1), "Nytt rött brott ska ge exit 1 med --strict");
    let diff_json: serde_json::Value = serde_json::from_slice(&diff_cli.stdout).unwrap();
    assert_eq!(diff_json["base_ref"], "main");
    assert_eq!(diff_json["blocks_added"][0], "store");
    assert_eq!(before_snap, snapshot_tree(root), "diff fick inte ändra några filer!");

    assert!(validate_git_ref("-evil").is_err());
    assert!(validate_git_ref("main..HEAD").is_err());
    assert!(validate_git_ref("main dev").is_err());
    assert!(validate_git_ref("main").is_ok());
}

#[test]
fn local_server_diff_endpoint_and_four_themes_work() {
    let repo = TempDirGuard::new("srv_diff");
    let root = repo.path();
    init_git_repo(root);
    write_base_git_project(root);
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "bas"]);

    write_utf8(&root.join("src/cli.py"), "import legacy\nimport model\n");

    let handle = start_ui_server(UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path: root.join("docs/arch.json"),
        cache_path: None,
        layout_read_path: Some(root.join("docs/arch.layout.json")),
        layout_write_path: Some(root.join("docs/arch.layout.json")),
        proposals_dir: Some(root.join(".nordarch/proposals")),
        user_prefs_path: None,
        arch_write_enabled: true,
        default_base_ref: Some("main".to_string()),
        port: 0,
    })
    .unwrap();
    let port = handle.port();

    let (st_diff, body_diff) = http_req(port, "GET", "/api/diff?base=main", "");
    assert_eq!(st_diff, 200);
    let dj: serde_json::Value = serde_json::from_str(&body_diff).unwrap();
    assert_eq!(dj["available"], true);
    assert_eq!(dj["diff"]["edges_added"][0]["from"], "cli");

    let (st_missing, body_missing) = http_req(port, "GET", "/api/diff?base=finns_ej", "");
    assert_eq!(st_missing, 200);
    let mj: serde_json::Value = serde_json::from_str(&body_missing).unwrap();
    assert_eq!(mj["available"], false);

    let (st_mod, body_mod) = http_req(port, "GET", "/api/model", "");
    assert_eq!(st_mod, 200);
    let mod_json: serde_json::Value = serde_json::from_str(&body_mod).unwrap();
    assert!(mod_json["flows"].as_array().is_some_and(|a| !a.is_empty()));
    assert_eq!(mod_json["git_base_ref"], "main");

    for theme in ["default", "dark", "high_contrast", "colorblind"] {
        let payload = serde_json::json!({
            "schema_version": 1,
            "theme": theme,
            "lang": "sv",
            "zones": { "core": { "x": 10.0, "y": 20.0 } }
        })
        .to_string();
        let (st, _) = http_req(port, "POST", "/api/layout", &payload);
        assert_eq!(st, 200, "Tema {theme} ska godtas");
    }
    let (st_bad, _) = http_req(
        port,
        "POST",
        "/api/layout",
        r#"{"schema_version":1,"theme":"neon_bad","zones":{}}"#,
    );
    assert_eq!(st_bad, 400);
    handle.shutdown();
}

#[test]
fn northimprove_suite_workflow_on_isolated_temp_copy() {
    let ni_root = Path::new(r"D:\Projects\NorthImprove");
    if !ni_root.join("src/northimprove").exists() {
        return;
    }
    let ni_before = snapshot_tree(&ni_root.join("src/northimprove"));

    let tmp = TempDirGuard::new("ni_suite");
    let copy_root = tmp.path();
    fn copy_dir(src: &Path, dst: &Path) {
        std::fs::create_dir_all(dst).unwrap();
        for e in std::fs::read_dir(src).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap();
            let name_s = name.to_string_lossy();
            if name_s == "__pycache__" || name_s == ".git" || name_s == ".pytest_cache" {
                continue;
            }
            let target = dst.join(name);
            if p.is_dir() {
                copy_dir(&p, &target);
            } else {
                std::fs::copy(&p, &target).unwrap();
            }
        }
    }
    copy_dir(&ni_root.join("src"), &copy_root.join("src"));
    init_git_repo(copy_root);

    let init_out = Command::new(bin())
        .current_dir(copy_root)
        .args(["init", "--write", "--lang", "sv", "--project", "NorthImprove"])
        .output()
        .unwrap();
    assert!(init_out.status.success(), "{}", String::from_utf8_lossy(&init_out.stderr));

    // Lägg in ett svit-flöde och ett kantfall i den isolerade kopian före main-commit.
    let arch_path = copy_root.join("docs/arch.json");
    let mut spec_val: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&arch_path).unwrap()).unwrap();
    let first_block = spec_val["blocks"][0]["id"].as_str().unwrap().to_string();
    spec_val["flows"] = serde_json::json!([{
        "id": "suite_gate",
        "name": "NorthImprove svitgrind",
        "trigger": "nordarch check --strict",
        "budget_ms": 50,
        "steps": [{ "block": first_block, "action": "Kontrollera arkitektur", "budget_ms": 20 }]
    }]);
    std::fs::write(&arch_path, serde_json::to_string_pretty(&spec_val).unwrap()).unwrap();

    run_git(copy_root, &["add", "."]);
    run_git(copy_root, &["commit", "-m", "bas"]);

    // Injicera ny omapad fil i arbetskopian + proposal add (worktree-flöde).
    write_utf8(&copy_root.join("src/northimprove/new_probe.py"), "VALUE = 42\n");
    let prop = Command::new(bin())
        .current_dir(copy_root)
        .args([
            "proposal", "add", "--id", "prop_ni",
            "--path", "src/northimprove/new_probe.py", "--block", &first_block,
            "--author", "ni-agent", "--json",
        ])
        .output()
        .unwrap();
    assert!(prop.status.success(), "{}", String::from_utf8_lossy(&prop.stderr));

    let diff = Command::new(bin())
        .args(["--root"])
        .arg(copy_root)
        .args(["--no-cache", "diff", "--base", "main", "--json"])
        .output()
        .unwrap();
    assert!(diff.status.success());
    let diff_j: serde_json::Value = serde_json::from_slice(&diff.stdout).unwrap();
    assert_eq!(diff_j["file_delta"], 1);

    let flow = Command::new(bin())
        .args(["--root"])
        .arg(copy_root)
        .args(["--no-cache", "flow", "suite_gate", "--json"])
        .output()
        .unwrap();
    assert!(flow.status.success());

    assert_eq!(ni_before, snapshot_tree(&ni_root.join("src/northimprove")));
}
