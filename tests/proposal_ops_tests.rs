mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::analyzer::{apply_block_add, BlockAddInput};
use nordarch::schema::{BlockStatus, ProposalPayload, ProposalSpec};
use nordarch::storage::{
    delete_proposal, load_arch_spec, load_proposal, load_proposals, mutate_arch_atomic,
    write_proposal_atomic,
};
use std::path::PathBuf;
use std::process::Command;

fn nordarch_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

fn setup_repo() -> TempDirGuard {
    let repo = TempDirGuard::new("proposal_ops");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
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
        }"#,
    );
    write_utf8(&root.join("src/model.py"), "x = 1\n");
    write_utf8(&root.join("src/cli.py"), "import model\n");
    write_utf8(&root.join("src/extra_a.py"), "# drift A\n");
    write_utf8(&root.join("src/extra_b.py"), "# drift B\n");
    repo
}

#[test]
fn storage_mutate_atomic_and_proposals_leave_no_lock_or_tmp_files() {
    let repo = setup_repo();
    let root = repo.path();
    let arch_path = root.join("docs/arch.json");
    let props_dir = root.join(".nordarch/proposals");

    // load_proposals får aldrig skapa .nordarch/ när den saknas
    assert!(load_proposals(&props_dir).unwrap().is_empty());
    assert!(!root.join(".nordarch").exists());

    // Fel i mutatorn ska lämna arch.json orörd och ta bort .lock
    let before = std::fs::read_to_string(&arch_path).unwrap();
    let err_res: Result<(), _> = mutate_arch_atomic(&arch_path, |_| Err("Avsiktligt fel".to_string()));
    assert!(err_res.is_err());
    assert_eq!(std::fs::read_to_string(&arch_path).unwrap(), before);
    assert!(!PathBuf::from(format!("{}.lock", arch_path.display())).exists());

    // Lyckad mutation
    let mut res = mutate_arch_atomic(&arch_path, |spec| {
        apply_block_add(
            spec,
            &BlockAddInput {
                id: "new_mod".to_string(),
                zone: "app".to_string(),
                status: Some(BlockStatus::Planned),
                summary: "Ny modul".to_string(),
                paths: vec![],
                tags: vec![],
                facade: None,
                symbols: vec![],
            },
        )
        .map_err(|e| e.to_string())
    })
    .unwrap();
    assert!(res.changed);
    res.changed = false;
    assert!(load_arch_spec(&arch_path).unwrap().blocks.iter().any(|b| b.id == "new_mod"));
    assert!(!PathBuf::from(format!("{}.lock", arch_path.display())).exists());

    // Proposal skrivning, läsning & borttagning rör aldrig arch.json
    let arch_before = snapshot_tree(&root.join("docs"));
    let prop = ProposalSpec {
        schema_version: 1,
        id: "prop_map".to_string(),
        author: Some("test".to_string()),
        reason: "Mappa extra_a".to_string(),
        payload: ProposalPayload::DriftMap {
            path: "src/extra_a.py".to_string(),
            block: "cli".to_string(),
        },
    };
    write_proposal_atomic(&props_dir, &prop).unwrap();
    assert_eq!(arch_before, snapshot_tree(&root.join("docs")));
    let loaded = load_proposals(&props_dir).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(load_proposal(&props_dir, "prop_map").unwrap().id, "prop_map");
    delete_proposal(&props_dir, "prop_map").unwrap();
    assert!(load_proposals(&props_dir).unwrap().is_empty());
}

