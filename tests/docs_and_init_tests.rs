mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{
    format_check, format_find, format_focus, format_impact, format_overview, format_path,
    FormatOptions, OutputLang,
};
use nordarch::analyzer::{
    check_path, compute_focus, compute_impact, compute_overview, evaluate_architecture_with_docs,
    find_matches,
};
use nordarch::schema::{ArchSpec, DocSpec, ObservedDoc, ObservedFile, Severity};
use nordarch::storage::{load_arch_spec, load_or_scan_project};
use std::path::Path;
use std::process::Command;

fn nordarch_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

fn base_arch_with_docs(docs_json: &str) -> String {
    format!(
        r#"{{
          "schema_version": 1,
          "meta": {{ "project": "DocsTest", "languages": ["python"], "roots": ["src"] }},
          "rules": {{
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": []
          }},
          "zones": [
            {{ "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" }},
            {{ "id": "app",  "name": "App",   "layer": 1, "allowed_deps": ["core"] }}
          ],
          "blocks": [
            {{ "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärnmodell", "paths": ["src/model.py"], "symbols": ["Item"] }},
            {{ "id": "cli",   "zone": "app",  "status": "active", "tags": ["io"],   "summary": "CLI-skal",   "paths": ["src/cli.py"],   "symbols": ["run"] }}
          ],
          "docs": {docs_json}
        }}"#
    )
}

#[test]
fn doc_spec_validates_normalizes_and_rejects_bad_references() {
    let valid_raw = base_arch_with_docs(
        r#"[
          {
            "id": "guide",
            "path": "docs\\GUIDE.md",
            "title": " Arkitekturguide ",
            "summary": "Hur modell och CLI hänger ihop",
            "blocks": ["cli", "model", "cli"],
            "tags": ["guide", "design", "guide"]
          }
        ]"#,
    );
    let spec = ArchSpec::from_json_str(&valid_raw).expect("giltig docs-spec ska passera");
    let norm = spec.normalized();
    assert_eq!(norm.docs.len(), 1);
    assert_eq!(norm.docs[0].path, "docs/GUIDE.md");
    assert_eq!(norm.docs[0].title, "Arkitekturguide");
    assert_eq!(norm.docs[0].blocks, vec!["cli", "model"]);
    assert_eq!(norm.docs[0].tags, vec!["design", "guide"]);

    // Okänt block_id
    let unknown_block = base_arch_with_docs(
        r#"[{"id":"d1","path":"docs/A.md","title":"T","summary":"S","blocks":["finns_ej"]}]"#,
    );
    assert!(ArchSpec::from_json_str(&unknown_block).is_err());

    // Duplicerat doc.id
    let dup_id = base_arch_with_docs(
        r#"[
          {"id":"d1","path":"docs/A.md","title":"A","summary":"SA","blocks":["model"]},
          {"id":"d1","path":"docs/B.md","title":"B","summary":"SB","blocks":["cli"]}
        ]"#,
    );
    assert!(ArchSpec::from_json_str(&dup_id).is_err());

    // Path traversal (..) och tomma fält
    let parent_traversal = base_arch_with_docs(
        r#"[{"id":"d1","path":"../secret.md","title":"T","summary":"S"}]"#,
    );
    assert!(ArchSpec::from_json_str(&parent_traversal).is_err());
    let empty_title = base_arch_with_docs(
        r#"[{"id":"d1","path":"docs/A.md","title":"   ","summary":"S"}]"#,
    );
    assert!(ArchSpec::from_json_str(&empty_title).is_err());

    let _: DocSpec = norm.docs[0].clone();
}

