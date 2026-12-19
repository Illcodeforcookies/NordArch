import json
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ui_e2e_harness as base  # noqa: E402


def build_write_fixture(root: Path) -> None:
    (root / "docs").mkdir(parents=True, exist_ok=True)
    (root / "src").mkdir(parents=True, exist_ok=True)
    (root / ".nordarch" / "proposals").mkdir(parents=True, exist_ok=True)
    (root / "docs" / "arch.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "meta": {"project": "WriteCity", "languages": ["python"], "roots": ["src"]},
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
                    {"id": "model", "zone": "core", "status": "active", "tags": ["pure"], "summary": "Kärna", "paths": ["src/model.py"]},
                    {"id": "cli", "zone": "app", "status": "active", "tags": ["io"], "summary": "CLI", "paths": ["src/cli.py"]},
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    (root / "src" / "model.py").write_text("x = 1\n", encoding="utf-8")
    (root / "src" / "cli.py").write_text("import model\n", encoding="utf-8")
    (root / "src" / "ny_a.py").write_text("# drift a\n", encoding="utf-8")
    (root / "src" / "ny_b.py").write_text("# drift b\n", encoding="utf-8")
    (root / ".nordarch" / "proposals" / "prop_e2e.json").write_text(
        json.dumps(
            {
                "schema_version": 1,
                "id": "prop_e2e",
                "author": "agent-1",
                "reason": "Lägg till planerad granskningsmodul",
                "payload": {
                    "kind": "block_add",
                    "block": {
                        "id": "audit",
                        "zone": "app",
                        "status": "planned",
                        "tags": ["io"],
                        "summary": "Spårbarhetslogg",
                        "paths": [],
                    },
                },
            },
            indent=2,
        ),
        encoding="utf-8",
    )


def set_input_val(cdp, selector: str, value: str) -> None:
    ok = cdp.eval(
        f"(() => {{ const el = document.querySelector({json.dumps(selector)}); "
        f"if (!el) return false; el.value = {json.dumps(value)}; "
        "el.dispatchEvent(new Event('input', { bubbles: true })); "
        "el.dispatchEvent(new Event('change', { bubbles: true })); return true; })()"
    )
    assert ok, f"Kunde inte sätta värde på {selector}"


def main() -> int:
    assert base.EXE.is_file(), f"Saknar {base.EXE}; kör cargo build --release först"
    tmp_dir = base.ROOT / "target" / "e2e_write_tmp"
    if tmp_dir.exists():
        shutil.rmtree(tmp_dir)
    tmp_dir.mkdir(parents=True, exist_ok=True)
    base.SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    fix_dir = tmp_dir / "write_fixture"
    build_write_fixture(fix_dir)

    edge_proc, cdp = base.start_headless_edge(tmp_dir / "edge_profile")
    try:
        # --- Scenario D: Skrivbara snabbknappar i sidopanelen ---
        srv_w, url_w = base.start_nordarch_ui(["--no-cache"], fix_dir)
        try:
            base.navigate_and_wait(cdp, url_w)
            if cdp.eval("document.documentElement.lang !== 'sv'"):
                cdp.click_selector("#btn-lang-sv")
                base.wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))

            # 1. + Ny planerad kloss
            cdp.click_selector("#btn-action-new-block")
            base.wait_until(lambda: cdp.eval("!document.getElementById('action-modal-backdrop').classList.contains('hidden')"))
            set_input_val(cdp, "#f-block-id", "billing")
            set_input_val(cdp, "#f-block-zone", "app")
            set_input_val(cdp, "#f-block-status", "planned")
            set_input_val(cdp, "#f-block-summary", "Fakturering åäö")
            cdp.click_selector("#btn-modal-submit")
            base.wait_until(
                lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().blocks.some(b => b.id === 'billing')"),
                msg="Ny planerad kloss 'billing' dök inte upp efter sparning",
            )
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "10_etapp7_new_block.png")

            arch_after_block = json.loads((fix_dir / "docs" / "arch.json").read_text(encoding="utf-8"))
            assert any(b["id"] == "billing" and b["status"] == "planned" for b in arch_after_block["blocks"])

            # 2. + Lägg till kantfall
            cdp.click_selector("#btn-action-new-matrix")
            base.wait_until(lambda: cdp.eval("!document.getElementById('action-modal-backdrop').classList.contains('hidden')"))
            set_input_val(cdp, "#f-matrix-new-id", "edges")
            set_input_val(cdp, "#f-matrix-new-name", "Kantfall")
            set_input_val(cdp, "#f-matrix-row-new", "Dubbelklick")
            set_input_val(cdp, "#f-matrix-col-new", "Standard")
            set_input_val(cdp, "#f-matrix-expect", "Idempotent skrivning")
            set_input_val(cdp, "#f-matrix-owner", "billing")
            cdp.click_selector("#btn-modal-submit")
            base.wait_until(
                lambda: "kantfall (1)" in (cdp.eval("document.getElementById('side-panel').innerText") or "").lower(),
                msg="Kantfall dök inte upp på Klosskortet",
            )
            arch_after_matrix = json.loads((fix_dir / "docs" / "arch.json").read_text(encoding="utf-8"))
            assert len(arch_after_matrix.get("matrices", [])) == 1, arch_after_matrix
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(base.SHOTS_DIR / "11_etapp7_matrix_added.png")

            # 3. Drift-inkorg: proposal + godkänn fil + avslå fil
            cdp.click_selector("#btn-action-drift")
            base.wait_until(lambda: "prop_e2e" in (cdp.eval("document.getElementById('side-panel').innerText") or ""))
            cdp.screenshot(base.SHOTS_DIR / "12_etapp7_drift_inbox.png")

            cdp.click_selector('.btn-approve-prop[data-prop-id="prop_e2e"]')
            base.wait_until(
                lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().blocks.some(b => b.id === 'audit')")
                and not (fix_dir / ".nordarch" / "proposals" / "prop_e2e.json").exists(),
                msg="Godkänt förslag 'prop_e2e' skapade inte kloss 'audit' eller tog inte bort förslagsfilen",
            )

            set_input_val(cdp, '.drift-block-select[data-file-idx="0"]', "cli")
            cdp.click_selector('.btn-approve-file[data-file-path="src/ny_a.py"]')
            base.wait_until(
                lambda: "src/ny_a.py" not in (cdp.eval("document.getElementById('side-panel').innerText") or ""),
                msg="Godkänd driftfil src/ny_a.py försvann inte från driftlistan",
            )

            cdp.click_selector('.btn-reject-file[data-file-path="src/ny_b.py"]')
            base.wait_until(
                lambda: "Avslagen" in (cdp.eval("document.getElementById('side-panel').innerText") or ""),
                msg="Avslagen driftfil fick ingen Avslagen-markering",
            )

            # 4. Engelska + färgblind-läge: kontrollera både EN-placeholders och en live-mutation + ingen avklippning
            cdp.click_selector("#btn-close-drift")
            cdp.click_selector("#btn-lang-en")
            cdp.click_selector("#btn-theme")
            base.wait_until(
                lambda: "quick actions" in (cdp.eval("document.getElementById('side-panel').innerText") or "").lower()
                and cdp.eval("document.documentElement.dataset.theme === 'colorblind'")
            )
            cdp.click_selector("#btn-action-new-block")
            base.wait_until(lambda: cdp.eval("!document.getElementById('action-modal-backdrop').classList.contains('hidden')"))
            id_ph = cdp.eval("document.getElementById('f-block-id').getAttribute('placeholder')")
            assert id_ph == "e.g. auth_gate", f"Engelsk placeholder saknas: {id_ph}"
            set_input_val(cdp, "#f-block-id", "notify_en")
            set_input_val(cdp, "#f-block-zone", "app")
            set_input_val(cdp, "#f-block-status", "planned")
            set_input_val(cdp, "#f-block-summary", "English notifications")
            cdp.click_selector("#btn-modal-submit")
            base.wait_until(
                lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().blocks.some(b => b.id === 'notify_en')"),
                msg="Ny kloss i EN-läge dök inte upp",
            )
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            clipped = cdp.eval(
                "(() => { const c = document.getElementById('map-canvas').getBoundingClientRect(); "
                "return window.__NORDARCH_DEBUG__.getSnapshot().zones.filter(z => { "
                "const tl = window.__NORDARCH_DEBUG__.worldToClient(z.rect.x, z.rect.y); "
                "const br = window.__NORDARCH_DEBUG__.worldToClient(z.rect.x + z.rect.w, z.rect.y + z.rect.h); "
                "return tl.x < c.left || tl.y < c.top || br.x > c.right || br.y > c.bottom; }).map(z => z.id); })()"
            )
            assert not clipped, f"Zoner klippta utanför canvasen efter mutation: {clipped}"
            cdp.screenshot(base.SHOTS_DIR / "13_etapp7_en_colorblind.png")
            cdp.click_selector("#btn-theme")
            cdp.click_selector("#btn-lang-sv")

            arch_final = json.loads((fix_dir / "docs" / "arch.json").read_text(encoding="utf-8"))
            assert "src/ny_b.py" in arch_final["rules"]["rejected_paths"]
            assert any(b["id"] == "audit" for b in arch_final["blocks"])
            assert any(b["id"] == "notify_en" for b in arch_final["blocks"])
            assert "src/ny_a.py" in next(b for b in arch_final["blocks"] if b["id"] == "cli")["paths"]
            print("Scenario D OK: alla 3 skrivande snabbknappar uppdaterade arch.json & proposals korrekt")
        finally:
            srv_w.terminate()
            srv_w.wait(timeout=5)

        # --- Scenario E: Skrivskyddat --root-läge ---
        before_ro = base.tree_hashes(fix_dir)
        srv_ro, url_ro = base.start_nordarch_ui(["--root", str(fix_dir), "--no-cache"], base.ROOT)
        try:
            base.navigate_and_wait(cdp, url_ro)
            disabled_all = cdp.eval(
                "['#btn-action-new-block', '#btn-action-new-matrix', '#btn-action-drift'].every(s => document.querySelector(s)?.disabled === true)"
            )
            assert disabled_all, "Alla 3 skrivknappar måste vara disabled i --root-läge"
            cdp.screenshot(base.SHOTS_DIR / "14_etapp7_readonly_disabled.png")

            cdp.click_selector("#btn-drift")
            base.wait_until(lambda: "src/ny_b.py" in (cdp.eval("document.getElementById('side-panel').innerText") or ""))
            drift_btns_disabled = cdp.eval(
                "Array.from(document.querySelectorAll('.btn-approve-file, .btn-reject-file')).every(el => el.disabled === true)"
            )
            assert drift_btns_disabled, "Godkänn/avslå i drift-panelen måste vara disabled i --root-läge"

            post_status = cdp.eval(
                "fetch('/api/block', { method: 'POST', headers: {'Content-Type':'application/json'}, body: JSON.stringify({id:'x',zone:'app',summary:'x'}) }).then(r => r.status)"
            )
            assert post_status == 403, f"POST /api/block i --root-läge gav {post_status}, förväntade 403"
            assert before_ro == base.tree_hashes(fix_dir), "Skrivskyddat --root-läge ändrade filer!"
            print("Scenario E OK: skrivskyddat --root inaktiverade knappar, gav 403 och lämnade 0 ändrade filer")
        finally:
            srv_ro.terminate()
            srv_ro.wait(timeout=5)

        assert not cdp.errors, f"Webbläsarfel upptäcktes: {cdp.errors}"
        print(f"ALLA ETAPP 7 E2E-KLICKTESTER GRÖNA! Skärmdumpar i: {base.SHOTS_DIR}")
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
    sys.exit(main())
