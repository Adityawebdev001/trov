#!/usr/bin/env python3
"""Generate crisp RGBA PNG icons for Trov using only the Python standard library."""

import math
import pathlib
import struct
import zlib


def write_png(path: pathlib.Path, width: int, height: int, rgba: bytearray) -> None:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack("!I", len(data))
            + tag
            + data
            + struct.pack("!I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        start = y * stride
        raw.extend(rgba[start : start + stride])

    ihdr = struct.pack("!IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=9)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")
    path.write_bytes(png)


def clamp01(v: float) -> float:
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def blend(dst: tuple[float, float, float, float], src: tuple[float, float, float], alpha: float) -> tuple[float, float, float, float]:
    dr, dg, db, da = dst
    sr, sg, sb = src
    a = clamp01(alpha)
    out_a = a + da * (1.0 - a)
    if out_a <= 1e-6:
        return (0.0, 0.0, 0.0, 0.0)
    r = (sr * a + dr * da * (1.0 - a)) / out_a
    g = (sg * a + dg * da * (1.0 - a)) / out_a
    b = (sb * a + db * da * (1.0 - a)) / out_a
    return (r, g, b, out_a)


def sd_rounded_box(px: float, py: float, bx: float, by: float, radius: float) -> float:
    qx = abs(px) - (bx - radius)
    qy = abs(py) - (by - radius)
    dx = max(qx, 0.0)
    dy = max(qy, 0.0)
    return math.hypot(dx, dy) + min(max(qx, qy), 0.0) - radius


def sd_segment(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    pax = px - ax
    pay = py - ay
    bax = bx - ax
    bay = by - ay
    denom = bax * bax + bay * bay
    h = clamp01((pax * bax + pay * bay) / denom) if denom > 0 else 0.0
    return math.hypot(pax - bax * h, pay - bay * h)


def render_icon(size: int) -> bytearray:
    buf = bytearray(size * size * 4)
    aa = 1.25 / size
    bg = (0x22, 0x1F, 0x1C)
    bg_inner = (0x2E, 0x2A, 0x26)
    accent = (0xEB, 0x6B, 0x2D)
    ivory = (0xF5, 0xEF, 0xE4)

    for y in range(size):
        ny = (y + 0.5) / size * 2.0 - 1.0
        for x in range(size):
            nx = (x + 0.5) / size * 2.0 - 1.0

            # Outer rounded square tile
            d_tile = sd_rounded_box(nx, ny, 0.86, 0.86, 0.24)
            tile_alpha = clamp01(0.5 - d_tile / aa)
            if tile_alpha <= 0.0:
                continue

            # Subtle vertical warm lift inside tile
            mix = clamp01((0.86 - ny) / 1.72)
            base_r = bg[0] + (bg_inner[0] - bg[0]) * mix * 0.6
            base_g = bg[1] + (bg_inner[1] - bg[1]) * mix * 0.6
            base_b = bg[2] + (bg_inner[2] - bg[2]) * mix * 0.6
            col = (base_r, base_g, base_b, tile_alpha)

            # Finder ring (shifted slightly upper-left)
            cx, cy, r_ring, stroke = -0.06, -0.06, 0.34, 0.085
            d_ring = abs(math.hypot(nx - cx, ny - cy) - r_ring) - stroke * 0.5
            ring_alpha = clamp01(0.5 - d_ring / aa) * tile_alpha
            col = blend(col, accent, ring_alpha)

            # Handle stroke on bottom-right
            d_handle = sd_segment(nx, ny, 0.19, 0.19, 0.44, 0.44) - 0.055
            handle_alpha = clamp01(0.5 - d_handle / aa) * tile_alpha
            col = blend(col, ivory, handle_alpha)

            # Crisp geometric 'T' crossbar + stem inside lens
            d_top = sd_segment(nx, ny, -0.20, -0.15, 0.08, -0.15) - 0.042
            d_stem = sd_segment(nx, ny, -0.06, -0.15, -0.06, 0.10) - 0.042
            d_t = min(d_top, d_stem)
            t_alpha = clamp01(0.5 - d_t / aa) * tile_alpha
            col = blend(col, ivory, t_alpha)

            idx = (y * size + x) * 4
            buf[idx] = int(clamp01(col[0] / 255.0) * 255 + 0.5)
            buf[idx + 1] = int(clamp01(col[1] / 255.0) * 255 + 0.5)
            buf[idx + 2] = int(clamp01(col[2] / 255.0) * 255 + 0.5)
            buf[idx + 3] = int(clamp01(col[3]) * 255 + 0.5)

    return buf


def main() -> None:
    icons_dir = pathlib.Path(__file__).resolve().parents[2] / "src-tauri" / "icons"
    icons_dir.mkdir(parents=True, exist_ok=True)
    targets = [
        ("32x32.png", 32),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("icon.png", 512),
    ]
    for name, size in targets:
        write_png(icons_dir / name, size, size, render_icon(size))
        print(f"Generated {icons_dir / name} ({size}x{size})")


if __name__ == "__main__":
    main()
