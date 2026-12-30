#!/usr/bin/env python3
"""Stage timing SE samples and emit deterministic XGM2 resource mappings."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import pathlib
import re
import wave


GENERATED_PREFIX = "WAV md09_se_"


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _safe_name(name: str) -> str:
    if not name or name in {".", ".."} or pathlib.PurePath(name).name != name:
        raise ValueError(f"invalid RM2K3 sound effect name {name!r}")
    if not name.isascii() or not re.fullmatch(r"[A-Za-z0-9 _().-]+", name):
        raise ValueError(f"unsupported characters in RM2K3 sound effect name {name!r}")
    return name


def _read_wav(path: pathlib.Path) -> tuple[wave._wave_params, bytes]:
    try:
        with wave.open(str(path), "rb") as source:
            params = source.getparams()
            raw = source.readframes(params.nframes)
    except (OSError, wave.Error) as exc:
        raise ValueError(f"cannot read RM2K3 sound effect {path}: {exc}") from exc
    if params.comptype != "NONE" or params.nchannels != 1 or params.sampwidth not in (1, 2):
        raise ValueError(
            f"unsupported WAV format for {path}: require uncompressed mono 8-bit or 16-bit PCM"
        )
    if params.framerate <= 0 or not raw or len(raw) != params.nframes * params.sampwidth:
        raise ValueError(f"invalid WAV sample data for {path}")
    return params, raw


def _scale_pcm(raw: bytes, sample_width: int, volume: int) -> bytes:
    if not 0 <= volume <= 100:
        raise ValueError(f"SE volume {volume} is outside 0..100")
    if sample_width == 1:
        out = bytearray(len(raw))
        for i, value in enumerate(raw):
            centered = value - 128
            scaled = (abs(centered) * volume + 50) // 100
            if centered < 0:
                scaled = -scaled
            out[i] = max(-128, min(127, scaled)) + 128
        return bytes(out)
    if sample_width == 2:
        if len(raw) % 2:
            raise ValueError("16-bit PCM byte count is not aligned")
        out = bytearray(len(raw))
        for i in range(0, len(raw), 2):
            value = int.from_bytes(raw[i : i + 2], "little", signed=True)
            scaled = (abs(value) * volume + 50) // 100
            if value < 0:
                scaled = -scaled
            out[i : i + 2] = max(-32768, min(32767, scaled)).to_bytes(2, "little", signed=True)
        return bytes(out)
    raise ValueError(f"unsupported PCM sample width {sample_width}")


def _transform_wav(path: pathlib.Path, volume: int, tempo: int) -> bytes:
    if not 1 <= tempo <= 400:
        raise ValueError(f"SE tempo {tempo} is outside 1..400")
    params, raw = _read_wav(path)
    target_rate = (params.framerate * tempo + 50) // 100
    if not 1000 <= target_rate <= 96000:
        raise ValueError(f"SE tempo produces unsupported sample rate {target_rate} Hz for {path}")
    transformed = _scale_pcm(raw, params.sampwidth, volume)
    output = io.BytesIO()
    with wave.open(output, "wb") as destination:
        destination.setnchannels(1)
        destination.setsampwidth(params.sampwidth)
        destination.setframerate(target_rate)
        destination.writeframes(transformed)
    return output.getvalue()


def _sound_index(root: pathlib.Path) -> dict[str, pathlib.Path]:
    folder = root / "Sound"
    if not folder.is_dir():
        return {}
    found: dict[str, pathlib.Path] = {}
    for path in folder.iterdir():
        if path.suffix.lower() != ".wav" or not path.is_file():
            continue
        key = path.stem.casefold()
        if key in found:
            raise ValueError(f"ambiguous case-insensitive sound names in {folder}: {path.stem}")
        found[key] = path.resolve()
    return found


def _resolve_sound(name: str, indexes: list[dict[str, pathlib.Path]]) -> pathlib.Path:
    key = _safe_name(name).casefold()
    for index in indexes:
        path = index.get(key)
        if path is not None:
            return path
    raise ValueError(f"required animation sound {name!r} was not found in project Sound or RTP Sound")


def _c_string(value: str) -> str:
    return json.dumps(value, ensure_ascii=True)


def emit(manifest_path: pathlib.Path, project_dir: pathlib.Path, rtp_dir: pathlib.Path,
         resources_res: pathlib.Path, output_dir: pathlib.Path, map_header: pathlib.Path) -> dict:
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest.get("schema_version") != "sgd.md09_compiled_animation_manifest.v2":
        raise ValueError("unsupported MD09 animation manifest schema")
    animations = manifest.get("compiled", {}).get("animations")
    if not isinstance(animations, list):
        raise ValueError("MD09 manifest has no compiled animation list")

    variants: set[tuple[str, int, int, int]] = set()
    for animation in animations:
        for timing in animation.get("timings", []):
            name = timing.get("se_name")
            if name is None or name == "(OFF)":
                continue
            name = _safe_name(name)
            volume = timing.get("se_volume")
            tempo = timing.get("se_tempo")
            balance = timing.get("se_balance")
            if not all(isinstance(value, int) and not isinstance(value, bool)
                       for value in (volume, tempo, balance)):
                raise ValueError(f"animation sound {name!r} is missing volume, tempo, or balance")
            if balance != 50:
                raise ValueError(
                    f"animation sound {name!r} uses balance {balance}; XGM2 PCM runtime has no per-sample pan control"
                )
            variants.add((name, volume, tempo, balance))

    project_index = _sound_index(project_dir)
    rtp_index = _sound_index(rtp_dir)
    resolved = {
        variant: _resolve_sound(variant[0], [project_index, rtp_index])
        for variant in sorted(variants, key=lambda row: (row[0].casefold(), row[0], row[1:]))
    }

    output_dir.mkdir(parents=True, exist_ok=True)
    if output_dir.is_symlink() or not output_dir.is_dir():
        raise ValueError(f"MD09 SFX output is not a real directory: {output_dir}")
    records = []
    for index, (variant, source) in enumerate(resolved.items()):
        name, volume, tempo, balance = variant
        transformed = _transform_wav(source, volume, tempo)
        filename = f"md09_se_{index:03d}.wav"
        (output_dir / filename).write_bytes(transformed)
        records.append({
            "name": name,
            "volume": volume,
            "tempo": tempo,
            "balance": balance,
            "symbol": f"md09_se_{index:03d}",
            "filename": filename,
            "source_sha256": sha256(source.read_bytes()),
            "transformed_sha256": sha256(transformed),
            "transformed_bytes": len(transformed),
        })

    base = resources_res.read_text(encoding="utf-8")
    lines = [line for line in base.splitlines() if not line.startswith(GENERATED_PREFIX)]
    for record in records:
        lines.append(
            f'WAV {record["symbol"]} "../build/md09_sfx/{record["filename"]}" XGM2 13300'
        )
    resources_res.write_text("\n".join(lines).rstrip() + "\n", encoding="utf-8")

    header = [
        "/* Generated by scripts/emit_md09_sfx_resources.py; do not edit. */",
        "#ifndef MD09_SFX_MAP_H",
        "#define MD09_SFX_MAP_H",
        '#include "../res/resources.h"',
        "typedef struct { const char *name; s16 volume; s16 tempo; s16 balance; const u8 *sample; u32 bytes; } Md09SfxSpec;",
        f"#define MD09_SFX_COUNT {len(records)}u",
        "static const Md09SfxSpec md09_sfx_specs[MD09_SFX_COUNT ? MD09_SFX_COUNT : 1u] = {",
    ]
    for record in records:
        header.append(
            f'    {{{_c_string(record["name"])}, {record["volume"]}, {record["tempo"]}, '
            f'{record["balance"]}, {record["symbol"]}, sizeof({record["symbol"]})}},'
        )
    header.extend(["};", "#endif"])
    map_header.parent.mkdir(parents=True, exist_ok=True)
    map_header.write_text("\n".join(header) + "\n", encoding="utf-8")
    return {
        "project_id": manifest.get("project_id"),
        "project_revision": manifest.get("project_revision"),
        "se_variant_count": len(records),
        "active_timing_rows": sum(
            1 for animation in animations for timing in animation.get("timings", [])
            if timing.get("se_name") not in (None, "(OFF)")
        ),
        "transformed_wav_bytes": sum(record["transformed_bytes"] for record in records),
        "entries": records,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=pathlib.Path)
    parser.add_argument("project_dir", type=pathlib.Path)
    parser.add_argument("rtp_dir", type=pathlib.Path)
    parser.add_argument("resources_res", type=pathlib.Path)
    parser.add_argument("output_dir", type=pathlib.Path)
    parser.add_argument("map_header", type=pathlib.Path)
    args = parser.parse_args()
    report = emit(args.manifest, args.project_dir, args.rtp_dir, args.resources_res,
                  args.output_dir, args.map_header)
    print(
        f"MD09 XGM2 animation SFX: variants={report['se_variant_count']} "
        f"timing_events={report['active_timing_rows']} transformed_wav_bytes={report['transformed_wav_bytes']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
