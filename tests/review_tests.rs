mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{estimate_tokens, format_review, FormatOptions, OutputLang};
use nordarch::analyzer::{
    compute_review_report, evaluate_architecture_full, evaluate_architecture_with_docs,
    ContractChangeImpact, ContractChangeKind, ReviewVerdict,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::schema::{
    ArchSpec, BlockSpec, BlockStatus, ContractItem, ContractKind, ContractMember, MetaSpec,
    ObservedFile, ObservedTestFile, RulesSpec, UnmappedFileMode, ZoneSpec,
};
use nordarch::storage::{load_arch_spec, load_or_scan_project};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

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
        .lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, String::from_utf8(raw[split + 4..].to_vec()).expect("UTF-8"))
}

fn run_git(root: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(root).args(args)
        .env("GIT_AUTHOR_NAME", "NordArch Test").env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "NordArch Test").env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output().expect("git");
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

fn py_arch_json(project: &str, max_lines: usize, single_core: bool) -> String {
    let (zones, blocks) = if single_core {
        (
            r#"[{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] }]"#,
            r#"[{ "id": "core", "zone": "core", "status": "active", "summary": "Core", "paths": ["src/*.py"] }]"#,
        )
    } else {
        (
            r#"[{ "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] },
                { "id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"] }]"#,
            r#"[{ "id": "core", "zone": "core", "status": "active", "summary": "Core", "paths": ["src/core/*.py"] },
                { "id": "app", "zone": "app", "status": "active", "summary": "App", "paths": ["src/app/*.py"] }]"#,
        )
    };
    format!(
        r#"{{"schema_version":1,"meta":{{"project":"{project}","languages":["python"],"roots":["src"]}},"rules":{{"max_file_lines":{max_lines},"allow_cycles":false,"unmapped_file_mode":"warn_quarantine"}},"zones":{zones},"blocks":{blocks}}}"#
    )
}

fn srv_cfg(root: &Path, default_base_ref: Option<&str>) -> UiServerConfig {
    UiServerConfig {
        project_root: root.to_path_buf(),
        arch_path: root.join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: default_base_ref.map(str::to_string),
        port: 0,
    }
}

fn base_spec() -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        meta: MetaSpec {
            project: "ReviewDemo".into(),
            languages: vec!["rust".into()],
            roots: vec!["src".into()],
            exclude_paths: vec![],
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: vec![], rejected_paths: vec![], allow_duplicate_symbols: vec![],
            allow_duplicate_pairs: vec![], allow_unused: vec![], ignored_cycles: vec![], sql_allowed_tags: vec![],
            forbid_pure_implicit_state: false,
        },
        includes: vec![],
        zones: vec![
            ZoneSpec { id: "core".into(), name: "Kärna".into(), layer: 0, allowed_deps: vec![], display: None },
            ZoneSpec { id: "app".into(), name: "App".into(), layer: 1, allowed_deps: vec!["core".into()], display: None },
        ],
        blocks: vec![
            BlockSpec { id: "core".into(), zone: "core".into(), status: BlockStatus::Active, tags: vec![], summary: "Core".into(), paths: vec!["src/core/*.rs".into()], facade: None, symbols: vec![] },
            BlockSpec { id: "app".into(), zone: "app".into(), status: BlockStatus::Active, tags: vec![], summary: "App".into(), paths: vec!["src/app/*.rs".into()], facade: None, symbols: vec![] },
        ],
        flows: vec![], matrices: vec![], docs: vec![], canonical_blocks: vec![],
    }
}

