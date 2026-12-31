mod common;

use common::{snapshot_tree, write_utf8, TempDirGuard};
use nordarch::analyzer::{
    compute_block_contracts_bundle, compute_brief_report, compute_refs_report,
    evaluate_architecture, generate_initial_arch, ContractUsageStatus,
};
use nordarch::scanner_cs::scan_csharp_source;
use nordarch::scanner_sql::{analyze_embedded_sql, scan_sql_source};
use nordarch::schema::{ArchSpec, ContractKind};
use nordarch::storage::{discover_init_inputs, load_or_scan_project};

#[test]
fn sql_scanner_parses_sqlite_and_postgres_ddl_dml_cycles_and_errors() {
    let init_sql = r#"
-- Projektregister i SQLite 3
CREATE TABLE IF NOT EXISTS projects (
    -- Unikt projekt-ID
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE layers (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_layers_project ON layers(project_id);

CREATE VIEW v_project_layers AS
SELECT p.id, p.name, l.title
FROM projects p
JOIN layers l ON l.project_id = p.id;

CREATE TRIGGER trg_layers_touch AFTER UPDATE ON layers
BEGIN
    UPDATE projects SET updated_at = 'now' WHERE id = NEW.project_id;
END;
"#;

    let res = scan_sql_source("sql/001_init.sql", init_sql).expect("SQLite DDL ska parsas rent");
    assert_eq!(res.language, "sql");
    assert!(res.imports.is_empty(), "Självdefinierade tabeller får ej ge självimport: {:?}", res.imports);
    let proj_tbl = res
        .contracts
        .iter()
        .find(|c| c.name == "projects" && c.kind == ContractKind::Table)
        .expect("projects-tabell ska hittas");
    assert_eq!(proj_tbl.doc.as_deref(), Some("Projektregister i SQLite 3"));
    assert_eq!(proj_tbl.members.len(), 3);
    assert_eq!(proj_tbl.members[0].doc.as_deref(), Some("Unikt projekt-ID"));
    assert!(res.contracts.iter().any(|c| c.name == "v_project_layers" && c.kind == ContractKind::View));
    assert!(res.contracts.iter().any(|c| c.name == "idx_layers_project" && c.kind == ContractKind::Index));
    assert!(res.contracts.iter().any(|c| c.name == "trg_layers_touch" && c.kind == ContractKind::Trigger));

    // PostgreSQL med schema-prefix, CTE, dollarsträng $$...$$ och ALTER TABLE
    let pg_sql = r#"
CREATE OR REPLACE FUNCTION public.bump_sync() RETURNS trigger AS $$
BEGIN
    /* nästlad /* pg */ kommentar */
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

WITH active AS (
    SELECT id FROM public.projects WHERE name <> 'drop table fake'
)
INSERT INTO public.sync_log(project_id)
SELECT id FROM active;

ALTER TABLE public.projects ADD COLUMN sync_tag TEXT;
"#;
    let pg_res = scan_sql_source("sql/002_pg.sql", pg_sql).expect("PostgreSQL DDL/DML ska parsas rent");
    assert!(pg_res.contracts.iter().any(|c| c.name == "bump_sync" && c.kind == ContractKind::Function));
    assert!(pg_res.imports.contains(&"sql_ref::projects".to_string()));
    assert!(pg_res.imports.contains(&"sql_ref::sync_log".to_string()));
    assert!(!pg_res.imports.contains(&"sql_ref::active".to_string()), "CTE får ej läcka som extern tabell");

    // Trasig SQL ska ge tydligt ScanError
    assert!(scan_sql_source("sql/broken_str.sql", "SELECT 'oavslutad FROM projects;").is_err());
    assert!(scan_sql_source("sql/broken_cmt.sql", "/* /* ej stängd */").is_err());
}

#[test]
fn embedded_sql_prose_filter_distinguishes_queries_from_normal_ui_strings() {
    assert!(!analyze_embedded_sql("Select an item from list").is_sql);
    assert!(!analyze_embedded_sql("Select 3 files from folder").is_sql);
    let q = analyze_embedded_sql("SELECT id, name FROM projects WHERE id = @id");
    assert!(q.is_sql);
    assert_eq!(q.table_refs, vec!["projects".to_string()]);
}

#[test]
fn csharp_sql_parameterized_passes_while_interpolation_concat_format_and_boundary_fail() {
    let dir = TempDirGuard::new("cs_sql");
    let root = dir.path();

    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "NcSqlTest", "languages": ["csharp", "sql"], "roots": ["src", "sql"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "sql_allowed_tags": ["storage"]
          },
          "zones": [
            { "id": "storage", "name": "Lagring", "layer": 0, "allowed_deps": [], "display": "bus" },
            { "id": "calc",    "name": "Kärna",   "layer": 1, "allowed_deps": ["storage"] },
            { "id": "ui",      "name": "UI",      "layer": 2, "allowed_deps": ["calc", "storage"] }
          ],
          "blocks": [
            { "id": "sql_schema",   "zone": "storage", "status": "active", "tags": ["storage"], "summary": "SQLite & PG schema", "paths": ["sql/**/*.sql"] },
            { "id": "storage_impl", "zone": "storage", "status": "active", "tags": ["storage"], "summary": "SQLite provider", "paths": ["src/Storage/*.cs"] },
            { "id": "calc_core",    "zone": "calc",    "status": "active", "tags": ["pure"],    "summary": "Beräkning", "paths": ["src/Calc/*.cs"] },
            { "id": "ui_views",     "zone": "ui",      "status": "active", "tags": ["ui"],      "summary": "Vy", "paths": ["src/Ui/*.cs"] }
          ]
        }"#,
    );

    write_utf8(
        &root.join("sql/001_init.sql"),
        "CREATE TABLE projects (id INTEGER PRIMARY KEY, name TEXT NOT NULL);\nCREATE INDEX idx_proj_name ON projects(name);\n",
    );
    write_utf8(
        &root.join("sql/002_alter.sql"),
        "ALTER TABLE projects ADD COLUMN notes TEXT;\n",
    );

    // 100 % säker parametriserad SQL + ofarlig kompileringstids-konkatenering + vanlig UI-sträng
    write_utf8(
        &root.join("src/Storage/SqliteProjectStorageProvider.cs"),
        r#"using Microsoft.Data.Sqlite;
namespace Nc.Storage {
    public class SqliteProjectStorageProvider {
        public string LoadName(SqliteConnection conn, long id) {
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "SELECT id, name " +
                              "FROM projects WHERE id = @id";
            cmd.Parameters.AddWithValue("@id", id);
            return $"Select {id} items from folder";
        }
    }
}
"#,
    );
    write_utf8(
        &root.join("src/Calc/PureMath.cs"),
        "namespace Nc.Calc { public static class PureMath { public static int Add(int a, int b) => a + b; } }\n",
    );
    write_utf8(
        &root.join("src/Ui/MainView.cs"),
        "namespace Demo.Ui { public class MainView { public string Title => \"DemoApp\"; } }\n",
    );

    let spec = ArchSpec::from_json_str(&std::fs::read_to_string(root.join("docs/arch.json")).unwrap()).unwrap();
    let snap_before = snapshot_tree(root);
    let observed = load_or_scan_project(root, &spec, None).unwrap();
    assert_eq!(snap_before, snapshot_tree(root));

    let clean = evaluate_architecture(&spec, &observed.files, true).unwrap();
    assert_eq!(clean.report.red_count, 0, "Säker SQL i storage får ej ge röda fel: {:?}", clean.report.findings);
    assert!(
        clean.file_edges.iter().any(|e| e.from == "src/Storage/SqliteProjectStorageProvider.cs" && e.to == "sql/001_init.sql"),
        "Saknar kant från C#-provider till 001_init.sql: {:?}",
        clean.file_edges
    );
    assert!(
        clean.file_edges.iter().any(|e| e.from == "sql/002_alter.sql" && e.to == "sql/001_init.sql"),
        "Saknar migrationskant 002_alter.sql -> 001_init.sql: {:?}",
        clean.file_edges
    );

    // compute_refs_report ska hitta både .sql-definitionen och C#- + SQL-anropen
    let refs = compute_refs_report(&clean, "projects", None).unwrap();
    assert_eq!(refs.definitions.len(), 1);
    assert!(refs.references.iter().any(|r| r.path == "src/Storage/SqliteProjectStorageProvider.cs"));
    assert!(refs.references.iter().any(|r| r.path == "sql/002_alter.sql"));

    // INDEX får ej flaggas som PossiblyUnused i kontraktsbunten
    let bundle = compute_block_contracts_bundle(&clean, "sql_schema", false).unwrap();
    let f0 = bundle.block.files.iter().find(|f| f.path == "sql/001_init.sql").unwrap();
    let idx_usage = f0.usages.iter().find(|u| u.name == "idx_proj_name").expect("idx_proj_name usage");
    assert_eq!(idx_usage.status, ContractUsageStatus::Entrypoint);

    // Osäker SQL (interpolering, +, string.Format) + otillåten DB-användning i Calc/UI ska ge röda fynd!
    let unsafe_cs = scan_csharp_source(
        "src/Storage/UnsafeQueries.cs",
        r#"using Npgsql;
namespace Nc.Storage {
    public class UnsafeQueries {
        public void Bad(string id) {
            var q1 = $"SELECT * FROM projects WHERE id = {id}";
            var q2 = "SELECT id, name FROM projects WHERE name = " + id;
            var q3 = string.Format("DELETE FROM projects WHERE id = {0}", id);
            var q4 = $$"""SELECT * FROM projects WHERE id = {{id}}""";
        }
    }
}
"#,
    )
    .unwrap();
    let bad_ui = scan_csharp_source(
        "src/Ui/LeakyView.cs",
        "using Microsoft.Data.Sqlite;\nnamespace Demo.Ui { public class LeakyView { private SqliteConnection _c; } }\n",
    )
    .unwrap();
    let bad_calc = scan_csharp_source(
        "src/Calc/LeakyCalc.cs",
        "namespace Nc.Calc { public class LeakyCalc { const string Q = \"DELETE FROM projects\"; } }\n",
    )
    .unwrap();

    let all_files = [observed.files, vec![unsafe_cs.into_observed(), bad_ui.into_observed(), bad_calc.into_observed()]].concat();
    let dirty = evaluate_architecture(&spec, &all_files, false).unwrap();
    let unsafe_hits: Vec<_> = dirty.report.findings.iter().filter(|f| f.rule == "unsafe_sql").collect();
    let boundary_hits: Vec<_> = dirty.report.findings.iter().filter(|f| f.rule == "sql_boundary").collect();
    assert_eq!(unsafe_hits.len(), 4, "Förväntade 4 osäkra SQL-träffar (interp, concat, format, raw-interp): {unsafe_hits:?}");
    assert_eq!(boundary_hits.len(), 2, "Förväntade sql_boundary i både Ui och Calc: {boundary_hits:?}");
    assert!(compute_brief_report(&clean, &[], "sql_schema").is_ok());

    // Init ska gruppera .sql-mapp som 1 block utan enfilsexplosion
    write_utf8(&root.join("sql/003_sync.sql"), "CREATE TABLE sync_jobs (id INTEGER PRIMARY KEY);\n");
    let disc = discover_init_inputs(root, None).unwrap();
    let init_spec = generate_initial_arch(&disc, true);
    let sql_blocks: Vec<_> = init_spec.blocks.iter().filter(|b| b.paths.iter().any(|p| p.contains(".sql"))).collect();
    assert_eq!(sql_blocks.len(), 1, "Alla .sql i samma mapp ska bli 1 block: {sql_blocks:?}");
}

