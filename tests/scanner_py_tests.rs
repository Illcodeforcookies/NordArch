use nordarch::scanner_py::scan_python_source;
use nordarch::schema::ReexportRef;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn extracts_absolute_relative_lazy_imports_and_ignores_future_and_strings() {
    let src = r#"
"""
import fake_in_docstring
from fake.mod import FakeSymbol
"""
from __future__ import annotations

# import fake_in_comment
import os
import northimprove.storage as st
from northimprove import gates
from northimprove.model import Compass, ExperimentNode as ExpNode
from . import validation as val_mod
from .validation import is_secret_filename
from ..core import helpers

MAX_ITEMS: int = 42
TITLE = "import not_an_import"

class Evaluator:
    pass

def run_check() -> None:
    # Lat import inuti funktion måste fångas
    from northimprove.git_ops import run_git
    return None

async def run_async_task() -> None:
    import json
"#;

    let res = scan_python_source("src/northimprove/runner.py", src)
        .expect("giltig Python-kod ska parsa rent");
    assert_eq!(res.path, "src/northimprove/runner.py");
    assert_eq!(res.language, "python");

    assert_eq!(
        res.imports,
        vec![
            "..core::helpers",
            ".::validation",
            ".validation::is_secret_filename",
            "json",
            "northimprove.git_ops::run_git",
            "northimprove.model::Compass",
            "northimprove.model::ExperimentNode",
            "northimprove.storage",
            "northimprove::gates",
            "os",
        ]
    );
    assert!(
        !res.imports.iter().any(|i| i.contains("__future__") || i.contains("fake") || i.contains("not_an_import")),
        "__future__, kommentarer och strängar får aldrig bli importer: {:?}",
        res.imports
    );

    assert_eq!(
        res.symbols,
        vec!["Evaluator", "MAX_ITEMS", "TITLE", "run_async_task", "run_check"]
    );
    assert!(res.reexports.is_empty());
}

#[test]
fn detects_reexports_via_dunder_all_explicit_alias_and_init_py() {
    let facade_src = r#"
from northimprove.validation import find_secret_content_hits, is_secret_filename as secret_check
from northimprove.compass_model import Compass
from northimprove.internal import helper_only
from northimprove.explicit import PublicThing as PublicThing
import northimprove.trace as trace_mod

__all__ = ["Compass", "find_secret_content_hits", "secret_check", "trace_mod"]
__all__ += ["LocalClass"]

class LocalClass:
    pass
"#;

    let res = scan_python_source("src/northimprove/model.py", facade_src).unwrap();
    assert_eq!(
        res.reexports,
        vec![
            ReexportRef {
                source: "northimprove.compass_model".into(),
                symbol: Some("Compass".into()),
                alias: None,
            },
            ReexportRef {
                source: "northimprove.explicit".into(),
                symbol: Some("PublicThing".into()),
                alias: None,
            },
            ReexportRef {
                source: "northimprove.trace".into(),
                symbol: None,
                alias: Some("trace_mod".into()),
            },
            ReexportRef {
                source: "northimprove.validation".into(),
                symbol: Some("find_secret_content_hits".into()),
                alias: None,
            },
            ReexportRef {
                source: "northimprove.validation".into(),
                symbol: Some("is_secret_filename".into()),
                alias: Some("secret_check".into()),
            },
        ]
    );

    // __init__.py utan __all__ återexporterar publika toppnivåimporter (ej privata _namn)
    // samt bevarar flera `import pkg.sub` med samma toppnamn
    let init_src = r#"
import pkg.alpha
import pkg.beta
from .model import Compass
from .validation import _private_helper
from .gates import *
"#;
    let init_res = scan_python_source("src/northimprove/__init__.py", init_src).unwrap();
    assert_eq!(
        init_res.reexports,
        vec![
            ReexportRef {
                source: ".gates".into(),
                symbol: Some("*".into()),
                alias: None,
            },
            ReexportRef {
                source: ".model".into(),
                symbol: Some("Compass".into()),
                alias: None,
            },
            ReexportRef {
                source: "pkg.alpha".into(),
                symbol: None,
                alias: Some("pkg".into()),
            },
            ReexportRef {
                source: "pkg.beta".into(),
                symbol: None,
                alias: Some("pkg".into()),
            },
        ]
    );
}