fn c_fn(name: &str, sig: &str) -> ContractItem {
    ContractItem { name: name.into(), kind: ContractKind::Function, line: 1, signature: sig.into(), doc: None, members: vec![] }
}
fn c_struct(name: &str, sig: &str, members: Vec<ContractMember>) -> ContractItem {
    ContractItem { name: name.into(), kind: ContractKind::Struct, line: 1, signature: sig.into(), doc: None, members }
}
fn m_field(name: &str, sig: &str) -> ContractMember {
    ContractMember { name: name.into(), kind: ContractKind::Field, line: 2, signature: sig.into(), doc: None }
}
fn obs_file(path: &str, imports: Vec<&str>, contracts: Vec<ContractItem>, refs: Vec<&str>) -> ObservedFile {
    let symbols = contracts.iter().map(|c| c.name.clone()).collect();
    ObservedFile {
        path: path.into(), lines: 20, language: Some("rust".into()),
        imports: imports.into_iter().map(String::from).collect(),
        contracts, symbols,
        refs: refs.into_iter().map(String::from).collect(),
        ..Default::default()
    }
}
fn core_test() -> ObservedTestFile {
    ObservedTestFile {
        path: "tests/core_tests.rs".into(), language: Some("rust".into()), lines: 20,
        imports: vec!["crate::core".into()], refs: vec!["calc".into()], ..Default::default()
    }
}

#[test]
fn clean_diff_gives_ok_and_predictable_json_contract() {
    let spec = base_spec();
    let files = vec![
        obs_file("src/core/mod.rs", vec![], vec![c_fn("calc", "pub fn calc(x: i32) -> i32")], vec![]),
        obs_file("src/app/main.rs", vec!["crate::core::calc"], vec![c_fn("run", "pub fn run()")], vec!["calc"]),
    ];
    let eval = evaluate_architecture_with_docs(&spec, &files, &[], false).unwrap();
    let rep = compute_review_report("HEAD", &eval, &eval, &[core_test()]);

    assert_eq!(rep.verdict, ReviewVerdict::Ok);
    assert_eq!((rep.breaking_contract_count, rep.changed_contract_count, rep.added_contract_count), (0, 0, 0));
    assert_eq!((rep.new_red_count, rep.new_yellow_count, rep.new_violating_edge_count), (0, 0, 0));
    let val: serde_json::Value = serde_json::to_value(&rep).unwrap();
    assert_eq!(val["verdict"], "ok");
    for key in ["contract_changes", "touched_blocks", "affected_tests", "untested_touched_blocks"] {
        assert_eq!(val[key], serde_json::json!([]));
    }
}

#[test]
fn removed_and_changed_called_symbols_are_breaking_with_callers() {
    let spec = base_spec();
    let base_files = vec![
        obs_file("src/core/mod.rs", vec![], vec![
            c_fn("calc", "pub fn calc(x: i32) -> i32"),
            c_fn("format_sum", "pub fn format_sum(x: i32) -> String"),
        ], vec![]),
        obs_file("src/app/main.rs", vec!["crate::core::calc", "crate::core::format_sum"], vec![c_fn("run", "pub fn run()")], vec!["calc", "format_sum"]),
    ];
    let cur_files = vec![
        obs_file("src/core/mod.rs", vec![], vec![c_fn("format_sum", "pub fn format_sum(x: i64, unit: &str) -> String")], vec![]),
        obs_file("src/app/main.rs", vec!["crate::core::format_sum"], vec![c_fn("run", "pub fn run()")], vec!["format_sum"]),
    ];
    let base_eval = evaluate_architecture_with_docs(&spec, &base_files, &[], false).unwrap();
    let cur_eval = evaluate_architecture_with_docs(&spec, &cur_files, &[], false).unwrap();
    let rep = compute_review_report("main", &base_eval, &cur_eval, &[core_test()]);

    assert_eq!(rep.verdict, ReviewVerdict::Block);
    assert_eq!((rep.breaking_contract_count, rep.changed_contract_count), (2, 0));
    let removed = rep.contract_changes.iter().find(|c| c.symbol == "calc").unwrap();
    assert_eq!((removed.change, removed.impact), (ContractChangeKind::Removed, ContractChangeImpact::Breaking));
    assert_eq!(removed.callers, vec!["app"]);
    assert_eq!((removed.base_signature.as_deref(), removed.current_signature.as_deref()), (Some("pub fn calc(x: i32) -> i32"), None));
    assert_eq!(removed.member, None);

    let changed = rep.contract_changes.iter().find(|c| c.symbol == "format_sum").unwrap();
    assert_eq!((changed.change, changed.impact), (ContractChangeKind::SignatureChanged, ContractChangeImpact::Breaking));
    assert_eq!(changed.callers, vec!["app"]);
    assert_eq!(changed.current_signature.as_deref(), Some("pub fn format_sum(x: i64, unit: &str) -> String"));

    let json = serde_json::to_value(&rep).unwrap();
    assert!(json["contract_changes"][0].get("member").is_some_and(serde_json::Value::is_null));
}

