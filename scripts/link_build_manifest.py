#!/usr/bin/env python3
"""Link md06_compile and md07_compile outputs into one unified, deterministic build manifest."""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import sys


SCHEMA = "sgd.md_unified_build_manifest.v1"
RUNTIME_ABI_VERSION = 1


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--experiment-dir", type=pathlib.Path, required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    args = parser.parse_args()

    exp = args.experiment_dir.resolve()
    md06_report_path = exp / "build/md06_budget_report.json"
    md07_report_path = exp / "build/md07_budget_report.json"
    md06_header_path = exp / "build/md06_assets.h"
    md07_header_path = exp / "build/md07_inventory.h"
    res_manifest_path = exp / "res/resources.res"

    for required in (
        md06_report_path,
        md07_report_path,
        md06_header_path,
        md07_header_path,
        res_manifest_path,
    ):
        if not required.is_file():
            print(f"missing required build artifact: {required}", file=sys.stderr)
            return 2

    md06_report = json.loads(md06_report_path.read_text(encoding="utf-8"))
    md07_report = json.loads(md07_report_path.read_text(encoding="utf-8"))
    map_budget = md06_report.get("map_storage_budget", {})
    explore_budget = md06_report.get("explore_budget", {})
    battle_budget = md06_report.get("battle_budget", {})
    hardware_budget = {
        "map_storage_vram_bytes": map_budget.get("total_vram_bytes", 0),
        "explore_vram_bytes": explore_budget.get("total_vram_bytes", 0),
        "battle_vram_bytes": battle_budget.get("total_vram_bytes", 0),
        "explore_dma_bytes_per_frame": explore_budget.get("per_frame_dma_bytes", 0),
        "battle_dma_bytes_per_frame": battle_budget.get("per_frame_dma_bytes", 0),
        "max_vram_bytes": map_budget.get("vram_budget_bytes", 65536),
        "max_dma_bytes_per_frame": map_budget.get("vblank_dma_budget_bytes", 7680),
        "cram_banks_used": 4,
        "fits_all": bool(
            map_budget.get("vram_fits", False)
            and explore_budget.get("vram_fits", False)
            and battle_budget.get("vram_fits", False)
            and explore_budget.get("dma_fits", False)
            and battle_budget.get("dma_fits", False)
        ),
    }

    audio_artifacts = {}
    res_dir = exp / "res"
    for p in sorted(res_dir.iterdir()):
        if p.is_file() and p.suffix in {".res", ".vgm", ".wav"}:
            audio_artifacts[f"res/{p.name}"] = sha256_file(p)

    unified = {
        "schema": SCHEMA,
        "runtime_abi_version": RUNTIME_ABI_VERSION,
        "backend_id": "megadrive-sgdk",
        "backend_version": "1.0",
        "ir_version": "1.5",
        "project_id": md06_report.get("project_id", ""),
        "project_revision": md06_report.get("project_revision", ""),
        "selected_map_id": md06_report.get("selected_map_id", 0),
        "selected_map_name": md06_report.get("selected_map_name", ""),
        "producers": {
            "md06_compile": {
                "header": "build/md06_assets.h",
                "header_sha256": sha256_file(md06_header_path),
                "report": "build/md06_budget_report.json",
                "report_sha256": sha256_file(md06_report_path),
                "hardware_budget": hardware_budget,
            },
            "md07_compile": {
                "header": "build/md07_inventory.h",
                "header_sha256": sha256_file(md07_header_path),
                "report": "build/md07_budget_report.json",
                "report_sha256": sha256_file(md07_report_path),
                "audio_and_sram_fit": md07_report.get("audio_and_sram_fit", False),
                "sram": md07_report.get("sram", {}),
                "audio_assets_sha256": audio_artifacts,
            },
        },
        "sram_abi": {
            "magic": "SGD7",
            "version": 1,
            "slot_count": md07_report.get("sram", {}).get("slot_count", 2),
            "slot_payload_bytes": md07_report.get("sram", {}).get("slot_payload_bytes", 96),
            "odd_byte_stride": md07_report.get("sram", {}).get("odd_byte_stride", 2),
        },
    }

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(unified, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
