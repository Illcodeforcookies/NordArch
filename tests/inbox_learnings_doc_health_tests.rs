mod common;

use common::{write_utf8, TempDirGuard};
use nordarch::analyzer::{
    apply_allow_duplicate, apply_proposal, check_doc_health, default_learning_doc_path,
    evaluate_architecture_full, parse_learning_bullets,
};
use nordarch::schema::{
    ArchSpec, CheckFinding, DocSpec, ObservedDoc, ObservedFile, ProposalPayload, ProposalSpec,
    Severity,
};
use nordarch::storage::{
    append_block_learning_md, discover_unindexed_docs, load_arch_spec, load_block_learnings,
};
use std::collections::BTreeSet;
use std::process::Command;

fn nordarch_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nordarch")
}

fn sample_arch_json() -> &'static str {
    r#"{
      "schema_version": 1,
      "meta": { "project": "InboxTest", "languages": ["python"], "roots": ["src", "ui"] },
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
        { "id": "cli",   "zone": "app",  "status": "active", "tags": ["io"],   "summary": "CLI",    "paths": ["src/cli.py"] },
        { "id": "ui",    "zone": "app",  "status": "active", "tags": ["ui"],   "summary": "UI",     "paths": ["ui/**"] }
      ],
      "docs": [
        { "id": "guide", "path": "docs/guide.md", "title": "Guide", "summary": "Översikt", "blocks": ["model"], "tags": ["guide"] }
      ]
    }"#
}

fn setup_repo(prefix: &str) -> TempDirGuard {
    let repo = TempDirGuard::new(prefix);
    let root = repo.path();
    write_utf8(&root.join("docs/arch.json"), sample_arch_json());
    write_utf8(&root.join("docs/guide.md"), "# Guide\n\nSe `src/model.py`.\n");
    write_utf8(&root.join("src/model.py"), "def shared_helper():\n    return 1\n");
    write_utf8(&root.join("src/cli.py"), "import model\n");
    write_utf8(&root.join("ui/app.js"), "export const ok = true;\n");
    repo
}

