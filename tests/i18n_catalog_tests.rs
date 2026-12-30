use nordarch::agent_format::{
    format_dataflow, format_mission_check, format_remediation_plan, format_split,
    format_task_context, format_whatif, FormatOptions, OutputLang,
};
use nordarch::analyzer::{
    compute_dataflow_report, compute_remediation_plan_lang, compute_task_context,
    evaluate_architecture_full, evaluate_mission_check, simulate_whatif_lang, SplitReport,
    WhatIfOp,
};
use nordarch::local_server::{start_ui_server, UiServerConfig};
use nordarch::schema::{
    tr, ArchSpec, CheckFinding, Lang, MissionSpec, Severity,
};
use nordarch::storage::{load_arch_spec, load_or_scan_project};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn extract_placeholders(raw: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = raw;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            let ph = &after[..close];
            if !ph.is_empty() && ph.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.') {
                out.insert(ph.to_string());
            }
            rest = &after[close + 1..];
        } else {
            break;
        }
    }
    out
}

fn collect_keys_after(text: &str, needles: &[&str]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for needle in needles {
        let mut idx = 0;
        while let Some(pos) = text[idx..].find(needle) {
            let start = idx + pos + needle.len();
            if let Some(end) = text[start..].find('"') {
                let key = &text[start..start + end];
                if !key.is_empty()
                    && !key.contains('{')
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
                {
                    found.insert(key.to_string());
                }
                idx = start + end + 1;
            } else {
                break;
            }
        }
    }
    found
}

fn assert_no_leaked_swedish(label: &str, text: &str) {
    for forbidden in [
        "Lägg till kant",
        "nya cirklar",
        "Flytta '",
        "Klossen har",
        "Klipp cirkel",
        "Rätta fasad",
        "Billigaste klipp",
        "Ta bort otillåtet",
        "Ta bort förbjudet",
        "Placera okopplad",
        "Dela upp lång fil",
    ] {
        assert!(
            !text.contains(forbidden),
            "{label} leaked Swedish phrase '{forbidden}':\n{text}"
        );
    }
}

#[test]
fn locale_files_exist_match_keys_and_have_no_mojibake() {
    let sv_raw = std::fs::read_to_string(repo_root().join("locales/sv.json")).unwrap();
    let en_raw = std::fs::read_to_string(repo_root().join("locales/en.json")).unwrap();
    for bad in ["\u{FFFD}", "\u{00C3}\u{00A4}", "\u{00C3}\u{00B6}", "\u{00C3}\u{00A5}"] {
        assert!(!sv_raw.contains(bad), "mojibake sequence in locales/sv.json");
        assert!(!en_raw.contains(bad), "mojibake sequence in locales/en.json");
    }

    let sv: BTreeMap<String, String> = serde_json::from_str(&sv_raw).unwrap();
    let en: BTreeMap<String, String> = serde_json::from_str(&en_raw).unwrap();
    assert_eq!(sv.keys().collect::<BTreeSet<_>>(), en.keys().collect::<BTreeSet<_>>());
    for (k, sv_val) in &sv {
        assert_eq!(extract_placeholders(sv_val), extract_placeholders(&en[k]), "placeholder mismatch for {k}");
        assert_eq!(tr(Lang::Sv, k, &[]), *sv_val);
        assert_eq!(tr(Lang::En, k, &[]), en[k]);
    }
}

