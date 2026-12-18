mod common;
use nordarch::agent_format::{
    estimate_tokens, format_brief, format_check_with_cuts, format_focus, FormatOptions, OutputLang,
    DEFAULT_BRIEF_MAX_TOKENS,
};
use nordarch::analyzer::{
    attach_focus_tests, compute_block_tests, compute_brief_report, compute_cycle_cuts,
    compute_focus, cycle_cuts_for_block, evaluate_architecture_with_docs, BriefReport,
    TestMatchKind,
};
use nordarch::scanner_cs::scan_csharp_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::schema::{
    ArchSpec, BlockSpec, BlockStatus, ContractItem, ContractKind, DocSpec, ForbidTagRule,
    MatrixCell, MatrixSpec, MetaSpec, ModuleDecl, ObservedDoc, ObservedFile, ObservedTestFile,
    RulesSpec, UnmappedFileMode, ZoneSpec,
};
use std::collections::BTreeMap;

fn rs_file(path: &str, src: &str) -> ObservedFile {
    let scan = scan_rust_source(path, src).expect("rust scan");
    ObservedFile {
        path: path.to_string(),
        lines: src.lines().count().max(1),
        language: Some(scan.language),
        imports: scan.imports,
        reexports: scan.reexports,
        modules: scan.modules,
        symbols: scan.symbols,
        contracts: scan.contracts,
        refs: scan.refs,
        ..ObservedFile::default()
    }
}

fn contract(name: &str, line: usize, sig: &str) -> ContractItem {
    ContractItem {
        name: name.to_string(),
        kind: ContractKind::Function,
        line,
        signature: sig.to_string(),
        doc: None,
        members: Vec::new(),
    }
}

fn obs_test(path: &str, lang: &str, lines: usize, imports: &[&str], refs: &[&str]) -> ObservedTestFile {
    ObservedTestFile {
        path: path.to_string(),
        language: Some(lang.to_string()),
        lines,
        imports: imports.iter().map(|s| s.to_string()).collect(),
        refs: refs.iter().map(|s| s.to_string()).collect(),
        ..ObservedTestFile::default()
    }
}

fn base_spec(zones: Vec<ZoneSpec>, blocks: Vec<BlockSpec>) -> ArchSpec {
    ArchSpec {
        schema_version: 1,
        includes: Vec::new(),
        meta: MetaSpec {
            project: "DemoApp".to_string(),
            languages: vec!["rust".to_string()],
            roots: vec!["src".to_string()],
        },
        rules: RulesSpec {
            max_file_lines: 600,
            allow_cycles: false,
            unmapped_file_mode: UnmappedFileMode::WarnQuarantine,
            forbid_tag_deps: Vec::new(),
            rejected_paths: Vec::new(),
            allow_duplicate_symbols: Vec::new(),
            ignored_cycles: Vec::new(),
            sql_allowed_tags: Vec::new(),
        },
        zones,
        blocks,
        flows: Vec::new(),
        matrices: Vec::new(),
        docs: Vec::new(),
    }
}

fn zone(id: &str, layer: u32, allowed: &[&str]) -> ZoneSpec {
    ZoneSpec {
        id: id.to_string(),
        name: id.to_string(),
        layer,
        allowed_deps: allowed.iter().map(|s| s.to_string()).collect(),
        display: None,
    }
}

fn block(id: &str, z: &str, paths: &[&str], tags: &[&str], summary: &str) -> BlockSpec {
    BlockSpec {
        id: id.to_string(),
        zone: z.to_string(),
        status: BlockStatus::Active,
        tags: tags.iter().map(|s| s.to_string()).collect(),
        summary: summary.to_string(),
        paths: paths.iter().map(|s| s.to_string()).collect(),
        facade: None,
        symbols: Vec::new(),
    }
}

