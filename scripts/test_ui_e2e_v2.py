import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import ui_e2e_harness as harness
from ui_e2e_harness import (
    navigate_and_wait,
    start_headless_edge,
    start_nordarch_ui,
    wait_until,
)

ROOT = Path(__file__).resolve().parent.parent
DEBUG_EXE = ROOT / "target" / "debug" / "nordarch.exe"
RELEASE_EXE = ROOT / "target" / "release" / "nordarch.exe"
ENV_EXE = os.environ.get("NORDARCH_EXE", "").strip()
harness.ROOT = ROOT
harness.EXE = Path(ENV_EXE) if ENV_EXE else (DEBUG_EXE if DEBUG_EXE.is_file() else RELEASE_EXE)

SHOTS_DIR = Path(
    os.environ.get(
        "NORDARCH_SHOTS_DIR",
        str(ROOT / "target" / "e2e_screenshots" / "v2"),
    )
)


def assert_topbar_clean(cdp, context: str) -> None:
    report = cdp.eval(
        """(() => {
          const bar = document.querySelector('.topbar');
          const rows = Array.from(bar.querySelectorAll('.topbar-row'))
            .filter((r) => !r.classList.contains('hidden') && !r.closest('.hidden'));
          const overflow = bar.scrollWidth > bar.clientWidth + 1
            || rows.some((r) => r.scrollWidth > r.clientWidth + 1);
          const items = Array.from(bar.querySelectorAll('button, select, input'))
            .filter((el) => {
              if (el.closest('.hidden')) return false;
              const r = el.getBoundingClientRect();
              return r.width > 0 && r.height > 0;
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
          return { overflow, scrollW: bar.scrollWidth, clientW: bar.clientWidth, rowCount: rows.length, itemCount: items.length, overlaps };
        })()"""
    )
    assert not report["overflow"], f"{context}: topbar overflow: {report}"
    assert not report["overlaps"], f"{context}: topbar overlaps: {report}"
    print(f"[topbar OK] {context}: items={report['itemCount']} scrollW={report['scrollW']}/{report['clientW']}")


def select_option(cdp, selector: str, value: str) -> None:
    cdp.eval(
        f"""(() => {{
          const el = document.querySelector({json.dumps(selector)});
          if (!el) throw new Error('Saknar select: ' + {json.dumps(selector)});
          el.value = {json.dumps(value)};
          el.dispatchEvent(new Event('change', {{ bubbles: true }}));
        }})()"""
    )


def wait_settled(cdp) -> None:
    cdp.eval("new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))")


