import json
import os
import re
import shutil
import subprocess
import sys
from datetime import datetime, timedelta, timezone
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


def iso_days_ago(days: int) -> str:
    dt = datetime.now(timezone.utc) - timedelta(days=days)
    return dt.strftime("%Y-%m-%dT12:00:00Z")


def run_git(repo: Path, args: list[str], commit_date: str | None = None) -> None:
    env = os.environ.copy()
    env["GIT_AUTHOR_NAME"] = "NordArch E2E"
    env["GIT_AUTHOR_EMAIL"] = "e2e@example.invalid"
    env["GIT_COMMITTER_NAME"] = "NordArch E2E"
    env["GIT_COMMITTER_EMAIL"] = "e2e@example.invalid"
    if commit_date:
        env["GIT_AUTHOR_DATE"] = commit_date
        env["GIT_COMMITTER_DATE"] = commit_date
    res = subprocess.run(
        ["git", "-C", str(repo), *args],
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    assert res.returncode == 0, f"git {args} fail: {res.stderr}"


def make_large_core_source(extra_revs: int = 0) -> str:
    parts = [
        "def compute_core(x: int) -> int:",
        "    return step_001(x)",
        "",
    ]
    for i in range(1, 181):
        parts.append(f"def step_{i:03d}(value: int) -> int:")
        parts.append(f"    return value + {i}")
        parts.append("")
    for rev in range(1, extra_revs + 1):
        parts.append(f"def rev_{rev:02d}(value: int) -> int:")
        parts.append(f"    return compute_core(value) + {rev}")
        parts.append("")
    return "\n".join(parts)


def build_hotspots_fixture(repo: Path) -> None:
    (repo / "docs").mkdir(parents=True, exist_ok=True)
    for blk in ("core", "a", "b", "c", "d", "cold"):
        (repo / "src" / blk).mkdir(parents=True, exist_ok=True)
    (repo / "tests").mkdir(parents=True, exist_ok=True)

    arch = {
        "schema_version": 1,
        "meta": {"project": "HotspotsDemo", "languages": ["python"], "roots": ["src"]},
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
            {"id": "core", "zone": "core", "status": "active", "summary": "Central motor", "paths": ["src/core/*.py"]},
            {"id": "a", "zone": "service", "status": "active", "summary": "Modul A", "paths": ["src/a/*.py"]},
            {"id": "b", "zone": "service", "status": "active", "summary": "Modul B", "paths": ["src/b/*.py"]},
            {"id": "c", "zone": "service", "status": "active", "summary": "Modul C", "paths": ["src/c/*.py"]},
            {"id": "d", "zone": "service", "status": "active", "summary": "Modul D", "paths": ["src/d/*.py"]},
            {"id": "cold", "zone": "app", "status": "active", "summary": "Liten testad modul", "paths": ["src/cold/*.py"]},
        ],
    }
    (repo / "docs" / "arch.json").write_text(json.dumps(arch, indent=2), encoding="utf-8")
    (repo / "src" / "core" / "engine.py").write_text(make_large_core_source(0), encoding="utf-8")
    for name in ("a", "b", "c", "d"):
        (repo / "src" / name / f"mod_{name}.py").write_text(
            f"from core.engine import compute_core\n\n\ndef run_{name}(v: int) -> int:\n    return compute_core(v)\n",
            encoding="utf-8",
        )
    (repo / "src" / "cold" / "helper.py").write_text(
        "def format_label(name: str) -> str:\n    return name.strip()\n",
        encoding="utf-8",
    )
    for idx in (1, 2, 3):
        (repo / "tests" / f"test_cold_{idx}.py").write_text(
            f"from cold.helper import format_label\n\n\ndef test_cold_{idx}() -> None:\n    assert format_label('x') == 'x'\n",
            encoding="utf-8",
        )

    run_git(repo, ["init"])
    run_git(repo, ["branch", "-M", "main"])
    run_git(repo, ["config", "core.autocrlf", "false"])
    run_git(repo, ["add", "."])
    run_git(repo, ["commit", "-m", "initial baseline"], commit_date=iso_days_ago(120))

    # Commit för 55 dagar sedan så 90d skiljer sig från 30d.
    (repo / "src" / "a" / "mod_a.py").write_text(
        "from core.engine import compute_core\n\n\n"
        "def run_a(v: int) -> int:\n    return compute_core(v)\n\n\n"
        "def extra_a(v: int) -> int:\n    return run_a(v) + 1\n",
        encoding="utf-8",
    )
    run_git(repo, ["add", "src/a/mod_a.py"])
    run_git(repo, ["commit", "-m", "a update 55d ago"], commit_date=iso_days_ago(55))

    # 4 färska commits på core under senaste 10 dagarna.
    for rev, days_ago in ((1, 9), (2, 6), (3, 3), (4, 1)):
        (repo / "src" / "core" / "engine.py").write_text(
            make_large_core_source(rev),
            encoding="utf-8",
        )
        run_git(repo, ["add", "src/core/engine.py"])
        run_git(repo, ["commit", "-m", f"core churn {rev}"], commit_date=iso_days_ago(days_ago))