#[test]
fn uncalled_internal_signature_change_is_changed_and_warn() {
    let spec = base_spec();
    let base_files = vec![obs_file("src/core/helper.rs", vec![], vec![c_fn("helper_fn", "pub fn helper_fn(a: i32) -> i32")], vec![])];
    let cur_files = vec![obs_file("src/core/helper.rs", vec![], vec![c_fn("helper_fn", "pub fn helper_fn(a: i64) -> i64")], vec![])];
    let rep = compute_review_report(
        "main",
        &evaluate_architecture_with_docs(&spec, &base_files, &[], false).unwrap(),
        &evaluate_architecture_with_docs(&spec, &cur_files, &[], false).unwrap(),
        &[core_test()],
    );
    assert_eq!(rep.verdict, ReviewVerdict::Warn);
    assert_eq!((rep.breaking_contract_count, rep.changed_contract_count), (0, 1));
    assert_eq!(rep.contract_changes[0].impact, ContractChangeImpact::Changed);
    assert!(rep.contract_changes[0].callers.is_empty());
}

#[test]
fn whitespace_only_change_and_intra_block_move_produce_zero_false_alarms() {
    let spec = base_spec();
    let base_files = vec![
        obs_file("src/core/alpha.rs", vec![], vec![c_fn("calc", "pub fn calc(x: i32) -> i32 {")], vec![]),
        obs_file("src/app/main.rs", vec!["crate::core::alpha::calc"], vec![], vec!["calc"]),
    ];
    let cur_files = vec![
        obs_file("src/core/beta.rs", vec![], vec![c_fn("calc", "pub fn   calc(x: i32)\n  -> i32")], vec![]),
        obs_file("src/app/main.rs", vec!["crate::core::beta::calc"], vec![], vec!["calc"]),
    ];
    let rep = compute_review_report(
        "main",
        &evaluate_architecture_with_docs(&spec, &base_files, &[], false).unwrap(),
        &evaluate_architecture_with_docs(&spec, &cur_files, &[], false).unwrap(),
        &[core_test()],
    );
    assert_eq!(rep.verdict, ReviewVerdict::Ok);
    assert!(rep.contract_changes.is_empty());
}

#[test]
fn member_changes_on_facade_are_breaking_and_new_struct_counts_once() {
    let mut spec = base_spec();
    spec.blocks[0].facade = Some("src/core/lib.rs".into());
    let base_files = vec![obs_file("src/core/lib.rs", vec![], vec![
        c_struct("Order", "pub struct Order", vec![
            m_field("id", "pub id: u64"), m_field("total", "pub total: i32"), m_field("note", "pub note: String"),
        ]),
    ], vec![])];
    let cur_files = vec![obs_file("src/core/lib.rs", vec![], vec![
        c_struct("Order", "pub struct Order", vec![m_field("id", "pub id: u64"), m_field("total", "pub total: i64")]),
        c_struct("Invoice", "pub struct Invoice", vec![m_field("number", "pub number: String"), m_field("amount", "pub amount: i64")]),
    ], vec![])];
    let rep = compute_review_report(
        "main",
        &evaluate_architecture_with_docs(&spec, &base_files, &[], false).unwrap(),
        &evaluate_architecture_with_docs(&spec, &cur_files, &[], false).unwrap(),
        &[core_test()],
    );
    assert_eq!(rep.verdict, ReviewVerdict::Block);
    assert_eq!((rep.breaking_contract_count, rep.added_contract_count), (2, 1));
    assert!(rep.contract_changes.iter().any(|c| c.symbol == "Order" && c.member.as_deref() == Some("note") && c.change == ContractChangeKind::MemberRemoved && c.impact == ContractChangeImpact::Breaking));
    assert!(rep.contract_changes.iter().any(|c| c.symbol == "Order" && c.member.as_deref() == Some("total") && c.change == ContractChangeKind::MemberChanged && c.impact == ContractChangeImpact::Breaking));
    assert!(rep.contract_changes.iter().any(|c| c.symbol == "Invoice" && c.member.is_none() && c.change == ContractChangeKind::Added && c.impact == ContractChangeImpact::Added));
}