#[test]
fn cycle_cuts_picks_cheapest_violating_edge_and_returns_empty_when_acyclic() {
    let spec = base_spec(
        vec![
            zone("base", 0, &[]),
            zone("mid", 1, &["base"]),
            zone("top", 2, &["mid"]),
        ],
        vec![
            block("alpha", "top", &["src/a.rs"], &[], "Topplager"),
            block("beta", "mid", &["src/b.rs"], &[], "Mellanlager"),
            block("gamma", "base", &["src/c.rs"], &[], "Baslager"),
            block("isolated", "base", &["src/d.rs"], &[], "Fristående kloss"),
        ],
    );

    // 3-filers cirkel: a -> b (3 refs), b -> c (3 refs), c -> a (1 ref + zone_dep-brott).
    let files = vec![
        rs_file(
            "src/a.rs",
            "use crate::b::{beta_one, beta_two, beta_three};\npub fn alpha_hook() -> usize { beta_one() + beta_two() + beta_three() }\n",
        ),
        rs_file(
            "src/b.rs",
            "use crate::c::{gamma_one, gamma_two, gamma_three};\npub fn beta_one() -> usize { gamma_one() }\npub fn beta_two() -> usize { gamma_two() }\npub fn beta_three() -> usize { gamma_three() }\n",
        ),
        rs_file(
            "src/c.rs",
            "use crate::a::alpha_hook;\npub fn gamma_one() -> usize { alpha_hook() }\npub fn gamma_two() -> usize { 2 }\npub fn gamma_three() -> usize { 3 }\n",
        ),
        rs_file("src/d.rs", "pub fn lonely_fn() -> usize { 42 }\n"),
    ];

    let analysis = evaluate_architecture_with_docs(&spec, &files, &[], false).expect("analysis");
    assert_eq!(analysis.cycles.len(), 1);

    let cuts = compute_cycle_cuts(&analysis);
    assert_eq!(cuts.len(), 1);
    let advice = &cuts[0];
    assert_eq!(advice.best_cut.from, "src/c.rs");
    assert_eq!(advice.best_cut.to, "src/a.rs");
    assert_eq!(advice.best_cut.from_block.as_deref(), Some("gamma"));
    assert_eq!(advice.best_cut.to_block.as_deref(), Some("alpha"));
    assert!(advice.best_cut.has_rule_violation);
    assert_eq!(advice.best_cut.ref_count, 1);
    assert_eq!(advice.best_cut.sample_symbols, vec!["alpha_hook"]);
    assert_eq!(advice.best_cut.score, 2);
    assert_eq!(advice.alternatives.len(), 2);
    assert!(advice.alternatives.iter().all(|alt| alt.score > advice.best_cut.score));

    assert_eq!(cycle_cuts_for_block(&analysis, "beta").len(), 1);
    assert!(cycle_cuts_for_block(&analysis, "isolated").is_empty());

    // Utan cirklar -> tom lista
    let acyclic_files = vec![
        rs_file("src/a.rs", "use crate::b::beta_one;\npub fn alpha_hook() -> usize { beta_one() }\n"),
        rs_file("src/b.rs", "pub fn beta_one() -> usize { 1 }\n"),
    ];
    let acyclic = evaluate_architecture_with_docs(&spec, &acyclic_files, &[], false).expect("acyclic");
    assert!(compute_cycle_cuts(&acyclic).is_empty());
}

