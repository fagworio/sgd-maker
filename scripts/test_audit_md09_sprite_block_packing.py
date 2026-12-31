#!/usr/bin/env python3
"""Tests for the manifest-level MD09 sprite block auditor."""

from __future__ import annotations

import gzip
import hashlib
import importlib.util
import json
import pathlib
import struct
import tempfile
import unittest


SCRIPT = pathlib.Path(__file__).with_name("audit_md09_sprite_block_packing.py")
SPEC = importlib.util.spec_from_file_location("audit_md09_sprite_block_packing", SCRIPT)
assert SPEC and SPEC.loader
AUDITOR = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDITOR)


def descriptor(name: str, raw: bytes, stored: bytes) -> dict:
    return {
        "file": name,
        "codec": "gzip",
        "raw_bytes": len(raw),
        "raw_sha256": hashlib.sha256(raw).hexdigest(),
        "stored_bytes": len(stored),
        "stored_sha256": hashlib.sha256(stored).hexdigest(),
    }


class AuditMd09SpriteBlockPackingTests(unittest.TestCase):
    def test_classifies_empty_mixed_palette_flip_and_trimmed_blocks(self) -> None:
        empty = [(0xFFFF, 0, 0, False)] * 16
        self.assertEqual(AUDITOR.classify_block(empty), ("empty", 0))

        mixed = [(1, 0, 0, True)] * 16
        mixed[15] = (2, 1, 0, True)
        self.assertEqual(AUDITOR.classify_block(mixed), ("mixed_palette", 0))

        flipped = [(1, 0, 0, True)] * 16
        flipped[3] = (2, 0, 2, True)
        self.assertEqual(AUDITOR.classify_block(flipped), ("flip_flags", 16))

        trimmed = [(0xFFFF, 0, 0, False)] * 16
        trimmed[5] = (1, 2, 0, True)
        trimmed[6] = (2, 2, 0, True)
        trimmed[9] = (3, 2, 0, True)
        trimmed[10] = (4, 2, 0, True)
        self.assertEqual(AUDITOR.classify_block(trimmed), ("packable", 4))

    def test_manifest_audit_validates_blobs_and_reports_full_block(self) -> None:
        with tempfile.TemporaryDirectory(prefix="md09-block-audit-") as temp:
            root = pathlib.Path(temp)
            tiles = b"".join(bytes([index + 1]) * 32 for index in range(16))
            refs = b"".join(struct.pack("<HBB", index, 2, 0) for index in range(16))
            tile_gzip = gzip.compress(tiles, mtime=0)
            refs_gzip = gzip.compress(refs, mtime=0)
            (root / "tiles.gz").write_bytes(tile_gzip)
            (root / "refs.gz").write_bytes(refs_gzip)
            manifest_path = root / "manifest.json"
            manifest_path.write_text(json.dumps({
                "project_id": "qa-project",
                "project_revision": "revision-1",
                "atlases": [{
                    "family": "battle",
                    "asset_name": "Probe",
                    "tile_blob": descriptor("tiles.gz", tiles, tile_gzip),
                    "refs_blob": descriptor("refs.gz", refs, refs_gzip),
                }],
                "compiled": {"animations": [{
                    "id": 24,
                    "name": "Probe",
                    "asset_name": "Probe",
                    "asset_family": "battle",
                    "frames": [{
                        "source_frame_id": 1,
                        "cells": [{
                            "source": {
                                "valid": 1, "zoom": 100, "tone_red": 100,
                                "tone_green": 100, "tone_blue": 100,
                                "tone_gray": 100, "transparency": 0,
                            },
                            "graphics": {
                                "width": 32, "height": 32, "tile_columns": 4,
                                "sheet_tile_columns": 4, "first_source_tile": 0,
                            },
                        }],
                    }],
                }]},
            }), encoding="utf-8")

            report = AUDITOR.build_report(manifest_path, [24])
            frame = report["animations"][0]["frames"][0]
            self.assertEqual(frame["candidate_blocks"], 1)
            self.assertEqual(frame["packable_blocks"], 1)
            self.assertEqual(frame["packed_tile_slots"], 16)
            self.assertEqual(frame["flip_normalizable_blocks"], 1)
            self.assertEqual(frame["flip_normalized_tile_slots"], 16)
            self.assertEqual(frame["rejected_blocks"], {
                "empty": 0, "mixed_palette": 0, "flip_flags": 0,
            })
            self.assertEqual(report["packed_block_scratch_budget"]["sprite_block_capacity"], 1)
            self.assertTrue(report["packed_block_scratch_budget"]["capacity_covers_manifest"])

    def test_rejects_corrupt_blob(self) -> None:
        with tempfile.TemporaryDirectory(prefix="md09-block-audit-corrupt-") as temp:
            root = pathlib.Path(temp)
            (root / "tiles.gz").write_bytes(gzip.compress(b"bad", mtime=0))
            descriptor_value = descriptor("tiles.gz", b"good", gzip.compress(b"good", mtime=0))
            with self.assertRaisesRegex(ValueError, "stored blob integrity mismatch"):
                AUDITOR.load_blob(root, descriptor_value)


if __name__ == "__main__":
    unittest.main()
