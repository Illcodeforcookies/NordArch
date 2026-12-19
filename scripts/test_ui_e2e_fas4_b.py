import json
import os
import shutil
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ui_e2e_harness as base  # noqa: E402


def run_git(root: Path, *args: str) -> None:
    res = subprocess.run(
        ["git", *args],
        cwd=str(root),
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    assert res.returncode == 0, f"git {' '.join(args)} misslyckades: {res.stderr}"


def write_text(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def build_fas4_b_fixture(root: Path) -> None:
    root.mkdir(parents=True, exist_ok=True)
    run_git(root, "init")
    run_git(root, "config", "user.name", "NordArch E2E")
    run_git(root, "config", "user.email", "e2e@nordarch.local")

    arch = {
        "schema_version": 1,
        "meta": {"project": "NordFas4B", "languages": ["python"], "roots": ["src"]},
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
                "id": "core_calc",
                "zone": "core",
                "status": "active",
                "tags": ["pure"],
                "summary": "Beräkningskärna",
                "paths": ["src/core_calc.py"],
            },
            {
                "id": "app_cli",
                "zone": "app",
                "status": "active",
                "tags": ["io"],
                "summary": "Kommandorad",
                "paths": ["src/app_cli.py"],
            },
        ],
    }
    write_text(root / "docs" / "arch.json", json.dumps(arch, indent=2))
    # Commit 1: avsiktligt regelbrott (core -> app) så trenden visar förbättring
    write_text(root / "src" / "core_calc.py", "from app_cli import run_app\ndef calc(x: int) -> int:\n    return run_app(x)\n")
    write_text(root / "src" / "app_cli.py", "from core_calc import calc\ndef run_app(v: int) -> int:\n    return calc(v)\n")
    run_git(root, "add", "-A")
    run_git(root, "commit", "-m", "Commit 1: start med cirkelbrott")

    # Commit 2: cirkel borttagen, rent flöde app -> core
    write_text(root / "src" / "core_calc.py", "def calc(x: int) -> int:\n    return x * 2\n")
    run_git(root, "add", "-A")
    run_git(root, "commit", "-m", "Commit 2: rensad cirkel i kärnan")

    # Commit 3: extra funktion + ren status
    write_text(
        root / "src" / "app_cli.py",
        "from core_calc import calc\ndef run_app(v: int) -> int:\n    return calc(v) + 1\n",
    )
    run_git(root, "add", "-A")
    run_git(root, "commit", "-m", "Commit 3: stabilt grönt läge")

    # Lägg till två Morgonfack-förslag (Ej committade — väntar i .nordarch/proposals/)
    write_text(
        root / ".nordarch" / "proposals" / "prop_learn.json",
        json.dumps(
            {
                "schema_version": 1,
                "id": "prop_learn",
                "author": "agent-overnight",
                "reason": "Spara viktig klossregel lokalt",
                "payload": {
                    "kind": "learning_add",
                    "block": "core_calc",
                    "rule": "Håll all beräkning ren och deterministisk åäö",
                },
            },
            indent=2,
        ),
    )
    write_text(
        root / ".nordarch" / "proposals" / "prop_dup.json",
        json.dumps(
            {
                "schema_version": 1,
                "id": "prop_dup",
                "author": "agent-overnight",
                "reason": "Avsiktlig hjälpfunktion i två klossar",
                "payload": {
                    "kind": "allow_duplicate",
                    "symbol": "helper_dup",
                },
            },
            indent=2,
        ),
    )


