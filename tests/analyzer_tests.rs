use nordarch::analyzer::{
    check_path, compute_focus, compute_impact, compute_overview, evaluate_architecture,
    find_matches, transitive_reduction,
};
use nordarch::scanner_py::scan_python_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::schema::{
    ArchSpec, ObservedFile, Severity, UnmappedFileMode,
};

fn py_file(path: &str, src: &str, lines_override: Option<usize>) -> ObservedFile {
    let scanned = scan_python_source(path, src).expect("giltig Python-kod i test");
    let lines = lines_override.unwrap_or_else(|| src.lines().count());
    ObservedFile {
        path: scanned.path,
        lines,
        block_id: None,
        language: Some("python".into()),
        imports: scanned.imports,
        reexports: scanned.reexports,
        modules: scanned.modules,
        symbols: scanned.symbols,
        ..ObservedFile::default()
    }
}

fn rs_file(path: &str, src: &str) -> ObservedFile {
    let scanned = scan_rust_source(path, src).expect("giltig Rust-kod i test");
    ObservedFile {
        path: scanned.path,
        lines: src.lines().count(),
        block_id: None,
        language: Some("rust".into()),
        imports: scanned.imports,
        reexports: scanned.reexports,
        modules: scanned.modules,
        symbols: scanned.symbols,
        ignored_test_items: scanned.ignored_test_items,
        ..ObservedFile::default()
    }
}

fn sample_py_spec() -> ArchSpec {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "DemoPy", "languages": ["python"], "roots": ["src/demo"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "pure", "to_tags": ["io", "shell"], "reason": "Ren logik får inte dra in I/O." }
        ]
      },
      "zones": [
        { "id": "foundation", "name": "Grundplatta", "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "analysis",   "name": "Analys",      "layer": 1, "allowed_deps": ["foundation"] },
        { "id": "sandbox",    "name": "Sandlåda",    "layer": 1, "allowed_deps": ["foundation", "analysis"] },
        { "id": "interface",  "name": "Gränssnitt",  "layer": 2, "allowed_deps": ["foundation", "analysis", "sandbox"] }
      ],
      "blocks": [
        { "id": "model", "zone": "foundation", "status": "active", "tags": ["pure", "hub"],
          "summary": "Datakontrakt och validering av hemligheter (åäö).",
          "paths": ["src/demo/__init__.py", "src/demo/validation.py", "src/demo/model.py"],
          "facade": "src/demo/model.py",
          "symbols": ["Compass", "is_secret_filename"] },
        { "id": "gates", "zone": "analysis", "status": "active", "tags": ["pure"],
          "summary": "Flodtest och cirkelvakt.",
          "paths": ["src/demo/gates.py"],
          "symbols": ["decide_outcome"] },
        { "id": "storage", "zone": "sandbox", "status": "active", "tags": ["io"],
          "summary": "Disklagring.",
          "paths": ["src/demo/storage.py"],
          "symbols": ["load_state"] },
        { "id": "bridge", "zone": "foundation", "status": "active", "tags": [],
          "summary": "Otaggad bryggfil för re-export-test.",
          "paths": ["src/demo/bridge.py"] },
        { "id": "runner", "zone": "sandbox", "status": "active", "tags": ["io", "shell"],
          "summary": "Sandlådekörning.",
          "paths": ["src/demo/runner*.py"],
          "facade": "src/demo/runner.py",
          "symbols": ["run_sandbox"] },
        { "id": "briefing", "zone": "interface", "status": "active", "tags": ["io"],
          "summary": "Sammanfattning och CLI.",
          "paths": ["src/demo/briefing.py"],
          "symbols": ["render_briefing"] },
        { "id": "future_ui", "zone": "interface", "status": "planned", "tags": [],
          "summary": "Planerad vy i Fas 2.",
          "paths": ["src/demo/future_ui.py"],
          "symbols": ["not_built_yet"] }
      ],
      "flows": [
        { "id": "conclude_exp", "name": "Avsluta experiment", "trigger": "demo conclude", "budget_ms": 1000,
          "steps": [
            { "block": "runner", "action": "Kör facit", "budget_ms": 800 },
            { "block": "gates", "action": "Utvärdera grind", "budget_ms": 50 }
          ] }
      ],
      "matrices": [
        { "id": "edges", "name": "Kantfall", "rows": ["Fil > 600"], "cols": ["Normal"],
          "cells": { "0:0": { "expect": "Röd utgång", "owner": "gates", "test": "test_gates.py" } } }
      ]
    }"#;
    ArchSpec::from_json_str(raw).unwrap()
}

