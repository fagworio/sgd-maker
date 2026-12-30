#!/usr/bin/env python3
"""Validate MD09 atlas sidecars and stage SGDK-compressible atlas resources."""

from __future__ import annotations

import gzip
import hashlib
import json
import pathlib
import re
import sys


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def safe_name(value: str) -> str:
    name = re.sub(r"[^A-Za-z0-9_]", "_", value).strip("_").lower()
    if not name:
        raise ValueError("atlas asset name has no identifier characters")
    return name


def c_int(value: object, default: int, low: int, high: int, field: str) -> int:
    if value is None:
        value = default
    if not isinstance(value, int) or not low <= value <= high:
        raise ValueError(f"{field}={value!r} outside {low}..={high}")
    return value


def emit_runtime_header(manifest: dict, atlas_records: list[dict], output: pathlib.Path) -> bytes:
    atlas_index = {
        (atlas["family"], atlas["asset_name"]): atlas["atlas_index"] for atlas in atlas_records
    }
    frames: list[dict] = []
    cells: list[dict] = []
    timings: list[dict] = []
    se_name_bytes = bytearray()
    se_offsets: dict[str, int] = {}
    animations: list[dict] = []
    seen_animation_ids: set[int] = set()
    for animation in manifest["compiled"]["animations"]:
        animation_id = c_int(animation["id"], 0, 0, 65535, "animation.id")
        if animation_id in seen_animation_ids:
            raise ValueError(f"duplicate animation id {animation_id}")
        seen_animation_ids.add(animation_id)
        name = animation.get("asset_name")
        family = animation.get("asset_family")
        selected_atlas = atlas_index.get((family, name), 0xFFFF)
        first_frame = len(frames)
        first_timing = len(timings)
        for frame in animation["frames"]:
            first_cell = len(cells)
            for cell in frame["cells"]:
                source = cell["source"]
                graphics = cell.get("graphics")
                if source.get("valid") == 1 and graphics is None:
                    raise ValueError(
                        f"animation {animation['id']} active cell has no compiled graphics"
                    )
                if graphics is not None and selected_atlas == 0xFFFF:
                    raise ValueError(f"animation {animation['id']} graphics have no atlas identity")
                cells.append({
                    "valid": c_int(source.get("valid"), 0, 0, 1, "cell.valid"),
                    "cell_id": c_int(source.get("cell_id"), 0, 0, 24, "cell.cell_id"),
                    "first_tile": c_int(
                        graphics.get("first_source_tile") if graphics else 0, 0, 0, 65535,
                        "cell.first_source_tile",
                    ),
                    "tile_columns": c_int(
                        graphics.get("tile_columns") if graphics else 0, 0, 0, 255,
                        "cell.tile_columns",
                    ),
                    "row_stride": c_int(
                        graphics.get("sheet_tile_columns") if graphics else 0, 0, 0, 255,
                        "cell.row_stride",
                    ),
                    "rows": c_int(
                        graphics.get("height", 0) // 8 if graphics else 0, 0, 0, 255,
                        "cell.rows",
                    ),
                    "x": c_int(source.get("x"), 0, -32768, 32767, "cell.x"),
                    "y": c_int(source.get("y"), 0, -32768, 32767, "cell.y"),
                    "zoom": c_int(source.get("zoom"), 100, -32768, 32767, "cell.zoom"),
                    "tone_red": c_int(source.get("tone_red"), 100, -32768, 32767, "cell.tone_red"),
                    "tone_green": c_int(source.get("tone_green"), 100, -32768, 32767, "cell.tone_green"),
                    "tone_blue": c_int(source.get("tone_blue"), 100, -32768, 32767, "cell.tone_blue"),
                    "tone_gray": c_int(source.get("tone_gray"), 100, -32768, 32767, "cell.tone_gray"),
                    "transparency": c_int(source.get("transparency"), 0, -32768, 32767, "cell.transparency"),
                    "variant_index": c_int(
                        cell.get("variant_index"), 0xFFFF, 0, 0xFFFF, "cell.variant_index"
                    ),
                })
            frame_count = len(cells) - first_cell
            if first_cell > 65535 or frame_count > 255:
                raise ValueError("MD09 frame cell table exceeds C ABI limits")
            frames.append({
                "first_cell": first_cell,
                "cell_count": frame_count,
                "source_frame_id": c_int(frame.get("source_frame_id"), 65535, 0, 65535, "frame.id"),
            })
        for timing in animation.get("timings", []):
            presence = 0
            se_name = timing.get("se_name")
            if se_name is not None:
                if not isinstance(se_name, str):
                    raise ValueError(f"animation {animation_id} timing se_name must be text")
                presence |= 1
                if se_name not in se_offsets:
                    encoded_name = se_name.encode("utf-8")
                    if len(se_name_bytes) + len(encoded_name) + 1 > 65535:
                        raise ValueError("MD09 timing sound-name string table exceeds u16 offsets")
                    se_offsets[se_name] = len(se_name_bytes)
                    se_name_bytes.extend(encoded_name)
                    se_name_bytes.append(0)
            values = {}
            fields = (
                "se_volume", "se_tempo", "se_balance", "flash_scope", "flash_red",
                "flash_green", "flash_blue", "flash_power", "screen_shake",
            )
            for bit, key in enumerate(fields, start=1):
                value = timing.get(key)
                values[key] = c_int(value, 0, -32768, 32767, f"timing.{key}")
                if value is not None:
                    presence |= 1 << bit
            timings.append({
                "frame": c_int(timing.get("frame"), 0, 0, 65535, "timing.frame"),
                "presence": presence,
                "se_name_offset": se_offsets.get(se_name, 0xFFFF),
                **values,
            })
        frame_count = len(frames) - first_frame
        timing_count = len(timings) - first_timing
        if first_frame > 65535 or frame_count > 65535 or first_timing > 65535 or timing_count > 65535:
            raise ValueError("MD09 animation frame table exceeds C ABI limits")
        animations.append({
            "id": animation_id,
            "atlas_index": selected_atlas,
            "first_frame": first_frame,
            "frame_count": frame_count,
            "duration_ticks": c_int(animation["duration_ticks"], 0, 0, 65535, "animation.duration_ticks"),
            "scope": c_int(animation.get("scope"), -32768, -32768, 32767, "animation.scope"),
            "position": c_int(animation.get("position"), -32768, -32768, 32767, "animation.position"),
            "first_timing": first_timing,
            "timing_count": timing_count,
        })

    max_tile_bytes = max((atlas["tiles"]["raw_bytes"] for atlas in atlas_records), default=0)
    max_ref_bytes = max((atlas["refs"]["raw_bytes"] for atlas in atlas_records), default=0)
    memory = manifest.get("memory", {})
    if not isinstance(memory, dict):
        raise ValueError("manifest memory plan must be an object")
    max_frame_unique_tiles = c_int(
        memory.get("peak_frame_unique_tile_count"), 0, 0, 65535,
        "memory.peak_frame_unique_tile_count",
    )
    tv = manifest.get("transform_variants") or {}
    variant_specs = tv.get("variants") or []
    variant_tile_count = int(tv.get("unique_tile_count") or 0)
    variant_ref_count = int((tv.get("refs_blob") or {}).get("raw_bytes", 0)) // 4
    out = [
        "/* Generated by scripts/emit_md09_sgdk_assets.py; do not edit. */",
        "#ifndef MD09_RUNTIME_ASSETS_H",
        "#define MD09_RUNTIME_ASSETS_H",
        '#include "../res/md09_generated.h"',
        f"#define MD09_ATLAS_COUNT {len(atlas_records)}u",
        f"#define MD09_ANIMATION_COUNT {len(animations)}u",
        f"#define MD09_FRAME_COUNT {len(frames)}u",
        f"#define MD09_CELL_COUNT {len(cells)}u",
        f"#define MD09_TIMING_COUNT {len(timings)}u",
        f"#define MD09_TIMING_NAME_BYTES {len(se_name_bytes)}u",
        f"#define MD09_VARIANT_COUNT {len(variant_specs)}u",
        f"#define MD09_VARIANT_TILE_COUNT {variant_tile_count}u",
        f"#define MD09_VARIANT_REF_COUNT {variant_ref_count}u",
        f"#define MD09_MAX_ATLAS_TILE_BYTES {max_tile_bytes}u",
        f"#define MD09_MAX_ATLAS_REF_BYTES {max_ref_bytes}u",
        f"#define MD09_MAX_FRAME_UNIQUE_TILES {max_frame_unique_tiles}u",
        f"#define MD09_MAX_FRAME_UNIQUE_TILE_BYTES {max_frame_unique_tiles * 32}u",
        "typedef struct { const u8 *packed_tiles; const u8 *packed_refs; u16 width; u16 height; u16 unique_tile_count; u32 tile_raw_bytes; u32 refs_raw_bytes; u16 palettes[4][16]; } Md09AtlasSpec;",
        "typedef struct { u16 id; u16 atlas_index; u16 first_frame; u16 frame_count; u16 duration_ticks; s16 scope; s16 position; u16 first_timing; u16 timing_count; } Md09AnimationSpec;",
        "typedef struct { u16 first_cell; u8 cell_count; u16 source_frame_id; } Md09FrameSpec;",
        "typedef struct { u16 first_tile; s16 x; s16 y; s16 zoom; s16 tone_red; s16 tone_green; s16 tone_blue; s16 tone_gray; s16 transparency; u8 cell_id; u8 valid; u8 tile_columns; u8 row_stride; u8 rows; u16 variant_index; } Md09CellSpec;",
        "typedef struct { u32 first_ref; u8 tile_columns; u8 rows; u8 zoom_bucket; } Md09VariantSpec;",
        "typedef struct { u16 frame; u16 presence; u16 se_name_offset; s16 se_volume; s16 se_tempo; s16 se_balance; s16 flash_scope; s16 flash_red; s16 flash_green; s16 flash_blue; s16 flash_power; s16 screen_shake; } Md09TimingSpec;",
        "static const Md09AtlasSpec md09_atlases[MD09_ATLAS_COUNT ? MD09_ATLAS_COUNT : 1u] = {",
    ]
    for atlas in atlas_records:
        source = next(
            value for value in manifest["atlases"]
            if value["family"] == atlas["family"] and value["asset_name"] == atlas["asset_name"]
        )
        if not isinstance(source.get("palette_bgr9"), list) or len(source["palette_bgr9"]) != 16:
            raise ValueError(f"atlas {atlas['atlas_index']} palette must contain 16 colors")
        palette_banks = source.get("palette_banks_bgr9") or [source["palette_bgr9"]] * 4
        if len(palette_banks) > 4:
            raise ValueError(f"atlas {atlas['atlas_index']} has more than four CRAM banks")
        if any(not isinstance(bank, list) or len(bank) != 16 for bank in palette_banks):
            raise ValueError(f"atlas {atlas['atlas_index']} palette bank must contain 16 colors")
        palette_banks = palette_banks + [source["palette_bgr9"]] * (4 - len(palette_banks))
        palette = ", ".join("{" + ",".join(str(c_int(value, 0, 0, 65535, "palette")) for value in bank) + "}" for bank in palette_banks)
        out.append(
            f"    {{{atlas['tiles']['symbol']}, {atlas['refs']['symbol']}, {atlas['width']}, {atlas['height']}, "
            f"{atlas['unique_tile_count']}, {atlas['tiles']['raw_bytes']}u, {atlas['refs']['raw_bytes']}u, {{{palette}}}}},"
        )
    if not atlas_records:
        out.append("    {0, 0, 0, 0, 0, 0, 0, {{0}}},")
    out.append("};")
    out.append("static const Md09AnimationSpec md09_animations[MD09_ANIMATION_COUNT ? MD09_ANIMATION_COUNT : 1u] = {")
    for animation in animations:
        out.append(
            f"    {{{animation['id']}, {animation['atlas_index']}, {animation['first_frame']}, "
            f"{animation['frame_count']}, {animation['duration_ticks']}, {animation['scope']}, "
            f"{animation['position']}, {animation['first_timing']}, "
            f"{animation['timing_count']}}},"
        )
    if not animations:
        out.append("    {0, 0xFFFFu, 0, 0, 0, 0, 0, 0, 0},")
    out.append("};")
    out.append("static const Md09FrameSpec md09_frames[MD09_FRAME_COUNT ? MD09_FRAME_COUNT : 1u] = {")
    for frame in frames:
        out.append(f"    {{{frame['first_cell']}, {frame['cell_count']}, {frame['source_frame_id']}}},")
    if not frames:
        out.append("    {0, 0, 0xFFFFu},")
    out.append("};")
    out.append("static const Md09CellSpec md09_cells[MD09_CELL_COUNT ? MD09_CELL_COUNT : 1u] = {")
    for cell in cells:
        out.append(
            "    {{{first_tile}, {x}, {y}, {zoom}, {tone_red}, {tone_green}, {tone_blue}, "
            "{tone_gray}, {transparency}, {cell_id}, {valid}, {tile_columns}, {row_stride}, {rows}, {variant_index}u}},".format(**cell)
        )
    if not cells:
        out.append("    {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFFFFu},")
    out.append("};")
    out.append("static const Md09VariantSpec md09_variants[MD09_VARIANT_COUNT ? MD09_VARIANT_COUNT : 1u] = {")
    for vs in variant_specs:
        out.append(
            f"    {{{int(vs['first_ref'])}u, {int(vs['tile_columns'])}, {int(vs['rows'])}, {int(vs['zoom_bucket'])}}},"
        )
    if not variant_specs:
        out.append("    {0u, 0, 0, 100},")
    out.append("};")
    out.append("static const Md09TimingSpec md09_timings[MD09_TIMING_COUNT ? MD09_TIMING_COUNT : 1u] = {")
    for timing in timings:
        out.append(
            "    {{{frame}, {presence}, {se_name_offset}, {se_volume}, {se_tempo}, {se_balance}, "
            "{flash_scope}, {flash_red}, {flash_green}, {flash_blue}, {flash_power}, {screen_shake}}},".format(**timing)
        )
    if not timings:
        out.append("    {0, 0, 0xFFFFu, 0, 0, 0, 0, 0, 0, 0, 0, 0},")
    out.append("};")
    out.append("static const u8 md09_timing_se_names[MD09_TIMING_NAME_BYTES ? MD09_TIMING_NAME_BYTES : 1u] = {")
    if se_name_bytes:
        for start in range(0, len(se_name_bytes), 16):
            out.append("    " + ", ".join(str(value) for value in se_name_bytes[start:start + 16]) + ",")
    else:
        out.append("    0,")
    out.extend(["};", "#endif /* MD09_RUNTIME_ASSETS_H */", ""])
    output.parent.mkdir(parents=True, exist_ok=True)
    return "\n".join(out).encode("utf-8")


