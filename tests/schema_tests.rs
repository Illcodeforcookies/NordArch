use nordarch::schema::{is_safe_rel_path, normalize_rel_path, ArchSpec};
use std::path::PathBuf;

fn repo_arch_json() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join("arch.json");
    std::fs::read_to_string(&path).expect("docs/arch.json måste gå att läsa")
}

#[test]
fn parses_and_validates_repo_arch_json() {
    let raw = repo_arch_json();
    let spec = ArchSpec::from_json_str(&raw).expect("docs/arch.json ska vara giltig");
    assert_eq!(spec.schema_version, 1);
    assert_eq!(spec.meta.project, "NordArch");
    assert_eq!(spec.rules.max_file_lines, 600);
    assert!(!spec.rules.allow_cycles);
    assert!(spec.zones.len() >= 4);
    assert!(spec.blocks.len() >= 9);
}

#[test]
fn parses_northimprove_onepage_example_with_utf8() {
    let raw = r#"{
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
        { "id": "model",  "zone": "foundation", "status": "active", "tags": ["pure", "hub"],
          "summary": "Datakontrakt och kompassregler.", "paths": ["src/northimprove/validation.py", "src/northimprove/*model.py"],
          "facade": "src/northimprove/model.py", "symbols": ["Compass", "ExperimentNode", "MetricRule"] },
        { "id": "gates",  "zone": "analysis",   "status": "active", "tags": ["pure"],
          "summary": "Flodtest, cirkelvakt och facit-grind.", "paths": ["src/northimprove/gates.py"],
          "symbols": ["evaluate_river_test", "check_anti_loop", "decide_outcome"] },
        { "id": "runner", "zone": "sandbox",    "status": "active", "tags": ["io", "git", "shell"],
          "summary": "Sandlådelivscykel och experimentkörning.", "paths": ["src/northimprove/runner*.py"],
          "facade": "src/northimprove/runner.py", "symbols": ["start_experiment_sandbox", "conclude_experiment"] }
      ],
      "flows": [
        { "id": "conclude_exp", "name": "Utvärdera & avsluta sandlåda", "trigger": "northimprove conclude", "budget_ms": 2000,
          "steps": [
            { "block": "runner", "action": "Mät koddiff & kör facit", "budget_ms": 1500 },
            { "block": "gates",  "action": "Flodtest + Cirkelvakt",   "budget_ms": 50 }
          ] }
      ],
      "matrices": [
        { "id": "sandbox_edges", "name": "Sandlåda — kantfall", "rows": ["Krasch mitt i körning", "Fil > 600 rader"],
          "cols": ["Worktree ren", "Osparade ändringar"],
          "cells": { "0:0": { "expect": "Atomisk lagring före cleanup", "owner": "runner", "test": "test_runner.py" } } }
      ]
    }"#;

    let spec = ArchSpec::from_json_str(raw).expect("ONEPAGE_01-exemplet ska parsa och valideras");
    assert_eq!(spec.meta.project, "NorthImprove");
    assert_eq!(spec.flows[0].steps.len(), 2);
    assert_eq!(spec.matrices[0].rows[0], "Krasch mitt i körning");
}

#[test]
fn canonical_roundtrip_is_deterministic_and_preserves_sequences() {
    let raw_a = r#"{
      "schema_version": 1,
      "meta": { "project": "TestÅÄÖ", "languages": ["rust", "python"], "roots": ["ui", "src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": []
      },
      "zones": [
        { "id": "ui", "name": "Gränssnitt", "layer": 2, "allowed_deps": ["core", "base"] },
        { "id": "base", "name": "Bas", "layer": 0, "allowed_deps": [] },
        { "id": "core", "name": "Kärna", "layer": 1, "allowed_deps": ["base"] }
      ],
      "blocks": [
        { "id": "zeta", "zone": "ui", "status": "planned", "tags": ["ui", "b"], "summary": "Z", "paths": ["ui/**"], "symbols": ["z_b", "z_a"] },
        { "id": "alfa", "zone": "base", "status": "active", "tags": ["pure", "a"], "summary": "A", "paths": [".\\src\\alfa.rs", "src/beta.rs"], "symbols": ["s2", "s1"] }
      ],
      "flows": [
        { "id": "f1", "name": "Flöde → ett", "trigger": "run", "budget_ms": 100,
          "steps": [
            { "block": "zeta", "action": "Steg 1 först", "budget_ms": 40 },
            { "block": "alfa", "action": "Steg 2 sedan", "budget_ms": 60 }
          ] }
      ],
      "matrices": [
        { "id": "m1", "name": "Matris — test", "rows": ["Rad B först", "Rad A sedan"], "cols": ["Kol 2", "Kol 1"],
          "cells": {
            "1:0": { "expect": "Förväntning ÅÄÖ", "owner": "alfa" },
            "0:1": { "expect": "Förväntning 2", "owner": "zeta", "test": "t.rs" }
          } }
      ]
    }"#;

    let raw_b = r#"{
      "schema_version": 1,
      "meta": { "project": "TestÅÄÖ", "languages": ["python", "rust"], "roots": ["./src", "ui/"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": []
      },
      "zones": [
        { "id": "base", "name": "Bas", "layer": 0, "allowed_deps": [] },
        { "id": "core", "name": "Kärna", "layer": 1, "allowed_deps": ["base"] },
        { "id": "ui", "name": "Gränssnitt", "layer": 2, "allowed_deps": ["base", "core"] }
      ],
      "blocks": [
        { "id": "alfa", "zone": "base", "status": "active", "tags": ["a", "pure"], "summary": "A", "paths": ["src/beta.rs", "src/alfa.rs"], "symbols": ["s1", "s2"] },
        { "id": "zeta", "zone": "ui", "status": "planned", "tags": ["b", "ui"], "summary": "Z", "paths": ["ui/**"], "symbols": ["z_a", "z_b"] }
      ],
      "flows": [
        { "id": "f1", "name": "Flöde → ett", "trigger": "run", "budget_ms": 100,
          "steps": [
            { "block": "zeta", "action": "Steg 1 först", "budget_ms": 40 },
            { "block": "alfa", "action": "Steg 2 sedan", "budget_ms": 60 }
          ] }
      ],
      "matrices": [
        { "id": "m1", "name": "Matris — test", "rows": ["Rad B först", "Rad A sedan"], "cols": ["Kol 2", "Kol 1"],
          "cells": {
            "0:1": { "expect": "Förväntning 2", "owner": "zeta", "test": "t.rs" },
            "1:0": { "expect": "Förväntning ÅÄÖ", "owner": "alfa" }
          } }
      ]
    }"#;

    let spec_a = ArchSpec::from_json_str(raw_a).unwrap();
    let spec_b = ArchSpec::from_json_str(raw_b).unwrap();
    let json_a = spec_a.to_canonical_json().unwrap();
    let json_b = spec_b.to_canonical_json().unwrap();
    assert_eq!(json_a, json_b, "Kanonisk JSON måste vara byte-identisk");

    let reparsed = ArchSpec::from_json_str(&json_a).unwrap();
    assert_eq!(reparsed.flows[0].steps[0].block, "zeta");
    assert_eq!(reparsed.flows[0].steps[1].block, "alfa");
    assert_eq!(reparsed.matrices[0].rows, vec!["Rad B först", "Rad A sedan"]);
    assert_eq!(reparsed.matrices[0].cols, vec!["Kol 2", "Kol 1"]);
    assert_eq!(reparsed.to_canonical_json().unwrap(), json_a);
}

