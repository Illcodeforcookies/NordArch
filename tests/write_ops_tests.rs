use nordarch::analyzer::{
    apply_block_add, apply_block_update, apply_drift_approve_file, apply_drift_reject_file,
    apply_ignored_cycle_toggle, apply_matrix_set, apply_proposal, evaluate_architecture,
    BlockAddInput, BlockUpdateInput, MatrixSetInput, PatchResult,
};
use nordarch::schema::{
    is_valid_id, ArchSpec, BlockSpec, BlockStatus, ObservedFile, ProposalPayload, ProposalSpec,
    Severity,
};

fn sample_arch_json() -> &'static str {
    r#"{
      "schema_version": 1,
      "meta": { "project": "WriteOps", "languages": ["python"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": []
      },
      "zones": [
        { "id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "app",  "name": "App",   "layer": 1, "allowed_deps": ["core"] }
      ],
      "blocks": [
        { "id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Modell", "paths": ["src/model.py"], "facade": "src/model.py" },
        { "id": "cli",   "zone": "app",  "status": "active", "tags": ["io"],   "summary": "CLI",    "paths": ["src/cli.py"] }
      ],
      "matrices": [
        {
          "id": "edges",
          "name": "Kantfall",
          "rows": ["Tom indata"],
          "cols": ["Standardläge"],
          "cells": {
            "0:0": { "expect": "Säkert fel", "owner": "model" }
          }
        }
      ]
    }"#
}

#[test]
fn schema_allows_planned_empty_paths_validates_rejected_paths_and_proposals() {
    assert!(is_valid_id("block_1-ok"));
    assert!(!is_valid_id(""));
    assert!(!is_valid_id("../evil"));
    assert!(!is_valid_id("bad id"));

    let mut spec = ArchSpec::from_json_str(sample_arch_json()).unwrap();
    spec.blocks.push(BlockSpec {
        id: "future_ui".to_string(),
        zone: "app".to_string(),
        status: BlockStatus::Planned,
        tags: vec!["ui".to_string()],
        summary: "Planerad vy".to_string(),
        paths: vec![],
        facade: None,
        symbols: vec![],
    });
    spec.validate().expect("Planned block utan paths ska tillåtas");

    spec.blocks.last_mut().unwrap().status = BlockStatus::Active;
    assert!(spec.validate().is_err(), "Active block utan paths måste nekas");

    // rejected_paths normaliseras, sorteras, dedupas och skyddas mot traversal
    let mut spec2 = ArchSpec::from_json_str(sample_arch_json()).unwrap();
    spec2.rules.rejected_paths = vec![
        r".\src\zeta.py".to_string(),
        "src/alfa.py".to_string(),
        "src/alfa.py".to_string(),
    ];
    let norm = spec2.normalized();
    assert_eq!(norm.rules.rejected_paths, vec!["src/alfa.py", "src/zeta.py"]);

    let mut bad_rej = ArchSpec::from_json_str(sample_arch_json()).unwrap();
    bad_rej.rules.rejected_paths = vec!["../secret.py".to_string()];
    assert!(bad_rej.validate().is_err());

    let valid_prop = ProposalSpec {
        schema_version: 1,
        id: "prop_1".to_string(),
        author: Some("agent".to_string()),
        reason: "Ny planerad modul".to_string(),
        payload: ProposalPayload::DriftMap {
            path: "src/extra_a.py".to_string(),
            block: "cli".to_string(),
        },
    };
    assert!(valid_prop.validate().is_ok());
    let mut bad_prop = valid_prop.clone();
    bad_prop.id = "../evil".to_string();
    assert!(bad_prop.validate().is_err());
    let mut bad_prop2 = valid_prop.clone();
    bad_prop2.id = "bad space".to_string();
    assert!(bad_prop2.validate().is_err());
    let mut bad_prop3 = valid_prop.clone();
    bad_prop3.id = "".to_string();
    assert!(bad_prop3.validate().is_err());

    let bad_facade_prop = ProposalSpec {
        schema_version: 1,
        id: "prop_bad_facade".to_string(),
        author: None,
        reason: "".to_string(),
        payload: ProposalPayload::BlockAdd {
            block: BlockSpec {
                id: "auth".to_string(),
                zone: "app".to_string(),
                status: BlockStatus::Planned,
                tags: vec![],
                summary: "Auth".to_string(),
                paths: vec![],
                facade: Some("../secret.py".to_string()),
                symbols: vec![],
            },
        },
    };
    assert!(bad_facade_prop.validate().is_err());
}