#[test]
fn missing_doc_headings_search_and_focus_work_deterministically() {
    let raw = base_arch_with_docs(
        r#"[
          {
            "id": "licens_beslut",
            "path": "docs/DECISIONS.md",
            "title": "Beslutslogg",
            "summary": "Vägval för kärna",
            "blocks": ["model"],
            "tags": ["beslut"]
          },
          {
            "id": "saknad_fil",
            "path": "docs/MISSING.md",
            "title": "Saknat dokument",
            "summary": "Ska varna",
            "blocks": ["cli"],
            "tags": []
          }
        ]"#,
    );
    let spec = ArchSpec::from_json_str(&raw).unwrap();
    let files = vec![
        ObservedFile {
            path: "src/model.py".to_string(),
            lines: 10,
            block_id: Some("model".to_string()),
            symbols: vec!["Item".to_string()],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/cli.py".to_string(),
            lines: 12,
            block_id: Some("cli".to_string()),
            imports: vec!["model".to_string()],
            symbols: vec!["run".to_string()],
            ..ObservedFile::default()
        },
    ];
    let obs_docs = vec![
        ObservedDoc {
            path: "docs/DECISIONS.md".to_string(),
            exists: true,
            lines: 25,
            headings: vec!["Licensspärr mot LGPL".to_string(), "Snabbstartsguide".to_string()],
            ..ObservedDoc::default()
        },
        ObservedDoc {
            path: "docs/MISSING.md".to_string(),
            exists: false,
            ..ObservedDoc::default()
        },
    ];

    let warn_analysis = evaluate_architecture_with_docs(&spec, &files, &obs_docs, false).unwrap();
    let missing_warn = warn_analysis
        .report
        .findings
        .iter()
        .find(|f| f.rule == "missing_doc")
        .expect("missing_doc ska rapporteras");
    assert_eq!(missing_warn.severity, Severity::Yellow);

    let strict_analysis = evaluate_architecture_with_docs(&spec, &files, &obs_docs, true).unwrap();
    let missing_strict = strict_analysis
        .report
        .findings
        .iter()
        .find(|f| f.rule == "missing_doc")
        .unwrap();
    assert_eq!(missing_strict.severity, Severity::Red);

    // find_matches ska hitta dokument via rubrik ("Licensspärr"), titel och tagg, samt respektera --zone
    let by_heading = find_matches(&warn_analysis, "Licensspärr", None).unwrap();
    assert_eq!(by_heading.doc_matches.len(), 1);
    assert_eq!(by_heading.doc_matches[0].doc_id, "licens_beslut");
    assert!(by_heading.doc_matches[0].exists);

    let by_wrong_zone = find_matches(&warn_analysis, "Licensspärr", Some("app")).unwrap();
    assert!(by_wrong_zone.doc_matches.is_empty());

    let focus_model = compute_focus(&warn_analysis, "model", None).unwrap();
    assert_eq!(focus_model.docs.len(), 1);
    assert_eq!(focus_model.docs[0].id, "licens_beslut");
    assert!(focus_model.docs[0].exists);
}

#[test]
fn storage_observes_markdown_headings_ignoring_code_fences() {
    let repo = TempDirGuard::new("storage_docs");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
        &base_arch_with_docs(
            r#"[
              {"id":"d1","path":"docs/GUIDE.md","title":"Guide","summary":"Text","blocks":["model"]},
              {"id":"d2","path":"docs/GONE.md","title":"Borta","summary":"Saknas","blocks":["cli"]}
            ]"#,
        ),
    );
    write_utf8(&root.join("src/model.py"), "class Item: pass\n");
    write_utf8(&root.join("src/cli.py"), "def run(): pass\n");
    write_utf8(
        &root.join("docs/GUIDE.md"),
        "# Huvudrubrik\n\n## Avsnitt ett\n```python\n# Kommentar som inte är rubrik\n```\n### Detalj\n",
    );

    let spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, None).unwrap();
    assert_eq!(snap.docs.len(), 2);
    let guide = snap.docs.iter().find(|d| d.path == "docs/GUIDE.md").unwrap();
    assert!(guide.exists);
    assert_eq!(
        guide.headings,
        vec!["Huvudrubrik", "Avsnitt ett", "Detalj"]
    );
    let gone = snap.docs.iter().find(|d| d.path == "docs/GONE.md").unwrap();
    assert!(!gone.exists);
}