#[test]
fn apply_proposal_allow_duplicate_and_learning_add_validate_and_stay_idempotent() {
    let spec = ArchSpec::from_json_str(sample_arch_json()).unwrap();

    // Direkt apply_allow_duplicate + idempotens + validering
    let (spec1, res1) = apply_allow_duplicate(&spec, "SharedHelper").unwrap();
    assert!(res1.changed);
    assert_eq!(res1.action, "allow_duplicate");
    assert_eq!(spec1.rules.allow_duplicate_symbols, vec!["SharedHelper"]);

    let (spec2, res2) = apply_allow_duplicate(&spec1, "SharedHelper").unwrap();
    assert!(!res2.changed);
    assert_eq!(spec2.rules.allow_duplicate_symbols, vec!["SharedHelper"]);

    assert!(apply_allow_duplicate(&spec, "   ").is_err());
    assert!(apply_allow_duplicate(&spec, "bad name").is_err());

    // ProposalPayload::AllowDuplicate via apply_proposal
    let dup_prop = ProposalSpec {
        schema_version: 1,
        id: "p_dup".to_string(),
        author: Some("agent".to_string()),
        reason: "Avsiktlig modulgräns".to_string(),
        payload: ProposalPayload::AllowDuplicate {
            symbol: "AnotherSym".to_string(),
        },
    };
    let (spec3, res3) = apply_proposal(&spec1, &dup_prop).unwrap();
    assert!(res3.changed);
    assert!(spec3.rules.allow_duplicate_symbols.contains(&"AnotherSym".to_string()));

    // ProposalPayload::LearningAdd med standardväg
    let learn_prop = ProposalSpec {
        schema_version: 1,
        id: "p_learn_1".to_string(),
        author: Some("agent".to_string()),
        reason: "Minnesregel".to_string(),
        payload: ProposalPayload::LearningAdd {
            block: "model".to_string(),
            rule: "Använd alltid BTreeMap för stabil ordning".to_string(),
            doc_path: None,
        },
    };
    let (spec4, res4) = apply_proposal(&spec3, &learn_prop).unwrap();
    assert!(res4.changed);
    assert_eq!(res4.action, "learning_add");
    assert_eq!(res4.target, "model");
    assert_eq!(res4.detail, "docs/learnings/model.md");
    let learn_doc = spec4
        .docs
        .iter()
        .find(|d| d.path == "docs/learnings/model.md")
        .expect("lärdomsdokument saknas i spec.docs");
    assert_eq!(learn_doc.id, "learning_model");
    assert!(learn_doc.blocks.contains(&"model".to_string()));
    assert!(learn_doc.tags.contains(&"learning".to_string()));

    // Idempotent registrering i arch.json vid fler regler på samma kloss
    let (spec5, _) = apply_proposal(&spec4, &learn_prop).unwrap();
    let count = spec5
        .docs
        .iter()
        .filter(|d| d.path == "docs/learnings/model.md")
        .count();
    assert_eq!(count, 1);

    // Koppla lärdom till redan befintligt dokument -> lägger till taggen "learning"
    let existing_doc_prop = ProposalSpec {
        schema_version: 1,
        id: "p_learn_guide".to_string(),
        author: None,
        reason: String::new(),
        payload: ProposalPayload::LearningAdd {
            block: "cli".to_string(),
            rule: "Validera alla flaggor tidigt".to_string(),
            doc_path: Some("docs/guide.md".to_string()),
        },
    };
    let (spec6, _) = apply_proposal(&spec5, &existing_doc_prop).unwrap();
    let guide_doc = spec6.docs.iter().find(|d| d.path == "docs/guide.md").unwrap();
    assert!(guide_doc.blocks.contains(&"cli".to_string()));
    assert!(guide_doc.tags.contains(&"learning".to_string()));

    // Validering mot okänd kloss och tom regel
    let bad_block = ProposalSpec {
        schema_version: 1,
        id: "p_bad_block".to_string(),
        author: None,
        reason: String::new(),
        payload: ProposalPayload::LearningAdd {
            block: "unknown_block".to_string(),
            rule: "Giltig text".to_string(),
            doc_path: None,
        },
    };
    assert!(apply_proposal(&spec, &bad_block).is_err());

    let empty_rule = ProposalSpec {
        schema_version: 1,
        id: "p_empty_rule".to_string(),
        author: None,
        reason: String::new(),
        payload: ProposalPayload::LearningAdd {
            block: "model".to_string(),
            rule: "   ".to_string(),
            doc_path: None,
        },
    };
    assert!(apply_proposal(&spec, &empty_rule).is_err());
}

#[test]
fn learnings_markdown_append_load_and_unindexed_docs_work_deterministically() {
    let md = "\u{FEFF}# Lärdomar\n\n- Första regeln åäö\n* Andra regeln\n- första regeln ÅÄÖ\n---\n```md\n- Ignorera inne i kodblock\n```\n  - Tredje regeln\n";
    let bullets = parse_learning_bullets(md);
    assert_eq!(
        bullets,
        vec![
            "Första regeln åäö".to_string(),
            "Andra regeln".to_string(),
            "Tredje regeln".to_string(),
        ]
    );
    assert_eq!(default_learning_doc_path("model"), "docs/learnings/model.md");

    let repo = setup_repo("learnings_md");
    let root = repo.path();

    let rel = append_block_learning_md(root, "model", "Undvik dold state i kärnan åäö", None).unwrap();
    assert_eq!(rel, "docs/learnings/model.md");

    // Idempotent dubblettskydd (skiftlägesokänsligt med svensk UTF-8)
    append_block_learning_md(root, "model", "undvik dold state i kärnan ÅÄÖ", None).unwrap();
    append_block_learning_md(root, "model", "Håll funktioner under 490 rader", None).unwrap();

    let raw_md = std::fs::read_to_string(root.join("docs/learnings/model.md")).unwrap();
    assert!(raw_md.starts_with("# Lärdomar — model\n\n"));
    let parsed = parse_learning_bullets(&raw_md);
    assert_eq!(
        parsed,
        vec![
            "Undvik dold state i kärnan åäö".to_string(),
            "Håll funktioner under 490 rader".to_string(),
        ]
    );

    // Sökvägssäkerhet
    assert!(append_block_learning_md(root, "model", "Nej", Some("../escape.md")).is_err());
    assert!(append_block_learning_md(root, "model", "Nej", Some("docs/plain.txt")).is_err());

    // Extra taggat lärdomsdokument + load_block_learnings
    write_utf8(
        &root.join("docs/extra_learn.md"),
        "# Extra\n- Gemensam regel\n- Håll funktioner under 490 rader\n",
    );
    let mut spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    spec.docs.push(DocSpec {
        id: "extra_learn".to_string(),
        path: "docs/extra_learn.md".to_string(),
        title: "Extra".to_string(),
        summary: "Extra lärdomar".to_string(),
        blocks: vec!["model".to_string(), "cli".to_string()],
        tags: vec!["learning".to_string()],
    });

    let loaded = load_block_learnings(root, &spec);
    assert_eq!(
        loaded.get("cli").unwrap(),
        &vec![
            "Gemensam regel".to_string(),
            "Håll funktioner under 490 rader".to_string(),
        ]
    );
    assert_eq!(
        loaded.get("model").unwrap(),
        &vec![
            "Gemensam regel".to_string(),
            "Håll funktioner under 490 rader".to_string(),
            "Undvik dold state i kärnan åäö".to_string(),
        ]
    );

    // discover_unindexed_docs hittar oindexerade .md men ignorerar docs/learnings/ och indexerade docs
    write_utf8(&root.join("docs/orphan_a.md"), "# Orphan A\n");
    write_utf8(&root.join("docs/sub/orphan_b.md"), "# Orphan B\n");
    write_utf8(&root.join("docs/notes.txt"), "inte markdown\n");
    let unindexed = discover_unindexed_docs(root, &spec);
    assert_eq!(
        unindexed,
        vec![
            "docs/orphan_a.md".to_string(),
            "docs/sub/orphan_b.md".to_string(),
        ]
    );
}

