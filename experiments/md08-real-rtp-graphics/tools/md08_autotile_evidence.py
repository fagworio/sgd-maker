#!/usr/bin/env python3
"""Render original-versus-compiled examples for autotiles present in the real map."""

from __future__ import annotations

import argparse
import ast
import hashlib
import json
import re
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_REPORT = ROOT / "build/md06_budget_report.json"
DEFAULT_HEADER = ROOT / "build/md06_assets.h"
DEFAULT_OUTPUT = ROOT / "out/captures/md08-map-autotile-used-patterns.png"
RUST_TABLE = ROOT.parents[1] / "integrations/md-map/src/autotile.rs"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    return ImageFont.truetype(f"/usr/share/fonts/truetype/dejavu/{name}", size)


def rust_constants_and_quadrants() -> dict[int, list[int]]:
    source = RUST_TABLE.read_text(encoding="utf-8")
    constants: dict[str, int] = {}
    for name, expression in re.findall(r"const (\w+): u8 = ([^;]+);", source):
        tree = ast.parse(expression.strip(), mode="eval")

        def evaluate(node: ast.AST) -> int:
            if isinstance(node, ast.Constant) and isinstance(node.value, int):
                return node.value
            if isinstance(node, ast.Name):
                return constants[node.id]
            if isinstance(node, ast.BinOp) and isinstance(node.op, (ast.Add, ast.Mult)):
                left, right = evaluate(node.left), evaluate(node.right)
                return left + right if isinstance(node.op, ast.Add) else left * right
            raise ValueError(f"unsupported Rust constant expression: {expression}")

        constants[name] = evaluate(tree.body)

    result: dict[int, list[int]] = {}
    for pattern, values in re.findall(r"(\d+)\s*=>\s*\[([^\]]+)\]", source):
        result[int(pattern)] = [
            int(value.strip()) if value.strip().isdigit() else constants.get(value.strip(), -1)
            for value in values.split(",")
        ]
    center = result[0]
    result[47] = center
    result[48] = center
    if set(range(50)) - result.keys() or any(v < 0 or v >= 48 for q in result.values() for v in q):
        raise ValueError("could not read the complete 0..49 quadrant table from Rust")
    return result


def c_array(header: str, name: str) -> list[int]:
    match = re.search(rf"static const u(?:16|32) {name}\[[^]]+\] = \{{(.*?)\}};", header, re.S)
    if not match:
        raise ValueError(f"array {name} missing from generated header")
    return [int(value, 16) for value in re.findall(r"0x([0-9A-Fa-f]+)", match.group(1))]


