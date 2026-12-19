mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{estimate_tokens, format_edge_detail, FormatOptions, OutputLang};
use nordarch::analyzer::{compute_edge_detail, evaluate_architecture_full};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::storage::{load_arch_spec, load_arch_spec_in_root, load_or_scan_project};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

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

fn write_py_edge_fixture(dir: &TempDirGuard) {
    let r = dir.path();
    write_utf8(
        &r.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": {
    "project": "EdgeWhyDemo",
    "languages": ["python"],
    "roots": ["src"]
  },
  "rules": {
    "max_file_lines": 600,
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine",
    "forbid_tag_deps": [
      {
        "from_tag": "pure",
        "to_tags": ["io"],
        "reason": "Ren logik får inte röra I/O."
      }
    ]
  },
  "zones": [
    { "id": "domain", "name": "Domän", "layer": 0, "allowed_deps": [] },
    { "id": "infra", "name": "Infra", "layer": 1, "allowed_deps": ["domain"] },
    { "id": "app", "name": "App", "layer": 2, "allowed_deps": ["domain", "infra"] }
  ],
  "blocks": [
    {
      "id": "domain",
      "zone": "domain",
      "status": "active",
      "tags": ["pure"],
      "summary": "Pure logic",
      "paths": ["src/domain/*.py"],
      "facade": "src/domain/api.py"
    },
    {
      "id": "infra",
      "zone": "infra",
      "status": "active",
      "tags": ["io"],
      "summary": "IO layer",
      "paths": ["src/infra/*.py"],
      "facade": "src/infra/facade.py"
    },
    {
      "id": "app",
      "zone": "app",
      "status": "active",
      "summary": "App entry",
      "paths": ["src/app/*.py"],
      "facade": "src/app/main.py"
    }
  ]
}"#,
    );
    write_utf8(
        &r.join("src/domain/api.py"),
        "from infra.secret import write_disk\nfrom infra.facade import read_store\n\ndef compute() -> int:\n    write_disk()\n    return read_store()\n",
    );
    write_utf8(
        &r.join("src/infra/secret.py"),
        "from domain.api import compute\n\ndef write_disk() -> None:\n    _ = compute\n",
    );
    write_utf8(
        &r.join("src/infra/facade.py"),
        "from infra.impl import read_store\n__all__ = [\"read_store\"]\n",
    );
    write_utf8(
        &r.join("src/infra/impl.py"),
        "def read_store() -> int:\n    return 42\n",
    );
    write_utf8(
        &r.join("src/app/main.py"),
        "from domain.api import compute\n\ndef run() -> int:\n    return compute()\n",
    );
}

