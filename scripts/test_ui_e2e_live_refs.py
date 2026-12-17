import json
import os
import shutil
import stat
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_ui_e2e as base  # noqa: E402


def rm_readonly(func, path, _exc):
    os.chmod(path, stat.S_IWRITE)
    func(path)


def build_live_refs_fixture(root: Path) -> None:
    (root / "docs").mkdir(parents=True, exist_ok=True)
    (root / "src" / "core").mkdir(parents=True, exist_ok=True)
    (root / "src" / "app").mkdir(parents=True, exist_ok=True)
    (root / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": "LiveRefsCity", "languages": ["typescript"], "roots": ["src"]},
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
                        "summary": "Kärnkontrakt",
                        "paths": ["src/core/*.ts"],
                        "facade": "src/core/api.ts",
                    },
                    {
                        "id": "app_worker",
                        "zone": "app",
                        "status": "active",
                        "tags": ["io"],
                        "summary": "Anropare",
                        "paths": ["src/app/*.ts"],
                    },
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    (root / "src" / "core" / "api.ts").write_text(
        "export { computeTax } from './internal';\n",
        encoding="utf-8",
    )
    (root / "src" / "core" / "internal.ts").write_text(
        "/** Beräknar moms. */\nexport function computeTax(amount: number): number {\n  return amount * 0.25;\n}\n\nexport function unusedHelper(): number {\n  return 0;\n}\n",
        encoding="utf-8",
    )
    (root / "src" / "app" / "worker.ts").write_text(
        "import { computeTax } from '../core/api';\n\nexport function runInvoice(v: number): number {\n  return computeTax(v);\n}\n",
        encoding="utf-8",
    )


def post_open_status(url: str, rel_path: str) -> int:
    req = urllib.request.Request(
        f"{url}/api/open",
        data=json.dumps({"path": rel_path, "line": 1, "dry_run": True}).encode("utf-8"),
        headers={"Content-Type": "application/json", "Origin": url},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=5) as resp:
            return resp.status
    except urllib.error.HTTPError as err:
        return err.code


