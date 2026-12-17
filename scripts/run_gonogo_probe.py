import json
import os
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
ROOT = SCRIPT_DIR.parent
sys.path.insert(0, str(SCRIPT_DIR))

from test_ui_e2e import (  # noqa: E402
    start_headless_edge,
    start_nordarch_ui,
    wait_until,
)

EXE = ROOT / "target" / "release" / "nordarch.exe"
NI_ROOT = Path(r"D:\Projects\NorthImprove")
NP_ROOT = Path(r"D:\Projects\NordPillar")
TMP_BASE = ROOT / "target" / "gonogo_tmp"
SHOTS_DIR = Path(
    os.environ.get("NORDARCH_SHOTS_DIR", str(ROOT / "target" / "gonogo_screenshots"))
)


def est_tokens(text: str) -> int:
    if not text:
        return 0
    return max(len(text.split()), (len(text) + 3) // 4)


def read_bundle_tokens(paths: list[Path]) -> int:
    total_chars = 0
    total_words = 0
    for p in paths:
        txt = p.read_text(encoding="utf-8", errors="replace")
        total_chars += len(txt)
        total_words += len(txt.split())
    return max(total_words, (total_chars + 3) // 4)


def snapshot_dir(root: Path) -> dict[str, tuple[int, int]]:
    snap: dict[str, tuple[int, int]] = {}
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in {".git", "target", "__pycache__", ".pytest_cache"}]
        for fn in filenames:
            p = Path(dirpath) / fn
            st = p.stat()
            snap[str(p.relative_to(root))] = (st.st_size, st.st_mtime_ns)
    return snap


def run_cli(args: list[str]) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    res = subprocess.run(
        [str(EXE), *args],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    ms = (time.perf_counter() - t0) * 1000.0
    return res.returncode, res.stdout, res.stderr, ms


def build_northimprove_arch() -> dict:
    return {
        "schema_version": 1,
        "meta": {"project": "NorthImprove", "languages": ["python"], "roots": ["src/northimprove"]},
        "rules": {
            "max_file_lines": 600,
            "allow_cycles": False,
            "unmapped_file_mode": "warn_quarantine",
            "forbid_tag_deps": [
                {"from_tag": "pure", "to_tags": ["io", "git", "shell", "ui"], "reason": "Ren kärnlogik får aldrig dra in sidovärld."}
            ],
        },
        "zones": [
            {"id": "foundation", "name": "Grundplatta", "layer": 0, "allowed_deps": [], "display": "bus"},
            {"id": "analysis", "name": "Analys & Grindar", "layer": 1, "allowed_deps": ["foundation"]},
            {"id": "sandbox", "name": "Sandlåda & Git", "layer": 1, "allowed_deps": ["foundation", "analysis"]},
            {"id": "interface", "name": "Gränssnitt", "layer": 2, "allowed_deps": ["foundation", "analysis", "sandbox"]},
        ],
        "blocks": [
            {"id": "model", "zone": "foundation", "status": "active", "tags": ["pure", "hub"], "summary": "Datakontrakt och kompassregler.", "paths": ["src/northimprove/__init__.py", "src/northimprove/*model.py"], "facade": "src/northimprove/model.py", "symbols": ["Compass", "ExperimentNode"]},
            {"id": "validation", "zone": "foundation", "status": "active", "tags": ["pure"], "summary": "Validering och hemlighetsfilter.", "paths": ["src/northimprove/validation.py"], "symbols": ["is_secret_filename"]},
            {"id": "trace", "zone": "foundation", "status": "active", "tags": ["pure"], "summary": "Spårning och mätutvinning.", "paths": ["src/northimprove/trace.py"]},
            {"id": "gates", "zone": "analysis", "status": "active", "tags": ["pure"], "summary": "Flodtest, cirkelvakt och facit-grind.", "paths": ["src/northimprove/gates.py"]},
            {"id": "xray", "zone": "analysis", "status": "active", "tags": ["pure"], "summary": "Kodröntgen och onboarding.", "paths": ["src/northimprove/xray.py", "src/northimprove/onboarding.py"]},
            {"id": "code_lens", "zone": "analysis", "status": "active", "tags": ["pure"], "summary": "Kodlins och strukturutdrag.", "paths": ["src/northimprove/code_lens.py"]},
            {"id": "scorecard", "zone": "analysis", "status": "active", "tags": ["pure"], "summary": "Poängkort och minne.", "paths": ["src/northimprove/scorecard.py", "src/northimprove/memory.py"]},
            {"id": "storage", "zone": "sandbox", "status": "active", "tags": ["io"], "summary": "Atomisk tillståndslagring.", "paths": ["src/northimprove/storage.py"]},
            {"id": "git_ops", "zone": "sandbox", "status": "active", "tags": ["git", "shell"], "summary": "Git- och worktree-operationer.", "paths": ["src/northimprove/git_ops.py", "src/northimprove/git_inspect.py"], "facade": "src/northimprove/git_ops.py"},
            {"id": "command_runner", "zone": "sandbox", "status": "active", "tags": ["shell"], "summary": "Kommandokörning i sandlåda.", "paths": ["src/northimprove/command_runner.py"]},
            {"id": "runner", "zone": "sandbox", "status": "active", "tags": ["io", "git", "shell"], "summary": "Sandlådelivscykel och experimentkörning.", "paths": ["src/northimprove/runner*.py"], "facade": "src/northimprove/runner.py"},
            {"id": "briefing", "zone": "interface", "status": "active", "tags": ["io"], "summary": "Morgonrapport och briefing.", "paths": ["src/northimprove/briefing.py"]},
            {"id": "dashboard", "zone": "interface", "status": "active", "tags": ["ui"], "summary": "Fristående HTML-dashboard.", "paths": ["src/northimprove/dashboard*.py"], "facade": "src/northimprove/dashboard.py"},
            {"id": "cli", "zone": "interface", "status": "active", "tags": ["io", "shell"], "summary": "CLI och ingångspunkt.", "paths": ["src/northimprove/cli*.py", "src/northimprove/__main__.py"]},
        ],
    }


def build_nordpillar_arch() -> dict:
    return {
        "schema_version": 1,
        "meta": {
            "project": "NordPillar",
            "languages": ["rust"],
            "roots": [
                "crates/engine_math/src",
                "crates/engine_world/src",
                "crates/engine_render/src",
                "crates/engine_studio/src",
                "crates/nordpillar_demo/src",
            ],
        },
        "rules": {"max_file_lines": 600, "allow_cycles": False, "unmapped_file_mode": "warn_quarantine", "forbid_tag_deps": []},
        "zones": [
            {"id": "math", "name": "Matematik", "layer": 0, "allowed_deps": [], "display": "bus"},
            {"id": "world", "name": "Värld", "layer": 1, "allowed_deps": ["math"]},
            {"id": "render", "name": "Rendering", "layer": 2, "allowed_deps": ["math", "world"]},
            {"id": "studio", "name": "Studio", "layer": 3, "allowed_deps": ["math", "world", "render"]},
            {"id": "app", "name": "Demo-app", "layer": 4, "allowed_deps": ["math", "world", "render", "studio"]},
        ],
        "blocks": [
            {"id": "engine_math", "zone": "math", "status": "active", "tags": ["pure"], "summary": "Vektorer, matriser, slumptal och matematik.", "paths": ["crates/engine_math/src/**"], "symbols": ["Vec3"]},
            {"id": "world_recipe", "zone": "world", "status": "active", "tags": ["pure"], "summary": "Recept, biomer, material och skelett.", "paths": ["crates/engine_world/src/recipe*.rs", "crates/engine_world/src/biome*.rs", "crates/engine_world/src/environment*.rs", "crates/engine_world/src/material_*.rs", "crates/engine_world/src/surface_*.rs", "crates/engine_world/src/skeleton*.rs"]},
            {"id": "world_terrain_nav", "zone": "world", "status": "active", "tags": ["pure"], "summary": "Terräng, BVH, navigation och SDF-kollision.", "paths": ["crates/engine_world/src/terrain*.rs", "crates/engine_world/src/nav_*.rs", "crates/engine_world/src/bvh.rs", "crates/engine_world/src/picking.rs", "crates/engine_world/src/sdf_collision.rs"]},
            {"id": "world_core", "zone": "world", "status": "active", "tags": ["pure"], "summary": "Världstillstånd, entiteter, händelser och fasad.", "paths": ["crates/engine_world/src/**"], "symbols": ["SimulationWorld"]},
            {"id": "render_audio", "zone": "render", "status": "active", "tags": ["io"], "summary": "Ljudsyntes och ytljud.", "paths": ["crates/engine_render/src/audio/**"]},
            {"id": "render_core", "zone": "render", "status": "active", "tags": ["gpu"], "summary": "Renderingskärna och GPU-resurser.", "paths": ["crates/engine_render/src/core/**"]},
            {"id": "render_geometry", "zone": "render", "status": "active", "tags": ["gpu"], "summary": "Mesh- och SDF-geometri.", "paths": ["crates/engine_render/src/geometry/**"]},
            {"id": "render_passes", "zone": "render", "status": "active", "tags": ["gpu"], "summary": "Skuggor, terräng- och postprocesspass.", "paths": ["crates/engine_render/src/passes/**"]},
            {"id": "render_runtime", "zone": "render", "status": "active", "tags": ["gpu"], "summary": "Körning, kamera och visningstid.", "paths": ["crates/engine_render/src/runtime/**"]},
            {"id": "render_facade", "zone": "render", "status": "active", "tags": ["gpu"], "summary": "Publik renderingsfasad.", "paths": ["crates/engine_render/src/lib.rs", "crates/engine_render/src/*.rs"]},
            {"id": "studio_ai_pillar", "zone": "studio", "status": "active", "tags": ["ui"], "summary": "AI-brygga, pelare och pusselgenerator.", "paths": ["crates/engine_studio/src/ai_bridge*.rs", "crates/engine_studio/src/game_master.rs", "crates/engine_studio/src/pillar_*.rs", "crates/engine_studio/src/puzzle_gen.rs"]},
            {"id": "studio_sculpt", "zone": "studio", "status": "active", "tags": ["ui"], "summary": "SDF-skulptering, penslar och viewportverktyg.", "paths": ["crates/engine_studio/src/sdf_*.rs", "crates/engine_studio/src/terrain_*.rs", "crates/engine_studio/src/viewport_*.rs"]},
            {"id": "studio_ui", "zone": "studio", "status": "active", "tags": ["ui"], "summary": "Studio-paneler, flikar och layout.", "paths": ["crates/engine_studio/src/studio_*.rs"]},
            {"id": "studio_core", "zone": "studio", "status": "active", "tags": ["ui"], "summary": "Studio-kärna, historik och lokalisering.", "paths": ["crates/engine_studio/src/**"], "symbols": ["StudioSession"]},
            {"id": "nordpillar_demo", "zone": "app", "status": "active", "tags": ["io"], "summary": "Demo-applikation och röktester.", "paths": ["crates/nordpillar_demo/src/**"], "symbols": ["main"]},
        ],
    }


def measure_token_duel(ni_arch: Path, ni_cache: Path, np_arch: Path, np_cache: Path) -> dict:
    ni_pkg = NI_ROOT / "src" / "northimprove"
    ni_q1_files = [NI_ROOT / "docs" / "ARKITEKTUR.md"] + [ni_pkg / f for f in ("validation.py", "model.py", "storage.py", "git_ops.py", "xray.py", "gates.py")]
    ni_q2_min = [ni_pkg / f for f in ("gates.py", "runner.py", "cli_sandbox.py", "cli.py", "__main__.py", "briefing.py", "dashboard.py", "model.py")]
    ni_q2_all = sorted(ni_pkg.glob("*.py"))
    ni_q3_files = [NI_ROOT / "docs" / "ARKITEKTUR.md", NI_ROOT / "tests" / "test_architecture.py", ni_pkg / "gates.py", ni_pkg / "storage.py"]

    ni_common = ["--root", str(NI_ROOT), "--arch", str(ni_arch), "--cache", str(ni_cache)]
    _, ni_out1, _, _ = run_cli(["find", "is_secret_filename", *ni_common])
    _, ni_out2, _, _ = run_cli(["impact", "gates", *ni_common])
    _, ni_out3, _, _ = run_cli(["path", "gates", "storage", *ni_common])
    assert "validation" in ni_out1 and "is_secret_filename" in ni_out1, ni_out1
    assert "runner" in ni_out2 and "cli" in ni_out2, ni_out2
    assert "DENY" in ni_out3 and ("forbid_tag_dep" in ni_out3 or "zone_dep" in ni_out3), ni_out3

    ni_duel = [
        {"q": "Q1", "before_min": read_bundle_tokens(ni_q1_files), "after": est_tokens(ni_out1), "output": ni_out1.strip()},
        {"q": "Q2", "before_min": read_bundle_tokens(ni_q2_min), "before_full": read_bundle_tokens(ni_q2_all), "after": est_tokens(ni_out2), "output": ni_out2.strip()},
        {"q": "Q3", "before_min": read_bundle_tokens(ni_q3_files), "after": est_tokens(ni_out3), "output": ni_out3.strip()},
    ]
    for row in ni_duel:
        row["saving_pct"] = round(100.0 * (1.0 - row["after"] / row["before_min"]), 1)
    ni_total_before = sum(r["before_min"] for r in ni_duel)
    ni_total_after = sum(r["after"] for r in ni_duel)
    ni_total_pct = round(100.0 * (1.0 - ni_total_after / ni_total_before), 1)
    assert ni_total_pct >= 75.0, f"NorthImprove tokenbesparing {ni_total_pct}% < 75%"

    np_crates = NP_ROOT / "crates"
    np_q1_files = [
        NP_ROOT / "Cargo.toml",
        np_crates / "engine_world" / "src" / "lib.rs",
        np_crates / "engine_world" / "src" / "bvh.rs",
        np_crates / "engine_world" / "src" / "sdf_collision.rs",
        np_crates / "engine_world" / "src" / "picking.rs",
        np_crates / "engine_studio" / "src" / "sdf_sculpt.rs",
        np_crates / "engine_studio" / "src" / "terrain_sdf.rs",
    ]
    np_q2_min = [
        np_crates / "engine_math" / "src" / "lib.rs",
        np_crates / "engine_world" / "src" / "lib.rs",
        np_crates / "engine_world" / "src" / "world.rs",
        np_crates / "engine_world" / "src" / "world_snapshot.rs",
        np_crates / "engine_world" / "src" / "snapshot.rs",
        np_crates / "engine_world" / "src" / "entity.rs",
        np_crates / "engine_world" / "src" / "components.rs",
        np_crates / "engine_world" / "src" / "events.rs",
        np_crates / "engine_render" / "src" / "lib.rs",
        np_crates / "engine_render" / "src" / "core" / "mod.rs",
        np_crates / "engine_render" / "src" / "runtime" / "mod.rs",
        np_crates / "engine_render" / "src" / "passes" / "mod.rs",
        np_crates / "engine_render" / "src" / "geometry" / "mod.rs",
        np_crates / "engine_studio" / "src" / "lib.rs",
        np_crates / "engine_studio" / "src" / "studio_ui.rs",
        np_crates / "engine_studio" / "src" / "studio_tabs.rs",
        np_crates / "engine_studio" / "src" / "ai_bridge.rs",
        np_crates / "nordpillar_demo" / "src" / "main.rs",
        np_crates / "nordpillar_demo" / "src" / "scene.rs",
        np_crates / "nordpillar_demo" / "src" / "studio_host.rs",
    ]
    np_q2_min = [p for p in np_q2_min if p.is_file()]
    np_q2_all = sorted(p for c in np_crates.iterdir() if c.is_dir() for p in (c / "src").rglob("*.rs"))
    np_q3_files = [
        NP_ROOT / "Cargo.toml",
        np_crates / "engine_world" / "Cargo.toml",
        np_crates / "engine_render" / "Cargo.toml",
        np_crates / "engine_world" / "src" / "lib.rs",
        np_crates / "engine_render" / "src" / "lib.rs",
        np_crates / "engine_world" / "src" / "world.rs",
    ]

    np_common = ["--root", str(NP_ROOT), "--arch", str(np_arch), "--cache", str(np_cache)]
    _, np_out1, _, _ = run_cli(["find", "sdf_collision", *np_common])
    _, np_out2, _, _ = run_cli(["impact", "world_core", *np_common])
    _, np_out3, _, _ = run_cli(["path", "world_core", "render_core", *np_common])
    assert "world_terrain_nav" in np_out1 and "sdf_collision.rs" in np_out1, np_out1
    assert "render_" in np_out2 and "studio_" in np_out2 and "nordpillar_demo" in np_out2, np_out2
    assert "DENY" in np_out3 and "zone_dep" in np_out3, np_out3

    np_duel = [
        {"q": "Q1", "before_min": read_bundle_tokens(np_q1_files), "after": est_tokens(np_out1), "output": np_out1.strip()},
        {"q": "Q2", "before_min": read_bundle_tokens(np_q2_min), "before_full": read_bundle_tokens(np_q2_all), "after": est_tokens(np_out2), "output": np_out2.strip()},
        {"q": "Q3", "before_min": read_bundle_tokens(np_q3_files), "after": est_tokens(np_out3), "output": np_out3.strip()},
    ]
    for row in np_duel:
        row["saving_pct"] = round(100.0 * (1.0 - row["after"] / row["before_min"]), 1)
    np_total_before = sum(r["before_min"] for r in np_duel)
    np_total_after = sum(r["after"] for r in np_duel)
    np_total_pct = round(100.0 * (1.0 - np_total_after / np_total_before), 1)
    assert np_total_pct >= 85.0, f"NordPillar tokenbesparing {np_total_pct}% < 85%"

    return {
        "northimprove": {"questions": ni_duel, "total_before": ni_total_before, "total_after": ni_total_after, "total_saving_pct": ni_total_pct},
        "nordpillar": {"questions": np_duel, "total_before": np_total_before, "total_after": np_total_after, "total_saving_pct": np_total_pct},
    }


def measure_cli_speed(name: str, root: Path, arch: Path, cache: Path, args_map: dict[str, list[str]]) -> dict[str, float]:
    medians: dict[str, float] = {}
    base = ["--root", str(root), "--arch", str(arch), "--cache", str(cache)]
    # En uppvärmning för att säkerställa att extern cache finns
    run_cli([*args_map["check"], *base])
    for cmd_name, cmd_args in args_map.items():
        times = []
        for _ in range(5):
            code, _, err, ms = run_cli([*cmd_args, *base])
            assert code in (0, 1), f"{name} {cmd_name} gav {code}: {err}"
            times.append(ms)
        med = round(statistics.median(times), 2)
        assert med < 50.0, f"{name} `{cmd_name}` median {med} ms >= 50 ms ({times})"
        medians[cmd_name] = med
    return medians


def run_traps(ni_arch: Path, np_arch: Path, np_cache: Path) -> dict:
    copy_root = TMP_BASE / "ni_traps_copy"
    dst_pkg = copy_root / "src" / "northimprove"
    dst_pkg.mkdir(parents=True, exist_ok=True)
    for p in (NI_ROOT / "src" / "northimprove").glob("*.py"):
        shutil.copy2(p, dst_pkg / p.name)

    base_args = ["--root", str(copy_root), "--arch", str(ni_arch), "--no-cache"]
    c_base, out_base, _, _ = run_cli(["check", "--strict", *base_args])
    assert c_base == 0, f"NorthImprove baslinje misslyckades: {out_base}"

    gates_p = dst_pkg / "gates.py"
    val_p = dst_pkg / "validation.py"
    runner_p = dst_pkg / "runner.py"
    brief_p = dst_pkg / "briefing.py"
    model_p = dst_pkg / "model.py"
    trace_p = dst_pkg / "trace.py"
    orig = {p: p.read_text(encoding="utf-8") for p in (gates_p, val_p, runner_p, brief_p, model_p, trace_p)}

    def restore() -> None:
        for p, txt in orig.items():
            p.write_text(txt, encoding="utf-8")

    # Fälla 1: pure -> io
    gates_p.write_text("import northimprove.storage\n" + orig[gates_p], encoding="utf-8")
    c1, o1, _, _ = run_cli(["check", *base_args])
    assert c1 == 1 and "forbid_tag_dep" in o1, o1
    restore()

    # Fälla 2: cirkel
    val_p.write_text("import northimprove.model\n" + orig[val_p], encoding="utf-8")
    c2, o2, _, _ = run_cli(["check", *base_args])
    assert c2 == 1 and "cycle" in o2, o2
    restore()

    # Fälla 3a: privat underfil runner_eval.py
    eval_p = dst_pkg / "runner_eval.py"
    eval_p.write_text("def eval_step() -> int:\n    return 1\n", encoding="utf-8")
    runner_p.write_text("from northimprove.runner_eval import eval_step\n" + orig[runner_p], encoding="utf-8")
    c3_ok, o3_ok, _, _ = run_cli(["check", *base_args])
    assert c3_ok == 0, o3_ok
    brief_p.write_text("from northimprove.runner_eval import eval_step\n" + orig[brief_p], encoding="utf-8")
    c3_bad, o3_bad, _, _ = run_cli(["check", *base_args])
    assert c3_bad == 1 and "facade_bypass" in o3_bad, o3_bad
    eval_p.unlink()
    restore()

    # Fälla 3b: re-export-bakväg
    model_p.write_text(orig[model_p] + "\nfrom northimprove.storage import load_state as _smuggled\n__all__ = ['_smuggled']\n", encoding="utf-8")
    gates_p.write_text("from northimprove.model import _smuggled\n" + orig[gates_p], encoding="utf-8")
    c3b, o3b, _, _ = run_cli(["check", "--json", *base_args])
    assert c3b == 1
    j3b = json.loads(o3b)
    assert any(f["rule"] == "forbid_tag_dep" and "via src/northimprove/model.py" in f["message"] for f in j3b["findings"]), j3b
    restore()

    # Paritet med test_architecture.py: otillåten import + > 600 rader
    brief_p.write_text("import northimprove.cli\n" + orig[brief_p], encoding="utf-8")
    cp1, op1, _, _ = run_cli(["check", *base_args])
    assert cp1 == 1 and ("cycle" in op1 or "zone_dep" in op1), op1
    restore()

    trace_p.write_text(orig[trace_p] + ("\n# pad\n" * 520), encoding="utf-8")
    cp2, op2, _, _ = run_cli(["check", *base_args])
    assert cp2 == 1 and "file_lines_limit" in op2, op2
    restore()

    # Fälla 4: NordPillar skrivskyddat
    _, np_out, _, _ = run_cli(["check", "--json", "--root", str(NP_ROOT), "--arch", str(np_arch), "--cache", str(np_cache)])
    np_json = json.loads(np_out)
    assert np_json["file_count"] >= 140, np_json
    findings = np_json["findings"]
    assert not any(f["rule"] in {"parse_error", "zone_dep", "unmapped_file"} for f in findings), findings
    for f in findings:
        if f["rule"] == "cycle":
            assert "/tests/" not in f["message"], f
            crates = {seg.split("crates/", 1)[1].split("/", 1)[0] for seg in f["message"].split(" -> ") if "crates/" in seg}
            assert len(crates) <= 1, f

    return {
        "northimprove_baseline": out_base.strip(),
        "traps_caught": ["trap1_forbid_tag_dep", "trap2_cycle", "trap3a_facade_ok_and_bypass", "trap3b_reexport_backdoor", "parity_briefing_cli", "parity_over_600_lines"],
        "nordpillar_file_count": np_json["file_count"],
        "nordpillar_block_count": np_json["block_count"],
        "nordpillar_parse_errors": 0,
        "nordpillar_zone_violations": 0,
        "nordpillar_false_cfg_test_or_cross_crate_cycles": 0,
    }


def navigate_fresh_and_measure(cdp, url: str) -> tuple[float, float, dict]:
    prev_nav_id = cdp.eval("(performance.getEntriesByType('navigation')[0]?.navigationId) ?? null")
    cdp.call("Page.navigate", {"url": url})
    wait_until(
        lambda: cdp.eval(
            f"(() => {{ const nav = performance.getEntriesByType('navigation')[0]; "
            f"const dbg = window.__NORDARCH_DEBUG__?.getSnapshot(); "
            f"return Boolean(nav && nav.navigationId !== {json.dumps(prev_nav_id)} && dbg && dbg.firstPaintMs !== null); }})()"
        )
    )
    snap = cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot()")
    server_ms = round(float(cdp.eval("performance.getEntriesByType('navigation')[0].responseEnd")), 1)
    paint_ms = round(float(snap["firstPaintMs"]), 1)
    return paint_ms, server_ms, snap


def measure_warm_median(cdp, url: str, warmups: int = 2, runs: int = 3) -> tuple[float, float, dict, list[float]]:
    for _ in range(warmups):
        navigate_fresh_and_measure(cdp, url)
        time.sleep(0.15)
    samples: list[tuple[float, float, dict]] = []
    for _ in range(runs):
        samples.append(navigate_fresh_and_measure(cdp, url))
        time.sleep(0.1)
    paints = [s[0] for s in samples]
    med_paint = round(statistics.median(paints), 1)
    med_srv = round(statistics.median([s[1] for s in samples]), 1)
    return med_paint, med_srv, samples[-1][2], paints


def measure_ui_and_screenshots(ni_arch: Path, ni_cache: Path, np_arch: Path, np_cache: Path) -> dict:
    edge_proc, cdp = start_headless_edge(TMP_BASE / "edge_profile")
    try:
        srv_ni, url_ni = start_nordarch_ui(["--root", str(NI_ROOT), "--arch", str(ni_arch), "--cache", str(ni_cache)], ROOT)
        try:
            ni_paint_ms, ni_srv_ms, snap_ni, ni_samples = measure_warm_median(cdp, url_ni, warmups=2, runs=3)
            assert snap_ni["zoneOverlaps"] == 0 and snap_ni["blockOverlaps"] == 0, snap_ni
            assert ni_paint_ms <= 500.0, f"NorthImprove UI median {ni_paint_ms} ms > 500 ms ({ni_samples})"
            cdp.screenshot(SHOTS_DIR / "gonogo_01_northimprove_stadsplan.png")

            pt = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'model'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt["x"], pt["y"])
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'model'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "gonogo_02_northimprove_klosskort_model.png")
        finally:
            srv_ni.terminate()
            srv_ni.wait(timeout=5)

        srv_np, url_np = start_nordarch_ui(["--root", str(NP_ROOT), "--arch", str(np_arch), "--cache", str(np_cache)], ROOT)
        try:
            np_paint_ms, np_srv_ms, snap_np, np_samples = measure_warm_median(cdp, url_np, warmups=1, runs=3)
            assert snap_np["zoneOverlaps"] == 0 and snap_np["blockOverlaps"] == 0, snap_np
            assert np_paint_ms <= 500.0, f"NordPillar UI median {np_paint_ms} ms > 500 ms ({np_samples})"
            cdp.screenshot(SHOTS_DIR / "gonogo_03_nordpillar_stadsplan.png")

            cdp.click_selector("#btn-zoom-system")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zoomLevel === 'system'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "gonogo_04_nordpillar_systemvy.png")

            cdp.click_selector("#btn-zoom-city")
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().zoomLevel === 'city'"))
            pt = cdp.eval(
                "(() => { const b = window.__NORDARCH_DEBUG__.getSnapshot().blocks.find(x => x.id === 'world_core'); "
                "return window.__NORDARCH_DEBUG__.worldToClient(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2); })()"
            )
            cdp.click(pt["x"], pt["y"])
            wait_until(lambda: cdp.eval("window.__NORDARCH_DEBUG__.getSnapshot().selectedBlockIds[0] === 'world_core'"))
            cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
            cdp.screenshot(SHOTS_DIR / "gonogo_05_nordpillar_klosskort_world.png")
        finally:
            srv_np.terminate()
            srv_np.wait(timeout=5)

        assert not cdp.errors, f"Webbläsarfel: {cdp.errors}"
        return {
            "northimprove_first_paint_ms": ni_paint_ms,
            "northimprove_samples_ms": ni_samples,
            "northimprove_server_ms": ni_srv_ms,
            "nordpillar_first_paint_ms": np_paint_ms,
            "nordpillar_samples_ms": np_samples,
            "nordpillar_server_ms": np_srv_ms,
            "northimprove_overlaps": 0,
            "nordpillar_overlaps": 0,
            "console_errors": 0,
        }
    finally:
        cdp.close()
        edge_proc.terminate()
        try:
            edge_proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            edge_proc.kill()


