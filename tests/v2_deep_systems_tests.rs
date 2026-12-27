mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::agent_format::{
    estimate_tokens, format_dataflow, format_split, format_whatif, FormatOptions, OutputLang,
};
use nordarch::analyzer::{
    attach_flow_perf, compute_block_split, compute_dataflow_report, compute_flow_report,
    evaluate_architecture_full, simulate_whatif, WhatIfOp,
};
use nordarch::scanner_cs::{scan_axaml_source, scan_csharp_source};
use nordarch::scanner_sql::{analyze_embedded_sql, scan_sql_source};
use nordarch::schema::{ArchSpec, ObservedFile, PerfReport};
use nordarch::storage::{load_arch_spec, load_or_scan_project, load_perf_report};
use std::collections::BTreeMap;

fn eval_dir(dir: &TempDirGuard) -> (nordarch::analyzer::ArchitectureAnalysis, Vec<nordarch::schema::ObservedTestFile>) {
    let spec = load_arch_spec(&dir.path().join("docs/arch.json")).expect("load arch");
    let snap = load_or_scan_project(dir.path(), &spec, None).expect("scan project");
    let analysis =
        evaluate_architecture_full(&spec, &snap.files, &snap.docs, &snap.unindexed_docs, false)
            .expect("evaluate");
    (analysis, snap.test_files)
}

#[test]
fn whatif_move_block_introduces_and_resolves_zone_violations_without_disk_changes() {
    let tmp = TempDirGuard::new("whatif_move");
    let r = tmp.path();
    write_utf8(
        &r.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": { "project": "WhatIfDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [
    { "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] },
    { "id": "service", "name": "Service", "layer": 1, "allowed_deps": ["core"] },
    { "id": "ui", "name": "UI", "layer": 2, "allowed_deps": ["service"] }
  ],
  "blocks": [
    { "id": "math", "zone": "core", "status": "active", "summary": "Math", "paths": ["src/math.rs"], "facade": "src/math.rs" },
    { "id": "svc", "zone": "service", "status": "active", "summary": "Service", "paths": ["src/svc.rs"], "facade": "src/svc.rs" },
    { "id": "view", "zone": "ui", "status": "active", "summary": "View", "paths": ["src/view.rs"], "facade": "src/view.rs" }
  ]
}"#,
    );
    write_utf8(&r.join("src/math.rs"), "pub fn calc_tax(x: i32) -> i32 { x * 2 }\n");
    write_utf8(
        &r.join("src/svc.rs"),
        "use crate::math::calc_tax;\npub fn quote(x: i32) -> i32 { calc_tax(x) }\n",
    );
    write_utf8(
        &r.join("src/view.rs"),
        "use crate::svc::quote;\npub fn render(x: i32) -> i32 { quote(x) }\n",
    );
    write_utf8(
        &r.join("tests/svc_test.rs"),
        "use svc::quote;\nfn test_quote() { let _ = quote(2); }\n",
    );

    let before_tree = snapshot_tree(r);
    let (analysis, test_files) = eval_dir(&tmp);
    assert_eq!(analysis.report.red_count, 0);
    assert!(analysis.file_edges.iter().any(|e| e.from == "src/svc.rs" && e.to == "src/math.rs"));

    // Flytta math (core) till ui -> svc(service) -> math(ui) blir otillåtet zonbrott!
    let rep_bad = simulate_whatif(
        &analysis,
        &test_files,
        &WhatIfOp::MoveBlock {
            block: "math".to_string(),
            to_zone: "ui".to_string(),
        },
    )
    .expect("simulate move bad");
    assert!(!rep_bad.ok);
    assert!(rep_bad.delta_red > 0);
    assert!(rep_bad.new_findings.iter().any(|f| f.contains("zone_dep")));
    assert!(rep_bad.affected_blocks.contains(&"math".to_string()));
    assert!(rep_bad.affected_blocks.contains(&"svc".to_string()));
    assert!(rep_bad.affected_tests.contains(&"tests/svc_test.rs".to_string()));

    // Verifiera låsta JSON-nycklar.
    let val: serde_json::Value = serde_json::to_value(&rep_bad).unwrap();
    for key in ["ok", "summary", "delta_red", "delta_yellow", "new_findings", "resolved_findings", "affected_blocks", "affected_tests", "new_cycles"] {
        assert!(val.get(key).is_some(), "Saknar JSON-nyckel '{key}' i WhatIfReport");
    }

    // Skapa en trasig analys (math felaktigt i ui) och flytta tillbaka math till core -> löser zonbrottet!
    let mut broken_spec = analysis.spec.clone();
    broken_spec.blocks.iter_mut().find(|b| b.id == "math").unwrap().zone = "ui".to_string();
    let broken_analysis = evaluate_architecture_full(&broken_spec, &analysis.files, &analysis.docs, &[], false).unwrap();
    assert!(broken_analysis.report.red_count > 0);

    let rep_fix = simulate_whatif(
        &broken_analysis,
        &test_files,
        &WhatIfOp::MoveBlock { block: "math".to_string(), to_zone: "core".to_string() },
    )
    .expect("simulate move fix");
    assert!(rep_fix.ok);
    assert!(rep_fix.delta_red < 0);
    assert!(rep_fix.resolved_findings.iter().any(|f| f.contains("zone_dep")));
    assert_eq!(snapshot_tree(r), before_tree, "simulate_whatif får aldrig skriva till disk");

    let sv = format_whatif(&rep_bad, &FormatOptions { max_tokens: 180, json: false, lang: OutputLang::Sv });
    assert!(sv.contains("TÄNK OM") && estimate_tokens(&sv) <= 180);
    let en = format_whatif(&rep_bad, &FormatOptions { max_tokens: 180, json: false, lang: OutputLang::En });
    assert!(en.contains("WHATIF") && estimate_tokens(&en) <= 180);
}