#[test]
fn sql_foreign_key_cycle_between_two_files_is_caught_red() {
    let dir = TempDirGuard::new("sql_cyc");
    let root = dir.path();
    write_utf8(
        &root.join("docs/arch.json"),
        r#"{
          "schema_version": 1,
          "meta": { "project": "SqlCycle", "languages": ["sql"], "roots": ["sql"] },
          "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
          "zones": [{ "id": "storage", "name": "Lagring", "layer": 0, "allowed_deps": [] }],
          "blocks": [{ "id": "db", "zone": "storage", "status": "active", "tags": ["storage"], "summary": "DB", "paths": ["sql/*.sql"] }]
        }"#,
    );
    write_utf8(&root.join("sql/a.sql"), "CREATE TABLE tbl_a (id INT PRIMARY KEY, b_id INT REFERENCES tbl_b(id));\n");
    write_utf8(&root.join("sql/b.sql"), "CREATE TABLE tbl_b (id INT PRIMARY KEY, a_id INT REFERENCES tbl_a(id));\n");

    let spec = ArchSpec::from_json_str(&std::fs::read_to_string(root.join("docs/arch.json")).unwrap()).unwrap();
    let snap = load_or_scan_project(root, &spec, None).unwrap();
    let eval = evaluate_architecture(&spec, &snap.files, true).unwrap();
    assert!(eval.report.findings.iter().any(|f| f.rule == "cycle"), "Riktig FK-cirkel ska fångas: {:?}", eval.report.findings);
}

trait IntoObserved {
    fn into_observed(self) -> nordarch::schema::ObservedFile;
}

impl IntoObserved for nordarch::schema::ScanResult {
    fn into_observed(self) -> nordarch::schema::ObservedFile {
        nordarch::schema::ObservedFile {
            path: self.path,
            lines: 20,
            block_id: None,
            language: Some(self.language),
            size_bytes: 0,
            mtime_ns: 0,
            imports: self.imports,
            reexports: self.reexports,
            modules: self.modules,
            symbols: self.symbols,
            contracts: self.contracts,
            functions: self.functions,
            refs: self.refs,
            state_signals: self.state_signals,
            canonical_hits: Vec::new(),
            ignored_test_items: self.ignored_test_items,
            parse_error: None,
        }
    }
}