#[test]
fn cli_write_commands_work_end_to_end_with_json_and_sv_en() {
    let repo = setup_repo();
    let root = repo.path();

    let out_add = Command::new(nordarch_bin())
        .args(["block", "add", "--root"])
        .arg(root)
        .args(["--id", "billing", "--zone", "app", "--summary", "Fakturering åäö", "--lang", "sv"])
        .output()
        .unwrap();
    assert!(out_add.status.success(), "stderr: {}", String::from_utf8_lossy(&out_add.stderr));

    let out_upd = Command::new(nordarch_bin())
        .args(["block", "update", "--root"])
        .arg(root)
        .args(["--id", "billing", "--summary", "Fakturering v2", "--tags", "io,billing", "--json"])
        .output()
        .unwrap();
    assert!(out_upd.status.success(), "stderr: {}", String::from_utf8_lossy(&out_upd.stderr));
    let upd_json: serde_json::Value = serde_json::from_slice(&out_upd.stdout).unwrap();
    assert_eq!(upd_json["target"], "billing");

    let out_mat = Command::new(nordarch_bin())
        .args(["matrix", "set", "edges", "new:0", "--root"])
        .arg(root)
        .args([
            "--row", "Dubbelklick",
            "--expect", "Idempotent skrivning",
            "--owner", "billing",
            "--test", "tests/proposal_ops_tests.rs",
            "--lang", "en",
        ])
        .output()
        .unwrap();
    assert!(out_mat.status.success(), "stderr: {}", String::from_utf8_lossy(&out_mat.stderr));

    let out_rej = Command::new(nordarch_bin())
        .args(["drift", "reject", "src/extra_a.py", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(out_rej.status.success(), "stderr: {}", String::from_utf8_lossy(&out_rej.stderr));

    let out_chk_red = Command::new(nordarch_bin())
        .args(["check", "--root"])
        .arg(root)
        .args(["--no-cache"])
        .output()
        .unwrap();
    assert!(!out_chk_red.status.success(), "Avslagen fil kvar på disk måste ge exit 1");

    let out_app = Command::new(nordarch_bin())
        .args(["drift", "approve", "src/extra_a.py", "--block", "cli", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(out_app.status.success(), "stderr: {}", String::from_utf8_lossy(&out_app.stderr));

    let arch_snap = std::fs::read_to_string(root.join("docs/arch.json")).unwrap();
    let out_p1 = Command::new(nordarch_bin())
        .args(["proposal", "add", "--root"])
        .arg(root)
        .args(["--id", "p_map_b", "--path", "src/extra_b.py", "--block", "cli", "--reason", "Mappa B"])
        .output()
        .unwrap();
    assert!(out_p1.status.success(), "stderr: {}", String::from_utf8_lossy(&out_p1.stderr));
    let out_p2 = Command::new(nordarch_bin())
        .args(["proposal", "add", "--root"])
        .arg(root)
        .args(["--id", "p_drop", "--block-id", "temp_x", "--zone", "app", "--summary", "Skrot"])
        .output()
        .unwrap();
    assert!(out_p2.status.success(), "stderr: {}", String::from_utf8_lossy(&out_p2.stderr));
    assert_eq!(std::fs::read_to_string(root.join("docs/arch.json")).unwrap(), arch_snap);

    let out_pa = Command::new(nordarch_bin())
        .args(["drift", "approve", "--proposal", "p_map_b", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(out_pa.status.success(), "stderr: {}", String::from_utf8_lossy(&out_pa.stderr));
    let out_pr = Command::new(nordarch_bin())
        .args(["drift", "reject", "--proposal", "p_drop", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(out_pr.status.success(), "stderr: {}", String::from_utf8_lossy(&out_pr.stderr));

    let final_spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    assert!(final_spec.blocks.iter().any(|b| b.id == "billing"));
    assert!(final_spec.blocks.iter().find(|b| b.id == "cli").unwrap().paths.contains(&"src/extra_b.py".to_string()));
    assert!(!root.join(".nordarch/proposals/p_map_b.json").exists());
    assert!(!root.join(".nordarch/proposals/p_drop.json").exists());

    let out_bad = Command::new(nordarch_bin())
        .args(["block", "add", "--root"])
        .arg(root)
        .args(["--id", "../bad", "--zone", "app", "--summary", "Nej"])
        .output()
        .unwrap();
    assert!(!out_bad.status.success());

    let out_tok = Command::new(nordarch_bin())
        .args(["block", "update", "--root"])
        .arg(root)
        .args(["--id", "billing", "--summary", "Fakturering v3 med lång text", "--max-tokens", "4"])
        .output()
        .unwrap();
    assert!(out_tok.status.success());
    let tok_text = String::from_utf8_lossy(&out_tok.stdout).trim().to_string();
    assert!(tok_text.ends_with("...") || tok_text == ".", "oväntad trunkering: {tok_text}");
}
