import json
import os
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


def run_git(repo: Path, args: list[str]) -> None:
    env = os.environ.copy()
    env["GIT_AUTHOR_NAME"] = "NordArch E2E"
    env["GIT_AUTHOR_EMAIL"] = "e2e@example.invalid"
    env["GIT_COMMITTER_NAME"] = "NordArch E2E"
    env["GIT_COMMITTER_EMAIL"] = "e2e@example.invalid"
    res = subprocess.run(
        ["git", "-C", str(repo), *args],
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    assert res.returncode == 0, f"git {args} fail: {res.stderr}"


def build_review_fixture(repo: Path) -> None:
    (repo / "docs").mkdir(parents=True, exist_ok=True)
    for blk in ("core", "service", "app"):
        (repo / "src" / blk).mkdir(parents=True, exist_ok=True)
    (repo / "tests").mkdir(parents=True, exist_ok=True)

    arch = {
        "schema_version": 1,
        "meta": {"project": "ReviewDemo", "languages": ["python"], "roots": ["src"]},
        "rules": {
            "max_file_lines": 600,
            "allow_cycles": False,
            "unmapped_file_mode": "warn_quarantine",
        },
        "zones": [
            {"id": "core", "name": "Kärna", "layer": 0, "allowed_deps": []},
            {"id": "service", "name": "Tjänst", "layer": 1, "allowed_deps": ["core"]},
            {"id": "app", "name": "App", "layer": 2, "allowed_deps": ["service", "core"]},
        ],
        "blocks": [
            {"id": "core", "zone": "core", "status": "active", "summary": "Kärnberäkningar", "paths": ["src/core/*.py"]},
            {"id": "service", "zone": "service", "status": "active", "summary": "Orderlogik", "paths": ["src/service/*.py"]},
            {"id": "app", "zone": "app", "status": "active", "summary": "Startpunkt", "paths": ["src/app/*.py"]},
        ],
    }
    (repo / "docs" / "arch.json").write_text(json.dumps(arch, indent=2), encoding="utf-8")
    (repo / "src" / "core" / "calc.py").write_text(
        "def compute_total(price: int) -> int:\n    return price * 125 // 100\n",
        encoding="utf-8",
    )
    (repo / "src" / "service" / "orders.py").write_text(
        "from core.calc import compute_total\n\n\ndef price_order(amount: int) -> int:\n    return compute_total(amount)\n",
        encoding="utf-8",
    )
    (repo / "src" / "app" / "main.py").write_text(
        "from service.orders import price_order\n\n\ndef run_app() -> int:\n    return price_order(100)\n",
        encoding="utf-8",
    )
    (repo / "tests" / "test_core.py").write_text(
        "from core.calc import compute_total\n\n\ndef test_compute_total() -> None:\n    assert compute_total(100) == 125\n",
        encoding="utf-8",
    )

    run_git(repo, ["init"])
    run_git(repo, ["branch", "-M", "main"])
    run_git(repo, ["config", "core.autocrlf", "false"])
    run_git(repo, ["add", "."])
    run_git(repo, ["commit", "-m", "initial clean"])


def apply_breaking_changes(repo: Path) -> None:
    (repo / "src" / "core" / "calc.py").write_text(
        "from app.main import run_app\n\n\ndef calculate_net(price: int) -> int:\n    return price + (0 * run_app())\n",
        encoding="utf-8",
    )
    (repo / "src" / "service" / "orders.py").write_text(
        "from core.calc import compute_total\n\n\n"
        "def price_order(amount: int) -> int:\n    return compute_total(amount)\n\n\n"
        "def handle_refund(order_id: int) -> str:\n    return f\"refund-{order_id}\"\n",
        encoding="utf-8",
    )


def set_theme(cdp, theme_val: str) -> None:
    cdp.eval(
        f"(() => {{ const sel = document.getElementById('select-theme'); sel.value = {json.dumps(theme_val)}; sel.dispatchEvent(new Event('change')); }})()"
    )
    wait_until(lambda: cdp.eval(f"document.documentElement.dataset.theme === {json.dumps(theme_val)}"))
    cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")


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
    repo = tmp_root / "review_repo"
    profile_dir = tmp_root / "edge_profile_review"
    if repo.exists():
        shutil.rmtree(repo, onerror=rm_readonly)
    if profile_dir.exists():
        shutil.rmtree(profile_dir, onerror=rm_readonly)
    repo.mkdir(parents=True, exist_ok=True)
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    build_review_fixture(repo)
    edge_proc, cdp = start_headless_edge(profile_dir)
    try:
        srv, url = start_nordarch_ui(["--root", str(repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url)
            assert_topbar_clean(cdp, "initial_sv")

            # Scenario 1: rent läge mot main
            cdp.click_selector("#btn-review")
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('.review-verdict-card.ok'))"))
            clean_txt = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Godkänd" in clean_txt and "main" in clean_txt, clean_txt
            cdp.screenshot(SHOTS_DIR / "review_clean_sv.png")

            # Scenario 2: brytande ändring + otestad funktion + lagerbrott/cirkel
            apply_breaking_changes(repo)
            cdp.click_selector("#btn-refresh-review")
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('.review-verdict-card.block'))"))
            panel_sv = cdp.eval("document.getElementById('side-panel').innerText")
            panel_sv_low = panel_sv.lower()
            assert cdp.eval("document.querySelectorAll('.review-card.breaking').length >= 1") is True, panel_sv
            assert "core" in panel_sv_low and "service" in panel_sv_low and "compute_total" in panel_sv_low, panel_sv
            assert "anropas av" in panel_sv_low and "nya arkitekturfynd" in panel_sv_low, panel_sv
            assert "nya beroenden" in panel_sv_low and "berörda tester" in panel_sv_low, panel_sv
            assert "saknar täckande test" in panel_sv_low and "test_core.py" in panel_sv_low and "app" in panel_sv_low, panel_sv
            assert cdp.eval("Array.from(document.querySelectorAll('.review-card.added .tag')).length === 0") is True, panel_sv

            cdp.eval("window.__NORDARCH_LAST_PROMPT__ = '';")
            cdp.click_selector("#btn-review-backlash")
            prompt_sv = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''"))
            assert "core" in prompt_sv and "service" in prompt_sv and "main" in prompt_sv, prompt_sv
            assert "Regel:" in prompt_sv and "nordarch review --base main --strict" in prompt_sv, prompt_sv

            assert_topbar_clean(cdp, "block_sv")
            set_theme(cdp, "dark")
            cdp.screenshot(SHOTS_DIR / "review_block_dark_sv.png")

            cdp.eval("(() => { const p = document.getElementById('side-panel'); p.scrollTop = p.scrollHeight; })()")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "review_block_bottom_sv.png")
            cdp.eval("(() => { const p = document.getElementById('side-panel'); p.scrollTop = 0; })()")

            set_theme(cdp, "default")
            cdp.screenshot(SHOTS_DIR / "review_block_paper_sv.png")

            set_theme(cdp, "colorblind")
            cdp.screenshot(SHOTS_DIR / "review_block_colorblind_sv.png")

            set_theme(cdp, "high_contrast")
            cdp.screenshot(SHOTS_DIR / "review_block_hc_sv.png")

            set_theme(cdp, "dark")
            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'en'"))
            panel_en = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Blocked" in panel_en and "Send fix task to AI" in panel_en, panel_en
            assert cdp.eval("Array.from(document.querySelectorAll('.review-card.added .tag')).length === 0") is True, panel_en
            cdp.eval("window.__NORDARCH_LAST_PROMPT__ = '';")
            cdp.click_selector("#btn-review-backlash")
            prompt_en = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''"))
            assert "core" in prompt_en and "service" in prompt_en and "main" in prompt_en, prompt_en
            assert "Rule:" in prompt_en and "nordarch review --base main --strict" in prompt_en, prompt_en
            cdp.screenshot(SHOTS_DIR / "review_block_en.png")

            cdp.click_selector("#btn-lang-sv")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))
            assert_topbar_clean(cdp, "after_lang_sv")

            # Testa basref-byte (ogiltig ref -> unavailable-kort, sedan tillbaka till main)
            cdp.eval("(() => { const inp = document.getElementById('review-base-input'); inp.value = 'no_such_ref_xyz'; })()")
            cdp.click_selector("#btn-review-apply-base")
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('#side-panel .finding-card.yellow'))"))
            cdp.screenshot(SHOTS_DIR / "review_unavailable_sv.png")
            cdp.eval("(() => { const inp = document.getElementById('review-base-input'); inp.value = 'main'; })()")
            cdp.click_selector("#btn-review-apply-base")
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('.review-verdict-card.block'))"))

            cdp.click_selector("#side-panel [data-jump='core']")
            wait_until(lambda: cdp.eval("!document.querySelector('.review-verdict-card')"))
            snap_after = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert "core" in (snap_after.get("selectedBlockIds") or []), snap_after
            assert not cdp.errors, f"Webbläsarfel: {cdp.errors}"
            print(f"Review E2E OK! Skärmdumpar i: {SHOTS_DIR}")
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