#[test]
fn parses_python_312_syntax_type_alias_generics_match_trystar_and_dunder_all_concat() {
    let src = r#"
from pkg.a import Alpha
from pkg.b import Beta

type Vector[T] = list[T]
_ = "anonym platshållare ska ej bli symbol"
__all__ = ["Alpha"] + ["Beta"]

class Box[T]:
    def __init__(self, item: T) -> None:
        self.item = item

def handle[T](val: T) -> str:
    match val:
        case int():
            from pkg.match_dep import parse_int
            return f"int: {parse_int(val)}"
        case _:
            try:
                return f"val: {val}"
            except* ValueError:
                from pkg.err_dep import recover
                return recover()
"#;

    let res = scan_python_source("src/py312_mod.py", src)
        .expect("Python 3.12-syntax (PEP 695, match, try/except*) ska parsa rent");
    assert_eq!(res.symbols, vec!["Box", "Vector", "handle"]);
    assert!(
        !res.symbols.iter().any(|s| s == "_"),
        "Anonym platshållare '_' får ej bli symbol"
    );
    assert!(res.imports.iter().any(|i| i == "pkg.match_dep::parse_int"));
    assert!(res.imports.iter().any(|i| i == "pkg.err_dep::recover"));
    assert_eq!(
        res.reexports,
        vec![
            ReexportRef {
                source: "pkg.a".into(),
                symbol: Some("Alpha".into()),
                alias: None,
            },
            ReexportRef {
                source: "pkg.b".into(),
                symbol: Some("Beta".into()),
                alias: None,
            },
        ]
    );
}

#[test]
fn handles_empty_file_utf8_bom_and_syntax_error_cleanly() {
    let empty = scan_python_source("src/empty.py", "").unwrap();
    assert!(empty.imports.is_empty());
    assert!(empty.symbols.is_empty());

    let bom_src = "\u{FEFF}# ÅÄÖ kommentar\ndef beräkna_värde() -> int:\n    return 1\n";
    let bom_res = scan_python_source("src/åäö.py", bom_src).unwrap();
    assert_eq!(bom_res.symbols, vec!["beräkna_värde"]);

    let broken = scan_python_source("src/broken.py", "def trasig(:\n    pass\n");
    assert!(broken.is_err(), "ogiltig Python-syntax måste ge ScanError");
}