#[test]
fn detects_symbols_reexports_violations_and_cycles_on_edges() {
    let tmp = TempDirGuard::new("edge_why_rules");
    write_py_edge_fixture(&tmp);

    let spec = load_arch_spec(&tmp.path().join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();

    // domain -> infra: zone_dep + forbid_tag_dep + facade_bypass + cycle + re-export
    let rep = compute_edge_detail(&analysis, "domain", "infra").unwrap();
    assert!(rep.exists);
    assert!(rep.has_violation);
    assert!(rep.in_cycle);
    assert!(rep.file_link_count >= 2);
    assert!(rep.symbol_count >= 2);

    let secret_link = rep
        .links
        .iter()
        .find(|l| l.from_file == "src/domain/api.py" && l.to_file == "src/infra/secret.py")
        .expect("secret link");
    assert!(secret_link.violations.contains(&"zone_dep".to_string()));
    assert!(secret_link.violations.contains(&"forbid_tag_dep".to_string()));
    assert!(secret_link.violations.contains(&"facade_bypass".to_string()));
    assert!(secret_link.violations.contains(&"cycle".to_string()));
    let wd = secret_link
        .symbols
        .iter()
        .find(|s| s.name == "write_disk")
        .expect("write_disk symbol");
    assert_eq!(wd.kind.as_deref(), Some("function"));
    assert_eq!(wd.to_line, Some(3));

    // Re-export-koppling till impl.py behåller via_reexport
    let impl_link = rep
        .links
        .iter()
        .find(|l| l.from_file == "src/domain/api.py" && l.to_file == "src/infra/impl.py")
        .expect("impl link via facade");
    assert_eq!(impl_link.via_reexport, vec!["src/infra/facade.py"]);
    assert!(impl_link.symbols.iter().any(|s| s.name == "read_store"));

    // Ingen direkt kodkoppling mellan app och infra
    let none_rep = compute_edge_detail(&analysis, "app", "infra").unwrap();
    assert!(!none_rep.exists);
    assert!(!none_rep.has_violation);
    assert_eq!(none_rep.file_link_count, 0);

    // Ogiltiga indata nekas
    assert!(compute_edge_detail(&analysis, "app", "app").is_err());
    assert!(compute_edge_detail(&analysis, "app", "missing").is_err());
}

#[test]
fn cli_why_supports_sv_en_json_and_token_budget() {
    let tmp = TempDirGuard::new("edge_why_cli");
    write_py_edge_fixture(&tmp);
    let exe = env!("CARGO_BIN_EXE_nordarch");
    let root = tmp.path().to_str().unwrap();

    let sv_out = Command::new(exe)
        .args(["why", "domain", "infra", "--root", root, "--lang", "sv"])
        .output()
        .unwrap();
    assert!(sv_out.status.success());
    let sv_text = String::from_utf8_lossy(&sv_out.stdout);
    assert!(sv_text.contains("KOPPLING domain -> infra"));
    assert!(sv_text.contains("BROTT"));
    assert!(sv_text.contains("CIRKEL"));
    assert!(sv_text.contains("write_disk:L3"));

    let en_out = Command::new(exe)
        .args(["why", "app", "infra", "--root", root, "--lang", "en"])
        .output()
        .unwrap();
    assert!(en_out.status.success());
    let en_text = String::from_utf8_lossy(&en_out.stdout);
    assert!(en_text.contains("WHY app -> infra"));
    assert!(en_text.contains("No direct code edge found"));

    let json_out = Command::new(exe)
        .args(["why", "domain", "infra", "--root", root, "--json"])
        .output()
        .unwrap();
    assert!(json_out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert_eq!(v["exists"], true);
    assert_eq!(v["in_cycle"], true);

    // Tokenbudget respekteras hårt
    let spec = load_arch_spec(&tmp.path().join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();
    let rep = compute_edge_detail(&analysis, "domain", "infra").unwrap();
    let tight = format_edge_detail(
        &rep,
        &FormatOptions {
            max_tokens: 40,
            json: false,
            lang: OutputLang::En,
        },
    );
    assert!(estimate_tokens(&tight) <= 40);

    let err_out = Command::new(exe)
        .args(["why", "app", "app", "--root", root])
        .output()
        .unwrap();
    assert!(!err_out.status.success());
}

#[test]
fn server_edge_endpoint_is_read_only_and_validates_params() {
    let tmp = TempDirGuard::new("edge_why_http");
    write_py_edge_fixture(&tmp);
    let snap_before = snapshot_tree(tmp.path());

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

    let (s_ok, b_ok) = http_get(handle.port(), "/api/edge?from=domain&to=infra");
    assert_eq!(s_ok, 200);
    let v: serde_json::Value = serde_json::from_str(&b_ok).unwrap();
    assert_eq!(v["from_block"], "domain");
    assert_eq!(v["to_block"], "infra");
    assert_eq!(v["has_violation"], true);

    let (s_bad, _) = http_get(handle.port(), "/api/edge?from=domain");
    assert_eq!(s_bad, 400);

    let (s_miss, _) = http_get(handle.port(), "/api/edge?from=domain&to=unknown");
    assert_eq!(s_miss, 404);

    let (s_js, b_js) = http_get(handle.port(), "/edge_inspector.js");
    assert_eq!(s_js, 200);
    assert!(b_js.contains("renderEdgePanel"));

    handle.shutdown();
    assert_eq!(snapshot_tree(tmp.path()), snap_before);
}

#[test]
fn nordarch_self_explains_main_to_analyzer_edge() {
    let root = repo_root();
    let spec = load_arch_spec_in_root(&root, &root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(&root, &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();
    let rep = compute_edge_detail(&analysis, "main", "analyzer").unwrap();
    assert!(rep.exists);
    assert!(!rep.has_violation);
    assert!(rep.file_link_count >= 1);
    assert!(rep.symbol_count >= 5);
    assert!(rep
        .links
        .iter()
        .any(|l| l.symbols.iter().any(|s| s.name == "compute_edge_detail")));
}
