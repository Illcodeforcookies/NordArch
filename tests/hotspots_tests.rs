mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{estimate_tokens, format_hotspots, FormatOptions, OutputLang};
use nordarch::analyzer::{
    compute_hotspots_report, evaluate_architecture_full, BlockHeatEntry, HeatReport,
    HotspotScoringMode, RiskLevel, DEFAULT_HOTSPOTS_LIMIT,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::schema::{
    ArchSpec, BlockSpec, BlockStatus, CheckFinding, MetaSpec, ObservedFile, ObservedTestFile,
    RulesSpec, Severity, UnmappedFileMode, ZoneSpec,
};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn http_get(port: u16, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).unwrap();
    s.flush().unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").expect("HTTP sep");
    let status = String::from_utf8_lossy(&raw[..split])
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (status, String::from_utf8(raw[split + 4..].to_vec()).expect("UTF-8"))
}

fn run_git(root: &Path, args: &[&str], env_date: Option<&str>) {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root).args(args);
    cmd.env("GIT_AUTHOR_NAME", "NordArch Test");
    cmd.env("GIT_AUTHOR_EMAIL", "test@example.invalid");
    cmd.env("GIT_COMMITTER_NAME", "NordArch Test");
    cmd.env("GIT_COMMITTER_EMAIL", "test@example.invalid");
    if let Some(d) = env_date {
        cmd.env("GIT_AUTHOR_DATE", d);
        cmd.env("GIT_COMMITTER_DATE", d);
    }
    let out = cmd.output().expect("git");
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

fn unix_secs_days_ago(days: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    format!("@{} +0000", now.saturating_sub(days * 86_400))
}

fn srv_cfg(root: &Path) -> UiServerConfig {
    UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path: root.join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    }
}

fn mk_block(id: &str, zone: &str, status: BlockStatus, paths: &[&str]) -> BlockSpec {
    BlockSpec {
        id: id.into(),
        zone: zone.into(),
        status,
        tags: vec![],
        summary: format!("Block {id}"),
        paths: paths.iter().map(|s| s.to_string()).collect(),
        facade: None,
        symbols: vec![],
    }
}

fn mk_spec(max_file_lines: usize, zones: Vec<ZoneSpec>, blocks: Vec<BlockSpec>) -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        meta: MetaSpec {
            project: "HotspotDemo".into(),
            languages: vec!["rust".into()],
            roots: vec!["src".into()],
            exclude_paths: vec![],
        },
        rules: RulesSpec {
            max_file_lines,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: vec![],
            rejected_paths: vec![],
            allow_duplicate_symbols: vec![],
            allow_duplicate_pairs: vec![],
            allow_unused: vec![],
            ignored_cycles: vec![],
            sql_allowed_tags: vec![],
            forbid_pure_implicit_state: false,
        },
        includes: vec![],
        zones,
        blocks,
        flows: vec![],
        matrices: vec![],
        docs: vec![],
        canonical_blocks: vec![],
    }
}