#[test]
fn all_static_i18n_keys_in_ui_and_rust_exist_in_catalog() {
    let en_raw = std::fs::read_to_string(repo_root().join("locales/en.json")).unwrap();
    let en: BTreeMap<String, String> = serde_json::from_str(&en_raw).unwrap();
    let mut missing = BTreeSet::new();

    for entry in std::fs::read_dir(repo_root().join("ui")).unwrap() {
        let path = entry.unwrap().path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "js" && ext != "html" {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let keys = if ext == "html" {
            collect_keys_after(&text, &["data-i18n=\"", "data-i18n-title=\"", "data-i18n-placeholder=\"", "data-i18n-aria-label=\""])
        } else {
            collect_keys_after(&text, &["t(lang, \"", "t(norm, \"", "t(appState.lang, \"", "t(\"en\", \""])
        };
        for k in keys {
            if !en.contains_key(&k) {
                missing.insert(format!("{}: {k}", path.file_name().unwrap().to_string_lossy()));
            }
        }
    }

    for entry in std::fs::read_dir(repo_root().join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let keys = collect_keys_after(
            &text,
            &[
                "tr(lang, \"",
                "tr(tr_lang, \"",
                "tr(Lang::En, \"",
                "tr(Lang::Sv, \"",
            ],
        );
        for k in keys {
            if !en.contains_key(&k) {
                missing.insert(format!("{}: {k}", path.file_name().unwrap().to_string_lossy()));
            }
        }
    }

    assert!(missing.is_empty(), "Missing i18n keys in locales/en.json: {missing:?}");
}

#[test]
fn english_cli_outputs_contain_zero_leaked_swedish_phrases() {
    let root = repo_root();
    let spec: ArchSpec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let snap = load_or_scan_project(&root, &spec, None).unwrap();
    let mut analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false).unwrap();
    let opts = FormatOptions { max_tokens: 600, json: false, lang: OutputLang::En };

    let wf = simulate_whatif_lang(
        &analysis,
        &snap.test_files,
        &WhatIfOp::AddEdge { from: "schema".to_string(), to: "analyzer".to_string() },
        Lang::En,
    ).unwrap();
    assert_no_leaked_swedish("format_whatif", &format_whatif(&wf, &opts));

    analysis.report.findings.push(CheckFinding {
        severity: Severity::Red,
        rule: "facade_bypass".to_string(),
        message: "src/main.rs kringgår fasaden i 'schema': Importera fasaden 'src/schema.rs' i stället för 'src/schema_types.rs'".to_string(),
        path: Some("src/main.rs".to_string()),
        block_id: Some("main".to_string()),
    });
    analysis.cycles.push(vec!["src/a.rs".to_string(), "src/b.rs".to_string(), "src/a.rs".to_string()]);
    let plan = compute_remediation_plan_lang(&analysis, 10, Lang::En);
    assert_no_leaked_swedish("format_remediation_plan", &format_remediation_plan(&plan, &opts));

    let split_rep = SplitReport {
        block_id: "schema".to_string(),
        file_count: 1,
        can_split: false,
        reason: Some(tr(Lang::En, "split.reason_too_few", &[])),
        reason_key: Some("split.reason_too_few".to_string()),
        reason_args: BTreeMap::new(),
        cut_edges: 0,
        total_internal_edges: 0,
        groups: Vec::new(),
    };
    assert_no_leaked_swedish("format_split", &format_split(&split_rep, &opts));

    let df = compute_dataflow_report(&analysis);
    assert_no_leaked_swedish("format_dataflow", &format_dataflow(&df, &opts));

    let mission = MissionSpec {
        schema_version: 1,
        id: "m1".to_string(),
        title: "Test".to_string(),
        allowed_blocks: vec!["schema".to_string()],
        allowed_paths: Vec::new(),
        forbid_breaking_contracts: true,
        forbid_new_red: true,
        forbid_new_edges_out: false,
        base_ref: None,
    };
    let mc = evaluate_mission_check(&mission, &analysis, &["src/main.rs".to_string()], None);
    assert_no_leaked_swedish("format_mission_check", &format_mission_check(&mc, &opts));

    let tc = compute_task_context(&analysis, &snap.test_files, &BTreeMap::new(), "whatif", 3);
    assert_no_leaked_swedish("format_task_context", &format_task_context(&tc, &opts));
}

fn http_req(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let payload = body.unwrap_or("");
    let hdr = if body.is_some() {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            payload.len()
        )
    } else {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
    };
    stream.write_all(hdr.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, resp_body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let code = head.lines().next().unwrap_or("").split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    (code, resp_body.to_string())
}

#[test]
fn v2_api_respects_lang_query_param() {
    let root = repo_root();
    let handle = start_ui_server(UiServerConfig {
        project_root: root.clone(),
        arch_path: root.join("docs/arch.json"),
        cache_path: None,
        layout_read_path: None,
        layout_write_path: None,
        proposals_dir: None,
        user_prefs_path: None,
        arch_write_enabled: false,
        default_base_ref: None,
        port: 0,
    }).unwrap();
    let port = handle.port();

    let body = r#"{"op":"add_edge","from":"schema","to":"analyzer"}"#;
    let (st_en, res_en) = http_req(port, "POST", "/api/whatif?lang=en", Some(body));
    assert_eq!(st_en, 200);
    assert_no_leaked_swedish("/api/whatif?lang=en", &res_en);
    assert!(res_en.contains("Add edge") && res_en.contains("new cycles"));

    let (st_sv, res_sv) = http_req(port, "POST", "/api/whatif?lang=sv", Some(body));
    assert_eq!(st_sv, 200);
    assert!(res_sv.contains("Lägg till kant") && res_sv.contains("nya cirklar"));

    let (st_plan_en, plan_en) = http_req(port, "GET", "/api/plan?lang=en", None);
    assert_eq!(st_plan_en, 200);
    assert_no_leaked_swedish("/api/plan?lang=en", &plan_en);

    // Ensure embedded index HTML contains #nordarch-locales with sv & en objects.
    let (st_idx, html) = http_req(port, "GET", "/", None);
    assert_eq!(st_idx, 200);
    assert!(html.contains(r#"<script id="nordarch-locales" type="application/json">"#));

    handle.shutdown();
}
