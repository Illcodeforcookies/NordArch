mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::analyzer::{
    compute_api_report, compute_refs_report, evaluate_architecture_with_docs,
    ContractUsageStatus, RefKind,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::scanner_cs::{scan_axaml_source, scan_csharp_source};
use nordarch::scanner_py::scan_python_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::scanner_ts::scan_ts_source;
use nordarch::schema::{ArchSpec, Severity, OBSERVED_SCANNER_VERSION};
use nordarch::storage::{
    compute_workspace_fingerprint, load_arch_spec, load_or_scan_project,
};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

fn http_request(
    port: u16,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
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
    let split_pos = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP header separator");
    let head = String::from_utf8_lossy(&raw[..split_pos]);
    let status: u16 = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let body_str = String::from_utf8(raw[split_pos + 4..].to_vec()).expect("UTF-8");
    (status, body_str)
}

#[test]
fn scanners_extract_sorted_refs_and_respect_cfg_test_and_axaml_bindings() {
    const { assert!(OBSERVED_SCANNER_VERSION >= 7); }

    let py = scan_python_source(
        "src/app.py",
        "from core import compute_total\n\ndef run(x: int) -> int:\n    return compute_total(x)\n",
    )
    .expect("py scan");
    assert!(py.refs.contains(&"compute_total".to_string()));

    let rs = scan_rust_source(
        "src/app.rs",
        "use crate::core::format_item;\npub fn run() { let _ = format_item(); }\n#[cfg(test)]\nmod tests {\n    fn helper() { only_in_test(); }\n}\n",
    )
    .expect("rs scan");
    assert!(rs.refs.contains(&"format_item".to_string()));
    assert!(!rs.refs.contains(&"only_in_test".to_string()));

    let ts = scan_ts_source(
        "src/app.ts",
        "import { fetchItem } from './core';\nexport function run(id: string) { return fetchItem(id); }\n",
    )
    .expect("ts scan");
    assert!(ts.refs.contains(&"fetchItem".to_string()));

    let cs = scan_csharp_source(
        "src/App.cs",
        "using Core;\npublic class Runner {\n    public int Go() { return Helper.Calc(1); }\n}\n",
    )
    .expect("cs scan");
    assert!(cs.refs.contains(&"Helper".to_string()));
    assert!(cs.refs.contains(&"Calc".to_string()));

    let ax = scan_axaml_source(
        "Views/MainView.axaml",
        r#"<UserControl xmlns="https://github.com/avaloniaui"
             xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
             xmlns:vm="using:MyApp.ViewModels"
             x:Class="MyApp.Views.MainView"
             x:DataType="vm:MainViewModel">
  <Button Command="{Binding SaveCommand}" Content="{x:Static vm:Labels.Title}" />
  <TextBlock Text="{Binding Path=StatusText, Mode=OneWay}" />
</UserControl>"#,
    )
    .expect("axaml scan");
    assert!(ax.refs.contains(&"MainViewModel".to_string()));
    assert!(ax.refs.contains(&"SaveCommand".to_string()));
    assert!(ax.refs.contains(&"StatusText".to_string()));
    assert!(ax.refs.contains(&"Labels".to_string()));
    assert!(ax.refs.contains(&"Title".to_string()));
}

#[test]
fn refs_report_tracks_reexports_blocks_unrelated_files_and_supports_axaml() {
    let repo = TempDirGuard::new("refs_report");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "RefsProj", "languages": ["typescript", "csharp"], "roots": ["src"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": []
          },
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "core_ts", "zone": "core", "status": "active", "tags": ["pure"], "summary": "TS core", "paths": ["src/core/*.ts"], "facade": "src/core/index.ts" },
            { "id": "app_ts", "zone": "app", "status": "active", "tags": ["io"], "summary": "TS app", "paths": ["src/app/*.ts"] },
            { "id": "ui_cs", "zone": "app", "status": "active", "tags": ["ui"], "summary": "Avalonia", "paths": ["src/ui/*"] }
          ]
        }"#,
    );
    write_utf8(
        &root.join("src/core/math.ts"),
        "export function computeRate(v: number): number { return v * 2; }\nexport function unusedInternal(): number { return 1; }\n",
    );
    write_utf8(
        &root.join("src/core/index.ts"),
        "export { computeRate } from './math';\n",
    );
    write_utf8(
        &root.join("src/app/worker.ts"),
        "import { computeRate } from '../core';\nexport function runJob(): number { return computeRate(5); }\n",
    );
    write_utf8(
        &root.join("src/app/unrelated.ts"),
        "export function localOnly(): number { const computeRate = 10; return computeRate; }\n",
    );
    write_utf8(
        &root.join("src/ui/MainViewModel.cs"),
        "namespace Demo.Ui;\npublic class MainViewModel {\n    public string SaveCommand => \"ok\";\n    public void OrphanMethod() {}\n}\n",
    );
    write_utf8(
        &root.join("src/ui/MainView.axaml"),
        r#"<UserControl xmlns="https://github.com/avaloniaui"
             xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
             xmlns:ui="using:Demo.Ui"
             x:DataType="ui:MainViewModel">
  <Button Command="{Binding SaveCommand}" />
</UserControl>"#,
    );

    let spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, None).unwrap();
    let analysis = evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, false).unwrap();

    let rate_refs = compute_refs_report(&analysis, "computeRate", None).unwrap();
    assert_eq!(rate_refs.definitions.len(), 1);
    assert_eq!(rate_refs.definitions[0].path, "src/core/math.ts");
    assert!(
        rate_refs
            .references
            .iter()
            .any(|r| r.path == "src/core/index.ts" && r.ref_kind == RefKind::Reexport),
        "Saknade re-export i index.ts: {:?}",
        rate_refs.references
    );
    assert!(
        rate_refs
            .references
            .iter()
            .any(|r| r.path == "src/app/worker.ts" && r.ref_kind == RefKind::Import),
        "Saknade import i worker.ts: {:?}",
        rate_refs.references
    );
    assert!(
        !rate_refs
            .references
            .iter()
            .any(|r| r.path == "src/app/unrelated.ts"),
        "Orelaterad fil utan importkant får inte ge falsk träff: {:?}",
        rate_refs.references
    );

    let vm_refs = compute_refs_report(&analysis, "ui_cs::MainViewModel", None).unwrap();
    assert!(
        vm_refs
            .references
            .iter()
            .any(|r| r.path == "src/ui/MainView.axaml" && r.ref_kind == RefKind::Axaml),
        "Avalonia .axaml måste räknas som referens till ViewModel: {:?}",
        vm_refs.references
    );
}

