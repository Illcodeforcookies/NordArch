import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ui_e2e_harness as base  # noqa: E402


def build_project_fixture(root: Path, project_name: str, with_cycle: bool) -> None:
    (root / "docs").mkdir(parents=True, exist_ok=True)
    (root / "src").mkdir(parents=True, exist_ok=True)
    (root / "tests").mkdir(parents=True, exist_ok=True)
    (root / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": project_name, "languages": ["python"], "roots": ["src"]},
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
                        "id": "app_runner",
                        "zone": "app",
                        "status": "active",
                        "tags": ["io"],
                        "summary": "Körare",
                        "paths": ["src/app_runner.py"],
                    },
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    if with_cycle:
        (root / "src" / "core_calc.py").write_text(
            "from app_runner import run_job\ndef compute_volume(x: int) -> int:\n    return run_job(x)\n",
            encoding="utf-8",
        )
    else:
        (root / "src" / "core_calc.py").write_text(
            "def compute_volume(x: int) -> int:\n    return x * 2\n",
            encoding="utf-8",
        )
    (root / "src" / "app_runner.py").write_text(
        "from core_calc import compute_volume\ndef run_job(v: int) -> int:\n    return compute_volume(v)\n",
        encoding="utf-8",
    )
    (root / "tests" / "test_core_calc.py").write_text(
        "from core_calc import compute_volume\ndef test_vol():\n    assert compute_volume(2) == 4\n",
        encoding="utf-8",
    )


def start_ui_with_env(extra_args: list[str], cwd: Path, prefs_path: Path):
    cmd = [str(base.EXE), "ui", "--no-open", "--port", "0", *extra_args]
    env = os.environ.copy()
    env["NORDARCH_PREFS_PATH"] = str(prefs_path)
    proc = subprocess.Popen(
        cmd,
        cwd=str(cwd),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    )
    deadline = time.time() + 10.0
    url = None
    assert proc.stdout is not None
    while time.time() < deadline:
        line = proc.stdout.readline()
        if not line:
            if proc.poll() is not None:
                err = proc.stderr.read() if proc.stderr else ""
                raise RuntimeError(f"nordarch ui avslutades tidigt: {err}")
            time.sleep(0.05)
            continue
        if line.startswith("NordArch UI: "):
            url = line.split("NordArch UI: ", 1)[1].strip()
            break
    if not url:
        proc.kill()
        raise RuntimeError("Hittade ingen NordArch UI URL")
    return proc, url