def bgr9_rgb(value: int) -> tuple[int, int, int]:
    return tuple((((value >> shift) & 7) * 255 // 7) for shift in (1, 5, 9))


def rgb_bgr9(rgb: tuple[int, int, int]) -> int:
    r, g, b = rgb
    return (((b >> 5) & 7) << 9) | (((g >> 5) & 7) << 5) | (((r >> 5) & 7) << 1)


def original_pattern(source: Image.Image, block: int, quadrants: list[int]) -> Image.Image:
    if block < 4:
        bx, by = (block % 2) * 3, (block // 2) * 4 + 8
    else:
        b = block - 4
        bx, by = (b % 2) * 3 + 6, (b // 2) * 4
    block_x, block_y = bx * 16, by * 16
    result = Image.new("RGB", (16, 16))
    for q, index in enumerate(quadrants):
        sx = block_x + (index % 6) * 8
        sy = block_y + (index // 6) * 8
        dx, dy = (q % 2) * 8, (q // 2) * 8
        result.paste(source.convert("RGB").crop((sx, sy, sx + 8, sy + 8)), (dx, dy))
    return result


def expected_quantized_pattern(
    source: Image.Image, block: int, quadrants: list[int], palette: list[int]
) -> list[list[int]]:
    source_palette = source.getpalette()
    if source.mode != "P" or source_palette is None:
        raise ValueError("original ChipSet must retain its indexed PNG palette")
    rgb_palette = [tuple(source_palette[i : i + 3]) for i in range(0, len(source_palette), 3)]
    bgr_palette = [rgb_bgr9(rgb) for rgb in rgb_palette]
    remap = [0] * len(bgr_palette)
    for source_index, target in enumerate(bgr_palette):
        if source_index == 0:
            continue
        remap[source_index] = min(
            range(1, 16),
            key=lambda slot: (
                sum(
                    (((target >> shift) & 7) - ((palette[slot] >> shift) & 7)) ** 2
                    for shift in (1, 5, 9)
                ),
                slot,
            ),
        )

    if block < 4:
        bx, by = (block % 2) * 3, (block // 2) * 4 + 8
    else:
        b = block - 4
        bx, by = (b % 2) * 3 + 6, (b // 2) * 4
    output = [[0] * 16 for _ in range(16)]
    for q, index in enumerate(quadrants):
        sx0 = bx * 16 + (index % 6) * 8
        sy0 = by * 16 + (index // 6) * 8
        dx0, dy0 = (q % 2) * 8, (q // 2) * 8
        for py in range(8):
            for px in range(8):
                source_index = int(source.getpixel((sx0 + px, sy0 + py)))
                output[dy0 + py][dx0 + px] = remap[source_index]
    return output


def compiled_pattern_indices(
    tiles: list[int], bg: list[int], palette: list[int], phys_width: int, x: int, y: int
) -> list[list[int]]:
    result = [[0] * 16 for _ in range(16)]
    for q in range(4):
        map_index = (y * 2 + q // 2) * phys_width + x * 2 + q % 2
        word = bg[map_index]
        tile_index = word & 0x07FF
        h_flip, v_flip = bool(word & 0x0800), bool(word & 0x1000)
        palette_index = (word >> 13) & 0x03
        if palette_index != 0:
            raise ValueError("map autotile unexpectedly uses a nonzero palette selector")
        tile = [[0] * 8 for _ in range(8)]
        values = tiles[tile_index * 8 : tile_index * 8 + 8]
        for py, packed_row in enumerate(values):
            for px in range(8):
                shift = (7 - px) * 4
                color_index = (packed_row >> shift) & 0x0F
                tile[py][px] = color_index
        if h_flip:
            tile = [row[::-1] for row in tile]
        if v_flip:
            tile = tile[::-1]
        for py in range(8):
            for px in range(8):
                result[(q // 2) * 8 + py][(q % 2) * 8 + px] = tile[py][px]
    return result


def palette_image(indices: list[list[int]], palette: list[int]) -> Image.Image:
    result = Image.new("RGB", (16, 16))
    for y, row in enumerate(indices):
        for x, index in enumerate(row):
            result.putpixel((x, y), (20, 15, 33) if index == 0 else bgr9_rgb(palette[index]))
    return result


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--report", type=Path, default=DEFAULT_REPORT)
    parser.add_argument("--header", type=Path, default=DEFAULT_HEADER)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    args = parser.parse_args()

    report = json.loads(args.report.read_text(encoding="utf-8"))
    source_entry = next(item for item in report["provenance"] if item["category"] == "ChipSet")
    source_path = Path(source_entry["source_path"])
    source_hash = hashlib.sha256(source_path.read_bytes()).hexdigest()
    if source_hash != source_entry["source_sha256"]:
        raise ValueError("ChipSet source SHA-256 differs from the compiler provenance")
    source = Image.open(source_path)
    quads = rust_constants_and_quadrants()
    header = args.header.read_text(encoding="utf-8")
    tiles = c_array(header, "md03_tiles_data")
    bg = c_array(header, "md03_map0_bg_b")
    palette = c_array(header, "md03_map_palette")
    header_hash = hashlib.sha256(args.header.read_bytes()).hexdigest()
    width, height = report["selected_map_width"], report["selected_map_height"]
    if len(bg) != width * height * 4:
        raise ValueError("generated map plane dimensions do not match the report")

    entries = report["map_autotile_usage"]
    cell_w, cell_h, columns = 384, 150, 4
    rows = (len(entries) + columns - 1) // columns
    canvas = Image.new("RGB", (columns * cell_w + 48, rows * cell_h + 160), "#09111e")
    draw = ImageDraw.Draw(canvas)
    draw.text((24, 18), "MD08.01 · AUTOTILES D PRESENTES NA MAP0002", font=font(28, True), fill="#eef4ff")
    draw.text((24, 58), f"{report['selected_map_name']} · {width}×{height} · ChipSet {source_entry['requested_name']} · SHA-256 {source_hash}", font=font(13), fill="#bac8dc")
    draw.text((24, 82), "Cada linha compara o bloco/padrão original com a reconstrução dos 4 tiles 8×8 compilados e referenciados pela célula indicada.", font=font(13), fill="#bac8dc")
    draw.text((24, 102), f"Header compilado SHA-256 {header_hash} · reconstrução após BGR9 validada pixel a pixel", font=font(12), fill="#bac8dc")

    checked_pixels = 0
    for index, entry in enumerate(entries):
        x0 = 24 + (index % columns) * cell_w
        y0 = 116 + (index // columns) * cell_h
        block, pattern = entry["block"], entry["pattern"]
        x, y = entry["map_cells"][0]
        original = original_pattern(source, block, quads[pattern])
        expected = expected_quantized_pattern(source, block, quads[pattern], palette)
        actual_indices = compiled_pattern_indices(tiles, bg, palette, width * 2, x, y)
        mismatches = sum(
            expected[py][px] != actual_indices[py][px]
            for py in range(16)
            for px in range(16)
        )
        if mismatches:
            raise ValueError(f"compiled D{block + 1} pattern {pattern} differs at {mismatches}/256 pixels")
        checked_pixels += 256
        actual = palette_image(actual_indices, palette)
        draw.rounded_rectangle((x0, y0, x0 + cell_w - 12, y0 + cell_h - 10), 8, fill="#111c2d", outline="#344962")
        draw.text((x0 + 12, y0 + 8), f"D{block + 1} · padrão {pattern} · {entry['cells']} células · exemplo ({x},{y})", font=font(12, True), fill="#eef4ff")
        draw.text((x0 + 15, y0 + 37), "RM2K3 ChipSet", font=font(11), fill="#9eb0c8")
        draw.text((x0 + 188, y0 + 37), "Tiles compilados", font=font(11), fill="#9eb0c8")
        draw.text((x0 + 12, y0 + 55), "0 divergências após quantização", font=font(9), fill="#85d7aa")
        draw.rectangle((x0 + 12, y0 + 72, x0 + 12 + 64, y0 + 136), outline="#667991")
        draw.rectangle((x0 + 184, y0 + 72, x0 + 184 + 64, y0 + 136), outline="#667991")
        canvas.paste(original.resize((64, 64), Image.Resampling.NEAREST), (x0 + 13, y0 + 73))
        canvas.paste(actual.resize((64, 64), Image.Resampling.NEAREST), (x0 + 185, y0 + 73))

    args.output.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.output, format="PNG", optimize=True)
    print(f"saved={args.output} size={canvas.width}x{canvas.height}")
    print(f"chipset_sha256={source_hash}")
    print(f"compiled_header_sha256={header_hash}")
    print(f"entries={len(entries)} cells={sum(entry['cells'] for entry in entries)}")
    print(f"pixel_matches={checked_pixels}/{checked_pixels}")


if __name__ == "__main__":
    main()