def set_theme(cdp, theme_val: str) -> None:
    cdp.eval(
        f"(() => {{ const sel = document.getElementById('select-theme'); sel.value = {json.dumps(theme_val)}; sel.dispatchEvent(new Event('change')); }})()"
    )
    wait_until(lambda: cdp.eval(f"document.documentElement.dataset.theme === {json.dumps(theme_val)}"))
    cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")


def parse_commits_chip(chips_text: str) -> int:
    m = re.search(r"(\d+)\s+commits", chips_text.lower())
    assert m, f"Hittade inget commits-chip i: {chips_text!r}"
    return int(m.group(1))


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
    repo = tmp_root / "hotspots_repo"
    profile_dir = tmp_root / "edge_profile_hotspots"
    if repo.exists():
        shutil.rmtree(repo, onerror=rm_readonly)
    if profile_dir.exists():
        shutil.rmtree(profile_dir, onerror=rm_readonly)
    repo.mkdir(parents=True, exist_ok=True)
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    build_hotspots_fixture(repo)
    edge_proc, cdp = start_headless_edge(profile_dir)
    try:
        srv, url = start_nordarch_ui(["--root", str(repo), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url)
            assert_topbar_clean(cdp, "initial_sv")

            cdp.click_selector("#btn-hotspots")
            wait_until(lambda: cdp.eval("document.querySelectorAll('.hotspots-card').length > 0"))

            top_block = cdp.eval(
                "document.querySelector('.hotspots-card [data-jump]')?.getAttribute('data-jump')"
            )
            assert top_block == "core", f"Väntade #1 == core, fick {top_block!r}"
            assert cdp.eval("document.querySelector('.hotspots-card').classList.contains('high')") is True
            assert cdp.eval("document.querySelectorAll('.hotspots-card').length === 5") is True
            assert cdp.eval("Boolean(document.getElementById('btn-hotspots-toggle-all'))") is True

            panel_sv = cdp.eval("document.getElementById('side-panel').innerText")
            panel_sv_low = panel_sv.lower()
            assert "riskradar" in panel_sv_low and "hög" in panel_sv_low, panel_sv
            assert_topbar_clean(cdp, "hotspots_sv")

            set_theme(cdp, "dark")
            cdp.screenshot(SHOTS_DIR / "hotspots_dark_sv.png")

            set_theme(cdp, "default")
            cdp.screenshot(SHOTS_DIR / "hotspots_paper_sv.png")

            set_theme(cdp, "colorblind")
            cdp.screenshot(SHOTS_DIR / "hotspots_colorblind_sv.png")

            set_theme(cdp, "high_contrast")
            cdp.screenshot(SHOTS_DIR / "hotspots_hc_sv.png")

            set_theme(cdp, "dark")
            cdp.eval("(() => { const p = document.getElementById('side-panel'); p.scrollTop = p.scrollHeight; })()")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "hotspots_more_sv.png")
            cdp.click_selector("#btn-hotspots-toggle-all")
            wait_until(lambda: cdp.eval("document.querySelectorAll('.hotspots-card').length === 6"))
            cards_info = cdp.eval(
                """Array.from(document.querySelectorAll('.hotspots-card')).map((c) => ({
                  id: c.querySelector('[data-jump]')?.getAttribute('data-jump') || '',
                  isLow: c.classList.contains('low'),
                }))"""
            )
            assert cards_info[-1]["id"] == "cold" and cards_info[-1]["isLow"], cards_info
            cdp.eval("(() => { const p = document.getElementById('side-panel'); p.scrollTop = p.scrollHeight; })()")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "hotspots_all_sv.png")

            # Växla 30d -> 90d och kontrollera att commit-fönstret uppdateras.
            chips_30 = cdp.eval("document.querySelector('.hotspots-chips')?.innerText || ''")
            commits_30 = parse_commits_chip(chips_30)
            cdp.click_selector("[data-hotspots-days='90']")
            wait_until(
                lambda: cdp.eval(
                    "Boolean(document.querySelector('[data-hotspots-days=\"90\"].active')) "
                    "&& document.querySelectorAll('.hotspots-card').length === 6"
                )
            )
            chips_90 = wait_until(
                lambda: (
                    txt := cdp.eval("document.querySelector('.hotspots-chips')?.innerText || ''"),
                    txt if "commits" in txt.lower() and parse_commits_chip(txt) > commits_30 else "",
                )[1],
                msg=f"Väntade fler commits i 90d än 30d ({commits_30})",
            )
            commits_90 = parse_commits_chip(chips_90)
            assert commits_90 > commits_30, f"Väntade commits_90 > commits_30: {commits_90} vs {commits_30}"

            # Svensk AI-uppdragsprompt.
            cdp.eval("window.__NORDARCH_LAST_PROMPT__ = '';")
            cdp.click_selector(".hotspots-prompt-btn")
            prompt_sv = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''"))
            prompt_sv_low = prompt_sv.lower()
            assert "core" in prompt_sv_low, prompt_sv
            assert "regel:" in prompt_sv_low and "nordarch check --strict" in prompt_sv_low, prompt_sv
            assert "nordarch hotspots --days 90" in prompt_sv_low, prompt_sv

            # Växla till EN och verifiera panel + engelsk prompt.
            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'en'"))
            panel_en_low = cdp.eval("document.getElementById('side-panel').innerText").lower()
            assert "hotspots" in panel_en_low and "high" in panel_en_low, panel_en_low
            assert "copy ai mission" in panel_en_low, panel_en_low
            cdp.eval("window.__NORDARCH_LAST_PROMPT__ = '';")
            cdp.click_selector(".hotspots-prompt-btn")
            prompt_en = wait_until(lambda: cdp.eval("window.__NORDARCH_LAST_PROMPT__ || ''"))
            prompt_en_low = prompt_en.lower()
            assert "core" in prompt_en_low and "rule:" in prompt_en_low, prompt_en
            assert "nordarch hotspots --days 90" in prompt_en_low, prompt_en
            cdp.eval("(() => { const p = document.getElementById('side-panel'); p.scrollTop = 0; })()")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            assert cdp.eval("document.getElementById('side-panel').scrollTop === 0") is True, "EN scrollTop ska vara 0"
            cdp.screenshot(SHOTS_DIR / "hotspots_en.png")

            # Växla tillbaka till SV, kontrollera topbar och hoppa till core.
            cdp.click_selector("#btn-lang-sv")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))
            assert_topbar_clean(cdp, "after_lang_sv")

            cdp.click_selector("#side-panel [data-jump='core']")
            wait_until(lambda: cdp.eval("!document.querySelector('.hotspots-card')"))
            snap_after = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert "core" in (snap_after.get("selectedBlockIds") or []), snap_after
            assert not cdp.errors, f"Webbläsarfel: {cdp.errors}"
            print(f"Hotspots E2E OK! Skärmdumpar i: {SHOTS_DIR}")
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
