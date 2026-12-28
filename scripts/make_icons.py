#!/usr/bin/env python3
"""Generate multi-resolution ICO and PNG icons for OpenQB from icons/openqb.png.

Dev-time helper (requires Pillow: `pip install pillow`).
Usage:
    py scripts/make_icons.py
"""

from __future__ import annotations

import struct
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC_PNG = ROOT / "icons" / "openqb.png"
OUT_ICO = ROOT / "icons" / "openqb.ico"
OUT_PNG_DIR = ROOT / "icons"
DOCS_ASSET = ROOT / "docs" / "assets" / "openqb.png"

ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
PNG_SIZES = [32, 64, 128, 256, 512]


def inspect_ico(path: Path) -> list[tuple[int, int, str]]:
    data = path.read_bytes()
    _res, itype, count = struct.unpack("<HHH", data[:6])
    if itype != 1:
        raise ValueError(f"{path}: unexpected ICO type {itype}")
    entries: list[tuple[int, int, str]] = []
    for i in range(count):
        off = 6 + i * 16
        w, h, _c, _r, _p, _bpp, _sz, data_off = struct.unpack("<BBBBHHII", data[off : off + 16])
        w_eff = 256 if w == 0 else w
        h_eff = 256 if h == 0 else h
        fmt = "PNG" if data[data_off : data_off + 4] == b"\x89PNG" else "BMP"
        entries.append((w_eff, h_eff, fmt))
    return entries


def main() -> int:
    if not SRC_PNG.is_file():
        raise FileNotFoundError(f"Source icon not found: {SRC_PNG}")

    with Image.open(SRC_PNG) as im:
        rgba = im.convert("RGBA")
        src_w, src_h = rgba.size
        if src_w < 512 or src_h < 512:
            raise ValueError(f"Expected high-res source icon >=512px, got {src_w}x{src_h}")

        for sz in PNG_SIZES:
            resized = rgba.resize((sz, sz), Image.Resampling.LANCZOS)
            out_png = OUT_PNG_DIR / f"openqb-{sz}.png"
            resized.save(out_png, format="PNG", optimize=True)
            print(f"Wrote {out_png.relative_to(ROOT)} ({sz}x{sz})")

        DOCS_ASSET.parent.mkdir(parents=True, exist_ok=True)
        logo = rgba.resize((128, 128), Image.Resampling.LANCZOS)
        logo.save(DOCS_ASSET, format="PNG", optimize=True)
        print(f"Wrote {DOCS_ASSET.relative_to(ROOT)} (128x128)")

        # Save multi-size ICO explicitly using PNG-compressed icon frames for all sizes.
        rgba.save(
            OUT_ICO,
            format="ICO",
            sizes=[(s, s) for s in ICO_SIZES],
        )
        entries = inspect_ico(OUT_ICO)
        got_sizes = sorted(w for w, _h, _fmt in entries)
        if got_sizes != ICO_SIZES:
            raise RuntimeError(f"ICO sizes mismatch: expected {ICO_SIZES}, got {got_sizes}")
        print(f"Wrote {OUT_ICO.relative_to(ROOT)} sizes={got_sizes}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