#[test]
fn new_untested_touched_block_triggers_warn_and_deterministic_sort() {
    let base_s = base_spec();
    let mut cur_s = base_spec();
    cur_s.blocks.push(BlockSpec {
        id: "billing".into(), zone: "app".into(), status: BlockStatus::Active, tags: vec![],
        summary: "Billing".into(), paths: vec!["src/billing/*.rs".into()], facade: None, symbols: vec![],
    });
    let base_files = vec![obs_file("src/core/lib.rs", vec![], vec![c_fn("calc", "pub fn calc()")], vec![])];
    let cur_a = vec![
        obs_file("src/core/lib.rs", vec![], vec![c_fn("calc", "pub fn calc()")], vec![]),
        obs_file("src/billing/mod.rs", vec![], vec![c_fn("zeta", "pub fn zeta()"), c_fn("alpha", "pub fn alpha()")], vec![]),
    ];
    let mut cur_b = cur_a.clone();
    cur_b.reverse();
    cur_b[0].contracts.reverse();

    let base_eval = evaluate_architecture_with_docs(&base_s, &base_files, &[], false).unwrap();
    let rep_a = compute_review_report("HEAD~1", &base_eval, &evaluate_architecture_with_docs(&cur_s, &cur_a, &[], false).unwrap(), &[core_test()]);
    let rep_b = compute_review_report("HEAD~1", &base_eval, &evaluate_architecture_with_docs(&cur_s, &cur_b, &[], false).unwrap(), &[core_test()]);
    assert_eq!(rep_a, rep_b);
    assert_eq!(rep_a.verdict, ReviewVerdict::Warn);
    assert_eq!(rep_a.untested_touched_blocks, vec!["billing"]);
    assert_eq!(rep_a.touched_blocks, vec!["billing"]);
    assert_eq!(rep_a.added_contract_count, 2);
    assert_eq!(rep_a.contract_changes[0].symbol, "alpha");
    assert_eq!(rep_a.contract_changes[1].symbol, "zeta");
}

#[test]
fn new_red_finding_blocks_and_cli_strict_exits_one_read_only() {
    let tmp = TempDirGuard::new("review_cli_red");
    let r = tmp.path();
    write_utf8(&r.join("docs/arch.json"), &py_arch_json("ReviewCli", 5, false));
    write_utf8(&r.join("src/core/mod.py"), "def calc(x: int) -> int:\n    return x\n");
    write_utf8(&r.join("src/app/main.py"), "from core.mod import calc\n\ndef run() -> int:\n    return calc(1)\n");
    run_git(r, &["init"]);
    run_git(r, &["config", "core.autocrlf", "false"]);
    run_git(r, &["add", "."]);
    run_git(r, &["commit", "-m", "base"]);

    write_utf8(&r.join("src/core/mod.py"), "def calc(x: int) -> int:\n    a = x + 1\n    b = a + 2\n    c = b + 3\n    d = c + 4\n    return d\n");
    let snap_before = snapshot_tree(r);
    let exe = env!("CARGO_BIN_EXE_nordarch");
    let root = r.to_str().unwrap();

    let out_json = Command::new(exe).args(["review", "--root", root, "--base", "HEAD", "--json"]).output().unwrap();
    assert_eq!(out_json.status.code(), Some(0), "stderr={}", String::from_utf8_lossy(&out_json.stderr));
    let val: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!((val["verdict"].as_str(), val["new_red_count"].as_u64()), (Some("block"), Some(1)));

    let out_sv = Command::new(exe).args(["review", "--root", root, "--base", "HEAD", "--strict", "--lang", "sv"]).output().unwrap();
    assert_eq!(out_sv.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out_sv.stdout).contains("GRANSKNING"));

    let out_en = Command::new(exe).args(["review", "--root", root, "--base", "HEAD", "--lang", "en"]).output().unwrap();
    assert_eq!(out_en.status.code(), Some(0));
    let en_txt = String::from_utf8_lossy(&out_en.stdout);
    assert!(en_txt.contains("REVIEW") && en_txt.contains("BLOCK"));

    let rep: nordarch::analyzer::ReviewReport = serde_json::from_slice(&out_json.stdout).unwrap();
    let tight = format_review(&rep, &FormatOptions { max_tokens: 35, json: false, lang: OutputLang::En });
    assert!(estimate_tokens(&tight) <= 35, "tight={tight}");
    assert_eq!(snapshot_tree(r), snap_before);
}