fn clean_py_files() -> Vec<ObservedFile> {
    vec![
        py_file("src/demo/__init__.py", "", None),
        py_file(
            "src/demo/validation.py",
            "def is_secret_filename(name: str) -> bool:\n    return name.endswith('.key')\n",
            None,
        ),
        py_file(
            "src/demo/model.py",
            "from demo.validation import is_secret_filename\n__all__ = ['Compass', 'is_secret_filename']\nclass Compass:\n    pass\n",
            None,
        ),
        py_file(
            "src/demo/gates.py",
            "from demo.model import Compass, is_secret_filename\ndef decide_outcome() -> bool:\n    return is_secret_filename('a')\n",
            None,
        ),
        py_file(
            "src/demo/storage.py",
            "from demo.model import Compass\ndef load_state() -> Compass:\n    return Compass()\n",
            None,
        ),
        py_file("src/demo/bridge.py", "def noop() -> None:\n    pass\n", None),
        py_file(
            "src/demo/runner_eval.py",
            "from demo.gates import decide_outcome\ndef eval_inner() -> bool:\n    return decide_outcome()\n",
            None,
        ),
        py_file(
            "src/demo/runner.py",
            "from demo.runner_eval import eval_inner\nfrom demo.storage import load_state\ndef run_sandbox() -> bool:\n    load_state()\n    return eval_inner()\n",
            None,
        ),
        py_file(
            "src/demo/briefing.py",
            "from demo.runner import run_sandbox\ndef render_briefing() -> bool:\n    return run_sandbox()\n",
            None,
        ),
    ]
}

#[test]
fn python_clean_project_passes_strict_and_allows_private_helper_in_same_block() {
    let spec = sample_py_spec();
    let files = clean_py_files();
    let analysis = evaluate_architecture(&spec, &files, true).expect("analys ska lyckas");

    assert_eq!(analysis.report.red_count, 0, "Fynd: {:?}", analysis.report.findings);
    assert_eq!(analysis.report.yellow_count, 0, "Fynd: {:?}", analysis.report.findings);
    assert!(analysis.cycles.is_empty());
    // Planned-klossens saknade symbol får inte skapa varning eller fel
    assert!(!analysis
        .report
        .findings
        .iter()
        .any(|f| f.block_id.as_deref() == Some("future_ui")));
}

