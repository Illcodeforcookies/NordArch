use nordarch::agent_format::{format_state, FormatOptions, OutputLang};
use nordarch::analyzer::{
    compute_state_report, evaluate_architecture, StateKindFilter, DEFAULT_STATE_LIMIT,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::scanner_cs::scan_csharp_source;
use nordarch::scanner_py::scan_python_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::scanner_ts::scan_ts_source;
use nordarch::schema::{
    merge_arch_includes, ArchIncludeSpec, ArchSpec, BlockSpec, BlockStatus, MetaSpec,
    ObservedFile, RulesSpec, ScanResult, Severity, StateSignalKind, UnmappedFileMode, ZoneSpec,
};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

fn into_observed(res: ScanResult) -> ObservedFile {
    ObservedFile {
        path: res.path,
        lines: 30,
        block_id: None,
        language: Some(res.language),
        imports: res.imports,
        reexports: res.reexports,
        modules: res.modules,
        symbols: res.symbols,
        contracts: res.contracts,
        refs: res.refs,
        state_signals: res.state_signals,
        ignored_test_items: res.ignored_test_items,
        ..ObservedFile::default()
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("nordarch_state_test_{tag}_{nanos}_{seq}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn sample_spec(forbid_pure_implicit_state: bool) -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        includes: vec![],
        meta: MetaSpec {
            project: "StateDemo".into(),
            languages: vec!["rust".into(), "csharp".into(), "python".into(), "javascript".into()],
            roots: vec!["src".into()],
            exclude_paths: vec![],
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: vec![],
            rejected_paths: vec![],
            allow_duplicate_symbols: vec![],
            allow_duplicate_pairs: vec![],
            allow_unused: vec![],
            ignored_cycles: vec![],
            sql_allowed_tags: vec![],
            forbid_pure_implicit_state,
        },
        zones: vec![
            ZoneSpec {
                id: "core".into(),
                name: "Core".into(),
                layer: 0,
                allowed_deps: vec![],
                display: None,
            },
            ZoneSpec {
                id: "ui".into(),
                name: "UI".into(),
                layer: 1,
                allowed_deps: vec!["core".into()],
                display: None,
            },
        ],
        blocks: vec![
            BlockSpec {
                id: "engine".into(),
                zone: "core".into(),
                status: BlockStatus::Active,
                tags: vec!["pure".into()],
                summary: "Pure engine".into(),
                paths: vec!["src/engine/*".into()],
                facade: None,
                symbols: vec![],
            },
            BlockSpec {
                id: "shell".into(),
                zone: "ui".into(),
                status: BlockStatus::Active,
                tags: vec!["ui".into()],
                summary: "UI shell".into(),
                paths: vec!["src/shell/*".into()],
                facade: None,
                symbols: vec![],
            },
        ],
        flows: vec![],
        matrices: vec![],
        docs: vec![],
        canonical_blocks: vec![],
    }
}

fn http_get(port: u16, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(20))).ok();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).expect("write");
    let mut raw = String::new();
    stream.read_to_string(&mut raw).expect("read");
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
    let code = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    (code, body.to_string())
}

