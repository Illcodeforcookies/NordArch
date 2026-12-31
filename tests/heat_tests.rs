mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{estimate_tokens, format_heat, FormatOptions, OutputLang};
use nordarch::analyzer::{
    compute_heat_report, evaluate_architecture_full, GitCommitTouch, GitFileTouch,
    DEFAULT_MIN_SHARED_COMMITS,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::storage::{load_arch_spec, load_or_scan_project};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn http_get(port: u16, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP header separator");
    let head = String::from_utf8_lossy(&raw[..split]);
    let status: u16 = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let body = String::from_utf8(raw[split + 4..].to_vec()).expect("UTF-8");
    (status, body)
}

fn write_heat_fixture(dir: &TempDirGuard) {
    let r = dir.path();
    write_utf8(
        &r.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": {
    "project": "HeatDemo",
    "languages": ["python"],
    "roots": ["src"]
  },
  "rules": {
    "max_file_lines": 600,
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine"
  },
  "zones": [
    { "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] },
    { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
  ],
  "blocks": [
    {
      "id": "alpha",
      "zone": "core",
      "status": "active",
      "summary": "Alpha logic",
      "paths": ["src/alpha/*.py"]
    },
    {
      "id": "beta",
      "zone": "core",
      "status": "active",
      "summary": "Beta logic",
      "paths": ["src/beta/*.py"]
    },
    {
      "id": "gamma",
      "zone": "app",
      "status": "active",
      "summary": "Gamma app",
      "paths": ["src/gamma/*.py"]
    },
    {
      "id": "delta",
      "zone": "app",
      "status": "active",
      "summary": "Delta app",
      "paths": ["src/delta/*.py"]
    }
  ]
}"#,
    );
    write_utf8(&r.join("src/alpha/mod.py"), "def alpha_fn() -> int:\n    return 1\n");
    write_utf8(&r.join("src/beta/mod.py"), "def beta_fn() -> int:\n    return 2\n");
    write_utf8(
        &r.join("src/gamma/mod.py"),
        "from alpha.mod import alpha_fn\n\ndef gamma_fn() -> int:\n    return alpha_fn()\n",
    );
    write_utf8(&r.join("src/delta/mod.py"), "def delta_fn() -> int:\n    return 4\n");
}

fn run_git(root: &std::path::Path, args: &[&str], env_date: Option<&str>) {
    let mut cmd = Command::new("git");
    cmd.args([
        "-c",
        "gc.auto=0",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.autocrlf=false",
    ]);
    cmd.arg("-C").arg(root).args(args);
    cmd.env("GIT_AUTHOR_NAME", "NordArch Test");
    cmd.env("GIT_AUTHOR_EMAIL", "test@example.invalid");
    cmd.env("GIT_COMMITTER_NAME", "NordArch Test");
    cmd.env("GIT_COMMITTER_EMAIL", "test@example.invalid");
    if let Some(d) = env_date {
        cmd.env("GIT_AUTHOR_DATE", d);
        cmd.env("GIT_COMMITTER_DATE", d);
    }
    let out = cmd.output().expect("git command");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn unix_secs_days_ago(days: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    format!("@{} +0000", now.saturating_sub(days * 86_400))
}

fn touch(path: &str, added: usize, deleted: usize) -> GitFileTouch {
    GitFileTouch {
        path: path.to_string(),
        added,
        deleted,
    }
}

fn build_temp_git_heat_repo(dir: &TempDirGuard) {
    let r = dir.path();
    write_heat_fixture(dir);
    run_git(r, &["init"], None);
    run_git(r, &["config", "core.autocrlf", "false"], None);
    run_git(r, &["add", "."], None);
    run_git(r, &["commit", "-m", "initial"], Some(&unix_secs_days_ago(75)));

    // 50 dagar sedan: gamma ändras i 2 commits (ska bara synas i 90d, inte 30d)
    write_utf8(
        &r.join("src/gamma/mod.py"),
        "from alpha.mod import alpha_fn\n\ndef gamma_fn() -> int:\n    return alpha_fn() + 1\n",
    );
    run_git(r, &["add", "."], None);
    run_git(r, &["commit", "-m", "gamma 50d 1"], Some(&unix_secs_days_ago(52)));

    write_utf8(
        &r.join("src/gamma/mod.py"),
        "from alpha.mod import alpha_fn\n\ndef gamma_fn() -> int:\n    return alpha_fn() + 2\n",
    );
    run_git(r, &["add", "."], None);
    run_git(r, &["commit", "-m", "gamma 50d 2"], Some(&unix_secs_days_ago(48)));

    // Senaste 6 dagarna: alpha + beta ändras alltid ihop (dold koppling utan kodpil)
    for i in 1..=3 {
        write_utf8(
            &r.join("src/alpha/mod.py"),
            &format!("def alpha_fn() -> int:\n    return {i}\n"),
        );
        write_utf8(
            &r.join("src/beta/mod.py"),
            &format!("def beta_fn() -> int:\n    return {i}\n"),
        );
        run_git(r, &["add", "."], None);
        run_git(
            r,
            &["commit", "-m", &format!("pair {i}")],
            Some(&unix_secs_days_ago(7 - i as u64)),
        );
    }
}

#[test]
fn computes_block_heat_and_hidden_couplings_deterministically() {
    let tmp = TempDirGuard::new("heat_pure");
    write_heat_fixture(&tmp);
    let spec = load_arch_spec(&tmp.path().join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(tmp.path(), &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();

    // gamma -> alpha har direkt kodpil; alpha <-> beta saknar kodpil.
    // Masscommit med > 50 filer får räknas i värme men inte skapa dolda kopplingar.
    let mut bulk_files = vec![touch("src/alpha/mod.py", 1, 0), touch("src/delta/mod.py", 1, 0)];
    for i in 0..52 {
        bulk_files.push(touch(&format!("src/delta/bulk_{i}.py"), 1, 0));
    }

    let commits = vec![
        GitCommitTouch {
            hash: "c1".to_string(),
            date: "2026-12-10".to_string(),
            files: vec![touch("src/alpha/mod.py", 5, 1), touch("src/beta/mod.py", 3, 2)],
        },
        GitCommitTouch {
            hash: "c2".to_string(),
            date: "2026-12-12".to_string(),
            files: vec![touch("src/alpha/mod.py", 2, 0), touch("src/beta/mod.py", 4, 1)],
        },
        GitCommitTouch {
            hash: "c3".to_string(),
            date: "2026-12-13".to_string(),
            files: vec![touch("src/alpha/mod.py", 1, 1), touch("src/gamma/mod.py", 2, 1)],
        },
        GitCommitTouch {
            hash: "c4".to_string(),
            date: "2026-12-14".to_string(),
            files: vec![touch("src/alpha/mod.py", 2, 0), touch("src/gamma/mod.py", 2, 0)],
        },
        GitCommitTouch {
            hash: "c5_bulk".to_string(),
            date: "2026-12-15".to_string(),
            files: bulk_files,
        },
        GitCommitTouch {
            hash: "c6_bulk_delta".to_string(),
            date: "2026-12-16".to_string(),
            files: (0..55)
                .map(|i| touch(&format!("src/delta/b_{i}.py"), 1, 0))
                .chain(std::iter::once(touch("src/alpha/mod.py", 1, 0)))
                .collect(),
        },
    ];

    let rep_a =
        compute_heat_report(&analysis, &commits, 30, DEFAULT_MIN_SHARED_COMMITS, None, false)
            .unwrap();
    let mut rev_commits = commits.clone();
    rev_commits.reverse();
    let rep_b =
        compute_heat_report(&analysis, &rev_commits, 30, DEFAULT_MIN_SHARED_COMMITS, None, false)
            .unwrap();
    assert_eq!(rep_a, rep_b, "Rapporten måste vara deterministisk oavsett commit-ordning");

    assert_eq!(rep_a.total_commits, 6);
    assert_eq!(rep_a.skipped_bulk_commits, 2);
    assert_eq!(rep_a.code_coupled_count, 1, "alpha <-> gamma har redan direkt kodpil");
    assert_eq!(rep_a.hidden_couplings.len(), 1, "Endast alpha <-> beta ska vara dold koppling");

    let pair = &rep_a.hidden_couplings[0];
    assert_eq!(pair.block_a, "alpha");
    assert_eq!(pair.block_b, "beta");
    assert_eq!(pair.shared_commits, 2);
    assert_eq!(pair.confidence_pct, 100);
    assert_eq!(pair.jaccard_pct, 50);
    assert_eq!(pair.last_shared_date.as_deref(), Some("2026-12-12"));
    assert_eq!(pair.files_a, vec!["src/alpha/mod.py"]);
    assert_eq!(pair.files_b, vec!["src/beta/mod.py"]);

    let alpha = rep_a.blocks.iter().find(|b| b.block_id == "alpha").unwrap();
    assert_eq!(alpha.commits, 6);
    assert_eq!(alpha.churn_lines, 14);
    assert_eq!(alpha.heat_pct, 100);
    assert_eq!(alpha.heat_level, 3);
    assert_eq!(alpha.hot_files[0].path, "src/alpha/mod.py");

    let core_only = compute_heat_report(
        &analysis,
        &commits,
        30,
        DEFAULT_MIN_SHARED_COMMITS,
        Some("core"),
        false,
    )
    .unwrap();
    assert_eq!(core_only.blocks.len(), 2);
    assert_eq!(core_only.hidden_couplings.len(), 1);
    assert!(compute_heat_report(&analysis, &commits, 30, 2, Some("nope"), false).is_err());
}

#[test]
fn solo_commits_dilute_confidence_and_over_8_blocks_skip_cochange() {
    let tmp = TempDirGuard::new("heat_solo_and_bulk8");
    let r = tmp.path();
    let mut blocks_json = Vec::new();
    for i in 0..9 {
        blocks_json.push(format!(
            r#"{{ "id": "b{i}", "zone": "core", "status": "active", "summary": "B{i}", "paths": ["src/b{i}/*.py"] }}"#
        ));
    }
    write_utf8(
        &r.join("docs/arch.json"),
        &format!(
            r#"{{
  "schema_version": 1,
  "meta": {{ "project": "Bulk8Demo", "languages": ["python"], "roots": ["src"] }},
  "rules": {{ "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" }},
  "zones": [{{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }}],
  "blocks": [{}]
}}"#,
            blocks_json.join(",")
        ),
    );
    for i in 0..9 {
        write_utf8(&r.join(format!("src/b{i}/mod.py")), "def f() -> int:\n    return 1\n");
    }
    let spec = load_arch_spec(&r.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(r, &spec, None).unwrap();
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .unwrap();

    // 18 ensam-commits på b0 och 18 på b1 + bara 2 delade commits -> får INTE ge 100 % eller falsk koppling
    let mut commits = Vec::new();
    for i in 0..18 {
        commits.push(GitCommitTouch {
            hash: format!("s0_{i}"),
            date: "2026-12-10".to_string(),
            files: vec![touch("src/b0/mod.py", 1, 0)],
        });
        commits.push(GitCommitTouch {
            hash: format!("s1_{i}"),
            date: "2026-12-10".to_string(),
            files: vec![touch("src/b1/mod.py", 1, 0)],
        });
    }
    for i in 0..2 {
        commits.push(GitCommitTouch {
            hash: format!("pair_{i}"),
            date: "2026-12-12".to_string(),
            files: vec![touch("src/b0/mod.py", 1, 0), touch("src/b1/mod.py", 1, 0)],
        });
    }
    // Masscommit med 9 distinkta klossar (> 8) -> räknas i skipped_bulk_commits
    commits.push(GitCommitTouch {
        hash: "bulk9".to_string(),
        date: "2026-12-14".to_string(),
        files: (0..9).map(|i| touch(&format!("src/b{i}/mod.py"), 1, 0)).collect(),
    });
    commits.push(GitCommitTouch {
        hash: "bulk9_b".to_string(),
        date: "2026-12-15".to_string(),
        files: (0..9).map(|i| touch(&format!("src/b{i}/mod.py"), 1, 0)).collect(),
    });

    let rep = compute_heat_report(&analysis, &commits, 30, 2, None, false).unwrap();
    assert_eq!(rep.skipped_bulk_commits, 2);
    assert!(rep.hidden_couplings.is_empty(), "Falsk koppling trots 18 ensam-commits: {:?}", rep.hidden_couplings);
}

#[test]
fn git_heat_handles_utf8_filename_in_subdir_root_without_panic() {
    let tmp = TempDirGuard::new("heat_utf8_subdir");
    let repo = tmp.path();
    let sub = repo.join("ab");
    run_git(repo, &["init"], None);
    run_git(repo, &["config", "core.quotepath", "false"], None);
    write_utf8(
        &sub.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": { "project": "Utf8Sub", "languages": ["python"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }],
  "blocks": [{ "id": "core", "zone": "core", "status": "active", "summary": "UTF8", "paths": ["src/*.py"] }]
}"#,
    );
    write_utf8(&repo.join("åä.py"), "x = 1\n");
    write_utf8(&sub.join("src/räkna.py"), "def r() -> int:\n    return 1\n");
    run_git(repo, &["add", "."], None);
    run_git(repo, &["commit", "-m", "utf8 files"], Some(&unix_secs_days_ago(2)));

    let exe = env!("CARGO_BIN_EXE_nordarch");
    let out = Command::new(exe)
        .args(["heat", "--root", sub.to_str().unwrap(), "--days", "30", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["blocks"][0]["block_id"], "core");
    assert_eq!(v["blocks"][0]["hot_files"][0]["path"], "src/räkna.py");
}

#[test]
fn git_heat_distinguishes_30d_vs_90d_and_is_read_only() {
    let tmp = TempDirGuard::new("heat_git_cli");
    build_temp_git_heat_repo(&tmp);
    let snap_before = snapshot_tree(tmp.path());
    let exe = env!("CARGO_BIN_EXE_nordarch");
    let root = tmp.path().to_str().unwrap();

    let out_30 = Command::new(exe)
        .args(["heat", "--root", root, "--days", "30", "--json"])
        .output()
        .unwrap();
    assert!(out_30.status.success(), "{}", String::from_utf8_lossy(&out_30.stderr));
    let v30: serde_json::Value = serde_json::from_slice(&out_30.stdout).unwrap();
    assert_eq!(v30["window_days"], 30);
    assert_eq!(v30["total_commits"], 3);
    let gamma_30 = v30["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["block_id"] == "gamma");
    assert!(gamma_30.is_none(), "50d-commits på gamma får inte synas i 30d");
    assert_eq!(v30["hidden_couplings"].as_array().unwrap().len(), 1);
    assert_eq!(v30["hidden_couplings"][0]["block_a"], "alpha");
    assert_eq!(v30["hidden_couplings"][0]["block_b"], "beta");

    let out_90 = Command::new(exe)
        .args(["heat", "--root", root, "--days", "90", "--json"])
        .output()
        .unwrap();
    assert!(out_90.status.success(), "{}", String::from_utf8_lossy(&out_90.stderr));
    let v90: serde_json::Value = serde_json::from_slice(&out_90.stdout).unwrap();
    assert_eq!(v90["window_days"], 90);
    assert_eq!(v90["total_commits"], 6);
    let gamma_90 = v90["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["block_id"] == "gamma")
        .expect("gamma ska finnas i 90d");
    assert!(gamma_90["commits"].as_u64().unwrap() >= 2);

    let sv_out = Command::new(exe)
        .args(["heat", "--root", root, "--days", "30", "--lang", "sv"])
        .output()
        .unwrap();
    assert!(sv_out.status.success());
    let sv_txt = String::from_utf8_lossy(&sv_out.stdout);
    assert!(sv_txt.contains("ÄNDRINGSHETTA HeatDemo (30d)"));
    assert!(sv_txt.contains("DOLDA GIT-KOPPLINGAR"));
    assert!(sv_txt.contains("alpha <-> beta"));

    let en_out = Command::new(exe)
        .args(["heat", "--root", root, "--days", "30", "--lang", "en"])
        .output()
        .unwrap();
    assert!(en_out.status.success());
    let en_txt = String::from_utf8_lossy(&en_out.stdout);
    assert!(en_txt.contains("CHANGE HEAT HeatDemo (30d)"));
    assert!(en_txt.contains("HIDDEN GIT COUPLINGS"));

    // Hårt tokentak
    let rep: nordarch::analyzer::HeatReport = serde_json::from_slice(&out_30.stdout).unwrap();
    let tight = format_heat(
        &rep,
        &FormatOptions {
            max_tokens: 45,
            json: false,
            lang: OutputLang::En,
        },
    );
    assert!(estimate_tokens(&tight) <= 45, "tight={tight}");

    assert_eq!(snapshot_tree(tmp.path()), snap_before, "--root måste vara helt skrivskyddat");
}

#[test]
fn server_heat_endpoint_handles_git_and_non_git_read_only() {
    let git_tmp = TempDirGuard::new("heat_http_git");
    build_temp_git_heat_repo(&git_tmp);
    let git_before = snapshot_tree(git_tmp.path());

    let handle = start_ui_server(UiServerConfig {
        project_root: git_tmp.path().to_path_buf(),
        arch_path: git_tmp.path().join("docs/arch.json"),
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

    let (s30, b30) = http_get(handle.port(), "/api/heat?days=30");
    assert_eq!(s30, 200);
    let v30: serde_json::Value = serde_json::from_str(&b30).unwrap();
    assert_eq!(v30["available"], true);
    assert_eq!(v30["report"]["window_days"], 30);
    assert_eq!(v30["report"]["hidden_couplings"].as_array().unwrap().len(), 1);

    let (s90, b90) = http_get(handle.port(), "/api/heat?days=90");
    assert_eq!(s90, 200);
    let v90: serde_json::Value = serde_json::from_str(&b90).unwrap();
    assert_eq!(v90["available"], true);
    assert_eq!(v90["report"]["window_days"], 90);
    assert_eq!(v90["report"]["total_commits"], 6);

    let (s_bad0, _) = http_get(handle.port(), "/api/heat?days=0");
    assert_eq!(s_bad0, 400);
    let (s_bad_big, _) = http_get(handle.port(), "/api/heat?days=99999");
    assert_eq!(s_bad_big, 400);

    for asset in ["/heat.js", "/canvas_heat.js", "/locales/sv.json", "/locales/en.json"] {
        let (sa, _) = http_get(handle.port(), asset);
        assert_eq!(sa, 200, "Asset {asset} saknas i servern");
    }

    handle.shutdown();
    assert_eq!(snapshot_tree(git_tmp.path()), git_before);

    // Icke-Git-mapp ska returnera 200 med available: false (använd tom .git-fil för att hindra Git från att klättra uppåt i testträdet)
    let plain_tmp = TempDirGuard::new("heat_http_nogit");
    write_heat_fixture(&plain_tmp);
    write_utf8(&plain_tmp.path().join(".git"), "not a git repo");
    let plain_before = snapshot_tree(plain_tmp.path());
    let plain_srv = start_ui_server(UiServerConfig {
        project_root: plain_tmp.path().to_path_buf(),
        arch_path: plain_tmp.path().join("docs/arch.json"),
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
    let (sn, bn) = http_get(plain_srv.port(), "/api/heat?days=30");
    assert_eq!(sn, 200);
    let vn: serde_json::Value = serde_json::from_str(&bn).unwrap();
    assert_eq!(vn["available"], false);
    assert!(vn["reason"].as_str().is_some_and(|s| !s.is_empty()));
    plain_srv.shutdown();
    assert_eq!(snapshot_tree(plain_tmp.path()), plain_before);
}
