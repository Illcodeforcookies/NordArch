use nordarch::analyzer::{
    check_path, compute_impact, evaluate_architecture, transitive_reduction,
};
use nordarch::scanner_py::scan_python_source;
use nordarch::scanner_rs::scan_rust_source;
use nordarch::schema::{ArchSpec, ObservedFile, Severity};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn py(path: &str, src: &str) -> ObservedFile {
    let s = scan_python_source(path, src).unwrap();
    ObservedFile {
        path: s.path,
        lines: src.lines().count(),
        language: Some("python".into()),
        imports: s.imports,
        reexports: s.reexports,
        symbols: s.symbols,
        ..ObservedFile::default()
    }
}

fn rs(path: &str, src: &str) -> ObservedFile {
    let s = scan_rust_source(path, src).unwrap();
    ObservedFile {
        path: s.path,
        lines: src.lines().count(),
        language: Some("rust".into()),
        imports: s.imports,
        reexports: s.reexports,
        modules: s.modules,
        symbols: s.symbols,
        ignored_test_items: s.ignored_test_items,
        ..ObservedFile::default()
    }
}

fn edge_py_spec() -> ArchSpec {
    ArchSpec::from_json_str(
        r#"{
          "schema_version": 1,
          "meta": { "project": "EdgePy", "languages": ["python"], "roots": ["src/pkg"] },
          "rules": {
            "max_file_lines": 600,
            "allow_cycles": false,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": [
              { "from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren logik." }
            ]
          },
          "zones": [
            { "id": "foundation", "name": "Bas", "layer": 0, "allowed_deps": [] },
            { "id": "analysis",   "name": "Analys", "layer": 1, "allowed_deps": ["foundation"] },
            { "id": "sandbox",    "name": "Sandlåda", "layer": 1, "allowed_deps": ["foundation", "analysis"] },
            { "id": "interface",  "name": "Gränssnitt", "layer": 2, "allowed_deps": ["foundation", "analysis", "sandbox"] }
          ],
          "blocks": [
            { "id": "model", "zone": "foundation", "status": "active", "tags": ["pure"],
              "summary": "Modell", "paths": ["src/pkg/__init__.py", "src/pkg/validation.py", "src/pkg/model.py", "src/pkg/trace.py"], "facade": "src/pkg/model.py" },
            { "id": "gates", "zone": "analysis", "status": "active", "tags": ["pure"],
              "summary": "Grind", "paths": ["src/pkg/gates.py"] },
            { "id": "runner", "zone": "sandbox", "status": "active", "tags": ["io"],
              "summary": "Körare", "paths": ["src/pkg/runner*.py"], "facade": "src/pkg/runner.py" },
            { "id": "briefing", "zone": "interface", "status": "active", "tags": ["io"],
              "summary": "Briefing", "paths": ["src/pkg/briefing.py"] },
            { "id": "planned_ui", "zone": "interface", "status": "planned", "tags": ["io"],
              "summary": "Planerad", "paths": ["src/pkg/planned_ui.py"] }
          ]
        }"#,
    )
    .unwrap()
}