#[test]
fn cli_init_dry_run_write_force_and_sv_en_lang_work_end_to_end() {
    // 1. Temporärt Python-projekt
    let py_repo = TempDirGuard::new("init_py");
    let py_root = py_repo.path();
    write_utf8(&py_root.join("README.md"), "# DemoPy\n\nEn liten demotjänst.\n");
    write_utf8(&py_root.join("src/demo/model.py"), "class User:\n    pass\n");
    write_utf8(
        &py_root.join("src/demo/cli.py"),
        "from demo.model import User\ndef run() -> None:\n    pass\n",
    );

    let before_py = snapshot_tree(py_root);
    let dry = Command::new(nordarch_bin())
        .args(["init", "--root"])
        .arg(py_root)
        .args(["--lang", "sv"])
        .output()
        .unwrap();
    assert!(dry.status.success(), "stderr: {}", String::from_utf8_lossy(&dry.stderr));
    let dry_out = String::from_utf8_lossy(&dry.stdout);
    assert!(dry_out.contains("INIT"), "dry_out: {dry_out}");
    assert_eq!(before_py, snapshot_tree(py_root), "init utan --write får inte skriva filer");

    // --write skapar docs/arch.json som passerar check
    let written = Command::new(nordarch_bin())
        .args(["init", "--root"])
        .arg(py_root)
        .args(["--write", "--no-cache"])
        .output()
        .unwrap();
    assert!(written.status.success(), "stderr: {}", String::from_utf8_lossy(&written.stderr));
    assert!(py_root.join("docs/arch.json").is_file());

    let check_after = Command::new(nordarch_bin())
        .args(["check", "--root"])
        .arg(py_root)
        .args(["--no-cache"])
        .output()
        .unwrap();
    assert!(check_after.status.success(), "stdout: {}", String::from_utf8_lossy(&check_after.stdout));

    // Andra --write utan --force ska vägra
    let second = Command::new(nordarch_bin())
        .args(["init", "--root"])
        .arg(py_root)
        .args(["--write"])
        .output()
        .unwrap();
    assert!(!second.status.success(), "init --write utan --force ska ge fel");

    // --write --force ska lyckas
    let forced = Command::new(nordarch_bin())
        .args(["init", "--root"])
        .arg(py_root)
        .args(["--write", "--force", "--project", "CustomDemo"])
        .output()
        .unwrap();
    assert!(forced.status.success(), "stderr: {}", String::from_utf8_lossy(&forced.stderr));
    let spec = load_arch_spec(&py_root.join("docs/arch.json")).unwrap();
    assert_eq!(spec.meta.project, "CustomDemo");
    assert!(!spec.docs.is_empty(), "README.md borde ha indexerats som doc");

    // 2. Temporärt Rust-projekt + --lang sv vs --lang en formatering
    let rs_repo = TempDirGuard::new("init_rs");
    let rs_root = rs_repo.path();
    write_utf8(&rs_root.join("src/types.rs"), "pub struct Point { pub x: i32 }\n");
    write_utf8(
        &rs_root.join("src/main.rs"),
        "mod types;\nuse types::Point;\nfn main() { let _ = Point { x: 1 }; }\n",
    );
    let rs_write = Command::new(nordarch_bin())
        .args(["init", "--root"])
        .arg(rs_root)
        .args(["--write", "--lang", "sv"])
        .output()
        .unwrap();
    assert!(rs_write.status.success());

    let sv_ov = Command::new(nordarch_bin())
        .args(["overview", "--root"])
        .arg(rs_root)
        .args(["--no-cache", "--lang", "sv"])
        .output()
        .unwrap();
    let en_ov = Command::new(nordarch_bin())
        .args(["overview", "--root"])
        .arg(rs_root)
        .args(["--no-cache", "--lang", "en"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&sv_ov.stdout).contains("ÖVERSIKT"));
    assert!(String::from_utf8_lossy(&en_ov.stdout).contains("OVERVIEW"));

    // Verifiera formatter-funktionerna direkt på sv och en
    let rs_spec = load_arch_spec(&rs_root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(rs_root, &rs_spec, None).unwrap();
    let analysis = evaluate_architecture_with_docs(&rs_spec, &snap.files, &snap.docs, false).unwrap();
    let sv_opts = FormatOptions { max_tokens: 220, json: false, lang: OutputLang::Sv };
    let en_opts = FormatOptions { max_tokens: 220, json: false, lang: OutputLang::En };
    assert!(format_check(&analysis.report, &sv_opts).contains("filer"));
    assert!(format_check(&analysis.report, &en_opts).contains("files"));
    let ov = compute_overview(&analysis, None).unwrap();
    assert!(format_overview(&ov, &sv_opts).contains("ZONER:"));
    let fn_rep = find_matches(&analysis, "Point", None).unwrap();
    assert!(format_find(&fn_rep, &sv_opts).contains("TRÄFF"));
    let fo = compute_focus(&analysis, "types", None).unwrap();
    assert!(format_focus(&fo, &sv_opts).contains("FOKUS"));
    let im = compute_impact(&analysis, "types", None).unwrap();
    let im_sv = format_impact(&im, &sv_opts);
    assert!(im_sv.contains("PÅVERKAN") && im_sv.contains("flöden=["), "{im_sv}");
    let pa = check_path(&analysis, "types", "main").unwrap();
    let pa_sv = format_path(&pa, &sv_opts);
    assert!(pa_sv.contains("NEKA") || pa_sv.contains("TILLÅT"));
    let pa_en = format_path(&pa, &en_opts);
    assert!(
        !pa_en.contains("ej tillåten") && !pa_en.contains("Sluter "),
        "Engelsk path får ej läcka svenska regeltexter: {pa_en}"
    );
}

#[test]
fn init_real_northimprove_and_nordpillar_are_valid_and_strictly_read_only() {
    for dir in [r"D:\Projects\NorthImprove", r"D:\Projects\NordPillar"] {
        let p = Path::new(dir);
        if !p.is_dir() {
            continue;
        }
        let before = snapshot_tree(p);
        let out = Command::new(nordarch_bin())
            .args(["init", "--root"])
            .arg(p)
            .arg("--json")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "init på {} misslyckades: {}",
            dir,
            String::from_utf8_lossy(&out.stderr)
        );
        let raw_json = String::from_utf8_lossy(&out.stdout);
        let spec = ArchSpec::from_json_str(&raw_json)
            .unwrap_or_else(|e| panic!("init på {dir} gav ogiltig ArchSpec: {e}"));
        assert!(!spec.zones.is_empty());
        assert!(!spec.blocks.is_empty());
        assert_eq!(
            before,
            snapshot_tree(p),
            "init får ALDRIG ändra eller skapa filer i {dir}"
        );
    }
}

