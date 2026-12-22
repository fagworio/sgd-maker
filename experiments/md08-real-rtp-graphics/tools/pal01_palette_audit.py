#!/usr/bin/env python3
"""Audit PAL.01's current palette path against the compiled Map0002 data."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
from collections import Counter
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_REPORT = ROOT / "build/md06_budget_report.json"
DEFAULT_HEADER = ROOT / "build/md06_assets.h"
DEFAULT_JSON = ROOT / "out/captures/pal01-map0002-palette-audit.json"
DEFAULT_IMAGE = ROOT / "out/captures/pal01-map0002-palette-audit.png"
AUDITED_BLOCKS = {0, 1, 4, 10}  # D1, D2, D5, D11


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    face = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    return ImageFont.truetype(f"/usr/share/fonts/truetype/dejavu/{face}", size)


def c_array(header: str, name: str) -> list[int]:
    match = re.search(rf"static const u(?:16|32) {name}\[[^]]+\] = \{{(.*?)\}};", header, re.S)
    if not match:
        raise ValueError(f"array {name} missing from generated header")
    return [int(value, 16) for value in re.findall(r"0x([0-9A-Fa-f]+)", match.group(1))]


def bgr9(rgb: tuple[int, int, int]) -> int:
    r, g, b = rgb
    return (((b >> 5) & 7) << 9) | (((g >> 5) & 7) << 5) | (((r >> 5) & 7) << 1)


def bgr9_rgb(value: int) -> tuple[int, int, int]:
    return tuple((((value >> shift) & 7) * 255 // 7) for shift in (1, 5, 9))


def source_origin(block: int) -> tuple[int, int]:
    if block < 4:
        return (block % 2) * 3, (block // 2) * 4 + 8
    value = block - 4
    return (value % 2) * 3 + 6, (value // 2) * 4


def ground_pixel_origins(block: int, quadrants: list[int]):
    bx, by = source_origin(block)
    for quadrant, subtile in enumerate(quadrants):
        sx0 = bx * 16 + (subtile % 6) * 8
        sy0 = by * 16 + (subtile // 6) * 8
        dx0, dy0 = (quadrant % 2) * 8, (quadrant // 2) * 8
        yield quadrant, subtile, sx0, sy0, dx0, dy0


def oklab(rgb: tuple[int, int, int]) -> tuple[float, float, float]:
    def linear(channel: int) -> float:
        value = channel / 255.0
        return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4

    r, g, b = (linear(channel) for channel in rgb)
    l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    return (
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    )


def delta_oklab(a: tuple[int, int, int], b: tuple[int, int, int]) -> float:
    aa, bb = oklab(a), oklab(b)
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(aa, bb))) * 100.0


def luminance(rgb: tuple[int, int, int]) -> float:
    def linear(channel: int) -> float:
        value = channel / 255.0
        return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4

    r, g, b = (linear(channel) for channel in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def percentile(values: list[float], fraction: float) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    position = (len(ordered) - 1) * fraction
    left, right = math.floor(position), math.ceil(position)
    if left == right:
        return ordered[left]
    blend = position - left
    return ordered[left] * (1.0 - blend) + ordered[right] * blend


def bgr9_luminance(value: int) -> int:
    red, green, blue = ((value >> shift) & 7 for shift in (1, 5, 9))
    return (299 * red + 587 * green + 114 * blue + 500) // 1000


def nearest_slot(target: int, palette: list[int], active_slots: list[int]) -> int:
    return min(
        active_slots,
        key=lambda slot: (
            sum((((target >> shift) & 7) - ((palette[slot] >> shift) & 7)) ** 2 for shift in (1, 5, 9))
            + 2 * (bgr9_luminance(target) - bgr9_luminance(palette[slot])) ** 2,
            slot,
        ),
    )


def read_compiled_cell(
    tiles: list[int], bg: list[int], physical_width: int, x: int, y: int
) -> tuple[list[list[int]], list[dict[str, int | bool]]]:
    output = [[0] * 16 for _ in range(16)]
    refs: list[dict[str, int | bool]] = []
    for quadrant in range(4):
        map_index = (y * 2 + quadrant // 2) * physical_width + x * 2 + quadrant % 2
        word = bg[map_index]
        tile_index = word & 0x07FF
        h_flip, v_flip = bool(word & 0x0800), bool(word & 0x1000)
        bank = (word >> 13) & 0x03
        refs.append({"quadrant": quadrant, "palette_index": bank, "tile_index": tile_index, "h_flip": h_flip, "v_flip": v_flip})
        for py in range(8):
            row = tiles[tile_index * 8 + py]
            values = [((row >> ((7 - px) * 4)) & 0x0F) for px in range(8)]
            if h_flip:
                values.reverse()
            dest_y = (quadrant // 2) * 8 + (7 - py if v_flip else py)
            output[dest_y][(quadrant % 2) * 8 : (quadrant % 2 + 1) * 8] = values
    return output, refs


def quantized_cell(source: Image.Image, block: int, quadrants: list[int], palette: list[int], active: list[int]):
    bx, by = source_origin(block)
    output = [[0] * 16 for _ in range(16)]
    source_indices = [[0] * 16 for _ in range(16)]
    for quadrant, subtile in enumerate(quadrants):
        sx0 = bx * 16 + (subtile % 6) * 8
        sy0 = by * 16 + (subtile // 6) * 8
        dx0, dy0 = (quadrant % 2) * 8, (quadrant // 2) * 8
        for py in range(8):
            for px in range(8):
                source_idx = int(source.getpixel((sx0 + px, sy0 + py)))
                source_indices[dy0 + py][dx0 + px] = source_idx
                if source_idx:
                    rgb = tuple(source.getpalette()[source_idx * 3 : source_idx * 3 + 3])
                    output[dy0 + py][dx0 + px] = nearest_slot(bgr9(rgb), palette, active)
    return source_indices, output


def render_indices(indices: list[list[int]], palette: list[int]) -> Image.Image:
    image = Image.new("RGB", (16, 16))
    for y, row in enumerate(indices):
        for x, index in enumerate(row):
            image.putpixel((x, y), (20, 15, 33) if index == 0 else bgr9_rgb(palette[index]))
    return image


def render_source_indices(indices: list[list[int]], source_palette: list[int]) -> Image.Image:
    image = Image.new("RGB", (16, 16))
    for y, row in enumerate(indices):
        for x, index in enumerate(row):
            if index == 0:
                color = (20, 15, 33)
            else:
                color = tuple(source_palette[index * 3 : index * 3 + 3])
            image.putpixel((x, y), color)
    return image


def render_bgr9_indices(indices: list[list[int]], source_palette: list[int]) -> Image.Image:
    image = Image.new("RGB", (16, 16))
    for y, row in enumerate(indices):
        for x, index in enumerate(row):
            if index == 0:
                color = (20, 15, 33)
            else:
                rgb = tuple(source_palette[index * 3 : index * 3 + 3])
                color = bgr9_rgb(bgr9(rgb))
            image.putpixel((x, y), color)
    return image


def cell_metrics(source_indices, quantized, compiled, source_palette, effective_palette):
    original_rgb: list[tuple[int, int, int] | None] = []
    quantized_rgb: list[tuple[int, int, int] | None] = []
    compiled_rgb: list[tuple[int, int, int] | None] = []
    errors: list[float] = []
    recon_errors: list[float] = []
    index_mismatches = 0
    for y in range(16):
        for x in range(16):
            idx = source_indices[y][x]
            if idx == 0:
                original_rgb.append(None)
                quantized_rgb.append(None)
                compiled_rgb.append(None)
                index_mismatches += compiled[y][x] != quantized[y][x]
                continue
            original = tuple(source_palette[idx * 3 : idx * 3 + 3])
            q_rgb = bgr9_rgb(effective_palette[quantized[y][x]])
            c_rgb = bgr9_rgb(effective_palette[compiled[y][x]])
            original_rgb.append(original)
            quantized_rgb.append(q_rgb)
            compiled_rgb.append(c_rgb)
            errors.append(delta_oklab(original, q_rgb))
            recon_errors.append(delta_oklab(q_rgb, c_rgb))
            index_mismatches += compiled[y][x] != quantized[y][x]

    src_luma = [luminance(value) for value in original_rgb if value is not None]
    quant_luma = [luminance(value) for value in quantized_rgb if value is not None]
    edges_before: list[float] = []
    edges_after: list[float] = []
    for y in range(16):
        for x in range(16):
            here = y * 16 + x
            for nx, ny in ((x + 1, y), (x, y + 1)):
                if nx >= 16 or ny >= 16:
                    continue
                there = ny * 16 + nx
                if original_rgb[here] is None or original_rgb[there] is None:
                    continue
                edges_before.append(abs(luminance(original_rgb[here]) - luminance(original_rgb[there])))
                edges_after.append(abs(luminance(quantized_rgb[here]) - luminance(quantized_rgb[there])))

    before_spread = percentile(src_luma, 0.95) - percentile(src_luma, 0.05)
    after_spread = percentile(quant_luma, 0.95) - percentile(quant_luma, 0.05)
    before_edge = sum(edges_before) / max(1, len(edges_before))
    after_edge = sum(edges_after) / max(1, len(edges_after))
    return {
        "opaque_pixels": len(errors),
        "quantization_delta_oklab_x100_mean": sum(errors) / max(1, len(errors)),
        "quantization_delta_oklab_x100_p95": percentile(errors, 0.95),
        "quantization_delta_oklab_x100_max": max(errors, default=0.0),
        "reconstruction_delta_oklab_x100_mean": sum(recon_errors) / max(1, len(recon_errors)),
        "reconstruction_index_mismatches": index_mismatches,
        "luminance_spread_p95_minus_p05_before": before_spread,
        "luminance_spread_p95_minus_p05_after": after_spread,
        "luminance_spread_loss_percent": 0.0 if before_spread == 0 else (before_spread - after_spread) / before_spread * 100.0,
        "mean_neighbor_luminance_contrast_before": before_edge,
        "mean_neighbor_luminance_contrast_after": after_edge,
        "mean_neighbor_contrast_loss_percent": 0.0 if before_edge == 0 else (before_edge - after_edge) / before_edge * 100.0,
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--report", type=Path, default=DEFAULT_REPORT)
    parser.add_argument("--header", type=Path, default=DEFAULT_HEADER)
    parser.add_argument("--json", type=Path, default=DEFAULT_JSON)
    parser.add_argument("--image", type=Path, default=DEFAULT_IMAGE)
    args = parser.parse_args()

    report = json.loads(args.report.read_text(encoding="utf-8"))
    source_entry = next(item for item in report["provenance"] if item["category"] == "ChipSet")
    source_path = Path(source_entry["source_path"])
    source_bytes = source_path.read_bytes()
    source_hash = hashlib.sha256(source_bytes).hexdigest()
    if source_hash != source_entry["source_sha256"]:
        raise ValueError("ChipSet source SHA-256 differs from the compiler provenance")
    source = Image.open(source_path)
    if source.mode != "P" or source.getpalette() is None:
        raise ValueError("PAL.01 audit requires the original indexed ChipSet palette")
    source_palette = source.getpalette()
    header = args.header.read_text(encoding="utf-8")
    header_hash = hashlib.sha256(args.header.read_bytes()).hexdigest()
    effective_palette = c_array(header, "md03_map_palette")
    if len(effective_palette) != 16 or effective_palette != c_array(header, "md08_explore_pal0"):
        raise ValueError("generated map CRAM palette differs from exploration PAL0")
    tiles = c_array(header, "md03_tiles_data")
    bg = c_array(header, "md03_map0_bg_b")
    bg_a = c_array(header, "md03_map0_bg_a")
    width, height = report["selected_map_width"], report["selected_map_height"]
    if len(bg) != width * height * 4 or len(bg_a) != width * height * 4:
        raise ValueError("compiled map planes do not match the selected scene dimensions")

    used_slots = {0}
    for word in bg + bg_a:
        tile_index = word & 0x07FF
        used_slots.add((word >> 13) & 0x03)
        for row in tiles[tile_index * 8 : tile_index * 8 + 8]:
            used_slots.update((row >> (shift * 4)) & 0x0F for shift in range(8))
    active_palette_slots = sorted(slot for slot in used_slots if slot != 0)
    if any(bank != 0 for bank in {((word >> 13) & 3) for word in bg + bg_a}):
        raise ValueError("current Map0002 baseline expects one map palette bank")

    grouped = [entry for entry in report["map_autotile_usage"] if entry["block"] in AUDITED_BLOCKS]
    if {entry["block"] for entry in grouped} != AUDITED_BLOCKS:
        raise ValueError("Map0002 must contain D1, D2, D5 and D11 for this PAL.01 baseline")
    pattern_reports = []
    visuals = []
    all_original_palette_counts: Counter[tuple[int, int, int, int]] = Counter()
    all_effective_counts: Counter[int] = Counter()
    bank_counts: Counter[int] = Counter()
    total_pixels = total_index_mismatches = 0
    cram_roundtrip_values = 0
    for red in range(8):
        for green in range(8):
            for blue in range(8):
                packed = (blue << 9) | (green << 5) | (red << 1)
                if bgr9(bgr9_rgb(packed)) != packed:
                    raise ValueError(f"CRAM BGR9 conversion failed round trip for 0x{packed:03X}")
                cram_roundtrip_values += 1

    for entry in grouped:
        block, pattern = entry["block"], entry["pattern"]
        cell_reports = []
        src_counts: Counter[int] = Counter()
        effective_counts: Counter[int] = Counter()
        dropped_counts: Counter[int] = Counter()
        palette_index_counts: Counter[tuple[int, int, int]] = Counter()
        pattern_bank_counts: Counter[int] = Counter()
        quant_errors: list[float] = []
        bgr9_errors: list[float] = []
        palette_selection_errors: list[float] = []
        recon_errors: list[float] = []
        luma_before: list[float] = []
        luma_after: list[float] = []
        edge_before: list[float] = []
        edge_after: list[float] = []
        mismatch_count = opaque_count = 0
        example_visual = None

        for x, y in entry["map_cells"]:
            source_indices, quantized = quantized_cell(source, block, entry["quadrants"], effective_palette, active_palette_slots)
            compiled, refs = read_compiled_cell(tiles, bg, width * 2, x, y)
            if len(refs) != 4 or any(ref["palette_index"] != 0 for ref in refs):
                raise ValueError(f"unexpected palette bank on D{block + 1} pattern {pattern} at ({x},{y})")
            metrics = cell_metrics(source_indices, quantized, compiled, source_palette, effective_palette)
            opaque_count += metrics["opaque_pixels"]
            mismatch_count += metrics["reconstruction_index_mismatches"]
            quant_errors.extend(
                delta_oklab(tuple(source_palette[source_indices[py][px] * 3 : source_indices[py][px] * 3 + 3]), bgr9_rgb(effective_palette[quantized[py][px]]))
                for py in range(16) for px in range(16) if source_indices[py][px] != 0
            )
            bgr9_errors.extend(
                delta_oklab(
                    tuple(source_palette[source_indices[py][px] * 3 : source_indices[py][px] * 3 + 3]),
                    bgr9_rgb(bgr9(tuple(source_palette[source_indices[py][px] * 3 : source_indices[py][px] * 3 + 3]))),
                )
                for py in range(16) for px in range(16) if source_indices[py][px] != 0
            )
            palette_selection_errors.extend(
                delta_oklab(
                    bgr9_rgb(bgr9(tuple(source_palette[source_indices[py][px] * 3 : source_indices[py][px] * 3 + 3]))),
                    bgr9_rgb(effective_palette[quantized[py][px]]),
                )
                for py in range(16) for px in range(16) if source_indices[py][px] != 0
            )
            recon_errors.extend(
                delta_oklab(bgr9_rgb(effective_palette[quantized[py][px]]), bgr9_rgb(effective_palette[compiled[py][px]]))
                for py in range(16) for px in range(16) if source_indices[py][px] != 0
            )
            for py in range(16):
                for px in range(16):
                    src_idx = source_indices[py][px]
                    if src_idx == 0:
                        continue
                    rgb = tuple(source_palette[src_idx * 3 : src_idx * 3 + 3])
                    color = bgr9(rgb)
                    src_counts[color] += 1
                    palette_index_counts[(src_idx, rgb[0] << 16 | rgb[1] << 8 | rgb[2], color)] += 1
                    effective_counts[quantized[py][px]] += 1
                    if color not in {effective_palette[slot] for slot in active_palette_slots}:
                        dropped_counts[color] += 1
                    luma_before.append(luminance(rgb))
                    luma_after.append(luminance(bgr9_rgb(effective_palette[quantized[py][px]])))
            for py in range(16):
                for px in range(16):
                    if source_indices[py][px] == 0:
                        continue
                    left = px * 16 + py
                    for nx, ny in ((px + 1, py), (px, py + 1)):
                        if nx >= 16 or ny >= 16 or source_indices[ny][nx] == 0:
                            continue
                        left_rgb = tuple(source_palette[source_indices[py][px] * 3 : source_indices[py][px] * 3 + 3])
                        right_rgb = tuple(source_palette[source_indices[ny][nx] * 3 : source_indices[ny][nx] * 3 + 3])
                        q_left = bgr9_rgb(effective_palette[quantized[py][px]])
                        q_right = bgr9_rgb(effective_palette[quantized[ny][nx]])
                        edge_before.append(abs(luminance(left_rgb) - luminance(right_rgb)))
                        edge_after.append(abs(luminance(q_left) - luminance(q_right)))
            for ref in refs:
                bank_counts[int(ref["palette_index"])] += 1
                pattern_bank_counts[int(ref["palette_index"])] += 1
            cell_reports.append({
                "map_cell": [x, y],
                "quadrant_tiles_8x8": refs,
                "palette_banks_by_quadrant": [int(ref["palette_index"]) for ref in refs],
            })
            if example_visual is None:
                error = Image.new("RGB", (16, 16))
                for py in range(16):
                    for px in range(16):
                        error.putpixel((px, py), (20, 90, 45) if quantized[py][px] == compiled[py][px] else (220, 35, 45))
                example_visual = (
                    render_source_indices(source_indices, source_palette),
                    render_bgr9_indices(source_indices, source_palette),
                    render_indices(quantized, effective_palette),
                    render_indices(compiled, effective_palette),
                    error,
                )

        source_palette_rows = [
            {"source_index": idx, "rgb_hex": f"#{rgb:06X}", "source_bgr9": f"0x{color:03X}", "pixel_frequency": count}
            for (idx, rgb, color), count in sorted(palette_index_counts.items(), key=lambda item: (-item[1], item[0]))
        ]
        effective_palette_rows = [
            {"slot": slot, "bgr9": f"0x{effective_palette[slot]:03X}", "rgb_hex": "#%02X%02X%02X" % bgr9_rgb(effective_palette[slot]), "pixel_frequency": effective_counts[slot]}
            for slot in active_palette_slots
        ]
        unique_source_colors = len(src_counts)
        before_spread = percentile(luma_before, 0.95) - percentile(luma_before, 0.05)
        after_spread = percentile(luma_after, 0.95) - percentile(luma_after, 0.05)
        before_edge = sum(edge_before) / max(1, len(edge_before))
        after_edge = sum(edge_after) / max(1, len(edge_after))
        pattern_report = {
            "block": block,
            "label": f"D{block + 1}",
            "pattern": pattern,
            "map_cell_count": entry["cells"],
            "map_cells": entry["map_cells"],
            "quadrant_source_subtiles_8x8": entry["quadrants"],
            "palette_banks_by_quadrant": [0, 0, 0, 0],
            "palette_banks_observed_counts": dict(sorted(pattern_bank_counts.items())),
            "pixel_count_opaque": opaque_count,
            "original_palette_colors_used": unique_source_colors,
            "effective_palette_colors_used": len({slot for slot, count in effective_counts.items() if count}),
            "discarded_bgr9_colors": len(dropped_counts),
            "discarded_bgr9_pixel_count": sum(dropped_counts.values()),
            "discarded_bgr9_frequency": [{"bgr9": f"0x{color:03X}", "pixel_frequency": count} for color, count in sorted(dropped_counts.items(), key=lambda item: (-item[1], item[0]))],
            "source_palette_frequency": source_palette_rows,
            "effective_palette": effective_palette_rows,
            "quantization_delta_oklab_x100_mean": sum(quant_errors) / max(1, len(quant_errors)),
            "quantization_delta_oklab_x100_p95": percentile(quant_errors, 0.95),
            "quantization_delta_oklab_x100_max": max(quant_errors, default=0.0),
            "source_to_bgr9_delta_oklab_x100_mean": sum(bgr9_errors) / max(1, len(bgr9_errors)),
            "source_to_bgr9_delta_oklab_x100_p95": percentile(bgr9_errors, 0.95),
            "bgr9_to_selected_palette_delta_oklab_x100_mean": sum(palette_selection_errors) / max(1, len(palette_selection_errors)),
            "bgr9_to_selected_palette_delta_oklab_x100_p95": percentile(palette_selection_errors, 0.95),
            "luminance_spread_p95_minus_p05_before": before_spread,
            "luminance_spread_p95_minus_p05_after": after_spread,
            "luminance_spread_loss_percent": 0.0 if before_spread == 0 else (before_spread - after_spread) / before_spread * 100.0,
            "mean_neighbor_luminance_contrast_before": before_edge,
            "mean_neighbor_luminance_contrast_after": after_edge,
            "mean_neighbor_contrast_loss_percent": 0.0 if before_edge == 0 else (before_edge - after_edge) / before_edge * 100.0,
            "reconstruction_index_mismatches": mismatch_count,
            "reconstruction_pixel_count": opaque_count,
            "reconstruction_delta_oklab_x100_mean": sum(recon_errors) / max(1, len(recon_errors)),
            "cells": cell_reports,
        }
        pattern_reports.append(pattern_report)
        visuals.append((pattern_report, example_visual))
        total_pixels += opaque_count
        total_index_mismatches += mismatch_count
        all_original_palette_counts.update(src_counts)
        all_effective_counts.update(effective_counts)

    effective_palette_rows = [
        {"slot": slot, "bgr9": f"0x{effective_palette[slot]:03X}", "rgb_hex": "#%02X%02X%02X" % bgr9_rgb(effective_palette[slot])}
        for slot in range(16)
    ]
    audit = {
        "schema": "pal01.palette_audit.v1",
        "source": {"map_id": report["selected_map_id"], "map_name": report["selected_map_name"], "map_size": [width, height], "chipset": source_entry["requested_name"], "sha256": source_hash, "original_indexed_palette_entries": len(source_palette) // 3, "png_tRNS_alpha": source.info.get("transparency") is not None, "format_transparency_contract": "current RM2K3 import path reserves source palette index 0 for transparent pixels; source indexed PNG has no tRNS alpha chunk"},
        "compiler_baseline": {"header_sha256": header_hash, "quantizer": "production local-contrast quantizer: select by frequency + 2x local edge exposure + 24x distinct 8x8 source-tile support; smooth BGR9 ramp participation breaks ties only after that score and frequency; fill missing BGR9 luminance levels only by replacing a duplicate; remap distance = squared 3-bit RGB distance + 2x squared integer luminance distance", "map_palette_bank": 0, "active_map_palette_slots": active_palette_slots, "effective_cram_palette_bgr9": effective_palette_rows, "bgr9_cram_roundtrip_values_checked": cram_roundtrip_values, "bgr9_cram_roundtrip_exact": cram_roundtrip_values == 512, "unique_source_colors_in_audited_map_cells": len(all_original_palette_counts), "unique_effective_indices_in_audited_map_cells": len(all_effective_counts), "bank_assignment_counts_for_audited_8x8_quadrants": dict(sorted(bank_counts.items()))},
        "aggregates": {"patterns": len(pattern_reports), "source_opaque_pixels": total_pixels, "compiled_reconstruction_index_mismatches": total_index_mismatches, "reconstruction_pixel_exact": total_index_mismatches == 0},
        "patterns": pattern_reports,
        "scope_note": "PAL.01 incremental local-contrast quantizer. OKLab is used here solely as an evaluation metric. Palette allocation remains global per ChipSet; no scene/tile allocator, dithering, effects, or runtime palette scheduler is implemented.",
    }
    args.json.parent.mkdir(parents=True, exist_ok=True)
    args.json.write_text(json.dumps(audit, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    columns, card_w, card_h, gap = 4, 500, 184, 16
    rows = (len(visuals) + columns - 1) // columns
    canvas = Image.new("RGB", (columns * card_w + 40, rows * card_h + 176), "#09111e")
    draw = ImageDraw.Draw(canvas)
    draw.text((24, 18), "PAL.01 · PALETAS DOS AUTOTILES", font=font(28, True), fill="#eef4ff")
    draw.text((24, 56), f"Map0002 · ChipSet {source_entry['requested_name']} · source SHA-256 {source_hash}", font=font(14), fill="#bac8dc")
    draw.text((24, 80), f"CRAM palette SHA header {header_hash} · banco 0 em todos os tiles/quadrantes usados · OKLab é somente métrica", font=font(13), fill="#bac8dc")
    draw.text((24, 104), "ORIG → BGR9 = perda na conversão; PAL15 = perda na seleção; COMPILED = saída; RECON verde = índices exatos", font=font(13), fill="#bac8dc")
    draw.text((24, 122), "Δcontrast Y > 0 indica perda; < 0 indica aumento medido. BGR9/PAL15 usam cores reconstruídas da CRAM.", font=font(12), fill="#bac8dc")
    for index, (item, images) in enumerate(visuals):
        col, row = index % columns, index // columns
        x0, y0 = 20 + col * card_w, 148 + row * card_h
        draw.rounded_rectangle((x0, y0, x0 + card_w - gap, y0 + card_h - gap), 8, fill="#111c2d", outline="#344962")
        draw.text((x0 + 10, y0 + 8), f"{item['label']} · pattern {item['pattern']} · {item['map_cell_count']} célula(s) · bancos 0/0/0/0", font=font(12, True), fill="#eef4ff")
        draw.text((x0 + 10, y0 + 28), f"ΔOKLab×100 source→PAL15 {item['quantization_delta_oklab_x100_mean']:.2f} · discarded {item['discarded_bgr9_colors']} · Δcontrast Y {item['luminance_spread_loss_percent']:+.1f}%", font=font(9), fill="#aab9ce")
        labels = ("ORIG", "BGR9", "PAL15", "COMPILED", "RECON")
        for panel, (label, image) in enumerate(zip(labels, images)):
            px = x0 + 10 + panel * 94
            draw.text((px, y0 + 49), label, font=font(8, True), fill="#c6d3e5")
            draw.rectangle((px, y0 + 66, px + 78, y0 + 144), fill="#07101d", outline="#52647c")
            canvas.paste(image.resize((76, 76), Image.Resampling.NEAREST), (px + 1, y0 + 67))
    args.image.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.image, format="PNG", optimize=True)
    print(f"patterns={len(pattern_reports)} source_pixels={total_pixels} reconstruction_mismatches={total_index_mismatches}")
    print(f"source_sha256={source_hash} header_sha256={header_hash}")
    print(f"json={args.json} image={args.image}")


if __name__ == "__main__":
    main()