fn obs(path: &str, lines: usize, imports: &[&str]) -> ObservedFile {
    ObservedFile {
        path: path.into(),
        lines,
        language: Some("rust".into()),
        imports: imports.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

fn mk_test(path: &str, import: &str) -> ObservedTestFile {
    ObservedTestFile {
        path: path.into(),
        language: Some("rust".into()),
        lines: 20,
        imports: vec![import.into()],
        ..Default::default()
    }
}

fn mk_heat(analyzed_commits: usize, entries: Vec<(&str, &str, usize, usize, u8)>) -> HeatReport {
    HeatReport {
        project: "HotspotDemo".into(),
        window_days: 30,
        min_shared_commits: 2,
        zone_filter: None,
        total_commits: analyzed_commits,
        commit_limit: 2000,
        commit_limit_reached: false,
        analyzed_commits,
        cochange_commits: 0,
        skipped_bulk_commits: 0,
        max_block_commits: entries.iter().map(|e| e.2).max().unwrap_or(0),
        hot_block_count: entries.iter().filter(|e| e.4 >= 34).count(),
        code_coupled_count: 0,
        blocks: entries
            .into_iter()
            .map(|(bid, zid, commits, churn, pct)| BlockHeatEntry {
                block_id: bid.into(),
                zone_id: zid.into(),
                commits,
                file_touches: commits,
                lines_added: churn,
                lines_deleted: 0,
                churn_lines: churn,
                heat_pct: pct,
                heat_level: if pct >= 70 { 3 } else if pct >= 34 { 2 } else if commits > 0 { 1 } else { 0 },
                last_commit_date: Some("2026-12-20".into()),
                hot_files: vec![],
            })
            .collect(),
        hidden_couplings: vec![],
    }
}

#[test]
fn combined_formula_scores_reasons_and_limits_are_exact() {
    let spec = mk_spec(
        100,
        vec![
            ZoneSpec { id: "core".into(), name: "Kärna".into(), layer: 0, allowed_deps: vec![], display: None },
            ZoneSpec { id: "app".into(), name: "App".into(), layer: 1, allowed_deps: vec!["core".into()], display: None },
        ],
        vec![
            mk_block("core", "core", BlockStatus::Active, &["src/core/*.rs"]),
            mk_block("mid", "app", BlockStatus::Active, &["src/mid/*.rs"]),
            mk_block("top", "app", BlockStatus::Active, &["src/top/*.rs"]),
            mk_block("planned", "core", BlockStatus::Planned, &["src/planned/*.rs"]),
            mk_block("empty", "core", BlockStatus::Active, &["src/empty/*.rs"]),
        ],
    );
    // top -> mid -> core (blast_blocks: core=2, mid=1, top=0)
    let files = vec![
        obs("src/core/lib.rs", 95, &[]),   // near_limit (95/100 >= 90%) -> yellow finding (+5)
        obs("src/mid/lib.rs", 50, &["crate::core::lib"]),
        obs("src/top/lib.rs", 100, &["crate::mid::lib"]), // near_limit (100/100 >= 90%) -> yellow finding (+5)
    ];
    let tests = vec![
        mk_test("tests/mid_1.rs", "crate::mid::lib"),
        mk_test("tests/top_1.rs", "crate::top::lib"),
        mk_test("tests/top_2.rs", "crate::top::lib"),
        mk_test("tests/top_3.rs", "crate::top::lib"),
    ];
    let analysis = evaluate_architecture_full(&spec, &files, &[], &[], false).unwrap();
    let heat = mk_heat(10, vec![("core", "core", 10, 80, 100), ("mid", "app", 3, 20, 30)]);

    let rep = compute_hotspots_report(&analysis, &tests, Some(&heat), 30, None, 2).unwrap();
    assert_eq!(rep.scoring_mode, HotspotScoringMode::Combined);
    assert!(rep.git_available);
    assert_eq!(rep.analyzed_commits, 10);
    assert_eq!(rep.total_scored_blocks, 3, "planned och 0-filsklossar ska exkluderas");
    assert_eq!(rep.limit, 2);
    assert_eq!(rep.blocks.len(), 2);
    assert_eq!((rep.high_risk_count, rep.medium_risk_count), (1, 1), "räknas före trunkering");

    // core: h=100, i=100 (2/2), s=min(100, 95+15)=100, t=100 (0 tests), bonus=5 (yellow)
    // risk = ((100*35 + 100*25 + 100*20 + 100*20 + 50)/100 + 5).min(100) = 100
    let core = &rep.blocks[0];
    assert_eq!(core.block_id, "core");
    assert_eq!(
        (core.risk_score, core.risk_level, core.heat_score, core.impact_score, core.size_score, core.test_gap_score, core.finding_bonus),
        (100, RiskLevel::High, 100, 100, 100, 100, 5)
    );
    assert_eq!((core.commits, core.churn_lines, core.blast_blocks, core.file_count, core.total_lines, core.near_limit_files, core.test_file_count, core.red_findings, core.yellow_findings), (10, 80, 2, 1, 95, 1, 0, 0, 1));
    assert_eq!(core.reasons, vec!["high_heat", "wide_blast_radius", "large_block", "near_line_limit", "no_tests", "has_findings"]);

    // mid: h=30, i=50 (1/2), s=50 (50/100), t=40 (1 test), bonus=0
    // risk = (30*35 + 50*25 + 50*20 + 40*20 + 50)/100 = (1050+1250+1000+800+50)/100 = 41
    // commits=3 och 1 test -> weak_test_coverage
    let mid = &rep.blocks[1];
    assert_eq!(mid.block_id, "mid");
    assert_eq!(
        (mid.risk_score, mid.risk_level, mid.heat_score, mid.impact_score, mid.size_score, mid.test_gap_score, mid.finding_bonus),
        (41, RiskLevel::Medium, 30, 50, 50, 40, 0)
    );
    assert_eq!(mid.reasons, vec!["weak_test_coverage"]);

    // Kontrollera att top (om vi hämtar limit=5) har låg risk & 0 testgap:
    let all = compute_hotspots_report(&analysis, &tests, Some(&heat), 30, None, DEFAULT_HOTSPOTS_LIMIT).unwrap();
    let top = &all.blocks[2];
    assert_eq!(top.block_id, "top");
    assert_eq!((top.test_gap_score, top.size_score, top.finding_bonus, top.risk_score, top.risk_level), (0, 100, 5, 25, RiskLevel::Low));
    assert!(compute_hotspots_report(&analysis, &tests, Some(&heat), 30, Some("missing_zone"), 5).is_err());
}

#[test]
fn structural_fallback_without_git_and_with_zero_commits() {
    let spec = mk_spec(
        100,
        vec![
            ZoneSpec { id: "core".into(), name: "Kärna".into(), layer: 0, allowed_deps: vec![], display: None },
            ZoneSpec { id: "app".into(), name: "App".into(), layer: 1, allowed_deps: vec!["core".into()], display: None },
        ],
        vec![
            mk_block("core", "core", BlockStatus::Active, &["src/core/*.rs"]),
            mk_block("app", "app", BlockStatus::Active, &["src/app/*.rs"]),
        ],
    );
    let files = vec![
        obs("src/core/lib.rs", 80, &[]),
        obs("src/app/lib.rs", 40, &["crate::core::lib"]),
    ];
    let tests = vec![mk_test("tests/core_1.rs", "crate::core::lib"), mk_test("tests/core_2.rs", "crate::core::lib")];
    let analysis = evaluate_architecture_full(&spec, &files, &[], &[], false).unwrap();

    // No git (None)
    let no_git = compute_hotspots_report(&analysis, &tests, None, 30, None, 5).unwrap();
    assert!(!no_git.git_available);
    assert_eq!(no_git.analyzed_commits, 0);
    assert_eq!(no_git.scoring_mode, HotspotScoringMode::Structural);
    // core: i=100 (1/1), s=100 (80/80), t=15 (2 tests), bonus=0
    // structural = (100*40 + 100*30 + 15*30 + 50)/100 = 7500/100 = 75 (High)
    let core = no_git.blocks.iter().find(|b| b.block_id == "core").unwrap();
    assert_eq!((core.risk_score, core.risk_level, core.test_gap_score), (75, RiskLevel::High, 15));
    // app: i=0 (0/1), s=50 (40/80), t=100 (0 tests), bonus=0
    // structural = (0*40 + 50*30 + 100*30 + 50)/100 = 4550/100 = 45 (Medium)
    let app = no_git.blocks.iter().find(|b| b.block_id == "app").unwrap();
    assert_eq!((app.risk_score, app.risk_level, app.test_gap_score), (45, RiskLevel::Medium, 100));

    // Git exists but 0 commits
    let empty_heat = mk_heat(0, vec![]);
    let zero_c = compute_hotspots_report(&analysis, &tests, Some(&empty_heat), 30, None, 5).unwrap();
    assert!(zero_c.git_available);
    assert_eq!(zero_c.analyzed_commits, 0);
    assert_eq!(zero_c.scoring_mode, HotspotScoringMode::Structural);
    assert_eq!(zero_c.blocks, no_git.blocks);
}

#[test]
fn test_gap_near_limit_and_finding_bonuses_behave_accurately() {
    let spec = mk_spec(
        100,
        vec![ZoneSpec { id: "core".into(), name: "Kärna".into(), layer: 0, allowed_deps: vec![], display: None }],
        vec![
            mk_block("untested", "core", BlockStatus::Active, &["src/untested/*.rs"]),
            mk_block("tested", "core", BlockStatus::Active, &["src/tested/*.rs"]),
            mk_block("red_blk", "core", BlockStatus::Active, &["src/red_blk/*.rs"]),
        ],
    );
    let files = vec![
        obs("src/untested/lib.rs", 50, &[]),
        obs("src/tested/lib.rs", 50, &[]),
        obs("src/red_blk/lib.rs", 120, &[]), // over limit -> red (+10) & near_limit (+15)
    ];
    let tests = vec![
        mk_test("tests/t1.rs", "crate::tested::lib"),
        mk_test("tests/t2.rs", "crate::tested::lib"),
        mk_test("tests/t3.rs", "crate::tested::lib"),
    ];
    let mut analysis = evaluate_architecture_full(&spec, &files, &[], &[], false).unwrap();
    // Lägg även ett gult fynd på untested för att pröva +5 bonus
    analysis.report.findings.push(CheckFinding {
        severity: Severity::Yellow,
        rule: "custom_warn".into(),
        message: "Gul varning".into(),
        path: Some("src/untested/lib.rs".into()),
        block_id: Some("untested".into()),
    });

    let rep = compute_hotspots_report(&analysis, &tests, None, 30, None, 5).unwrap();
    let untested = rep.blocks.iter().find(|b| b.block_id == "untested").unwrap();
    let tested = rep.blocks.iter().find(|b| b.block_id == "tested").unwrap();
    let red_blk = rep.blocks.iter().find(|b| b.block_id == "red_blk").unwrap();

    assert_eq!((untested.test_gap_score, untested.finding_bonus), (100, 5));
    assert_eq!((tested.test_gap_score, tested.finding_bonus), (0, 0));
    assert!(untested.risk_score > tested.risk_score);
    assert_eq!((red_blk.size_score, red_blk.near_limit_files, red_blk.red_findings, red_blk.finding_bonus), (100, 1, 1, 10));
    // Structural red_blk: i=0, s=100, t=100, bonus=10 => (0+3000+3000+50)/100 + 10 = 70
    assert_eq!(red_blk.risk_score, 70);
}

#[test]
fn deterministic_tie_break_and_input_order_invariance() {
    let spec = mk_spec(
        600,
        vec![ZoneSpec { id: "core".into(), name: "Kärna".into(), layer: 0, allowed_deps: vec![], display: None }],
        vec![
            mk_block("zeta", "core", BlockStatus::Active, &["src/zeta/*.rs"]),
            mk_block("alpha", "core", BlockStatus::Active, &["src/alpha/*.rs"]),
        ],
    );
    let files_a = vec![obs("src/zeta/lib.rs", 50, &[]), obs("src/alpha/lib.rs", 50, &[])];
    let mut files_b = files_a.clone();
    files_b.reverse();
    let a = evaluate_architecture_full(&spec, &files_a, &[], &[], false).unwrap();
    let b = evaluate_architecture_full(&spec, &files_b, &[], &[], false).unwrap();
    let ra = compute_hotspots_report(&a, &[], None, 30, None, 5).unwrap();
    let rb = compute_hotspots_report(&b, &[], None, 30, None, 5).unwrap();
    assert_eq!(ra, rb);
    assert_eq!(ra.blocks.iter().map(|x| x.block_id.as_str()).collect::<Vec<_>>(), vec!["alpha", "zeta"]);
}

fn write_py_hotspot_fixture(r: &Path, max_lines: usize) {
    write_utf8(
        &r.join("docs/arch.json"),
        &format!(
            r#"{{
  "schema_version": 1,
  "meta": {{ "project": "RadarÅÄÖ", "languages": ["python"], "roots": ["src"] }},
  "rules": {{ "max_file_lines": {max_lines}, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" }},
  "zones": [
    {{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }},
    {{ "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }}
  ],
  "blocks": [
    {{ "id": "core", "zone": "core", "status": "active", "summary": "Kärnlogik", "paths": ["src/core/*.py"] }},
    {{ "id": "app", "zone": "app", "status": "active", "summary": "App", "paths": ["src/app/*.py"] }}
  ]
}}"#
        ),
    );
    write_utf8(&r.join("src/core/mod.py"), "def calc(x: int) -> int:\n    return x\n");
    write_utf8(&r.join("src/app/main.py"), "from core.mod import calc\n\ndef run() -> int:\n    return calc(1)\n");
}

fn build_git_hotspot_repo(r: &Path) {
    write_py_hotspot_fixture(r, 3); // core/mod.py är 2 rader, app/main.py är 4 rader -> rött fynd i app, exit ska ändå vara 0!
    run_git(r, &["init"], None);
    run_git(r, &["config", "core.autocrlf", "false"], None);
    run_git(r, &["add", "."], None);
    run_git(r, &["commit", "-m", "init"], Some(&unix_secs_days_ago(60)));
    for i in 1..=3 {
        write_utf8(&r.join("src/core/mod.py"), &format!("def calc(x: int) -> int:\n    return x + {i}\n"));
        run_git(r, &["add", "."], None);
        run_git(r, &["commit", "-m", &format!("core {i}")], Some(&unix_secs_days_ago(5 - i)));
    }
}

#[test]
fn cli_hotspots_combined_nogit_zone_limit_lang_and_max_tokens() {
    let git_tmp = TempDirGuard::new("hotspots_cli_git");
    build_git_hotspot_repo(git_tmp.path());
    let before = snapshot_tree(git_tmp.path());
    let exe = env!("CARGO_BIN_EXE_nordarch");
    let root = git_tmp.path().to_str().unwrap();

    let out_json = Command::new(exe)
        .args(["hotspots", "--root", root, "--days", "30", "--limit", "1", "--json"])
        .output()
        .unwrap();
    assert_eq!(out_json.status.code(), Some(0), "exit alltid 0 trots röda fynd: {}", String::from_utf8_lossy(&out_json.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!((v["scoring_mode"].as_str(), v["git_available"].as_bool(), v["total_scored_blocks"].as_u64()), (Some("combined"), Some(true), Some(2)));
    assert_eq!(v["blocks"].as_array().unwrap().len(), 1);

    let out_90 = Command::new(exe).args(["hotspots", "--root", root, "--days", "90", "--zone", "core", "--json"]).output().unwrap();
    assert_eq!(out_90.status.code(), Some(0));
    let v90: serde_json::Value = serde_json::from_slice(&out_90.stdout).unwrap();
    assert_eq!((v90["window_days"].as_u64(), v90["zone_filter"].as_str()), (Some(90), Some("core")));
    assert_eq!(v90["blocks"].as_array().unwrap().len(), 1);
    assert!(v90["analyzed_commits"].as_u64().unwrap() >= 4);

    assert_ne!(Command::new(exe).args(["hotspots", "--root", root, "--zone", "saknas"]).output().unwrap().status.code(), Some(0));
    assert_ne!(Command::new(exe).args(["hotspots", "--root", root, "--limit", "0"]).output().unwrap().status.code(), Some(0));
    assert_ne!(Command::new(exe).args(["hotspots", "--root", root, "--days", "0"]).output().unwrap().status.code(), Some(0));

    let out_sv = Command::new(exe).args(["hotspots", "--root", root, "--lang", "sv"]).output().unwrap();
    assert_eq!(out_sv.status.code(), Some(0));
    let sv_txt = String::from_utf8(out_sv.stdout).expect("UTF-8");
    assert!(sv_txt.contains("RISKRADAR RadarÅÄÖ") && sv_txt.contains("kombinerad") && sv_txt.contains("saknar tester"), "sv={sv_txt}");

    let out_en = Command::new(exe).args(["hotspots", "--root", root, "--lang", "en"]).output().unwrap();
    assert_eq!(out_en.status.code(), Some(0));
    let en_txt = String::from_utf8(out_en.stdout).expect("UTF-8");
    assert!(en_txt.contains("HOTSPOTS RadarÅÄÖ") && en_txt.contains("combined") && en_txt.contains("no tests"), "en={en_txt}");

    let rep: nordarch::analyzer::HotspotsReport = serde_json::from_slice(&out_90.stdout).unwrap();
    let tight = format_hotspots(&rep, &FormatOptions { max_tokens: 28, json: false, lang: OutputLang::Sv });
    assert!(estimate_tokens(&tight) <= 28, "tight={tight}");
    assert!(tight.is_char_boundary(tight.len()));
    assert_eq!(snapshot_tree(git_tmp.path()), before);

    // Non-git fallback
    let plain = TempDirGuard::new("hotspots_cli_nogit");
    write_py_hotspot_fixture(plain.path(), 600);
    write_utf8(&plain.path().join(".git"), "not a git repo");
    let plain_before = snapshot_tree(plain.path());
    let out_ng = Command::new(exe)
        .args(["hotspots", "--root", plain.path().to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(out_ng.status.code(), Some(0));
    let vng: serde_json::Value = serde_json::from_slice(&out_ng.stdout).unwrap();
    assert_eq!((vng["git_available"].as_bool(), vng["scoring_mode"].as_str()), (Some(false), Some("structural")));
    assert_eq!(snapshot_tree(plain.path()), plain_before);
}

#[test]
fn server_hotspots_endpoint_git_nogit_preview_and_validation() {
    let git_tmp = TempDirGuard::new("hotspots_http_git");
    build_git_hotspot_repo(git_tmp.path());
    let git_before = snapshot_tree(git_tmp.path());
    let srv = start_ui_server(srv_cfg(git_tmp.path())).unwrap();

    let (s_ok, b_ok) = http_get(srv.port(), "/api/hotspots?days=30&limit=1");
    assert_eq!(s_ok, 200);
    let v: serde_json::Value = serde_json::from_str(&b_ok).unwrap();
    assert_eq!(v["available"], true);
    assert_eq!(v["report"]["scoring_mode"], "combined");
    assert_eq!(v["report"]["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(v["report"]["total_scored_blocks"], 2);

    let (s_z, b_z) = http_get(srv.port(), "/api/hotspots?days=90&zone=core&limit=5");
    assert_eq!(s_z, 200);
    let vz: serde_json::Value = serde_json::from_str(&b_z).unwrap();
    assert_eq!(vz["report"]["zone_filter"], "core");

    for bad in [
        "/api/hotspots?days=0",
        "/api/hotspots?days=99999",
        "/api/hotspots?days=abc",
        "/api/hotspots?limit=0",
        "/api/hotspots?limit=501",
        "/api/hotspots?limit=xyz",
        "/api/hotspots?zone=nope",
    ] {
        let (st, _) = http_get(srv.port(), bad);
        assert_eq!(st, 400, "förväntade 400 för {bad}");
    }
    srv.shutdown();
    assert_eq!(snapshot_tree(git_tmp.path()), git_before);

    // Non-git
    let plain = TempDirGuard::new("hotspots_http_nogit");
    write_py_hotspot_fixture(plain.path(), 600);
    write_utf8(&plain.path().join(".git"), "not a git repo");
    let plain_before = snapshot_tree(plain.path());
    let plain_srv = start_ui_server(srv_cfg(plain.path())).unwrap();
    let (sp, bp) = http_get(plain_srv.port(), "/api/hotspots");
    assert_eq!(sp, 200);
    let vp: serde_json::Value = serde_json::from_str(&bp).unwrap();
    assert_eq!((vp["available"].as_bool(), vp["report"]["scoring_mode"].as_str(), vp["report"]["git_available"].as_bool()), (Some(true), Some("structural"), Some(false)));
    plain_srv.shutdown();
    assert_eq!(snapshot_tree(plain.path()), plain_before);

    // Preview mode (no docs/arch.json)
    let prev = TempDirGuard::new("hotspots_http_preview");
    write_utf8(&prev.path().join("src/main.py"), "def main() -> int:\n    return 0\n");
    write_utf8(&prev.path().join(".git"), "not a git repo");
    let prev_before = snapshot_tree(prev.path());
    let prev_srv = start_ui_server(srv_cfg(prev.path())).unwrap();
    let (sv, bv) = http_get(prev_srv.port(), "/api/hotspots");
    assert_eq!(sv, 200);
    let vv: serde_json::Value = serde_json::from_str(&bv).unwrap();
    assert_eq!((vv["available"].as_bool(), vv["report"]["scoring_mode"].as_str(), vv["report"]["git_available"].as_bool()), (Some(true), Some("structural"), Some(false)));
    prev_srv.shutdown();
    assert_eq!(snapshot_tree(prev.path()), prev_before);
}

#[test]
fn zone_filter_preserves_scores_and_ignores_planned_heat_denominator() {
    let spec = ArchSpec::from_json_str(
        r#"{
          "schema_version": 1,
          "meta": { "project": "ZoneInv", "languages": ["rust"], "roots": ["src"] },
          "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
          "zones": [
            { "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] },
            { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "core", "zone": "core", "status": "active", "summary": "Core", "paths": ["src/core.rs"] },
            { "id": "app", "zone": "app", "status": "active", "summary": "App", "paths": ["src/app.rs"] },
            { "id": "ghost", "zone": "core", "status": "planned", "summary": "Planned", "paths": ["src/ghost.rs"] }
          ]
        }"#,
    )
    .unwrap();
    let files = vec![
        obs("src/core.rs", 400, &[]),
        obs("src/app.rs", 100, &["core"]),
    ];
    let analysis = evaluate_architecture_full(&spec, &files, &[], &[], false).unwrap();
    let heat = mk_heat(
        30,
        vec![
            ("ghost", "core", 20, 300, 100),
            ("app", "app", 5, 60, 25),
        ],
    );

    let full = compute_hotspots_report(&analysis, &[], Some(&heat), 30, None, 10).unwrap();
    let app_only = compute_hotspots_report(&analysis, &[], Some(&heat), 30, Some("app"), 10).unwrap();
    let app_full = full.blocks.iter().find(|b| b.block_id == "app").unwrap();
    let app_filtered = app_only.blocks.iter().find(|b| b.block_id == "app").unwrap();
    // ghost (Planned) ska exkluderas från heat-nämnaren så app får 100% heat (5/5), inte 25% (5/20).
    assert_eq!(app_full.heat_score, 100);
    assert_eq!(app_filtered, app_full);
}