#[test]
fn init_promotes_entry_chain_cli_and_dashboard_to_interface_without_zone_violations() {
    let dir = TempDirGuard::new("init_flat_pkg");
    let r = dir.path();
    write_utf8(&r.join("src/pkg/__init__.py"), "");
    write_utf8(&r.join("src/pkg/model.py"), "class Compass:\n    pass\n");
    write_utf8(&r.join("src/pkg/gates.py"), "from pkg.model import Compass\ndef check():\n    return Compass()\n");
    write_utf8(&r.join("src/pkg/dashboard.py"), "from pkg.gates import check\ndef render():\n    return check()\n");
    write_utf8(&r.join("src/pkg/cli.py"), "from pkg.dashboard import render\nfrom pkg.gates import check\ndef run_cli():\n    return render(), check()\n");
    write_utf8(&r.join("src/pkg/__main__.py"), "from pkg.cli import run_cli\nrun_cli()\n");

    let disc = nordarch::storage::discover_init_inputs(r, Some("FlatPkg")).unwrap();
    let spec = nordarch::analyzer::generate_initial_arch(&disc, true);
    let zone_of = |id: &str| spec.blocks.iter().find(|b| b.id == id).map(|b| b.zone.as_str());
    assert_eq!(zone_of("cli"), Some("interface"), "cli ska placeras i interface: {:?}", spec.blocks);
    assert_eq!(zone_of("dashboard"), Some("interface"), "dashboard ska placeras i interface: {:?}", spec.blocks);
    assert_eq!(zone_of("gates"), Some("core"), "gates ska stanna i core: {:?}", spec.blocks);
    assert_eq!(zone_of("model"), Some("foundation"), "model ska ligga i foundation: {:?}", spec.blocks);

    let snap = load_or_scan_project(r, &spec, None).unwrap();
    let analysis = evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, false).unwrap();
    assert_eq!(analysis.report.red_count, 0, "0 zonbrott tillåts efter init: {:?}", analysis.report.findings);
}