def main() -> int:
    assert base.EXE.is_file(), f"Saknar {base.EXE}; kör cargo build --release först"
    tmp_dir = base.ROOT / "target" / "e2e_fas4_b_tmp"
    if tmp_dir.exists():
        shutil.rmtree(tmp_dir, onexc=base.rm_readonly)
    tmp_dir.mkdir(parents=True, exist_ok=True)
    base.SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    proj_dir = tmp_dir / "NordFas4B"
    build_fas4_b_fixture(proj_dir)

    edge_proc, cdp = base.start_headless_edge(tmp_dir / "edge_profile")
    try:
        # --- Del 1: Skrivbart läge — Morgonfack, Lärdomar, Trend & Export ---
        srv, url = base.start_nordarch_ui(["--no-cache"], proj_dir)
        try:
            base.navigate_and_wait(cdp, url)
            if cdp.eval("document.documentElement.lang !== 'sv'"):
                cdp.click_selector("#btn-lang-sv")
                base.wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))

            # 1. Toppbar visar Inkorg med räknare (2)
            drift_btn_text = cdp.eval("document.getElementById('btn-drift').innerText") or ""
            assert "Inkorg" in drift_btn_text, f"Förväntade Inkorg-etikett, fick: {drift_btn_text}"
            badge_text = cdp.eval("document.getElementById('count-drift').textContent") or ""
            assert badge_text.strip() == "2", f"Förväntade 2 väntande förslag i badge, fick: {badge_text}"

            # 2. Öppna Morgonfacket och kontrollera båda nya förslagstyperna
            cdp.click_selector("#btn-drift")
            base.wait_until(
                lambda: "prop_learn" in (cdp.eval("document.getElementById('side-panel').innerText") or "")
                and "prop_dup" in (cdp.eval("document.getElementById('side-panel').innerText") or ""),
                msg="Morgonfacket visade inte båda förslagen",
            )
            inbox_txt = cdp.eval("document.getElementById('side-panel').innerText") or ""
            assert "Lärdom" in inbox_txt, f"Saknar 'Lärdom'-tagg i Morgonfacket: {inbox_txt}"
            assert "Dubblett" in inbox_txt, f"Saknar 'Dubblett'-tagg i Morgonfacket: {inbox_txt}"
            cdp.screenshot(base.SHOTS_DIR / "27_etapp15_morgonfack.png")

            # 3. Godkänn LearningAdd och AllowDuplicate via UI
            cdp.click_selector('.btn-approve-prop[data-prop-id="prop_learn"]')
            base.wait_until(
                lambda: not (proj_dir / ".nordarch" / "proposals" / "prop_learn.json").exists()
                and (proj_dir / "docs" / "learnings" / "core_calc.md").is_file(),
                msg="docs/learnings/core_calc.md skapades inte vid godkännande",
            )
            md_content = (proj_dir / "docs" / "learnings" / "core_calc.md").read_text(encoding="utf-8")
            assert "Håll all beräkning ren och deterministisk åäö" in md_content

            cdp.click_selector('.btn-approve-prop[data-prop-id="prop_dup"]')
            base.wait_until(
                lambda: not (proj_dir / ".nordarch" / "proposals" / "prop_dup.json").exists(),
                msg="prop_dup.json togs inte bort vid godkännande",
            )
            arch_after = json.loads((proj_dir / "docs" / "arch.json").read_text(encoding="utf-8"))
            assert "helper_dup" in arch_after.get("rules", {}).get("allow_duplicate_symbols", [])

            # 4. Klicka på core_calc och verifiera att lärdomen syns direkt i Klosskortet
            cdp.click_selector("#btn-close-drift")
            pt = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'core_calc'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt["x"], pt["y"])
            base.wait_until(
                lambda: "Håll all beräkning ren och deterministisk åäö"
                in (cdp.eval("document.getElementById('side-panel').innerText") or ""),
                msg="Godkänd lärdom dök inte upp i Klosskortet för core_calc",
            )
            cdp.screenshot(base.SHOTS_DIR / "28_etapp15_klosskort_learnings.png")

            # 5. Öppna Trend-panelen och verifiera sparkline + 3 commits + delta
            cdp.click_selector("#btn-trend")
            base.wait_until(
                lambda: cdp.eval("document.querySelector('#side-panel svg polyline') !== null"),
                msg="Trend-panelens SVG-sparkline renderades inte",
            )
            trend_txt = cdp.eval("document.getElementById('side-panel').innerText") or ""
            assert "Commit 3: stabilt grönt läge" in trend_txt, trend_txt
            assert "Commit 1: start med cirkelbrott" in trend_txt, trend_txt
            cdp.screenshot(base.SHOTS_DIR / "29_etapp16_trend.png")

            # 6. Verifiera GET /api/export.svg med nordic_pine-tema + UI-knappar PNG & SVG
            with urllib.request.urlopen(f"{url}/api/export.svg?theme=nordic_pine&hide_detours=true") as resp:
                assert resp.status == 200
                ctype = resp.headers.get("Content-Type", "")
                assert "image/svg+xml" in ctype, f"Fel Content-Type: {ctype}"
                svg_body = resp.read().decode("utf-8")
                assert svg_body.startswith("<svg ") and svg_body.endswith("</svg>")
                assert "#0e1210" in svg_body, "Nordic Pine-bakgrund saknas i exporterad SVG"

            cdp.click_selector("#btn-export-png")
            base.wait_until(
                lambda: "PNG" in (cdp.eval("document.getElementById('toast').textContent") or ""),
                msg="PNG-export visade ingen bekräftelse-toast",
            )
            cdp.click_selector("#btn-export-svg")
            base.wait_until(
                lambda: "SVG" in (cdp.eval("document.getElementById('toast').textContent") or ""),
                msg="SVG-export visade ingen bekräftelse-toast",
            )

            assert not cdp.errors, f"Oväntade webbläsarfel: {cdp.errors}"
        finally:
            srv.terminate()
            srv.wait(timeout=5)

        # --- Del 2: Skrivskyddat läge (--root) blockerar godkännande ---
        write_text(
            proj_dir / ".nordarch" / "proposals" / "prop_ro.json",
            json.dumps(
                {
                    "schema_version": 1,
                    "id": "prop_ro",
                    "author": "agent-ro",
                    "reason": "Ska vara låst i skrivskyddat läge",
                    "payload": {"kind": "allow_duplicate", "symbol": "locked_sym"},
                },
                indent=2,
            ),
        )
        srv_ro, url_ro = base.start_nordarch_ui(["--root", str(proj_dir), "--no-cache"], base.ROOT)
        try:
            base.navigate_and_wait(cdp, url_ro)
            cdp.click_selector("#btn-drift")
            base.wait_until(
                lambda: "prop_ro" in (cdp.eval("document.getElementById('side-panel').innerText") or ""),
                msg="prop_ro syntes inte i skrivskyddat Morgonfack",
            )
            disabled = cdp.eval(
                "Boolean(document.querySelector('.btn-approve-prop[data-prop-id=\"prop_ro\"]')?.disabled)"
            )
            assert disabled, "Godkänn-knappen ska vara inaktiverad i skrivskyddat läge (--root)"

            req = urllib.request.Request(
                f"{url_ro}/api/drift/approve",
                data=json.dumps({"proposal_id": "prop_ro"}).encode("utf-8"),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            try:
                urllib.request.urlopen(req)
                raise AssertionError("POST /api/drift/approve borde ha nekat i --root-läge")
            except urllib.error.HTTPError as err:
                assert err.code == 403, f"Förväntade HTTP 403, fick {err.code}"
        finally:
            srv_ro.terminate()
            srv_ro.wait(timeout=5)

        print("OK: Alla Etapp 15-16 E2E-kontroller gröna (Morgonfack, Lärdomar, Trend, SVG/PNG-export, --root).")
        return 0
    finally:
        cdp.close()
        edge_proc.terminate()
        try:
            edge_proc.wait(timeout=5)
        except Exception:
            edge_proc.kill()
        shutil.rmtree(tmp_dir, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