#[test]
fn whatif_add_edge_detects_new_cycle_and_errors_on_unknown_block() {
    let tmp = TempDirGuard::new("whatif_edge");
    let r = tmp.path();
    write_utf8(
        &r.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": { "project": "CycleSim", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "alpha", "zone": "core", "status": "active", "summary": "A", "paths": ["src/alpha.rs"], "facade": "src/alpha.rs" },
    { "id": "beta", "zone": "core", "status": "active", "summary": "B", "paths": ["src/beta.rs"], "facade": "src/beta.rs" }
  ]
}"#,
    );
    write_utf8(
        &r.join("src/alpha.rs"),
        "pub fn a_fn() -> i32 { crate::beta::b_fn() }\n",
    );
    write_utf8(&r.join("src/beta.rs"), "pub fn b_fn() -> i32 { 1 }\n");

    let (analysis, test_files) = eval_dir(&tmp);
    assert_eq!(analysis.report.red_count, 0);

    let rep = simulate_whatif(
        &analysis,
        &test_files,
        &WhatIfOp::AddEdge {
            from: "beta".to_string(),
            to: "alpha".to_string(),
        },
    )
    .expect("simulate add edge");
    assert!(!rep.ok);
    assert!(rep.delta_red > 0);
    assert!(!rep.new_cycles.is_empty(), "Förväntade ny cirkel: {rep:?}");
    assert!(rep.affected_blocks.contains(&"alpha".to_string()));
    assert!(rep.affected_blocks.contains(&"beta".to_string()));

    assert!(simulate_whatif(
        &analysis,
        &test_files,
        &WhatIfOp::AddEdge {
            from: "missing".to_string(),
            to: "alpha".to_string(),
        },
    )
    .is_err());
    assert!(simulate_whatif(
        &analysis,
        &test_files,
        &WhatIfOp::MoveBlock {
            block: "alpha".to_string(),
            to_zone: "no_such_zone".to_string(),
        },
    )
    .is_err());
}

