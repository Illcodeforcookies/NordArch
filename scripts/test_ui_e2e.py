import json
import shutil
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ui_e2e_harness import (  # noqa: E402
    EXE,
    ROOT,
    SHOTS_DIR,
    TMP_BASE,
    navigate_and_wait,
    start_headless_edge,
    start_nordarch_ui,
    tree_hashes,
    wait_until,
)


def build_problem_fixture(base: Path) -> None:
    (base / "docs").mkdir(parents=True, exist_ok=True)
    (base / "src").mkdir(parents=True, exist_ok=True)
    (base / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": "ProblemCity", "languages": ["python"], "roots": ["src"]},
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
                    {"id": "analysis", "name": "Analys", "layer": 1, "allowed_deps": ["core"]},
                    {"id": "adapters", "name": "Adapters", "layer": 1, "allowed_deps": ["core", "analysis"]},
                    {"id": "app", "name": "Gränssnitt", "layer": 2, "allowed_deps": ["core", "analysis", "adapters"]},
                ],
                "blocks": [
                    {"id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/model.py"], "facade": "src/model.py"},
                    {"id": "gates", "zone": "analysis", "status": "active", "tags": ["pure"], "summary": "Grindar", "paths": ["src/gates.py"]},
                    {"id": "store", "zone": "adapters", "status": "active", "tags": ["io"], "summary": "Lagring", "paths": ["src/store.py"]},
                    {"id": "cli", "zone": "app", "status": "active", "tags": ["io"], "summary": "CLI", "paths": ["src/cli.py"]},
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    (base / "src" / "model.py").write_text("class Item:\n    pass\n", encoding="utf-8")
    (base / "src" / "gates.py").write_text("import model\nimport store\n", encoding="utf-8")
    (base / "src" / "store.py").write_text("import model\n" + ("# rad\n" * 559), encoding="utf-8")
    (base / "src" / "cli.py").write_text("import model\nimport gates\nimport store\n", encoding="utf-8")
    (base / "src" / "ny_drift.py").write_text("# ny okänd fil\n", encoding="utf-8")


def build_stress_500(base: Path) -> None:
    (base / "docs").mkdir(parents=True, exist_ok=True)
    (base / "src").mkdir(parents=True, exist_ok=True)
    zones = []
    prev = []
    for z in range(8):
        zid = f"z{z}"
        zones.append({
            "id": zid,
            "name": f"Kvarter {z}",
            "layer": 0 if z == 0 else ((z - 1) // 3 + 1),
            "allowed_deps": list(prev),
            **({"display": "bus"} if z == 0 else {}),
        })
        prev.append(zid)
    blocks = []
    for i in range(500):
        z = i % 8
        bid = f"k_{i:03d}"
        fpath = f"src/{bid}.py"
        blocks.append({
            "id": bid,
            "zone": f"z{z}",
            "status": "active",
            "tags": ["pure"],
            "summary": f"Kloss {i}",
            "paths": [fpath],
        })
        imp = f"import k_{i % 8:03d}\n" if i >= 8 else ""
        (base / fpath).write_text(imp + "x = 1\n", encoding="utf-8")
    (base / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": "Stress500", "languages": ["python"], "roots": ["src"]},
                "rules": {"max_file_lines": 600, "allow_cycles": False, "unmapped_file_mode": "warn_quarantine", "forbid_tag_deps": []},
                "zones": zones,
                "blocks": blocks,
            }
        ),
        encoding="utf-8",
    )