#[test]
fn block_tests_maps_all_four_signals_deterministically_without_false_positives() {
    let mut spec = base_spec(
        vec![zone("core", 0, &[])],
        vec![
            block("core", "core", &["src/core/*.py"], &["pure"], "Kärna"),
            block("scanner_rs", "core", &["src/scanner_rs.rs"], &["pure"], "Rust-skanner"),
            block("cs_domain", "core", &["MyApp/Domain/*.cs"], &["pure"], "C#-domän"),
            block("untouched", "core", &["src/untouched.rs"], &["pure"], "Oanvänd"),
        ],
    );
    let mut cells = BTreeMap::new();
    cells.insert(
        "0:0".to_string(),
        MatrixCell {
            expect: "Hanterar tomt indata".to_string(),
            owner: "core".to_string(),
            test: Some("tests/declared_core_cases.rs".to_string()),
        },
    );
    spec.matrices.push(MatrixSpec {
        id: "edge_cases".to_string(),
        name: "Kantfall".to_string(),
        rows: vec!["Tomt".to_string()],
        cols: vec!["Standard".to_string()],
        cells,
    });

    let files = vec![
        ObservedFile {
            path: "src/core/model.py".to_string(),
            lines: 40,
            language: Some("python".to_string()),
            symbols: vec!["compute_settlement_total".to_string(), "shared_helper".to_string()],
            contracts: vec![
                contract("compute_settlement_total", 3, "def compute_settlement_total(x)"),
                contract("shared_helper", 10, "def shared_helper()"),
            ],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/scanner_rs.rs".to_string(),
            lines: 80,
            language: Some("rust".to_string()),
            symbols: vec!["scan_rust_source".into(), "parse_mod_tree".into(), "shared_helper".into()],
            contracts: vec![
                contract("scan_rust_source", 5, "pub fn scan_rust_source()"),
                contract("parse_mod_tree", 20, "pub fn parse_mod_tree()"),
                contract("shared_helper", 35, "pub fn shared_helper()"),
            ],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "MyApp/Domain/Order.cs".to_string(),
            lines: 50,
            language: Some("csharp".to_string()),
            modules: vec![ModuleDecl {
                name: "MyApp.Domain".to_string(),
                is_pub: true,
                path_attr: Some("cs_ns".to_string()),
            }],
            symbols: vec!["OrderCalculator".to_string()],
            contracts: vec![contract("OrderCalculator", 4, "public class OrderCalculator")],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/untouched.rs".to_string(),
            lines: 12,
            language: Some("rust".to_string()),
            symbols: vec!["Item".to_string()],
            ..ObservedFile::default()
        },
    ];

    let analysis = evaluate_architecture_with_docs(&spec, &files, &[], false).expect("analysis");
    let test_files = vec![
        obs_test("tests/declared_core_cases.rs", "rust", 55, &["../core/model"], &["compute_settlement_total"]),
        obs_test("tests/py_rel_check.py", "python", 30, &["../core/model"], &[]),
        obs_test("tests/core_symbol_only.py", "python", 24, &[], &["compute_settlement_total"]),
        obs_test("tests/rs_import_check.rs", "rust", 42, &["crate::scanner_rs::scan_rust_source"], &[]),
        obs_test("tests/rs_two_symbols.rs", "rust", 33, &[], &["scan_rust_source", "parse_mod_tree"]),
        obs_test("tests/test_scanner_rs.rs", "rust", 18, &[], &[]),
        obs_test("tests/cs_domain_suite.cs", "csharp", 60, &["using MyApp.Domain;"], &[]),
        obs_test("tests/unrelated_misc.rs", "rust", 20, &["std::collections::BTreeMap"], &["shared_helper", "Item", "run"]),
    ];

    let mapped = compute_block_tests(&analysis, &test_files);

    let core_links = mapped.get("core").expect("core links");
    let core_pairs: Vec<(&str, TestMatchKind)> =
        core_links.iter().map(|l| (l.path.as_str(), l.match_kind)).collect();
    assert_eq!(
        core_pairs,
        vec![
            ("tests/declared_core_cases.rs", TestMatchKind::MatrixDeclared),
            ("tests/py_rel_check.py", TestMatchKind::ImportMatch),
            ("tests/core_symbol_only.py", TestMatchKind::SymbolMatch),
        ]
    );
    assert_eq!(core_links[0].lines, 55);

    let rs_links = mapped.get("scanner_rs").expect("scanner_rs links");
    let rs_pairs: Vec<(&str, TestMatchKind)> =
        rs_links.iter().map(|l| (l.path.as_str(), l.match_kind)).collect();
    assert_eq!(
        rs_pairs,
        vec![
            ("tests/rs_import_check.rs", TestMatchKind::ImportMatch),
            ("tests/rs_two_symbols.rs", TestMatchKind::SymbolMatch),
            ("tests/test_scanner_rs.rs", TestMatchKind::NameMatch),
        ]
    );

    let cs_links = mapped.get("cs_domain").expect("cs_domain links");
    assert_eq!(cs_links.len(), 1);
    assert_eq!(cs_links[0].path, "tests/cs_domain_suite.cs");
    assert_eq!(cs_links[0].match_kind, TestMatchKind::ImportMatch);

    assert!(!mapped.contains_key("untouched"));
    assert!(mapped.values().flatten().all(|l| l.path != "tests/unrelated_misc.rs"));
}

