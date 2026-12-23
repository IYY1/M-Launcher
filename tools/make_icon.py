#!/usr/bin/env python3
"""Generates all M Launcher PNG sizes, multi-resolution Windows ICOs, and themed variants
from src-tauri/icons/source.png.

Usage:
    python tools/make_icon.py
"""
import colorsys
import io
import math
import struct
from pathlib import Path
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "src-tauri" / "icons"
THEME_ICONS = ICONS / "themes"
PUBLIC_ICONS = ROOT / "public" / "icons"
SOURCE = ICONS / "source.png"

# (c1, c2, tile_bg, rim_color, rim_alpha, bg_strength, sat_boost)
THEMED_VARIANTS = {
    "theme-midnight": ("#a855f7", "#ec4899", "#130f26", "#c084fc", 0.34, 0.80, 1.05),
    "theme-oled": ("#38bdf8", "#818cf8", "#05070c", "#38bdf8", 0.32, 0.92, 1.04),
    "theme-cyberpunk": ("#ffe600", "#00f0ff", "#0e0e18", "#fcee0a", 0.36, 0.86, 1.10),
    "theme-clair": ("#f3d98b", "#c9963b", "#18130e", "#e5c16c", 0.34, 0.88, 1.04),
    "theme-horror": ("#e11d48", "#991b1b", "#140a0b", "#ef4444", 0.34, 0.90, 1.08),
    "theme-synthwave": ("#ff2a6d", "#05d9e8", "#160832", "#ff2a6d", 0.38, 0.86, 1.08),
    "accent-emerald": ("#10b981", "#22d3ee", "#0c181a", "#34d399", 0.32, 0.80, 1.04),
    "accent-ember": ("#fb923c", "#ef4444", "#19100e", "#fb923c", 0.34, 0.82, 1.06),
    "accent-violet": ("#a855f7", "#ec4899", "#141024", "#c084fc", 0.32, 0.78, 1.04),
}


def hex_rgb(h: str) -> tuple[float, float, float]:
    h = h.lstrip("#")
    return (int(h[0:2], 16) / 255.0, int(h[2:4], 16) / 255.0, int(h[4:6], 16) / 255.0)


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


