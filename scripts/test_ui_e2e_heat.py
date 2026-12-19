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


def rects_overlap(a: dict, b: dict) -> bool:
    return (
        a["x"] < b["x"] + b["w"]
        and a["x"] + a["w"] > b["x"]
        and a["y"] < b["y"] + b["h"]
        and a["y"] + a["h"] > b["y"]
    )


def assert_no_coupling_badge_overlaps(snap: dict, context: str) -> None:
    blocks = snap["blocks"]
    zones = snap.get("zones", [])
    badges = []
    for c in snap["renderedHeatCouplings"]:
        pill_w = c.get("pillW") or 42
        badge = {
            "x": c["mx"] - pill_w * 0.5,
            "y": c["my"] - 9.5,
            "w": pill_w,
            "h": 19,
        }
        pair_label = f"{c['block_a']} <-> {c['block_b']}"
        for blk in blocks:
            assert not rects_overlap(badge, blk["rect"]), (
                f"{context}: kopplingsbricka {pair_label} "
                f"({badge}) överlappar kloss '{blk['id']}' ({blk['rect']})"
            )
        for z in zones:
            head_rect = {"x": z["rect"]["x"], "y": z["rect"]["y"], "w": z["rect"]["w"], "h": 36}
            assert not rects_overlap(badge, head_rect), (
                f"{context}: kopplingsbricka {pair_label} "
                f"({badge}) överlappar zonrubrik '{z['id']}' ({head_rect})"
            )
        for prev_label, prev_badge in badges:
            assert not rects_overlap(badge, prev_badge), (
                f"{context}: kopplingsbricka {pair_label} ({badge}) överlappar bricka {prev_label} ({prev_badge})"
            )
        badges.append((pair_label, badge))


def build_tight_rows_fixture(repo: Path) -> None:
    (repo / "docs").mkdir(parents=True, exist_ok=True)
    names = ["alpha", "beta", "c1", "c2", "c3", "c4", "c5", "c6"]
    for name in names:
        (repo / "src" / name).mkdir(parents=True, exist_ok=True)
    arch = {
        "schema_version": 1,
        "meta": {"project": "TightRows", "languages": ["python"], "roots": ["src"]},
        "rules": {"max_file_lines": 600, "allow_cycles": False, "unmapped_file_mode": "warn_quarantine"},
        "zones": [{"id": "core", "name": "Kärna", "layer": 0, "allowed_deps": []}],
        "blocks": [
            {"id": n, "zone": "core", "status": "active", "summary": n, "paths": [f"src/{n}/*.py"]}
            for n in names
        ],
    }
    (repo / "docs" / "arch.json").write_text(json.dumps(arch, indent=2), encoding="utf-8")
    for name in names:
        (repo / "src" / name / "mod.py").write_text(f"def {name}() -> int:\n    return 0\n", encoding="utf-8")
    run_git(repo, ["init"])
    run_git(repo, ["config", "core.autocrlf", "false"])
    run_git(repo, ["add", "."])
    run_git(repo, ["commit", "-m", "initial"], days_ago=12)
    for i in (1, 2, 3):
        (repo / "src" / "alpha" / "mod.py").write_text(f"def alpha() -> int:\n    return {i}\n", encoding="utf-8")
        (repo / "src" / "beta" / "mod.py").write_text(f"def beta() -> int:\n    return {i}\n", encoding="utf-8")
        run_git(repo, ["add", "."])
        run_git(repo, ["commit", "-m", f"tight pair {i}"], days_ago=8 - i * 2)