#[test]
fn brief_report_and_formatter_cover_sv_en_json_and_strict_token_budget() {
    let mut spec = base_spec(
        vec![
            zone("foundation", 0, &[]),
            zone("analysis", 1, &["foundation"]),
            zone("interface", 2, &["foundation", "analysis"]),
        ],
        vec![
            block("storage", "foundation", &["src/storage.rs"], &["io"], "Lagringsadapter"),
            BlockSpec {
                facade: Some("src/core_engine.rs".to_string()),
                ..block("core_engine", "analysis", &["src/core_engine.rs"], &["pure"], "Beräkningskärna för regler")
            },
            block("api_cli", "interface", &["src/api_cli.rs"], &["shell"], "CLI-gränssnitt"),
        ],
    );
    spec.rules.forbid_tag_deps.push(ForbidTagRule {
        from_tag: "pure".to_string(),
        to_tags: vec!["io".to_string()],
        reason: "Ren kärna får inte anropa IO".to_string(),
    });
    spec.docs.push(DocSpec {
        id: "core_guide".to_string(),
        path: "docs/CORE.md".to_string(),
        title: "Kärnguide".to_string(),
        summary: "Beskriver beräkningsregler".to_string(),
        blocks: vec!["core_engine".to_string()],
        tags: vec!["pure".to_string()],
    });
    let mut cells = BTreeMap::new();
    cells.insert(
        "0:0".to_string(),
        MatrixCell {
            expect: "Returnerar 0 vid tomt indata".to_string(),
            owner: "core_engine".to_string(),
            test: Some("tests/core_engine_tests.rs".to_string()),
        },
    );
    cells.insert(
        "0:1".to_string(),
        MatrixCell {
            expect: "Avvisar ogiltigt ID".to_string(),
            owner: "core_engine".to_string(),
            test: None,
        },
    );
    spec.matrices.push(MatrixSpec {
        id: "validation".to_string(),
        name: "Validering".to_string(),
        rows: vec!["Indata".to_string()],
        cols: vec!["Tom".to_string(), "Ogiltig".to_string()],
        cells,
    });

    // api_cli -> core_engine -> storage -> core_engine (cirkel + forbid_tag_dep)
    let files = vec![
        rs_file("src/api_cli.rs", "use crate::core_engine::evaluate_rules;\npub fn run_cli() -> usize { evaluate_rules(1) }\n"),
        rs_file("src/core_engine.rs", "use crate::storage::load_snapshot;\npub fn evaluate_rules(x: usize) -> usize { x + load_snapshot() }\n"),
        rs_file("src/storage.rs", "use crate::core_engine::evaluate_rules;\npub fn load_snapshot() -> usize { evaluate_rules(0) }\n"),
    ];
    let docs = vec![ObservedDoc {
        path: "docs/CORE.md".to_string(),
        exists: true,
        lines: 30,
        headings: vec!["Översikt".to_string()],
        ..ObservedDoc::default()
    }];
    let test_files = vec![obs_test(
        "tests/core_engine_tests.rs",
        "rust",
        45,
        &["crate::core_engine::evaluate_rules"],
        &["evaluate_rules"],
    )];

    let analysis = evaluate_architecture_with_docs(&spec, &files, &docs, false).expect("analysis");
    let report = compute_brief_report(&analysis, &test_files, "core_engine").expect("brief by block");
    let report_by_file =
        compute_brief_report(&analysis, &test_files, "src/core_engine.rs").expect("brief by file");
    assert_eq!(report.block_id, "core_engine");
    assert_eq!(report_by_file.block_id, "core_engine");
    assert_eq!(report.allowed_zone_deps, vec!["foundation"]);
    assert_eq!(report.forbid_rules.len(), 1);
    assert!(report.own_contracts.iter().any(|c| c.contains("evaluate_rules")));
    assert!(report.neighbor_contracts.iter().any(|n| n.block_id == "storage" && n.relation == "dependency"));
    assert!(report.neighbor_contracts.iter().any(|n| n.block_id == "api_cli" && n.relation == "caller"));
    assert_eq!(report.matrix_items.len(), 2);
    assert!(report.matrix_items.iter().any(|m| !m.is_gap));
    assert!(report.matrix_items.iter().any(|m| m.is_gap));
    assert_eq!(report.tests.len(), 1);
    assert_eq!(report.tests[0].match_kind, TestMatchKind::MatrixDeclared);
    assert!(!report.cycle_cuts.is_empty());
    assert_eq!(report.docs.len(), 1);
    assert!(report.learnings.is_empty());
    assert!(report.impact_blocks.contains(&"api_cli".to_string()));

    let sv_out = format_brief(
        &report,
        &FormatOptions { max_tokens: DEFAULT_BRIEF_MAX_TOKENS, json: false, lang: OutputLang::Sv },
    );
    for needle in ["BRIEF core_engine", "REGLER:", "FILER", "KONTRAKT", "GRANNAR:", "CIRKELKLIPP:", "MATRIS", "TESTER", "DOKUMENT:", "Läs alltid källfilerna"] {
        assert!(sv_out.contains(needle), "Saknar '{needle}' i SV-utdata:\n{sv_out}");
    }
    assert!(estimate_tokens(&sv_out) <= DEFAULT_BRIEF_MAX_TOKENS);

    let en_out = format_brief(
        &report,
        &FormatOptions { max_tokens: DEFAULT_BRIEF_MAX_TOKENS, json: false, lang: OutputLang::En },
    );
    for needle in ["BRIEF core_engine", "RULES:", "FILES", "CONTRACTS", "NEIGHBORS:", "CYCLE CUT:", "MATRIX", "TESTS", "DOCS:", "Always read the source files"] {
        assert!(en_out.contains(needle), "Saknar '{needle}' i EN-utdata:\n{en_out}");
    }
    assert!(estimate_tokens(&en_out) <= DEFAULT_BRIEF_MAX_TOKENS);

    let json_out = format_brief(
        &report,
        &FormatOptions { max_tokens: DEFAULT_BRIEF_MAX_TOKENS, json: true, lang: OutputLang::En },
    );
    let parsed: BriefReport = serde_json::from_str(&json_out).expect("valid BriefReport json");
    assert_eq!(parsed, report);

    for budget in [30usize, 60, 120, DEFAULT_BRIEF_MAX_TOKENS] {
        let bounded = format_brief(
            &report,
            &FormatOptions { max_tokens: budget, json: false, lang: OutputLang::En },
        );
        assert!(
            estimate_tokens(&bounded) <= budget,
            "Överskred budget {budget}: fick {} tokens\n{bounded}",
            estimate_tokens(&bounded)
        );
    }

    // Verifiera att focus inkluderar kopplade tester i text & JSON
    let mut focus = compute_focus(&analysis, "core_engine", None).unwrap();
    attach_focus_tests(&mut focus, &analysis, &test_files);
    assert_eq!(focus.tests.len(), 1);
    let focus_sv = format_focus(&focus, &FormatOptions { max_tokens: 300, json: false, lang: OutputLang::Sv });
    assert!(focus_sv.contains("TESTER (1): tests/core_engine_tests.rs"), "{focus_sv}");

    // Verifiera format_check_with_cuts: respekterar --max-tokens, SV-språkparitet & JSON
    let cuts = compute_cycle_cuts(&analysis);
    let chk_sv = format_check_with_cuts(&analysis.report, &cuts, &FormatOptions { max_tokens: 200, json: false, lang: OutputLang::Sv });
    assert!(chk_sv.contains("KLIPP:"), "{chk_sv}");
    assert!(!chk_sv.contains(", rule"), "Svensk check får inte innehålla engelsk 'rule': {chk_sv}");
    let chk_tight = format_check_with_cuts(&analysis.report, &cuts, &FormatOptions { max_tokens: 28, json: false, lang: OutputLang::Sv });
    assert!(estimate_tokens(&chk_tight) <= 28, "check --max-tokens sprack: {}", estimate_tokens(&chk_tight));
    let chk_json = format_check_with_cuts(&analysis.report, &cuts, &FormatOptions { max_tokens: 200, json: true, lang: OutputLang::En });
    let chk_val: serde_json::Value = serde_json::from_str(&chk_json).unwrap();
    assert!(chk_val["cycle_cuts"].as_array().is_some_and(|a| !a.is_empty()), "{chk_json}");

    // Verifiera C#-testkoppling med verklig scan_csharp_source()-utdata (using::MyApp.Domain)
    let cs_spec = base_spec(
        vec![zone("domain", 0, &[])],
        vec![block("domain_cs", "domain", &["src/Domain/*.cs"], &[], "Domän")],
    );
    let cs_prod = scan_csharp_source("src/Domain/Order.cs", "namespace MyApp.Domain;\npublic class Order {}\n").unwrap();
    let cs_test_scan = scan_csharp_source("MyApp.Tests/OrderTests.cs", "using MyApp.Domain;\npublic class OrderTests { public Order Make() => new(); }\n").unwrap();
    let cs_files = vec![ObservedFile {
        path: cs_prod.path,
        lines: 2,
        language: Some(cs_prod.language),
        imports: cs_prod.imports,
        modules: cs_prod.modules,
        symbols: cs_prod.symbols,
        contracts: cs_prod.contracts,
        refs: cs_prod.refs,
        ..ObservedFile::default()
    }];
    let cs_analysis = evaluate_architecture_with_docs(&cs_spec, &cs_files, &[], false).unwrap();
    let cs_tests = vec![ObservedTestFile {
        path: cs_test_scan.path,
        language: Some(cs_test_scan.language),
        lines: 2,
        imports: cs_test_scan.imports,
        refs: cs_test_scan.refs,
        ..ObservedTestFile::default()
    }];
    let mapped_cs = compute_block_tests(&cs_analysis, &cs_tests);
    assert_eq!(mapped_cs["domain_cs"][0].path, "MyApp.Tests/OrderTests.cs");
    assert_eq!(mapped_cs["domain_cs"][0].match_kind, TestMatchKind::ImportMatch);
}

