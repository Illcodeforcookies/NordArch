use nordarch::agent_format::{
    estimate_tokens, format_check, format_find, format_focus, format_impact, format_overview,
    format_path, FormatOptions,
};
use nordarch::analyzer::{
    FindMatch, FindReport, FocusFile, FocusReport, ImpactEntry, ImpactReport, OverviewBlock,
    OverviewReport, OverviewZone, PathDecision, PathReason,
};
use nordarch::schema::{BlockStatus, CheckFinding, CheckReport, Severity};

#[test]
fn formats_all_six_commands_compactly_and_as_valid_json() {
    let check_ok = CheckReport {
        project: "NorthImprove".into(),
        strict: false,
        file_count: 23,
        block_count: 18,
        red_count: 0,
        yellow_count: 1,
        findings: vec![CheckFinding {
            severity: Severity::Yellow,
            rule: "file_lines_warn".into(),
            message: "558/600 rader".into(),
            path: Some("src/northimprove/runner.py".into()),
            block_id: Some("runner".into()),
        }],
    };
    let opts = FormatOptions::default();
    let check_txt = format_check(&check_ok, &opts);
    assert!(check_txt.starts_with("OK 23 files"), "Fick: {check_txt}");
    assert!(check_txt.contains("1 yellow"), "Fick: {check_txt}");
    assert!(estimate_tokens(&check_txt) <= opts.max_tokens);

    let json_opts = FormatOptions {
        max_tokens: 220,
        json: true,
        ..FormatOptions::default()
    };
    let check_json = format_check(&check_ok, &json_opts);
    let parsed: serde_json::Value = serde_json::from_str(&check_json).expect("giltig JSON");
    assert_eq!(parsed["file_count"], 23);

    let ov = OverviewReport {
        project: "NorthImprove".into(),
        file_count: 23,
        block_count: 2,
        red_count: 0,
        yellow_count: 0,
        unmapped_files: vec!["src/orphan.py".into()],
        zones: vec![OverviewZone {
            id: "foundation".into(),
            name: "Grundplatta".into(),
            layer: 0,
            display: Some("bus".into()),
            allowed_deps: vec![],
            blocks: vec![OverviewBlock {
                id: "model".into(),
                status: BlockStatus::Active,
                tags: vec!["pure".into()],
                file_count: 3,
                total_lines: 420,
                red_count: 0,
                yellow_count: 0,
                summary: "Datakontrakt.".into(),
            }],
        }],
    };
    let ov_txt = format_overview(&ov, &opts);
    assert!(ov_txt.contains("L0 foundation"), "Fick: {ov_txt}");
    assert!(ov_txt.contains("DRIFT"), "Fick: {ov_txt}");
    let _: serde_json::Value = serde_json::from_str(&format_overview(&ov, &json_opts)).unwrap();

    let find = FindReport {
        query: "secret".into(),
        zone_filter: None,
        matches: vec![FindMatch {
            block_id: Some("model".into()),
            zone_id: Some("foundation".into()),
            summary: Some("Validering".into()),
            files: vec!["src/northimprove/validation.py".into()],
            symbols: vec!["is_secret_filename".into(), "find_secret_content_hits".into()],
            score: 100,
        }],
        doc_matches: vec![],
        canonical_matches: vec![],
    };
    let find_txt = format_find(&find, &opts);
    assert!(find_txt.contains("MATCH \"secret\""), "Fick: {find_txt}");
    assert!(find_txt.contains("is_secret_filename"), "Fick: {find_txt}");
    let _: serde_json::Value = serde_json::from_str(&format_find(&find, &json_opts)).unwrap();

    let empty_find = FindReport {
        query: "saknas_helt".into(),
        zone_filter: None,
        matches: vec![],
        doc_matches: vec![],
        canonical_matches: vec![],
    };
    assert!(format_find(&empty_find, &opts).contains("NO MATCH"));

    let focus = FocusReport {
        target: "gates".into(),
        target_file: None,
        depth: 1,
        block_id: "gates".into(),
        zone_id: "analysis".into(),
        layer: 1,
        status: BlockStatus::Active,
        tags: vec!["pure".into()],
        facade: None,
        summary: "Flodtest och cirkelvakt.".into(),
        files: vec![FocusFile {
            path: "src/northimprove/gates.py".into(),
            lines: 210,
            max_lines: 600,
        }],
        callers: vec!["runner".into()],
        dependencies: vec!["model".into()],
        symbols: vec!["decide_outcome".into()],
        flows: vec!["conclude_exp".into()],
        matrix_checks: vec!["edges[0:0]: Röd utgång".into()],
        docs: vec![],
        tests: vec![],
        findings: vec![],
    };
    let focus_txt = format_focus(&focus, &opts);
    assert!(focus_txt.contains("FOCUS gates"), "Fick: {focus_txt}");
    assert!(focus_txt.contains("runner"), "Fick: {focus_txt}");
    let _: serde_json::Value = serde_json::from_str(&format_focus(&focus, &json_opts)).unwrap();

    let impact = ImpactReport {
        target: "gates".into(),
        block_id: Some("gates".into()),
        file_path: None,
        max_depth: Some(2),
        direct: vec!["runner".into(), "cli".into()],
        indirect: vec![ImpactEntry {
            id: "__main__".into(),
            depth: 2,
        }],
        affected_files: vec!["src/northimprove/runner.py".into()],
        flows: vec!["conclude_exp".into()],
    };
    let impact_txt = format_impact(&impact, &opts);
    assert!(impact_txt.contains("IMPACT gates"), "Fick: {impact_txt}");
    assert!(impact_txt.contains("runner,cli"), "Fick: {impact_txt}");
    let _: serde_json::Value = serde_json::from_str(&format_impact(&impact, &json_opts)).unwrap();

    let path = PathDecision {
        from: "gates".into(),
        to: "storage".into(),
        from_block: Some("gates".into()),
        to_block: Some("storage".into()),
        allowed: false,
        already_exists: false,
        reasons: vec![PathReason {
            rule: "forbid_tag_dep".into(),
            detail: "pure -> io".into(),
        }],
        allowed_via: vec!["runner".into()],
    };
    let path_txt = format_path(&path, &opts);
    assert!(path_txt.contains("DENY gates -> storage"), "Fick: {path_txt}");
    assert!(path_txt.contains("Allowed via: runner"), "Fick: {path_txt}");
    let _: serde_json::Value = serde_json::from_str(&format_path(&path, &json_opts)).unwrap();
}