#[test]
fn block_split_finds_min_cut_for_two_and_three_groups_deterministically() {
    let tmp = TempDirGuard::new("split_demo");
    let r = tmp.path();
    write_utf8(
        &r.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": { "project": "SplitDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": true, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "big", "zone": "core", "status": "active", "summary": "Big", "paths": ["src/big/*.rs"] },
    { "id": "tiny", "zone": "core", "status": "active", "summary": "Tiny", "paths": ["src/tiny.rs"] }
  ]
}"#,
    );
    // Kluster A (alpha_*), B (beta_*), C (gamma_*) tätt internt kopplade med 1 brokant per par.
    write_utf8(&r.join("src/big/alpha_1.rs"), "use crate::big::alpha_2; use crate::big::alpha_3; use crate::big::beta_1;\n");
    write_utf8(&r.join("src/big/alpha_2.rs"), "use crate::big::alpha_1; use crate::big::alpha_3;\n");
    write_utf8(&r.join("src/big/alpha_3.rs"), "use crate::big::alpha_1; use crate::big::alpha_2;\n");

    write_utf8(&r.join("src/big/beta_1.rs"), "use crate::big::beta_2; use crate::big::beta_3; use crate::big::gamma_1;\n");
    write_utf8(&r.join("src/big/beta_2.rs"), "use crate::big::beta_1; use crate::big::beta_3;\n");
    write_utf8(&r.join("src/big/beta_3.rs"), "use crate::big::beta_1; use crate::big::beta_2;\n");

    write_utf8(&r.join("src/big/gamma_1.rs"), "use crate::big::gamma_2; use crate::big::gamma_3;\n");
    write_utf8(&r.join("src/big/gamma_2.rs"), "use crate::big::gamma_1; use crate::big::gamma_3;\n");
    write_utf8(&r.join("src/big/gamma_3.rs"), "use crate::big::gamma_1; use crate::big::gamma_2;\n");

    write_utf8(&r.join("src/tiny.rs"), "pub fn one() {}\n");

    let (analysis, _) = eval_dir(&tmp);

    // 2 grupper (klampas även från 1 -> 2): exakt 1 brokant ska klippas!
    let s2 = compute_block_split(&analysis, "big", 1).expect("split 2");
    assert!(s2.can_split);
    assert!(s2.reason.is_none());
    assert_eq!(s2.file_count, 9);
    assert_eq!(s2.groups.len(), 2);
    assert_eq!(s2.cut_edges, 1, "Förväntade min-cut == 1 brokant: {s2:?}");
    let internal_sum_2: usize = s2.groups.iter().map(|g| g.internal_edges).sum();
    assert_eq!(internal_sum_2 + s2.cut_edges, s2.total_internal_edges);

    // 3 grupper: ska dela exakt i alpha/beta/gamma med totalt 2 klippta kanter!
    let s3a = compute_block_split(&analysis, "big", 3).expect("split 3a");
    let s3b = compute_block_split(&analysis, "big", 3).expect("split 3b");
    assert_eq!(serde_json::to_string(&s3a).unwrap(), serde_json::to_string(&s3b).unwrap());
    assert_eq!(s3a.groups.len(), 3);
    assert_eq!(s3a.cut_edges, 2, "Förväntade exakt 2 brokanter för 3 kluster: {s3a:?}");
    let names: Vec<&str> = s3a.groups.iter().map(|g| g.suggested_name.as_str()).collect();
    assert_eq!(names, vec!["alpha", "beta", "gamma"]);

    // Klampning till max 4
    let s_max = compute_block_split(&analysis, "big", 99).expect("split clamped 4");
    assert_eq!(s_max.groups.len(), 4);

    // Låsta JSON-nycklar inkl. null `reason`
    let val: serde_json::Value = serde_json::to_value(&s3a).unwrap();
    for key in ["block_id", "file_count", "can_split", "reason", "cut_edges", "total_internal_edges", "groups"] {
        assert!(val.get(key).is_some(), "Saknar JSON-nyckel '{key}' i SplitReport");
    }

    // < 2 filer -> can_split: false
    let s_tiny = compute_block_split(&analysis, "tiny", 2).expect("split tiny");
    assert!(!s_tiny.can_split && s_tiny.reason.is_some() && s_tiny.groups.is_empty());

    let sv = format_split(&s3a, &FormatOptions { max_tokens: 200, json: false, lang: OutputLang::Sv });
    assert!(sv.contains("KLYV big"));
    let en = format_split(&s_tiny, &FormatOptions { max_tokens: 120, json: false, lang: OutputLang::En });
    assert!(en.contains("SPLIT tiny"));
}

#[test]
fn sql_read_write_and_dataflow_detect_multi_writer_across_sql_and_csharp() {
    let embedded_del = analyze_embedded_sql("DELETE FROM invoices WHERE id = @id");
    assert!(embedded_del.is_sql);
    assert!(embedded_del.write_tables.contains(&"invoices".to_string()));
    assert!(!embedded_del.read_tables.contains(&"invoices".to_string()));

    let embedded_cte = analyze_embedded_sql(
        "WITH active AS (SELECT id FROM accounts) INSERT INTO audit_log(acc_id) SELECT id FROM active",
    );
    assert!(embedded_cte.is_sql);
    assert_eq!(embedded_cte.read_tables, vec!["accounts".to_string()]);
    assert_eq!(embedded_cte.write_tables, vec!["audit_log".to_string()]);

    let sql_res = scan_sql_source(
        "sql/002_ops.sql",
        r#"
WITH tmp AS (SELECT id FROM orders)
SELECT t.id FROM tmp t JOIN customers c ON c.id = t.id;
REPLACE INTO orders(id) VALUES (1);
UPDATE orders SET status = 'done';
DELETE FROM sessions WHERE expired = 1;
ALTER TABLE invoices ADD COLUMN memo TEXT;
DROP TABLE legacy_cache;
TRUNCATE events;
"#,
    )
    .expect("scan sql");
    assert!(sql_res.imports.contains(&"sql_ref::orders".to_string()));
    assert!(sql_res.imports.contains(&"sql_read::orders".to_string()));
    assert!(sql_res.imports.contains(&"sql_read::customers".to_string()));
    assert!(!sql_res.imports.contains(&"sql_read::tmp".to_string()));
    assert!(sql_res.imports.contains(&"sql_write::orders".to_string()));
    assert!(sql_res.imports.contains(&"sql_write::sessions".to_string()));
    assert!(sql_res.imports.contains(&"sql_write::invoices".to_string()));
    assert!(sql_res.imports.contains(&"sql_write::legacy_cache".to_string()));
    assert!(sql_res.imports.contains(&"sql_write::events".to_string()));

    let cs_writer = scan_csharp_source(
        "src/Sync/OrderSync.cs",
        r#"using Microsoft.Data.Sqlite;
namespace Demo.Sync {
    public class OrderSync {
        public void Push() {
            const string sql = "INSERT INTO orders(id) VALUES (@id)";
            const string rd = "SELECT id FROM customers WHERE id = @id";
        }
    }
}
"#,
    )
    .expect("scan cs writer");
    assert!(cs_writer.imports.contains(&"sql_write::orders".to_string()));
    assert!(cs_writer.imports.contains(&"sql_read::customers".to_string()));

    let spec = ArchSpec::from_json_str(
        r#"{
  "schema_version": 1,
  "meta": { "project": "DfDemo", "languages": ["sql", "csharp"], "roots": ["sql", "src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine", "sql_allowed_tags": ["storage"] },
  "zones": [{ "id": "storage", "name": "Storage", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "repo_sql", "zone": "storage", "status": "active", "tags": ["storage"], "summary": "SQL ops", "paths": ["sql/*.sql"] },
    { "id": "sync_job", "zone": "storage", "status": "active", "tags": ["storage"], "summary": "Sync", "paths": ["src/Sync/*.cs"] }
  ]
}"#,
    )
    .unwrap();

    let obs_sql = ObservedFile {
        path: sql_res.path,
        lines: 20,
        block_id: None,
        language: Some(sql_res.language),
        imports: sql_res.imports,
        refs: sql_res.refs,
        contracts: sql_res.contracts,
        modules: sql_res.modules,
        symbols: sql_res.symbols,
        ..ObservedFile::default()
    };
    let obs_cs = ObservedFile {
        path: cs_writer.path,
        lines: 15,
        block_id: None,
        language: Some(cs_writer.language),
        imports: cs_writer.imports,
        refs: cs_writer.refs,
        contracts: cs_writer.contracts,
        modules: cs_writer.modules,
        symbols: cs_writer.symbols,
        ..ObservedFile::default()
    };
    let analysis = evaluate_architecture_full(&spec, &[obs_sql, obs_cs], &[], &[], false).unwrap();
    let df = compute_dataflow_report(&analysis);

    let orders = df.tables.iter().find(|t| t.table == "orders").expect("orders entry");
    assert!(orders.multi_writer);
    assert_eq!(orders.writers, vec!["repo_sql", "sync_job"]);
    assert_eq!(orders.readers, vec!["repo_sql"]);

    let customers = df
        .tables
        .iter()
        .find(|t| t.table == "customers")
        .expect("customers entry");
    assert!(!customers.multi_writer);
    assert!(customers.writers.is_empty());
    assert_eq!(customers.readers, vec!["repo_sql", "sync_job"]);

    let formatted = format_dataflow(&df, &FormatOptions { max_tokens: 240, json: false, lang: OutputLang::Sv });
    assert!(formatted.contains("FLERA SKRIVARE"));
}

#[test]
fn axaml_bindings_classify_ok_missing_and_unknown_type_without_false_red_errors() {
    let vm_cs = scan_csharp_source(
        "src/Ui/MainViewModel.cs",
        r#"namespace Demo.Ui {
    public class MainViewModel {
        public string Title { get; set; } = "";
        public int Count { get; set; }
    }
}
"#,
    )
    .expect("scan vm");

    let view_ok_missing = scan_axaml_source(
        "src/Ui/MainView.axaml",
        r#"<UserControl xmlns="https://github.com/avaloniaui"
             xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
             xmlns:vm="using:Demo.Ui"
             x:DataType="vm:MainViewModel">
  <StackPanel>
    <TextBlock Text="{Binding Title}" />
    <TextBlock Text="{CompiledBinding Count, Mode=OneWay}" />
    <TextBlock Text="{ReflectionBinding MissingProp}" />
  </StackPanel>
</UserControl>
"#,
    )
    .expect("scan axaml");
    assert!(view_ok_missing.imports.contains(&"axaml_binding::MainViewModel::Title".to_string()));
    assert!(view_ok_missing.imports.contains(&"axaml_binding::MainViewModel::Count".to_string()));
    assert!(view_ok_missing.imports.contains(&"axaml_binding::MainViewModel::MissingProp".to_string()));
    assert!(view_ok_missing.refs.contains(&"Title".to_string()));

    let view_unknown = scan_axaml_source(
        "src/Ui/GhostView.axaml",
        r#"<UserControl xmlns="https://github.com/avaloniaui"
             xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
             x:DataType="vm:GhostViewModel">
  <TextBlock Text="{Binding Anything}" />
</UserControl>
"#,
    )
    .expect("scan ghost axaml");

    let spec = ArchSpec::from_json_str(
        r#"{
  "schema_version": 1,
  "meta": { "project": "AxamlDemo", "languages": ["csharp"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "ui", "name": "UI", "layer": 0, "allowed_deps": [] }],
  "blocks": [{ "id": "views", "zone": "ui", "status": "active", "tags": ["ui"], "summary": "Views", "paths": ["src/Ui/*"] }]
}"#,
    )
    .unwrap();

    let to_obs = |sr: nordarch::schema::ScanResult| ObservedFile {
        path: sr.path,
        lines: 12,
        block_id: None,
        language: Some(sr.language),
        imports: sr.imports,
        refs: sr.refs,
        contracts: sr.contracts,
        modules: sr.modules,
        symbols: sr.symbols,
        ..ObservedFile::default()
    };
    let analysis = evaluate_architecture_full(
        &spec,
        &[to_obs(vm_cs), to_obs(view_ok_missing), to_obs(view_unknown)],
        &[],
        &[],
        false,
    )
    .unwrap();
    assert_eq!(analysis.report.red_count, 0, "AXAML-bindningstips får ej ge röda fel");

    let df = compute_dataflow_report(&analysis);
    let statuses: BTreeMap<(String, String), String> = df
        .axaml_bindings
        .iter()
        .map(|b| ((b.data_type.clone(), b.property.clone()), b.status.clone()))
        .collect();
    assert_eq!(statuses.get(&("MainViewModel".to_string(), "Title".to_string())).map(String::as_str), Some("ok"));
    assert_eq!(statuses.get(&("MainViewModel".to_string(), "Count".to_string())).map(String::as_str), Some("ok"));
    assert_eq!(statuses.get(&("MainViewModel".to_string(), "MissingProp".to_string())).map(String::as_str), Some("missing"));
    assert_eq!(statuses.get(&("GhostViewModel".to_string(), "Anything".to_string())).map(String::as_str), Some("unknown_type"));
}

#[test]
fn storage_perf_loads_optional_file_and_attaches_actual_timings_to_flows() {
    let tmp = TempDirGuard::new("perf_demo");
    let r = tmp.path();
    write_utf8(
        &r.join("docs/arch.json"),
        r#"{
  "schema_version": 1,
  "meta": { "project": "PerfDemo", "languages": ["rust"], "roots": ["src"] },
  "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
  "zones": [{ "id": "core", "name": "Core", "layer": 0, "allowed_deps": [] }],
  "blocks": [
    { "id": "step_a", "zone": "core", "status": "active", "summary": "A", "paths": ["src/a.rs"] },
    { "id": "step_b", "zone": "core", "status": "active", "summary": "B", "paths": ["src/b.rs"] }
  ],
  "flows": [
    {
      "id": "fast_flow",
      "name": "Fast",
      "trigger": "run fast",
      "budget_ms": 100,
      "steps": [
        { "block": "step_a", "action": "Read", "budget_ms": 40 },
        { "block": "step_b", "action": "Compute", "budget_ms": 60 }
      ]
    },
    {
      "id": "slow_flow",
      "name": "Slow",
      "trigger": "run slow",
      "budget_ms": 50,
      "steps": [
        { "block": "step_a", "action": "Read", "budget_ms": 20 },
        { "block": "step_b", "action": "Compute", "budget_ms": 30 }
      ]
    }
  ]
}"#,
    );
    write_utf8(&r.join("src/a.rs"), "pub fn a() {}\n");
    write_utf8(&r.join("src/b.rs"), "pub fn b() {}\n");

    // Saknad .nordarch/perf.json -> Ok(None)
    assert_eq!(load_perf_report(r).expect("missing perf"), None);

    let (analysis, _) = eval_dir(&tmp);
    let mut flow_rep = compute_flow_report(&analysis, None).expect("flow report");
    let raw_json = serde_json::to_string(&flow_rep).unwrap();
    assert!(!raw_json.contains("actual_ms"));
    assert!(!raw_json.contains("actual_total_ms"));
    assert!(!raw_json.contains("actual_over_budget"));

    write_utf8(
        &r.join(".nordarch/perf.json"),
        r#"{
  "schema_version": 1,
  "recorded_at": "2026-12-27T14:00:00Z",
  "flows": {
    "fast_flow": { "total_ms": 75.5, "steps_ms": [25.0, 50.5] },
    "slow_flow": { "by_block_ms": { "step_a": 30.0, "step_b": 42.5 } }
  }
}"#,
    );
    let perf: PerfReport = load_perf_report(r).expect("load perf").expect("some perf");
    attach_flow_perf(&mut flow_rep, &perf);

    let fast = flow_rep.flows.iter().find(|f| f.id == "fast_flow").unwrap();
    assert_eq!(fast.actual_total_ms, Some(75.5));
    assert!(!fast.actual_over_budget);
    assert_eq!(fast.steps[0].actual_ms, Some(25.0));
    assert_eq!(fast.steps[1].actual_ms, Some(50.5));

    let slow = flow_rep.flows.iter().find(|f| f.id == "slow_flow").unwrap();
    assert_eq!(slow.actual_total_ms, Some(72.5));
    assert!(slow.actual_over_budget);
    assert_eq!(slow.steps[0].actual_ms, Some(30.0));
    assert_eq!(slow.steps[1].actual_ms, Some(42.5));
}