#[test]
fn catches_side_world_reexport_backdoor_facade_bypass_cycles_lines_unmapped_and_symbols() {
    let spec = sample_py_spec();

    // 1. Sidovärldsbrott: gates [pure] -> storage [io]
    let mut files_trap1 = clean_py_files();
    files_trap1[3] = py_file(
        "src/demo/gates.py",
        "from demo.model import Compass\nimport demo.storage\ndef decide_outcome() -> bool:\n    return True\n",
        None,
    );
    let a1 = evaluate_architecture(&spec, &files_trap1, false).unwrap();
    assert!(a1.report.red_count >= 1);
    assert!(
        a1.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "forbid_tag_dep"),
        "Sidovärldsbrott måste ge röd forbid_tag_dep: {:?}",
        a1.report.findings
    );

    // 2. Cirkelberoende via re-export / direkt (validation -> model -> validation)
    let mut files_trap2 = clean_py_files();
    files_trap2[1] = py_file(
        "src/demo/validation.py",
        "import demo.model\ndef is_secret_filename(name: str) -> bool:\n    return False\n",
        None,
    );
    let a2 = evaluate_architecture(&spec, &files_trap2, false).unwrap();
    assert!(
        a2.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "cycle"),
        "Cirkel måste ge röd cycle: {:?}",
        a2.report.findings
    );
    assert!(
        a2.cycles.iter().any(|c| c.contains(&"src/demo/model.py".to_string())
            && c.contains(&"src/demo/validation.py".to_string())),
        "Exakt filkedja för cirkeln måste rapporteras: {:?}",
        a2.cycles
    );

    // 3a. Fasadbrott: briefing importerar privat runner_eval.py förbi runner.py
    let mut files_trap3a = clean_py_files();
    files_trap3a[8] = py_file(
        "src/demo/briefing.py",
        "from demo.runner_eval import eval_inner\ndef render_briefing() -> bool:\n    return eval_inner()\n",
        None,
    );
    let a3a = evaluate_architecture(&spec, &files_trap3a, false).unwrap();
    assert!(
        a3a.report.findings.iter().any(|f| f.severity == Severity::Red
            && f.rule == "facade_bypass"
            && f.message.contains("src/demo/runner.py")),
        "Fasadbrott måste peka ut officiell fasad: {:?}",
        a3a.report.findings
    );

    // 3b. Bakväg via re-export: bridge (otaggad i foundation) återexporterar load_state från storage (io i foundation),
    // så zonregeln är grön och ENDAST tagg-bakvägen (pure -> bridge -> io) fäller gates.py!
    let mut spec_3b = sample_py_spec();
    spec_3b
        .blocks
        .iter_mut()
        .find(|b| b.id == "storage")
        .unwrap()
        .zone = "foundation".into();
    let mut files_trap3b = clean_py_files();
    files_trap3b[5] = py_file(
        "src/demo/bridge.py",
        "from demo.storage import load_state\n__all__ = ['load_state']\n",
        None,
    );
    files_trap3b[3] = py_file(
        "src/demo/gates.py",
        "from demo.bridge import load_state\ndef decide_outcome() -> bool:\n    return bool(load_state())\n",
        None,
    );
    let a3b = evaluate_architecture(&spec_3b, &files_trap3b, false).unwrap();
    assert!(
        a3b.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "forbid_tag_dep"),
        "Re-export-bakväg pure -> bridge -> io måste fångas som forbid_tag_dep: {:?}",
        a3b.report.findings
    );

    // 4. Filstorlek (540 gul, 601 röd), okänd fil (gul vs --strict röd), saknad symbol (gul vs --strict röd) och parse_error (röd)
    let mut files_misc = clean_py_files();
    files_misc[3] = py_file(
        "src/demo/gates.py",
        "from demo.model import Compass\ndef renamed_fn() -> bool:\n    return True\n",
        Some(540),
    );
    files_misc[7].lines = 601;
    files_misc.push(py_file("src/demo/orphan.py", "x = 1\n", None));
    files_misc.push(ObservedFile {
        path: "src/demo/broken.py".into(),
        lines: 5,
        block_id: None,
        language: Some("python".into()),
        parse_error: Some("Ogiltig syntax".into()),
        ..ObservedFile::default()
    });

    let normal = evaluate_architecture(&spec, &files_misc, false).unwrap();
    let strict = evaluate_architecture(&spec, &files_misc, true).unwrap();

    assert!(normal.report.findings.iter().any(|f| f.severity == Severity::Yellow && f.rule == "file_lines_warn"));
    assert!(normal.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "file_lines_limit"));
    assert!(normal.report.findings.iter().any(|f| f.severity == Severity::Yellow && f.rule == "unmapped_file"));
    assert!(strict.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "unmapped_file"));
    assert!(normal.report.findings.iter().any(|f| f.severity == Severity::Yellow && f.rule == "missing_symbol"));
    assert!(strict.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "missing_symbol"));
    assert!(normal.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "parse_error"));

    // UnmappedFileMode::Ignore ska inte flagga okänd fil ens i strict
    let mut spec_ign = sample_py_spec();
    spec_ign.rules.unmapped_file_mode = UnmappedFileMode::Ignore;
    let ign = evaluate_architecture(&spec_ign, &files_misc, true).unwrap();
    assert!(!ign.report.findings.iter().any(|f| f.rule == "unmapped_file"));
}

