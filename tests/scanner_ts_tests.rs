use nordarch::analyzer::evaluate_architecture;
use nordarch::scanner_ts::scan_ts_source;
use nordarch::schema::{ArchSpec, ObservedFile, ReexportRef, Severity};

fn ts_file(path: &str, src: &str) -> ObservedFile {
    let scanned = scan_ts_source(path, src).expect("giltig TS/JS-kod i test");
    ObservedFile {
        path: scanned.path,
        lines: src.lines().count(),
        block_id: None,
        language: Some(scanned.language),
        imports: scanned.imports,
        reexports: scanned.reexports,
        modules: scanned.modules,
        symbols: scanned.symbols,
        ignored_test_items: scanned.ignored_test_items,
        ..ObservedFile::default()
    }
}

#[test]
fn ts_and_js_scanner_extracts_esm_cjs_dynamic_barrels_and_rejects_broken_syntax() {
    let ts_src = r#"
// Kommentar med falsk import "./fake";
import DefaultThing, { alpha, beta as betaAlias } from "./mod_a.js";
import type { MyType } from "@/shared/types";
import * as utils from "../utils";
import "./polyfill";
import legacy = require("./legacy_cjs");

export { gamma, delta as deltaOut } from "./re_src";
export * from "./star_src";
export * as nsOut from "./ns_src";

export function buildView(x: MyType): number {
  const s = "import './in_string'; require('./in_string_cjs');";
  const cjs = require("./runtime_req");
  const dyn = import("./lazy_chunk");
  const ignoredDyn = import(dynamicVarName);
  void s; void cjs; void dyn; void ignoredDyn; void DefaultThing; void alpha; void betaAlias; void utils; void legacy;
  return 1;
}

export class ViewModel {}
export interface ViewProps { title: string; }
export type ViewId = string;
export enum ViewMode { Fast, Slow }
const privateHelper = () => 42;
export default privateHelper;
"#;

    let res = scan_ts_source("src/ui/App.tsx", ts_src).expect("TSX ska parsa");
    assert_eq!(res.language, "typescript");
    assert!(res.imports.contains(&"./mod_a.js::default".to_string()));
    assert!(res.imports.contains(&"./mod_a.js::alpha".to_string()));
    assert!(res.imports.contains(&"./mod_a.js::beta".to_string()));
    assert!(res.imports.contains(&"@/shared/types::MyType".to_string()));
    assert!(res.imports.contains(&"../utils".to_string()));
    assert!(res.imports.contains(&"./polyfill".to_string()));
    assert!(res.imports.contains(&"./legacy_cjs".to_string()));
    assert!(res.imports.contains(&"./runtime_req".to_string()));
    assert!(res.imports.contains(&"./lazy_chunk".to_string()));
    assert!(!res.imports.iter().any(|i| i.contains("fake") || i.contains("in_string")));

    assert!(res.reexports.contains(&ReexportRef {
        source: "./re_src".into(),
        symbol: Some("gamma".into()),
        alias: None,
    }));
    assert!(res.reexports.contains(&ReexportRef {
        source: "./re_src".into(),
        symbol: Some("delta".into()),
        alias: Some("deltaOut".into()),
    }));
    assert!(res.reexports.contains(&ReexportRef {
        source: "./star_src".into(),
        symbol: Some("*".into()),
        alias: None,
    }));
    assert!(res.reexports.contains(&ReexportRef {
        source: "./ns_src".into(),
        symbol: Some("*".into()),
        alias: Some("nsOut".into()),
    }));
    assert!(res.symbols.contains(&"buildView".to_string()));
    assert!(res.symbols.contains(&"ViewModel".to_string()));
    assert!(res.symbols.contains(&"ViewProps".to_string()));
    assert!(res.symbols.contains(&"ViewId".to_string()));
    assert!(res.symbols.contains(&"ViewMode".to_string()));
    assert!(res.symbols.contains(&"default".to_string()));

    // 2-stegs barrel + CommonJS exports + andra filändelser
    let barrel_2step = scan_ts_source(
        "src/barrel.mts",
        "import { secretOp as localOp } from './secret.cjs';\nexport { localOp as publicOp };\n",
    )
    .unwrap();
    assert_eq!(barrel_2step.language, "typescript");
    assert!(barrel_2step.reexports.contains(&ReexportRef {
        source: "./secret.cjs".into(),
        symbol: Some("secretOp".into()),
        alias: Some("publicOp".into()),
    }));

    for (ext_path, expected_lang) in [
        ("src/a.js", "javascript"),
        ("src/b.jsx", "javascript"),
        ("src/c.mjs", "javascript"),
        ("src/d.cjs", "javascript"),
        ("src/e.cts", "typescript"),
    ] {
        let ok = scan_ts_source(ext_path, "const x = require('./dep'); module.exports = { x };").unwrap();
        assert_eq!(ok.language, expected_lang);
        assert!(ok.imports.contains(&"./dep".to_string()));
        assert!(ok.symbols.contains(&"x".to_string()));
    }

    assert!(scan_ts_source("src/broken.ts", "export function oops( { return 1; }").is_err());
    assert!(scan_ts_source("src/broken.js", "const a = ;").is_err());
}