def main() -> int:
    if not harness.EXE.is_file():
        raise RuntimeError(f"Hittade inte binär: {harness.EXE}")

    SHOTS_DIR.mkdir(parents=True, exist_ok=True)
    profile_dir = Path(tempfile.mkdtemp(prefix="nordarch_edge_v2_"))

    edge_proc, cdp = start_headless_edge(profile_dir)
    cdp.sock.settimeout(60)
    try:
        srv, url = start_nordarch_ui(["--root", str(ROOT), "--no-cache"], ROOT)
        try:
            navigate_and_wait(cdp, url)

            # 1. Karta (SV, dark) — calm default 10-second view
            assert_topbar_clean(cdp, "map_dark_sv")
            wait_settled(cdp)
            cdp.screenshot(SHOTS_DIR / "v2_map_dark_sv.png")

            # 2. Live flow on map (dark, SV)
            first_flow = cdp.eval(
                "document.querySelector('#select-map-flow option[value]:not([value=\"\"])')?.value || ''"
            )
            assert first_flow, "Minst ett flöde måste finnas i NordArch docs/arch.json"
            select_option(cdp, "#select-map-flow", first_flow)
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().activeFlowId") == first_flow)
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            wait_settled(cdp)
            banner_txt = cdp.eval("document.getElementById('stage-banner-text').innerText")
            assert banner_txt, "Flödesbanner saknas"
            # Verify Active Flow right panel + 0 pill-block overlaps + 0 flow-edge block hits
            flow_checks = cdp.eval(
                """(() => {
                  const snap = window.__NORDARCH_DEBUG__.getSnapshot();
                  const panelHasClear = Boolean(document.querySelector('#btn-clear-flow-panel'));
                  const panelSteps = document.querySelectorAll('#side-panel .v2-card').length;
                  const ov = (a, b) => a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
                  let pillOverlaps = 0;
                  for (const p of snap.renderedFlowPills || []) {
                    for (const b of snap.blocks || []) {
                      if (ov(p.rect, b.rect)) pillOverlaps += 1;
                    }
                  }
                  const cubic = (g, t) => {
                    const m = 1 - t;
                    return {
                      x: m*m*m*g.x1 + 3*m*m*t*g.cx1 + 3*m*t*t*g.cx2 + t*t*t*g.x2,
                      y: m*m*m*g.y1 + 3*m*m*t*g.cy1 + 3*m*t*t*g.cy2 + t*t*t*g.y2,
                    };
                  };
                  let edgeHits = 0;
                  for (const e of snap.renderedFlowEdges || []) {
                    for (let i = 1; i <= 19; i += 1) {
                      const pt = cubic(e.geom, i / 20);
                      for (const b of snap.blocks || []) {
                        if (b.id === e.from || b.id === e.to) continue;
                        if (pt.x > b.rect.x && pt.x < b.rect.x + b.rect.w && pt.y > b.rect.y && pt.y < b.rect.y + b.rect.h) {
                          edgeHits += 1;
                        }
                      }
                    }
                  }
                  return { panelHasClear, panelSteps, pillCount: (snap.renderedFlowPills || []).length, pillOverlaps, edgeHits };
                })()"""
            )
            assert flow_checks["panelHasClear"] and flow_checks["panelSteps"] >= 2, f"Aktiv flödespanel saknas: {flow_checks}"
            assert flow_checks["pillCount"] >= 1 and flow_checks["pillOverlaps"] == 0, f"Flödespiller överlappar kloss: {flow_checks}"
            assert flow_checks["edgeHits"] == 0, f"Flödespil skär igenom kloss: {flow_checks}"
            cdp.screenshot(SHOTS_DIR / "v2_flow_dark_sv.png")

            # Verify What-If live panel from Map mode (zero 404 / not-ready)
            cdp.click_selector("#btn-whatif")
            wait_until(lambda: cdp.eval("document.getElementById('side-panel').innerText.includes('Tänk om?')"))
            cdp.click_selector("#btn-whatif-run")
            wait_until(
                lambda: cdp.eval("Boolean(document.querySelector('#side-panel .v2-card'))")
            )
            assert not cdp.eval("Boolean(document.querySelector('#side-panel .v2-not-ready'))"), "whatif gav 404!"
            cdp.click_selector("#btn-close-whatif")

            # Verify Block Card -> Split tab live API
            cdp.eval("(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks[0]; const p = window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w/2, b.rect.y + b.rect.h/2); window.__V2_BLK_PT__ = p; })()")
            pt = cdp.eval("window.__V2_BLK_PT__")
            cdp.click(pt["x"], pt["y"])
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('#tab-block-split'))"))
            cdp.click_selector("#tab-block-split")
            wait_until(
                lambda: cdp.eval("Boolean(document.querySelector('#split-tab-body .v2-list'))")
            )
            assert not cdp.eval("Boolean(document.querySelector('#split-tab-body .v2-not-ready'))"), "split gav 404!"

            # Clear flow via mode switch to Approve
            cdp.click_selector("#btn-mode-approve")
            wait_until(lambda: cdp.eval("!document.getElementById('subbar-approve').classList.contains('hidden')"))
            assert_topbar_clean(cdp, "approve_dark_sv")
            cdp.click_selector("#btn-mission")
            wait_until(
                lambda: cdp.eval(
                    "Boolean(document.querySelector('#side-panel #mission-create-form') || document.querySelector('#side-panel #btn-mission-clear'))"
                )
            )
            assert not cdp.eval("Boolean(document.querySelector('#side-panel .v2-not-ready'))"), "mission gav 404!"
            wait_settled(cdp)
            cdp.screenshot(SHOTS_DIR / "v2_approve_dark_sv.png")

            # 4. Next Steps mode (Action plan + Dataflow live API)
            cdp.click_selector("#btn-mode-next")
            wait_until(lambda: cdp.eval("!document.getElementById('subbar-next').classList.contains('hidden')"))
            assert_topbar_clean(cdp, "next_dark_sv")
            wait_until(
                lambda: cdp.eval(
                    "Boolean(document.querySelector('#side-panel .v2-list') || document.querySelector('#side-panel .tag-row'))"
                )
            )
            assert not cdp.eval("Boolean(document.querySelector('#side-panel .v2-not-ready'))"), "plan gav 404!"
            wait_settled(cdp)
            cdp.screenshot(SHOTS_DIR / "v2_next_dark_sv.png")

            cdp.click_selector("#btn-dataflow")
            wait_until(
                lambda: cdp.eval(
                    "document.getElementById('side-panel').innerText.includes('Dataflöde') && !document.querySelector('#side-panel .v2-not-ready')"
                )
            )

            # 5. Portfolio screen (live /api/portfolio, no fallback warning)
            cdp.click_selector("#btn-open-project")
            wait_until(lambda: cdp.eval("!document.getElementById('portfolio-stage').classList.contains('hidden')"))
            wait_until(
                lambda: cdp.eval(
                    "Boolean(document.querySelector('#portfolio-stage .portfolio-grid') || document.querySelector('#portfolio-stage .lens-card'))"
                )
            )
            assert not cdp.eval("document.getElementById('portfolio-stage').innerText.includes('/api/projects')"), "portfolio föll tillbaka till 404!"
            wait_settled(cdp)
            cdp.screenshot(SHOTS_DIR / "v2_portfolio_dark_sv.png")
            cdp.click_selector("#btn-portfolio-back")
            wait_until(lambda: cdp.eval("document.getElementById('portfolio-stage').classList.contains('hidden')"))

            # 6. Switch to EN + light (default) theme via Tools popover, verify all 3 modes
            cdp.click_selector("#btn-mode-map")
            wait_until(lambda: cdp.eval("!document.getElementById('subbar-map').classList.contains('hidden')"))
            cdp.click_selector("#btn-tools-menu")
            wait_until(lambda: cdp.eval("!document.getElementById('tools-popover').classList.contains('hidden')"))
            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'en'"))
            select_option(cdp, "#select-theme", "default")
            wait_until(lambda: cdp.eval("document.documentElement.dataset.theme === 'default'"))
            cdp.click_selector("#btn-tools-menu")
            wait_until(lambda: cdp.eval("document.getElementById('tools-popover').classList.contains('hidden')"))

            assert_topbar_clean(cdp, "map_light_en")
            select_option(cdp, "#select-map-flow", "")
            wait_until(lambda: cdp.eval("!window.__NORDARCH_DEBUG__.getSnapshot().activeFlowId"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            wait_settled(cdp)
            cdp.screenshot(SHOTS_DIR / "v2_map_light_en.png")

            # Also verify flow overlay in light theme (EN) + live EN What-If overlay + live EN->SV re-translation
            select_option(cdp, "#select-map-flow", first_flow)
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().activeFlowId") == first_flow)
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            wait_settled(cdp)
            cdp.screenshot(SHOTS_DIR / "v2_flow_light_en.png")

            select_option(cdp, "#select-map-flow", "")
            wait_until(lambda: cdp.eval("!window.__NORDARCH_DEBUG__.getSnapshot().activeFlowId"))
            cdp.click_selector("#btn-whatif")
            wait_until(lambda: cdp.eval("document.getElementById('side-panel').innerText.includes('What if?')"))
            cdp.click_selector('[data-whatif-op="add_edge"]')
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('#whatif-from'))"))
            select_option(cdp, "#whatif-from", "schema")
            select_option(cdp, "#whatif-to", "analyzer")
            cdp.click_selector("#btn-whatif-run")
            wait_until(lambda: cdp.eval("Boolean(document.querySelector('#side-panel .v2-card'))"))
            wf_en_txt = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Add edge" in wf_en_txt and "new cycles" in wf_en_txt, f"What-If saknar engelsk text: {wf_en_txt}"
            assert "Lägg till kant" not in wf_en_txt and "nya cirklar" not in wf_en_txt, f"Svenska läckte i EN What-If: {wf_en_txt}"
            wf_snap = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
            assert wf_snap.get("whatifActive") and wf_snap.get("whatifAffectedCount", 0) > 0, f"What-If kartmarkering saknas: {wf_snap}"
            cdp.click_selector("#btn-tools-menu")
            cdp.click_selector("#btn-lang-sv")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'sv'"))
            wf_sv_txt = cdp.eval("document.getElementById('side-panel').innerText")
            assert "Lägg till kant" in wf_sv_txt and "nya cirklar" in wf_sv_txt, f"Live EN->SV byte misslyckades: {wf_sv_txt}"
            cdp.click_selector("#btn-lang-en")
            wait_until(lambda: cdp.eval("document.documentElement.lang === 'en'"))
            cdp.click_selector("#btn-tools-menu")
            cdp.click_selector("#btn-close-whatif")

            # Verify EN topbar cleanliness in Approve & Next Steps
            cdp.click_selector("#btn-mode-approve")
            wait_until(lambda: cdp.eval("!document.getElementById('subbar-approve').classList.contains('hidden')"))
            assert_topbar_clean(cdp, "approve_light_en")

            cdp.click_selector("#btn-mode-next")
            wait_until(lambda: cdp.eval("!document.getElementById('subbar-next').classList.contains('hidden')"))
            assert_topbar_clean(cdp, "next_light_en")

            # Switch to high_contrast and colorblind briefly to verify zero runtime errors
            cdp.click_selector("#btn-mode-map")
            cdp.click_selector("#btn-tools-menu")
            select_option(cdp, "#select-theme", "high_contrast")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            select_option(cdp, "#select-theme", "colorblind")
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.click_selector("#btn-tools-menu")

            # Check Flows lens "Visa flödet på kartan" button works
            cdp.click_selector("#btn-tools-menu")
            cdp.click_selector("#btn-lens-flows")
            wait_until(lambda: cdp.eval("!document.getElementById('lens-stage').classList.contains('hidden')"))
            cdp.click_selector(".btn-flow-map")
            wait_until(lambda: cdp.eval("!document.getElementById('canvas-stage').classList.contains('hidden')"))

            assert not cdp.errors, f"Webbläsarfel: {cdp.errors}"
            print(f"NordArch 2.0 Calm UI E2E OK! Skärmdumpar i: {SHOTS_DIR}")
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
        shutil.rmtree(profile_dir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