#[test]
fn rust_multicrate_handles_path_attr_pub_use_cfg_test_and_catches_real_cycles() {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "MiniPillar", "languages": ["rust"], "roots": ["crates"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": []
      },
      "zones": [
        { "id": "math",   "name": "Matematik", "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "render", "name": "Rendering", "layer": 1, "allowed_deps": ["math"] },
        { "id": "studio", "name": "Studio",    "layer": 2, "allowed_deps": ["math", "render"] }
      ],
      "blocks": [
        { "id": "engine_math", "zone": "math", "status": "active", "tags": ["pure"],
          "summary": "Vektorer", "paths": ["crates/engine_math/src/**"], "facade": "crates/engine_math/src/lib.rs", "symbols": ["Vec3", "clamp_unit"] },
        { "id": "engine_render", "zone": "render", "status": "active", "tags": ["gpu"],
          "summary": "Vulkan", "paths": ["crates/engine_render/src/**"], "facade": "crates/engine_render/src/lib.rs", "symbols": ["RenderError"] },
        { "id": "engine_studio", "zone": "studio", "status": "active", "tags": ["ui"],
          "summary": "Studio", "paths": ["crates/engine_studio/src/**"], "facade": "crates/engine_studio/src/lib.rs", "symbols": ["StudioSession"] }
      ]
    }"#;
    let spec = ArchSpec::from_json_str(raw).unwrap();

    let files = vec![
        rs_file(
            "crates/engine_math/src/lib.rs",
            "pub mod vec3;\npub use vec3::Vec3;\npub fn clamp_unit(v: f32) -> f32 { v }\n",
        ),
        rs_file(
            "crates/engine_math/src/vec3.rs",
            "pub struct Vec3(pub f32);\npub fn clamped(x: f32) -> Vec3 { Vec3(crate::clamp_unit(x)) }\n#[cfg(test)]\nmod tests {\n    use engine_studio::StudioSession;\n}\n",
        ),
        rs_file(
            "crates/engine_render/src/lib.rs",
            "#[path = \"core/error.rs\"]\npub mod error;\npub use error::RenderError;\n",
        ),
        rs_file(
            "crates/engine_render/src/core/error.rs",
            "use engine_math::Vec3;\npub struct RenderError(pub Vec3);\n",
        ),
        rs_file(
            "crates/engine_studio/src/lib.rs",
            "pub mod history;\npub mod ui;\npub use history::StudioSession;\n",
        ),
        rs_file(
            "crates/engine_studio/src/history.rs",
            "use engine_render::RenderError;\npub struct StudioSession(pub RenderError);\n",
        ),
        rs_file(
            "crates/engine_studio/src/ui.rs",
            "use crate::StudioSession;\nuse engine_math::Vec3;\npub fn draw(_s: &StudioSession, _v: Vec3) {}\n",
        ),
    ];

    let analysis = evaluate_architecture(&spec, &files, true).unwrap();
    assert_eq!(
        analysis.report.red_count, 0,
        "Crate-fasader med #[path], pub use och #[cfg(test)] får aldrig skapa falska fel/cirklar: {:?}",
        analysis.report.findings
    );
    assert!(analysis.cycles.is_empty(), "Falska cirklar: {:?}", analysis.cycles);
    // Verifiera att studio/ui -> studio/history och studio/history -> render/core/error löstes upp via re-export!
    assert!(analysis.file_edges.iter().any(|e| {
        e.from == "crates/engine_studio/src/ui.rs" && e.to == "crates/engine_studio/src/history.rs"
    }));
    assert!(analysis.file_edges.iter().any(|e| {
        e.from == "crates/engine_studio/src/history.rs"
            && e.to == "crates/engine_render/src/core/error.rs"
            && e.via_reexport.iter().any(|v| v == "crates/engine_render/src/lib.rs")
    }));

    // Äkta cirkel via pub use mellan syskonfiler (history -> ui via pub use, ui -> history via use)
    let mut cyclic_files = files;
    cyclic_files[5] = rs_file(
        "crates/engine_studio/src/history.rs",
        "pub use crate::ui::draw;\npub struct StudioSession;\n",
    );
    let cyc = evaluate_architecture(&spec, &cyclic_files, false).unwrap();
    assert!(
        cyc.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "cycle"),
        "Syskon-cirkel via pub use måste fångas: {:?}",
        cyc.report.findings
    );
}

