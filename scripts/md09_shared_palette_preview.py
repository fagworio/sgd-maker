#!/usr/bin/env python3
"""Build an original-vs-shared-battle-palette board from a compact MD09 manifest."""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def bgr9_rgb(color: int) -> tuple[int, int, int]:
    red = (color >> 1) & 7
    green = (color >> 5) & 7
    blue = (color >> 9) & 7
    return (red * 255 // 7, green * 255 // 7, blue * 255 // 7)


def find_source(family: str, source_sha256: str, rtp_root: Path) -> Path:
    category = "Battle2" if family.lower() == "battle2" else "Battle"
    matches = []
    for path in (rtp_root / category).glob("*"):
        if path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == source_sha256:
            matches.append(path)
    if len(matches) != 1:
        raise ValueError(f"expected one RTP source for {family}/{source_sha256}, found {len(matches)}")
    return matches[0]


def reconstruct_atlas(atlas: dict, manifest_dir: Path) -> Image.Image:
    width = atlas["width"]
    height = atlas["height"]
    tile_blob = gzip.decompress((manifest_dir / atlas["tile_blob"]["file"]).read_bytes())
    refs_blob = gzip.decompress((manifest_dir / atlas["refs_blob"]["file"]).read_bytes())
    if len(tile_blob) != atlas["unique_tile_count"] * 32:
        raise ValueError(f"{atlas['asset_name']}: unexpected raw tile payload size")
    if len(refs_blob) != (width // 8) * (height // 8) * 4:
        raise ValueError(f"{atlas['asset_name']}: unexpected raw tile-reference size")

    palettes = atlas["palette_banks_bgr9"]
    if len(palettes) != 4:
        raise ValueError(f"{atlas['asset_name']}: shared scene palette needs four banks")
    result = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    pixels = result.load()
    columns = width // 8
    for source_index in range((width // 8) * (height // 8)):
        offset = source_index * 4
        tile_index = refs_blob[offset] | refs_blob[offset + 1] << 8
        bank = refs_blob[offset + 2]
        flips = refs_blob[offset + 3]
        if bank >= 4 or tile_index >= atlas["unique_tile_count"]:
            raise ValueError(f"{atlas['asset_name']}: invalid source tile reference {source_index}")
        tile = tile_blob[tile_index * 32 : tile_index * 32 + 32]
        tx = (source_index % columns) * 8
        ty = (source_index // columns) * 8
        for y in range(8):
            for x in range(8):
                source_x = 7 - x if flips & 1 else x
                source_y = 7 - y if flips & 2 else y
                packed = tile[source_y * 4 + source_x // 2]
                color_index = packed & 0x0F if source_x & 1 else packed >> 4
                color = (0, 0, 0, 0) if color_index == 0 else (*bgr9_rgb(palettes[bank][color_index]), 255)
                pixels[tx + x, ty + y] = color
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("manifest", type=Path)
    parser.add_argument("rtp", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
    board_width = 1560
    panel_width = 380
    panel_height = 205
    columns = 4
    rows = (len(manifest["atlases"]) + columns - 1) // columns
    board = Image.new("RGB", (board_width, 66 + rows * panel_height), (20, 24, 34))
    draw = ImageDraw.Draw(board)
    font = ImageFont.load_default()
    draw.text((18, 12), "MD09 shared battle palettes — source / Mega Drive remap", fill=(238, 242, 250), font=font)
    draw.text((18, 34), f"tiles={manifest['pal02_request_tile_count']}  weighted_distance={manifest['pal02_total_weighted_distance']}", fill=(171, 185, 204), font=font)

    for index, atlas in enumerate(manifest["atlases"]):
        source_path = find_source(atlas["family"], atlas["source_sha256"], args.rtp)
        source_indexed = Image.open(source_path)
        source = source_indexed.convert("RGBA")
        if source_indexed.mode == "P":
            source_alpha = Image.new("L", source_indexed.size, 255)
            source_alpha.putdata([0 if index == 0 else 255 for index in source_indexed.tobytes()])
            source.putalpha(source_alpha)
        if source.size != (atlas["width"], atlas["height"]):
            raise ValueError(f"{source_path.name}: source dimensions differ from the compiled atlas")
        reconstructed = reconstruct_atlas(atlas, args.manifest.parent)
        col = index % columns
        row = index // columns
        left = 12 + col * panel_width
        top = 62 + row * panel_height
        draw.text((left, top), f"{atlas['family']}/{atlas['asset_name']}", fill=(238, 242, 250), font=font)
        for image, label, x in ((source, "source", left), (reconstructed, "shared PAL.02", left + 184)):
            draw.text((x, top + 18), label, fill=(171, 185, 204), font=font)
            thumb = image.resize((160, 160), Image.Resampling.NEAREST)
            board.paste(thumb, (x, top + 34), thumb if thumb.mode == "RGBA" else None)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    board.save(args.output)
    print(f"preview={args.output} atlases={len(manifest['atlases'])} size={board.size}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