#[test]
fn rust_scanner_detects_state_signals_and_ignores_consts_tests_and_small_structs() {
    let src = r#"
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::AtomicU64;
use std::time::{Instant, SystemTime};
use std::env;

const LIMIT: usize = 10;
static MAX_NAME: &str = "ok";
static mut GLOBAL_COUNTER: u64 = 0;
static SHARED_CACHE: Mutex<Vec<String>> = Mutex::new(Vec::new());
static INIT_ONCE: OnceLock<String> = OnceLock::new();
static SEQ: AtomicU64 = AtomicU64::new(1);

pub struct SmallFlags {
    pub a: bool,
    pub b: bool,
    pub c: bool,
}

pub struct BigFlags {
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub d: bool,
    pub e: bool,
}

pub fn read_env() -> u64 {
    let _ = SystemTime::now();
    let _ = Instant::now();
    let _ = env::var("FOO");
    1
}

#[cfg(test)]
mod tests {
    static mut TEST_ONLY: usize = 0;
    struct TestFlags { a: bool, b: bool, c: bool, d: bool }
    fn helper() {
        let _ = std::time::SystemTime::now();
    }
}
"#;
    let res = scan_rust_source("src/engine/lib.rs", src).expect("rust scan");
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalMutable && s.name == "GLOBAL_COUNTER"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalShared && s.name == "SHARED_CACHE"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalShared && s.name == "INIT_ONCE"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalShared && s.name == "SEQ"));
    assert!(!res.state_signals.iter().any(|s| s.name == "MAX_NAME" || s.name == "LIMIT" || s.name == "TEST_ONLY"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "SystemTime::now"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "Instant::now"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "env::var"));
    let fc = res.state_signals.iter().find(|s| s.kind == StateSignalKind::FlagCluster && s.name == "BigFlags").expect("BigFlags");
    assert_eq!(fc.count, 5);
    assert!(!res.state_signals.iter().any(|s| s.name == "SmallFlags" || s.name == "TestFlags"));
    assert_eq!(res.state_signals.iter().filter(|s| s.name == "SystemTime::now").count(), 1);
}

#[test]
fn csharp_scanner_detects_mutable_shared_env_flags_and_skips_safe_statics() {
    let src = r#"
using System;
using System.Collections.Generic;

namespace Demo {
    public class Service {
        public const int MaxCount = 5;
        private static readonly string Label = "safe";
        private static int _counter = 0;
        public static string Mode { get; set; } = "a";
        public static string ReadOnlyProp { get; } = "b";
        public static string ArrowProp => "c";
        private static readonly Dictionary<string, int> Cache = new();

        public bool A { get; set; }
        public bool B;
        private bool C { get; set; }
        internal bool D { get; set; }

        public static bool operator ==(Service a, Service b) => true;
        public static bool operator !=(Service a, Service b) => false;
        public static Service operator +(Service a, Service b) => a;
        public static bool operator true(Service a) => true;
        public static bool operator false(Service a) => false;
        public static implicit operator string(Service a) => "";
        public bool this[int index] => false;

        public static void Helper() {
            var now = DateTime.Now;
            var r = Random.Shared;
            var e = Environment.GetEnvironmentVariable("X");
        }

        [Fact]
        public void TestOnly() {
            var t = DateTime.UtcNow;
            var rng = new Random();
        }
    }
}
"#;
    let res = scan_csharp_source("src/engine/Service.cs", src).expect("cs scan");
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalMutable && s.name == "_counter"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalMutable && s.name == "Mode"));
    assert!(!res.state_signals.iter().any(|s| s.name == "MaxCount" || s.name == "Label" || s.name == "ReadOnlyProp" || s.name == "ArrowProp" || s.name == "Helper"));
    assert!(!res.state_signals.iter().any(|s| matches!(s.name.as_str(), "operator" | "true" | "false" | "index" | "this")));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalShared && s.name == "Cache"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "DateTime.Now"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "Random.Shared"));
    assert!(res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "Environment.GetEnvironmentVariable"));
    assert!(!res.state_signals.iter().any(|s| s.name == "DateTime.UtcNow" || s.name == "new Random"));
    let fc = res.state_signals.iter().find(|s| s.kind == StateSignalKind::FlagCluster && s.name == "Service").expect("Service flag cluster");
    assert_eq!(fc.count, 4);
}

#[test]
fn python_and_ts_scanners_detect_state_signals_without_local_noise() {
    let py = r#"
import datetime, os, random

CONST_MAP = {"a": 1}
runtime_cache = {}
items_list = []

def mutate():
    global active_mode
    active_mode = 1
    return datetime.now(), os.getenv("KEY"), random.randint(1, 5)

class PanelFlags:
    visible: bool = False
    def __init__(self):
        self.loading = False
        self.dirty = False
        self.saved = True
"#;
    let py_res = scan_python_source("src/engine/app.py", py).expect("py scan");
    assert!(py_res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalMutable && s.name == "active_mode"));
    assert!(py_res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalShared && s.name == "runtime_cache"));
    assert!(py_res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalShared && s.name == "items_list"));
    assert!(!py_res.state_signals.iter().any(|s| s.name == "CONST_MAP"));
    assert!(py_res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "datetime.now"));
    assert!(py_res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "os.getenv"));
    assert!(py_res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "random.randint"));
    let py_fc = py_res.state_signals.iter().find(|s| s.kind == StateSignalKind::FlagCluster && s.name == "PanelFlags").expect("PanelFlags");
    assert_eq!(py_fc.count, 4);

    let ts = r#"