#[test]
fn doc_health_reports_orphan_and_stale_refs_strictly_as_yellow_never_red() {
    let spec = ArchSpec::from_json_str(sample_arch_json()).unwrap();
    let files = vec![
        ObservedFile { path: "src/model.py".to_string(), lines: 10, ..ObservedFile::default() },
        ObservedFile { path: "src/cli.py".to_string(), lines: 10, ..ObservedFile::default() },
        ObservedFile { path: "ui/app.js".to_string(), lines: 10, ..ObservedFile::default() },
    ];
    let observed_docs = vec![
        ObservedDoc {
            path: "docs/guide.md".to_string(),
            exists: true,
            lines: 20,
            headings: vec!["Guide".to_string()],
            mentioned_paths: vec![
                "src/model.py".to_string(),
                "ui".to_string(),
                "ui/".to_string(),
                "tests/not_in_roots.py".to_string(),
                "src/missing_1.py".to_string(),
                "src/missing_2.py".to_string(),
                "src/missing_3.py".to_string(),
                "src/missing_4.py".to_string(),
                "src/missing_5.py".to_string(),
                "src/missing_6.py".to_string(),
                "src/missing_7.py".to_string(),
            ],
        },
        ObservedDoc {
            path: "docs/gone.md".to_string(),
            exists: false,
            lines: 0,
            headings: vec![],
            mentioned_paths: vec!["src/should_be_ignored.py".to_string()],
        },
    ];
    let unindexed_docs = vec![
        "docs/guide.md".to_string(),
        "docs/stray_1.md".to_string(),
        "docs/stray_2.md".to_string(),
    ];

    let mut findings: BTreeSet<CheckFinding> = BTreeSet::new();
    check_doc_health(&spec, &files, &observed_docs, &unindexed_docs, &mut findings);

    let orphans: Vec<&CheckFinding> = findings.iter().filter(|f| f.rule == "orphan_doc").collect();
    let stales: Vec<&CheckFinding> = findings.iter().filter(|f| f.rule == "stale_doc_ref").collect();

    assert_eq!(orphans.len(), 2, "oväntade orphan_doc: {orphans:?}");
    assert_eq!(stales.len(), 5, "ska begränsas till högst 5 stale_doc_ref per dokument: {stales:?}");
    assert!(orphans.iter().all(|f| f.severity == Severity::Yellow));
    assert!(stales.iter().all(|f| f.severity == Severity::Yellow));
    assert!(stales.iter().all(|f| f.path.as_deref() == Some("docs/guide.md")));
    assert!(stales.iter().all(|f| f.block_id.as_deref() == Some("model")));
    assert!(!stales.iter().any(|f| f.message.contains("src/model.py")));
    assert!(!stales.iter().any(|f| f.message.contains("tests/not_in_roots.py")));
    assert!(!findings.iter().any(|f| f.severity == Severity::Red));

    // Även med --strict-analys får varken orphan_doc eller stale_doc_ref någonsin uppgraderas till Red
    let strict_eval =
        evaluate_architecture_full(&spec, &files, &observed_docs, &unindexed_docs, true).unwrap();
    let strict_doc_findings: Vec<&CheckFinding> = strict_eval
        .report
        .findings
        .iter()
        .filter(|f| f.rule == "orphan_doc" || f.rule == "stale_doc_ref")
        .collect();
    assert!(strict_doc_findings.iter().any(|f| f.rule == "orphan_doc"));
    assert!(strict_doc_findings.iter().any(|f| f.rule == "stale_doc_ref"));
    for f in strict_doc_findings {
        assert_eq!(f.severity, Severity::Yellow);
    }
}