#[test]
fn scans_real_northimprove_read_only_with_zero_parse_errors() {
    let pkg_dir = Path::new(r"D:\Projects\NorthImprove\src\northimprove");
    if !pkg_dir.is_dir() {
        return;
    }

    let mut py_files: Vec<_> = std::fs::read_dir(pkg_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("py"))
        .collect();
    py_files.sort();
    assert!(
        py_files.len() >= 23,
        "Förväntade minst 23 .py-filer i NorthImprove, hittade {}",
        py_files.len()
    );

    let mut model_reexport_sources = BTreeSet::new();
    let mut git_ops_reexport_sources = BTreeSet::new();
    let mut file_internal_deps: std::collections::BTreeMap<String, BTreeSet<String>> =
        std::collections::BTreeMap::new();

    for path in &py_files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let rel = format!("src/northimprove/{name}");
        let source = std::fs::read_to_string(path).unwrap();
        let scanned = scan_python_source(&rel, &source)
            .unwrap_or_else(|e| panic!("Parse-fel i riktiga {rel}: {e}"));

        let mut internal_mods = BTreeSet::new();
        for imp in &scanned.imports {
            let mod_part = imp.split("::").next().unwrap_or(imp);
            if mod_part.starts_with("northimprove.") {
                internal_mods.insert(mod_part.to_string());
            }
        }
        file_internal_deps.insert(name.clone(), internal_mods);

        if name == "model.py" {
            for r in &scanned.reexports {
                model_reexport_sources.insert(r.source.clone());
            }
            assert!(scanned.symbols.iter().any(|s| s == "RiverTestResult"));
        } else if name == "git_ops.py" {
            for r in &scanned.reexports {
                git_ops_reexport_sources.insert(r.source.clone());
            }
        }
    }

    assert!(
        model_reexport_sources.contains("northimprove.validation")
            && model_reexport_sources.contains("northimprove.compass_model"),
        "model.py måste fånga re-exporter från validation och compass_model: {:?}",
        model_reexport_sources
    );
    assert!(
        git_ops_reexport_sources.contains("northimprove.git_inspect"),
        "git_ops.py måste fånga re-exporter från git_inspect: {:?}",
        git_ops_reexport_sources
    );
    assert!(
        !git_ops_reexport_sources.contains("northimprove.model"),
        "git_ops.py importerar model men återexporterar det inte i __all__: {:?}",
        git_ops_reexport_sources
    );

    // Paritetskontroll mot centrala moduler i NorthImprove/tests/test_architecture.py (synkad 2026-12-19)
    let expected_sets: &[(&str, &[&str])] = &[
        ("validation.py", &[]),
        ("model.py", &["northimprove.arch_model", "northimprove.compass_model", "northimprove.validation"]),
        ("gates.py", &["northimprove.model"]),
        (
            "runner.py",
            &[
                "northimprove.arch_bridge",
                "northimprove.command_runner",
                "northimprove.gates",
                "northimprove.git_ops",
                "northimprove.model",
                "northimprove.storage",
            ],
        ),
        (
            "briefing.py",
            &[
                "northimprove.arch_bridge",
                "northimprove.eyes",
                "northimprove.incidents",
                "northimprove.memory",
                "northimprove.model",
                "northimprove.river_map",
                "northimprove.scorecard",
                "northimprove.storage",
                "northimprove.trace",
            ],
        ),
    ];
    for (file, expected) in expected_sets {
        let actual = file_internal_deps
            .get(*file)
            .unwrap_or_else(|| panic!("Saknar skannat resultat för {file}"));
        let exp_set: BTreeSet<String> = expected.iter().map(|s| (*s).to_string()).collect();
        assert_eq!(actual, &exp_set, "Avvikande interna beroenden i {file}");
    }
}

#[test]
fn parses_python_312_pep701_nested_fstrings_and_rejects_broken_ones() {
    let src = r#"from helper import _esc, fmt_item

def render(xs, d, w, color):
    checks_html = f'<div class="chips">{"".join(f"<span class=\"pill muted\">Krav: {_esc(c)}</span>" for c in xs)}</div>'
    reused = f"val={d["key"]}"
    multi = f"""{
        fmt_item(xs)  # kommentar inuti f-sträng
    }"""
    concat = f"a {color}" "b"
    dbg = f"{xs=}"
    spec = f"{w:{w}}"
    hash_in_str = f"{'#ff0000'}"
    return checks_html + reused + multi + concat + dbg + spec + hash_in_str

def after_render():
    return 1
"#;
    let res = scan_python_source("src/view.py", src).expect("PEP 701 f-strängar ska parsas rent");
    assert!(res.imports.contains(&"helper::_esc".to_string()));
    assert!(res.imports.contains(&"helper::fmt_item".to_string()));
    assert!(res.refs.iter().any(|r| r == "_esc" || r.ends_with("::_esc")), "refs: {:?}", res.refs);
    assert!(res.refs.iter().any(|r| r == "fmt_item" || r.ends_with("::fmt_item")), "refs: {:?}", res.refs);
    let after = res
        .contracts
        .iter()
        .find(|c| c.name == "after_render")
        .expect("after_render kontrakt");
    assert_eq!(after.line, 15, "radnummer ska bevaras exakt efter PEP 701-normalisering");

    for bad in ["x = f\"unclosed", "x = f\"{}\"", "x = f\"{1 +}\""] {
        assert!(
            scan_python_source("src/bad.py", bad).is_err(),
            "trasig f-sträng måste fortsätta ge fel: {bad}"
        );
    }
}