#[test]
fn server_review_endpoint_handles_git_nogit_bad_ref_and_preview_mode() {
    let git_tmp = TempDirGuard::new("review_http_git");
    let r = git_tmp.path();
    write_utf8(&r.join("docs/arch.json"), &py_arch_json("SrvReview", 600, false));
    write_utf8(&r.join("src/core/mod.py"), "def greet(name: str) -> str:\n    return name\n");
    write_utf8(&r.join("src/app/main.py"), "from core.mod import greet\n\ndef run() -> str:\n    return greet('ok')\n");
    write_utf8(&r.join("tests/test_core.py"), "from core.mod import greet\n\ndef test_greet():\n    assert greet('a') == 'a'\n");
    run_git(r, &["init"]);
    run_git(r, &["config", "core.autocrlf", "false"]);
    run_git(r, &["add", "."]);
    run_git(r, &["commit", "-m", "initial"]);

    write_utf8(&r.join("src/core/mod.py"), "def greet(name: str, loud: bool) -> str:\n    return name\n");
    let before = snapshot_tree(r);
    let srv = start_ui_server(srv_cfg(r, Some("HEAD"))).unwrap();

    let (s_ok, b_ok) = http_get(srv.port(), "/api/review?base=HEAD");
    assert_eq!(s_ok, 200);
    let v: serde_json::Value = serde_json::from_str(&b_ok).unwrap();
    assert_eq!(v["available"], true);
    assert_eq!(v["report"]["verdict"], "block");
    assert_eq!(v["report"]["breaking_contract_count"], 1);
    assert_eq!(v["report"]["contract_changes"][0]["callers"], serde_json::json!(["app"]));
    assert_eq!(v["report"]["affected_tests"][0]["block_id"], "core");

    let (s_bad, b_bad) = http_get(srv.port(), "/api/review?base=no_such_branch_xyz");
    assert_eq!(s_bad, 200);
    let vb: serde_json::Value = serde_json::from_str(&b_bad).unwrap();
    assert_eq!((vb["available"].as_bool(), vb["reason_code"].as_str()), (Some(false), Some("git_error")));

    let (s_inj, b_inj) = http_get(srv.port(), "/api/review?base=--upload-pack=evil");
    assert_eq!(s_inj, 200);
    let vi: serde_json::Value = serde_json::from_str(&b_inj).unwrap();
    assert_eq!((vi["available"].as_bool(), vi["reason_code"].as_str()), (Some(false), Some("git_error")));
    srv.shutdown();
    assert_eq!(snapshot_tree(r), before);

    let nogit_tmp = TempDirGuard::new("review_http_nogit");
    write_utf8(&nogit_tmp.path().join("docs/arch.json"), &py_arch_json("NoGit", 600, true));
    write_utf8(&nogit_tmp.path().join("src/a.py"), "def a() -> int:\n    return 1\n");
    write_utf8(&nogit_tmp.path().join(".git"), "not a git repo");
    let nogit_srv = start_ui_server(srv_cfg(nogit_tmp.path(), None)).unwrap();
    let (sn, bn) = http_get(nogit_srv.port(), "/api/review");
    assert_eq!(sn, 200);
    let vn: serde_json::Value = serde_json::from_str(&bn).unwrap();
    assert_eq!((vn["available"].as_bool(), vn["reason_code"].as_str()), (Some(false), Some("no_git_repo")));
    nogit_srv.shutdown();

    let prev_tmp = TempDirGuard::new("review_http_preview");
    write_utf8(&prev_tmp.path().join("src/main.py"), "def main() -> int:\n    return 0\n");
    let prev_srv = start_ui_server(srv_cfg(prev_tmp.path(), None)).unwrap();
    let (sp, bp) = http_get(prev_srv.port(), "/api/review");
    assert_eq!(sp, 200);
    let vp: serde_json::Value = serde_json::from_str(&bp).unwrap();
    assert_eq!((vp["available"].as_bool(), vp["reason_code"].as_str()), (Some(false), Some("preview_mode")));
    prev_srv.shutdown();
}

