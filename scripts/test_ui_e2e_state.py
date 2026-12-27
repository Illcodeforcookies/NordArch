import json
import shutil
import subprocess
import sys
from pathlib import Path

from ui_e2e_harness import (
    ROOT,
    SHOTS_DIR,
    navigate_and_wait,
    rm_readonly,
    start_headless_edge,
    start_nordarch_ui,
    wait_until,
)


def build_state_fixture(repo: Path) -> None:
    (repo / "docs").mkdir(parents=True, exist_ok=True)
    (repo / "src" / "engine").mkdir(parents=True, exist_ok=True)
    (repo / "src" / "shell").mkdir(parents=True, exist_ok=True)
    arch = {
        "schema_version": 1,
        "meta": {"project": "StateDemo", "languages": ["rust"], "roots": ["src"]},
        "rules": {
            "max_file_lines": 600,
            "allow_cycles": False,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_pure_implicit_state": True,
        },
        "zones": [
            {"id": "core", "name": "Kärna", "layer": 0, "allowed_deps": []},
            {"id": "ui", "name": "UI", "layer": 1, "allowed_deps": ["core"]},
        ],
        "blocks": [
            {
                "id": "engine",
                "zone": "core",
                "status": "active",
                "tags": ["pure"],
                "summary": "Ren beräkningskärna",
                "paths": ["src/engine/*.rs"],
            },
            {
                "id": "shell",
                "zone": "ui",
                "status": "active",
                "tags": ["ui"],
                "summary": "Ytterskal",
                "paths": ["src/shell/*.rs"],
            },
        ],
    }
    (repo / "docs" / "arch.json").write_text(json.dumps(arch, indent=2), encoding="utf-8")
    (repo / "src" / "engine" / "core.rs").write_text(
        "\n".join(
            [
                "static mut LEAK_COUNTER: u64 = 0;",
                "pub fn now_ts() { let _ = std::time::SystemTime::now(); }",
                "pub struct EngineFlags { pub a: bool, pub b: bool, pub c: bool, pub d: bool }",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    (repo / "src" / "shell" / "ui.rs").write_text(
        "\n".join(
            [
                "use std::env;",
                "pub fn read_mode() -> String { env::var(\"MODE\").unwrap_or_default() }",
                "pub struct ShellFlags { pub a: bool, pub b: bool, pub c: bool, pub d: bool }",
            ]
        )
        + "\n",
        encoding="utf-8",
    )


def assert_topbar_clean(cdp, context: str) -> None:
    report = cdp.eval(
        """(() => {
          const bar = document.querySelector('.topbar');
          const rows = Array.from(document.querySelectorAll('.topbar-row'));
          const overflow = bar.scrollWidth > bar.clientWidth + 1
            || rows.some((r) => r.scrollWidth > r.clientWidth + 1);
          const items = Array.from(bar.querySelectorAll('button, select, input'))
            .filter((el) => {
              const r = el.getBoundingClientRect();
              return r.width > 0 && r.height > 0 && !el.closest('.hidden');
            })
            .map((el) => ({ id: el.id || el.tagName, r: el.getBoundingClientRect() }));
          const overlaps = [];
          for (let i = 0; i < items.length; i += 1) {
            for (let j = i + 1; j < items.length; j += 1) {
              const a = items[i].r;
              const b = items[j].r;
              if (a.left < b.right - 1 && a.right > b.left + 1 && a.top < b.bottom - 1 && a.bottom > b.top + 1) {
                overlaps.push([items[i].id, items[j].id]);
              }
            }
          }
          return { overflow, scrollW: bar.scrollWidth, clientW: bar.clientWidth, overlaps };
        })()"""
    )
    assert not report["overflow"], f"{context}: topbar overflow: {report}"
    assert not report["overlaps"], f"{context}: topbar overlaps: {report}"


def main() -> int:
    tmp_root = ROOT / "target" / "e2e_tmp"
    repo = tmp_root / "state_repo"
    profile_dir = tmp_root / "edge_profile_state"
    if repo.exists():
        shutil.rmtree(repo, onerror=rm_readonly)
    if profile_dir.exists():
        shutil.rmtree(profile_dir, onerror=rm_readonly)
    repo.mkdir(parents=True, exist_ok=True)
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    build_state_fixture(repo)
    edge_proc, cdp = start_headless_edge(profile_dir)
    try:
        srv, url = start_nordarch_ui(["--root", str(repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url)
            assert_topbar_clean(cdp, "initial_sv")

            cdp.click_selector("#btn-state")
            wait_until(lambda: cdp.eval("document.querySelectorAll('.state-card').length >= 3"))
            default_text = cdp.eval("document.getElementById('side-panel').innerText")
            assert "LEAK_COUNTER" in default_text, default_text
            assert "PURE-BROTT" in default_text, default_text
            assert "EngineFlags" not in default_text, default_text
            assert_topbar_clean(cdp, "state_sv")
            cdp.screenshot(SHOTS_DIR / "state_dark_sv.png")

            cdp.click_selector("[data-state-kind='global']")
            wait_until(lambda: cdp.eval("document.querySelectorAll('.state-card').length === 1"))

            cdp.click_selector("[data-state-kind='flags']")
            wait_until(
                lambda: cdp.eval("document.getElementById('side-panel').innerText.includes('EngineFlags')")
            )

            cdp.click_selector("#state-pure-toggle")
            wait_until(
                lambda: cdp.eval("!document.getElementById('side-panel').innerText.includes('ShellFlags')")
            )

            cdp.click_selector("[data-state-kind='default']")
            wait_until(
                lambda: cdp.eval("document.getElementById('side-panel').innerText.includes('LEAK_COUNTER')")
            )

            cdp.eval("window.__NORDARCH_LAST_PROMPT__ = '';")
            cdp.click_selector(".state-prompt-btn")
            prompt_sv = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''"))
            assert "TILLSTÅNDSUPPDRAG" in prompt_sv, prompt_sv

            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'en'"))
            panel_en = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Implicit State" in panel_en, panel_en
            assert_topbar_clean(cdp, "state_en")

            assert not cdp.errors, f"Webbläsarfel: {cdp.errors}"
            print(f"State E2E OK! Skärmdump i: {SHOTS_DIR / 'state_dark_sv.png'}")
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
        try:
            if repo.exists():
                shutil.rmtree(repo, onerror=rm_readonly)
        except OSError:
            pass
        shutil.rmtree(profile_dir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
