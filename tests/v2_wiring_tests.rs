use nordarch::local_server::{start_ui_server, UiServerConfig};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "nordarch_v2_wiring_{prefix}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, content: &str) {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn http_req(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let payload = body.unwrap_or("");
    let hdr = if body.is_some() {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            payload.len()
        )
    } else {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
    };
    stream.write_all(hdr.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, resp_body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let code: u16 = head
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (code, resp_body.to_string())
}

fn build_fixture(root: &Path) {
    let arch = serde_json::json!({
        "schema_version": 1,
        "meta": { "project": "WiringDemo", "languages": ["rust"], "roots": ["src"] },
        "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
        "zones": [
            { "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
        ],
        "blocks": [
            { "id": "core", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärnlogik", "paths": ["src/core/*.rs"], "facade": "src/core/mod.rs" },
            { "id": "app", "zone": "app", "status": "active", "tags": ["io"], "summary": "Applikationsskal", "paths": ["src/app/*.rs"] }
        ],
        "flows": [
            { "id": "main_flow", "name": "Huvudflöde", "trigger": "run", "budget_ms": 50,
              "steps": [{ "block": "app", "action": "start", "budget_ms": 20 }, { "block": "core", "action": "calc", "budget_ms": 30 }] }
        ]
    });
    write(&root.join("docs/arch.json"), &serde_json::to_string_pretty(&arch).unwrap());
    write(&root.join("src/lib.rs"), "pub mod core;\npub mod app;\n");
    write(&root.join("src/core/mod.rs"), "pub mod a;\npub mod b;\n");
    write(&root.join("src/core/a.rs"), "pub fn calc_a() -> i32 { 1 }\n");
    write(&root.join("src/core/b.rs"), "pub fn calc_b() -> i32 { 2 }\n");
    write(&root.join("src/app/mod.rs"), "use crate::core;\npub fn run() -> i32 { core::a::calc_a() }\n");
    let perf = serde_json::json!({
        "schema_version": 1,
        "flows": { "main_flow": { "total_ms": 62.5, "steps_ms": [12.0, 50.5] } }
    });
    write(&root.join(".nordarch/perf.json"), &serde_json::to_string_pretty(&perf).unwrap());

    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.email", "test@example.com"]);
    git(root, &["config", "user.name", "Test"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "init"]);
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

#[test]
fn v2_http_endpoints_and_perf_model_work_end_to_end() {
    let dir = TempDir::new("http");
    let r = dir.path();
    build_fixture(r);
    let handle = start_ui_server(UiServerConfig {
        project_root: r.to_path_buf(),
        arch_path: r.join("docs/arch.json"),
        cache_path: Some(r.join(".nordarch/observed.json")),
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: Some(r.join(".nordarch/proposals")),
        user_prefs_path: Some(r.join(".nordarch/prefs.json")),
        arch_write_enabled: true,
        default_base_ref: Some("main".to_string()),
        port: 0,
    })
    .unwrap();
    let p = handle.port();

    let (c, body) = http_req(p, "GET", "/api/portfolio", None);
    assert_eq!(c, 200, "{body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert!(!v["projects"].as_array().unwrap().is_empty());

    let (c, body) = http_req(p, "GET", "/api/model", None);
    assert_eq!(c, 200, "{body}");
    let model: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(model["flows"][0]["actual_total_ms"], 62.5);
    assert_eq!(model["flows"][0]["actual_over_budget"], true);
    assert_eq!(model["flows"][0]["steps"][1]["actual_ms"], 50.5);

    let (c, body) = http_req(p, "GET", "/api/mission", None);
    assert_eq!(c, 200, "{body}");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["active"], false);

    let (c, body) = http_req(
        p,
        "POST",
        "/api/mission",
        Some(r#"{"title":"Uppdatera kärna","allowed_blocks":["core"]}"#),
    );
    assert_eq!(c, 200, "{body}");
    let (c, body) = http_req(p, "GET", "/api/mission", None);
    assert_eq!(c, 200, "{body}");
    let mv: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(mv["active"], true);
    assert_eq!(mv["check"]["verdict"], "ok");

    let (c, body) = http_req(p, "POST", "/api/mission/clear", None);
    assert_eq!(c, 200, "{body}");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["cleared"], true);

    let (c, body) = http_req(
        p,
        "POST",
        "/api/whatif",
        Some(r#"{"op":"add_edge","from":"core","to":"app"}"#),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["ok"], false);

    let (c, body) = http_req(p, "GET", "/api/split?block=core&groups=2", None);
    assert_eq!(c, 200, "{body}");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["can_split"], true);

    let (c, body) = http_req(p, "GET", "/api/plan?limit=5", None);
    assert_eq!(c, 200, "{body}");
    assert!(serde_json::from_str::<Value>(&body).unwrap()["steps"].is_array());

    let (c, body) = http_req(p, "GET", "/api/dataflow", None);
    assert_eq!(c, 200, "{body}");
    assert!(serde_json::from_str::<Value>(&body).unwrap()["tables"].is_array());

    handle.shutdown();
}

#[test]
fn v2_cli_commands_and_git_cache_work() {
    let dir = TempDir::new("cli");
    let r = dir.path();
    build_fixture(r);

    let run = |args: &[&str]| -> (i32, String) {
        let out = Command::new(bin()).args(args).output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let rs = r.to_str().unwrap();

    let (c, o) = run(&["task", "calc", "--root", rs, "--json"]);
    assert_eq!(c, 0, "{o}");
    assert!(serde_json::from_str::<Value>(&o).is_ok(), "{o}");

    let (c, o) = run(&["plan", "--root", rs, "--json"]);
    assert_eq!(c, 0, "{o}");
    assert!(serde_json::from_str::<Value>(&o).unwrap()["steps"].is_array());

    let (c, o) = run(&["whatif", "edge", "core", "app", "--root", rs, "--json"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(serde_json::from_str::<Value>(&o).unwrap()["ok"], false);

    let (c, o) = run(&["split", "core", "--groups", "2", "--root", rs, "--json"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(serde_json::from_str::<Value>(&o).unwrap()["can_split"], true);

    let (c, o) = run(&["dataflow", "--root", rs, "--json"]);
    assert_eq!(c, 0, "{o}");
    assert!(serde_json::from_str::<Value>(&o).unwrap()["axaml_bindings"].is_array());

    let (c, o) = run(&["flow", "main_flow", "--root", rs, "--json"]);
    assert_eq!(c, 0, "{o}");
    let fv: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(fv["flows"][0]["actual_total_ms"], 62.5);

    // Kör `review` lokalt (utan --root) så git_cache skapas och återanvänds.
    let rev1 = Command::new(bin())
        .current_dir(r)
        .args(["review", "--base", "main", "--json"])
        .output()
        .unwrap();
    assert!(rev1.status.success(), "{}", String::from_utf8_lossy(&rev1.stderr));
    let cache_dir = r.join(".nordarch/git_cache");
    assert!(cache_dir.is_dir(), "git_cache borde skapas");
    let count = std::fs::read_dir(&cache_dir).unwrap().count();
    assert!(count >= 1, "git_cache borde innehålla minst 1 fil");

    let rev2 = Command::new(bin())
        .current_dir(r)
        .args(["review", "--base", "main", "--json"])
        .output()
        .unwrap();
    assert_eq!(rev1.stdout, rev2.stdout, "cachad review ska ge identiskt svar");
}

#[test]
fn v2_root_plus_custom_cache_never_writes_git_cache_into_target_repo() {
    let ext = TempDir::new("ext_ro");
    let custom_cache_dir = TempDir::new("own_cache");
    build_fixture(ext.path());
    let custom_cache = custom_cache_dir.path().join("observed.json");

    let out = Command::new(bin())
        .args([
            "review",
            "--root",
            ext.path().to_str().unwrap(),
            "--cache",
            custom_cache.to_str().unwrap(),
            "--base",
            "main",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(
        !ext.path().join(".nordarch/git_cache").exists(),
        "--root + --cache får aldrig skapa git_cache i målmappen"
    );
    assert_eq!(
        nordarch::schema::slugify_mission_id("Åtgärd: Ändra Överblick"),
        "atgard-andra-overblick"
    );
}

#[test]
fn v2_mission_write_blocked_in_readonly_mode() {
    let dir = TempDir::new("ro");
    let r = dir.path();
    build_fixture(r);
    let handle = start_ui_server(UiServerConfig {
        project_root: r.to_path_buf(),
        arch_path: r.join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: Some("main".to_string()),
        port: 0,
    })
    .unwrap();
    let p = handle.port();
    let (c, _) = http_req(
        p,
        "POST",
        "/api/mission",
        Some(r#"{"title":"Skall blockeras","allowed_blocks":["core"]}"#),
    );
    assert_eq!(c, 403);
    assert!(!r.join(".nordarch/mission.json").exists());
    handle.shutdown();
}