#[test]
fn review_self_smoke_with_full_eval() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(root, &spec, None).unwrap();
    let analysis = evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false).unwrap();
    let rep = compute_review_report("HEAD", &analysis, &analysis, &snap.test_files);
    assert_eq!(rep.verdict, ReviewVerdict::Ok);
}

#[test]
fn member_added_on_existing_type_is_reported() {
    let mut spec = base_spec();
    spec.blocks[0].facade = Some("src/core/mod.rs".into());
    let base_item = c_struct("Order", "pub struct Order", vec![m_field("id", "pub id: u64")]);
    let cur_item = c_struct(
        "Order",
        "pub struct Order",
        vec![m_field("id", "pub id: u64"), m_field("tax", "pub tax: f64")],
    );
    let base_eval = evaluate_architecture_full(
        &spec,
        &[obs_file("src/core/mod.rs", vec![], vec![base_item], vec![])],
        &[],
        &[],
        false,
    )
    .unwrap();
    let cur_eval = evaluate_architecture_full(
        &spec,
        &[obs_file("src/core/mod.rs", vec![], vec![cur_item], vec![])],
        &[],
        &[],
        false,
    )
    .unwrap();
    let rep = compute_review_report("main", &base_eval, &cur_eval, &[]);
    assert_eq!(rep.added_contract_count, 1);
    assert_eq!(rep.contract_changes.len(), 1);
    let ch = &rep.contract_changes[0];
    assert_eq!(ch.change, ContractChangeKind::MemberAdded);
    assert_eq!(ch.impact, ContractChangeImpact::Added);
    assert_eq!(ch.member.as_deref(), Some("tax"));
    assert_eq!(ch.base_signature, None);
    assert_eq!(ch.current_signature.as_deref(), Some("pub tax: f64"));
}

#[test]
fn match_contracts_prefers_same_file_over_cross_file_and_handles_utf8() {
    let spec = base_spec();
    let b_a = c_fn("beräkna_år", "pub fn beräkna_år(x: i32) -> i32");
    let b_b = c_fn("beräkna_år", "pub fn beräkna_år(s: &str) -> usize");
    let c_a = c_fn("beräkna_år", "pub fn beräkna_år(x: i64) -> i64");
    let c_c = c_fn("beräkna_år", "pub fn beräkna_år(flag: bool) -> bool");
    let base_eval = evaluate_architecture_full(
        &spec,
        &[
            obs_file("src/core/a.rs", vec![], vec![b_a], vec![]),
            obs_file("src/core/b.rs", vec![], vec![b_b], vec![]),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let cur_eval = evaluate_architecture_full(
        &spec,
        &[
            obs_file("src/core/a.rs", vec![], vec![c_a], vec![]),
            obs_file("src/core/c.rs", vec![], vec![c_c], vec![]),
        ],
        &[],
        &[],
        false,
    )
    .unwrap();
    let rep = compute_review_report("main", &base_eval, &cur_eval, &[]);
    assert!(
        rep.contract_changes.iter().any(|c| c.path == "src/core/a.rs"
            && c.change == ContractChangeKind::SignatureChanged
            && c.base_signature.as_deref() == Some("pub fn beräkna_år(x: i32) -> i32")
            && c.current_signature.as_deref() == Some("pub fn beräkna_år(x: i64) -> i64")),
        "core/a.rs ska paras mot sig själv: {:?}",
        rep.contract_changes
    );
    let sv_out = format_review(&rep, &FormatOptions { max_tokens: 40, json: false, lang: OutputLang::Sv });
    assert!(estimate_tokens(&sv_out) <= 40, "sv_out={sv_out}");
    assert!(sv_out.is_char_boundary(sv_out.len()));
}