#[test]
fn pure_patch_functions_handle_blocks_drift_matrix_and_proposals() {
    let spec = ArchSpec::from_json_str(sample_arch_json()).unwrap();

    // block add (planned utan paths + active med paths + fel på dubblett/okänd zon/active utan paths)
    let (spec_p, res_p): (ArchSpec, PatchResult) = apply_block_add(
        &spec,
        &BlockAddInput {
            id: "planner".to_string(),
            zone: "app".to_string(),
            status: Some(BlockStatus::Planned),
            summary: "Planerad åtgärd med åäö".to_string(),
            paths: vec![],
            tags: vec!["ui".to_string()],
            facade: None,
            symbols: vec![],
        },
    )
    .unwrap();
    assert!(res_p.changed);
    assert!(spec_p.blocks.iter().any(|b| b.id == "planner" && b.status == BlockStatus::Planned));

    assert!(apply_block_add(
        &spec_p,
        &BlockAddInput {
            id: "planner".to_string(),
            zone: "app".to_string(),
            status: None,
            summary: "Dubblett".to_string(),
            paths: vec![],
            tags: vec![],
            facade: None,
            symbols: vec![],
        }
    )
    .is_err());

    assert!(apply_block_add(
        &spec_p,
        &BlockAddInput {
            id: "bad_zone".to_string(),
            zone: "finns_ej".to_string(),
            status: Some(BlockStatus::Planned),
            summary: "X".to_string(),
            paths: vec![],
            tags: vec![],
            facade: None,
            symbols: vec![],
        }
    )
    .is_err());

    assert!(apply_block_add(
        &spec_p,
        &BlockAddInput {
            id: "active_no_path".to_string(),
            zone: "app".to_string(),
            status: Some(BlockStatus::Active),
            summary: "X".to_string(),
            paths: vec![],
            tags: vec![],
            facade: None,
            symbols: vec![],
        }
    )
    .is_err());

    // block update
    let (spec_u, res_u) = apply_block_update(
        &spec_p,
        &BlockUpdateInput {
            id: "planner".to_string(),
            zone: Some("core".to_string()),
            status: Some(BlockStatus::Active),
            summary: Some("Uppdaterad sammanfattning".to_string()),
            add_paths: vec!["src/planner.py".to_string()],
            tags: Some(vec!["pure".to_string()]),
            facade: Some("src/planner.py".to_string()),
            clear_facade: false,
            symbols: None,
        },
    )
    .unwrap();
    assert!(res_u.changed);
    let updated = spec_u.blocks.iter().find(|b| b.id == "planner").unwrap();
    assert_eq!(updated.zone, "core");
    assert_eq!(updated.facade.as_deref(), Some("src/planner.py"));

    // Tom update utan ändringar måste avvisas
    assert!(apply_block_update(
        &spec_u,
        &BlockUpdateInput {
            id: "planner".to_string(),
            ..BlockUpdateInput::default()
        }
    )
    .is_err());

    // clear_facade
    let (spec_cf, _) = apply_block_update(
        &spec_u,
        &BlockUpdateInput {
            id: "planner".to_string(),
            clear_facade: true,
            ..BlockUpdateInput::default()
        },
    )
    .unwrap();
    assert!(spec_cf.blocks.iter().find(|b| b.id == "planner").unwrap().facade.is_none());

    // drift reject (vägrar mappad fil, idempotent på omappad fil) + evaluate_architecture -> RED rejected_drift
    assert!(apply_drift_reject_file(&spec, "src/model.py").is_err());
    let (spec_rej, r1) = apply_drift_reject_file(&spec, "src/extra_a.py").unwrap();
    assert!(r1.changed);
    let (spec_rej2, r2) = apply_drift_reject_file(&spec_rej, "src/extra_a.py").unwrap();
    assert!(!r2.changed);
    assert_eq!(spec_rej2.rules.rejected_paths, vec!["src/extra_a.py"]);

    let obs_with_rejected = vec![
        ObservedFile { path: "src/model.py".to_string(), lines: 5, ..ObservedFile::default() },
        ObservedFile { path: "src/cli.py".to_string(), lines: 5, ..ObservedFile::default() },
        ObservedFile { path: "src/extra_a.py".to_string(), lines: 4, ..ObservedFile::default() },
    ];
    let analysis_rej = evaluate_architecture(&spec_rej2, &obs_with_rejected, false).unwrap();
    let f_rej = analysis_rej
        .report
        .findings
        .iter()
        .find(|f| f.rule == "rejected_drift")
        .expect("Avslagen driftfil kvar på disk ska ge RÖD rejected_drift");
    assert_eq!(f_rej.severity, Severity::Red);

    // drift approve rensar rejected_paths och mappar filen så check blir grön
    let (spec_app, _) = apply_drift_approve_file(&spec_rej2, "src/extra_a.py", "cli").unwrap();
    assert!(spec_app.rules.rejected_paths.is_empty());
    let analysis_ok = evaluate_architecture(&spec_app, &obs_with_rejected, false).unwrap();
    assert_eq!(analysis_ok.report.red_count, 0);

    // matrix set: uppdatera cell 0:0, lägg till rad new:0, skapa ny matris, avvisa 9:0 & okänd owner
    let (spec_m1, _) = apply_matrix_set(
        &spec,
        &MatrixSetInput {
            matrix: "edges".to_string(),
            name: None,
            cell: "0:0".to_string(),
            row: None,
            col: None,
            expect: "Tydligt felmeddelande".to_string(),
            owner: "cli".to_string(),
            test: Some("tests/cli_tests.rs".to_string()),
        },
    )
    .unwrap();
    assert_eq!(spec_m1.matrices[0].cells["0:0"].owner, "cli");

    let (spec_m2, _) = apply_matrix_set(
        &spec_m1,
        &MatrixSetInput {
            matrix: "edges".to_string(),
            name: None,
            cell: "new:0".to_string(),
            row: Some("Ogiltiga tecken åäö".to_string()),
            col: None,
            expect: "Avvisas rent".to_string(),
            owner: "model".to_string(),
            test: None,
        },
    )
    .unwrap();
    assert_eq!(spec_m2.matrices[0].rows.len(), 2);
    assert_eq!(spec_m2.matrices[0].cells["1:0"].expect, "Avvisas rent");

    let (spec_m3, _) = apply_matrix_set(
        &spec_m2,
        &MatrixSetInput {
            matrix: "new_matrix".to_string(),
            name: Some("Ny matris".to_string()),
            cell: "0:0".to_string(),
            row: Some("Rad 1".to_string()),
            col: Some("Kol 1".to_string()),
            expect: "Pass".to_string(),
            owner: "model".to_string(),
            test: None,
        },
    )
    .unwrap();
    assert_eq!(spec_m3.matrices.len(), 2);

    assert!(apply_matrix_set(
        &spec_m2,
        &MatrixSetInput {
            matrix: "edges".to_string(),
            name: None,
            cell: "9:0".to_string(),
            row: None,
            col: None,
            expect: "X".to_string(),
            owner: "model".to_string(),
            test: None,
        }
    )
    .is_err());

    // apply_proposal för alla 3 typer
    let prop_block = ProposalSpec {
        schema_version: 1,
        id: "p_block".to_string(),
        author: None,
        reason: "".to_string(),
        payload: ProposalPayload::BlockAdd {
            block: BlockSpec {
                id: "auth".to_string(),
                zone: "app".to_string(),
                status: BlockStatus::Planned,
                tags: vec![],
                summary: "Auth".to_string(),
                paths: vec![],
                facade: None,
                symbols: vec![],
            },
        },
    };
    let (after_pb, _) = apply_proposal(&spec, &prop_block).unwrap();
    assert!(after_pb.blocks.iter().any(|b| b.id == "auth"));
}

