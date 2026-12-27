import base64
import hashlib
import json
import os
import shutil
import socket
import stat
import struct
import subprocess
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


def rm_readonly(func, path, _exc) -> None:
    os.chmod(path, stat.S_IWRITE)
    func(path)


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
    env = os.environ.copy()
    if "NORDARCH_PREFS_PATH" not in env:
        TMP_BASE.mkdir(parents=True, exist_ok=True)
        env["NORDARCH_PREFS_PATH"] = str(TMP_BASE / f"prefs_{os.getpid()}_{time.time_ns()}.json")
    proc = subprocess.Popen(
        [str(EXE), "ui", "--no-open", "--port", "0", *args],
        cwd=str(cwd),
        env=env,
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
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    deadline = time.time() + 45.0
    targets = None
    last_err = None
    while time.time() < deadline:
        try:
            with opener.open(f"http://127.0.0.1:{port}/json/list", timeout=2) as resp:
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
    expected_origin = url.rstrip("/")
    cdp.call("Page.navigate", {"url": url})
    try:
        wait_until(
            lambda: cdp.eval(
                f"location.origin === {json.dumps(expected_origin)} && "
                "Boolean(window.__NORDARCH_DEBUG__ && window.__NORDARCH_DEBUG__.getSnapshot().blocks.length > 0)"
            ),
            timeout=30.0,
            msg="UI-modell laddades inte",
        )
    except AssertionError as err:
        raise AssertionError(f"{err} (cdp.errors={cdp.errors})") from err
    cdp.eval("window.__NORDARCH_DEBUG__.renderNow()")
    return (time.perf_counter() - t0) * 1000.0


def tree_hashes(root: Path) -> dict[str, str]:
    out = {}
    for p in sorted(root.rglob("*")):
        if p.is_file():
            out[str(p.relative_to(root))] = hashlib.sha256(p.read_bytes()).hexdigest()
    return out
