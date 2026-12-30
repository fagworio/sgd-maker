#!/usr/bin/env python3
"""Checks MD09 timing SE resource staging with disposable WAV inputs."""

from __future__ import annotations

import json
import pathlib
import struct
import tempfile
import unittest
import wave

import emit_md09_sfx_resources as emitter


class EmitMd09SfxResourcesTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory(prefix="md09-sfx-")
        self.root = pathlib.Path(self.temp.name)
        self.project = self.root / "project"
        self.rtp = self.root / "rtp"
        (self.project / "Sound").mkdir(parents=True)
        (self.rtp / "Sound").mkdir(parents=True)
        self.manifest = self.root / "manifest.json"
        self.resources = self.root / "res" / "resources.res"
        self.resources.parent.mkdir()
        self.resources.write_text("WAV existing \"existing.wav\" XGM2 13300\n", encoding="utf-8")
        self.out = self.root / "build" / "md09_sfx"
        self.header = self.root / "build" / "md09_sfx_map.h"
        self.write_wav(self.rtp / "Sound" / "Hit.wav", 22050, [1000, -1000])
        self.write_manifest([{"frame": 1, "se_name": "Hit", "se_volume": 50,
                              "se_tempo": 200, "se_balance": 50}])

    def tearDown(self) -> None:
        self.temp.cleanup()

    def write_wav(self, path: pathlib.Path, rate: int, samples: list[int]) -> None:
        with wave.open(str(path), "wb") as output:
            output.setnchannels(1)
            output.setsampwidth(2)
            output.setframerate(rate)
            output.writeframes(b"".join(struct.pack("<h", sample) for sample in samples))

    def write_manifest(self, timings: list[dict]) -> None:
        self.manifest.write_text(json.dumps({
            "schema_version": "sgd.md09_compiled_animation_manifest.v2",
            "project_id": "qa", "project_revision": "r1",
            "compiled": {"animations": [{"timings": timings}]},
        }), encoding="utf-8")

    def test_emits_transformed_sample_and_is_idempotent(self) -> None:
        result = emitter.emit(self.manifest, self.project, self.rtp, self.resources,
                              self.out, self.header)
        self.assertEqual(result["se_variant_count"], 1)
        with wave.open(str(self.out / "md09_se_000.wav"), "rb") as sample:
            self.assertEqual(sample.getframerate(), 44100)
            self.assertEqual(sample.readframes(2), struct.pack("<hh", 500, -500))
        first_res = self.resources.read_text(encoding="utf-8")
        emitter.emit(self.manifest, self.project, self.rtp, self.resources, self.out, self.header)
        second_res = self.resources.read_text(encoding="utf-8")
        self.assertEqual(first_res, second_res)
        self.assertEqual(second_res.count("WAV md09_se_"), 1)

    def test_rejects_non_center_balance_without_mutating_resources(self) -> None:
        self.write_manifest([{"frame": 0, "se_name": "Hit", "se_volume": 100,
                              "se_tempo": 100, "se_balance": 51}])
        original = self.resources.read_bytes()
        with self.assertRaisesRegex(ValueError, "no per-sample pan"):
            emitter.emit(self.manifest, self.project, self.rtp, self.resources,
                         self.out, self.header)
        self.assertEqual(self.resources.read_bytes(), original)

    def test_rejects_missing_sound(self) -> None:
        self.write_manifest([{"frame": 0, "se_name": "Missing", "se_volume": 100,
                              "se_tempo": 100, "se_balance": 50}])
        with self.assertRaisesRegex(ValueError, "was not found"):
            emitter.emit(self.manifest, self.project, self.rtp, self.resources,
                         self.out, self.header)


if __name__ == "__main__":
    unittest.main()
