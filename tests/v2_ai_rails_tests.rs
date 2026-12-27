mod common;

use common::{write_utf8, TempDirGuard};
use nordarch::agent_format::{
    estimate_tokens, format_mission_check, format_remediation_plan, format_task_context,
    FormatOptions, OutputLang,
};
use nordarch::analyzer::{
    compute_remediation_plan, compute_review_report, compute_task_context,
    evaluate_architecture_full, evaluate_mission_check, ArchitectureAnalysis,
};
use nordarch::schema::{
    ArchSpec, CheckFinding, ContractItem, ContractKind, MissionSpec, ObservedDoc, ObservedFile,
    ObservedTestFile, Severity,
};
use nordarch::storage::{
    clear_mission_file, collect_git_changed_files, load_mission_spec, write_mission_atomic,
};
use std::collections::BTreeMap;
use std::process::Command;

fn git(dir: &std::path::Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn demo_spec() -> ArchSpec {
    ArchSpec::from_json_str(
        r#"{
  "schema_version": 1,
  "meta": {
    "project": "RailsDemo",
    "languages": ["rust"],
    "roots": ["src"]
  },
  "rules": {
    "max_file_lines": 100,
    "allow_cycles": false,
    "unmapped_file_mode": "warn_quarantine",
    "forbid_pure_implicit_state": true,
    "forbid_tag_deps": [
      {
        "from_tag": "pure",
        "to_tags": ["io"],
        "reason": "Ren logik får inte anropa IO."
      }
    ]
  },
  "zones": [
    { "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] },
    { "id": "io_zone", "name": "IO", "layer": 1, "allowed_deps": ["core"] },
    { "id": "ui_zone", "name": "UI", "layer": 2, "allowed_deps": ["core", "io_zone"] }
  ],
  "blocks": [
    {
      "id": "invoice_calc",
      "zone": "core",
      "status": "active",
      "tags": ["pure"],
      "summary": "Beräknar faktura och moms deterministiskt.",
      "paths": ["src/invoice*.rs"],
      "facade": "src/invoice.rs",
      "symbols": ["calculate_vat"]
    },
    {
      "id": "billing_store",
      "zone": "io_zone",
      "status": "active",
      "tags": ["io"],
      "summary": "Lagrar fakturor på disk.",
      "paths": ["src/store*.rs"],
      "facade": "src/store.rs",
      "symbols": ["save_invoice"]
    },
    {
      "id": "ui_shell",
      "zone": "ui_zone",
      "status": "active",
      "tags": ["ui"],
      "summary": "Presenterar vyer och menyer.",
      "paths": ["src/ui*.rs"],
      "facade": "src/ui.rs",
      "symbols": ["render_view"]
    }
  ],
  "docs": [
    {
      "id": "invoice_doc",
      "path": "docs/invoice.md",
      "title": "Fakturaberäkning",
      "summary": "Regler för moms och avrundning.",
      "blocks": ["invoice_calc"],
      "tags": ["moms", "billing"]
    }
  ]
}"#,
    )
    .expect("valid demo spec")
}

fn base_files() -> Vec<ObservedFile> {
    vec![
        ObservedFile {
            path: "src/invoice.rs".to_string(),
            lines: 20,
            language: Some("rust".to_string()),
            reexports: vec![nordarch::schema::ReexportRef {
                source: "invoice_math".to_string(),
                symbol: Some("calculate_vat".to_string()),
                alias: None,
            }],
            modules: vec![nordarch::schema::ModuleDecl {
                name: "invoice_math".to_string(),
                is_pub: false,
                path_attr: None,
            }],
            symbols: vec!["calculate_vat".to_string()],
            contracts: vec![ContractItem {
                name: "calculate_vat".to_string(),
                kind: ContractKind::Function,
                line: 1,
                signature: "pub fn calculate_vat(amount: f64) -> f64".to_string(),
                doc: Some("Räknar ut moms.".to_string()),
                members: Vec::new(),
            }],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/invoice_math.rs".to_string(),
            lines: 30,
            language: Some("rust".to_string()),
            symbols: vec!["calculate_vat".to_string()],
            contracts: vec![ContractItem {
                name: "calculate_vat".to_string(),
                kind: ContractKind::Function,
                line: 1,
                signature: "pub fn calculate_vat(amount: f64) -> f64".to_string(),
                doc: Some("Räknar ut moms.".to_string()),
                members: Vec::new(),
            }],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/store.rs".to_string(),
            lines: 25,
            language: Some("rust".to_string()),
            imports: vec!["crate::invoice::calculate_vat".to_string()],
            refs: vec!["calculate_vat".to_string()],
            symbols: vec!["save_invoice".to_string()],
            contracts: vec![ContractItem {
                name: "save_invoice".to_string(),
                kind: ContractKind::Function,
                line: 1,
                signature: "pub fn save_invoice(id: &str)".to_string(),
                doc: Some("Sparar faktura.".to_string()),
                members: Vec::new(),
            }],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "src/ui.rs".to_string(),
            lines: 25,
            language: Some("rust".to_string()),
            imports: vec!["crate::store::save_invoice".to_string()],
            refs: vec!["save_invoice".to_string()],
            symbols: vec!["render_view".to_string()],
            ..ObservedFile::default()
        },
    ]
}

fn demo_docs() -> Vec<ObservedDoc> {
    vec![ObservedDoc {
        path: "docs/invoice.md".to_string(),
        exists: true,
        lines: 20,
        headings: vec!["Momsregler".to_string()],
        ..ObservedDoc::default()
    }]
}

#[test]
fn mission_crud_roundtrip_validation_and_clear() {
    let tmp = TempDirGuard::new("mission_crud");
    assert_eq!(load_mission_spec(tmp.path()).unwrap(), None);
    assert!(!clear_mission_file(tmp.path()).unwrap());

    let spec = MissionSpec {
        schema_version: 1,
        id: "vat_fix".to_string(),
        title: "Rätta momsberäkning".to_string(),
        allowed_blocks: vec!["ui_shell".to_string(), "invoice_calc".to_string()],
        allowed_paths: vec!["docs\\invoice.md".to_string()],
        forbid_breaking_contracts: true,
        forbid_new_red: true,
        forbid_new_edges_out: true,
        base_ref: Some("HEAD".to_string()),
    };

    let written = write_mission_atomic(tmp.path(), &spec).unwrap();
    assert!(written.ends_with(".nordarch/mission.json"));

    let loaded = load_mission_spec(tmp.path()).unwrap().expect("mission saved");
    assert_eq!(loaded.allowed_blocks, vec!["invoice_calc", "ui_shell"]);
    assert_eq!(loaded.allowed_paths, vec!["docs/invoice.md"]);

    let bad = MissionSpec {
        base_ref: Some("--evil".to_string()),
        ..spec.clone()
    };
    assert!(write_mission_atomic(tmp.path(), &bad).is_err());

    assert!(clear_mission_file(tmp.path()).unwrap());
    assert!(!clear_mission_file(tmp.path()).unwrap());
    assert_eq!(load_mission_spec(tmp.path()).unwrap(), None);
}

#[test]
fn collect_git_changed_files_handles_status_untracked_rename_diff_and_subdir() {
    let tmp = TempDirGuard::new("mission_git");
    let root = tmp.path();
    git(root, &["init"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    git(root, &["config", "user.name", "NordArch Test"]);

    write_utf8(&root.join("app/src/a.rs"), "pub fn a() {}\n");
    write_utf8(&root.join("app/src/b.rs"), "pub fn b() {}\n");
    write_utf8(&root.join("other/outside.txt"), "x\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "initial"]);

    write_utf8(&root.join("app/src/c.rs"), "pub fn c() {}\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "add c"]);

    write_utf8(&root.join("app/src/a.rs"), "pub fn a() { let _ = 1; }\n");
    write_utf8(&root.join("app/src/new_dir/d.rs"), "pub fn d() {}\n");
    git(root, &["mv", "app/src/b.rs", "app/src/b_renamed.rs"]);

    let worktree = collect_git_changed_files(&root.join("app"), None).unwrap();
    assert!(worktree.contains(&"src/a.rs".to_string()));
    assert!(worktree.contains(&"src/new_dir/d.rs".to_string()));
    assert!(worktree.contains(&"src/b.rs".to_string()));
    assert!(worktree.contains(&"src/b_renamed.rs".to_string()));
    assert!(!worktree.contains(&"src/c.rs".to_string()));
    assert!(!worktree.iter().any(|p| p.contains("outside.txt")));

    let vs_prev = collect_git_changed_files(&root.join("app"), Some("HEAD~1")).unwrap();
    assert!(vs_prev.contains(&"src/c.rs".to_string()));
    assert!(vs_prev.contains(&"src/a.rs".to_string()));
    assert!(vs_prev.contains(&"src/new_dir/d.rs".to_string()));

    assert!(collect_git_changed_files(&root.join("app"), Some("--bad")).is_err());
}

#[test]
fn evaluate_mission_check_allows_scope_and_tests_and_blocks_violations() {
    let spec = demo_spec();
    let base_analysis =
        evaluate_architecture_full(&spec, &base_files(), &demo_docs(), &[], false).unwrap();

    let mission = MissionSpec {
        schema_version: 1,
        id: "invoice_task".to_string(),
        title: "Justera faktura".to_string(),
        allowed_blocks: vec!["invoice_calc".to_string()],
        allowed_paths: vec!["docs/invoice.md".to_string()],
        forbid_breaking_contracts: true,
        forbid_new_red: true,
        forbid_new_edges_out: true,
        base_ref: Some("main".to_string()),
    };

    let allowed_changed = vec![
        "src/invoice.rs".to_string(),
        "docs/invoice.md".to_string(),
        ".nordarch/mission.json".to_string(),
        "tests/invoice_check.rs".to_string(),
        "src/helper_tests.rs".to_string(),
        "py/test_invoice.py".to_string(),
        "web/invoice.test.ts".to_string(),
        "cs/InvoiceTests.cs".to_string(),
    ];
    let ok_rep = evaluate_mission_check(&mission, &base_analysis, &allowed_changed, None);
    assert!(ok_rep.ok);
    assert_eq!(ok_rep.verdict, "ok");
    assert!(ok_rep.out_of_scope_files.is_empty());

    let ok_json = serde_json::to_value(&ok_rep).unwrap();
    for key in [
        "ok",
        "verdict",
        "mission_id",
        "title",
        "allowed_blocks",
        "changed_files",
        "out_of_scope_files",
        "breaking_contracts",
        "new_red_findings",
        "new_edges_out",
    ] {
        assert!(ok_json.get(key).is_some(), "missing key {key}");
    }

    // Fil utanför scope samt produktionsfilen Latest.cs får inte klassas som test.
    let oos_rep = evaluate_mission_check(
        &mission,
        &base_analysis,
        &["src/ui.rs".to_string(), "cs/Latest.cs".to_string()],
        None,
    );
    assert!(!oos_rep.ok);
    assert_eq!(oos_rep.verdict, "blocked");
    assert_eq!(oos_rep.out_of_scope_files, vec!["cs/Latest.cs", "src/ui.rs"]);

    // Brytande kontrakt + ny röd (forbid_tag_dep / zone_dep) + ny kant ut ur allowed_blocks.
    let mut cur_files = base_files();
    cur_files[0].contracts[0].signature = "pub fn calculate_vat(amount: f64, rate: f64) -> f64".to_string();
    cur_files[0].imports.push("crate::store::save_invoice".to_string());
    cur_files[0].refs.push("save_invoice".to_string());
    let cur_analysis =
        evaluate_architecture_full(&spec, &cur_files, &demo_docs(), &[], false).unwrap();
    let review = compute_review_report("main", &base_analysis, &cur_analysis, &[]);

    let blocked = evaluate_mission_check(
        &mission,
        &cur_analysis,
        &["src/invoice.rs".to_string()],
        Some(&review),
    );
    assert!(!blocked.ok);
    assert_eq!(blocked.verdict, "blocked");
    assert!(!blocked.breaking_contracts.is_empty());
    assert!(!blocked.new_red_findings.is_empty());
    assert!(blocked.new_edges_out.iter().any(|e| e == "invoice_calc -> billing_store"));

    let relaxed = MissionSpec {
        forbid_breaking_contracts: false,
        forbid_new_red: false,
        forbid_new_edges_out: false,
        ..mission
    };
    let relaxed_rep = evaluate_mission_check(
        &relaxed,
        &cur_analysis,
        &["src/invoice.rs".to_string()],
        Some(&review),
    );
    assert!(relaxed_rep.ok);
}

#[test]
fn compute_task_context_distinguishes_confident_ambiguous_and_empty() {
    let spec = demo_spec();
    let analysis =
        evaluate_architecture_full(&spec, &base_files(), &demo_docs(), &[], false).unwrap();
    let tests = vec![ObservedTestFile {
        path: "tests/invoice_tests.rs".to_string(),
        language: Some("rust".to_string()),
        lines: 15,
        imports: vec!["crate::invoice::calculate_vat".to_string()],
        refs: vec!["calculate_vat".to_string()],
        ..ObservedTestFile::default()
    }];
    let mut learnings = BTreeMap::new();
    learnings.insert(
        "invoice_calc".to_string(),
        vec!["Moms avrundas alltid till två decimaler.".to_string()],
    );

    let sure = compute_task_context(&analysis, &tests, &learnings, "ändra faktura moms", 3);
    assert!(sure.confident);
    assert!(!sure.ambiguous);
    assert_eq!(sure.blocks[0].block_id, "invoice_calc");
    assert!(!sure.blocks[0].reasons.is_empty());
    assert!(!sure.key_files.is_empty());
    assert!(!sure.neighbor_contracts.is_empty());
    assert_eq!(sure.docs.len(), 1);
    assert_eq!(sure.learnings.len(), 1);
    assert_eq!(sure.tests.len(), 1);

    let sure_again = compute_task_context(&analysis, &tests, &learnings, "ändra faktura moms", 3);
    assert_eq!(
        serde_json::to_string(&sure).unwrap(),
        serde_json::to_string(&sure_again).unwrap()
    );

    // Två klossar med exakt samma poäng -> ambiguous, inte confident.
    let tie_spec = ArchSpec::from_json_str(
        r#"{
  "schema_version": 1,
  "meta": { "project": "TieDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "alpha", "zone": "core", "status": "active", "summary": "Hanterar rapport export.", "paths": ["src/alpha.rs"] },
    { "id": "beta", "zone": "core", "status": "active", "summary": "Hanterar rapport export.", "paths": ["src/beta.rs"] }
  ]
}"#,
    )
    .unwrap();
    let tie_analysis = evaluate_architecture_full(&tie_spec, &[], &[], &[], false).unwrap();
    let tied = compute_task_context(&tie_analysis, &[], &BTreeMap::new(), "rapport", 2);
    assert!(!tied.confident);
    assert!(tied.ambiguous);
    assert_eq!(tied.blocks.len(), 2);

    let empty = compute_task_context(&analysis, &tests, &learnings, "kvantteleport", 3);
    assert!(!empty.confident);
    assert!(!empty.ambiguous);
    assert!(empty.blocks.is_empty());
}

#[test]
fn compute_remediation_plan_orders_by_smallest_blast_radius_and_is_deterministic() {
    let spec = demo_spec();
    let analysis = ArchitectureAnalysis {
        spec,
        files: vec![ObservedFile {
            path: "src/invoice.rs".to_string(),
            lines: 180,
            block_id: Some("invoice_calc".to_string()),
            language: Some("rust".to_string()),
            symbols: vec!["calculate_vat".to_string()],
            ..ObservedFile::default()
        }, ObservedFile {
            path: "src/store.rs".to_string(),
            lines: 30,
            block_id: Some("billing_store".to_string()),
            language: Some("rust".to_string()),
            symbols: vec!["save_invoice".to_string()],
            refs: vec!["calculate_vat".to_string()],
            ..ObservedFile::default()
        }],
        docs: Vec::new(),
        file_edges: Vec::new(),
        block_edges: Vec::new(),
        cycles: vec![vec![
            "src/invoice.rs".to_string(),
            "src/store.rs".to_string(),
            "src/invoice.rs".to_string(),
        ]],
        report: nordarch::schema::CheckReport {
            project: "RailsDemo".to_string(),
            strict: false,
            file_count: 2,
            block_count: 3,
            red_count: 5,
            yellow_count: 1,
            findings: vec![
                CheckFinding {
                    severity: Severity::Yellow,
                    rule: "unmapped_file".to_string(),
                    message: "Okänd fil utanför byggklossarna".to_string(),
                    path: Some("src/drift.rs".to_string()),
                    block_id: None,
                },
                CheckFinding {
                    severity: Severity::Red,
                    rule: "file_lines_limit".to_string(),
                    message: "180/100 rader (över taket)".to_string(),
                    path: Some("src/invoice.rs".to_string()),
                    block_id: Some("invoice_calc".to_string()),
                },
                CheckFinding {
                    severity: Severity::Red,
                    rule: "pure_global_state".to_string(),
                    message: "Globalt tillstånd".to_string(),
                    path: Some("src/invoice.rs".to_string()),
                    block_id: Some("invoice_calc".to_string()),
                },
                CheckFinding {
                    severity: Severity::Red,
                    rule: "cycle".to_string(),
                    message: "Cirkelberoende: src/invoice.rs -> src/store.rs -> src/invoice.rs".to_string(),
                    path: Some("src/invoice.rs".to_string()),
                    block_id: Some("invoice_calc".to_string()),
                },
                CheckFinding {
                    severity: Severity::Red,
                    rule: "facade_bypass".to_string(),
                    message: "src/ui.rs kringgår fasaden".to_string(),
                    path: Some("src/ui.rs".to_string()),
                    block_id: Some("ui_shell".to_string()),
                },
            ],
        },
    };

    let plan = compute_remediation_plan(&analysis, 10);
    let plan2 = compute_remediation_plan(&analysis, 10);
    assert_eq!(
        serde_json::to_string(&plan).unwrap(),
        serde_json::to_string(&plan2).unwrap()
    );

    assert_eq!(plan.total_findings, 5);
    let kinds: Vec<&str> = plan.steps.iter().map(|s| s.kind.as_str()).collect();
    assert_eq!(
        kinds,
        vec![
            "facade_bypass",
            "cycle_cut",
            "pure_global_state",
            "file_lines_limit",
            "unmapped_file",
        ]
    );
    for (idx, step) in plan.steps.iter().enumerate() {
        assert_eq!(step.order, idx + 1);
        assert!(!step.prompt_sv.is_empty());
        assert!(!step.prompt_en.is_empty());
    }

    let capped = compute_remediation_plan(&analysis, 2);
    assert_eq!(capped.total_findings, 5);
    assert_eq!(capped.steps.len(), 2);

    let json_val = serde_json::to_value(&plan).unwrap();
    assert_eq!(json_val["total_findings"], 5);
    let first = &json_val["steps"][0];
    for key in [
        "order",
        "kind",
        "block_id",
        "title",
        "detail",
        "impact_count",
        "files",
        "prompt_sv",
        "prompt_en",
    ] {
        assert!(first.get(key).is_some(), "missing step key {key}");
    }
}

#[test]
fn formatters_support_sv_en_json_and_token_budget() {
    let spec = demo_spec();
    let analysis =
        evaluate_architecture_full(&spec, &base_files(), &demo_docs(), &[], false).unwrap();
    let mission = MissionSpec {
        schema_version: 1,
        id: "m1".to_string(),
        title: "Testuppdrag".to_string(),
        allowed_blocks: vec!["invoice_calc".to_string()],
        allowed_paths: Vec::new(),
        forbid_breaking_contracts: true,
        forbid_new_red: true,
        forbid_new_edges_out: true,
        base_ref: None,
    };
    let m_rep = evaluate_mission_check(&mission, &analysis, &["src/ui.rs".to_string()], None);
    let t_rep = compute_task_context(&analysis, &[], &BTreeMap::new(), "faktura moms", 2);
    let p_rep = compute_remediation_plan(&analysis, 5);

    let sv_opts = FormatOptions { max_tokens: 180, json: false, lang: OutputLang::Sv };
    let en_opts = FormatOptions { max_tokens: 180, json: false, lang: OutputLang::En };
    let tight = FormatOptions { max_tokens: 25, json: false, lang: OutputLang::Sv };
    let json_opts = FormatOptions { max_tokens: 180, json: true, lang: OutputLang::En };

    assert!(format_mission_check(&m_rep, &sv_opts).contains("UPPDRAG m1"));
    assert!(format_mission_check(&m_rep, &en_opts).contains("MISSION m1"));
    assert!(estimate_tokens(&format_mission_check(&m_rep, &tight)) <= 25);
    assert!(serde_json::from_str::<serde_json::Value>(&format_mission_check(&m_rep, &json_opts)).is_ok());

    assert!(format_task_context(&t_rep, &sv_opts).contains("UPPGIFT"));
    assert!(format_task_context(&t_rep, &en_opts).contains("TASK"));
    assert!(estimate_tokens(&format_task_context(&t_rep, &tight)) <= 25);
    assert!(serde_json::from_str::<serde_json::Value>(&format_task_context(&t_rep, &json_opts)).is_ok());

    assert!(format_remediation_plan(&p_rep, &sv_opts).contains("ÅTGÄRDSPLAN"));
    assert!(format_remediation_plan(&p_rep, &en_opts).contains("REMEDIATION PLAN"));
    assert!(estimate_tokens(&format_remediation_plan(&p_rep, &tight)) <= 25);
    assert!(serde_json::from_str::<serde_json::Value>(&format_remediation_plan(&p_rep, &json_opts)).is_ok());
}