def main() -> int:
    # Isolera till egen undermapp så skrivskyddade .git-objekt inte blockerar andra E2E-skripts TMP_BASE-rensning
    heat_tmp = ROOT / "target" / "e2e_heat_tmp"
    if heat_tmp.exists():
        shutil.rmtree(heat_tmp, onerror=rm_readonly)
    heat_tmp.mkdir(parents=True, exist_ok=True)
    heat_shots = SHOTS_DIR / "heat"
    heat_shots.mkdir(parents=True, exist_ok=True)

    git_repo = heat_tmp / "heat_git"
    tight_repo = heat_tmp / "heat_tight"
    empty_git_repo = heat_tmp / "heat_empty_git"
    nogit_repo = heat_tmp / "heat_nogit"
    build_git_fixture(git_repo)
    build_tight_rows_fixture(tight_repo)
    write_fixture(empty_git_repo)
    run_git(empty_git_repo, ["init"])
    write_fixture(nogit_repo)
    # Hindra git från att klättra upp till NordArchs överordnade .git-mapp i target/
    (nogit_repo / ".git").write_text("not a git repo", encoding="utf-8")
    before_git = tree_hashes(git_repo)
    before_tight = tree_hashes(tight_repo)
    before_empty = tree_hashes(empty_git_repo)
    before_nogit = tree_hashes(nogit_repo)
    before_self = (ROOT / "docs" / "arch.json").read_bytes()

    edge_proc, cdp = start_headless_edge(heat_tmp / "edge_profile_heat")
    try:
        srv, url = start_nordarch_ui(["--root", str(git_repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url)
            assert cdp.eval("document.getElementById('legend-heat-group').classList.contains('hidden')") is True
            cdp.click_selector("#btn-heat")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatActive === true"))
            wait_until(lambda: cdp.eval("document.querySelectorAll('.heat-card[data-pair-idx]').length === 1"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            snap_30 = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert snap_30["zoneOverlaps"] == 0 and snap_30["blockOverlaps"] == 0, snap_30
            assert snap_30["heatBlockCount"] == 2, f"Bara alpha & beta ska vara heta i 30d: {snap_30}"
            assert len(snap_30["renderedHeatCouplings"]) == 1, snap_30
            assert_no_coupling_badge_overlaps(snap_30, "git_repo_30d")
            assert cdp.eval("document.getElementById('legend-heat-group').classList.contains('hidden')") is False
            leg_sv = cdp.eval("document.getElementById('legend-heat-group').innerText")
            assert "Låg / Medel / Het" in leg_sv and "3c" in leg_sv and "⇄ 3c" in leg_sv, leg_sv
            panel_30 = cdp.eval("document.getElementById('side-panel').innerText")
            assert "alpha" in panel_30 and "beta" in panel_30 and "3 delade commits" in panel_30, panel_30
            cdp.screenshot(heat_shots / "01_heat_30d_dark.png")

            # Öppna teckenförklaring-modalen (SV + mörkt)
            cdp.click_selector("#btn-legend-help")
            wait_until(lambda: cdp.eval("Boolean(document.getElementById('legend-help-modal'))"))
            mod_sv = cdp.eval("document.getElementById('legend-help-modal').innerText")
            assert "Värmelins" in mod_sv and "Låg värme" in mod_sv and "Medel värme" in mod_sv and "Het kloss" in mod_sv, mod_sv
            assert "3c" in mod_sv and "⇄ 3c" in mod_sv, mod_sv
            cdp.screenshot(heat_shots / "06_heat_legend_modal_sv_dark.png")
            cdp.click_selector("#btn-legend-modal-done")
            wait_until(lambda: cdp.eval("!document.getElementById('legend-help-modal')"))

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
            leg_en = cdp.eval("document.getElementById('legend-heat-group').innerText")
            assert "Low / Med / Hot" in leg_en and "Hidden Git coupling" in leg_en, leg_en
            panel_en = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Change Heat (90d)" in panel_en and "HIDDEN GIT COUPLINGS" in panel_en.upper(), panel_en
            cdp.screenshot(heat_shots / "03_heat_light_en.png")

            # Öppna teckenförklaring-modalen (EN + ljust)
            cdp.click_selector("#btn-legend-help")
            wait_until(lambda: cdp.eval("Boolean(document.getElementById('legend-help-modal'))"))
            mod_en = cdp.eval("document.getElementById('legend-help-modal').innerText")
            assert "Heat lens" in mod_en and "Low heat" in mod_en and "Medium heat" in mod_en and "Hot block" in mod_en, mod_en
            assert "3c" in mod_en and "⇄ 3c" in mod_en, mod_en
            cdp.screenshot(heat_shots / "07_heat_legend_modal_en_light.png")
            cdp.click_selector("#btn-legend-modal-done")
            wait_until(lambda: cdp.eval("!document.getElementById('legend-help-modal')"))

            # Byt till färgblindstema och verifiera Okabe-Ito-variabler
            cdp.click_selector("#btn-theme")
            wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'colorblind'"))
            cb_vars = cdp.eval("({h1: getComputedStyle(document.documentElement).getPropertyValue('--heat-1').trim(), h2: getComputedStyle(document.documentElement).getPropertyValue('--heat-2').trim(), h3: getComputedStyle(document.documentElement).getPropertyValue('--heat-3').trim()})")
            assert cb_vars == {"h1": "#0072b2", "h2": "#e69f00", "h3": "#d55e00"}, cb_vars
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")

            # Kontrollera även högkontrasttemat med värmelins och teckenförklaring-modal öppen
            cdp.eval("document.getElementById('select-theme').value = 'high_contrast'; document.getElementById('select-theme').dispatchEvent(new Event('change'));")
            wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'high_contrast'"))
            hc_vars = cdp.eval("({h1: getComputedStyle(document.documentElement).getPropertyValue('--heat-1').trim(), h2: getComputedStyle(document.documentElement).getPropertyValue('--heat-2').trim(), h3: getComputedStyle(document.documentElement).getPropertyValue('--heat-3').trim()})")
            assert hc_vars == {"h1": "#0072b2", "h2": "#e69f00", "h3": "#d55e00"}, hc_vars
            cdp.click_selector("#btn-legend-help")
            wait_until(lambda: cdp.eval("Boolean(document.getElementById('legend-help-modal'))"))
            cdp.screenshot(heat_shots / "11_heat_high_contrast_modal_en.png")
            cdp.click_selector("#btn-legend-modal-done")
            wait_until(lambda: cdp.eval("!document.getElementById('legend-help-modal')"))
            cdp.eval("document.getElementById('select-theme').value = 'colorblind'; document.getElementById('select-theme').dispatchEvent(new Event('change'));")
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

            # Klicka Rensa på par-banner -> avmarkerar paret men håller värmelinsen öppen; klicka Rensa igen -> stänger värmelinsen och döljer heat-legend
            cdp.click_selector("#stage-banner-clear")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedHeatPair === null && window.__NORDARCH_DEBUG__.getSnapshot().heatActive === true"))
            cdp.click_selector("#stage-banner-clear")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatActive === false"))
            assert cdp.eval("document.getElementById('legend-heat-group').classList.contains('hidden')") is True

            # Syntetiskt prov för 2 000-commit-tak-notis (.heat-cap-note) och högt commit-tal (2000c)
            cdp.eval("""
              window.__ORIG_FETCH__ = window.fetch;
              window.fetch = async (url, opts) => {
                if (String(url).startsWith('/api/heat')) {
                  return new Response(JSON.stringify({
                    available: true,
                    report: {
                      project: 'HeatDemo',
                      window_days: 30,
                      min_shared_commits: 2,
                      zone_filter: null,
                      total_commits: 2000,
                      commit_limit: 2000,
                      commit_limit_reached: true,
                      analyzed_commits: 2000,
                      cochange_commits: 0,
                      skipped_bulk_commits: 0,
                      max_block_commits: 2000,
                      hot_block_count: 1,
                      code_coupled_count: 0,
                      blocks: [{
                        block_id: 'alpha',
                        zone_id: 'core',
                        commits: 2000,
                        file_touches: 2000,
                        lines_added: 4000,
                        lines_deleted: 1200,
                        churn_lines: 5200,
                        heat_pct: 100,
                        heat_level: 3,
                        last_commit_date: '2026-12-19',
                        hot_files: [{ path: 'src/alpha/mod.py', commits: 2000, churn_lines: 5200 }],
                      }],
                      hidden_couplings: [],
                    },
                  }), { status: 200, headers: { 'Content-Type': 'application/json' } });
                }
                return window.__ORIG_FETCH__(url, opts);
              };
            """)
            try:
                cdp.click_selector("#btn-lang-sv")
                wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))
                cdp.click_selector("#btn-heat")
                wait_until(lambda: cdp.eval("Boolean(document.querySelector('.heat-cap-note'))"))
                cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
                note_sv = cdp.eval("document.querySelector('.heat-cap-note').innerText")
                assert "2" in note_sv and "000" in note_sv, note_sv
                cdp.screenshot(heat_shots / "10_heat_cap_and_high_commits_sv.png")
                cdp.click_selector("#btn-lang-en")
                wait_until(lambda: cdp.eval("document.documentElement.lang === 'en'"))
                note_en = cdp.eval("document.querySelector('.heat-cap-note').innerText")
                assert "2,000" in note_en, note_en
                cdp.click_selector("#btn-heat")
                wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatActive === false"))
            finally:
                cdp.eval("if (window.__ORIG_FETCH__) { window.fetch = window.__ORIG_FETCH__; delete window.__ORIG_FETCH__; }")

            assert tree_hashes(git_repo) == before_git, "Skrivskyddat Git-repo modifierades!"
            print("Heat E2E Git OK: 30d/90d, legend/modal, kopplingsbåge, panel, AI-uppdrag, teman, SV/EN, 2000c-taknotis, 0 skrivningar")
        finally:
            srv.terminate()
            srv.wait(timeout=5)

        # Tät flerradszon: horisontell dold kopplingsbåge får inte lägga brickan över klossraden direkt under
        srv_t, url_t = start_nordarch_ui(["--root", str(tight_repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url_t)
            cdp.click_selector("#btn-heat")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().renderedHeatCouplings.length === 1"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            snap_t = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert snap_t["renderedHeatCouplings"][0]["sameRow"] is True, snap_t
            assert_no_coupling_badge_overlaps(snap_t, "tight_rows")
            cdp.screenshot(heat_shots / "09_heat_tight_rows_dark.png")
            assert tree_hashes(tight_repo) == before_tight, "Tätt Git-repo modifierades!"
            print("Heat E2E Tight Rows OK: horisontell båge undviker klossrad under, 0 överlapp")
        finally:
            srv_t.terminate()
            srv_t.wait(timeout=5)

        # Tomt Git-repo (0 commits) ska visa rent tomt-meddelande utan fel
        srv_e, url_e = start_nordarch_ui(["--root", str(empty_git_repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url_e)
            cdp.click_selector("#btn-heat")
            wait_until(lambda: "Inga källkodsändringar hittades" in (cdp.eval("document.getElementById('side-panel').innerText") or ""))
            em_txt = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Ingen Git-historik tillgänglig" not in em_txt, em_txt
            assert tree_hashes(empty_git_repo) == before_empty, "Tomt Git-repo modifierades!"
            print("Heat E2E Empty Git (0 commits) OK: rent tomt-meddelande, 0 skrivningar")
        finally:
            srv_e.terminate()
            srv_e.wait(timeout=5)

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

        # NordArchs egen värmelins (flera dolda kopplingsbågar samtidigt, skrivskyddad)
        srv_self, url_self = start_nordarch_ui(["--root", str(ROOT), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url_self)
            cdp.click_selector("#btn-heat")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().heatActive === true && window.__NORDARCH_DEBUG__.getSnapshot().renderedHeatCouplings.length >= 4"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            snap_self = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert snap_self["zoneOverlaps"] == 0 and snap_self["blockOverlaps"] == 0, snap_self
            assert_no_coupling_badge_overlaps(snap_self, "nordarch_self_heat")
            cdp.screenshot(heat_shots / "08_nordarch_self_heat_dark.png")
            assert (ROOT / "docs" / "arch.json").read_bytes() == before_self, "NordArch docs/arch.json ändrades!"
            print(f"Heat E2E NordArch Self OK: {len(snap_self['renderedHeatCouplings'])} bågar, 0 överlapp")
        finally:
            srv_self.terminate()
            srv_self.wait(timeout=5)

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