def main() -> int:
    assert base.EXE.is_file(), f"Saknar {base.EXE}; kör cargo build --release först"
    tmp_dir = base.ROOT / "target" / "e2e_fas4_a_tmp"
    if tmp_dir.exists():
        shutil.rmtree(tmp_dir, onexc=base.rm_readonly)
    tmp_dir.mkdir(parents=True, exist_ok=True)
    base.SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    proj_a = tmp_dir / "ProjAlpha"
    proj_b = tmp_dir / "ProjBeta"
    nested_parent = tmp_dir / "utforskare_mapp"
    proj_nested = nested_parent / "ProjNested"
    preview_only = tmp_dir / "PreviewOnly"
    prefs_path = tmp_dir / "user_prefs.json"
    build_project_fixture(proj_a, "ProjAlpha", with_cycle=True)
    build_project_fixture(proj_b, "ProjBeta", with_cycle=False)
    build_project_fixture(proj_nested, "ProjNested", with_cycle=False)
    (preview_only / "src").mkdir(parents=True, exist_ok=True)
    (preview_only / "src" / "calc.py").write_text("def area(w: int, h: int) -> int:\n    return w * h\n", encoding="utf-8")
    # Ge ProjBeta en befintlig layout med gammalt tema + riktig 2-projekts .sln med ProjectReference
    (proj_b / "docs" / "arch.layout.json").write_text(
        json.dumps({"schema_version": 1, "theme": "default", "zones": {}}, indent=2),
        encoding="utf-8",
    )
    arch_b = json.loads((proj_b / "docs" / "arch.json").read_text(encoding="utf-8"))
    arch_b["meta"]["languages"] = ["python", "csharp"]
    (proj_b / "docs" / "arch.json").write_text(json.dumps(arch_b, indent=2), encoding="utf-8")
    (proj_b / "NordDemo.sln").write_text(
        'Microsoft Visual Studio Solution File, Format Version 12.00\n'
        'Project("{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}") = "NordCore", "src\\NordCore\\NordCore.csproj", "{1111}"\nEndProject\n'
        'Project("{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}") = "NordApp", "src\\NordApp\\NordApp.csproj", "{2222}"\nEndProject\n',
        encoding="utf-8",
    )
    (proj_b / "src" / "NordCore").mkdir(parents=True, exist_ok=True)
    (proj_b / "src" / "NordApp").mkdir(parents=True, exist_ok=True)
    (proj_b / "src" / "NordCore" / "NordCore.csproj").write_text("<Project Sdk=\"Microsoft.NET.Sdk\"></Project>\n", encoding="utf-8")
    (proj_b / "src" / "NordApp" / "NordApp.csproj").write_text(
        "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"..\\NordCore\\NordCore.csproj\" /></ItemGroup></Project>\n",
        encoding="utf-8",
    )

    prefs_path.write_text(
        json.dumps(
            {
                "schema_version": 1,
                "theme": "dark",
                "recent_projects": [
                    {"name": "ProjAlpha", "root": str(proj_a)},
                    {"name": "ProjBeta", "root": str(proj_b)},
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )

    edge_proc, cdp = base.start_headless_edge(tmp_dir / "edge_profile")
    try:
        srv, url = start_ui_with_env(["--no-cache"], proj_a, prefs_path)
        try:
            base.navigate_and_wait(cdp, url)
            # 1. Förvalt standardtema är dark (Obsidian Charcoal)
            base.wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'dark'"))
            # 2. Klicka på klossen core_calc -> verifiera Kopplade tester + Billigast att klippa cirkel
            pt = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'core_calc'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt["x"], pt["y"])
            base.wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'core_calc'"))
            base.wait_until(lambda: "test_core_calc.py" in (cdp.eval("document.getElementById('side-panel').innerText") or ""))
            panel_txt = cdp.eval("document.getElementById('side-panel').innerText") or ""
            assert "billigast att klippa cirkel" in panel_txt.lower() or "cheapest cycle cut" in panel_txt.lower(), panel_txt
            assert "src/core_calc.py → src/app_runner.py" in panel_txt, panel_txt
            assert "import_match" not in panel_txt, f"Rå enum-etikett läckte till UI: {panel_txt}"
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "24_etapp13_14_obsidian_cycle_tests.png")

            # 3. Byt tema till Nordic Pine & Brass och kontrollera att user_prefs sparar det
            cdp.eval("(() => { const s = document.getElementById('select-theme'); s.value = 'nordic_pine'; s.dispatchEvent(new Event('change', { bubbles: true })); })()")
            base.wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'nordic_pine'"))
            def prefs_has(token: str) -> bool:
                try:
                    return token in prefs_path.read_text(encoding="utf-8")
                except OSError:
                    return False

            base.wait_until(lambda: prefs_has("nordic_pine"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "25_etapp13_nordic_pine.png")

            # 3b. Verifiera interaktiv Teckenförklaring + 2-bokstavskoder & klick-hopp till kloss
            cdp.click_selector("#btn-legend-help")
            base.wait_until(lambda: cdp.eval("document.getElementById('legend-help-modal') !== null"))
            legend_txt = cdp.eval("document.getElementById('legend-help-modal').innerText") or ""
            assert "CC" in legend_txt and "core_calc" in legend_txt, f"Saknar 2-bokstavskod CC i teckenförklaring: {legend_txt}"
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "26d_etapp19b_legend_modal.png")
            cdp.click_selector('[data-legend-jump="core_calc"]')
            base.wait_until(lambda: cdp.eval("document.getElementById('action-modal-backdrop').classList.contains('hidden')"))
            base.wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'core_calc'"))

            # 3c. Ta bort falsk/accepterad cirkelflagga med 1 klick i klosskortet -> återställ i systemöversikten
            base.wait_until(lambda: cdp.eval("document.querySelector('#side-panel [data-ignore-cycle]') !== null"))
            cdp.click_selector("#side-panel [data-ignore-cycle]")
            base.wait_until(lambda: cdp.eval("document.querySelector('#side-panel [data-ignore-cycle]') === null"))
            assert "ignored_cycles" in (proj_a / "docs" / "arch.json").read_text(encoding="utf-8")
            cdp.eval("window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))")
            base.wait_until(lambda: cdp.eval("document.querySelector('#side-panel [data-restore-cycle]') !== null"))
            cdp.click_selector("#side-panel [data-restore-cycle]")
            base.wait_until(lambda: cdp.eval("document.querySelector('#side-panel [data-restore-cycle]') === null"))
            base.wait_until(lambda: cdp.eval("document.querySelector('#side-panel [data-ignore-cycle]') !== null"))
            assert "ignored_cycles" not in (proj_a / "docs" / "arch.json").read_text(encoding="utf-8")

            # 4. Verifiera alltid-synlig projektväxlare + modal + felhantering + projektbyte via modal till ProjBeta
            base.wait_until(lambda: not cdp.eval("document.getElementById('select-project').classList.contains('hidden')"))
            assert not cdp.eval("document.getElementById('btn-open-project').classList.contains('hidden')"), "#btn-open-project ska vara synlig"
            has_open_opt = cdp.eval("Array.from(document.getElementById('select-project').options).some(o => o.value === '__open_project__')")
            assert has_open_opt, "Saknar '__open_project__'-alternativ i #select-project"

            cdp.click_selector("#btn-open-project")
            base.wait_until(lambda: cdp.eval("document.getElementById('project-switch-form') !== null"))
            base.wait_until(lambda: "utforskare_mapp" in (cdp.eval("document.getElementById('project-browse-list')?.innerText") or ""))
            base.wait_until(lambda: "PreviewOnly" in (cdp.eval("document.getElementById('project-browse-list')?.innerText") or ""))
            modal_txt = cdp.eval("document.getElementById('action-modal').innerText") or ""
            assert "ProjAlpha" in modal_txt and "ProjBeta" in modal_txt, f"Modalen saknar kända projekt: {modal_txt}"
            assert "förhandsvisning" in modal_txt.lower() or "preview" in modal_txt.lower(), f"Modalen saknar Förhandsvisning-etikett: {modal_txt}"
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "26b_etapp19b_project_modal.png")

            # Spara webbläsarval i modalen
            cdp.eval("(() => { const s = document.getElementById('select-browser-pref'); s.value = 'system'; s.dispatchEvent(new Event('change', { bubbles: true })); })()")
            base.wait_until(lambda: prefs_has("system"))

            # Navigera in i PreviewOnly (utan docs/arch.json) och klicka 'Öppna PreviewOnly (förhandsvisning)' med tomt sökvägsfält!
            sel_preview_into = f'[data-browse-into={json.dumps(str(preview_only.resolve()))}]'
            cdp.click_selector(sel_preview_into)
            base.wait_until(lambda: "previewonly" in (cdp.eval("document.getElementById('btn-project-submit')?.textContent") or "").lower())
            cdp.click_selector("#btn-project-submit")
            base.wait_until(lambda: (cdp.eval("document.getElementById('project-name').textContent") or "").strip() == "PreviewOnly")
            assert not cdp.eval("document.getElementById('readonly-badge').classList.contains('hidden')"), "Förhandsvisning måste visa Skrivskyddat"
            assert not (preview_only / "docs").exists(), "Förhandsvisning får inte skapa docs/ i målmappen"

            # 4b. Verifiera 1-klicks Aktivera projekt från förhandsvisning med förhandsplan -> skarpt läge
            base.wait_until(lambda: not cdp.eval("document.getElementById('btn-activate-project').classList.contains('hidden')"))
            cdp.click_selector("#btn-activate-project")
            base.wait_until(lambda: cdp.eval("document.getElementById('btn-activate-confirm') !== null && !document.getElementById('btn-activate-confirm').disabled"))
            act_txt = cdp.eval("document.getElementById('project-activate-modal').innerText") or ""
            assert "docs/arch.json" in act_txt and "AGENTS.md" in act_txt, f"Saknar setup-plan i modal: {act_txt}"
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "26c_etapp19b_activate_modal.png")
            cdp.click_selector("#btn-activate-confirm")
            base.wait_until(lambda: cdp.eval("document.getElementById('action-modal-backdrop').classList.contains('hidden')"))
            base.wait_until(lambda: cdp.eval("document.getElementById('readonly-badge').classList.contains('hidden')"))
            base.wait_until(lambda: cdp.eval("document.getElementById('btn-activate-project').classList.contains('hidden')"))
            assert (preview_only / "docs" / "arch.json").is_file(), "Aktivering måste skapa docs/arch.json"
            assert (preview_only / "AGENTS.md").is_file(), "Aktivering måste skapa AGENTS.md"

            # Öppna modalen igen, bläddra ner i utforskare_mapp, upp igen med ↑ Upp, bläddra ner och öppna ProjNested
            cdp.click_selector("#btn-open-project")
            base.wait_until(lambda: cdp.eval("document.getElementById('project-switch-form') !== null"))
            base.wait_until(lambda: "utforskare_mapp" in (cdp.eval("document.getElementById('project-browse-list')?.innerText") or ""))
            cdp.click_selector(f'[data-browse-dir={json.dumps(str(nested_parent.resolve()))}]')
            base.wait_until(lambda: "ProjNested" in (cdp.eval("document.getElementById('project-browse-list')?.innerText") or ""))
            cdp.click_selector("#btn-browse-up")
            base.wait_until(lambda: "utforskare_mapp" in (cdp.eval("document.getElementById('project-browse-list')?.innerText") or ""))
            cdp.click_selector(f'[data-browse-dir={json.dumps(str(nested_parent.resolve()))}]')
            sel_nested = f'[data-browse-open={json.dumps(str(proj_nested.resolve()))}]'
            base.wait_until(lambda: cdp.eval(f"document.querySelector({json.dumps(sel_nested)}) !== null"))
            cdp.click_selector(sel_nested)
            base.wait_until(lambda: (cdp.eval("document.getElementById('project-name').textContent") or "").strip() == "ProjNested")

            # Öppna modalen igen, testa ogiltig projektmapp -> tydligt fel, byt sedan till ProjBeta
            cdp.click_selector("#btn-open-project")
            base.wait_until(lambda: cdp.eval("document.getElementById('project-switch-form') !== null"))
            missing_dir = str(tmp_dir / "saknad_mapp")
            cdp.eval(f"(() => {{ document.getElementById('f-project-root').value = {json.dumps(missing_dir)}; }})()")
            cdp.click_selector("#btn-project-submit")
            base.wait_until(lambda: not cdp.eval("document.getElementById('project-form-error').classList.contains('hidden')"))

            # Byt till ProjBeta via klick i projektmodalen
            cdp.click_selector(f'.project-item-btn[data-project-root={json.dumps(str(proj_b))}]')
            base.wait_until(lambda: (cdp.eval("document.getElementById('project-name').textContent") or "").strip() == "ProjBeta")
            assert cdp.eval("document.documentElement.dataset.theme === 'nordic_pine'"), "Användarsparat tema ska överleva projektets gamla layout"
            panel_b = cdp.eval("document.getElementById('side-panel').innerText") or ""
            assert "NordDemo" in panel_b and "NordApp → NordCore" in panel_b, f"Saknade .sln-beroenden i sidopanelen: {panel_b}"
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "26_etapp13_project_switched.png")
            print("ETAPP 13+14+19B UI E2E GRÖN! (Obsidian default, Nordic Pine, alltid-synlig Projektväxlare & Modal, Cirkelklipp & Tester)")
        finally:
            srv.terminate()
            srv.wait(timeout=5)

        # 5. Singelprojekt utan syskon ska också visa projektväxlaren + Byt projekt-knappen
        solo_dir = tmp_dir / "solo_wrap" / "ProjSolo"
        solo_prefs = tmp_dir / "solo_prefs.json"
        solo_prefs.write_text(json.dumps({"schema_version": 1, "theme": "dark", "recent_projects": []}), encoding="utf-8")
        build_project_fixture(solo_dir, "ProjSolo", with_cycle=False)
        srv_solo, url_solo = start_ui_with_env(["--no-cache"], solo_dir, solo_prefs)
        try:
            base.navigate_and_wait(cdp, url_solo)
            assert not cdp.eval("document.getElementById('select-project').classList.contains('hidden')"), "#select-project ska synas även med 1 projekt"
            assert not cdp.eval("document.getElementById('btn-open-project').classList.contains('hidden')"), "#btn-open-project ska synas även med 1 projekt"
        finally:
            srv_solo.terminate()
            srv_solo.wait(timeout=5)

        assert not cdp.errors, f"Webbläsarfel: {cdp.errors}"
        return 0
    finally:
        cdp.close()
        edge_proc.terminate()
        try:
            edge_proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            edge_proc.kill()
        try:
            shutil.rmtree(tmp_dir, onexc=base.rm_readonly)
        except OSError:
            pass


if __name__ == "__main__":
    sys.exit(main())
