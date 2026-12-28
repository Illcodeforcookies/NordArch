mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::analyzer::{
    apply_exclude_path_toggle, check_doc_health, compute_cleanup_report, compute_heat_report,
    compute_overview, compute_ui_model, evaluate_architecture_full, ExcludeMatcher,
    DEFAULT_MIN_SHARED_COMMITS,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::schema::{merge_arch_includes, ArchIncludeSpec, ArchSpec, ObservedDoc};
use nordarch::storage::{
    collect_git_heat_commits, collect_git_trend_points, compute_workspace_fingerprint_for_spec,
    load_arch_spec_in_root, load_git_baseline, load_or_scan_project, mutate_arch_atomic_in_root,
};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn long_cs_body(ns: &str, cls: &str, other_cls: &str) -> String {
    let mut s = format!("namespace {ns};\npublic class {cls}\n{{\n    public {other_cls}? Peer {{ get; set; }}\n");
    for i in 0..660 {
        s.push_str(&format!("    public int Line{i}() => {i};\n"));
    }
    s.push_str("}\n");
    s
}

fn write_vendor_fixture(root: &Path, exclude_vendor: bool) {
    let excl = if exclude_vendor {
        r#""exclude_paths": ["src/ThirdParty.VendorLib/**"],"#
    } else {
        ""
    };
    write_utf8(
        &root.join("docs/arch.json"),
        &format!(
            r#"{{
  "schema_version": 1,
  "meta": {{
    "project": "VendorDemo",
    "languages": ["csharp"],
    "roots": ["src"],
    {excl}
    "dummy": 0
  }},
  "rules": {{
    "max_file_lines": 600,
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine"
  }},
  "zones": [
    {{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }}
  ],
  "blocks": [
    {{
      "id": "geometry",
      "zone": "core",
      "status": "active",
      "summary": "Egen geometrimodul",
      "paths": ["src/Demo.Geometry/**/*.cs"]
    }}
  ]
}}"#
        )
        .replace(",\n    \"dummy\": 0", ""),
    );
    write_utf8(
        &root.join("src/ThirdParty.VendorLib/ThirdParty.VendorLib.csproj"),
        "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup></Project>\n",
    );
    write_utf8(
        &root.join("src/ThirdParty.VendorLib/A.cs"),
        &long_cs_body("VendorLib", "VendorA", "VendorB"),
    );
    write_utf8(
        &root.join("src/ThirdParty.VendorLib/B.cs"),
        &long_cs_body("VendorLib", "VendorB", "VendorA"),
    );
    write_utf8(
        &root.join("src/Demo.Geometry/Offset.cs"),
        "using VendorLib;\nnamespace Demo.Geometry;\npublic class OffsetTool { public int Run() => 1; }\n",
    );
    write_utf8(
        &root.join("src/NewFeature/Extra.cs"),
        "namespace NewFeature;\npublic class ExtraHelper { public int Value() => 42; }\n",
    );
}

