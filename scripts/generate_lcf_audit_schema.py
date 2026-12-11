#!/usr/bin/env python3
"""Emit the structural LCF field registry for a liblcf source checkout."""

from __future__ import annotations

import argparse
import csv
import pathlib
import re
import sys
from collections import defaultdict


ROOT_TYPES = ("Database", "MapInfo", "Start", "Map")
RAW_STRUCT_TYPES = {
    "DBString",
    "Equipment",
    "EventCommand",
    "MoveCommand",
    "Parameters",
    "Rect",
    "TreeMap",
}
ARRAY_TYPE = re.compile(r"Array<([^>]+)>")


def emit(source: pathlib.Path) -> str:
    csv_dir = source / "generator" / "csv"
    with (csv_dir / "fields.csv").open(encoding="utf-8", newline="") as handle:
        fields = list(csv.DictReader(handle))
    with (csv_dir / "structs.csv").open(encoding="utf-8", newline="") as handle:
        structs = list(csv.DictReader(handle))

    known_structs = {
        row["Structure"]
        for row in structs
        if row["Type"] in {"ldb", "lmt", "lmu"}
    }
    fields_by_structure: dict[str, list[dict[str, str]]] = defaultdict(list)
    for row in fields:
        if row["Size Field?"] in {"t", "f"} and row["Index"]:
            fields_by_structure[row["Structure"]].append(row)

    reachable: set[str] = set()
    pending = list(ROOT_TYPES)
    while pending:
        structure = pending.pop()
        if structure in reachable:
            continue
        if structure not in known_structs or structure in RAW_STRUCT_TYPES:
            continue
        reachable.add(structure)
        for row in fields_by_structure[structure]:
            if row["Size Field?"] != "f":
                continue
            field_type = row["Type"]
            array = ARRAY_TYPE.fullmatch(field_type)
            child = array.group(1).split(":", 1)[0] if array else field_type
            if child in known_structs and child not in RAW_STRUCT_TYPES:
                pending.append(child)

    lines = [
        "# liblcf 0.8.1 structural field registry",
        "# Source: EasyRPG/liblcf commit 92c4450a1bc1acb58bd02bbb99b57e5036919cdf",
        "# Generated from generator/csv/fields.csv and structs.csv.",
        "# Columns: structure<TAB>field-id-hex<TAB>name<TAB>shape<TAB>child-structure-or-empty",
    ]
    emitted: set[tuple[str, int]] = set()
    for structure in sorted(reachable):
        for row in sorted(
            fields_by_structure[structure],
            key=lambda item: int(item["Index"], 16),
        ):
            field_type = row["Type"]
            array = ARRAY_TYPE.fullmatch(field_type)
            child = array.group(1).split(":", 1)[0] if array else field_type
            if row["Size Field?"] == "t":
                shape = "opaque"
                child_name = ""
                suffix = "_count" if field_type.startswith("Count<") else "_size"
            elif child in reachable:
                shape = "array_object" if array else "object"
                child_name = child
                suffix = ""
            else:
                shape = "opaque"
                child_name = ""
                suffix = ""
            field_id = int(row["Index"], 16)
            key = structure, field_id
            if key in emitted:
                raise ValueError(f"duplicate field ID {field_id:#x} in {structure}")
            emitted.add(key)
            field_name = f"{row['Field']}{suffix}"
            line = f"{structure}\t{field_id:#x}\t{field_name}\t{shape}"
            if child_name:
                line += f"\t{child_name}"
            lines.append(line)
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("liblcf_source", type=pathlib.Path, help="liblcf 0.8.1 source checkout")
    args = parser.parse_args()
    print(emit(args.liblcf_source), end="")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, KeyError, ValueError) as error:
        print(f"schema generation failed: {error}", file=sys.stderr)
        raise SystemExit(1)
