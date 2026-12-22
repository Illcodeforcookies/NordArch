"""Genererar NordArch 3A (Kolonnaden - sten & guld) multi-res .ico utan externa paket."""

import argparse
import math
import os
import struct
import zlib

SIZES = (16, 24, 32, 48, 64, 256)
SAMPLES = 4

CHEVRON_WHITE = [(128.0, 34.0), (183.0, 110.0), (165.0, 110.0), (128.0, 58.0), (91.0, 110.0), (73.0, 110.0)]
CHEVRON_GOLD = [(128.0, 72.0), (158.0, 110.0), (128.0, 97.0), (98.0, 110.0)]

COL_BG = (0x1B, 0x1E, 0x23, 1.0)
COL_BORDER = (0x49, 0x52, 0x64, 1.0)
COL_WHITE = (0xEC, 0xE8, 0xDF, 1.0)
COL_GOLD = (0xD9, 0xA4, 0x41, 1.0)
COL_SHAFT = (0xC7, 0xC1, 0xB4, 1.0)
COL_FLUTE_LIGHT = (0xEC, 0xE8, 0xDF, 0.88)
COL_FLUTE_SHADOW = (0x8B, 0x92, 0xA3, 0.60)
COL_STEP_TOP = (0x8D, 0x96, 0xA8, 1.0)


def rrect_sdf(px: float, py: float, x: float, y: float, w: float, h: float, rx: float) -> float:
    cx = x + w * 0.5
    cy = y + h * 0.5
    hx = w * 0.5 - rx
    hy = h * 0.5 - rx
    dx = abs(px - cx) - hx
    dy = abs(py - cy) - hy
    ox = max(dx, 0.0)
    oy = max(dy, 0.0)
    return math.hypot(ox, oy) + min(max(dx, dy), 0.0) - rx


def poly_inside(px: float, py: float, pts: list[tuple[float, float]]) -> bool:
    inside = False
    j = len(pts) - 1
    for i, (xi, yi) in enumerate(pts):
        xj, yj = pts[j]
        if (yi > py) != (yj > py):
            x_inter = (xj - xi) * (py - yi) / (yj - yi) + xi
            if px < x_inter:
                inside = not inside
        j = i
    return inside


def build_rects() -> list[tuple[float, float, float, float, float, tuple[int, int, int, float]]]:
    rects = [
        (54.0, 117.0, 148.0, 10.0, 2.0, COL_WHITE),
        (64.0, 128.0, 128.0, 5.0, 1.0, COL_GOLD),
    ]
    for cx in (80.0, 128.0, 176.0):
        rects.extend([
            (cx - 15.0, 136.0, 30.0, 7.0, 1.5, COL_WHITE),
            (cx - 10.0, 143.0, 20.0, 56.0, 0.0, COL_SHAFT),
            (cx - 5.0, 145.0, 3.5, 52.0, 0.0, COL_FLUTE_LIGHT),
            (cx + 2.0, 145.0, 3.5, 52.0, 0.0, COL_FLUTE_SHADOW),
            (cx - 15.0, 199.0, 30.0, 7.0, 1.5, COL_WHITE),
        ])
    rects.extend([
        (54.0, 208.0, 148.0, 8.0, 1.5, COL_STEP_TOP),
        (44.0, 217.0, 168.0, 9.0, 2.0, COL_GOLD),
    ])
    return rects


RECTS = build_rects()


def blend_over(dst: list[float], color: tuple[int, int, int, float]) -> None:
    sa = color[3]
    inv = 1.0 - sa
    dst[0] = color[0] * sa + dst[0] * inv
    dst[1] = color[1] * sa + dst[1] * inv
    dst[2] = color[2] * sa + dst[2] * inv
    dst[3] = sa + dst[3] * inv


def sample_scene(sx: float, sy: float) -> list[float]:
    d = rrect_sdf(sx, sy, 10.0, 10.0, 236.0, 236.0, 52.0)
    if d > 5.0:
        return [0.0, 0.0, 0.0, 0.0]

    px = [0.0, 0.0, 0.0, 0.0]
    if d <= 0.0:
        blend_over(px, COL_BG)
    if d >= -5.0:
        blend_over(px, COL_BORDER)
        return px

    if poly_inside(sx, sy, CHEVRON_WHITE):
        blend_over(px, COL_WHITE)
    elif poly_inside(sx, sy, CHEVRON_GOLD):
        blend_over(px, COL_GOLD)

    for rx, ry, rw, rh, rad, col in RECTS:
        if sx < rx or sx > rx + rw or sy < ry or sy > ry + rh:
            continue
        if rad == 0.0 or rrect_sdf(sx, sy, rx, ry, rw, rh, rad) <= 0.0:
            blend_over(px, col)
    return px