#[test]
fn init_groups_polyglot_rust_crates_and_nested_csharp_projects_without_file_explosion() {
    let dir = TempDirGuard::new("init_polyglot_cs_rs");
    let r = dir.path();
    write_utf8(&r.join("native/render/src/lib.rs"), "pub fn draw() {}\n");
    write_utf8(&r.join("native/core/src/lib.rs"), "pub fn step() {}\n");
    write_utf8(&r.join("apps/AppA/src/AppA.Core/Calc.cs"), "using Shared.Model;\nnamespace AppA.Core { public class Calc {} }\n");
    write_utf8(&r.join("apps/AppA/src/AppA.App/Main.axaml"), "<Window x:Class=\"AppA.App.Main\" xmlns=\"https://github.com/avaloniaui\"></Window>\n");
    write_utf8(&r.join("apps/AppA/src/AppA.App/Main.axaml.cs"), "using AppA.Core;\nnamespace AppA.App { public partial class Main { Calc _c = new(); } }\n");
    write_utf8(&r.join("src/Shared.Model/Entity.cs"), "namespace Shared.Model { public class Entity {} }\n");
    write_utf8(&r.join("src/Shared.Model/Extra.cs"), "namespace Shared.Model { public class Extra {} }\n");
    write_utf8(&r.join("tools/Admin/Program.cs"), "using Shared.Model;\nnamespace Admin { public class Program { Entity _e = new(); } }\n");
    write_utf8(&r.join("website/app.js"), "export function initSite() { return 1; }\n");

    let disc = nordarch::storage::discover_init_inputs(r, Some("PolyApp")).unwrap();
    let spec = nordarch::analyzer::generate_initial_arch(&disc, true);
    assert_eq!(
        spec.blocks.len(),
        7,
        "Blandprojekt ska gruppera per crate/csproj i stället för 1 kloss per fil: {:?}",
        spec.blocks.iter().map(|b| (&b.id, &b.paths)).collect::<Vec<_>>()
    );
    let find_b = |id: &str| spec.blocks.iter().find(|b| b.id == id);
    let appa = find_b("appa_app").expect("saknar appa_app");
    assert!(appa.paths.iter().any(|p| p == "apps/AppA/src/AppA.App/**/*.axaml"));
    assert!(appa.facade.is_none(), "C#/.csproj-kloss ska inte få påtvingad autofasad");
    assert!(find_b("shared_model").unwrap().facade.is_none());
    assert_eq!(appa.zone, "interface");
    assert_eq!(find_b("admin").map(|b| b.zone.as_str()), Some("interface"));
    assert_eq!(find_b("appa_core").map(|b| b.zone.as_str()), Some("core"));
    assert_eq!(find_b("shared_model").map(|b| b.zone.as_str()), Some("foundation"));

    let snap = load_or_scan_project(r, &spec, None).unwrap();
    let analysis = evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, false).unwrap();
    assert!(
        !analysis.report.findings.iter().any(|f| f.rule == "facade_bypass"),
        "C#-klossar utan manuell fasad får inte ge falskt facade_bypass-brus: {:?}",
        analysis.report.findings
    );
}
