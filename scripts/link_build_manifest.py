#!/usr/bin/env python3
"""Link the MD06, MD07, and MD09 compiler outputs into one build manifest."""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import sys


SCHEMA = "sgd.md_unified_build_manifest.v1"


def runtime_abi_version(runtime_header: pathlib.Path) -> int:
    source = runtime_header.read_text(encoding="utf-8")
    match = re.search(
        r"^\s*#define\s+MD08_RUNTIME_ABI_VERSION\s+(\d+)u?\s*$",
        source,
        flags=re.MULTILINE,
    )
    if match is None:
        raise ValueError(f"missing or invalid MD08_RUNTIME_ABI_VERSION in {runtime_header}")
    return int(match.group(1))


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
    runtime_header_path = exp / "src/runtime_state.h"
    md09_manifest_path = exp / "build/md09_animation_manifest.json"
    md09_sgdk_manifest_path = exp / "build/md09_sgdk_assets.json"
    md09_runtime_header_path = exp / "build/md09_runtime_assets.h"
    md09_sgdk_res_path = exp / "res/md09_generated.res"
    res_manifest_path = exp / "res/resources.res"

    for required in (
        md06_report_path,
        md07_report_path,
        md06_header_path,
        md07_header_path,
        runtime_header_path,
        md09_manifest_path,
        md09_sgdk_manifest_path,
        md09_runtime_header_path,
        md09_sgdk_res_path,
        res_manifest_path,
    ):
        if not required.is_file():
            print(f"missing required build artifact: {required}", file=sys.stderr)
            return 2

    md06_report = json.loads(md06_report_path.read_text(encoding="utf-8"))
    md07_report = json.loads(md07_report_path.read_text(encoding="utf-8"))
    md09_manifest = json.loads(md09_manifest_path.read_text(encoding="utf-8"))
    md09_sgdk_manifest = json.loads(md09_sgdk_manifest_path.read_text(encoding="utf-8"))
    try:
        abi_version = runtime_abi_version(runtime_header_path)
    except (OSError, ValueError) as exc:
        print(str(exc), file=sys.stderr)
        return 2
    if md09_manifest.get("schema_version") != "sgd.md09_compiled_animation_manifest.v2":
        print("unsupported MD09 animation manifest schema", file=sys.stderr)
        return 2
    if (
        md09_manifest.get("project_id") != md06_report.get("project_id")
        or md09_manifest.get("project_revision") != md06_report.get("project_revision")
    ):
        print("MD09 animation manifest project identity/revision differs from MD06", file=sys.stderr)
        return 2

    if md09_sgdk_manifest.get("schema") != "sgd.md09_sgdk_assets.v1":
        print("unsupported MD09 SGDK asset manifest schema", file=sys.stderr)
        return 2
    if (
        md09_sgdk_manifest.get("project_id") != md06_report.get("project_id")
        or md09_sgdk_manifest.get("project_revision") != md06_report.get("project_revision")
    ):
        print("MD09 SGDK assets project identity/revision differs from MD06", file=sys.stderr)
        return 2
    if md09_sgdk_manifest.get("resources_file") != md09_sgdk_res_path.name:
        print("MD09 SGDK asset manifest references an unexpected resource file", file=sys.stderr)
        return 2
    if sha256_file(md09_sgdk_res_path) != md09_sgdk_manifest.get("resources_sha256"):
        print("MD09 SGDK resource list hash mismatch", file=sys.stderr)
        return 2
    if (
        md09_sgdk_manifest.get("runtime_header") != md09_runtime_header_path.name
        or sha256_file(md09_runtime_header_path) != md09_sgdk_manifest.get("runtime_header_sha256")
    ):
        print("MD09 runtime header missing or changed", file=sys.stderr)
        return 2
    md09_sgdk_payload_hashes = {}
    for atlas in md09_sgdk_manifest.get("atlases", []):
        if not isinstance(atlas, dict):
            print("MD09 SGDK asset manifest contains an invalid atlas", file=sys.stderr)
            return 2
        for kind in ("tiles", "refs"):
            payload = atlas.get(kind)
            if not isinstance(payload, dict):
                print(f"MD09 SGDK atlas is missing {kind}", file=sys.stderr)
                return 2
            name = payload.get("file")
            if not isinstance(name, str) or pathlib.Path(name).name != name:
                print("MD09 SGDK atlas has an invalid payload filename", file=sys.stderr)
                return 2
            path = exp / "build/md09_sgdk" / name
            if not path.is_file() or sha256_file(path) != payload.get("raw_sha256"):
                print(f"MD09 SGDK atlas payload missing or changed: {path}", file=sys.stderr)
                return 2
            md09_sgdk_payload_hashes[f"build/md09_sgdk/{name}"] = payload["raw_sha256"]
    if len(md09_sgdk_manifest.get("atlases", [])) != len(md09_manifest.get("atlases", [])):
        print("MD09 SGDK atlas count differs from MD09 compiler manifest", file=sys.stderr)
        return 2

    md09_sidecars = []
    for atlas in md09_manifest.get("atlases", []):
        for field in ("tile_blob", "refs_blob"):
            blob = atlas.get(field)
            if not isinstance(blob, dict):
                print(f"MD09 atlas is missing {field}", file=sys.stderr)
                return 2
            md09_sidecars.append(blob)
    pal02_blob = md09_manifest.get("pal02_blob")
    if not isinstance(pal02_blob, dict):
        print("MD09 animation manifest is missing PAL.02 sidecar", file=sys.stderr)
        return 2
    md09_sidecars.append(pal02_blob)
    md09_sidecar_hashes = {}
    for blob in md09_sidecars:
        name = blob.get("file")
        if not isinstance(name, str) or pathlib.Path(name).name != name:
            print("MD09 sidecar has an invalid file name", file=sys.stderr)
            return 2
        path = exp / "build" / name
        if not path.is_file():
            print(f"missing MD09 sidecar: {path}", file=sys.stderr)
            return 2
        actual_sha = sha256_file(path)
        if actual_sha != blob.get("stored_sha256"):
            print(f"MD09 sidecar hash mismatch: {path}", file=sys.stderr)
            return 2
        md09_sidecar_hashes[f"build/{name}"] = actual_sha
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
        "runtime_abi_version": abi_version,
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
            "md09_compile_animations": {
                "manifest": "build/md09_animation_manifest.json",
                "manifest_sha256": sha256_file(md09_manifest_path),
                "schema_version": md09_manifest["schema_version"],
                "compiler_version": md09_manifest.get("compiled", {}).get("compiler_version", ""),
                "animation_count": len(md09_manifest.get("compiled", {}).get("animations", [])),
                "atlas_count": len(md09_manifest.get("atlases", [])),
                "memory": md09_manifest.get("memory", {}),
                "pal02": {
                    "request_tile_count": md09_manifest.get("pal02_request_tile_count", 0),
                    "asset_count": md09_manifest.get("pal02_asset_count", 0),
                    "palette_count": md09_manifest.get("pal02_palette_count", 0),
                },
                "sidecars_sha256": md09_sidecar_hashes,
                "sgdk_assets": {
                    "manifest": "build/md09_sgdk_assets.json",
                    "manifest_sha256": sha256_file(md09_sgdk_manifest_path),
                    "resources": "res/md09_generated.res",
                    "resources_sha256": sha256_file(md09_sgdk_res_path),
                    "runtime_header": "build/md09_runtime_assets.h",
                    "runtime_header_sha256": sha256_file(md09_runtime_header_path),
                    "runtime_cache_work_ram_bytes": md09_sgdk_manifest.get(
                        "runtime_cache_work_ram_bytes", 0
                    ),
                    "runtime_rom_resource_bytes_uncompressed": md09_sgdk_manifest.get(
                        "runtime_rom_resource_bytes_uncompressed", 0
                    ),
                    "raw_payloads_sha256": md09_sgdk_payload_hashes,
                },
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