def crisp_resize(master: Image.Image, size: int) -> Image.Image:
    cur = master
    while cur.width > size * 2:
        cur = cur.resize((cur.width // 2, cur.height // 2), Image.LANCZOS)
    out = cur.resize((size, size), Image.LANCZOS)
    if size <= 64:
        r, g, b, a = out.split()
        rgb = Image.merge("RGB", (r, g, b)).filter(ImageFilter.UnsharpMask(radius=0.7, percent=55, threshold=2))
        r2, g2, b2 = rgb.split()
        out = Image.merge("RGBA", (r2, g2, b2, a))
    return out


def save_multi_ico(master: Image.Image, out_ico: Path, sizes: list[int] | None = None) -> None:
    """Writes a proper multi-resolution Windows ICO (16..256) so Windows Explorer never draws a fallback box."""
    if sizes is None:
        sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = []
    for sz in sizes:
        buf = io.BytesIO()
        crisp_resize(master, sz).save(buf, format="PNG", optimize=True)
        frames.append((sz, buf.getvalue()))

    header = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    entries, blobs = [], []
    for sz, data in frames:
        dim = 0 if sz >= 256 else sz
        entries.append(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset))
        blobs.append(data)
        offset += len(data)
    out_ico.write_bytes(header + b"".join(entries) + b"".join(blobs))


def recolor_master(
    master: Image.Image,
    c1_hex: str,
    c2_hex: str,
    bg_hex: str,
    rim_hex: str,
    rim_alpha: float,
    bg_strength: float,
    sat_boost: float,
    work_size: int = 256,
) -> Image.Image:
    im = master.resize((work_size, work_size), Image.LANCZOS).convert("RGBA")
    w, h = im.size
    px = im.load()

    c1 = hex_rgb(c1_hex)
    c2 = hex_rgb(c2_hex)
    bg_t = hex_rgb(bg_hex)
    rim_t = hex_rgb(rim_hex)

    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    opx = out.load()

    scale = work_size / 256.0
    half_box = 116.5 * scale
    rad = 52.0 * scale
    center = (work_size - 1) / 2.0

    for y in range(h):
        for x in range(w):
            r8, g8, b8, a8 = px[x, y]
            if a8 == 0:
                continue
            r, g, b = r8 / 255.0, g8 / 255.0, b8 / 255.0
            hue, sat, val = colorsys.rgb_to_hsv(r, g, b)

            m_val = smoothstep(0.28, 0.46, val)
            m_sat = smoothstep(0.30, 0.50, sat)
            ribbon = max(0.0, min(1.0, m_val * m_sat))

            px_c = abs(x - center) - (half_box - rad)
            py_c = abs(y - center) - (half_box - rad)
            sdf = math.hypot(max(px_c, 0.0), max(py_c, 0.0)) + min(max(px_c, py_c), 0.0) - rad
            rim_zone = smoothstep(-6.5 * scale, -1.5 * scale, sdf) * (1.0 - ribbon)

            t_hue = max(0.0, min(1.0, (0.76 - hue) / (0.76 - 0.54)))
            t_pos = max(0.0, min(1.0, (x / w - 0.22) / 0.56))
            t = max(0.0, min(1.0, 0.72 * t_hue + 0.28 * t_pos))

            tr = lerp(c1[0], c2[0], t)
            tg = lerp(c1[1], c2[1], t)
            tb = lerp(c1[2], c2[2], t)

            orig_luma = 0.2126 * r + 0.7152 * g + 0.0722 * b
            shade = max(0.32, min(1.18, val / 0.88))
            spec = smoothstep(0.80, 0.98, val) * (1.0 - smoothstep(0.45, 0.85, sat)) * 0.38

            rr = tr * shade + spec * (1.0 - tr * shade)
            rg = tg * shade + spec * (1.0 - tg * shade)
            rb = tb * shade + spec * (1.0 - tb * shade)

            if sat_boost != 1.0:
                rh, rs, rv = colorsys.rgb_to_hsv(
                    max(0.0, min(1.0, rr)), max(0.0, min(1.0, rg)), max(0.0, min(1.0, rb))
                )
                rr, rg, rb = colorsys.hsv_to_rgb(rh, max(0.0, min(1.0, rs * sat_boost)), rv)

            tile_light = max(0.58, min(1.55, orig_luma / 0.115))
            br = lerp(r, bg_t[0] * tile_light, bg_strength)
            bg_c = lerp(g, bg_t[1] * tile_light, bg_strength)
            bb = lerp(b, bg_t[2] * tile_light, bg_strength)

            if rim_zone > 0.01:
                br = lerp(br, rim_t[0], rim_zone * rim_alpha)
                bg_c = lerp(bg_c, rim_t[1], rim_zone * rim_alpha)
                bb = lerp(bb, rim_t[2], rim_zone * rim_alpha)

            fr = lerp(br, rr, ribbon)
            fg = lerp(bg_c, rg, ribbon)
            fb = lerp(bb, rb, ribbon)

            opx[x, y] = (
                int(round(max(0.0, min(1.0, fr)) * 255)),
                int(round(max(0.0, min(1.0, fg)) * 255)),
                int(round(max(0.0, min(1.0, fb)) * 255)),
                a8,
            )
    return out


def main() -> None:
    master = Image.open(SOURCE).convert("RGBA")
    icon512 = crisp_resize(master, 512)
    icon512.save(ICONS / "icon.png", optimize=True)
    icon512.save(ROOT / "public" / "app-icon.png", optimize=True)
    icon512.save(ROOT / "installer" / "ui" / "icon.png", optimize=True)

    for name, sz in {
        "32x32.png": 32,
        "64x64.png": 64,
        "128x128.png": 128,
        "128x128@2x.png": 256,
        "StoreLogo.png": 50,
        "Square30x30Logo.png": 30,
        "Square44x44Logo.png": 44,
        "Square71x71Logo.png": 71,
        "Square89x89Logo.png": 89,
        "Square107x107Logo.png": 107,
        "Square142x142Logo.png": 142,
        "Square150x150Logo.png": 150,
        "Square284x284Logo.png": 284,
        "Square310x310Logo.png": 310,
    }.items():
        crisp_resize(master, sz).save(ICONS / name, optimize=True)

    save_multi_ico(master, ICONS / "icon.ico")

    # Generate themed PNGs (128x128 for UI) + full multi-res Windows ICOs (16, 24, 32, 48, 64, 256 — ZERO Explorer box!)
    PUBLIC_ICONS.mkdir(parents=True, exist_ok=True)
    THEME_ICONS.mkdir(parents=True, exist_ok=True)
    total_ico_kb = 0
    for name, params in THEMED_VARIANTS.items():
        recolored = recolor_master(master, *params, work_size=256)
        crisp_resize(recolored, 128).save(PUBLIC_ICONS / f"{name}.png", optimize=True)
        ico_out = THEME_ICONS / f"{name}.ico"
        save_multi_ico(recolored, ico_out, sizes=[16, 24, 32, 48, 64, 256])
        total_ico_kb += ico_out.stat().st_size // 1024

    print(
        f"Updated base icon ({(ICONS / 'icon.ico').stat().st_size // 1024} KB) + "
        f"{len(THEMED_VARIANTS)} themed PNGs & multi-res ICOs ({total_ico_kb} KB total)"
    )


if __name__ == "__main__":
    main()