def main() -> int:
    assert EXE.is_file(), f"Saknar {EXE}; kör cargo build --release först"
    if TMP_BASE.exists():
        shutil.rmtree(TMP_BASE)
    TMP_BASE.mkdir(parents=True, exist_ok=True)
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    edge_proc, cdp = start_headless_edge(TMP_BASE / "edge_profile")
    try:
        # --- Scenario A: NordArch skrivskyddat via --root ---
        na_cache = TMP_BASE / "nordarch_cache.json"
        srv_a, url_a = start_nordarch_ui(["--root", str(ROOT), "--cache", str(na_cache)], ROOT)
        try:
            load_ms = navigate_and_wait(cdp, url_a)
            if cdp.eval("document.documentElement.lang !== 'sv'"):
                cdp.click_selector("#btn-lang-sv")
                wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))
            if cdp.eval("document.documentElement.dataset.theme === 'colorblind'"):
                cdp.click_selector("#btn-theme")
                wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'default'"))
            snap = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert snap["zoneOverlaps"] == 0 and snap["blockOverlaps"] == 0, snap
            assert cdp.eval("document.getElementById('readonly-badge').classList.contains('hidden')") is False
            cdp.screenshot(SHOTS_DIR / "01_nordarch_stadsplan.png")

            cdp.click_selector("#btn-zoom-system")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zoomLevel === 'system'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "02_nordarch_systemvy.png")

            cdp.click_selector("#btn-zoom-city")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zoomLevel === 'city'"))
            pt = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'analyzer'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt["x"], pt["y"])
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'analyzer'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "03_nordarch_klosskort.png")

            cdp.key("k", "KeyK", 75, modifiers=2)
            wait_until(lambda: cdp.eval("!document.getElementById('spotlight-backdrop').classList.contains('hidden')"))
            cdp.call("Input.insertText", {"text": "schema"})
            time.sleep(0.1)
            cdp.key("Enter", "Enter", 13)
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().spotlightPrimary === 'schema'"))
            cdp.click_selector("#btn-copy-mission")
            prompt = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''"))
            assert "UPPDRAG (NordArch):" in prompt and "MÅLKLOSS: schema" in prompt and "nordarch focus schema" in prompt, prompt
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "04_nordarch_ctrlk.png")

            # Verifiera Dokument-panelen och Ctrl+K-sökning på dokument
            cdp.click_selector("#btn-docs")
            wait_until(lambda: "Arkitekturöversikt" in (cdp.eval("document.getElementById('side-panel').innerText") or ""))
            assert cdp.eval("document.getElementById('side-panel').scrollTop") == 0
            cdp.screenshot(SHOTS_DIR / "07_nordarch_dokument.png")
            cdp.key("k", "KeyK", 75, modifiers=2)
            wait_until(lambda: cdp.eval("!document.getElementById('spotlight-backdrop').classList.contains('hidden')"))
            cdp.call("Input.insertText", {"text": "LGPL"})
            time.sleep(0.1)
            cdp.key("Enter", "Enter", 13)
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('.doc-card.active'))"))

            # Växla till Engelska och verifiera UI + AI-uppdrag inkl. DOCS:
            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: "Problems only" in (cdp.eval("document.getElementById('btn-problems').innerText") or ""))
            assert "Docs" in (cdp.eval("document.getElementById('btn-docs').innerText") or "")
            pt_s = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'schema'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt_s["x"], pt_s["y"])
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'schema'"))
            cdp.click_selector("#btn-copy-mission")
            en_prompt = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''") if "MISSION (NordArch):" in (cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''")) else "")
            assert "TARGET BLOCK: schema" in en_prompt and "DOCS:" in en_prompt, en_prompt
            assert "FORBIDDEN: No cycles; MUST NOT call" in en_prompt and "får EJ" not in en_prompt, en_prompt
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "08_nordarch_english.png")
            cdp.click_selector("#btn-lang-sv")
            wait_until(lambda: "Bara problem" in (cdp.eval("document.getElementById('btn-problems').innerText") or ""))

            print(f"Scenario A OK: laddtid {load_ms:.1f} ms, 0 överlapp, Ctrl+K, Dokument & SV/EN OK")
        finally:
            srv_a.terminate()
            srv_a.wait(timeout=5)

        # --- Scenario B: Problem, omvägar, drift, kvartersdragning + skrivskydd ---
        fix_dir = TMP_BASE / "fixture_prob"
        build_problem_fixture(fix_dir)
        srv_b, url_b = start_nordarch_ui([], fix_dir)
        try:
            navigate_and_wait(cdp, url_b)
            edges_hidden = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().visibleBlockEdgeCount")
            cdp.click_selector("#btn-detours")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            edges_shown = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().visibleBlockEdgeCount")
            assert edges_shown > edges_hidden, f"Dölj omvägar ska minska kanter ({edges_hidden} vs {edges_shown})"
            cdp.click_selector("#btn-detours")

            cdp.click_selector("#btn-problems")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            assert cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().onlyProblems === true")
            cdp.screenshot(SHOTS_DIR / "05_bara_problem.png")
            cdp.click_selector("#btn-problems")

            cdp.click_selector("#btn-drift")
            drift_txt = wait_until(lambda: "ny_drift.py" in (cdp.eval("document.getElementById('side-panel').innerText") or ""))
            assert drift_txt
            cdp.click_selector("#btn-drift")

            # Färgblind-säkert tema + problemsymboler (persisteras med layout)
            cdp.click_selector("#btn-theme")
            wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'colorblind'"))
            assert cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().theme === 'colorblind'")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "09_colorblind_mode.png")

            app_z = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zones.find(z => z.id === 'app')")
            p1 = cdp.eval(f"window.__NORDARCH_DEBUG__.worldToClient({app_z['rect']['x'] + 60}, {app_z['rect']['y'] + 20})")
            cdp.drag(p1["x"], p1["y"], p1["x"] + 90, p1["y"] + 30)
            wait_until(
                lambda: "Layout sparad till docs/arch.layout.json" in (cdp.eval("document.getElementById('toast').textContent") or ""),
                msg="Layoutsparning bekräftades inte i UI",
            )
            assert (fix_dir / "docs" / "arch.layout.json").is_file(), "arch.layout.json saknas efter sparning"
            moved_x = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zones.find(z => z.id === 'app').rect.x")
            assert abs(moved_x - app_z["rect"]["x"]) > 20

            navigate_and_wait(cdp, url_b)
            reloaded_x = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zones.find(z => z.id === 'app').rect.x")
            assert abs(reloaded_x - moved_x) < 1.5, f"Sparad position gick förlorad: {moved_x} vs {reloaded_x}"
            assert cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().theme === 'colorblind'"), "Färgblindstema ska persisteras"
            cdp.click_selector("#btn-theme")
            wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'default'"))
            print("Scenario B OK: Bara problem, Dölj omvägar, Drift, Färgblindstema och kvartersdragning persisterad")
        finally:
            srv_b.terminate()
            srv_b.wait(timeout=5)

        before_ro = tree_hashes(fix_dir)
        srv_ro, url_ro = start_nordarch_ui(["--root", str(fix_dir), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url_ro)
            app_z = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zones.find(z => z.id === 'app')")
            p1 = cdp.eval(f"window.__NORDARCH_DEBUG__.worldToClient({app_z['rect']['x'] + 60}, {app_z['rect']['y'] + 20})")
            cdp.drag(p1["x"], p1["y"], p1["x"] + 40, p1["y"] + 20)
            time.sleep(0.2)
            assert before_ro == tree_hashes(fix_dir), "Skrivskyddat läge ändrade filer i målmappen!"
            print("Scenario B2 OK: Skrivskyddat --root lämnade 0 ändrade filer på disk")
        finally:
            srv_ro.terminate()
            srv_ro.wait(timeout=5)

        # --- Scenario C: 500-noders stresstest ---
        stress_dir = TMP_BASE / "stress_500"
        build_stress_500(stress_dir)
        srv_c, url_c = start_nordarch_ui(["--root", str(stress_dir), "--no-cache"], ROOT)
        try:
            stress_load_ms = navigate_and_wait(cdp, url_c)
            snap_sys = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert snap_sys["zoomLevel"] == "system" and len(snap_sys["blocks"]) == 500
            cdp.click_selector("#btn-zoom-city")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zoomLevel === 'city'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            snap_city = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert snap_city["zoneOverlaps"] == 0 and snap_city["blockOverlaps"] == 0, snap_city

            frame_times = cdp.eval(
                "(() => { const times = []; for (let i = 0; i < 15; i++) { "
                "document.getElementById('btn-zoom-in').click(); "
                "window.__NORDARCH_DEBUG__.panBy(12, 8); "
                "window.__NORDARCH_DEBUG__.renderNow(); "
                "times.push(window.__NORDARCH_DEBUG__.getSnapshot().lastFrameMs); "
                "} return times; })()"
            )
            avg_ms = sum(frame_times) / len(frame_times)
            assert avg_ms <= 16.6, f"500-noders ramtid för långsam: {avg_ms:.2f} ms"
            cdp.key("k", "KeyK", 75, modifiers=2)
            wait_until(lambda: cdp.eval("!document.getElementById('spotlight-backdrop').classList.contains('hidden')"))
            cdp.call("Input.insertText", {"text": "k_250"})
            meta_txt = wait_until(lambda: cdp.eval("document.getElementById('spotlight-meta').textContent") if "1 träffar" in (cdp.eval("document.getElementById('spotlight-meta').textContent") or "") else "")
            search_ms = float(meta_txt.split("(")[1].split(" ")[0])
            assert search_ms < 16.0, f"Ctrl+K 500-sökning tog {search_ms} ms (>= 16 ms)"
            cdp.key("Escape", "Escape", 27)
            cdp.click_selector("#btn-fit")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "06_stress_500_nodes.png")
            print(f"Scenario C OK: 500 noder laddade på {stress_load_ms:.1f} ms, snitt-ramtid {avg_ms:.2f} ms (<= 16.6 ms), Ctrl+K {meta_txt}, 0 överlapp")
        finally:
            srv_c.terminate()
            srv_c.wait(timeout=5)

        assert not cdp.errors, f"Webbläsarfel upptäcktes: {cdp.errors}"
        print(f"ALLA UI E2E-KLICKTESTER GRÖNA! Skärmdumpar i: {SHOTS_DIR}")
        return 0
    finally:
        cdp.close()
        edge_proc.terminate()
        try:
            edge_proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            edge_proc.kill()
        shutil.rmtree(TMP_BASE, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