#[test]
fn enforces_hard_max_tokens_budget_with_truncation_hint_and_utf8_safety() {
    let findings: Vec<CheckFinding> = (0..30)
        .map(|i| CheckFinding {
            severity: Severity::Red,
            rule: "zone_dep".into(),
            message: format!("Otillåten koppling åäö nr {i} → mål_{i}"),
            path: Some(format!("src/modul_{i}.rs")),
            block_id: Some(format!("kloss_{i}")),
        })
        .collect();
    let report = CheckReport {
        project: "StortProjektÅÄÖ".into(),
        strict: true,
        file_count: 100,
        block_count: 30,
        red_count: 30,
        yellow_count: 0,
        findings,
    };

    let tight = FormatOptions {
        max_tokens: 60,
        json: false,
        ..FormatOptions::default()
    };
    let out = format_check(&report, &tight);
    assert!(
        estimate_tokens(&out) <= 60,
        "Utdata överskred max_tokens=60 (fick {}): {out}",
        estimate_tokens(&out)
    );
    assert!(
        out.contains("... (+") && out.contains("more;"),
        "Kapad utdata måste visa tydlig ... (+N more; ...)-rad: {out}"
    );

    // Extremt litet tak inklusive --max-tokens 1 med UTF-8 flerbajts-tecken får aldrig panika eller överskrida taket
    for budget in [1usize, 5, 8] {
        let tiny = FormatOptions {
            max_tokens: budget,
            json: false,
            ..FormatOptions::default()
        };
        let tiny_out = format_check(&report, &tiny);
        assert!(!tiny_out.is_empty());
        assert!(
            estimate_tokens(&tiny_out) <= budget,
            "Budget {budget} överskreds (fick {}): {tiny_out}",
            estimate_tokens(&tiny_out)
        );
    }
}