def main() -> int:
    assert base.EXE.is_file(), f"Saknar {base.EXE}; kör cargo build --release först"
    os.environ["NORDARCH_OPEN_MODE"] = "uri"

    tmp_dir = base.ROOT / "target" / "e2e_live_refs_tmp"
    if tmp_dir.exists():
        shutil.rmtree(tmp_dir, onexc=rm_readonly)
    fixture_dir = tmp_dir / "fixture"
    build_live_refs_fixture(fixture_dir)
    base.SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    edge_proc, cdp = base.start_headless_edge(tmp_dir / "edge_profile")
    try:
        srv, url = base.start_nordarch_ui(["--no-cache"], fixture_dir)
        try:
            base.navigate_and_wait(cdp, url)
            if cdp.eval("document.documentElement.lang !== 'sv'"):
                cdp.click_selector("#btn-lang-sv")
                base.wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))

            # Säkerhet: traversal måste nekas av /api/open
            trav_status = post_open_status(url, "../outside.txt")
            assert trav_status in (400, 403), f"Traversal släpptes igenom: {trav_status}"

            # Välj core_api och öppna Kontraktsfliken
            pt = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'core_api'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt["x"], pt["y"])
            base.wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'core_api'"))
            cdp.click_selector("#tab-block-contracts")
            base.wait_until(lambda: "computeTax" in (cdp.eval("document.getElementById('contracts-tab-body').innerText") or ""))

            # Kontrollera tipsbricka på unusedHelper och att computeTax saknar tipsbricka
            cards_info = cdp.eval(
                "(() => [...document.querySelectorAll('.contract-card')].map(c => ({ "
                "name: c.querySelector('.contract-name')?.textContent, "
                "unused: Boolean(c.querySelector('.unused-tip-badge')), "
                "refText: c.querySelector('.ref-count-btn')?.textContent "
                "})))()"
            )
            by_name = {c["name"]: c for c in cards_info}
            assert by_name["unusedHelper"]["unused"] is True, by_name
            assert by_name["computeTax"]["unused"] is False, by_name
            assert "2" in (by_name["computeTax"]["refText"] or ""), by_name

            # Klicka på ↳ 2 för computeTax -> verifiera "Används av" med app_worker och oavkortad sökväg
            cdp.click_selector(".btn-show-refs[data-ref-symbol='computeTax']")
            base.wait_until(lambda: "Används av" in (cdp.eval("document.getElementById('contracts-tab-body').innerText") or ""))
            body_txt = cdp.eval("document.getElementById('contracts-tab-body').innerText") or ""
            assert "app_worker" in body_txt and "src/app/worker.ts" in body_txt, body_txt
            ref_overflow = cdp.eval(
                "[...document.querySelectorAll('.contract-ref-path')].some(el => el.scrollWidth > el.clientWidth + 1)"
            )
            assert not ref_overflow, "Filsökväg i Används av klipps av horisontellt!"

            # 1-klicks L<rad> kopiering och 1-klicks öppna i editor (POST /api/open)
            cdp.click_selector(".btn-copy-loc[data-copy-path='src/core/internal.ts']")
            base.wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_LOC__ === 'src/core/internal.ts:2'"))
            cdp.click_selector(".btn-open-loc[data-open-path='src/core/internal.ts']")
            base.wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_OPEN__?.location === 'src/core/internal.ts:2'"))
            cdp.screenshot(base.SHOTS_DIR / "24_etapp12_refs_tips_sv.png")

            # Zooma in & panna så kartan går utanför kanten -> kamera måste bevaras vid Live-reload!
            cdp.click_selector("#btn-zoom-in")
            cdp.click_selector("#btn-zoom-in")
            cdp.drag(300, 300, 180, 240)
            cam_before = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().camera")

            # Live-UI: lägg till nytt kontrakt på disk -> automatisk omladdning utan sidomladdning
            (fixture_dir / "src" / "core" / "extra.ts").write_text(
                "export function liveAddedContract(): number { return 7; }\n",
                encoding="utf-8",
            )
            base.wait_until(
                lambda: "liveAddedContract" in (cdp.eval("document.getElementById('contracts-tab-body')?.innerText") or ""),
                timeout=8.0,
            )
            cam_after = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().camera")
            assert abs(cam_after["scale"] - cam_before["scale"]) < 1e-6, (cam_before, cam_after)
            assert abs(cam_after["x"] - cam_before["x"]) < 1e-6 and abs(cam_after["y"] - cam_before["y"]) < 1e-6, (cam_before, cam_after)

            # Pausa Live-UI -> filändring ska INTE trigga omladdning medan pausad
            cdp.click_selector("#btn-live")
            base.wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.live.isEnabled() === false"))
            (fixture_dir / "src" / "core" / "extra2.ts").write_text(
                "export function pausedHiddenContract(): number { return 9; }\n",
                encoding="utf-8",
            )
            time.sleep(3.1)
            txt_while_paused = cdp.eval("document.getElementById('contracts-tab-body')?.innerText") or ""
            assert "pausedHiddenContract" not in txt_while_paused, "Live-UI laddade om fast det var pausat!"

            # Växla till Engelska + Dark theme och återuppta Live-UI
            cdp.click_selector("#btn-lang-en")
            cdp.eval("(() => { const s = document.getElementById('select-theme'); s.value = 'dark'; s.dispatchEvent(new Event('change', { bubbles: true })); })()")
            base.wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'dark'"))
            cdp.click_selector("#btn-live")
            base.wait_until(
                lambda: "pausedHiddenContract" in (cdp.eval("document.getElementById('contracts-tab-body')?.innerText") or ""),
                timeout=6.0,
            )
            resumed_txt = cdp.eval("document.getElementById('contracts-tab-body')?.innerText") or ""
            assert "src/app/worker.ts" in resumed_txt and "No cross-file references found." not in resumed_txt, resumed_txt
            cdp.screenshot(base.SHOTS_DIR / "25_etapp12_live_dark_en.png")

            assert not cdp.errors, f"Webbläsarfel upptäcktes: {cdp.errors}"
            print("ETAPP 12 LIVE-UI, REFERENSER & TIPS E2E GRÖN!")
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
