#!/usr/bin/env python3
"""Audit static 4x4 sprite-block eligibility in a compiled MD09 manifest.

This mirrors the eligibility and bounding-box rules in
resource_md09_pack_sprite_block(). It is a manifest-level audit, not a runtime
SAT counter or a pixel-equivalence test.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import struct
from pathlib import Path


BLOCK_SIDE = 4
REF_BYTES = 4
TILE_BYTES = 32
TRANSPARENT_TILE = 0xFFFF


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def load_blob(root: Path, descriptor: dict) -> bytes:
    path = root / descriptor["file"]
    stored = path.read_bytes()
    if len(stored) != descriptor["stored_bytes"] or sha256(stored) != descriptor["stored_sha256"]:
        raise ValueError(f"stored blob integrity mismatch: {path.name}")
    if descriptor["codec"] != "gzip":
        raise ValueError(f"unsupported blob codec: {descriptor['codec']}")
    raw = gzip.decompress(stored)
    if len(raw) != descriptor["raw_bytes"] or sha256(raw) != descriptor["raw_sha256"]:
        raise ValueError(f"raw blob integrity mismatch: {path.name}")
    return raw


def classify_block(entries: list[tuple[int, int, int, bool]]) -> tuple[str, int]:
    """Return C-equivalent block class and trimmed tile-slot area.

    Entries are row-major (tile index, palette, flip flags, opaque). Transparent
    entries do not constrain palette or flip, matching the C packer.
    """
    if len(entries) != BLOCK_SIDE * BLOCK_SIDE:
        raise ValueError("a sprite block must contain exactly 16 tile refs")
    live = [(x, y, tile, palette, flip) for y in range(4)
            for x in range(4)
            for tile, palette, flip, opaque in [entries[y * 4 + x]] if opaque]
    if not live:
        return "empty", 0
    if len({item[3] for item in live}) > 1:
        return "mixed_palette", 0
    width = max(item[0] for item in live) - min(item[0] for item in live) + 1
    height = max(item[1] for item in live) - min(item[1] for item in live) + 1
    tile_slots = width * height
    if any(item[4] != 0 for item in live):
        return "flip_flags", tile_slots
    return "packable", tile_slots


def load_atlas(manifest_path: Path, atlas: dict) -> tuple[list[tuple[int, int, int]], list[bytes]]:
    root = manifest_path.parent
    tile_raw = load_blob(root, atlas["tile_blob"])
    refs_raw = load_blob(root, atlas["refs_blob"])
    if len(tile_raw) % TILE_BYTES or len(refs_raw) % REF_BYTES:
        raise ValueError("atlas blobs are not tile/ref aligned")
    tiles = [tile_raw[i:i + TILE_BYTES] for i in range(0, len(tile_raw), TILE_BYTES)]
    refs = list(struct.iter_unpack("<HBB", refs_raw))
    return refs, tiles


def analyze_animation(manifest_path: Path, manifest: dict, animation_id: int) -> dict:
    animations = manifest.get("compiled", {}).get("animations", [])
    animation = next((item for item in animations if item.get("id") == animation_id), None)
    if animation is None:
        raise ValueError(f"animation id {animation_id} is missing")
    atlas = next((item for item in manifest.get("atlases", [])
                  if item.get("family") == animation.get("asset_family")
                  and item.get("asset_name") == animation.get("asset_name")), None)
    if atlas is None:
        raise ValueError(f"atlas for animation id {animation_id} is missing")
    refs, tiles = load_atlas(manifest_path, atlas)

    frames = []
    for frame_offset, frame in enumerate(animation.get("frames", [])):
        totals = {"empty": 0, "mixed_palette": 0, "flip_flags": 0, "packable": 0}
        packed_tile_slots = 0
        flip_normalized_tile_slots = 0
        visible_cells = 0
        unsupported_transforms = 0
        for cell in frame.get("cells", []):
            source = cell.get("source", {})
            graphics = cell.get("graphics", {})
            if (not source.get("valid") or source.get("zoom", 100) <= 0
                    or source.get("transparency", 0) >= 100):
                continue
            visible_cells += 1
            if any(source.get(key, 100) != 100
                   for key in ("zoom", "tone_red", "tone_green", "tone_blue", "tone_gray")):
                unsupported_transforms += 1
                continue
            cols = graphics.get("tile_columns", 0)
            rows = graphics.get("height", 0) // 8
            stride = graphics.get("sheet_tile_columns", 0)
            first = graphics.get("first_source_tile", -1)
            if cols <= 0 or rows <= 0 or stride < cols or first < 0:
                raise ValueError("invalid cell tile geometry in compiled manifest")
            for block_y in range(0, rows - BLOCK_SIDE + 1, BLOCK_SIDE):
                for block_x in range(0, cols - BLOCK_SIDE + 1, BLOCK_SIDE):
                    entries = []
                    for y in range(block_y, block_y + BLOCK_SIDE):
                        for x in range(block_x, block_x + BLOCK_SIDE):
                            ref_index = first + y * stride + x
                            if ref_index >= len(refs):
                                raise ValueError("cell tile ref exceeds atlas refs blob")
                            tile_index, palette, flip_flags = refs[ref_index]
                            if tile_index == TRANSPARENT_TILE:
                                entries.append((tile_index, palette, flip_flags, False))
                            elif tile_index >= len(tiles) or palette >= 4 or flip_flags > 3:
                                raise ValueError("invalid tile ref in compiled manifest")
                            else:
                                opaque = any(tiles[tile_index])
                                entries.append((tile_index, palette, flip_flags, opaque))
                    kind, tile_slots = classify_block(entries)
                    totals[kind] += 1
                    if kind == "packable":
                        packed_tile_slots += tile_slots
                        flip_normalized_tile_slots += tile_slots
                    elif kind == "flip_flags":
                        flip_normalized_tile_slots += tile_slots
        frames.append({
            "frame_offset": frame_offset,
            "source_frame_id": frame.get("source_frame_id"),
            "visible_cells": visible_cells,
            "unsupported_transform_cells": unsupported_transforms,
            "candidate_blocks": sum(totals.values()),
            "packable_blocks": totals["packable"],
            "packed_tile_slots": packed_tile_slots,
            "flip_normalizable_blocks": totals["packable"] + totals["flip_flags"],
            "flip_normalized_tile_slots": flip_normalized_tile_slots,
            "rejected_blocks": {key: totals[key] for key in ("empty", "mixed_palette", "flip_flags")},
        })
    return {
        "animation_id": animation_id,
        "name": animation["name"],
        "asset_name": animation["asset_name"],
        "frame_count": len(frames),
        "max_packable_blocks_per_frame": max((frame["packable_blocks"] for frame in frames), default=0),
        "max_flip_normalizable_blocks_per_frame": max(
            (frame["flip_normalizable_blocks"] for frame in frames), default=0),
        "flip_normalizable_blocks_total": sum(frame["flip_normalizable_blocks"] for frame in frames),
        "flip_normalized_tile_slots_total": sum(frame["flip_normalized_tile_slots"] for frame in frames),
        "frames": frames,
    }


def build_report(manifest_path: Path, animation_ids: list[int]) -> dict:
    manifest_path = manifest_path.resolve(strict=True)
    manifest_bytes = manifest_path.read_bytes()
    manifest = json.loads(manifest_bytes)
    max_atlas_tile_bytes = max(
        (atlas["tile_blob"]["raw_bytes"] for atlas in manifest.get("atlases", [])),
        default=0,
    )
    scratch_bytes = max_atlas_tile_bytes // TILE_BYTES
    frame_tile_capacity = manifest.get("memory", {}).get("peak_frame_unique_tile_count", 0)
    block_record_bytes = 10  # Md09UploadedSpriteBlock: one u16 and eight u8 fields.
    scratch_block_capacity = max(
        0, (scratch_bytes - frame_tile_capacity) // block_record_bytes,
    )
    atlas_pairs = {
        (atlas.get("family"), atlas.get("asset_name"))
        for atlas in manifest.get("atlases", [])
    }
    max_normalizable_blocks = 0
    atlas_backed_animation_count = 0
    for animation in manifest.get("compiled", {}).get("animations", []):
        if (animation.get("asset_family"), animation.get("asset_name")) not in atlas_pairs:
            continue
        detail = analyze_animation(manifest_path, manifest, animation["id"])
        atlas_backed_animation_count += 1
        max_normalizable_blocks = max(
            max_normalizable_blocks,
            detail["max_flip_normalizable_blocks_per_frame"],
        )
    return {
        "schema_version": "sgd.md09_sprite_block_audit.v1",
        "manifest_sha256": sha256(manifest_bytes),
        "project_id": manifest.get("project_id"),
        "project_revision": manifest.get("project_revision"),
        "packer_rules": {
            "block_side_tiles": BLOCK_SIDE,
            "opaque_tiles_require_same_palette": True,
            "opaque_tiles_allow_flip_flags_0_to_3": True,
            "runtime_materializes_flips_before_upload": True,
            "transparent_tiles_do_not_constrain_block": True,
            "tile_opacity_rule": "any nonzero byte in 32-byte 4bpp tile",
        },
        "scope_note": "Static manifest eligibility and normalized tile-slot projection; host pixel tests cover tile transforms, but runtime SAT, BlastEm replay, clipping, and RPG_RT parity remain unverified.",
        "packed_block_scratch_budget": {
            "scratch_bytes": scratch_bytes,
            "frame_tile_flip_flag_bytes": frame_tile_capacity,
            "sprite_block_record_bytes": block_record_bytes,
            "sprite_block_capacity": scratch_block_capacity,
            "max_normalizable_blocks_per_frame": max_normalizable_blocks,
            "atlas_backed_animation_count": atlas_backed_animation_count,
            "capacity_covers_manifest": max_normalizable_blocks <= scratch_block_capacity,
        },
        "animations": [analyze_animation(manifest_path, manifest, aid) for aid in animation_ids],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="compiled MD09 animation manifest JSON")
    parser.add_argument("--animation", type=int, action="append", dest="animation_ids",
                        help="animation id to audit (repeatable; defaults to 24 and 26)")
    parser.add_argument("--output", type=Path, help="write JSON report instead of stdout")
    args = parser.parse_args()
    report = build_report(args.manifest, args.animation_ids or [24, 26])
    output = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
    if args.output:
        args.output.write_text(output, encoding="utf-8")
    else:
        print(output, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
