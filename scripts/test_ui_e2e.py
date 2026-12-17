import base64
import hashlib
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target" / "release" / "nordarch.exe"
TMP_BASE = ROOT / "target" / "e2e_tmp"
SHOTS_DIR = Path(
    os.environ.get("NORDARCH_SHOTS_DIR", str(ROOT / "target" / "e2e_screenshots"))
)


def find_edge() -> str:
    for p in (
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ):
        if Path(p).is_file():
            return p
    found = shutil.which("msedge.exe")
    if not found:
        raise RuntimeError("Hittade inte msedge.exe")
    return found


class CdpClient:
    def __init__(self, ws_url: str):
        parsed = urllib.parse.urlparse(ws_url)
        host = parsed.hostname or "127.0.0.1"
        port = parsed.port or 80
        path = parsed.path + (f"?{parsed.query}" if parsed.query else "")
        self.sock = socket.create_connection((host, port), timeout=30)
        self.buf = bytearray()
        self.next_id = 1
        self.errors = []

        key = base64.b64encode(os.urandom(16)).decode("ascii")
        req = (
            f"GET {path} HTTP/1.1\r\n"
            f"Host: {host}:{port}\r\n"
            f"Upgrade: websocket\r\n"
            f"Connection: Upgrade\r\n"
            f"Sec-WebSocket-Key: {key}\r\n"
            f"Sec-WebSocket-Version: 13\r\n\r\n"
        )
        self.sock.sendall(req.encode("ascii"))
        while b"\r\n\r\n" not in self.buf:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise RuntimeError("WebSocket handshake bröts")
            self.buf.extend(chunk)
        idx = self.buf.index(b"\r\n\r\n") + 4
        head = self.buf[:idx].decode("ascii", errors="replace")
        del self.buf[:idx]
        if "101 " not in head:
            raise RuntimeError(f"Ogiltigt WebSocket-svar: {head}")

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass

    def _read_exact(self, n: int) -> bytes:
        while len(self.buf) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise RuntimeError("WebSocket-anslutning stängdes")
            self.buf.extend(chunk)
        out = bytes(self.buf[:n])
        del self.buf[:n]
        return out

    def _send_frame(self, opcode: int, payload: bytes) -> None:
        mask = os.urandom(4)
        length = len(payload)
        header = bytearray([0x80 | opcode])
        if length < 126:
            header.append(0x80 | length)
        elif length < 65536:
            header.append(0x80 | 126)
            header.extend(struct.pack("!H", length))
        else:
            header.append(0x80 | 127)
            header.extend(struct.pack("!Q", length))
        header.extend(mask)
        masked = bytes(payload[i] ^ mask[i % 4] for i in range(length))
        self.sock.sendall(bytes(header) + masked)

    def _recv_message(self) -> str:
        full = bytearray()
        while True:
            b1, b2 = self._read_exact(2)
            fin = bool(b1 & 0x80)
            opcode = b1 & 0x0F
            masked = bool(b2 & 0x80)
            length = b2 & 0x7F
            if length == 126:
                (length,) = struct.unpack("!H", self._read_exact(2))
            elif length == 127:
                (length,) = struct.unpack("!Q", self._read_exact(8))
            mask_key = self._read_exact(4) if masked else None
            payload = self._read_exact(length)
            if mask_key:
                payload = bytes(payload[i] ^ mask_key[i % 4] for i in range(length))
            if opcode == 0x8:
                raise RuntimeError("CDP WebSocket stängdes")
            if opcode == 0x9:
                self._send_frame(0xA, payload)
                continue
            if opcode == 0xA:
                continue
            full.extend(payload)
            if fin:
                return full.decode("utf-8")

    def call(self, method: str, params=None):
        msg_id = self.next_id
        self.next_id += 1
        self._send_frame(
            0x1, json.dumps({"id": msg_id, "method": method, "params": params or {}}).encode("utf-8")
        )
        while True:
            msg = json.loads(self._recv_message())
            if msg.get("id") == msg_id:
                if "error" in msg:
                    raise RuntimeError(f"CDP {method} fel: {msg['error']}")
                return msg.get("result", {})
            evt = msg.get("method")
            p = msg.get("params", {})
            if evt == "Runtime.exceptionThrown":
                self.errors.append(f"JS exception: {json.dumps(p)}")
            elif evt == "Runtime.consoleAPICalled" and p.get("type") == "error":
                self.errors.append(f"Console error: {json.dumps(p)}")

    def eval(self, expr: str):
        res = self.call(
            "Runtime.evaluate",
            {"expression": expr, "returnByValue": True, "awaitPromise": True},
        )
        if "exceptionDetails" in res:
            raise RuntimeError(f"JS eval fel: {res['exceptionDetails']}")
        return res.get("result", {}).get("value")

    def screenshot(self, path: Path) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        res = self.call("Page.captureScreenshot", {"format": "png"})
        path.write_bytes(base64.b64decode(res["data"]))

    def click(self, x: float, y: float, shift: bool = False) -> None:
        mods = 8 if shift else 0
        for kind in ("mouseMoved", "mousePressed", "mouseReleased"):
            p = {"type": kind, "x": x, "y": y, "modifiers": mods}
            if kind != "mouseMoved":
                p.update({"button": "left", "clickCount": 1})
            self.call("Input.dispatchMouseEvent", p)

    def drag(self, x1: float, y1: float, x2: float, y2: float, steps: int = 8) -> None:
        self.call("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": x1, "y": y1})
        self.call("Input.dispatchMouseEvent", {"type": "mousePressed", "x": x1, "y": y1, "button": "left", "clickCount": 1})
        for i in range(1, steps + 1):
            t = i / steps
            self.call("Input.dispatchMouseEvent", {
                "type": "mouseMoved", "x": x1 + (x2 - x1) * t, "y": y1 + (y2 - y1) * t, "button": "left", "buttons": 1,
            })
        self.call("Input.dispatchMouseEvent", {"type": "mouseReleased", "x": x2, "y": y2, "button": "left", "clickCount": 1})

    def click_selector(self, selector: str) -> None:
        pos = self.eval(
            f"(() => {{ const el = document.querySelector({json.dumps(selector)}); "
            "if (!el) return null; el.scrollIntoView({ block: 'center', inline: 'nearest' }); "
            "const r = el.getBoundingClientRect(); "
            "return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()"
        )
        assert pos is not None, f"Saknar element: {selector}"
        self.click(pos["x"], pos["y"])

    def key(self, key: str, code: str, vk: int, modifiers: int = 0) -> None:
        for kind in ("keyDown", "keyUp"):
            self.call("Input.dispatchKeyEvent", {"type": kind, "key": key, "code": code, "windowsVirtualKeyCode": vk, "modifiers": modifiers})