#[test]
fn format_brief_never_leaves_orphaned_section_headers_and_balances_large_blocks() {
    use nordarch::analyzer::{BlockTestLink, BriefMatrixItem, BriefNeighborContracts, FocusDoc, FocusFile};

    let files = (0..30).map(|i| FocusFile { path: format!("src/analyzer_sub_{i:02}.rs"), lines: 180 + i, max_lines: 600 }).collect();
    let tests = (0..19).map(|i| BlockTestLink { path: format!("tests/analyzer_case_{i:02}_tests.rs"), match_kind: if i == 0 { TestMatchKind::MatrixDeclared } else { TestMatchKind::ImportMatch }, lines: 120 + i }).collect();
    let docs = (0..6).map(|i| FocusDoc { id: format!("doc_{i}"), path: format!("docs/GUIDE_{i}.md"), title: format!("Guide {i}"), summary: "S".into(), exists: true }).collect();
    let own_contracts = (0..8).map(|i| format!("src/analyzer.rs:{}: pub fn evaluate_step_{i}(spec: &ArchSpec) -> Result<(), Error>", 20 + i * 5)).collect();
    let neighbor_contracts = (0..5).map(|i| BriefNeighborContracts {
        block_id: format!("neighbor_{i}"),
        relation: if i < 2 { "dependency" } else { "caller" }.into(),
        contracts: vec![format!("pub fn handle_a_{i}()"), format!("pub fn handle_b_{i}()"), format!("pub fn handle_c_{i}()")],
    }).collect();
    let report = BriefReport {
        target: "analyzer".into(), block_id: "analyzer".into(), zone_id: "analysis".into(), layer: 1,
        status: BlockStatus::Active, tags: vec!["pure".into()], facade: Some("src/analyzer.rs".into()),
        summary: "Filgraf, DFS-cirkelkontroll, zon-/tagg-/fasadregler, transitiv reduktion, impact, patch-motor och klosslayout.".into(),
        allowed_zone_deps: vec!["foundation".into()], forbid_rules: vec!["pure -/-> [http,io,shell,ui]".into()],
        files, own_contracts, neighbor_contracts, docs, learnings: Vec::new(), findings: Vec::new(), cycle_cuts: Vec::new(),
        matrix_items: vec![
            BriefMatrixItem { matrix_id: "m1".into(), row: "Cirkel".into(), col: "Svar".into(), expect: "RÖD (exit 1) med exakt filkedja".into(), test: Some("tests/analyzer_tests.rs".into()), is_gap: false },
            BriefMatrixItem { matrix_id: "m1".into(), row: "Över tak".into(), col: "Svar".into(), expect: "RÖD (exit 1) i check; gul varning från 90%".into(), test: None, is_gap: true },
        ],
        tests, impact_blocks: vec!["agent_format".into(), "local_server".into(), "main".into(), "storage".into()],
    };

    for lang in [OutputLang::Sv, OutputLang::En] {
        let out = format_brief(&report, &FormatOptions { max_tokens: DEFAULT_BRIEF_MAX_TOKENS, json: false, lang });
        assert!(estimate_tokens(&out) <= DEFAULT_BRIEF_MAX_TOKENS);
        assert!(out.contains("[OK]") || out.contains("[LUCKA]") || out.contains("[GAP]"), "Saknar matrisinnehåll:\n{out}");
        assert!(out.contains("evaluate_step_0"), "Saknar kontraktsinnehåll:\n{out}");

        for budget in [40usize, 80, 120, 160, 200, 240, 280, 320, 360, 400, 440, 480] {
            let bounded = format_brief(&report, &FormatOptions { max_tokens: budget, json: false, lang });
            assert!(estimate_tokens(&bounded) <= budget, "Överskred {budget}:\n{bounded}");
            let lines: Vec<&str> = bounded.lines().collect();
            for pair in lines.windows(2) {
                if pair[1].starts_with("... (+") {
                    let prev = pair[0].trim();
                    let bare = prev.ends_with(':') && ["MATRIS", "MATRIX", "KONTRAKT", "CONTRACTS", "GRANNAR", "NEIGHBORS"].iter().any(|p| prev.starts_with(p));
                    assert!(!bare, "Avhuggen rubrik '{prev}' vid budget {budget}:\n{bounded}");
                }
            }
        }
    }
}

