#!/usr/bin/env python3
"""Prove how liblcf handles structurally valid, unknown LCF chunks."""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET


def varint(value: int) -> bytes:
    encoded = [value & 0x7F]
    value >>= 7
    while value:
        encoded.insert(0, (value & 0x7F) | 0x80)
        value >>= 7
    return bytes(encoded)


def chunk(field_id: int, payload: bytes) -> bytes:
    return varint(field_id) + varint(len(payload)) + payload


def make_fixture() -> bytes:
    # Database.actors (0x0b) -> Actor object with unknown 0x7e,
    # followed by an unknown Database field (0x7d).
    actor = chunk(0x7E, b"sgd-fixture-actor-extension") + b"\x00"
    actors = varint(1) + varint(1) + actor
    database = chunk(0x0B, actors) + chunk(0x7D, b"sgd-fixture-root-extension")
    return varint(len(b"LcfDataBase")) + b"LcfDataBase" + database + b"\x00"


def canonical_xml(path: pathlib.Path) -> tuple:
    def node(element: ET.Element) -> tuple:
        return (
            element.tag,
            tuple(sorted(element.attrib.items())),
            (element.text or "").strip(),
            tuple(node(child) for child in element),
        )

    return node(ET.parse(path).getroot())


def run(command: list[str], cwd: pathlib.Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        command,
        cwd=cwd,
        capture_output=True,
        text=True,
        check=False,
        env=os.environ.copy(),
    )


def audit(executable: pathlib.Path, source: pathlib.Path, cwd: pathlib.Path) -> dict:
    result = run([str(executable), "audit-lcf", str(source), "--json"], cwd)
    if result.returncode:
        raise RuntimeError(f"audit-lcf failed: {result.stderr or result.stdout}")
    report = json.loads(result.stdout)
    if report["status"] != "ok":
        raise RuntimeError(f"audit-lcf rejected fixture: {report['diagnostics']}")
    return report


def convert(executable: pathlib.Path, source: pathlib.Path, cwd: pathlib.Path) -> None:
    result = run(
        [str(executable), "--2k3", "--encoding", "UTF-8", str(source)], cwd
    )
    if result.returncode:
        raise RuntimeError(f"lcf2xml failed: {result.stderr or result.stdout}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--lcf2xml",
        type=pathlib.Path,
        default=os.environ.get("LCF2XML") or shutil.which("lcf2xml"),
        required=os.environ.get("LCF2XML") is None and shutil.which("lcf2xml") is None,
        help="path to the liblcf lcf2xml executable",
    )
    parser.add_argument(
        "--sgd-maker",
        type=pathlib.Path,
        default=pathlib.Path("target/debug/sgd-maker"),
        help="path to a built SGD Maker CLI",
    )
    args = parser.parse_args()
    converter = args.lcf2xml.resolve()
    cli = args.sgd_maker.resolve()
    if not converter.is_file() or not cli.is_file():
        parser.error("both --lcf2xml and --sgd-maker must point to executable files")

    with tempfile.TemporaryDirectory(prefix="sgd-unknown-roundtrip-") as directory:
        work = pathlib.Path(directory)
        original = work / "unknown-fixture.ldb"
        xml_before = work / "unknown-fixture.edb"
        roundtrip_xml = work / "roundtrip.edb"
        roundtrip_binary = work / "roundtrip.ldb"
        original.write_bytes(make_fixture())

        before = audit(cli, original, work)
        before_unknown = [record for record in before["chunks"] if not record["recognized"]]
        if len(before_unknown) != 2:
            raise RuntimeError(f"expected two unknown fixture chunks, found {len(before_unknown)}")

        convert(converter, original, work)
        if not xml_before.is_file():
            raise RuntimeError("lcf2xml did not write the expected temporary XML")
        shutil.copyfile(xml_before, roundtrip_xml)
        convert(converter, roundtrip_xml, work)
        if not roundtrip_binary.is_file():
            raise RuntimeError("lcf2xml did not write the expected temporary LCF")

        after = audit(cli, roundtrip_binary, work)
        after_unknown = [record for record in after["chunks"] if not record["recognized"]]
        convert(converter, roundtrip_binary, work)
        xml_after = work / "roundtrip.edb"
        same_xml = canonical_xml(xml_before) == canonical_xml(xml_after)
        if len(after_unknown) != 0 or not same_xml:
            raise RuntimeError(
                f"unexpected result: unknown_chunks_after={len(after_unknown)}, "
                f"canonical_xml_equal={same_xml}"
            )

        print(
            json.dumps(
                {
                    "status": "pass",
                    "fixture": "programmatic; technical, not RPG Maker editor-homologated",
                    "binary_bytes_before": before["file_bytes"],
                    "binary_bytes_after": after["file_bytes"],
                    "unknown_chunks_before": [
                        {
                            "logical_path": record["logical_path"],
                            "id": record["id"],
                            "size": record["size"],
                            "sha256": record["payload_sha256"],
                        }
                        for record in before_unknown
                    ],
                    "unknown_chunks_after": len(after_unknown),
                    "canonical_xml_equal": same_xml,
                    "source_files_touched": False,
                },
                ensure_ascii=False,
                indent=2,
            )
        )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, json.JSONDecodeError) as error:
        print(f"unknown-chunk verification failed: {error}", file=sys.stderr)
        raise SystemExit(1)
