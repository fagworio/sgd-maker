#!/usr/bin/env python3
"""Negative and positive checks for unified MD06/MD07/MD09 build linking."""

from __future__ import annotations

import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest


SCRIPT = pathlib.Path(__file__).with_name("link_build_manifest.py")


class LinkBuildManifestTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory(prefix="md09-link-manifest-")
        self.exp = pathlib.Path(self.temp.name)
        build = self.exp / "build"
        res = self.exp / "res"
        src = self.exp / "src"
        build.mkdir()
        res.mkdir()
        src.mkdir()
        (src / "runtime_state.h").write_text(
            "#define MD08_RUNTIME_ABI_VERSION 3u\n", encoding="utf-8"
        )
        (build / "md06_assets.h").write_text("/* fixture */\n", encoding="utf-8")
        (build / "md07_inventory.h").write_text("/* fixture */\n", encoding="utf-8")
        (build / "md06_budget_report.json").write_text(
            json.dumps({"project_id": "qa", "project_revision": "r1"}),
            encoding="utf-8",
        )
        (build / "md07_budget_report.json").write_text(
            json.dumps({"audio_and_sram_fit": True, "sram": {}}),
            encoding="utf-8",
        )
        (res / "resources.res").write_text("", encoding="utf-8")
        (res / "md09_generated.res").write_text("generated md09 resources\n", encoding="utf-8")
        (build / "md09_runtime_assets.h").write_text("/* runtime data */\n", encoding="utf-8")
        self.sidecar_bytes = b"test gzip sidecar"
        self.sidecar_sha = hashlib.sha256(self.sidecar_bytes).hexdigest()
        (build / "tiles.gz").write_bytes(self.sidecar_bytes)
        blob = {"file": "tiles.gz", "stored_sha256": self.sidecar_sha}
        (build / "md09_animation_manifest.json").write_text(
            json.dumps(
                {
                    "schema_version": "sgd.md09_compiled_animation_manifest.v2",
                    "project_id": "qa",
                    "project_revision": "r1",
                    "compiled": {"compiler_version": "md09.02.v2", "animations": [{}]},
                    "atlases": [{"tile_blob": blob, "refs_blob": blob}],
                    "pal02_blob": blob,
                    "memory": {"rom_bytes": 32},
                    "pal02_request_tile_count": 1,
                    "pal02_asset_count": 1,
                    "pal02_palette_count": 1,
                }
            ),
            encoding="utf-8",
        )
        md09_sgdk_dir = build / "md09_sgdk"
        md09_sgdk_dir.mkdir()
        staged_tiles = b"t" * 32
        staged_refs = b"r" * 4
        (md09_sgdk_dir / "atlas_tiles.bin").write_bytes(staged_tiles)
        (md09_sgdk_dir / "atlas_refs.bin").write_bytes(staged_refs)
        (build / "md09_sgdk_assets.json").write_text(
            json.dumps({
                "schema": "sgd.md09_sgdk_assets.v1",
                "project_id": "qa",
                "project_revision": "r1",
                "resources_file": "md09_generated.res",
                "resources_sha256": hashlib.sha256(
                    b"generated md09 resources\n"
                ).hexdigest(),
                "runtime_header": "md09_runtime_assets.h",
                "runtime_header_sha256": hashlib.sha256(b"/* runtime data */\n").hexdigest(),
                "runtime_cache_work_ram_bytes": 36,
                "runtime_rom_resource_bytes_uncompressed": 36,
                "atlases": [{
                    "tiles": {"file": "atlas_tiles.bin", "raw_sha256": hashlib.sha256(staged_tiles).hexdigest()},
                    "refs": {"file": "atlas_refs.bin", "raw_sha256": hashlib.sha256(staged_refs).hexdigest()},
                }],
            }),
            encoding="utf-8",
        )

    def tearDown(self) -> None:
        self.temp.cleanup()

    def run_linker(self) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "--experiment-dir",
                str(self.exp),
                "--out",
                str(self.exp / "build/unified.json"),
            ],
            check=False,
            capture_output=True,
            text=True,
        )

    def test_links_md09_manifest_and_verifies_sidecars(self) -> None:
        result = self.run_linker()
        self.assertEqual(result.returncode, 0, result.stderr)
        unified = json.loads((self.exp / "build/unified.json").read_text(encoding="utf-8"))
        producer = unified["producers"]["md09_compile_animations"]
        self.assertEqual(producer["animation_count"], 1)
        self.assertEqual(producer["sidecars_sha256"]["build/tiles.gz"], self.sidecar_sha)
        self.assertEqual(
            producer["sgdk_assets"]["raw_payloads_sha256"]["build/md09_sgdk/atlas_tiles.bin"],
            hashlib.sha256(b"t" * 32).hexdigest(),
        )
        self.assertEqual(producer["sgdk_assets"]["runtime_cache_work_ram_bytes"], 36)
        self.assertEqual(unified["runtime_abi_version"], 3)

    def test_rejects_missing_runtime_abi_declaration(self) -> None:
        (self.exp / "src/runtime_state.h").write_text(
            "/* no ABI declaration */\n", encoding="utf-8"
        )

        result = self.run_linker()
        self.assertEqual(result.returncode, 2)
        self.assertIn("missing or invalid MD08_RUNTIME_ABI_VERSION", result.stderr)

    def test_rejects_project_revision_mismatch(self) -> None:
        path = self.exp / "build/md09_animation_manifest.json"
        manifest = json.loads(path.read_text(encoding="utf-8"))
        manifest["project_revision"] = "stale"
        path.write_text(json.dumps(manifest), encoding="utf-8")

        result = self.run_linker()
        self.assertEqual(result.returncode, 2)
        self.assertIn("identity/revision differs", result.stderr)

    def test_rejects_changed_sidecar_bytes(self) -> None:
        (self.exp / "build/tiles.gz").write_bytes(b"tampered")

        result = self.run_linker()
        self.assertEqual(result.returncode, 2)
        self.assertIn("sidecar hash mismatch", result.stderr)

    def test_rejects_tampered_sgdk_payload(self) -> None:
        (self.exp / "build/md09_sgdk/atlas_tiles.bin").write_bytes(b"tampered")

        result = self.run_linker()
        self.assertEqual(result.returncode, 2)
        self.assertIn("MD09 SGDK atlas payload missing or changed", result.stderr)

    def test_rejects_sgdk_project_revision_mismatch(self) -> None:
        path = self.exp / "build/md09_sgdk_assets.json"
        staged = json.loads(path.read_text(encoding="utf-8"))
        staged["project_revision"] = "stale"
        path.write_text(json.dumps(staged), encoding="utf-8")

        result = self.run_linker()
        self.assertEqual(result.returncode, 2)
        self.assertIn("SGDK assets project identity/revision differs", result.stderr)

    def test_rejects_tampered_runtime_header(self) -> None:
        (self.exp / "build/md09_runtime_assets.h").write_text("/* tampered */\n", encoding="utf-8")

        result = self.run_linker()
        self.assertEqual(result.returncode, 2)
        self.assertIn("MD09 runtime header missing or changed", result.stderr)


if __name__ == "__main__":
    unittest.main()
