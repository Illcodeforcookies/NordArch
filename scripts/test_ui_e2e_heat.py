import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from ui_e2e_harness import (
    ROOT,
    SHOTS_DIR,
    navigate_and_wait,
    rm_readonly,
    start_headless_edge,
    start_nordarch_ui,
    tree_hashes,
    wait_until,
)


def run_git(repo: Path, args: list[str], days_ago: int | None = None) -> None:
    env = os.environ.copy()
    env["GIT_AUTHOR_NAME"] = "NordArch E2E"
    env["GIT_AUTHOR_EMAIL"] = "e2e@example.invalid"
    env["GIT_COMMITTER_NAME"] = "NordArch E2E"
    env["GIT_COMMITTER_EMAIL"] = "e2e@example.invalid"
    if days_ago is not None:
        stamp = f"@{int(time.time()) - days_ago * 86400} +0000"
        env["GIT_AUTHOR_DATE"] = stamp
        env["GIT_COMMITTER_DATE"] = stamp
    res = subprocess.run(
        ["git", "-C", str(repo), *args],
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    assert res.returncode == 0, f"git {args} fail: {res.stderr}"


def write_fixture(repo: Path) -> None:
    (repo / "docs").mkdir(parents=True, exist_ok=True)
    for blk in ("alpha", "beta", "gamma"):
        (repo / "src" / blk).mkdir(parents=True, exist_ok=True)
    arch = {
        "schema_version": 1,
        "meta": {"project": "HeatDemo", "languages": ["python"], "roots": ["src"]},
        "rules": {"max_file_lines": 600, "allow_cycles": False, "unmapped_file_mode": "warn_quarantine"},
        "zones": [
            {"id": "core", "name": "Kärna", "layer": 0, "allowed_deps": []},
            {"id": "app", "name": "App", "layer": 1, "allowed_deps": ["core"]},
        ],
        "blocks": [
            {"id": "alpha", "zone": "core", "status": "active", "summary": "Alpha", "paths": ["src/alpha/*.py"]},
            {"id": "beta", "zone": "core", "status": "active", "summary": "Beta", "paths": ["src/beta/*.py"]},
            {"id": "gamma", "zone": "app", "status": "active", "summary": "Gamma", "paths": ["src/gamma/*.py"]},
        ],
    }
    (repo / "docs" / "arch.json").write_text(json.dumps(arch, indent=2), encoding="utf-8")
    (repo / "src" / "alpha" / "mod.py").write_text("def a() -> int:\n    return 0\n", encoding="utf-8")
    (repo / "src" / "beta" / "mod.py").write_text("def b() -> int:\n    return 0\n", encoding="utf-8")
    (repo / "src" / "gamma" / "mod.py").write_text(
        "from alpha.mod import a\n\ndef g() -> int:\n    return a()\n", encoding="utf-8"
    )


def build_git_fixture(repo: Path) -> None:
    write_fixture(repo)
    run_git(repo, ["init"])
    run_git(repo, ["config", "core.autocrlf", "false"])
    run_git(repo, ["add", "."])
    run_git(repo, ["commit", "-m", "initial"], days_ago=75)

    for i in (1, 2):
        (repo / "src" / "gamma" / "mod.py").write_text(
            f"from alpha.mod import a\n\ndef g() -> int:\n    return a() + {i}\n", encoding="utf-8"
        )
        run_git(repo, ["add", "."])
        run_git(repo, ["commit", "-m", f"gamma {i}"], days_ago=54 - i * 3)

    for i in (1, 2, 3):
        (repo / "src" / "alpha" / "mod.py").write_text(f"def a() -> int:\n    return {i}\n", encoding="utf-8")
        (repo / "src" / "beta" / "mod.py").write_text(f"def b() -> int:\n    return {i}\n", encoding="utf-8")
        run_git(repo, ["add", "."])
        run_git(repo, ["commit", "-m", f"pair {i}"], days_ago=8 - i * 2)


def main() -> int:
    # Isolera till egen undermapp så skrivskyddade .git-objekt inte blockerar andra E2E-skripts TMP_BASE-rensning
    heat_tmp = ROOT / "target" / "e2e_heat_tmp"
    if heat_tmp.exists():
        shutil.rmtree(heat_tmp, onerror=rm_readonly)
    heat_tmp.mkdir(parents=True, exist_ok=True)
    heat_shots = SHOTS_DIR / "heat"
    heat_shots.mkdir(parents=True, exist_ok=True)

    git_repo = heat_tmp / "heat_git"
    nogit_repo = heat_tmp / "heat_nogit"
    build_git_fixture(git_repo)
    write_fixture(nogit_repo)
    # Hindra git från att klättra upp till NordArchs överordnade .git-mapp i target/
    (nogit_repo / ".git").write_text("not a git repo", encoding="utf-8")
    before_git = tree_hashes(git_repo)
    before_nogit = tree_hashes(nogit_repo)

    edge_proc, cdp = start_headless_edge(heat_tmp / "edge_profile_heat")
    try:
        srv, url = start_nordarch_ui(["--root", str(git_repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url)
            cdp.click_selector("#btn-heat")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatActive === true"))
            wait_until(lambda: cdp.eval("document.querySelectorAll('.heat-card[data-pair-idx]').length === 1"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            snap_30 = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert snap_30["zoneOverlaps"] == 0 and snap_30["blockOverlaps"] == 0, snap_30
            assert snap_30["heatBlockCount"] == 2, f"Bara alpha & beta ska vara heta i 30d: {snap_30}"
            assert len(snap_30["renderedHeatCouplings"]) == 1, snap_30
            panel_30 = cdp.eval("document.getElementById('side-panel').innerText")
            assert "alpha" in panel_30 and "beta" in panel_30 and "3 delade commits" in panel_30, panel_30
            cdp.screenshot(heat_shots / "01_heat_30d_dark.png")

            # Klicka på dold koppling i panelen -> lyser upp paret + kopiera AI-uppdrag
            cdp.click_selector(".heat-card[data-pair-idx='0']")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedHeatPair !== null"))
            banner = cdp.eval("document.getElementById('stage-banner-text').textContent")
            assert "alpha" in banner and "beta" in banner, banner
            cdp.click_selector(".btn-heat-prompt[data-pair-idx='0']")
            prompt = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''"))
            assert "alpha" in prompt and "beta" in prompt and "src/alpha/mod.py" in prompt, prompt

            # Växla till 90d -> gamma ska bli het
            cdp.click_selector("#btn-heat-90")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatBlockCount === 3"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            panel_90 = cdp.eval("document.getElementById('side-panel').innerText")
            assert "gamma" in panel_90 and "90d" in panel_90, panel_90
            cdp.screenshot(heat_shots / "02_heat_90d_dark.png")

            # Byt till ljust tema + EN
            cdp.eval("document.getElementById('select-theme').value = 'default'; document.getElementById('select-theme').dispatchEvent(new Event('change'));")
            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'default' && document.documentElement.lang === 'en'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            panel_en = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Change Heat (90d)" in panel_en and "HIDDEN GIT COUPLINGS" in panel_en.upper(), panel_en
            cdp.screenshot(heat_shots / "03_heat_light_en.png")

            # Byt till färgblindstema och verifiera inga fel
            cdp.click_selector("#btn-theme")
            wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'colorblind'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")

            # Klicka via canvas-båge i colorblind-tema
            cdp.click_selector("#btn-heat-30")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatBlockCount === 2"))
            coupling = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().renderedHeatCouplings[0]")
            pt = cdp.eval(f"window.__NORDARCH_DEBUG__.worldToClient({coupling['mx']}, {coupling['my']})")
            cdp.click(pt["x"], pt["y"])
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedHeatPair !== null"))
            cdp.screenshot(heat_shots / "04_heat_pair_colorblind_en.png")

            # Klicka Rensa på par-banner -> avmarkerar paret men håller värmelinsen öppen; klicka Rensa igen -> stänger värmelinsen
            cdp.click_selector("#stage-banner-clear")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedHeatPair === null && window.__NORDARCH_DEBUG__.getSnapshot().heatActive === true"))
            cdp.click_selector("#stage-banner-clear")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatActive === false"))

            assert tree_hashes(git_repo) == before_git, "Skrivskyddat Git-repo modifierades!"
            print("Heat E2E Git OK: 30d/90d, kopplingsbåge, panel, AI-uppdrag, teman, SV/EN, 0 skrivningar")
        finally:
            srv.terminate()
            srv.wait(timeout=5)

        # Icke-Git-mapp ska visa vänligt, lokaliserat meddelande (EN) utan svensk Git-feltext eller JS-fel
        srv_ng, url_ng = start_nordarch_ui(["--root", str(nogit_repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url_ng)
            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'en'"))
            cdp.click_selector("#btn-heat")
            wait_until(lambda: "No Git history available" in (cdp.eval("document.getElementById('side-panel').innerText") or ""))
            ng_txt = cdp.eval("document.getElementById('side-panel').innerText")
            assert "This folder has no Git repository" in ng_txt and "Okänd Git-commit" not in ng_txt, ng_txt
            cdp.screenshot(heat_shots / "05_heat_nogit.png")
            assert tree_hashes(nogit_repo) == before_nogit, "Icke-Git-mapp modifierades!"
            print("Heat E2E Non-Git OK: vänligt felkort, 0 JS-fel, 0 skrivningar")
        finally:
            srv_ng.terminate()
            srv_ng.wait(timeout=5)

        assert not cdp.errors, f"Webbläsarfel: {cdp.errors}"
        print(f"ALLA HEAT E2E-TESTER GRÖNA! Skärmdumpar i: {heat_shots}")
        return 0
    finally:
        cdp.close()
        edge_proc.terminate()
        try:
            edge_proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            edge_proc.kill()
        shutil.rmtree(heat_tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