#[test]
fn ts_architecture_resolves_js_to_ts_alias_barrels_and_catches_backdoors_cycles_and_facade() {
    let raw = r#"{
      "schema_version": 1,
      "meta": { "project": "DemoTs", "languages": ["typescript", "javascript"], "roots": ["src"] },
      "rules": {
        "max_file_lines": 600,
        "allow_cycles": false,
        "unmapped_file_mode": "warn_quarantine",
        "forbid_tag_deps": [
          { "from_tag": "pure", "to_tags": ["io"], "reason": "Ren TS-kärna får ej dra in I/O." }
        ]
      },
      "zones": [
        { "id": "foundation", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus" },
        { "id": "core",       "name": "Kärna", "layer": 0, "allowed_deps": ["foundation"] },
        { "id": "ui",         "name": "UI",    "layer": 1, "allowed_deps": ["foundation", "core"] }
      ],
      "blocks": [
        { "id": "shared", "zone": "foundation", "status": "active", "tags": ["pure"],
          "summary": "Typer", "paths": ["src/shared/**"], "facade": "src/shared/index.ts", "symbols": ["UserId"] },
        { "id": "barrel", "zone": "foundation", "status": "active", "tags": [],
          "summary": "Otaggad barrel", "paths": ["src/barrel.ts"] },
        { "id": "io_mod", "zone": "foundation", "status": "active", "tags": ["io"],
          "summary": "Disk-I/O", "paths": ["src/io_mod.ts"], "symbols": ["writeDisk"] },
        { "id": "core_logic", "zone": "core", "status": "active", "tags": ["pure"],
          "summary": "Affärsregler", "paths": ["src/core/**"], "facade": "src/core/calc.ts", "symbols": ["calcTotal"] },
        { "id": "ui_app", "zone": "ui", "status": "active", "tags": ["ui"],
          "summary": "Komponenter", "paths": ["src/ui/**"], "symbols": ["App"] }
      ]
    }"#;
    let spec = ArchSpec::from_json_str(raw).unwrap();

    let base_files = vec![
        ts_file("src/shared/types.ts", "export type UserId = string;\n"),
        ts_file("src/shared/index.ts", "export type { UserId } from './types.js';\n"),
        ts_file("src/barrel.ts", "export const okHelper = 1;\n"),
        ts_file("src/io_mod.ts", "export function writeDisk() { return true; }\n"),
        ts_file("src/core/helper.ts", "export const roundTwo = (n: number) => Math.round(n);\n"),
        ts_file(
            "src/core/calc.ts",
            "import type { UserId } from '@/shared';\nimport { roundTwo } from './helper.js';\nexport function calcTotal(u: UserId, v: number) { return u.length + roundTwo(v); }\n",
        ),
        ts_file(
            "src/ui/App.tsx",
            "import { calcTotal } from '@/core/calc';\nexport function App() { return calcTotal('a', 1); }\n",
        ),
    ];

    let clean = evaluate_architecture(&spec, &base_files, true).unwrap();
    assert_eq!(clean.report.red_count, 0, "Fynd: {:?}", clean.report.findings);
    assert_eq!(clean.report.yellow_count, 0, "Fynd: {:?}", clean.report.findings);

    // 1. Barrel-bakväg: pure (core/calc.ts) -> barrel -> io_mod (i samma zon så enbart taggregel fäller!)
    let mut trap_backdoor = base_files.clone();
    trap_backdoor[2] = ts_file(
        "src/barrel.ts",
        "import { writeDisk } from './io_mod';\nexport { writeDisk };\n",
    );
    trap_backdoor[5] = ts_file(
        "src/core/calc.ts",
        "import { writeDisk } from '../barrel';\nexport function calcTotal() { return writeDisk() ? 1 : 0; }\n",
    );
    let r_backdoor = evaluate_architecture(&spec, &trap_backdoor, false).unwrap();
    assert!(
        r_backdoor.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "forbid_tag_dep"),
        "2-stegs barrel-bakväg pure -> barrel -> io måste fällas: {:?}",
        r_backdoor.report.findings
    );

    // 2. Fasadbrott: ui/App.tsx importerar core/helper.ts förbi core/calc.ts
    let mut trap_facade = base_files.clone();
    trap_facade[6] = ts_file(
        "src/ui/App.tsx",
        "import { roundTwo } from '../core/helper';\nexport function App() { return roundTwo(1.4); }\n",
    );
    let r_facade = evaluate_architecture(&spec, &trap_facade, false).unwrap();
    assert!(
        r_facade.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "facade_bypass"),
        "Fasadbrott måste fångas: {:?}",
        r_facade.report.findings
    );

    // 3. Cirkel: core/helper.ts -> core/calc.ts -> core/helper.ts
    let mut trap_cycle = base_files;
    trap_cycle[4] = ts_file(
        "src/core/helper.ts",
        "import { calcTotal } from './calc';\nexport const roundTwo = (n: number) => calcTotal('x', n);\n",
    );
    let r_cycle = evaluate_architecture(&spec, &trap_cycle, false).unwrap();
    assert!(
        r_cycle.report.findings.iter().any(|f| f.severity == Severity::Red && f.rule == "cycle"),
        "Cirkel måste fångas: {:?}",
        r_cycle.report.findings
    );
}