#[test]
fn transitive_reduction_queries_and_determinism_work_as_specified() {
    // Transitiv reduktion på DAG (A->B, B->C, A->C => A->C redundant) + cykel bevaras
    let dag = vec![
        ("a".into(), "b".into()),
        ("b".into(), "c".into()),
        ("a".into(), "c".into()),
    ];
    let tr = transitive_reduction(&dag);
    assert_eq!(tr.reduced_edges, vec![("a".into(), "b".into()), ("b".into(), "c".into())]);
    assert_eq!(tr.redundant_edges, vec![("a".into(), "c".into())]);

    let with_cycle = vec![
        ("x".into(), "y".into()),
        ("y".into(), "x".into()),
        ("y".into(), "z".into()),
    ];
    let tr_cyc = transitive_reduction(&with_cycle);
    assert!(tr_cyc.reduced_edges.contains(&("x".into(), "y".into())));
    assert!(tr_cyc.reduced_edges.contains(&("y".into(), "x".into())));

    // Queries på sample_py_spec
    let spec = sample_py_spec();
    let files = clean_py_files();
    let analysis = evaluate_architecture(&spec, &files, false).unwrap();

    // Determinism vid omvänd filordning
    let mut rev_files = files.clone();
    rev_files.reverse();
    let analysis_rev = evaluate_architecture(&spec, &rev_files, false).unwrap();
    assert_eq!(analysis, analysis_rev, "Analysen måste vara 100 % oberoende av indataordning");

    // overview
    let ov = compute_overview(&analysis, None).unwrap();
    assert_eq!(ov.zones.len(), 4);
    let ov_filtered = compute_overview(&analysis, Some("analysis")).unwrap();
    assert_eq!(ov_filtered.zones.len(), 1);
    assert_eq!(ov_filtered.zones[0].id, "analysis");

    // find (inkl. svenska åäö och symbolträff)
    let found_secret = find_matches(&analysis, "secret", None).unwrap();
    assert_eq!(found_secret.matches[0].block_id.as_deref(), Some("model"));
    assert!(found_secret.matches[0].symbols.iter().any(|s| s == "is_secret_filename"));

    let found_swedish = find_matches(&analysis, "åäö", None).unwrap();
    assert_eq!(found_swedish.matches[0].block_id.as_deref(), Some("model"));

    // focus
    let focus = compute_focus(&analysis, "gates", None).unwrap();
    assert_eq!(focus.block_id, "gates");
    assert!(focus.callers.contains(&"runner".to_string()));
    assert!(focus.dependencies.contains(&"model".to_string()));
    assert!(focus.flows.contains(&"conclude_exp".to_string()));
    assert_eq!(focus.matrix_checks.len(), 1);

    // impact
    let impact = compute_impact(&analysis, "gates", None).unwrap();
    assert_eq!(impact.direct, vec!["runner".to_string()]);
    assert!(impact.indirect.iter().any(|e| e.id == "briefing" && e.depth == 2));
    assert!(impact.flows.contains(&"conclude_exp".to_string()));

    let impact_d1 = compute_impact(&analysis, "gates", Some(1)).unwrap();
    assert_eq!(impact_d1.direct, vec!["runner".to_string()]);
    assert!(impact_d1.indirect.is_empty());

    // path: DENY gates -> storage (forbid_tag_dep + zone_dep) med Allowed via runner!
    let deny = check_path(&analysis, "gates", "storage").unwrap();
    assert!(!deny.allowed);
    assert!(deny.reasons.iter().any(|r| r.rule == "forbid_tag_dep"));
    assert!(
        deny.allowed_via.contains(&"runner".to_string()),
        "Allowed via måste föreslå runner: {:?}",
        deny.allowed_via
    );

    // path: ALLOW runner -> gates
    let allow = check_path(&analysis, "runner", "gates").unwrap();
    assert!(allow.allowed);
    assert!(allow.already_exists);

    // path: DENY model -> runner (cirkel + zonbrott)
    let deny_cyc = check_path(&analysis, "model", "runner").unwrap();
    assert!(!deny_cyc.allowed);
    assert!(deny_cyc.reasons.iter().any(|r| r.rule == "cycle"));
}