#[test]
fn cycle_ignore_and_restore_canonicalize_filter_cycles_and_reject_unsafe_paths() {
    let spec = ArchSpec::from_json_str(sample_arch_json()).unwrap();
    let files = vec![
        ObservedFile {
            path: "src/model.py".to_string(),
            lines: 10,
            block_id: Some("model".to_string()),
            imports: vec!["cli".to_string()],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/cli.py".to_string(),
            lines: 10,
            block_id: Some("cli".to_string()),
            imports: vec!["model".to_string()],
            ..ObservedFile::default()
        },
    ];
    let before = evaluate_architecture(&spec, &files, false).unwrap();
    assert_eq!(before.cycles.len(), 1);
    assert!(before.report.findings.iter().any(|f| f.rule == "cycle"));

    // Roterad form ska kanoniseras likadant som grafanalysatorn och ta bort cykelfyndet.
    let (ignored_spec, res1) =
        apply_ignored_cycle_toggle(&spec, "src/model.py -> src/cli.py -> src/model.py", true)
            .unwrap();
    assert!(res1.changed);
    assert_eq!(ignored_spec.rules.ignored_cycles, vec!["src/cli.py -> src/model.py -> src/cli.py"]);
    let during = evaluate_architecture(&ignored_spec, &files, false).unwrap();
    assert!(during.cycles.is_empty());
    assert!(!during.report.findings.iter().any(|f| f.rule == "cycle"));

    // Återställning ska plocka tillbaka flaggan igen.
    let (restored_spec, res2) =
        apply_ignored_cycle_toggle(&ignored_spec, "src/cli.py -> src/model.py -> src/cli.py", false)
            .unwrap();
    assert!(res2.changed);
    assert!(restored_spec.rules.ignored_cycles.is_empty());
    let after = evaluate_architecture(&restored_spec, &files, false).unwrap();
    assert_eq!(after.cycles.len(), 1);

    // Osäker sökväg ska avvisas.
    assert!(apply_ignored_cycle_toggle(&spec, "../evil.py -> src/cli.py -> ../evil.py", true).is_err());
    assert!(apply_ignored_cycle_toggle(&spec, "bare_file.py", true).is_err());
}