export let seq = 0;
const cache = new Map<string, number>();
const labels = { a: "x", b: "y", c: "z", d: "w" };
const appState = { open: false, loading: false, dirty: true, ready: false };

export class ViewFlags {
    isOpen: boolean = false;
    isBusy: boolean = false;
    hasError: boolean = false;
    canSave: boolean = true;
}

export function run() {
    let localVar = 1;
    globalThis.sharedKey = localVar;
    return Date.now() + Math.random() + Number(process.env.PORT || 0) + new Date().getTime();
}
"#;
    let ts_res = scan_ts_source("src/shell/view.ts", ts).expect("ts scan");
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalMutable && s.name == "seq"));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalMutable && s.name == "globalThis.sharedKey"));
    assert!(!ts_res.state_signals.iter().any(|s| s.name == "localVar"));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::GlobalShared && s.name == "cache"));
    assert!(!ts_res.state_signals.iter().any(|s| s.name == "labels"));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::FlagCluster && s.name == "appState" && s.count == 4));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::FlagCluster && s.name == "ViewFlags" && s.count == 4));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "Date.now"));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "Math.random"));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "process.env"));
    assert!(ts_res.state_signals.iter().any(|s| s.kind == StateSignalKind::EnvClockRandom && s.name == "new Date()"));
}

#[test]
fn pure_state_rule_and_report_filters_and_includes_merge() {
    let pure_src = r#"
static mut BAD: usize = 0;
pub struct Flags { pub a: bool, pub b: bool, pub c: bool, pub d: bool }
pub fn now() { let _ = std::time::SystemTime::now(); }
"#;
    let shell_src = r#"
static mut OK_IN_SHELL: usize = 0;
pub struct UiFlags { pub a: bool, pub b: bool, pub c: bool, pub d: bool }
pub fn env_val() { let _ = std::env::var("HOME"); }
"#;
    let files = vec![
        into_observed(scan_rust_source("src/engine/core.rs", pure_src).unwrap()),
        into_observed(scan_rust_source("src/shell/ui.rs", shell_src).unwrap()),
    ];

    let off = evaluate_architecture(&sample_spec(false), &files, false).unwrap();
    assert_eq!(off.report.red_count, 0);
    assert_eq!(off.report.yellow_count, 0);

    let on = evaluate_architecture(&sample_spec(true), &files, false).unwrap();
    assert!(on.report.findings.iter().any(|f| f.rule == "pure_global_state" && f.severity == Severity::Red && f.block_id.as_deref() == Some("engine")));
    assert!(on.report.findings.iter().any(|f| f.rule == "pure_env_state" && f.severity == Severity::Yellow && f.block_id.as_deref() == Some("engine")));
    assert!(!on.report.findings.iter().any(|f| f.block_id.as_deref() == Some("shell")));
    assert!(!on.report.findings.iter().any(|f| f.message.contains("Flags")));

    let on_strict = evaluate_architecture(&sample_spec(true), &files, true).unwrap();
    assert!(on_strict.report.findings.iter().any(|f| f.rule == "pure_env_state" && f.severity == Severity::Red));

    let def = compute_state_report(&on, None, None, StateKindFilter::Default, false, DEFAULT_STATE_LIMIT).unwrap();
    assert_eq!(def.total_global, 2);
    assert_eq!(def.total_env, 2);
    assert_eq!(def.total_flags, 2);
    assert_eq!(def.total_pure_violations, 2);
    assert_eq!(def.findings.len(), 4);
    assert!(def.findings.iter().all(|f| f.kind != StateSignalKind::FlagCluster));

    let flags_only = compute_state_report(&on, None, None, StateKindFilter::Flags, false, DEFAULT_STATE_LIMIT).unwrap();
    assert_eq!(flags_only.findings.len(), 2);

    let pure_only = compute_state_report(&on, None, Some("core"), StateKindFilter::Global, true, 1).unwrap();
    assert_eq!(pure_only.findings.len(), 1);
    assert_eq!(pure_only.findings[0].name, "BAD");
    assert!(!pure_only.truncated);

    let sv_text = format_state(&def, &FormatOptions { lang: OutputLang::Sv, json: false, max_tokens: 400 });
    assert!(sv_text.contains("TILLSTÅND StateDemo"));
    assert!(sv_text.contains("pure-brott=2"));
    assert!(sv_text.contains("--kind flags"));

    let en_text = format_state(&def, &FormatOptions { lang: OutputLang::En, json: false, max_tokens: 400 });
    assert!(en_text.contains("STATE StateDemo"));
    assert!(en_text.contains("pure-violations=2"));

    let frag = ArchIncludeSpec {
        schema_version: 1,
        forbid_pure_implicit_state: true,
        ..ArchIncludeSpec::default()
    };
    let merged = merge_arch_includes(sample_spec(false), &[frag]).unwrap();
    assert!(merged.rules.forbid_pure_implicit_state);
}