def emit(
    manifest_path: pathlib.Path,
    resource_dir: pathlib.Path,
    output_res: pathlib.Path,
    output_manifest: pathlib.Path,
    runtime_header: pathlib.Path,
) -> dict:
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest.get("schema_version") != "sgd.md09_compiled_animation_manifest.v2":
        raise ValueError("unsupported MD09 animation manifest schema")
    atlases = manifest.get("atlases")
    if not isinstance(atlases, list):
        raise ValueError("MD09 manifest has no atlas list")

    lines = ["// Generated by scripts/emit_md09_sgdk_assets.py; do not edit."]
    records = []
    payloads: list[tuple[str, bytes]] = []
    seen_assets: set[tuple[str, str]] = set()
    for index, atlas in enumerate(atlases):
        family = atlas.get("family")
        asset_name = atlas.get("asset_name")
        if not isinstance(family, str) or not isinstance(asset_name, str):
            raise ValueError(f"atlas {index} is missing family or asset_name")
        identity = (family, asset_name)
        if identity in seen_assets:
            raise ValueError(f"duplicate atlas identity: {identity}")
        seen_assets.add(identity)
        width = c_int(atlas.get("width"), 0, 8, 65535, f"atlas {index} width")
        height = c_int(atlas.get("height"), 0, 8, 65535, f"atlas {index} height")
        unique_tile_count = c_int(
            atlas.get("unique_tile_count"), 0, 1, 65535, f"atlas {index} unique_tile_count"
        )
        input_tile_count = c_int(
            atlas.get("input_tile_count"), 0, 1, 65535, f"atlas {index} input_tile_count"
        )
        if width % 8 or height % 8:
            raise ValueError(f"atlas {index} dimensions must be multiples of eight")
        prefix = f"md09_atlas_{index:03d}_{safe_name(asset_name)}"
        emitted = {}
        for kind in ("tiles", "refs"):
            descriptor = atlas.get(f"{kind[:-1] if kind == 'tiles' else 'refs'}_blob")
            if not isinstance(descriptor, dict):
                raise ValueError(f"atlas {index} is missing its {kind} blob")
            source_name = descriptor.get("file")
            if not isinstance(source_name, str) or pathlib.Path(source_name).name != source_name:
                raise ValueError(f"atlas {index} has an unsafe {kind} sidecar filename")
            source = manifest_path.parent / source_name
            stored = source.read_bytes()
            if sha256(stored) != descriptor.get("stored_sha256"):
                raise ValueError(f"atlas {index} {kind} stored SHA-256 mismatch")
            raw = gzip.decompress(stored)
            if len(raw) != descriptor.get("raw_bytes") or sha256(raw) != descriptor.get("raw_sha256"):
                raise ValueError(f"atlas {index} {kind} raw size or SHA-256 mismatch")
            expected = unique_tile_count * 32 if kind == "tiles" else input_tile_count * 4
            if len(raw) != expected:
                raise ValueError(f"atlas {index} {kind} payload is {len(raw)} bytes, expected {expected}")
            target_name = f"{prefix}_{kind}.bin"
            payloads.append((target_name, raw))
            symbol = f"{prefix}_{kind}"
            # SGDK rescomp applies FAST/LZ4W packing for ROM storage. `far=TRUE`
            # keeps these larger binary resources in the ROM's FAR section.
            lines.append(f'BIN {symbol} "../build/md09_sgdk/{target_name}" 2 2 0 FAST TRUE')
            emitted[kind] = {
                "symbol": symbol,
                "file": target_name,
                "raw_bytes": len(raw),
                "raw_sha256": sha256(raw),
            }
        records.append({
            "atlas_index": index,
            "family": family,
            "asset_name": asset_name,
            "width": width,
            "height": height,
            "input_tile_count": input_tile_count,
            "unique_tile_count": unique_tile_count,
            "tiles": emitted["tiles"],
            "refs": emitted["refs"],
        })

    tv = manifest.get("transform_variants")
    if isinstance(tv, dict) and tv.get("variants"):
        for kind, blob_key, sym in (
            ("tiles", "tile_blob", "md09_variant_tiles"),
            ("refs", "refs_blob", "md09_variant_refs"),
        ):
            descriptor = tv.get(blob_key)
            if not isinstance(descriptor, dict):
                raise ValueError(f"transform_variants missing {blob_key}")
            source_name = descriptor.get("file")
            if not isinstance(source_name, str) or pathlib.Path(source_name).name != source_name:
                raise ValueError(f"transform_variants unsafe {kind} filename")
            stored = (manifest_path.parent / source_name).read_bytes()
            if sha256(stored) != descriptor.get("stored_sha256"):
                raise ValueError(f"transform_variants {kind} stored SHA-256 mismatch")
            raw = gzip.decompress(stored)
            if len(raw) != descriptor.get("raw_bytes") or sha256(raw) != descriptor.get("raw_sha256"):
                raise ValueError(f"transform_variants {kind} raw size/SHA-256 mismatch")
            if len(raw) == 0:
                raw = b"\x00\x00\x00\x00"
            target_name = f"{sym}.bin"
            payloads.append((target_name, raw))
            # NONE compression -> direct ROM-to-VRAM DMA (zero Mega Drive Work RAM cost!)
            lines.append(f'BIN {sym} "../build/md09_sgdk/{target_name}" 2 2 0 NONE TRUE')

    res_bytes = ("\n".join(lines) + "\n").encode("utf-8")
    runtime_bytes = emit_runtime_header(manifest, records, runtime_header)

    resource_dir.mkdir(parents=True, exist_ok=True)
    output_res.parent.mkdir(parents=True, exist_ok=True)
    output_manifest.parent.mkdir(parents=True, exist_ok=True)
    for old in resource_dir.glob("md09_atlas_*.bin"):
        old.unlink()
    for name, raw in payloads:
        (resource_dir / name).write_bytes(raw)
    output_res.write_bytes(res_bytes)
    runtime_header.write_bytes(runtime_bytes)
    result = {
        "schema": "sgd.md09_sgdk_assets.v1",
        "project_id": manifest["project_id"],
        "project_revision": manifest["project_revision"],
        "resources_file": output_res.name,
        "resources_sha256": sha256(res_bytes),
        "runtime_header": runtime_header.name,
        "runtime_header_sha256": sha256(runtime_bytes),
        "runtime_cache_work_ram_bytes": max(
            (atlas["tiles"]["raw_bytes"] + atlas["refs"]["raw_bytes"] for atlas in records),
            default=0,
        ),
        "runtime_rom_resource_bytes_uncompressed": sum(len(data) for _, data in payloads),
        "atlases": records,
    }
    output_manifest.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return result


def main(argv: list[str]) -> int:
    if len(argv) != 6:
        print("usage: emit_md09_sgdk_assets.py MANIFEST RESOURCE_DIR OUTPUT_RES OUTPUT_MANIFEST RUNTIME_HEADER", file=sys.stderr)
        return 2
    try:
        result = emit(
            pathlib.Path(argv[1]),
            pathlib.Path(argv[2]),
            pathlib.Path(argv[3]),
            pathlib.Path(argv[4]),
            pathlib.Path(argv[5]),
        )
    except (OSError, ValueError, KeyError, json.JSONDecodeError) as exc:
        print(f"MD09 SGDK asset emission failed: {exc}", file=sys.stderr)
        return 1
    print(f"SGDK MD09 resources: {len(result['atlases'])} atlases staged")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