def start_nordarch_ui(args: list[str], cwd: Path):
    proc = subprocess.Popen(
        [str(EXE), "ui", "--no-open", "--port", "0", *args],
        cwd=str(cwd),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    )
    assert proc.stdout is not None
    deadline = time.time() + 10.0
    url = None
    while time.time() < deadline:
        line = proc.stdout.readline().strip()
        if line.startswith("NordArch UI: http://127.0.0.1:"):
            url = line.split("NordArch UI: ", 1)[1].strip()
            break
        if proc.poll() is not None:
            err = proc.stderr.read() if proc.stderr else ""
            raise RuntimeError(f"nordarch ui avslutades tidigt: {err}")
    if not url:
        proc.terminate()
        raise RuntimeError("Fick ingen UI-URL från nordarch ui")
    return proc, url


def start_headless_edge(profile_dir: Path):
    edge = find_edge()
    profile_dir.mkdir(parents=True, exist_ok=True)
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    proc = subprocess.Popen(
        [
            edge,
            "--headless=new",
            "--disable-gpu",
            "--disable-extensions",
            "--disable-background-networking",
            "--no-first-run",
            "--no-default-browser-check",
            f"--remote-debugging-port={port}",
            "--window-size=1440,800",
            f"--user-data-dir={profile_dir}",
            "about:blank",
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    deadline = time.time() + 15.0
    targets = None
    last_err = None
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=2) as resp:
                targets = json.loads(resp.read().decode("utf-8"))
                if any(t.get("type") == "page" and "webSocketDebuggerUrl" in t for t in targets):
                    break
        except OSError as exc:
            last_err = exc
        time.sleep(0.1)
    if not targets:
        proc.terminate()
        raise RuntimeError(f"Edge CDP svarade inte på port {port}: {last_err}")
    page = next((t for t in targets if t.get("type") == "page" and "webSocketDebuggerUrl" in t), None)
    if not page:
        proc.terminate()
        raise RuntimeError("Hittade ingen CDP page-target")
    cdp = CdpClient(page["webSocketDebuggerUrl"])
    cdp.call("Page.enable")
    cdp.call("Runtime.enable")
    cdp.call("Emulation.setDeviceMetricsOverride", {"width": 1440, "height": 800, "deviceScaleFactor": 1, "mobile": False})
    return proc, cdp


def wait_until(fn, timeout=8.0, msg="Timeout"):
    deadline = time.time() + timeout
    while time.time() < deadline:
        val = fn()
        if val:
            return val
        time.sleep(0.05)
    raise AssertionError(msg)


def navigate_and_wait(cdp: CdpClient, url: str) -> float:
    t0 = time.perf_counter()
    cdp.call("Page.navigate", {"url": url})
    wait_until(
        lambda: cdp.eval("Boolean(window.__NORDARCH_DEBUG__ && window.__NORDARCH_DEBUG__.getSnapshot().blocks.length > 0)"),
        timeout=15.0,
        msg="UI-modell laddades inte",
    )
    cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
    return (time.perf_counter() - t0) * 1000.0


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


def tree_hashes(root: Path) -> dict[str, str]:
    out = {}
    for p in sorted(root.rglob("*")):
        if p.is_file():
            out[str(p.relative_to(root))] = hashlib.sha256(p.read_bytes()).hexdigest()
    return out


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