#[test]
fn cli_proposal_learning_and_allow_dup_end_to_end() {
    let repo = setup_repo("cli_inbox_e2e");
    let root = repo.path();
    let arch_before = std::fs::read_to_string(root.join("docs/arch.json")).unwrap();

    // 1. Lägg till lärdomsförslag -> varken arch.json eller .md får skrivas än
    let out_add_learn = Command::new(nordarch_bin())
        .args(["proposal", "add", "learning", "model", "--rule", "Håll kärnan deterministisk åäö"])
        .args(["--reason", "Lärdom från felsökning", "--author", "agent", "--json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(
        out_add_learn.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_add_learn.stderr)
    );
    let learn_json: serde_json::Value = serde_json::from_slice(&out_add_learn.stdout).unwrap();
    let learn_id = learn_json["id"].as_str().expect("saknar proposal id");
    assert!(!root.join("docs/learnings/model.md").exists());
    assert_eq!(std::fs::read_to_string(root.join("docs/arch.json")).unwrap(), arch_before);

    // 2. Godkänn via `nordarch drift approve <id>` -> skapar .md + kopplar i arch.json
    let out_app_learn = Command::new(nordarch_bin())
        .args(["drift", "approve", learn_id, "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(
        out_app_learn.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_app_learn.stderr)
    );
    let md_path = root.join("docs/learnings/model.md");
    assert!(md_path.is_file(), "docs/learnings/model.md borde ha skapats");
    let md_text = std::fs::read_to_string(&md_path).unwrap();
    assert!(md_text.contains("- Håll kärnan deterministisk åäö"));
    assert!(!root.join(format!(".nordarch/proposals/{learn_id}.json")).exists());

    let spec_after_learn = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    let doc_entry = spec_after_learn
        .docs
        .iter()
        .find(|d| d.path == "docs/learnings/model.md")
        .expect("lärdomsfil saknas i docs/arch.json");
    assert!(doc_entry.blocks.contains(&"model".to_string()));
    assert!(doc_entry.tags.contains(&"learning".to_string()));

    // 3. Lägg till allow-dup-förslag och godkänn
    let out_add_dup = Command::new(nordarch_bin())
        .args(["proposal", "add", "allow-dup", "SharedHelper", "--reason", "Medveten gräns"])
        .args(["--author", "agent", "--json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(
        out_add_dup.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_add_dup.stderr)
    );
    let dup_json: serde_json::Value = serde_json::from_slice(&out_add_dup.stdout).unwrap();
    let dup_id = dup_json["id"].as_str().expect("saknar dup proposal id");

    let out_app_dup = Command::new(nordarch_bin())
        .args(["drift", "approve", "--proposal", dup_id, "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(
        out_app_dup.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_app_dup.stderr)
    );
    let final_spec = load_arch_spec(&root.join("docs/arch.json")).unwrap();
    assert!(final_spec
        .rules
        .allow_duplicate_symbols
        .contains(&"SharedHelper".to_string()));
    assert!(!root.join(format!(".nordarch/proposals/{dup_id}.json")).exists());
}