#[test]
fn storage_and_analyzer_link_rust_workspace_crate_tests_precisely() {
    let dir = common::TempDirGuard::new("ws_crate_tests");
    let r = dir.path();
    common::write_utf8(&r.join("crates/engine_world/src/lib.rs"), "pub mod world;\npub mod recipe;\npub mod terrain;\npub use world::SimulationWorld;\n");
    common::write_utf8(&r.join("crates/engine_world/src/world.rs"), "pub struct SimulationWorld { pub tick: u32 }\n");
    common::write_utf8(&r.join("crates/engine_world/src/recipe.rs"), "pub struct WorldRecipe { pub id: u32 }\n");
    common::write_utf8(&r.join("crates/engine_world/src/terrain.rs"), "pub struct TerrainGrid { pub size: u32 }\n");
    common::write_utf8(&r.join("crates/engine_world/tests/world_tests.rs"), "use engine_world::SimulationWorld;\n#[test]\nfn t_world() { let _ = SimulationWorld { tick: 0 }; }\n");
    common::write_utf8(&r.join("crates/engine_world/tests/recipe_tests.rs"), "use engine_world::recipe::WorldRecipe;\n#[test]\nfn t_recipe() { let _ = WorldRecipe { id: 1 }; }\n");
    let spec = ArchSpec {
        meta: MetaSpec { project: "WsDemo".into(), languages: vec!["rust".into()], roots: vec!["crates/engine_world/src".into()] },
        zones: vec![zone("world", 0, &[])],
        blocks: vec![
            block("world_core", "world", &["crates/engine_world/src/world.rs", "crates/engine_world/src/lib.rs"], &[], "Kärna"),
            block("world_recipe", "world", &["crates/engine_world/src/recipe.rs"], &[], "Recept"),
            block("world_terrain", "world", &["crates/engine_world/src/terrain.rs"], &[], "Terräng"),
        ],
        ..base_spec(vec![], vec![])
    };
    let snap = nordarch::storage::load_or_scan_project(r, &spec, None).unwrap();
    assert_eq!(snap.test_files.len(), 2, "Ska hitta båda workspace-testfilerna under crates/*/tests: {:?}", snap.test_files);
    let analysis = evaluate_architecture_with_docs(&spec, &snap.files, &[], false).unwrap();
    let mapped = compute_block_tests(&analysis, &snap.test_files);
    assert!(mapped.get("world_core").is_some_and(|v| v.iter().any(|l| l.path == "crates/engine_world/tests/world_tests.rs")), "{mapped:?}");
    assert!(mapped.get("world_recipe").is_some_and(|v| v.iter().any(|l| l.path == "crates/engine_world/tests/recipe_tests.rs")), "{mapped:?}");
    assert!(!mapped.contains_key("world_terrain"), "Orelaterad kloss ska ha 0 träffar: {mapped:?}");
}
