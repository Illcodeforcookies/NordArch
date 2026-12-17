import json
import os
import shutil
import stat
import subprocess
import sys
from pathlib import Path


def rm_readonly(func, path, _exc):
    os.chmod(path, stat.S_IWRITE)
    func(path)

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_ui_e2e as base  # noqa: E402


def run_git(root: Path, *args: str) -> None:
    res = subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True)
    assert res.returncode == 0, f"git {args} misslyckades: {res.stderr}"


def build_git_ghost_fixture(root: Path) -> None:
    (root / "docs").mkdir(parents=True, exist_ok=True)
    (root / "src").mkdir(parents=True, exist_ok=True)
    init = subprocess.run(["git", "init", "-b", "main", str(root)], capture_output=True, text=True)
    assert init.returncode == 0, init.stderr
    run_git(root, "config", "user.name", "NordArch E2E")
    run_git(root, "config", "user.email", "e2e@nordarch.local")

    (root / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": "GhostCity", "languages": ["python"], "roots": ["src"]},
                "rules": {
                    "max_file_lines": 600,
                    "allow_cycles": False,
                    "unmapped_file_mode": "warn_quarantine",
                    "forbid_tag_deps": [
                        {"from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren kärna."}
                    ],
                },
                "zones": [
                    {"id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus"},
                    {"id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"]},
                ],
                "blocks": [
                    {"id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/model.py"]},
                    {"id": "old_svc", "zone": "app", "status": "active", "tags": ["io"], "summary": "Gammal tjänst", "paths": ["src/old_svc.py"]},
                ],
                "matrices": [
                    {
                        "id": "edges",
                        "name": "Kantfall",
                        "rows": ["Tom indata", "Timeout"],
                        "cols": ["Standard"],
                        "cells": {
                            "0:0": {"expect": "Returnerar tomt", "owner": "model", "test": "tests/t.py"}
                        },
                    }
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    (root / "src" / "model.py").write_text("x = 1\n", encoding="utf-8")
    (root / "src" / "old_svc.py").write_text("import model\n", encoding="utf-8")
    run_git(root, "add", ".")
    run_git(root, "commit", "-m", "baslinje")

    # Arbetskopia: ta bort old_svc, lägg till adapter [io], låt model [pure] importera adapter!
    (root / "src" / "old_svc.py").unlink()
    (root / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": "GhostCity", "languages": ["python"], "roots": ["src"]},
                "rules": {
                    "max_file_lines": 600,
                    "allow_cycles": False,
                    "unmapped_file_mode": "warn_quarantine",
                    "forbid_tag_deps": [
                        {"from_tag": "pure", "to_tags": ["io"], "reason": "Ingen I/O i ren kärna."}
                    ],
                },
                "zones": [
                    {"id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus"},
                    {"id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"]},
                ],
                "blocks": [
                    {"id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/model.py"]},
                    {"id": "adapter", "zone": "app", "status": "active", "tags": ["io"], "summary": "Ny adapter", "paths": ["src/adapter.py"]},
                ],
                "matrices": [
                    {
                        "id": "edges",
                        "name": "Kantfall",
                        "rows": ["Tom indata", "Timeout"],
                        "cols": ["Standard"],
                        "cells": {
                            "0:0": {"expect": "Returnerar tomt", "owner": "model", "test": "tests/t.py"}
                        },
                    }
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    (root / "src" / "adapter.py").write_text("IO_FLAG = True\n", encoding="utf-8")
    (root / "src" / "model.py").write_text("import adapter\n", encoding="utf-8")


def main() -> int:
    assert base.EXE.is_file(), f"Saknar {base.EXE}; kör cargo build --release först"
    tmp_dir = base.ROOT / "target" / "e2e_lenses_tmp"
    if tmp_dir.exists():
        try:
            shutil.rmtree(tmp_dir, onexc=rm_readonly)
        except OSError:
            pass
    tmp_dir.mkdir(parents=True, exist_ok=True)
    base.SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    edge_proc, cdp = base.start_headless_edge(tmp_dir / "edge_profile")
    try:
        # --- Scenario E1: 4 Linser + 4 Teman + SV/EN på NordArch ---
        srv_a, url_a = base.start_nordarch_ui(["--root", str(base.ROOT), "--no-cache"], base.ROOT)
        try:
            base.navigate_and_wait(cdp, url_a)
            if cdp.eval("document.documentElement.lang !== 'sv'"):
                cdp.click_selector("#btn-lang-sv")
                base.wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))

            cdp.click_selector("#btn-lens-flows")
            base.wait_until(lambda: "Arkitekturkontroll via CLI" in (cdp.eval("document.getElementById('lens-stage').innerText") or ""))
            cdp.screenshot(base.SHOTS_DIR / "15_etapp9_floden.png")

            cdp.click_selector("#btn-lens-matrix")
            base.wait_until(lambda: "Import i #[cfg(test)]" in (cdp.eval("document.getElementById('lens-stage').textContent") or ""))
            cdp.screenshot(base.SHOTS_DIR / "16_etapp9_kantfall.png")

            cdp.click_selector("#btn-lens-blocks")
            base.wait_until(lambda: cdp.eval("Boolean(document.querySelector('#catalog-search'))"))
            cdp.eval("(() => { const z = document.querySelector('#catalog-zone'); z.value = 'analysis'; z.dispatchEvent(new Event('change', { bubbles: true })); const el = document.querySelector('#catalog-search'); el.value = 'scanner_'; el.dispatchEvent(new Event('input', { bubbles: true })); })()")
            base.wait_until(lambda: cdp.eval("document.querySelectorAll('.catalog-row').length") == 4)
            cdp.screenshot(base.SHOTS_DIR / "17_etapp9_katalog.png")

            cdp.click_selector("#btn-lens-map")
            base.wait_until(lambda: not cdp.eval("document.getElementById('canvas-stage').classList.contains('hidden')"))

            cdp.eval("(() => { const s = document.getElementById('select-theme'); s.value = 'dark'; s.dispatchEvent(new Event('change', { bubbles: true })); })()")
            base.wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'dark'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "18_etapp9_dark.png")

            cdp.eval("(() => { const s = document.getElementById('select-theme'); s.value = 'high_contrast'; s.dispatchEvent(new Event('change', { bubbles: true })); })()")
            base.wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'high_contrast'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "19_etapp9_high_contrast.png")

            cdp.click_selector("#btn-lang-en")
            cdp.click_selector("#btn-lens-flows")
            base.wait_until(lambda: "Flow Scorecards" in (cdp.eval("document.getElementById('lens-stage').innerText") or ""))
            cdp.click_selector("#btn-lang-sv")
            cdp.eval("(() => { const s = document.getElementById('select-theme'); s.value = 'default'; s.dispatchEvent(new Event('change', { bubbles: true })); })()")
            print("Scenario E1 OK: 4 linser, dark/high_contrast & SV/EN gröna")
        finally:
            srv_a.terminate()
            srv_a.wait(timeout=5)

        # --- Scenario E2: Git-spöklager (--base main) + kantfallsklick ---
        ghost_dir = tmp_dir / "ghost_fixture"
        build_git_ghost_fixture(ghost_dir)
        srv_b, url_b = base.start_nordarch_ui(["--base", "main", "--no-cache"], ghost_dir)
        try:
            base.navigate_and_wait(cdp, url_b)
            base.wait_until(lambda: cdp.eval("Boolean(window.__NORDARCH_DEBUG__.getSnapshot().ghostActive)"), msg="Git-spöklager aktiverades inte")
            banner_txt = cdp.eval("document.getElementById('ghost-banner-text').textContent") or ""
            assert "+1 / −1" in banner_txt, banner_txt
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "20_etapp9_git_ghost.png")

            cdp.click_selector("#btn-lens-matrix")
            base.wait_until(lambda: cdp.eval("Boolean(document.querySelector('.matrix-cell.red .btn-matrix-edit'))"))
            cdp.click_selector(".matrix-cell.red .btn-matrix-edit")
            base.wait_until(lambda: not cdp.eval("document.getElementById('action-modal-backdrop').classList.contains('hidden')"))
            cdp.eval("(() => { const el = document.querySelector('#f-matrix-expect'); el.value = 'Avbryter säkert efter 2s'; el.dispatchEvent(new Event('input', { bubbles: true })); })()")
            cdp.click_selector("#btn-modal-submit")
            base.wait_until(lambda: "Avbryter säkert efter 2s" in (cdp.eval("document.getElementById('lens-stage').innerText") or ""))
            print("Scenario E2 OK: Git-spöklager + atomisk kantfallssparning grön")
        except Exception:
            print("E2 FAIL DEBUG:", cdp.errors, "TEXT:", cdp.eval("document.body?.innerText?.slice(0,200)"), flush=True)
            raise
        finally:
            srv_b.terminate()
            srv_b.wait(timeout=5)

        assert not cdp.errors, f"Webbläsarfel upptäcktes: {cdp.errors}"
        print(f"ETAPP 9 UI E2E GRÖN! Skärmdumpar i: {base.SHOTS_DIR}")
        return 0
    finally:
        cdp.close()
        edge_proc.terminate()
        try:
            edge_proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            edge_proc.kill()
        try:
            shutil.rmtree(tmp_dir, onexc=rm_readonly)
        except OSError:
            pass


if __name__ == "__main__":
    sys.exit(main())