#[test]
fn large_multifile_focus_impact_and_tight_overview_never_silently_drop_lines() {
    // 1. Stor 25-fils-kloss i focus ska alltid visa CALLERS/DEPS, kompakt FILES (25) och FINDING med filnamn
    let big_files: Vec<FocusFile> = (0..25)
        .map(|i| FocusFile {
            path: format!("crates/engine_world/src/mod_{i:02}.rs"),
            lines: 100 + i * 10,
            max_lines: 600,
        })
        .collect();
    let big_focus = FocusReport {
        target: "engine_world".into(),
        target_file: None,
        depth: 1,
        block_id: "engine_world".into(),
        zone_id: "world".into(),
        layer: 1,
        status: BlockStatus::Active,
        tags: vec!["pure".into()],
        facade: Some("crates/engine_world/src/lib.rs".into()),
        summary: "Världssimulering.".into(),
        files: big_files,
        callers: vec!["engine_render".into(), "engine_studio".into()],
        dependencies: vec!["engine_math".into()],
        symbols: (0..20).map(|i| format!("WorldSym{i}")).collect(),
        flows: vec![],
        matrix_checks: vec![],
        docs: vec![],
        tests: vec![],
        findings: vec![CheckFinding {
            severity: Severity::Red,
            rule: "cycle".into(),
            message: "Cirkel mellan a.rs och b.rs".into(),
            path: Some("crates/engine_world/src/mod_01.rs".into()),
            block_id: Some("engine_world".into()),
        }],
    };
    let focus_out = format_focus(&big_focus, &FormatOptions::default());
    assert!(focus_out.contains("CALLERS: [engine_render,engine_studio]"), "Fick: {focus_out}");
    assert!(focus_out.contains("FILES (25):"), "Fick: {focus_out}");
    assert!(focus_out.contains("(+19)"), "Fick: {focus_out}");
    assert!(focus_out.contains("FINDING RED [cycle] mod_01.rs:"), "Fick: {focus_out}");
    assert!(!focus_out.contains("--depth 1"), "Får ej tipsa om --depth 1 när depth redan är 1: {focus_out}");
    assert!(estimate_tokens(&focus_out) <= 220);

    // 2. Stor impact med 30 påverkade filer ska visa kompakt FILES (30): ... (+24) inom 220 tokens
    let big_impact = ImpactReport {
        target: "engine_world".into(),
        block_id: Some("engine_world".into()),
        file_path: None,
        max_depth: Some(1),
        direct: vec!["engine_render".into(), "engine_studio".into()],
        indirect: vec![],
        affected_files: (0..30).map(|i| format!("crates/engine_render/src/f_{i:02}.rs")).collect(),
        flows: vec![],
    };
    let imp_out = format_impact(&big_impact, &FormatOptions::default());
    assert!(imp_out.contains("FILES (30):"), "Fick: {imp_out}");
    assert!(imp_out.contains("(+24)"), "Fick: {imp_out}");
    assert!(!imp_out.contains("--depth 1"), "Får ej tipsa om --depth 1 när max_depth == Some(1): {imp_out}");

    // 3. Snäv budget (20 tokens) på flerradig overview får aldrig tyst tappa resterande rader utan kapningsmarkör
    let ov = OverviewReport {
        project: "NordArch".into(),
        file_count: 18,
        block_count: 9,
        red_count: 0,
        yellow_count: 0,
        unmapped_files: vec![],
        zones: vec![OverviewZone {
            id: "foundation".into(),
            name: "Grund".into(),
            layer: 0,
            display: Some("bus".into()),
            allowed_deps: vec![],
            blocks: vec![],
        }],
    };
    let tight_ov = format_overview(
        &ov,
        &FormatOptions {
            max_tokens: 20,
            json: false,
            ..FormatOptions::default()
        },
    );
    assert!(estimate_tokens(&tight_ov) <= 20, "Fick: {tight_ov}");
    assert!(
        tight_ov.contains("..."),
        "Kapad flerradig utdata får aldrig tyst utelämna kapningsmarkör: {tight_ov}"
    );
}
