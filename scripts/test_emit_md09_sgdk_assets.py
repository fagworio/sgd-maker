#!/usr/bin/env python3
"""Unit tests for checked MD09-to-SGDK binary resource staging."""

from __future__ import annotations

import gzip
import hashlib
import importlib.util
import json
import pathlib
import tempfile
import unittest


SCRIPT = pathlib.Path(__file__).with_name("emit_md09_sgdk_assets.py")
SPEC = importlib.util.spec_from_file_location("emit_md09_sgdk_assets", SCRIPT)
assert SPEC and SPEC.loader
EMITTER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(EMITTER)


def descriptor(name: str, raw: bytes, stored: bytes) -> dict:
    return {
        "file": name,
        "codec": "gzip",
        "raw_bytes": len(raw),
        "raw_sha256": hashlib.sha256(raw).hexdigest(),
        "stored_bytes": len(stored),
        "stored_sha256": hashlib.sha256(stored).hexdigest(),
    }


class EmitMd09SgdkAssetsTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory(prefix="md09-sgdk-assets-")
        self.root = pathlib.Path(self.temp.name)
        self.manifest_path = self.root / "md09.json"
        self.resource_dir = self.root / "md09_sgdk"
        self.output_res = self.root / "res/md09_generated.res"
        self.output_manifest = self.root / "build/md09_sgdk_assets.json"
        self.runtime_header = self.root / "build/md09_runtime_assets.h"
        self.tiles = bytes(range(64))
        self.refs = bytes((0, 0, 1, 0, 1, 0, 2, 3))
        tile_blob = gzip.compress(self.tiles, mtime=0)
        refs_blob = gzip.compress(self.refs, mtime=0)
        (self.root / "tiles.gz").write_bytes(tile_blob)
        (self.root / "refs.gz").write_bytes(refs_blob)
        self.manifest = {
            "schema_version": "sgd.md09_compiled_animation_manifest.v2",
            "project_id": "qa-project",
            "project_revision": "revision-1",
            "memory": {"peak_frame_unique_tile_count": 2},
            "compiled": {"animations": [{
                "id": 7,
                "name": "Single cell probe",
                "asset_name": "Test/Effect A",
                "asset_family": "battle",
                "scope": 2,
                "position": 1,
                "duration_ticks": 1,
                "timings": [{
                    "frame": 0,
                    "se_name": "Slash",
                    "se_volume": 90,
                    "se_tempo": 120,
                    "se_balance": -20,
                    "flash_scope": 1,
                    "flash_red": 10,
                    "flash_green": 20,
                    "flash_blue": 30,
                    "flash_power": 40,
                    "screen_shake": 2,
                }],
                "frames": [{
                    "source_frame_id": 1,
                    "cells": [{
                        "source": {
                            "valid": 1,
                            "cell_id": 1,
                            "x": -12,
                            "y": 8,
                            "zoom": 120,
                            "tone_red": 100,
                            "tone_green": 90,
                            "tone_blue": 80,
                            "tone_gray": 5,
                            "transparency": 25,
                        },
                        "graphics": {
                            "first_source_tile": 0,
                            "tile_columns": 1,
                            "sheet_tile_columns": 2,
                            "height": 8,
                        },
                    }],
                }],
            }]},
            "atlases": [{
                "family": "battle",
                "asset_name": "Test/Effect A",
                "width": 16,
                "height": 8,
                "palette_bgr9": [0] * 16,
                "palette_banks_bgr9": [[0] * 16],
                "input_tile_count": 2,
                "unique_tile_count": 2,
                "tile_blob": descriptor("tiles.gz", self.tiles, tile_blob),
                "refs_blob": descriptor("refs.gz", self.refs, refs_blob),
            }],
        }
        self.write_manifest()

    def tearDown(self) -> None:
        self.temp.cleanup()

    def write_manifest(self) -> None:
        self.manifest_path.write_text(json.dumps(self.manifest), encoding="utf-8")

    def test_emits_raw_payloads_and_deterministic_fast_resources(self) -> None:
        result = EMITTER.emit(
            self.manifest_path, self.resource_dir, self.output_res, self.output_manifest,
            self.runtime_header,
        )
        self.assertEqual((self.resource_dir / "md09_atlas_000_test_effect_a_tiles.bin").read_bytes(), self.tiles)
        self.assertEqual((self.resource_dir / "md09_atlas_000_test_effect_a_refs.bin").read_bytes(), self.refs)
        resource_text = self.output_res.read_text(encoding="utf-8")
        self.assertIn("FAST TRUE", resource_text)
        self.assertIn("md09_atlas_000_test_effect_a_tiles", resource_text)
        self.assertEqual(result["schema"], "sgd.md09_sgdk_assets.v1")
        self.assertEqual(result["project_revision"], "revision-1")
        self.assertEqual(json.loads(self.output_manifest.read_text(encoding="utf-8")), result)
        runtime = self.runtime_header.read_text(encoding="utf-8")
        self.assertIn("MD09_ANIMATION_COUNT 1u", runtime)
        self.assertIn("MD09_MAX_FRAME_UNIQUE_TILES 2u", runtime)
        self.assertIn("MD09_MAX_FRAME_UNIQUE_TILE_BYTES 64u", runtime)
        self.assertIn("{7, 0, 0, 1, 1, 2, 1, 0, 1}", runtime)
        self.assertIn("{0, -12, 8, 120, 100, 90, 80, 5, 25, 1, 1, 1, 2, 1, 65535u}", runtime)
        self.assertIn("{0, 1023, 0, 90, 120, -20, 1, 10, 20, 30, 40, 2}", runtime)
        self.assertIn("83, 108, 97, 115, 104, 0", runtime)
        first_outputs = (
            self.output_res.read_bytes(),
            self.output_manifest.read_bytes(),
            self.runtime_header.read_bytes(),
            (self.resource_dir / "md09_atlas_000_test_effect_a_tiles.bin").read_bytes(),
        )
        EMITTER.emit(
            self.manifest_path, self.resource_dir, self.output_res, self.output_manifest,
            self.runtime_header,
        )
        second_outputs = (
            self.output_res.read_bytes(),
            self.output_manifest.read_bytes(),
            self.runtime_header.read_bytes(),
            (self.resource_dir / "md09_atlas_000_test_effect_a_tiles.bin").read_bytes(),
        )
        self.assertEqual(first_outputs, second_outputs)

    def test_rejects_tampered_sidecar_before_replacing_existing_outputs(self) -> None:
        self.resource_dir.mkdir()
        old_payload = self.resource_dir / "md09_atlas_previous_tiles.bin"
        old_payload.write_bytes(b"keep")
        self.output_res.parent.mkdir()
        self.output_res.write_text("previous resource list\n", encoding="utf-8")
        (self.root / "tiles.gz").write_bytes(b"tampered")
        with self.assertRaisesRegex(ValueError, "stored SHA-256 mismatch"):
            EMITTER.emit(
                self.manifest_path, self.resource_dir, self.output_res, self.output_manifest,
                self.runtime_header,
            )
        self.assertEqual(old_payload.read_bytes(), b"keep")
        self.assertEqual(self.output_res.read_text(encoding="utf-8"), "previous resource list\n")

    def test_rejects_reference_count_mismatch(self) -> None:
        self.manifest["atlases"][0]["input_tile_count"] = 3
        self.write_manifest()
        with self.assertRaisesRegex(ValueError, "payload is 8 bytes, expected 12"):
            EMITTER.emit(
                self.manifest_path, self.resource_dir, self.output_res, self.output_manifest,
                self.runtime_header,
            )

    def test_rejects_duplicate_animation_ids_before_replacing_outputs(self) -> None:
        self.resource_dir.mkdir()
        old_payload = self.resource_dir / "md09_atlas_previous_tiles.bin"
        old_payload.write_bytes(b"keep")
        self.output_res.parent.mkdir()
        self.output_res.write_text("previous resource list\n", encoding="utf-8")
        self.manifest["compiled"]["animations"].append(
            dict(self.manifest["compiled"]["animations"][0])
        )
        self.write_manifest()
        with self.assertRaisesRegex(ValueError, "duplicate animation id 7"):
            EMITTER.emit(
                self.manifest_path, self.resource_dir, self.output_res, self.output_manifest,
                self.runtime_header,
            )
        self.assertEqual(old_payload.read_bytes(), b"keep")
        self.assertEqual(self.output_res.read_text(encoding="utf-8"), "previous resource list\n")


if __name__ == "__main__":
    unittest.main()