def render_rgba(size: int) -> bytearray:
    scale = 256.0 / float(size)
    inv_total = 1.0 / float(SAMPLES * SAMPLES)
    out = bytearray(size * size * 4)
    offsets = [(i + 0.5) / float(SAMPLES) for i in range(SAMPLES)]

    idx = 0
    for y in range(size):
        for x in range(size):
            sr = sg = sb = sa = 0.0
            for oy in offsets:
                sy = (y + oy) * scale
                for ox in offsets:
                    sx = (x + ox) * scale
                    c = sample_scene(sx, sy)
                    sr += c[0]
                    sg += c[1]
                    sb += c[2]
                    sa += c[3]
            a = sa * inv_total
            if a > 0.0:
                r = min(255, max(0, int(round(sr / sa))))
                g = min(255, max(0, int(round(sg / sa))))
                b = min(255, max(0, int(round(sb / sa))))
                ai = min(255, max(0, int(round(a * 255.0))))
                out[idx] = r
                out[idx + 1] = g
                out[idx + 2] = b
                out[idx + 3] = ai
            idx += 4
    return out


def png_chunk(chunk_type: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(chunk_type + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + chunk_type + data + struct.pack(">I", crc)


def encode_png(width: int, height: int, rgba: bytes) -> bytes:
    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        start = y * stride
        raw.extend(rgba[start : start + stride])
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=9)
    return b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", ihdr) + png_chunk(b"IDAT", idat) + png_chunk(b"IEND", b"")


def write_ico(path: str, images: list[tuple[int, bytes]]) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = bytearray()
    payload = bytearray()
    for size, png in images:
        dim = 0 if size >= 256 else size
        entries.extend(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset))
        payload.extend(png)
        offset += len(png)
    with open(path, "wb") as f:
        f.write(header)
        f.write(entries)
        f.write(payload)


def write_preview(path: str, rendered: dict[int, bytearray]) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    order = (256, 64, 48, 32, 24, 16)
    pad = 24
    gap = 20
    canvas_w = pad * 2 + sum(order) + gap * (len(order) - 1)
    canvas_h = pad * 2 + 256
    buf = bytearray(canvas_w * canvas_h * 4)

    # Neutral mörk bakgrund med svag kant så rundade hörn syns tydligt
    for i in range(0, len(buf), 4):
        buf[i : i + 4] = b"\x28\x2c\x34\xff"

    cursor_x = pad
    for sz in order:
        src = rendered[sz]
        oy = pad + (256 - sz) // 2
        for y in range(sz):
            for x in range(sz):
                si = (y * sz + x) * 4
                di = ((oy + y) * canvas_w + (cursor_x + x)) * 4
                sa = src[si + 3] / 255.0
                inv = 1.0 - sa
                buf[di] = int(round(src[si] * sa + buf[di] * inv))
                buf[di + 1] = int(round(src[si + 1] * sa + buf[di + 1] * inv))
                buf[di + 2] = int(round(src[si + 2] * sa + buf[di + 2] * inv))
                buf[di + 3] = 255
        cursor_x += sz + gap

    with open(path, "wb") as f:
        f.write(encode_png(canvas_w, canvas_h, bytes(buf)))


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate NordArch 3A multi-resolution ICO.")
    parser.add_argument("--out", default=os.path.join("packaging", "nordarch.ico"))
    parser.add_argument("--preview", default="")
    args = parser.parse_args()

    rendered: dict[int, bytearray] = {}
    images: list[tuple[int, bytes]] = []
    for sz in SIZES:
        rgba = render_rgba(sz)
        rendered[sz] = rgba
        images.append((sz, encode_png(sz, sz, bytes(rgba))))

    write_ico(args.out, images)
    print(f"Wrote {args.out} ({os.path.getsize(args.out)} bytes, sizes={list(SIZES)})")
    if args.preview:
        write_preview(args.preview, rendered)
        print(f"Wrote preview {args.preview}")


if __name__ == "__main__":
    main()