#[test]
fn rejects_invalid_invariants_and_zone_cycles() {
    let base = repo_arch_json();

    // schema_version != 1
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.schema_version = 2;
    assert!(bad.validate().is_err());

    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.schema_version = 0;
    assert!(bad.validate().is_err());

    // max_file_lines == 0
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.rules.max_file_lines = 0;
    assert!(bad.validate().is_err());

    // tomt projektnamn eller tomma rötter
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.meta.project = "   ".into();
    assert!(bad.validate().is_err());

    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.meta.roots.clear();
    assert!(bad.validate().is_err());

    // duplicerat zon-ID
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.zones.push(bad.zones[0].clone());
    assert!(bad.validate().is_err());

    // duplicerat kloss-ID
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.blocks.push(bad.blocks[0].clone());
    assert!(bad.validate().is_err());

    // okänd zon på kloss
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.blocks[0].zone = "finns_ej".into();
    assert!(bad.validate().is_err());

    // självberoende i zon
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    let self_id = bad.zones[0].id.clone();
    bad.zones[0].allowed_deps.push(self_id);
    assert!(bad.validate().is_err());

    // okänd zon i allowed_deps
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.zones[0].allowed_deps.push("okand_zon".into());
    assert!(bad.validate().is_err());

    // 2-nods zoncykel
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.zones[0].allowed_deps = vec!["analysis".into()];
    assert!(bad.validate().is_err());

    // 3-nods zoncykel (foundation -> interface -> adapters -> foundation)
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.zones[0].allowed_deps = vec!["interface".into()];
    assert!(bad.validate().is_err());

    // ogiltig matrisnyckel / utanför intervall / okänd owner
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    let cell = bad.matrices[0].cells.values().next().unwrap().clone();
    bad.matrices[0].cells.insert("99:0".into(), cell.clone());
    assert!(bad.validate().is_err());

    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.matrices[0].cells.insert("bad_key".into(), cell.clone());
    assert!(bad.validate().is_err());

    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    let first_key = bad.matrices[0].cells.keys().next().unwrap().clone();
    bad.matrices[0].cells.get_mut(&first_key).unwrap().owner = "spokkloss".into();
    assert!(bad.validate().is_err());

    // okänd kloss i flödessteg
    let mut bad = ArchSpec::from_json_str(&base).unwrap();
    bad.flows[0].steps[0].block = "spokkloss".into();
    assert!(bad.validate().is_err());

    // ogiltig JSON
    assert!(ArchSpec::from_json_str("{ trasig json").is_err());
}

#[test]
fn normalizes_relative_paths_deterministically() {
    assert_eq!(normalize_rel_path(r".\src\\schema.rs"), "src/schema.rs");
    assert_eq!(normalize_rel_path("./ui/app.js"), "ui/app.js");
    assert_eq!(normalize_rel_path("/src//sub/"), "src/sub");
    assert_eq!(normalize_rel_path("."), ".");

    assert!(is_safe_rel_path("docs/GUIDE.md"));
    assert!(!is_safe_rel_path(""));
    assert!(!is_safe_rel_path("/etc/passwd"));
    assert!(!is_safe_rel_path(r"\secret.md"));
    assert!(!is_safe_rel_path("../outside.md"));
    assert!(!is_safe_rel_path(r"C:\secret.md"));
}
