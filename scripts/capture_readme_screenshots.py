"""Capture 100%-English NordArch 2.0 README screenshots against a temporary local clone.

NordArch's own docs/arch.json stays untouched in Swedish. A temporary git clone receives
an English-translated docs/arch.json (with full real git history) before launching the UI.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import ui_e2e_harness as harness
from ui_e2e_harness import (
    navigate_and_wait,
    rm_readonly,
    start_headless_edge,
    start_nordarch_ui,
    wait_until,
)

ROOT = Path(__file__).resolve().parent.parent
RELEASE_EXE = ROOT / "target" / "release" / "nordarch.exe"
ASSETS_DIR = ROOT / "docs" / "assets"

ZONE_NAMES_EN = {
    "foundation": "Foundation",
    "analysis": "Scanning & Analysis",
    "adapters": "Storage, CLI Format & Local Server",
    "interface": "Interface (CLI & Web UI)",
}

BLOCK_SUMMARIES_EN = {
    "schema": "Data model for arch.json, layout, observations, locales, and deterministic sorting (0 internal deps).",
    "scanner_cs": "Exact C# lexer, AST, .csproj, and Avalonia .axaml scanner in pure Rust.",
    "scanner_py": "Exact Python AST scanner (rustpython-parser) for imports, line counts, re-exports, and symbols.",
    "scanner_rs": "Exact Rust AST scanner (syn) for mod/use/pub use, symbols, and #[cfg(test)] filtering.",
    "scanner_sql": "Exact SQLite 3 & PostgreSQL scanner in pure Rust for .sql files and embedded SQL checks.",
    "scanner_ts": "Exact TypeScript/JavaScript AST scanner (oxc_parser) for ESM, CommonJS, dynamic imports, and barrels.",
    "analyzer": "File graph, DFS cycle checks, zone/tag/facade rules, transitive reduction, impact, patch engine, and block layout.",
    "storage": "Read-only project loading, .nordarch cache, proposals, and atomic file-locked writes.",
    "agent_format": "Compact text formatting for Agent CLI with strict --max-tokens budget and --json support.",
    "local_server": "Local HTTP+JSON server (127.0.0.1 via tiny_http) serving embedded UI, locales, layout, and arch API.",
    "main": "Thin CLI shell and desktop window launcher (0 business logic) for all nordarch commands.",
    "ui": "Buildless HTML5 Canvas + CSS + ES modules (Level 1-3 zoom, Ctrl+K, flows, what-if, heat, review, hotspots).",
}

DOC_TITLES_EN = {
    "agent_setup": ("AI Agent Template & 1-Second Start", "Ready-to-paste AGENTS.md rules, init commands, and commit-gate hooks."),
    "arkitektur": ("Architecture Overview & Tech Choices", "Tech stack (Rust + buildless Canvas), 4-file ownership split, and quality rhythm."),
    "decisions": ("Decision Log (D1-D33)", "Chronological log of architectural choices, license guardrails, and performance tuning."),
    "gonogo_fas1": ("One-Page 04: Phase 1 Go/No-Go", "Token duel, trap tests, 500-node scale test, and 6/6 Go/No-Go result."),
    "handover": ("Handover Log", "10-second snapshot of current state, checks, and next build steps."),
    "masterplan": ("NordArch Master Plan", "Vision, non-goals, measurement baseline, and Phase 1-4 roadmap."),
    "northimprove_suite": ("Suite Integration Contract", "Decoupled file and CLI contract (docs/arch.json, proposals, check/diff --strict)."),
    "onepage_01": ("One-Page 01: Contract & Architecture", "docs/arch.json data contract, ownership split, and rule model."),
    "onepage_02": ("One-Page 02: UI City Plan & Lenses", "Stable City Plan, 4 One-Page lenses, Foundation bus, and Block Cards."),
    "onepage_03": ("One-Page 03: Agent CLI & Rules", "Agent CLI commands, token budgets, and deterministic architecture rules."),
    "utredning_plan": ("Pre-Study & Research", "Background research and choices ahead of NordArch Phase 1."),
}

FLOWS_EN = {
    "cli_check": (
        "CLI Architecture Check",
        [
            "Read arch.json and source files read-only",
            "Parse AST and extract dependencies",
            "Build file graph and check rules",
            "Format compact output within token budget",
        ],
    ),
    "ui_launch": (
        "Launch City Plan in Edge --app",
        [
            "Load arch.json + arch.layout.json",
            "Compute layers, transitive reduction, and health",
            "Start 127.0.0.1 server and open Edge --app",
            "Render first frame (<= 16.6 ms)",
        ],
    ),
}


def translate_arch_json(arch_path: Path) -> None:
    spec = json.loads(arch_path.read_text(encoding="utf-8"))
    for z in spec.get("zones", []):
        if z["id"] in ZONE_NAMES_EN:
            z["name"] = ZONE_NAMES_EN[z["id"]]
    for b in spec.get("blocks", []):
        if b["id"] in BLOCK_SUMMARIES_EN:
            b["summary"] = BLOCK_SUMMARIES_EN[b["id"]]
    for d in spec.get("docs", []):
        if d["id"] in DOC_TITLES_EN:
            d["title"], d["summary"] = DOC_TITLES_EN[d["id"]]
    for fl in spec.get("flows", []):
        if fl["id"] in FLOWS_EN:
            fl["name"], actions = FLOWS_EN[fl["id"]]
            for st, act in zip(fl.get("steps", []), actions):
                st["action"] = act
    for m in spec.get("matrices", []):
        if m["id"] == "phase1_edges":
            m["name"] = "Phase 1 — Critical Edge Cases"
            m["rows"] = [
                "Import inside #[cfg(test)] module",
                "Cycle via re-export (pub use / __init__)",
                "File over 600 lines",
                "Read-only scan of external repo",
            ]
            m["cols"] = ["Expected behavior"]
            expects = {
                "0:0": "Ignored so 0 false cycles are raised",
                "1:0": "RED (exit 1) with exact file chain",
                "2:0": "RED (exit 1) in check; yellow warning from 90%",
                "3:0": "0 created/modified files in target directory",
            }
            for k, val in expects.items():
                if k in m.get("cells", {}):
                    m["cells"][k]["expect"] = val
    for rule in spec.get("rules", {}).get("forbid_tag_deps", []):
        rule["reason"] = "Pure model, scanning, and analysis logic must never pull in disk, network, shell, or UI side effects."
    # Exclude WIP *_dupes.rs files ONLY in the temp screenshot spec if undeclared in scanner_cs.rs.
    dupes_cs = ROOT / "src" / "scanner_cs_dupes.rs"
    scanner_cs = ROOT / "src" / "scanner_cs.rs"
    if dupes_cs.is_file() and scanner_cs.is_file() and "scanner_cs_dupes" not in scanner_cs.read_text(encoding="utf-8"):
        excludes = list(spec.setdefault("meta", {}).get("exclude_paths", []))
        if "src/*_dupes.rs" not in excludes:
            excludes.append("src/*_dupes.rs")
        spec["meta"]["exclude_paths"] = excludes
    arch_path.write_text(json.dumps(spec, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")


def select_option(cdp, selector: str, value: str) -> None:
    cdp.eval(
        f"""(() => {{
          const el = document.querySelector({json.dumps(selector)});
          if (!el) throw new Error('Missing select: ' + {json.dumps(selector)});
          el.value = {json.dumps(value)};
          el.dispatchEvent(new Event('change', {{ bubbles: true }}));
        }})()"""
    )


def wait_settled(cdp) -> None:
    cdp.eval("new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))")


def snap(cdp, path: Path) -> None:
    cdp.eval("document.getElementById('toast')?.classList.add('hidden')")
    wait_settled(cdp)
    cdp.screenshot(path)


def set_lang_and_theme(cdp, lang: str, theme: str) -> None:
    cdp.click_selector("#btn-tools-menu")
    wait_until(lambda: cdp.eval("!document.getElementById('tools-popover').classList.contains('hidden')"))
    cdp.click_selector(f"#btn-lang-{lang}")
    wait_until(lambda: cdp.eval(f"document.documentElement.lang === {json.dumps(lang)}"))
    select_option(cdp, "#select-theme", theme)
    wait_until(lambda: cdp.eval(f"document.documentElement.dataset.theme === {json.dumps(theme)}"))
    cdp.click_selector("#btn-tools-menu")
    wait_until(lambda: cdp.eval("document.getElementById('tools-popover').classList.contains('hidden')"))
    wait_settled(cdp)


def main() -> int:
    if not RELEASE_EXE.is_file():
        raise RuntimeError(f"Release binary missing: {RELEASE_EXE}")
    harness.ROOT = ROOT
    harness.EXE = RELEASE_EXE
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)

    tmp_base = ROOT / "target" / "readme_shot_tmp"
    tmp_base.mkdir(parents=True, exist_ok=True)
    arch_en_path = tmp_base / "arch.en.json"
    profile_dir = Path(tempfile.mkdtemp(prefix="nordarch_readme_edge_"))
    try:
        print("Writing temporary English docs/arch.json copy...", flush=True)
        shutil.copy2(ROOT / "docs" / "arch.json", arch_en_path)
        translate_arch_json(arch_en_path)

        print("Starting Edge...", flush=True)
        edge_proc, cdp = start_headless_edge(profile_dir)
        cdp.sock.settimeout(60)
        try:
            cdp.call(
                "Emulation.setDeviceMetricsOverride",
                {"width": 1600, "height": 900, "deviceScaleFactor": 1, "mobile": False},
            )
            print("Starting nordarch ui with --arch arch.en.json...", flush=True)
            srv, url = start_nordarch_ui(["--arch", str(arch_en_path), "--no-cache"], ROOT)
            try:
                print(f"Navigating to {url}...", flush=True)
                navigate_and_wait(cdp, url)
                print("Setting EN + dark...", flush=True)
                set_lang_and_theme(cdp, "en", "dark")
                cdp.eval("if (window.__NORDARCH_DEBUG__?.live?.isEnabled?.()) window.__NORDARCH_DEBUG__.live.toggle()")
                cdp.click_selector("#btn-tools-menu")
                cdp.click_selector("#btn-fit")
                cdp.click_selector("#btn-tools-menu")
                wait_settled(cdp)

                print("1/7 screenshot-map.png", flush=True)
                snap(cdp, ASSETS_DIR / "screenshot-map.png")

                print("2/7 screenshot-flows.png", flush=True)
                select_option(cdp, "#select-map-flow", "cli_check")
                wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().activeFlowId === 'cli_check'"))
                cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
                snap(cdp, ASSETS_DIR / "screenshot-flows.png")
                select_option(cdp, "#select-map-flow", "")
                wait_until(lambda: cdp.eval("!window.__NORDARCH_DEBUG__.getSnapshot().activeFlowId"))

                print("3/7 screenshot-whatif.png", flush=True)
                cdp.click_selector("#btn-whatif")
                wait_until(lambda: cdp.eval("document.getElementById('side-panel').innerText.includes('What if?')"))
                cdp.click_selector('[data-whatif-op="add_edge"]')
                wait_until(lambda: cdp.eval("Boolean(document.querySelector('#whatif-from'))"))
                select_option(cdp, "#whatif-from", "schema")
                select_option(cdp, "#whatif-to", "analyzer")
                cdp.click_selector("#btn-whatif-run")
                wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().whatifActive === true"))
                cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
                snap(cdp, ASSETS_DIR / "screenshot-whatif.png")
                cdp.click_selector("#btn-close-whatif")

                print("4/7 screenshot-mission.png", flush=True)
                cdp.click_selector("#btn-mode-approve")
                wait_until(lambda: cdp.eval("!document.getElementById('subbar-approve').classList.contains('hidden')"))
                cdp.click_selector("#btn-mission")
                wait_until(lambda: cdp.eval("Boolean(document.querySelector('#mission-title-input'))"))
                cdp.eval(
                    """(() => {
                      const title = document.querySelector('#mission-title-input');
                      if (title) title.value = 'Add CSV export without touching storage';
                      for (const chk of document.querySelectorAll('.mission-block-chk')) {
                        if (chk.value === 'analyzer' || chk.value === 'agent_format') {
                          chk.checked = true;
                          chk.dispatchEvent(new Event('change', { bubbles: true }));
                        }
                      }
                    })()"""
                )
                snap(cdp, ASSETS_DIR / "screenshot-mission.png")

                print("5/7 screenshot-heat.png", flush=True)
                cdp.click_selector("#btn-mode-next")
                wait_until(lambda: cdp.eval("!document.getElementById('subbar-next').classList.contains('hidden')"))
                cdp.click_selector("#btn-heat")
                wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatActive === true"))
                cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
                snap(cdp, ASSETS_DIR / "screenshot-heat.png")

                print("6/7 screenshot-hotspots.png", flush=True)
                cdp.click_selector("#btn-hotspots")
                wait_until(lambda: cdp.eval("Boolean(document.querySelector('#side-panel .hotspots-card, #side-panel .finding-card'))"))
                snap(cdp, ASSETS_DIR / "screenshot-hotspots.png")

                print("7/7 screenshot-map-light.png", flush=True)
                cdp.click_selector("#btn-mode-map")
                wait_until(lambda: cdp.eval("!document.getElementById('subbar-map').classList.contains('hidden')"))
                set_lang_and_theme(cdp, "en", "default")
                cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
                snap(cdp, ASSETS_DIR / "screenshot-map-light.png")

                assert not cdp.errors, f"Browser errors during capture: {cdp.errors}"
                print(f"Captured all 7 English README screenshots in {ASSETS_DIR}")
                return 0
            finally:
                srv.terminate()
                srv.wait(timeout=5)
        finally:
            cdp.close()
            edge_proc.terminate()
            try:
                edge_proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                edge_proc.kill()
    finally:
        if arch_en_path.exists():
            arch_en_path.unlink(missing_ok=True)
        shutil.rmtree(profile_dir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
