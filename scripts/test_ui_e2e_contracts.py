import json
import os
import re
import shutil
import stat
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_ui_e2e as base  # noqa: E402


def rm_readonly(func, path, _exc):
    os.chmod(path, stat.S_IWRITE)
    func(path)


def build_contracts_fixture(root: Path) -> None:
    (root / "docs").mkdir(parents=True, exist_ok=True)
    (root / "src" / "core").mkdir(parents=True, exist_ok=True)
    (root / "src" / "app").mkdir(parents=True, exist_ok=True)
    (root / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": "ContractCity", "languages": ["python", "typescript"], "roots": ["src"]},
                "rules": {
                    "max_file_lines": 600,
                    "allow_cycles": False,
                    "unmapped_file_mode": "warn_quarantine",
                    "forbid_tag_deps": [],
                },
                "zones": [
                    {"id": "core", "name": "Grund", "layer": 0, "allowed_deps": [], "display": "bus"},
                    {"id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"]},
                ],
                "blocks": [
                    {
                        "id": "core_api",
                        "zone": "core",
                        "status": "active",
                        "tags": ["pure"],
                        "summary": "Publik grundkärna",
                        "paths": ["src/core/*"],
                        "facade": "src/core/api.ts",
                    },
                    {
                        "id": "app_worker",
                        "zone": "app",
                        "status": "active",
                        "tags": ["io"],
                        "summary": "Arbetare mot kärnan",
                        "paths": ["src/app/*.ts"],
                    },
                ],
                "matrices": [
                    {
                        "id": "edges",
                        "name": "Kantfall",
                        "rows": ["Tom indata", "Timeout"],
                        "cols": ["Standard"],
                        "cells": {
                            "0:0": {"expect": "Returnerar tomt säkert", "owner": "app_worker"}
                        },
                    }
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    (root / "src" / "core" / "api.ts").write_text(
        '/** Publik fasadfunktion för kärnan. */\nexport function fetch_item(item_id: string): string {\n  return item_id;\n}\n',
        encoding="utf-8",
    )
    (root / "src" / "core" / "registry.py").write_text(
        'class Registry:\n    """Håller registrerade objekt."""\n    def get_count(self) -> int:\n        return 1\n',
        encoding="utf-8",
    )
    (root / "src" / "app" / "worker.ts").write_text(
        'import { fetch_item } from "../core/api";\n\n/** Kör bearbetning för ett objekt. */\nexport function processJob(id: string): string {\n  return String(fetch_item(id));\n}\n\nexport class JobRunner {\n  /** Startar jobbkön. */\n  runBatch(limit: number): number {\n    return limit;\n  }\n}\n',
        encoding="utf-8",
    )


def extract_token_count(title_text: str) -> int:
    m = re.search(r"~(\d+)", title_text or "")
    assert m, f"Saknade tokenantal i '{title_text}'"
    return int(m.group(1))


def main() -> int:
    assert base.EXE.is_file(), f"Saknar {base.EXE}; kör cargo build --release först"
    tmp_dir = base.ROOT / "target" / "e2e_contracts_tmp"
    if tmp_dir.exists():
        shutil.rmtree(tmp_dir, onexc=rm_readonly)
    fixture_dir = tmp_dir / "fixture"
    build_contracts_fixture(fixture_dir)
    base.SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    edge_proc, cdp = base.start_headless_edge(tmp_dir / "edge_profile")
    try:
        srv, url = base.start_nordarch_ui(["--no-cache"], fixture_dir)
        try:
            base.navigate_and_wait(cdp, url)
            if cdp.eval("document.documentElement.lang !== 'sv'"):
                cdp.click_selector("#btn-lang-sv")
                base.wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))

            # Klicka på app_worker på kartan
            pt = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'app_worker'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt["x"], pt["y"])
            base.wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'app_worker'"))

            # Kontrollera Översiktsflik: röda/gula kantfall + obligatorisk läsregel i AI-uppdrag
            tab_contracts_txt = cdp.eval("document.getElementById('tab-block-contracts').textContent") or ""
            assert "Kontrakt (2)" in tab_contracts_txt, tab_contracts_txt
            preview_sv = cdp.eval("document.getElementById('mission-preview').textContent") or ""
            assert "KANTFALL:" in preview_sv and "[GUL]" in preview_sv and "[RÖD]" in preview_sv, preview_sv
            assert "LÄSREGEL:" in preview_sv, preview_sv
            tokens_before = extract_token_count(cdp.eval("document.getElementById('mission-title').textContent"))

            # Kryssa i "Inkludera grannkloss-kontrakt" -> live-uppdatering & högre tokenantal
            cdp.click_selector("#mission-include-neighbors")
            base.wait_until(lambda: "GRANNKONTRAKT:" in (cdp.eval("document.getElementById('mission-preview').textContent") or ""))
            preview_nb = cdp.eval("document.getElementById('mission-preview').textContent") or ""
            assert "core_api:" in preview_nb and "fetch_item" in preview_nb, preview_nb
            tokens_after = extract_token_count(cdp.eval("document.getElementById('mission-title').textContent"))
            assert tokens_after > tokens_before, (tokens_before, tokens_after)
            cdp.screenshot(base.SHOTS_DIR / "21_etapp11_mission_sv.png")

            # Byt till Kontraktsflik -> kontrollera L<rad>, signaturer & live-filter utan tappat fokus
            cdp.click_selector("#tab-block-contracts")
            base.wait_until(lambda: "processJob" in (cdp.eval("document.getElementById('contracts-tab-body').innerText") or ""))
            contracts_txt = cdp.eval("document.getElementById('contracts-tab-body').innerText") or ""
            assert "L4" in contracts_txt and "JobRunner" in contracts_txt and "runBatch" in contracts_txt, contracts_txt
            cdp.screenshot(base.SHOTS_DIR / "22_etapp11_contracts_sv.png")

            cdp.click_selector("#contracts-filter-input")
            cdp.call("Input.insertText", {"text": "process"})
            base.wait_until(lambda: "JobRunner" not in (cdp.eval("document.getElementById('contracts-tab-body').innerText") or ""))
            assert cdp.eval("document.activeElement?.id === 'contracts-filter-input'"), "Filterfältet tappade fokus!"
            assert "processJob" in (cdp.eval("document.getElementById('contracts-tab-body').innerText") or "")

            # Växla till Engelska + Dark theme och kontrollera både Kontraktsflik och AI-uppdrag
            cdp.click_selector("#btn-lang-en")
            cdp.eval("(() => { const s = document.getElementById('select-theme'); s.value = 'dark'; s.dispatchEvent(new Event('change', { bubbles: true })); })()")
            base.wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'dark'"))
            base.wait_until(lambda: "Contracts (2)" in (cdp.eval("document.getElementById('tab-block-contracts').textContent") or ""))
            cdp.screenshot(base.SHOTS_DIR / "23_etapp11_contracts_dark_en.png")

            cdp.click_selector("#tab-block-overview")
            base.wait_until(lambda: "NEIGHBOR CONTRACTS:" in (cdp.eval("document.getElementById('mission-preview').textContent") or ""))
            preview_en = cdp.eval("document.getElementById('mission-preview').textContent") or ""
            assert "EDGE CASES:" in preview_en and "READ RULE:" in preview_en, preview_en

            assert not cdp.errors, f"Webbläsarfel upptäcktes: {cdp.errors}"
            print(f"ETAPP 11 KONTRAKTSKORT UI E2E GRÖN! Tokens {tokens_before} -> {tokens_after}")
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
            shutil.rmtree(tmp_dir, onexc=rm_readonly)
        except OSError:
            pass


if __name__ == "__main__":
    sys.exit(main())