#[test]
fn cli_state_and_http_api_state_work_end_to_end() {
    let dir = temp_dir("e2e");
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::create_dir_all(dir.join("src").join("engine")).unwrap();
    std::fs::create_dir_all(dir.join("src").join("shell")).unwrap();
    let spec = sample_spec(true);
    std::fs::write(dir.join("docs").join("arch.json"), spec.to_canonical_json().unwrap()).unwrap();
    std::fs::write(
        dir.join("src").join("engine").join("core.rs"),
        "static mut LEAK: usize = 0;\npub struct F { pub a: bool, pub b: bool, pub c: bool, pub d: bool }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src").join("shell").join("ui.rs"),
        "pub fn ok() {}\n",
    )
    .unwrap();

    let exe = PathBuf::from(env!("CARGO_BIN_EXE_nordarch"));
    let out_sv = Command::new(&exe)
        .args(["state", "--root", dir.to_str().unwrap(), "--lang", "sv"])
        .output()
        .expect("run nordarch state");
    assert_eq!(out_sv.status.code(), Some(0));
    let txt = String::from_utf8_lossy(&out_sv.stdout);
    assert!(txt.contains("pure-brott=1"), "stdout: {txt}");
    assert!(txt.contains("LEAK"), "stdout: {txt}");

    let out_strict = Command::new(&exe)
        .args(["state", "--root", dir.to_str().unwrap(), "--strict", "--json"])
        .output()
        .expect("run nordarch state --strict");
    assert_eq!(out_strict.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&out_strict.stdout).expect("json");
    assert_eq!(parsed["total_pure_violations"], 1);

    let handle = start_ui_server(UiServerConfig {
        project_root: dir.clone(),
        arch_path: dir.join("docs").join("arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    })
    .expect("start ui server");

    let (code_ok, body_ok) = http_get(handle.port(), "/api/state?kind=default&pure=1&limit=50");
    assert_eq!(code_ok, 200);
    let json_ok: serde_json::Value = serde_json::from_str(&body_ok).expect("api json");
    assert_eq!(json_ok["available"], true);
    assert_eq!(json_ok["report"]["total_pure_violations"], 1);
    assert_eq!(json_ok["report"]["findings"][0]["name"], "LEAK");

    let (code_flags, body_flags) = http_get(handle.port(), "/api/state?kind=flags");
    assert_eq!(code_flags, 200);
    let json_flags: serde_json::Value = serde_json::from_str(&body_flags).expect("flags json");
    assert_eq!(json_flags["report"]["findings"][0]["name"], "F");

    let (code_bad, _) = http_get(handle.port(), "/api/state?kind=bogus");
    assert_eq!(code_bad, 400);

    let (code_lim, _) = http_get(handle.port(), "/api/state?limit=999");
    assert_eq!(code_lim, 400);

    handle.shutdown();
    let _ = std::fs::remove_dir_all(Path::new(&dir));
}
