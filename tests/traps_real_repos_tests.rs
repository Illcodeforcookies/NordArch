mod common;

use common::{write_utf8, TempDirGuard};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn nordarch_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

fn copy_py_package(src_pkg: &Path, dst_pkg: &Path) {
    std::fs::create_dir_all(dst_pkg).unwrap();
    for entry in std::fs::read_dir(src_pkg).unwrap() {
        let entry = entry.unwrap();
        let p = entry.path();
        if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("py") {
            let dst = dst_pkg.join(entry.file_name());
            std::fs::copy(&p, &dst).unwrap();
        }
    }
}

fn northimprove_arch_json() -> &'static str {
    r#"{
      "schema_version": 1,
      "meta": { "project": "NorthImprove", "languages": ["python"], "roots": ["src/northimprove"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "pure", "to_tags": ["io", "git", "shell", "ui"], "reason": "Ren kärnlogik får aldrig dra in sidovärld." }
        ]
      },
      "zones": [
        { "id": "foundation", "name": "Grundplatta",      "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "analysis",   "name": "Analys & Grindar", "layer": 1, "allowed_deps": ["foundation"] },
        { "id": "sandbox",    "name": "Sandlåda & Git",   "layer": 1, "allowed_deps": ["foundation", "analysis"] },
        { "id": "interface",  "name": "Gränssnitt",       "layer": 2, "allowed_deps": ["foundation", "analysis", "sandbox"] }
      ],
      "blocks": [
        { "id": "model", "zone": "foundation", "status": "active", "tags": ["pure", "hub"],
          "summary": "Datakontrakt, validering och kompassregler.",
          "paths": ["src/northimprove/__init__.py", "src/northimprove/validation.py", "src/northimprove/compass_model.py", "src/northimprove/arch_model.py", "src/northimprove/model.py"],
          "facade": "src/northimprove/model.py",
          "symbols": ["Compass", "ExperimentNode", "is_secret_filename"] },
        { "id": "handoff_model", "zone": "foundation", "status": "active", "tags": ["pure"],
          "summary": "Datakontrakt för överlämning och diagnostik.",
          "paths": ["src/northimprove/handoff_model.py", "src/northimprove/image_codec.py", "src/northimprove/image_diff.py", "src/northimprove/eyes_model.py", "src/northimprove/eyes.py", "src/northimprove/incidents.py"] },
        { "id": "trace", "zone": "foundation", "status": "active", "tags": ["pure"],
          "summary": "Spårning och mätutvinning.", "paths": ["src/northimprove/trace.py"] },
        { "id": "gates", "zone": "analysis", "status": "active", "tags": ["pure"],
          "summary": "Flodtest, cirkelvakt och facit-grind.", "paths": ["src/northimprove/gates.py"] },
        { "id": "xray", "zone": "analysis", "status": "active", "tags": ["pure"],
          "summary": "Kodröntgen och onboarding.", "paths": ["src/northimprove/code_lens.py", "src/northimprove/memory.py", "src/northimprove/scorecard.py"] },
        { "id": "arch_bridge", "zone": "sandbox", "status": "active", "tags": ["shell"],
          "summary": "NordArch-brygga, kodröntgen och onboarding.", "paths": ["src/northimprove/arch_bridge.py", "src/northimprove/xray.py", "src/northimprove/onboarding.py"] },
        { "id": "storage", "zone": "sandbox", "status": "active", "tags": ["io"],
          "summary": "Atomisk tillståndslagring.", "paths": ["src/northimprove/storage.py"] },
        { "id": "handoff", "zone": "sandbox", "status": "active", "tags": ["io", "git"],
          "summary": "Överlämningslogik och Git-status.", "paths": ["src/northimprove/handoff.py"] },
        { "id": "git_ops", "zone": "sandbox", "status": "active", "tags": ["git", "shell"],
          "summary": "Git- och worktree-operationer.",
          "paths": ["src/northimprove/git_ops.py", "src/northimprove/git_inspect.py"],
          "facade": "src/northimprove/git_ops.py" },
        { "id": "command_runner", "zone": "sandbox", "status": "active", "tags": ["shell"],
          "summary": "Kommandokörning i sandlåda.", "paths": ["src/northimprove/command_runner.py"] },
        { "id": "runner", "zone": "sandbox", "status": "active", "tags": ["io", "git", "shell"],
          "summary": "Sandlådelivscykel och experimentkörning.",
          "paths": ["src/northimprove/runner*.py"],
          "facade": "src/northimprove/runner.py" },
        { "id": "briefing", "zone": "interface", "status": "active", "tags": ["io"],
          "summary": "Morgonrapport och briefing.", "paths": ["src/northimprove/briefing.py", "src/northimprove/river_map.py"] },
        { "id": "dashboard", "zone": "interface", "status": "active", "tags": ["ui"],
          "summary": "Fristående HTML-dashboard.",
          "paths": ["src/northimprove/dashboard*.py"],
          "facade": "src/northimprove/dashboard.py" },
        { "id": "cli", "zone": "interface", "status": "active", "tags": ["io", "shell"],
          "summary": "CLI och ingångspunkt.",
          "paths": ["src/northimprove/cli*.py", "src/northimprove/__main__.py"] }
      ]
    }"#
}

