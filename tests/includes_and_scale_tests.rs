mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::analyzer::{evaluate_architecture, evaluate_architecture_with_docs};
use nordarch::schema::{merge_arch_includes, ArchIncludeSpec, ArchSpec, Severity};
use nordarch::storage::{
    load_arch_spec_in_root, load_or_scan_project, mutate_arch_atomic_in_root,
};
use std::path::Path;
use std::process::Command;

fn nordarch_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

#[test]
fn includes_merge_recursive_diamond_and_reject_invalid_cases() {
    let dir = TempDirGuard::new("includes_unit");
    let root = dir.path();

    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "includes": ["docs/arch/zones.json", "docs/arch/app.json"],
          "meta": { "project": "SplitRepo", "languages": ["csharp", "typescript"], "roots": ["src"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": []
          },
          "zones": [],
          "blocks": []
        }"#,
    );
    write_utf8(
        &root.join("docs/arch/shared.json"),
        r#"{
          "schema_version": 1,
          "zones": [
            { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" }
          ],
          "blocks": [
            { "id": "core_types", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Typer", "paths": ["src/Core/*.cs"] }
          ]
        }"#,
    );
    write_utf8(
        &root.join("docs/arch/zones.json"),
        r#"{
          "schema_version": 1,
          "includes": ["docs/arch/shared.json"],
          "zones": [
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ]
        }"#,
    );
    write_utf8(
        &root.join("docs/arch/app.json"),
        r#"{
          "schema_version": 1,
          "includes": ["docs/arch/shared.json"],
          "blocks": [
            { "id": "web_ui", "zone": "app", "status": "active", "tags": ["ui"], "summary": "Web", "paths": ["src/Web/*.ts"] }
          ]
        }"#,
    );

    let merged = load_arch_spec_in_root(root, &root.join("docs/arch.json"))
        .expect("diamant-include får inte skapa dubbletter");
    assert_eq!(merged.zones.len(), 2);
    assert_eq!(merged.blocks.len(), 2);

    // Ren enhetskontroll av ArchIncludeSpec + merge_arch_includes
    let inc = ArchIncludeSpec::from_json_str(r#"{"schema_version":1,"zones":[],"blocks":[]}"#).unwrap();
    assert!(merge_arch_includes(merged.clone(), &[inc]).is_ok());

    // Saknad include-fil
    write_utf8(
        &root.join("docs/missing_inc.json"),
        r#"{"schema_version":1,"includes":["docs/arch/saknas.json"],"meta":{"project":"X","roots":["src"]},"rules":{"max_file_lines":600,"allow_cycles":false,"unmapped_file_mode":"warn_quarantine"},"zones":[],"blocks":[]}"#,
    );
    assert!(load_arch_spec_in_root(root, &root.join("docs/missing_inc.json")).is_err());

    // Traversal ../
    write_utf8(
        &root.join("docs/traversal.json"),
        r#"{"schema_version":1,"includes":["../outside.json"],"meta":{"project":"X","roots":["src"]},"rules":{"max_file_lines":600,"allow_cycles":false,"unmapped_file_mode":"warn_quarantine"},"zones":[],"blocks":[]}"#,
    );
    assert!(load_arch_spec_in_root(root, &root.join("docs/traversal.json")).is_err());

    // Cirkulär include
    write_utf8(&root.join("docs/arch/cyc_a.json"), r#"{"schema_version":1,"includes":["docs/arch/cyc_b.json"]}"#);
    write_utf8(&root.join("docs/arch/cyc_b.json"), r#"{"schema_version":1,"includes":["docs/arch/cyc_a.json"]}"#);
    write_utf8(
        &root.join("docs/cyc_root.json"),
        r#"{"schema_version":1,"includes":["docs/arch/cyc_a.json"],"meta":{"project":"X","roots":["src"]},"rules":{"max_file_lines":600,"allow_cycles":false,"unmapped_file_mode":"warn_quarantine"},"zones":[{"id":"z","name":"Z","layer":0,"allowed_deps":[]}],"blocks":[]}"#,
    );
    assert!(load_arch_spec_in_root(root, &root.join("docs/cyc_root.json")).is_err());

    // Duplicerat block-ID över fragment
    write_utf8(
        &root.join("docs/arch/dup.json"),
        r#"{"schema_version":1,"blocks":[{"id":"core_types","zone":"core","status":"active","summary":"D","paths":["src/D/*.cs"]}]}"#,
    );
    write_utf8(
        &root.join("docs/dup_root.json"),
        r#"{"schema_version":1,"includes":["docs/arch/shared.json","docs/arch/dup.json"],"meta":{"project":"X","roots":["src"]},"rules":{"max_file_lines":600,"allow_cycles":false,"unmapped_file_mode":"warn_quarantine"},"zones":[],"blocks":[]}"#,
    );
    assert!(load_arch_spec_in_root(root, &root.join("docs/dup_root.json")).is_err());
}

#[test]
fn atomic_write_commands_work_on_split_arch_without_duplicating_fragments() {
    let dir = TempDirGuard::new("includes_write");
    let root = dir.path();

    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "includes": ["docs/arch/base.json"],
          "meta": { "project": "SplitWrite", "languages": ["csharp"], "roots": ["src"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": []
          },
          "zones": [],
          "blocks": []
        }"#,
    );
    write_utf8(
        &root.join("docs/arch/base.json"),
        r#"{
          "schema_version": 1,
          "zones": [{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }],
          "blocks": [
            { "id": "core_b", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/Core.cs"] }
          ],
          "matrices": [
            { "id": "edges", "name": "Kantfall", "rows": ["Tom"], "cols": ["Standard"],
              "cells": { "0:0": { "expect": "OK", "owner": "core_b" } } }
          ]
        }"#,
    );
    write_utf8(&root.join("src/Core.cs"), "namespace S; public class Core {}\n");
    write_utf8(&root.join("src/Extra.cs"), "namespace S; public class Extra {}\n");
    write_utf8(&root.join("src/Noise.cs"), "namespace S; public class Noise {}\n");

    let arch_path = root.join("docs/arch.json");
    let upd = Command::new(nordarch_bin())
        .args(["block", "update", "core_b", "--summary", "Uppdaterad kärna", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(upd.status.success(), "{}", String::from_utf8_lossy(&upd.stderr));

    let add = Command::new(nordarch_bin())
        .args(["block", "add", "planned_ui", "--zone", "core", "--summary", "Planerad", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(add.status.success(), "{}", String::from_utf8_lossy(&add.stderr));

    let appr = Command::new(nordarch_bin())
        .args(["drift", "approve", "src/Extra.cs", "--block", "core_b", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(appr.status.success(), "{}", String::from_utf8_lossy(&appr.stderr));

    let rej = Command::new(nordarch_bin())
        .args(["drift", "reject", "src/Noise.cs", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(rej.status.success(), "{}", String::from_utf8_lossy(&rej.stderr));

    let mat = Command::new(nordarch_bin())
        .args(["matrix", "set", "edges", "new:0", "--row", "Krasch", "--expect", "Säker", "--owner", "core_b", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(mat.status.success(), "{}", String::from_utf8_lossy(&mat.stderr));

    let raw_root: ArchSpec = ArchSpec::from_json_str(&std::fs::read_to_string(&arch_path).unwrap()).unwrap_or_else(|_| {
        // root kan ha tom zones eftersom zon ligger i fragment
        serde_json::from_str(&std::fs::read_to_string(&arch_path).unwrap()).unwrap()
    });
    assert_eq!(raw_root.includes, vec!["docs/arch/base.json".to_string()]);
    assert!(!raw_root.blocks.iter().any(|b| b.id == "core_b"), "Fragmentets block får ej dupliceras i root!");

    let merged = load_arch_spec_in_root(root, &arch_path).unwrap();
    assert_eq!(merged.blocks.iter().find(|b| b.id == "core_b").unwrap().summary, "Uppdaterad kärna");
    assert!(merged.blocks.iter().any(|b| b.id == "planned_ui"));
    assert!(merged.rules.rejected_paths.contains(&"src/Noise.cs".to_string()));
    assert_eq!(merged.matrices[0].rows.len(), 2);

    // Ta bort Noise.cs och kör strikt check -> ska gå rent!
    std::fs::remove_file(root.join("src/Noise.cs")).unwrap();
    let chk = Command::new(nordarch_bin())
        .args(["check", "--strict", "--root"])
        .arg(root)
        .args(["--no-cache"])
        .output()
        .unwrap();
    assert!(chk.status.success(), "stdout: {}", String::from_utf8_lossy(&chk.stdout));

    // Testa även mutate_arch_atomic_in_root direkt
    let r = mutate_arch_atomic_in_root(root, &arch_path, |spec| Ok((spec.clone(), 42usize))).unwrap();
    assert_eq!(r, 42);
}

#[test]
fn init_supports_csharp_and_typescript_projects() {
    // C#-projekt med flera projektmappar
    let cs_dir = TempDirGuard::new("init_cs");
    let cs_root = cs_dir.path();
    write_utf8(&cs_root.join("src/MyApp.Core/Entity.cs"), "namespace MyApp.Core;\npublic class Entity {}\n");
    write_utf8(&cs_root.join("src/MyApp.Infra/Repo.cs"), "using MyApp.Core;\nnamespace MyApp.Infra;\npublic class Repo { public Entity Load() => new Entity(); }\n");
    write_utf8(&cs_root.join("tests/MyApp.Tests/RepoTests.cs"), "using Xunit;\npublic class RepoTests { [Fact] public void T() {} }\n");

    let before = snapshot_tree(cs_root);
    let dry = Command::new(nordarch_bin()).args(["init", "--root"]).arg(cs_root).output().unwrap();
    assert!(dry.status.success());
    assert_eq!(before, snapshot_tree(cs_root), "init utan --write måste vara skrivskyddad");

    let wr = Command::new(nordarch_bin()).args(["init", "--write", "--root"]).arg(cs_root).output().unwrap();
    assert!(wr.status.success(), "{}", String::from_utf8_lossy(&wr.stderr));
    let chk = Command::new(nordarch_bin()).args(["check", "--strict", "--root"]).arg(cs_root).args(["--no-cache"]).output().unwrap();
    assert!(chk.status.success(), "stdout: {}", String::from_utf8_lossy(&chk.stdout));

    // TS/JS-projekt
    let ts_dir = TempDirGuard::new("init_ts");
    let ts_root = ts_dir.path();
    write_utf8(&ts_root.join("src/core/model.ts"), "export interface Item { id: string }\n");
    write_utf8(&ts_root.join("src/ui/page.tsx"), "import type { Item } from '../core/model';\nexport function Page(i: Item) { return i.id; }\n");
    write_utf8(&ts_root.join("src/ui/page.test.tsx"), "import { Page } from './page';\nexport const t = () => Page({ id: '1' });\n");

    let wr_ts = Command::new(nordarch_bin()).args(["init", "--write", "--root"]).arg(ts_root).output().unwrap();
    assert!(wr_ts.status.success(), "{}", String::from_utf8_lossy(&wr_ts.stderr));
    let chk_ts = Command::new(nordarch_bin()).args(["check", "--strict", "--root"]).arg(ts_root).args(["--no-cache"]).output().unwrap();
    assert!(chk_ts.status.success(), "stdout: {}", String::from_utf8_lossy(&chk_ts.stdout));
}

fn is_scale_400_fixture_ready(root: &Path) -> bool {
    std::fs::read_to_string(root.join("fixture_ready.txt"))
        .ok()
        .as_deref()
        == Some("v1:400\n")
        && root.join("docs/arch.json").is_file()
}

fn write_scale_400_fixture_files(root: &Path) {
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "includes": [
            "docs/arch/zones.json",
            "docs/arch/core.json",
            "docs/arch/domain.json",
            "docs/arch/services.json",
            "docs/arch/ui.json"
          ],
          "meta": { "project": "Scale400", "languages": ["csharp", "typescript"], "roots": ["src"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": [
              { "from_tag": "pure", "to_tags": ["io"], "reason": "Ren domän får ej nå I/O." }
            ]
          },
          "zones": [],
          "blocks": []
        }"#,
    );
    write_utf8(
        &root.join("docs/arch/zones.json"),
        r#"{
          "schema_version": 1,
          "zones": [
            { "id": "foundation", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "domain", "name": "Domän", "layer": 1, "allowed_deps": ["foundation"] },
            { "id": "services", "name": "Tjänster", "layer": 1, "allowed_deps": ["foundation", "domain"] },
            { "id": "ui", "name": "UI", "layer": 2, "allowed_deps": ["foundation", "domain", "services"] }
          ]
        }"#,
    );

    let zone_specs = [
        ("core", "foundation", "pure", 5),
        ("domain", "domain", "pure", 5),
        ("services", "services", "io", 5),
        ("ui", "ui", "ui", 5),
    ];
    for (frag_name, zone, tag, count) in zone_specs {
        let mut blocks = Vec::new();
        for b in 0..count {
            let id = format!("{zone}_{b}");
            blocks.push(serde_json::json!({
                "id": id,
                "zone": zone,
                "status": "active",
                "tags": [tag],
                "summary": format!("Block {id}"),
                "paths": [format!("src/{id}/**")]
            }));
        }
        let frag = serde_json::json!({ "schema_version": 1, "blocks": blocks });
        write_utf8(
            &root.join(format!("docs/arch/{frag_name}.json")),
            &serde_json::to_string_pretty(&frag).unwrap(),
        );
    }

    // 20 block * 20 filer (12/13 .cs + 7/8 .ts) = 400 filer
    let mut cs_count = 0usize;
    let mut ts_count = 0usize;
    for b_idx in 0..20usize {
        let zone = match b_idx / 5 {
            0 => "foundation",
            1 => "domain",
            2 => "services",
            _ => "ui",
        };
        let block_id = format!("{zone}_{}", b_idx % 5);
        let n_cs = if b_idx % 2 == 0 { 13 } else { 12 };
        for f in 0..20usize {
            if f < n_cs {
                cs_count += 1;
                let imp = match zone {
                    "foundation" => String::new(),
                    "domain" => format!("using Scale400.Foundation_{};\n", b_idx % 5),
                    "services" => format!("using Scale400.Domain_{};\n", b_idx % 5),
                    _ => format!("using Scale400.Services_{};\n", b_idx % 5),
                };
                let ns = format!(
                    "Scale400.{}_{}",
                    zone[..1].to_uppercase() + &zone[1..],
                    b_idx % 5
                );
                write_utf8(
                    &root.join(format!("src/{block_id}/CsFile{f}.cs")),
                    &format!("{imp}namespace {ns};\npublic class CsType_{b_idx}_{f} {{}}\n"),
                );
            } else {
                ts_count += 1;
                let imp = match zone {
                    "foundation" => String::new(),
                    "domain" => format!("import {{ TsVal_{f} }} from '../foundation_{}/TsFile19';\n", b_idx % 5),
                    "services" => format!("import {{ TsVal_{f} }} from '../domain_{}/TsFile19';\n", b_idx % 5),
                    _ => format!("import {{ TsVal_{f} }} from '../services_{}/TsFile19';\n", b_idx % 5),
                };
                write_utf8(
                    &root.join(format!("src/{block_id}/TsFile{f}.ts")),
                    &format!("{imp}export const TsVal_{f} = {f};\n"),
                );
            }
        }
    }
    assert_eq!(cs_count + ts_count, 400);
    write_utf8(&root.join("fixture_ready.txt"), "v1:400\n");
}

fn ensure_scale_400_fixture(root: &std::path::Path) {
    if is_scale_400_fixture_ready(root) {
        return;
    }
    let parent = root.parent().expect("fixture_root måste ha förälder");
    std::fs::create_dir_all(parent).unwrap();
    let tmp_root = parent.join(format!("scale_400_v1_tmp_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_root);
    write_scale_400_fixture_files(&tmp_root);

    if let Err(err) = std::fs::rename(&tmp_root, root) {
        let _ = std::fs::remove_dir_all(&tmp_root);
        if !is_scale_400_fixture_ready(root) {
            panic!("Kunde inte flytta fixture till {}: {err}", root.display());
        }
    }
}

#[test]
fn synthetic_400_file_mixed_cs_ts_with_5_includes_passes_and_catches_traps() {
    let fixture_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test_fixtures/scale_400_v1");
    ensure_scale_400_fixture(&fixture_root);

    let spec = load_arch_spec_in_root(&fixture_root, &fixture_root.join("docs/arch.json")).unwrap();
    let cache_dir = TempDirGuard::new("scale_400_cache");
    let cache_path = cache_dir.path().join("observed.json");
    let snap = load_or_scan_project(&fixture_root, &spec, Some(&cache_path)).unwrap();
    assert_eq!(snap.files.len(), 400);

    let analysis = evaluate_architecture_with_docs(&spec, &snap.files, &snap.docs, true).unwrap();
    assert_eq!(analysis.report.red_count, 0, "Fynd: {:?}", analysis.report.findings);
    assert_eq!(analysis.report.yellow_count, 0, "Fynd: {:?}", analysis.report.findings);

    // Injicera cirkel + zonbrott + pure -> io i en domänfil
    let mut trap_files = snap.files;
    let target = trap_files.iter_mut().find(|f| f.path == "src/domain_0/CsFile0.cs").unwrap();
    target.imports.push("using::Scale400.Services_0".to_string());
    let target_f = trap_files.iter_mut().find(|f| f.path == "src/foundation_0/CsFile0.cs").unwrap();
    target_f.imports.push("using::Scale400.Domain_0".to_string());

    let trapped = evaluate_architecture(&spec, &trap_files, true).unwrap();
    assert!(trapped.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "cycle"));
    assert!(trapped.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "zone_dep"));
    assert!(trapped.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "forbid_tag_dep"));
}
