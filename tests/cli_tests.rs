mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use std::process::Command;

fn nordarch_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

#[test]
fn cli_supports_all_six_commands_read_only_root_and_incremental_cache() {
    let repo = TempDirGuard::new("cli_six_cmds");
    let root = repo.path();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "MiniCli", "languages": ["python"], "roots": ["src/mini"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": [
              { "from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren kärna." }
            ]
          },
          "zones": [
            { "id": "foundation", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "analysis",   "name": "Analys", "layer": 1, "allowed_deps": ["foundation"] },
            { "id": "runtime",    "name": "Körning", "layer": 2, "allowed_deps": ["foundation", "analysis"] }
          ],
          "blocks": [
            { "id": "model", "zone": "foundation", "status": "active", "tags": ["pure"],
              "summary": "Kärnmodell", "paths": ["src/mini/model.py"], "symbols": ["Item"] },
            { "id": "gates", "zone": "analysis", "status": "active", "tags": ["pure"],
              "summary": "Grindar", "paths": ["src/mini/gates.py"], "symbols": ["check_item"] },
            { "id": "store", "zone": "runtime", "status": "active", "tags": ["io"],
              "summary": "Lagring", "paths": ["src/mini/store.py"], "symbols": ["save_item"] },
            { "id": "runner", "zone": "runtime", "status": "active", "tags": ["io"],
              "summary": "Körare", "paths": ["src/mini/runner.py"], "symbols": ["run_all"] }
          ]
        }"#,
    );
    write_utf8(&root.join("src/mini/model.py"), "class Item:\n    pass\n");
    write_utf8(
        &root.join("src/mini/gates.py"),
        "from mini.model import Item\ndef check_item(x: Item) -> bool:\n    return True\n",
    );
    write_utf8(
        &root.join("src/mini/store.py"),
        "from mini.model import Item\ndef save_item(x: Item) -> None:\n    pass\n",
    );
    write_utf8(
        &root.join("src/mini/runner.py"),
        "from mini.gates import check_item\nfrom mini.store import save_item\ndef run_all() -> None:\n    pass\n",
    );

    let before = snapshot_tree(root);
    let cache_dir = TempDirGuard::new("cli_ext_cache");
    let cache_file = cache_dir.path().join("observed.json");

    // 1. check --strict (med extern --root: får ALDRIG skriva i målmappen!)
    let out_check = Command::new(nordarch_bin())
        .args(["check", "--strict", "--root"])
        .arg(root)
        .args(["--cache"])
        .arg(&cache_file)
        .output()
        .unwrap();
    assert!(
        out_check.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out_check.stdout),
        String::from_utf8_lossy(&out_check.stderr)
    );
    assert!(String::from_utf8_lossy(&out_check.stdout).starts_with("OK "));
    assert!(cache_file.is_file(), "Extern cache-fil ska ha skapats");
    assert_eq!(
        before,
        snapshot_tree(root),
        "Målmappen under --root får aldrig få skapade eller ändrade filer!"
    );

    // 2. overview, find, focus, impact, path
    for (args, expected) in [
        (vec!["overview"], "L0 foundation"),
        (vec!["find", "check_item"], "MATCH \"check_item\""),
        (vec!["focus", "gates"], "FOCUS gates"),
        (vec!["impact", "gates"], "IMPACT gates"),
        (vec!["path", "gates", "store"], "DENY gates -> store"),
    ] {
        let out = Command::new(nordarch_bin())
            .args(&args)
            .arg("--root")
            .arg(root)
            .arg("--cache")
            .arg(&cache_file)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "Kommando {:?} misslyckades: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            stdout.contains(expected),
            "Kommando {:?} saknade '{}': {}",
            args,
            expected,
            stdout
        );
    }

    // 3. --json på check
    let out_json = Command::new(nordarch_bin())
        .args(["check", "--json", "--root"])
        .arg(root)
        .arg("--no-cache")
        .output()
        .unwrap();
    assert!(out_json.status.success());
    let _: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();

    // 4. Inkrementell cache-uppdatering: injicera sidovärldsbrott i gates.py -> måste upptäckas direkt!
    write_utf8(
        &root.join("src/mini/gates.py"),
        "from mini.model import Item\nfrom mini.store import save_item\ndef check_item(x: Item) -> bool:\n    save_item(x)\n    return True\n",
    );
    let out_fail = Command::new(nordarch_bin())
        .args(["check", "--root"])
        .arg(root)
        .arg("--cache")
        .arg(&cache_file)
        .output()
        .unwrap();
    assert_eq!(out_fail.status.code(), Some(1));
    let fail_stdout = String::from_utf8_lossy(&out_fail.stdout);
    assert!(fail_stdout.contains("forbid_tag_dep"), "Fick: {fail_stdout}");

    // 5. Okänt mål och fel argumentantal ger exitkod 2 (även utan --root/arch.json vid tidig arity-kontroll)
    let out_bad = Command::new(nordarch_bin())
        .args(["focus", "finns_ej", "--root"])
        .arg(root)
        .arg("--no-cache")
        .output()
        .unwrap();
    assert_eq!(out_bad.status.code(), Some(2));

    let out_arity = Command::new(nordarch_bin())
        .args(["path", "bara_ett_arg"])
        .output()
        .unwrap();
    assert_eq!(out_arity.status.code(), Some(2));
}

#[test]
fn cli_ui_flags_validation_and_help() {
    let help = Command::new(nordarch_bin()).arg("--help").output().unwrap();
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("nordarch ui"));
    assert!(help_text.contains("--layout"));

    let bad_port = Command::new(nordarch_bin())
        .args(["ui", "--port", "abc"])
        .output()
        .unwrap();
    assert_eq!(bad_port.status.code(), Some(2));

    let extra_arg = Command::new(nordarch_bin())
        .args(["ui", "extra"])
        .output()
        .unwrap();
    assert_eq!(extra_arg.status.code(), Some(2));
}