#[test]
fn preserves_direct_edge_on_reexports_for_cycles_zone_tag_facade_and_wildcard() {
    let spec = edge_py_spec();

    // 1. Dold cirkel: gates -> model (re-export av validation) OCH model -> gates måste fångas!
    let files_cyc = vec![
        py("src/pkg/__init__.py", ""),
        py("src/pkg/validation.py", "def is_ok() -> bool:\n    return True\n"),
        py("src/pkg/model.py", "from pkg.validation import is_ok\nimport pkg.gates\n__all__ = ['is_ok']\n"),
        py("src/pkg/gates.py", "from pkg.model import is_ok\ndef run() -> bool:\n    return is_ok()\n"),
    ];
    let a_cyc = evaluate_architecture(&spec, &files_cyc, false).unwrap();
    assert!(
        a_cyc.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "cycle"),
        "Cirkel via re-export-mellanhand måste fångas: {:?}",
        a_cyc.report.findings
    );

    // 2. Mellanhand i förbjuden zon/tagg: gates [pure/analysis] importerar Compass via runner [io/sandbox] som re-exporterar från model
    let files_mid = vec![
        py("src/pkg/__init__.py", ""),
        py("src/pkg/model.py", "class Compass:\n    pass\n"),
        py("src/pkg/runner.py", "from pkg.model import Compass\n__all__ = ['Compass']\n"),
        py("src/pkg/gates.py", "from pkg.runner import Compass\n"),
    ];
    let a_mid = evaluate_architecture(&spec, &files_mid, false).unwrap();
    assert!(
        a_mid.report.findings.iter().any(|f| f.rule == "zone_dep" && f.path.as_deref() == Some("src/pkg/gates.py")),
        "Zonbrott mot re-export-mellanhand måste fångas: {:?}",
        a_mid.report.findings
    );
    assert!(
        a_mid.report.findings.iter().any(|f| f.rule == "forbid_tag_dep" && f.path.as_deref() == Some("src/pkg/gates.py")),
        "Taggbrott mot re-export-mellanhand måste fångas: {:?}",
        a_mid.report.findings
    );

    // 3. Fasadbrott via privat underfil som re-exporterar från model
    let files_fac = vec![
        py("src/pkg/__init__.py", ""),
        py("src/pkg/model.py", "class Compass:\n    pass\n"),
        py("src/pkg/runner_eval.py", "from pkg.model import Compass\n__all__ = ['Compass']\n"),
        py("src/pkg/runner.py", "from pkg.runner_eval import Compass\n__all__ = ['Compass']\n"),
        py("src/pkg/briefing.py", "from pkg.runner_eval import Compass\n"),
    ];
    let a_fac = evaluate_architecture(&spec, &files_fac, false).unwrap();
    assert!(
        a_fac.report.findings.iter().any(|f| f.rule == "facade_bypass" && f.path.as_deref() == Some("src/pkg/briefing.py")),
        "Fasadbrott via re-exporterande privat fil måste fångas: {:?}",
        a_fac.report.findings
    );

    // 4. Wildcard-import `from pkg.runner import *` bevarar direktkanten till runner.py
    let files_wild = vec![
        py("src/pkg/__init__.py", ""),
        py("src/pkg/model.py", "class Compass:\n    pass\n"),
        py("src/pkg/runner.py", "from pkg.model import Compass\n__all__ = ['Compass']\ndef local_fn() -> int:\n    return 1\n"),
        py("src/pkg/gates.py", "from pkg.runner import *\n"),
    ];
    let a_wild = evaluate_architecture(&spec, &files_wild, false).unwrap();
    assert!(
        a_wild.file_edges.iter().any(|e| e.from == "src/pkg/gates.py" && e.to == "src/pkg/runner.py"),
        "Wildcard-import måste behålla direktkant till runner.py: {:?}",
        a_wild.file_edges
    );
}

#[test]
fn transitive_reduction_preserves_reachability_on_graphs_with_cycles() {
    // A -> {B, C} där B <-> C
    let edges_in = vec![
        ("a".into(), "b".into()),
        ("a".into(), "c".into()),
        ("b".into(), "c".into()),
        ("c".into(), "b".into()),
    ];
    let tr_in = transitive_reduction(&edges_in);
    assert!(
        can_reach(&tr_in.reduced_edges, "a", "b") && can_reach(&tr_in.reduced_edges, "a", "c"),
        "A måste fortfarande nå både B och C efter reduktion: {:?}",
        tr_in
    );
    assert_eq!(tr_in.redundant_edges.len(), 1);

    // {A, B} -> C där A <-> B
    let edges_out = vec![
        ("a".into(), "b".into()),
        ("b".into(), "a".into()),
        ("a".into(), "c".into()),
        ("b".into(), "c".into()),
    ];
    let tr_out = transitive_reduction(&edges_out);
    assert!(
        can_reach(&tr_out.reduced_edges, "a", "c") && can_reach(&tr_out.reduced_edges, "b", "c"),
        "Både A och B måste fortfarande nå C efter reduktion: {:?}",
        tr_out
    );
    assert_eq!(tr_out.redundant_edges.len(), 1);
}