#[test]
fn verifies_traps_1_to_3_on_isolated_northimprove_copy() {
    let real_src = Path::new(r"D:\Projects\NorthImprove\src\northimprove");
    if !real_src.is_dir() {
        return;
    }

    let tmp = TempDirGuard::new("ni_traps");
    let copy_root = tmp.path().join("repo");
    let arch_path = tmp.path().join("arch.json");
    write_utf8(&arch_path, northimprove_arch_json());
    copy_py_package(real_src, &copy_root.join("src/northimprove"));

    // Baslinje: riktiga NorthImprove (tempkopia) ska vara ren (0 röda)
    let base_out = Command::new(nordarch_bin())
        .args(["check", "--strict", "--root"])
        .arg(&copy_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--no-cache")
        .output()
        .unwrap();
    let base_txt = String::from_utf8_lossy(&base_out.stdout);
    assert!(
        base_out.status.success(),
        "Ren NorthImprove-kopia ska ge exit 0: {base_txt}\nstderr: {}",
        String::from_utf8_lossy(&base_out.stderr)
    );

    // Fälla 1: Sidovärldsbrott — lägg till `import northimprove.storage` i gates.py
    let gates_path = copy_root.join("src/northimprove/gates.py");
    let orig_gates = std::fs::read_to_string(&gates_path).unwrap();
    write_utf8(&gates_path, &format!("import northimprove.storage\n{orig_gates}"));
    let t1 = Command::new(nordarch_bin())
        .args(["check", "--root"])
        .arg(&copy_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--no-cache")
        .output()
        .unwrap();
    assert_eq!(t1.status.code(), Some(1), "Fälla 1 måste ge exit 1");
    let t1_txt = String::from_utf8_lossy(&t1.stdout);
    assert!(t1_txt.contains("forbid_tag_dep"), "Fälla 1 måste fånga pure -> io: {t1_txt}");
    write_utf8(&gates_path, &orig_gates);

    // Fälla 2: Cirkelberoende — lägg till `import northimprove.model` i validation.py
    let val_path = copy_root.join("src/northimprove/validation.py");
    let orig_val = std::fs::read_to_string(&val_path).unwrap();
    write_utf8(&val_path, &format!("import northimprove.model\n{orig_val}"));
    let t2 = Command::new(nordarch_bin())
        .args(["check", "--root"])
        .arg(&copy_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--no-cache")
        .output()
        .unwrap();
    assert_eq!(t2.status.code(), Some(1), "Fälla 2 måste ge exit 1");
    let t2_txt = String::from_utf8_lossy(&t2.stdout);
    assert!(t2_txt.contains("cycle"), "Fälla 2 måste fånga exakt cirkelkedja: {t2_txt}");
    write_utf8(&val_path, &orig_val);

    // Fälla 3a: Privat runner_eval.py grön från runner.py, RÖD fasadbrott från briefing.py
    let eval_path = copy_root.join("src/northimprove/runner_eval.py");
    write_utf8(&eval_path, "def helper_eval() -> int:\n    return 1\n");
    let runner_path = copy_root.join("src/northimprove/runner.py");
    let orig_runner = std::fs::read_to_string(&runner_path).unwrap();
    write_utf8(&runner_path, &format!("from northimprove.runner_eval import helper_eval\n{orig_runner}"));
    let t3_ok = Command::new(nordarch_bin())
        .args(["check", "--root"])
        .arg(&copy_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--no-cache")
        .output()
        .unwrap();
    assert!(
        t3_ok.status.success(),
        "Privat runner_eval.py importerad av runner.py måste vara GRÖN: {}",
        String::from_utf8_lossy(&t3_ok.stdout)
    );

    let briefing_path = copy_root.join("src/northimprove/briefing.py");
    let orig_briefing = std::fs::read_to_string(&briefing_path).unwrap();
    write_utf8(&briefing_path, &format!("from northimprove.runner_eval import helper_eval\n{orig_briefing}"));
    let t3_fail = Command::new(nordarch_bin())
        .args(["check", "--root"])
        .arg(&copy_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--no-cache")
        .output()
        .unwrap();
    assert_eq!(t3_fail.status.code(), Some(1), "Fälla 3a måste ge exit 1");
    let t3_txt = String::from_utf8_lossy(&t3_fail.stdout);
    assert!(t3_txt.contains("facade_bypass"), "Fälla 3a måste ge facade_bypass: {t3_txt}");
    write_utf8(&briefing_path, &orig_briefing);
    write_utf8(&runner_path, &orig_runner);
    let _ = std::fs::remove_file(&eval_path);

    // Fälla 3b: Re-export-bakväg — model.py återexporterar från storage.py och gates.py importerar via model.py
    let model_path = copy_root.join("src/northimprove/model.py");
    let orig_model = std::fs::read_to_string(&model_path).unwrap();
    write_utf8(
        &model_path,
        &format!(
            "{orig_model}\nfrom northimprove.storage import load_state as _smuggled_load\n__all__ = list(globals().get('__all__', [])) + ['_smuggled_load']\n"
        ),
    );
    write_utf8(
        &gates_path,
        &format!("from northimprove.model import _smuggled_load\n{orig_gates}"),
    );
    let t3b = Command::new(nordarch_bin())
        .args(["check", "--json", "--root"])
        .arg(&copy_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--no-cache")
        .output()
        .unwrap();
    assert_eq!(t3b.status.code(), Some(1), "Fälla 3b måste ge exit 1");
    let t3b_json: serde_json::Value = serde_json::from_slice(&t3b.stdout).unwrap();
    let t3b_findings = t3b_json["findings"].as_array().unwrap();
    assert!(
        t3b_findings.iter().any(|f| {
            f["rule"] == "forbid_tag_dep"
                && f["path"] == "src/northimprove/gates.py"
                && f["message"]
                    .as_str()
                    .is_some_and(|m| m.contains("via src/northimprove/model.py"))
        }),
        "Fälla 3b måste specifikt fälla gates.py via re-export-kedjan i model.py: {t3b_findings:?}"
    );
    write_utf8(&model_path, &orig_model);
    write_utf8(&gates_path, &orig_gates);
}

type DirSnapshot = Vec<(String, bool, u64, Option<std::time::SystemTime>, Vec<u8>)>;

fn snapshot_dir_state(dir: &Path) -> Option<DirSnapshot> {
    if !dir.exists() {
        return None;
    }
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let meta = entry.metadata().unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let bytes = if meta.is_file() {
            std::fs::read(&path).unwrap_or_default()
        } else {
            Vec::new()
        };
        entries.push((name, meta.is_dir(), meta.len(), meta.modified().ok(), bytes));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Some(entries)
}

#[test]
fn verifies_trap_4_read_only_on_real_nordpillar() {
    let real_root = Path::new(r"D:\Projects\NordPillar");
    if !real_root.join("crates").is_dir() {
        return;
    }
    let nordarch_dir = real_root.join(".nordarch");
    let nordarch_before = snapshot_dir_state(&nordarch_dir);

    let tmp = TempDirGuard::new("np_trap4");
    let arch_path = tmp.path().join("nordpillar_arch.json");
    let cache_path = tmp.path().join("nordpillar_observed.json");
    write_utf8(
        &arch_path,
        r#"{
          "schema_version": 1,
          "meta": {
            "project": "NordPillar",
            "languages": ["rust"],
            "roots": [
              "crates/engine_math/src",
              "crates/engine_world/src",
              "crates/engine_render/src",
              "crates/engine_studio/src",
              "crates/nordpillar_demo/src"
            ]
          },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": []
          },
          "zones": [
            { "id": "math",   "name": "Matematik", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "world",  "name": "Värld",     "layer": 1, "allowed_deps": ["math"] },
            { "id": "render", "name": "Rendering", "layer": 2, "allowed_deps": ["math", "world"] },
            { "id": "studio", "name": "Studio",    "layer": 3, "allowed_deps": ["math", "world", "render"] },
            { "id": "app",    "name": "Demo-app",  "layer": 4, "allowed_deps": ["math", "world", "render", "studio"] }
          ],
          "blocks": [
            { "id": "engine_math",     "zone": "math",   "status": "active", "tags": ["pure"], "summary": "Matematik", "paths": ["crates/engine_math/src/**"], "symbols": ["Vec3", "clamp_unit"] },
            { "id": "engine_world",    "zone": "world",  "status": "active", "tags": ["pure"], "summary": "Värld",     "paths": ["crates/engine_world/src/**"], "symbols": ["WorldRecipe", "SimulationWorld"] },
            { "id": "engine_render",   "zone": "render", "status": "active", "tags": ["gpu"],  "summary": "Rendering", "paths": ["crates/engine_render/src/**"], "symbols": ["RenderError", "StudioOverlay"] },
            { "id": "engine_studio",   "zone": "studio", "status": "active", "tags": ["ui"],   "summary": "Studio",    "paths": ["crates/engine_studio/src/**"], "symbols": ["StudioSession"] },
            { "id": "nordpillar_demo", "zone": "app",    "status": "active", "tags": ["io"],   "summary": "Demo-app",  "paths": ["crates/nordpillar_demo/src/**"], "symbols": ["main"] }
          ]
        }"#,
    );

    // Kör kall skanning (skriver ENDAST till tmp/nordpillar_observed.json)
    let out1 = Command::new(nordarch_bin())
        .args(["check", "--json", "--root"])
        .arg(real_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--cache")
        .arg(&cache_path)
        .output()
        .unwrap();
    let json1: serde_json::Value = serde_json::from_slice(&out1.stdout).unwrap_or_else(|e| {
        panic!(
            "Ogiltig JSON från NordPillar check: {e}\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&out1.stdout),
            String::from_utf8_lossy(&out1.stderr)
        )
    });
    assert!(
        json1["file_count"].as_u64().unwrap_or(0) >= 140,
        "Förväntade >= 140 .rs-filer i NordPillar: {json1}"
    );
    let findings = json1["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule"] == "parse_error"),
        "0 parse-fel krävs i NordPillar: {findings:?}"
    );
    assert!(
        !findings.iter().any(|f| f["rule"] == "zone_dep"),
        "0 zonbrott i NordPillars 4-lagersarkitektur: {findings:?}"
    );
    // Övriga crates (`engine_world`, `engine_render`, `engine_studio`) har äkta interna 600-raders-split-cirklar,
    // men 0 cirklar får korsa crate-gränser eller härstamma från `#[cfg(test)]`/testfiler, och `engine_math` + `nordpillar_demo` ska ha 0 cirklar.
    for f in findings.iter().filter(|f| f["rule"] == "cycle") {
        let msg = f["message"].as_str().unwrap_or("");
        assert!(
            !msg.contains("/tests/"),
            "Ren testfil läckte in i cirkel: {msg}"
        );
        let crates_in_cycle: BTreeSet<&str> = msg
            .split(" -> ")
            .filter_map(|seg| seg.strip_prefix("Cirkelberoende: ").or(Some(seg)))
            .filter_map(|p| p.strip_prefix("crates/")?.split('/').next())
            .collect();
        assert!(
            crates_in_cycle.len() <= 1,
            "0 falska cross-crate-cirklar i NordPillar tillåtna: {msg}"
        );
        assert!(
            !crates_in_cycle.contains("engine_math") && !crates_in_cycle.contains("nordpillar_demo"),
            "engine_math och nordpillar_demo får ha 0 falska cirklar: {msg}"
        );
    }
    assert_eq!(
        snapshot_dir_state(&nordarch_dir),
        nordarch_before,
        "check --cache får aldrig skapa eller ändra något i NordPillars .nordarch-mapp!"
    );

    // Bekräfta ur den sparade cachen att inga rena testfiler (/tests/) lagts in i produktionsgrafen.
    let cache_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&cache_path).unwrap()).unwrap();
    let cached_files = cache_json["files"].as_array().unwrap();
    assert!(
        cached_files.len() >= 140
            && !cached_files.iter().any(|f| {
                f["path"]
                    .as_str()
                    .is_some_and(|p| p.contains("/tests/"))
            }),
        "NordPillar-cachen ska innehålla >= 140 källfiler och 0 /tests/-filer"
    );

    // Verifiera pub use-spårning via impact på engine_world (måste träffa både engine_render och engine_studio!)
    let out_imp = Command::new(nordarch_bin())
        .args(["impact", "engine_world", "--json", "--root"])
        .arg(real_root)
        .arg("--arch")
        .arg(&arch_path)
        .arg("--cache")
        .arg(&cache_path)
        .output()
        .unwrap();
    assert!(out_imp.status.success());
    let imp_json: serde_json::Value = serde_json::from_slice(&out_imp.stdout).unwrap();
    let direct: Vec<&str> = imp_json["direct"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(
        direct.contains(&"engine_render") && direct.contains(&"engine_studio"),
        "pub use mellan crates i NordPillar måste koppla engine_world till render & studio: {imp_json}"
    );
    assert_eq!(
        snapshot_dir_state(&nordarch_dir),
        nordarch_before,
        "impact --cache får aldrig skapa eller ändra något i NordPillars .nordarch-mapp!"
    );
}