#[test]
fn soft_quality_tips_never_emit_red_and_respect_allowlist_and_entrypoints() {
    let repo = TempDirGuard::new("soft_tips");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "includes": ["docs/arch.extra.json"],
          "meta": { "project": "TipsProj", "languages": ["python"], "roots": ["src"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": [],
            "allow_duplicate_symbols": ["AllowedSharedHelper"]
          },
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [] },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "alpha", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Alpha", "paths": ["src/alpha/*.py"], "facade": "src/alpha/api.py", "symbols": ["declared_api"] },
            { "id": "beta", "zone": "app", "status": "active", "tags": ["io"], "summary": "Beta", "paths": ["src/beta/*.py"] }
          ]
        }"#,
    );
    write_utf8(
        &root.join("docs/arch.extra.json"),
        r#"{
          "schema_version": 1,
          "allow_duplicate_symbols": ["ExtraAllowedSymbol"]
        }"#,
    );
    write_utf8(
        &root.join("src/alpha/api.py"),
        "from .internal import used_fn\ndef facade_entry() -> int:\n    return used_fn()\ndef declared_api() -> int:\n    return 1\ndef AllowedSharedHelper() -> int:\n    return 1\n",
    );
    write_utf8(
        &root.join("src/alpha/internal.py"),
        "def used_fn() -> int:\n    return 1\ndef orphan_internal_fn() -> int:\n    return 2\ndef duplicate_domain_calc() -> int:\n    return 3\ndef ExtraAllowedSymbol() -> int:\n    return 4\n",
    );
    write_utf8(
        &root.join("src/beta/main.py"),
        "def main() -> None:\n    pass\ndef AllowedSharedHelper() -> int:\n    return 2\ndef ExtraAllowedSymbol() -> int:\n    return 3\ndef duplicate_domain_calc() -> int:\n    return 4\n",
    );

    let spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, None).unwrap();
    let strict_eval = evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, true).unwrap();

    let dups: Vec<_> = strict_eval
        .report
        .findings
        .iter()
        .filter(|f| f.rule == "possible_duplicate")
        .collect();
    assert_eq!(dups.len(), 1, "Exakt en dubblett borde hittas: {dups:?}");
    assert_eq!(dups[0].severity, Severity::Yellow, "possible_duplicate får ALDRIG vara röd");
    assert!(dups[0].message.contains("duplicate_domain_calc"));
    assert_eq!(strict_eval.report.red_count, 0);

    let api_alpha = compute_api_report(&strict_eval, "alpha").unwrap();
    let internal_file = api_alpha
        .files
        .iter()
        .find(|f| f.path == "src/alpha/internal.py")
        .unwrap();
    let find_usage = |name: &str| {
        internal_file
            .usages
            .iter()
            .find(|u| u.name == name)
            .unwrap_or_else(|| panic!("Saknar usage för {name}"))
    };
    assert_eq!(find_usage("used_fn").status, ContractUsageStatus::Used);
    assert_eq!(
        find_usage("orphan_internal_fn").status,
        ContractUsageStatus::PossiblyUnused
    );

    let api_file = api_alpha
        .files
        .iter()
        .find(|f| f.path == "src/alpha/api.py")
        .unwrap();
    assert_eq!(
        api_file
            .usages
            .iter()
            .find(|u| u.name == "facade_entry")
            .unwrap()
            .status,
        ContractUsageStatus::Facade
    );

    let api_beta = compute_api_report(&strict_eval, "beta").unwrap();
    let beta_main = api_beta
        .files
        .iter()
        .find(|f| f.path == "src/beta/main.py")
        .unwrap();
    assert_eq!(
        beta_main
            .usages
            .iter()
            .find(|u| u.name == "main")
            .unwrap()
            .status,
        ContractUsageStatus::Entrypoint
    );
}

#[test]
fn fingerprint_and_server_endpoints_are_deterministic_safe_and_readonly() {
    let repo = TempDirGuard::new("fp_server");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "LiveProj", "languages": ["python"], "roots": ["src"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": []
          },
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [] }
          ],
          "blocks": [
            { "id": "core_mod", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/*.py"] }
          ]
        }"#,
    );
    write_utf8(&root.join("src/core.py"), "def ping_service() -> int:\n    return 1\n");
    write_utf8(&root.join("src/caller.py"), "from core import ping_service\ndef run() -> int:\n    return ping_service()\n");

    let arch_path = root.join("docs/arch.json");
    let fp1 = compute_workspace_fingerprint(root, &arch_path, None, None).unwrap();
    let fp2 = compute_workspace_fingerprint(root, &arch_path, None, None).unwrap();
    assert_eq!(fp1.fingerprint, fp2.fingerprint);

    let before_snap = snapshot_tree(root);
    let handle = start_ui_server(UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path,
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
    let port = handle.port();

    let (st_fp, body_fp) = http_request(port, "GET", "/api/fingerprint", &[], "");
    assert_eq!(st_fp, 200);
    let v_fp: serde_json::Value = serde_json::from_str(&body_fp).unwrap();
    assert_eq!(v_fp["fingerprint"].as_str(), Some(fp1.fingerprint.as_str()));

    let (st_refs, body_refs) = http_request(port, "GET", "/api/refs?symbol=ping_service&block=core_mod", &[], "");
    assert_eq!(st_refs, 200);
    let v_refs: serde_json::Value = serde_json::from_str(&body_refs).unwrap();
    assert_eq!(v_refs["total_references"], 1);

    let (st_open_ok, body_open_ok) = http_request(
        port,
        "POST",
        "/api/open",
        &[("Origin", &format!("http://127.0.0.1:{port}"))],
        r#"{"path":"src/core.py","line":1,"dry_run":true}"#,
    );
    assert_eq!(st_open_ok, 200, "open ok: {body_open_ok}");
    let v_open: serde_json::Value = serde_json::from_str(&body_open_ok).unwrap();
    assert_eq!(v_open["location"], "src/core.py:1");

    let (st_trav, _) = http_request(
        port,
        "POST",
        "/api/open",
        &[("Origin", &format!("http://127.0.0.1:{port}"))],
        r#"{"path":"../outside.txt","line":1,"dry_run":true}"#,
    );
    assert!(matches!(st_trav, 400 | 403), "Traversal måste nekas: {st_trav}");

    let (st_bad_origin, _) = http_request(
        port,
        "POST",
        "/api/open",
        &[("Origin", "https://evil.example")],
        r#"{"path":"src/core.py","line":1,"dry_run":true}"#,
    );
    assert_eq!(st_bad_origin, 403);

    let (st_missing, _) = http_request(
        port,
        "POST",
        "/api/open",
        &[("Origin", &format!("http://127.0.0.1:{port}"))],
        r#"{"path":"src/does_not_exist.py","line":1,"dry_run":true}"#,
    );
    assert_eq!(st_missing, 404);

    // Ändra fil -> fingeravtrycket ska ändras utan att servern skrivit till disk.
    write_utf8(&root.join("src/extra.py"), "x = 2\n");
    let (st_fp2, body_fp2) = http_request(port, "GET", "/api/fingerprint", &[], "");
    assert_eq!(st_fp2, 200);
    let v_fp2: serde_json::Value = serde_json::from_str(&body_fp2).unwrap();
    assert_ne!(v_fp2["fingerprint"], v_fp["fingerprint"]);

    handle.shutdown();
    std::fs::remove_file(root.join("src/extra.py")).unwrap();
    assert_eq!(before_snap, snapshot_tree(root), "Skrivskyddat läge får aldrig lämna filer efter sig");

    let _ = ArchSpec::from_json_str; // användningscheck
    let _ = BTreeMap::<String, String>::new();
}