def main() -> int:
    assert EXE.is_file(), f"Saknar {EXE}; kör cargo build --release först"
    assert NI_ROOT.is_dir() and NP_ROOT.is_dir(), "Saknar NorthImprove eller NordPillar"

    if TMP_BASE.exists():
        shutil.rmtree(TMP_BASE)
    TMP_BASE.mkdir(parents=True, exist_ok=True)
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    ni_before = snapshot_dir(NI_ROOT)
    np_before = snapshot_dir(NP_ROOT)
    try:
        ni_arch = TMP_BASE / "northimprove.arch.json"
        np_arch = TMP_BASE / "nordpillar.arch.json"
        ni_cache = TMP_BASE / "northimprove.observed.json"
        np_cache = TMP_BASE / "nordpillar.observed.json"
        ni_arch.write_text(json.dumps(build_northimprove_arch(), indent=2, ensure_ascii=False), encoding="utf-8")
        np_arch.write_text(json.dumps(build_nordpillar_arch(), indent=2, ensure_ascii=False), encoding="utf-8")

        tokens = measure_token_duel(ni_arch, ni_cache, np_arch, np_cache)
        ni_speed = measure_cli_speed("NorthImprove", NI_ROOT, ni_arch, ni_cache, {
            "check": ["check"],
            "overview": ["overview"],
            "find": ["find", "is_secret_filename"],
            "focus": ["focus", "gates"],
            "impact": ["impact", "gates"],
            "path": ["path", "gates", "storage"],
        })
        np_speed = measure_cli_speed("NordPillar", NP_ROOT, np_arch, np_cache, {
            "check": ["check"],
            "overview": ["overview"],
            "find": ["find", "sdf_collision"],
            "focus": ["focus", "world_core"],
            "impact": ["impact", "world_core"],
            "path": ["path", "world_core", "render_core"],
        })
        traps = run_traps(ni_arch, np_arch, np_cache)
        ui_metrics = measure_ui_and_screenshots(ni_arch, ni_cache, np_arch, np_cache)

        summary = {
            "tokens": tokens,
            "cli_speed_ms": {"northimprove": ni_speed, "nordpillar": np_speed},
            "traps": traps,
            "ui": ui_metrics,
            "read_only_verified": True,
        }
        out_path = TMP_BASE / "gonogo_results.json"
        out_path.write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")
        print(json.dumps(summary, indent=2, ensure_ascii=False))
        return 0
    finally:
        assert snapshot_dir(NI_ROOT) == ni_before, "KRITISKT: NorthImprove påverkades!"
        assert snapshot_dir(NP_ROOT) == np_before, "KRITISKT: NordPillar påverkades!"


if __name__ == "__main__":
    sys.exit(main())