#[test]
fn resolvers_do_not_shadow_python_stdlib_or_external_rust_crates() {
    // Python stdlib `import trace` får INTE skuggas av `src/pkg/trace.py`
    let spec = edge_py_spec();
    let py_files = vec![
        py("src/pkg/__init__.py", ""),
        py("src/pkg/trace.py", "def my_trace() -> None:\n    pass\n"),
        py("src/pkg/model.py", "def ok() -> None:\n    pass\n"),
        py("src/pkg/gates.py", "import trace\nfrom pkg.model import ok\n"),
    ];
    let a_py = evaluate_architecture(&spec, &py_files, true).unwrap();
    assert!(
        !a_py.file_edges.iter().any(|e| e.from == "src/pkg/gates.py" && e.to == "src/pkg/trace.py"),
        "Python stdlib `import trace` får inte skuggas av src/pkg/trace.py: {:?}",
        a_py.file_edges
    );

    // Rust extern crate `use log::info;` i undermodul får INTE kopplas till toppmodul `src/log.rs`
    let rs_spec = ArchSpec::from_json_str(
        r#"{
          "schema_version": 1,
          "meta": { "project": "DemoRs", "languages": ["rust"], "roots": ["src"] },
          "rules": { "max_file_lines": 600, "allow_cycles": false, "unmapped_file_mode": "warn_quarantine" },
          "zones": [
            { "id": "core", "name": "Kärna", "layer": 0, "allowed_deps": [] },
            { "id": "app",  "name": "App",   "layer": 1, "allowed_deps": ["core"] }
          ],
          "blocks": [
            { "id": "log_mod", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Log", "paths": ["src/log.rs", "src/sub/**"] },
            { "id": "app_bin", "zone": "app",  "status": "active", "tags": ["io"],   "summary": "Bin", "paths": ["src/lib.rs", "src/main.rs"] }
          ]
        }"#,
    )
    .unwrap();
    let rs_files = vec![
        rs("src/lib.rs", "pub mod log;\npub mod sub;\n"),
        rs("src/main.rs", "mod log;\nfn main() {}\n"),
        rs("src/log.rs", "pub fn write_log() {}\n"),
        rs("src/sub/mod.rs", "use log::info;\npub fn work() { let _ = info; }\n"),
    ];
    let a_rs = evaluate_architecture(&rs_spec, &rs_files, true).unwrap();
    assert!(
        !a_rs.file_edges.iter().any(|e| e.from == "src/sub/mod.rs" && e.to == "src/log.rs"),
        "Extern crate `use log::info` i undermodul får inte kopplas till src/log.rs: {:?}",
        a_rs.file_edges
    );
}

#[test]
fn file_level_impact_and_path_consistency_and_500_node_scale() {
    let spec = edge_py_spec();
    let files = vec![
        py("src/pkg/__init__.py", ""),
        py("src/pkg/validation.py", "def unused_fn() -> int:\n    return 1\n"),
        py("src/pkg/model.py", "class Compass:\n    pass\n"),
        py("src/pkg/gates.py", "from pkg.model import Compass\n"),
        py("src/pkg/runner_eval.py", "def inner() -> int:\n    return 1\n"),
        py("src/pkg/runner.py", "from pkg.runner_eval import inner\nfrom pkg.gates import Compass\n"),
        py("src/pkg/briefing.py", "from pkg.runner import inner\n"),
        py("src/pkg/orphan.py", "x = 1\n"),
    ];
    let analysis = evaluate_architecture(&spec, &files, false).unwrap();

    // 1. Filnivå-impact på oanvänd fil i flerfilskloss (`model`): 0 falska anropare!
    let imp_unused = compute_impact(&analysis, "src/pkg/validation.py", Some(1)).unwrap();
    assert!(imp_unused.direct.is_empty(), "Oanvänd fil får ej ärva klossens anropare: {:?}", imp_unused);
    assert!(imp_unused.affected_files.is_empty());

    // 2. Filnivå-impact på privat fil (`runner_eval.py`): djup 1 ger bara `runner.py`
    let imp_priv = compute_impact(&analysis, "src/pkg/runner_eval.py", Some(1)).unwrap();
    assert_eq!(imp_priv.direct, vec!["src/pkg/runner.py".to_string()]);
    assert_eq!(imp_priv.affected_files, vec!["src/pkg/runner.py".to_string()]);

    // 3. `path` från omappad fil mot privat fil bakom fasad ger DENY facade_bypass och 0 falska Allowed via
    let p_unmapped = check_path(&analysis, "src/pkg/orphan.py", "src/pkg/runner_eval.py").unwrap();
    assert!(!p_unmapped.allowed);
    assert!(p_unmapped.reasons.iter().any(|r| r.rule == "facade_bypass"));
    assert!(p_unmapped.allowed_via.is_empty());

    // 4. `path` på intern filcirkel (runner_eval -> runner) ger DENY cycle och tomt allowed_via
    let p_internal = check_path(&analysis, "src/pkg/runner_eval.py", "src/pkg/runner.py").unwrap();
    assert!(!p_internal.allowed);
    assert!(p_internal.reasons.iter().any(|r| r.rule == "cycle"));
    assert!(p_internal.allowed_via.is_empty());

    // 5. `path` gates -> runner föreslår bara aktiva klossar (inte planned_ui) när aktiva finns
    let p_via = check_path(&analysis, "gates", "runner").unwrap();
    assert!(!p_via.allowed);
    assert!(p_via.allowed_via.contains(&"briefing".to_string()));
    assert!(!p_via.allowed_via.contains(&"planned_ui".to_string()));

    // 6. 500-noders syntetisk graf utan stack overflow och snabb transitiv reduktion
    let mut big_edges = Vec::with_capacity(998);
    for i in 0..499 {
        big_edges.push((format!("n{i:03}"), format!("n{:03}", i + 1)));
        if i + 2 < 500 {
            big_edges.push((format!("n{i:03}"), format!("n{:03}", i + 2)));
        }
    }
    let tr_big = transitive_reduction(&big_edges);
    assert_eq!(tr_big.reduced_edges.len(), 499);
    assert_eq!(tr_big.redundant_edges.len(), 498);
}

fn can_reach(edges: &[(String, String)], start: &str, goal: &str) -> bool {
    let mut adj: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (u, v) in edges {
        adj.entry(u.as_str()).or_default().insert(v.as_str());
    }
    let mut q = VecDeque::from([start]);
    let mut seen = BTreeSet::from([start]);
    while let Some(cur) = q.pop_front() {
        if cur == goal {
            return true;
        }
        if let Some(nbrs) = adj.get(cur) {
            for &n in nbrs {
                if seen.insert(n) {
                    q.push_back(n);
                }
            }
        }
    }
    false
}

#[test]
fn split_rust_crate_blocks_with_pub_use_in_lib_rs_produce_zero_false_cycles() {
    use nordarch::schema::{
        ArchSpec, BlockSpec, BlockStatus, MetaSpec, ModuleDecl, ObservedFile, ReexportRef,
        RulesSpec, UnmappedFileMode, ZoneSpec,
    };

    let spec = ArchSpec {
        schema_version: 1,
        includes: vec![],
        meta: MetaSpec {
            project: "SplitCrate".to_string(),
            languages: vec!["rust".to_string()],
            roots: vec!["crates/engine_world/src".to_string()],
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
            forbid_pure_implicit_state: false,
        },
        zones: vec![ZoneSpec {
            id: "world".to_string(),
            name: "Värld".to_string(),
            layer: 0,
            allowed_deps: vec![],
            display: None,
        }],
        blocks: vec![
            BlockSpec {
                id: "world_recipe".to_string(),
                zone: "world".to_string(),
                status: BlockStatus::Active,
                tags: vec!["pure".to_string()],
                summary: "Recept".to_string(),
                paths: vec!["crates/engine_world/src/biome.rs".to_string()],
                facade: None,
                symbols: vec!["Biome".to_string()],
            },
            BlockSpec {
                id: "world_nav".to_string(),
                zone: "world".to_string(),
                status: BlockStatus::Active,
                tags: vec!["pure".to_string()],
                summary: "Nav".to_string(),
                paths: vec!["crates/engine_world/src/bvh.rs".to_string()],
                facade: None,
                symbols: vec!["Bvh".to_string()],
            },
            BlockSpec {
                id: "world_core".to_string(),
                zone: "world".to_string(),
                status: BlockStatus::Active,
                tags: vec!["pure".to_string()],
                summary: "Kärna".to_string(),
                paths: vec!["crates/engine_world/src/**".to_string()],
                facade: None,
                symbols: vec!["World".to_string()],
            },
        ],
        flows: vec![],
        matrices: vec![],
        docs: vec![],
        canonical_blocks: vec![],
    };

    let files = vec![
        ObservedFile {
            path: "crates/engine_world/src/lib.rs".to_string(),
            lines: 10,
            language: Some("rust".to_string()),
            modules: vec![
                ModuleDecl { name: "biome".to_string(), is_pub: true, path_attr: None },
                ModuleDecl { name: "bvh".to_string(), is_pub: true, path_attr: None },
                ModuleDecl { name: "world".to_string(), is_pub: true, path_attr: None },
            ],
            reexports: vec![
                ReexportRef { source: "biome".to_string(), symbol: Some("Biome".to_string()), alias: None },
                ReexportRef { source: "bvh".to_string(), symbol: Some("Bvh".to_string()), alias: None },
                ReexportRef { source: "world".to_string(), symbol: Some("World".to_string()), alias: None },
            ],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "crates/engine_world/src/biome.rs".to_string(),
            lines: 30,
            language: Some("rust".to_string()),
            symbols: vec!["Biome".to_string()],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "crates/engine_world/src/bvh.rs".to_string(),
            lines: 30,
            language: Some("rust".to_string()),
            imports: vec!["crate::Biome".to_string()],
            symbols: vec!["Bvh".to_string()],
            ..ObservedFile::default()
        },
        ObservedFile {
            path: "crates/engine_world/src/world.rs".to_string(),
            lines: 40,
            language: Some("rust".to_string()),
            imports: vec!["crate::Biome".to_string(), "crate::Bvh".to_string()],
            symbols: vec!["World".to_string()],
            ..ObservedFile::default()
        },
    ];

    let analysis = evaluate_architecture(&spec, &files, true).expect("evaluate split crate");
    assert_eq!(analysis.cycles.len(), 0, "Fick falska cykler: {:?}", analysis.cycles);
    assert_eq!(analysis.report.red_count, 0, "Fick röda fynd: {:?}", analysis.report.findings);
    // world_nav (bvh.rs) använder crate::Biome -> world_recipe, INTE world_core (lib.rs)
    assert!(
        analysis.block_edges.iter().any(|e| e.from == "world_nav" && e.to == "world_recipe"),
        "Saknar kant world_nav -> world_recipe: {:?}",
        analysis.block_edges
    );
    assert!(
        !analysis.block_edges.iter().any(|e| e.from == "world_nav" && e.to == "world_core"),
        "Falsk intra-crate-kant via lib.rs till world_core: {:?}",
        analysis.block_edges
    );
}