fn git_run(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git command failed to spawn");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn schema_backcompat_normalization_and_security_validation() {
    let raw_min = r#"{
  "schema_version": 1,
  "meta": { "project": "Legacy", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [{ "id": "b", "zone": "core", "status": "active", "summary": "B", "paths": ["src/**"] }]
}"#;
    let parsed = ArchSpec::from_json_str(raw_min).unwrap();
    assert!(parsed.meta.exclude_paths.is_empty());
    let canon = parsed.to_canonical_json().unwrap();
    assert!(
        !canon.contains("exclude_paths"),
        "tom exclude_paths ska utelämnas ur kanonisk JSON: {canon}"
    );

    let raw_norm = raw_min.replace(
        r#""roots": ["src"]"#,
        r#""roots": ["src"], "exclude_paths": ["src\\Vendor\\", "./src/VendorLib/**", "src/VendorLib/**"]"#,
    );
    let parsed_norm = ArchSpec::from_json_str(&raw_norm).unwrap().normalized();
    assert_eq!(
        parsed_norm.meta.exclude_paths,
        vec!["src/Vendor", "src/VendorLib/**"]
    );

    for bad in ["../outside/**", "/etc/**", "C:/Temp/**", ".", "**", "src/[bad", "  "] {
        let raw_bad = raw_min.replace(
            r#""roots": ["src"]"#,
            &format!(r#""roots": ["src"], "exclude_paths": ["{bad}"]"#),
        );
        assert!(
            ArchSpec::from_json_str(&raw_bad).is_err(),
            "borde avvisa osäker eller ogiltig glob '{bad}'"
        );
    }

    assert!(ExcludeMatcher::from_patterns(&["src/[bad".to_string()]).is_err());
    assert!(ExcludeMatcher::from_patterns(&["**".to_string()]).is_err());
    assert!(apply_exclude_path_toggle(&parsed, "**", true).is_err());
    assert!(apply_exclude_path_toggle(&parsed, "src/[bad", true).is_err());
}

#[test]
fn exclude_matcher_patterns_and_dir_pruning() {
    let m = ExcludeMatcher::from_patterns(&[
        "src/ThirdParty.VendorLib/**".to_string(),
        "vendor/BareDir".to_string(),
        "vendor/TrailDir/".to_string(),
        "**/VendorLib/**".to_string(),
        "**/*.g.cs".to_string(),
        "src/ThirdParty/*.cs".to_string(),
        "src/Vendored/**/*".to_string(),
        "src/{GenA,GenB}/**".to_string(),
    ])
    .unwrap();

    assert!(m.is_excluded("src/ThirdParty.VendorLib/A.cs"));
    assert!(m.is_excluded("src/ThirdParty.VendorLib/Sub/Deep.cs"));
    assert!(m.is_excluded_dir("src/ThirdParty.VendorLib"));
    assert!(m.is_excluded_dir("src/ThirdParty.VendorLib/Sub"));
    assert!(!m.is_excluded("src/ThirdParty.VendorLibExtra/Keep.cs"));
    assert!(!m.is_excluded_dir("src/ThirdParty.VendorLibExtra"));

    assert!(m.is_excluded("vendor/BareDir/file.cs"));
    assert!(m.is_excluded_dir("vendor/BareDir"));
    assert!(m.is_excluded("vendor/TrailDir/sub/file.cs"));
    assert!(m.is_excluded_dir("vendor/TrailDir"));

    assert!(m.is_excluded("VendorLib/A.cs"));
    assert!(m.is_excluded("external/VendorLib/Sub/B.cs"));
    assert!(m.is_excluded("src/Gen/Model.g.cs"));
    assert!(m.is_excluded("src/ThirdParty/Top.cs"));
    assert!(!m.is_excluded("src/ThirdParty/Sub/Keep.cs"));
    assert!(
        !m.is_excluded_dir("src/ThirdParty"),
        "enkelnivås-glob får inte beskära undermappar"
    );
    assert!(m.is_excluded("src/Vendored/Sub/File.cs"));
    assert!(m.is_excluded_dir("src/Vendored"));
    assert!(m.is_excluded("src/GenA/One.cs"));
    assert!(m.is_excluded("src/GenB/Sub/Two.cs"));
    assert!(!m.is_excluded("src/GenC/Keep.cs"));
}

#[test]
fn vendorlib_scenario_scan_rules_cleanup_fingerprint_cache_and_readonly_cli() {
    let tmp = TempDirGuard::new("exclude_vendor");
    let root = tmp.path();
    write_vendor_fixture(root, true);

    let cache_dir = TempDirGuard::new("exclude_cache");
    let cache_file = cache_dir.path().join("observed.json");

    let arch_path = root.join("docs/arch.json");
    let spec = load_arch_spec_in_root(root, &arch_path).unwrap();
    let snap = load_or_scan_project(root, &spec, Some(&cache_file)).unwrap();
    assert!(
        snap.files.iter().all(|f| !f.path.contains("VendorLib")),
        "VendorLib-filer ska inte skannas: {:?}",
        snap.files
    );
    assert!(snap.cs_projects.iter().all(|p| !p.path.contains("VendorLib")));

    let analysis = evaluate_architecture_full(&spec, &snap.files, &snap.docs, &[], false).unwrap();
    assert_eq!(analysis.report.red_count, 0, "{:?}", analysis.report.findings);
    assert!(analysis
        .report
        .findings
        .iter()
        .all(|f| f.rule != "file_lines_limit" && f.rule != "cycle"));
    let unmapped: Vec<&str> = analysis
        .report
        .findings
        .iter()
        .filter(|f| f.rule == "unmapped_file")
        .filter_map(|f| f.path.as_deref())
        .collect();
    assert_eq!(unmapped, vec!["src/NewFeature/Extra.cs"]);

    let overview = compute_overview(&analysis, None).unwrap();
    assert_eq!(overview.file_count, 2);
    let cleanup = compute_cleanup_report(&analysis, None, None).unwrap();
    assert!(cleanup
        .unused_files
        .iter()
        .all(|u| !u.path.contains("VendorLib")));
    assert!(cleanup
        .unused_symbols
        .iter()
        .all(|u| !u.path.contains("VendorLib")));

    let ui_model = compute_ui_model(&analysis, None);
    assert_eq!(ui_model.exclude_paths, vec!["src/ThirdParty.VendorLib/**"]);

    // Fingeravtryck ignorerar ändringar i VendorLib men reagerar på egen kod.
    let fp1 = compute_workspace_fingerprint_for_spec(root, &spec, Some(&arch_path), &[], None, None).unwrap();
    write_utf8(
        &root.join("src/ThirdParty.VendorLib/A.cs"),
        &format!("{}// tweak\n", long_cs_body("VendorLib", "VendorA", "VendorB")),
    );
    let fp2 = compute_workspace_fingerprint_for_spec(root, &spec, Some(&arch_path), &[], None, None).unwrap();
    assert_eq!(fp1, fp2);
    write_utf8(
        &root.join("src/Demo.Geometry/Offset.cs"),
        "using VendorLib;\nnamespace Demo.Geometry;\npublic class OffsetTool { public int Run() => 2; }\n",
    );
    let fp3 = compute_workspace_fingerprint_for_spec(root, &spec, Some(&arch_path), &[], None, None).unwrap();
    assert_ne!(fp1.fingerprint, fp3.fingerprint);

    // Cache-invalidering när exclude_paths tas bort resp. läggs tillbaka.
    let mut no_excl_spec = spec.clone();
    no_excl_spec.meta.exclude_paths.clear();
    let snap_with = load_or_scan_project(root, &no_excl_spec, Some(&cache_file)).unwrap();
    assert!(snap_with.files.iter().any(|f| f.path.contains("VendorLib")));
    let analysis_with =
        evaluate_architecture_full(&no_excl_spec, &snap_with.files, &[], &[], false).unwrap();
    assert!(analysis_with.report.red_count > 0);
    let snap_without_again = load_or_scan_project(root, &spec, Some(&cache_file)).unwrap();
    assert!(snap_without_again
        .files
        .iter()
        .all(|f| !f.path.contains("VendorLib")));

    // Skrivskyddad --root via CLI ändrar 0 filer i temp-projektet.
    let before = snapshot_tree(root);
    let exe = env!("CARGO_BIN_EXE_nordarch");
    let out = Command::new(exe)
        .args(["check", "--root"])
        .arg(root)
        .args(["--lang", "sv"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "check misslyckades: {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let after = snapshot_tree(root);
    assert_eq!(before, after, "--root får inte skapa eller ändra filer");
}

#[test]
fn includes_fragment_merges_and_preserves_exclude_ownership() {
    let tmp = TempDirGuard::new("exclude_includes");
    let root = tmp.path();
    let arch_path = root.join("docs/arch.json");
    let frag_path = root.join("docs/vendor.arch.json");
    write_utf8(
        &arch_path,
        r#"{
  "schema_version": 1,
  "includes": ["docs/vendor.arch.json"],
  "meta": { "project": "IncDemo", "languages": ["csharp"], "roots": ["src"], "exclude_paths": ["src/RootExcl/**"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [{ "id": "geom", "zone": "core", "status": "active", "summary": "Geom", "paths": ["src/Geom/**"] }]
}"#,
    );
    write_utf8(
        &frag_path,
        r#"{
  "schema_version": 1,
  "exclude_paths": ["src/ThirdParty.VendorLib/**"]
}"#,
    );

    let loaded = load_arch_spec_in_root(root, &arch_path).unwrap();
    assert_eq!(
        loaded.meta.exclude_paths,
        vec!["src/RootExcl/**", "src/ThirdParty.VendorLib/**"]
    );
    let frag_obj = ArchIncludeSpec::from_json_str(&std::fs::read_to_string(&frag_path).unwrap()).unwrap();
    let merged = merge_arch_includes(
        ArchSpec::from_json_str_raw(&std::fs::read_to_string(&arch_path).unwrap()).unwrap(),
        &[frag_obj],
    )
    .unwrap();
    assert_eq!(merged.meta.exclude_paths.len(), 2);

    mutate_arch_atomic_in_root(root, &arch_path, |spec| {
        nordarch::analyzer::apply_exclude_path_toggle(spec, "src/OtherVendor/**", true)
            .map_err(|e| e.to_string())
    })
    .unwrap();

    let raw_frag = std::fs::read_to_string(&frag_path).unwrap();
    let raw_root = std::fs::read_to_string(&arch_path).unwrap();
    assert!(raw_frag.contains("src/ThirdParty.VendorLib/**"));
    assert!(!raw_root.contains("src/ThirdParty.VendorLib/**"));
    assert!(raw_root.contains("src/OtherVendor/**"));
}

#[test]
fn git_diff_trend_and_heat_exclude_vendored_paths() {
    let tmp = TempDirGuard::new("exclude_git");
    let root = tmp.path();
    write_vendor_fixture(root, true);

    git_run(root, &["init", "-b", "main"]);
    git_run(root, &["config", "user.email", "test@example.invalid"]);
    git_run(root, &["config", "user.name", "NordArch Test"]);
    git_run(root, &["add", "."]);
    git_run(root, &["commit", "-m", "initial"]);

    write_utf8(
        &root.join("src/ThirdParty.VendorLib/A.cs"),
        &format!("{}// commit2\n", long_cs_body("VendorLib", "VendorA", "VendorB")),
    );
    write_utf8(
        &root.join("src/Demo.Geometry/Offset.cs"),
        "using VendorLib;\nnamespace Demo.Geometry;\npublic class OffsetTool { public int Run() => 2; }\n",
    );
    git_run(root, &["add", "."]);
    git_run(root, &["commit", "-m", "second"]);

    let arch_path = root.join("docs/arch.json");
    let (_ref, base_spec, base_snap) = load_git_baseline(root, &arch_path, "HEAD~1").unwrap();
    assert!(base_snap.files.iter().all(|f| !f.path.contains("VendorLib")));
    let base_eval = evaluate_architecture_full(&base_spec, &base_snap.files, &[], &[], false).unwrap();
    assert_eq!(base_eval.report.red_count, 0);

    let pts = collect_git_trend_points(root, &arch_path, 5).unwrap();
    assert_eq!(pts.len(), 2);
    assert!(pts.iter().all(|p| p.red_count == 0));

    let spec = load_arch_spec_in_root(root, &arch_path).unwrap();
    let cur_snap = load_or_scan_project(root, &spec, None).unwrap();
    let cur_eval = evaluate_architecture_full(&spec, &cur_snap.files, &[], &[], false).unwrap();
    let (commits, limit_hit) = collect_git_heat_commits(root, 30).unwrap();
    let heat = compute_heat_report(&cur_eval, &commits, 30, DEFAULT_MIN_SHARED_COMMITS, None, limit_hit)
        .unwrap();
    assert!(heat.blocks.iter().all(|b| b.block_id != "vendorlib"));
    assert!(heat
        .blocks
        .iter()
        .flat_map(|b| b.hot_files.iter())
        .all(|f| !f.path.contains("VendorLib")));
    assert!(heat.hidden_couplings.is_empty());
}

#[test]
fn cli_exclude_add_remove_and_noop_idempotency() {
    let tmp = TempDirGuard::new("exclude_cli");
    let root = tmp.path();
    write_vendor_fixture(root, false);
    let exe = env!("CARGO_BIN_EXE_nordarch");

    let run = |args: &[&str]| {
        Command::new(exe)
            .args(args)
            .arg("--root")
            .arg(root)
            .output()
            .unwrap()
    };

    let r1 = run(&["exclude", "add", "src/ThirdParty.VendorLib/**"]);
    assert!(r1.status.success(), "{}", String::from_utf8_lossy(&r1.stderr));
    assert!(String::from_utf8_lossy(&r1.stdout).contains("OK "));

    let r2 = run(&["exclude", "add", "src/ThirdParty.VendorLib/**"]);
    assert!(r2.status.success());
    assert!(String::from_utf8_lossy(&r2.stdout).contains("NOOP "));

    let spec = load_arch_spec_in_root(root, &root.join("docs/arch.json")).unwrap();
    assert_eq!(spec.meta.exclude_paths, vec!["src/ThirdParty.VendorLib/**"]);

    let r3 = run(&["exclude", "remove", "src/ThirdParty.VendorLib/**"]);
    assert!(r3.status.success());
    assert!(String::from_utf8_lossy(&r3.stdout).contains("OK "));

    let r4 = run(&["exclude", "remove", "src/ThirdParty.VendorLib/**"]);
    assert!(r4.status.success());
    assert!(String::from_utf8_lossy(&r4.stdout).contains("NOOP "));

    let spec2 = load_arch_spec_in_root(root, &root.join("docs/arch.json")).unwrap();
    assert!(spec2.meta.exclude_paths.is_empty());
}

fn http_req(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let payload = body.unwrap_or("");
    let hdr = if body.is_some() {
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}", payload.len())
    } else {
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
    };
    stream.write_all(hdr.as_bytes()).unwrap();
    stream.flush().unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let status = String::from_utf8_lossy(&raw[..split])
        .lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, String::from_utf8(raw[split + 4..].to_vec()).unwrap())
}

#[test]
fn doc_health_and_fingerprint_respect_exclude_and_reject_invalid_glob() {
    let tmp = TempDirGuard::new("exclude_doc_health");
    let root = tmp.path();
    write_vendor_fixture(root, true);
    let spec = load_arch_spec_in_root(root, &root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, None).unwrap();
    let docs = vec![ObservedDoc {
        path: "docs/ARKITEKTUR.md".into(), exists: true, lines: 10, headings: vec![],
        mentioned_paths: vec!["src/ThirdParty.VendorLib/A.cs".into(), "src/ThirdParty.VendorLib/".into(), "src/Demo.Geometry/Missing.cs".into()],
    }];
    let unindexed = vec!["src/ThirdParty.VendorLib/README.md".into(), "docs/orphan.md".into()];
    let mut findings = BTreeSet::new();
    check_doc_health(&spec, &snap.files, &docs, &unindexed, &mut findings);
    let stale: Vec<&str> = findings.iter().filter(|f| f.rule == "stale_doc_ref").map(|f| f.message.as_str()).collect();
    assert_eq!(stale.len(), 1, "{stale:?}");
    assert!(stale[0].contains("Missing.cs"));
    let orphans: Vec<&str> = findings.iter().filter(|f| f.rule == "orphan_doc").filter_map(|f| f.path.as_deref()).collect();
    assert_eq!(orphans, vec!["docs/orphan.md"]);

    let mut bad_spec = spec.clone();
    bad_spec.meta.exclude_paths = vec!["src/[bad".into()];
    assert!(compute_workspace_fingerprint_for_spec(root, &bad_spec, None, &[], None, None).is_err());
}

#[test]
fn server_exclude_api_updates_model_validates_and_guards_readonly() {
    let tmp = TempDirGuard::new("exclude_api");
    let root = tmp.path();
    write_vendor_fixture(root, false);
    let arch_path = root.join("docs/arch.json");
    let cfg = UiServerConfig {
        project_root: root.to_path_buf(), arch_path: arch_path.clone(),
        cache_path: None, layout_read_path: None, layout_write_path: None,
        proposals_dir: None, user_prefs_path: None,
        arch_write_enabled: true, default_base_ref: None, port: 0,
    };
    let srv = start_ui_server(cfg.clone()).unwrap();
    let port = srv.port();

    assert_eq!(http_req(port, "POST", "/api/exclude", Some(r#"{"pattern":"src/ThirdParty.VendorLib/**"}"#)).0, 200);
    let (st_mod, body_mod) = http_req(port, "GET", "/api/model", None);
    assert_eq!(st_mod, 200);
    let v: serde_json::Value = serde_json::from_str(&body_mod).unwrap();
    assert_eq!(v["red_count"], 0);
    assert_eq!(v["exclude_paths"], serde_json::json!(["src/ThirdParty.VendorLib/**"]));

    for bad in [r#"{"pattern":"../escape/**"}"#, r#"{"pattern":"**"}"#, r#"{"pattern":"src/[bad"}"#] {
        assert_eq!(http_req(port, "POST", "/api/exclude", Some(bad)).0, 400, "expected 400 for {bad}");
    }
    assert_eq!(http_req(port, "POST", "/api/exclude", Some(r#"{"pattern":"src/ThirdParty.VendorLib/**","remove":true}"#)).0, 200);
    assert!(load_arch_spec_in_root(root, &arch_path).unwrap().meta.exclude_paths.is_empty());
    srv.shutdown();

    let mut ro_cfg = cfg;
    ro_cfg.arch_write_enabled = false;
    let ro_srv = start_ui_server(ro_cfg).unwrap();
    assert_eq!(http_req(ro_srv.port(), "POST", "/api/exclude", Some(r#"{"pattern":"src/ThirdParty.VendorLib/**"}"#)).0, 403);
    ro_srv.shutdown();
}
