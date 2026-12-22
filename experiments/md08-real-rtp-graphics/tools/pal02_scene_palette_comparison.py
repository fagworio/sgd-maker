#!/usr/bin/env python3
"""Render a source/PAL.01/PAL.02 crop comparison from md06_compile diagnostics."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_REPORT = ROOT / "build/md06_budget_report.json"
DEFAULT_COMPARISON = ROOT / "build/comparison"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--report", type=Path, default=DEFAULT_REPORT)
    parser.add_argument("--comparison-dir", type=Path, default=DEFAULT_COMPARISON)
    parser.add_argument("--output", type=Path, default=DEFAULT_COMPARISON / "pal02-d11-comparison.png")
    parser.add_argument("--block", type=int, default=10, help="zero-based RM2K3 autotile block (10 is D11)")
    args = parser.parse_args()

    report = json.loads(args.report.read_text(encoding="utf-8"))
    chipset = next(item for item in report["provenance"] if item["category"] == "ChipSet")
    if args.block < 4 or args.block >= 12:
        raise SystemExit("comparison crop currently supports D5-D12 blocks (4..11)")
    adjusted = args.block - 4
    source_x = ((adjusted % 2) * 3 + 6) * 16
    source_y = (adjusted // 2 * 4) * 16
    bounds = (source_x, source_y, source_x + 48, source_y + 64)

    candidates = [
        ("01 · ChipSet original", "Indexed source rendered from original palette", "chipset_1_orig.png"),
        ("PAL.01 · global BGR9", "Production baseline quantizer", "chipset_global_bgr9_full.png"),
        ("PAL.02 · scene plan", "Compiled tile indices reconstructed from assigned CRAM bank", "chipset_4_tiles_scene_palette_v2.png"),
    ]
    font_path = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    title_font = ImageFont.truetype(font_path.replace("Sans.ttf", "Sans-Bold.ttf"), 18)
    body_font = ImageFont.truetype(font_path, 13)
    canvas = Image.new("RGB", (1260, 690), "#0b0f16")
    draw = ImageDraw.Draw(canvas)
    draw.text((24, 16), f"PAL.02 · D{args.block + 1} source-tile comparison", font=title_font, fill="#eef4ff")
    draw.text((24, 47), f"Original asset SHA-256 {chipset['source_sha256']} · region {bounds} · nearest-neighbor enlargement", font=body_font, fill="#b7c5d6")
    draw.text((24, 69), "Unreferenced source pixels in the PAL.02 panel remain at the PAL.01 baseline.", font=body_font, fill="#b7c5d6")

    for index, (title, subtitle, filename) in enumerate(candidates):
        image = Image.open(args.comparison_dir / filename).convert("RGB").crop(bounds)
        image = image.resize((384, 512), Image.Resampling.NEAREST)
        x = 24 + index * 410
        draw.rounded_rectangle((x, 100, x + 390, 658), 8, fill="#151d29", outline="#435168", width=1)
        draw.text((x + 10, 110), title, font=title_font, fill="#eef4ff")
        draw.text((x + 10, 138), subtitle, font=body_font, fill="#b7c5d6")
        canvas.paste(image, (x + 3, 165))

    args.output.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.output, format="PNG", optimize=True)
    print(f"output={args.output}")
    print(f"output_sha256={hashlib.sha256(args.output.read_bytes()).hexdigest()}")
    print(f"source_asset_sha256={chipset['source_sha256']}")


if __name__ == "__main__":
    main()
