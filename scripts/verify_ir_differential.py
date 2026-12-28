#!/usr/bin/env python3
"""Differential validation: RM2K3 original -> project-core -> IR JSON v1.5 vs liblcf/lcf2xml."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any


def sha256_tree(project_dir: Path) -> dict[str, str]:
    hashes: dict[str, str] = {}
    for entry in sorted(project_dir.iterdir()):
        if entry.is_file() and entry.suffix.lower() in {".ldb", ".lmt", ".lmu"}:
            hashes[entry.name] = hashlib.sha256(entry.read_bytes()).hexdigest()
    return hashes


def find_lcf2xml() -> str:
    found = shutil.which("lcf2xml")
    if found:
        return found
    candidate = Path.home() / ".local/bin/lcf2xml"
    if candidate.is_file():
        return str(candidate)
    raise RuntimeError("lcf2xml not found in PATH or ~/.local/bin/lcf2xml")


def run_lcf2xml(lcf2xml_bin: str, src_file: Path, work_dir: Path) -> ET.Element:
    local_copy = work_dir / src_file.name
    shutil.copy2(src_file, local_copy)
    ext_map = {".ldb": ".edb", ".lmt": ".emt", ".lmu": ".emu"}
    out_xml = work_dir / f"{src_file.stem}{ext_map[src_file.suffix.lower()]}"
    env = os.environ.copy()
    local_lib = str(Path.home() / ".local/lib")
    env["LD_LIBRARY_PATH"] = f"{local_lib}:{env.get('LD_LIBRARY_PATH', '')}".rstrip(":")
    proc = subprocess.run(
        [lcf2xml_bin, str(local_copy)],
        cwd=str(work_dir),
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    if proc.returncode != 0 or not out_xml.is_file():
        raise RuntimeError(f"lcf2xml failed for {src_file}: {proc.stderr.strip()}")
    return ET.parse(out_xml).getroot()


def run_ir_dump(repo_root: Path, project_dir: Path) -> dict[str, Any]:
    env = os.environ.copy()
    env.setdefault("TMPDIR", "/dev/shm")
    local_lib = str(Path.home() / ".local/lib")
    env["LD_LIBRARY_PATH"] = f"{local_lib}:{env.get('LD_LIBRARY_PATH', '')}".rstrip(":")
    proc = subprocess.run(
        [
            "cargo",
            "run",
            "--quiet",
            "--manifest-path",
            str(repo_root / "integrations/md-ir/Cargo.toml"),
            "--bin",
            "md01_dump_ir",
            "--",
            "--project-dir",
            str(project_dir),
        ],
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"md01_dump_ir failed for {project_dir}: {proc.stderr.strip()}")
    return json.loads(proc.stdout)


def xml_text(parent: ET.Element | None, tag: str, default: str = "") -> str:
    if parent is None:
        return default
    child = parent.find(tag)
    if child is None or child.text is None:
        return default
    return child.text


def xml_int(parent: ET.Element | None, tag: str, default: int = 0) -> int:
    raw = xml_text(parent, tag, "").strip()
    if not raw:
        return default
    return int(raw)


def xml_bool(parent: ET.Element | None, tag: str, default: bool = False) -> bool:
    raw = xml_text(parent, tag, "").strip().lower()
    if not raw:
        return default
    return raw in {"t", "true", "1"}


def xml_int_list(parent: ET.Element | None, tag: str) -> list[int]:
    raw = xml_text(parent, tag, "").strip()
    if not raw:
        return []
    return [int(tok) for tok in raw.split()]


def compare_value(
    stats: dict[str, Any], path: str, ir_val: Any, ref_val: Any
) -> None:
    stats["values_compared"] += 1
    if ir_val != ref_val:
        stats["divergences"].append(
            {"path": path, "ir": ir_val, "lcf2xml": ref_val}
        )


def validate_fixture(
    repo_root: Path, lcf2xml_bin: str, project_dir: Path, label: str
) -> dict[str, Any]:
    before_hashes = sha256_tree(project_dir)
    bundle = run_ir_dump(repo_root, project_dir)
    doc = bundle["document"]

    stats: dict[str, Any] = {
        "fixture": label,
        "project_dir": str(project_dir),
        "ir_version": doc["ir_version"],
        "values_compared": 0,
        "divergences": [],
        "unknown_chunks_count": len(doc.get("unknown_chunks", [])),
        "diagnostics_count": len(bundle.get("compatibility_diagnostics", [])),
        "non_comparable_fields": [
            "ir_event_commands_lowered (IR merges ShowMessage_2 20110 lines and normalizes ShowChoices)",
            "encoding_non_utf8 (lcf2xml decodes via codepage while project-core uses lossy UTF-8 where applicable)",
        ],
    }

    with tempfile.TemporaryDirectory(prefix="sgd_ir_diff_", dir="/dev/shm") as tmp:
        work = Path(tmp)
        ldb_root = run_lcf2xml(lcf2xml_bin, project_dir / "RPG_RT.ldb", work)
        db = ldb_root.find("Database") if ldb_root.tag != "Database" else ldb_root

        # 1. ChipSets
        xml_chipsets = {
            int(el.attrib["id"]): el for el in db.findall("./chipsets/Chipset")
        }
        ir_chipsets = {int(c["id"]): c for c in doc.get("chipsets", [])}
        compare_value(stats, "ldb.chipsets.count", len(ir_chipsets), len(xml_chipsets))
        for cid, xel in sorted(xml_chipsets.items()):
            if cid not in ir_chipsets:
                compare_value(stats, f"ldb.chipsets[{cid}]", None, "present")
                continue
            ic = ir_chipsets[cid]
            compare_value(stats, f"ldb.chipsets[{cid}].name", ic["name"], xml_text(xel, "name"))
            compare_value(
                stats,
                f"ldb.chipsets[{cid}].chipset_name",
                ic["chipset_name"],
                xml_text(xel, "chipset_name"),
            )
            compare_value(
                stats,
                f"ldb.chipsets[{cid}].lower_masks",
                ic["lower_masks"],
                xml_int_list(xel, "passable_data_lower"),
            )
            compare_value(
                stats,
                f"ldb.chipsets[{cid}].upper_masks",
                ic["upper_masks"],
                xml_int_list(xel, "passable_data_upper"),
            )

        # 2. Terrains
        xml_terrains = {
            int(el.attrib["id"]): el for el in db.findall("./terrains/Terrain")
        }
        ir_terrains = {int(t["id"]): t for t in doc.get("terrains", [])}
        compare_value(stats, "ldb.terrains.count", len(ir_terrains), len(xml_terrains))
        for tid, xel in sorted(xml_terrains.items()):
            if tid not in ir_terrains:
                compare_value(stats, f"ldb.terrains[{tid}]", None, "present")
                continue
            it = ir_terrains[tid]
            compare_value(stats, f"ldb.terrains[{tid}].name", it["name"], xml_text(xel, "name"))
            compare_value(stats, f"ldb.terrains[{tid}].damage", it["damage"], xml_int(xel, "damage"))
            compare_value(
                stats,
                f"ldb.terrains[{tid}].encounter_rate",
                it["encounter_rate"],
                xml_int(xel, "encounter_rate", 100),
            )
            compare_value(
                stats,
                f"ldb.terrains[{tid}].background_name",
                it["background_name"],
                xml_text(xel, "background_name"),
            )
            compare_value(
                stats,
                f"ldb.terrains[{tid}].boat_pass",
                it["boat_pass"],
                xml_bool(xel, "boat_pass", False),
            )
            compare_value(
                stats,
                f"ldb.terrains[{tid}].ship_pass",
                it["ship_pass"],
                xml_bool(xel, "ship_pass", False),
            )
            compare_value(
                stats,
                f"ldb.terrains[{tid}].airship_pass",
                it["airship_pass"],
                xml_bool(xel, "airship_pass", True),
            )
            compare_value(
                stats,
                f"ldb.terrains[{tid}].airship_land",
                it["airship_land"],
                xml_bool(xel, "airship_land", True),
            )
            compare_value(
                stats,
                f"ldb.terrains[{tid}].bush_depth",
                it["bush_depth"],
                xml_int(xel, "bush_depth", 0),
            )

        # 3. CommonEvents
        xml_ce = {
            int(el.attrib["id"]): el
            for el in db.findall("./commonevents/CommonEvent")
        }
        ir_ce = {int(c["id"]): c for c in doc.get("common_events", [])}
        compare_value(stats, "ldb.common_events.count", len(ir_ce), len(xml_ce))
        for ceid, xel in sorted(xml_ce.items()):
            if ceid not in ir_ce:
                compare_value(stats, f"ldb.common_events[{ceid}]", None, "present")
                continue
            ice = ir_ce[ceid]
            compare_value(stats, f"ldb.common_events[{ceid}].name", ice["name"], xml_text(xel, "name"))
            compare_value(stats, f"ldb.common_events[{ceid}].trigger", ice["trigger"], xml_int(xel, "trigger"))
            compare_value(
                stats,
                f"ldb.common_events[{ceid}].switch_flag",
                ice["switch_flag"],
                xml_bool(xel, "switch_flag"),
            )
            compare_value(
                stats,
                f"ldb.common_events[{ceid}].switch_id",
                ice["switch_id"],
                xml_int(xel, "switch_id", 1),
            )

        # 4. System + Terms
        xsys = db.find("./system/System")
        isys = doc.get("system") or {}
        if xsys is not None:
            for field in ["system_name", "system2_name", "title_name", "gameover_name", "boat_name", "ship_name", "airship_name"]:
                compare_value(stats, f"ldb.system.{field}", isys.get(field, ""), xml_text(xsys, field))
            compare_value(stats, "ldb.system.party", isys.get("party", []), xml_int_list(xsys, "party"))
            compare_value(stats, "ldb.system.font_id", isys.get("font_id", 0), xml_int(xsys, "font_id"))

        xterms = db.find("./terms/Terms")
        iterms = doc.get("terms") or {}
        if xterms is not None:
            for field in ["gold", "new_game", "load_game", "exit_game", "yes", "no", "attack", "defense", "spirit", "agility", "weapon", "shield", "armor", "helmet", "accessory"]:
                compare_value(stats, f"ldb.terms.{field}", iterms.get(field, ""), xml_text(xterms, field))

        # 5. LMT Start + Vehicles
        lmt_root = run_lcf2xml(lcf2xml_bin, project_dir / "RPG_RT.lmt", work)
        tree = lmt_root.find("TreeMap") if lmt_root.tag != "TreeMap" else lmt_root
        xstart = tree.find("./start/Start")
        ir_vehicles = {v["kind"]: v for v in doc.get("vehicles", [])}
        if xstart is not None:
            for kind, prefix in [("boat", "boat"), ("ship", "ship"), ("airship", "airship")]:
                if kind in ir_vehicles:
                    iv = ir_vehicles[kind]
                    compare_value(stats, f"lmt.start.{kind}_map_id", iv["start_map_id"], xml_int(xstart, f"{prefix}_map_id"))
                    compare_value(stats, f"lmt.start.{kind}_x", iv["start_x"], xml_int(xstart, f"{prefix}_x"))
                    compare_value(stats, f"lmt.start.{kind}_y", iv["start_y"], xml_int(xstart, f"{prefix}_y"))

        # 6. Maps (LMU layers + events + pages + move_route)
        for imap in doc.get("maps", []):
            if imap["kind"] != "map" or imap["id"] == 0:
                continue
            lmu_file = project_dir / f"Map{imap['id']:04d}.lmu"
            if not lmu_file.is_file():
                continue
            lmu_root = run_lcf2xml(lcf2xml_bin, lmu_file, work)
            xmap = lmu_root.find("Map") if lmu_root.tag != "Map" else lmu_root
            mid = imap["id"]
            compare_value(stats, f"lmu[{mid}].width", imap["width"], xml_int(xmap, "width", 20))
            compare_value(stats, f"lmu[{mid}].height", imap["height"], xml_int(xmap, "height", 15))
            compare_value(stats, f"lmu[{mid}].chipset_id", imap["chipset_id"], xml_int(xmap, "chipset_id", 1))
            compare_value(stats, f"lmu[{mid}].scroll_type", imap["scroll_type"], xml_int(xmap, "scroll_type", 0))
            compare_value(stats, f"lmu[{mid}].lower_layer", imap["lower_layer"], xml_int_list(xmap, "lower_layer"))
            compare_value(stats, f"lmu[{mid}].upper_layer", imap["upper_layer"], xml_int_list(xmap, "upper_layer"))

            xml_events = {int(el.attrib["id"]): el for el in xmap.findall("./events/Event")}
            ir_events = {int(ev["id"]): ev for ev in imap.get("events", [])}
            compare_value(stats, f"lmu[{mid}].events.count", len(ir_events), len(xml_events))
            for eid, xev in sorted(xml_events.items()):
                if eid not in ir_events:
                    compare_value(stats, f"lmu[{mid}].events[{eid}]", None, "present")
                    continue
                iev = ir_events[eid]
                compare_value(stats, f"lmu[{mid}].events[{eid}].x", iev["x"], xml_int(xev, "x"))
                compare_value(stats, f"lmu[{mid}].events[{eid}].y", iev["y"], xml_int(xev, "y"))
                xml_pages = {int(p.attrib["id"]): p for p in xev.findall("./pages/EventPage")}
                ir_pages = {int(p["id"]): p for p in iev.get("pages", [])}
                compare_value(stats, f"lmu[{mid}].events[{eid}].pages.count", len(ir_pages), len(xml_pages))
                for pid, xp in sorted(xml_pages.items()):
                    if pid not in ir_pages:
                        compare_value(stats, f"lmu[{mid}].events[{eid}].pages[{pid}]", None, "present")
                        continue
                    ip = ir_pages[pid]
                    compare_value(
                        stats,
                        f"lmu[{mid}].events[{eid}].pages[{pid}].character_name",
                        ip["graphic"]["character_name"],
                        xml_text(xp, "character_name"),
                    )
                    compare_value(
                        stats,
                        f"lmu[{mid}].events[{eid}].pages[{pid}].character_index",
                        ip["graphic"]["character_index"],
                        xml_int(xp, "character_index"),
                    )
                    compare_value(
                        stats,
                        f"lmu[{mid}].events[{eid}].pages[{pid}].translucent",
                        ip["graphic"]["translucent"],
                        xml_bool(xp, "translucent"),
                    )

    after_hashes = sha256_tree(project_dir)
    stats["source_files_touched"] = before_hashes != after_hashes
    stats["status"] = (
        "pass"
        if (not stats["divergences"] and not stats["source_files_touched"])
        else "fail"
    )
    return stats


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo-root", default=".", help="Repository root directory")
    parser.add_argument("--out-json", default=None, help="Optional path to write JSON report")
    parser.add_argument(
        "--include-qa-fixture",
        action="store_true",
        help="Also validate ~/.local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture if present",
    )
    args = parser.parse_args()

    repo_root = Path(args.repo_root).resolve()
    lcf2xml_bin = find_lcf2xml()

    fixtures: list[tuple[str, Path]] = [
        ("minimal-lcf", repo_root / "fixtures/ci/minimal-lcf"),
    ]
    if args.include_qa_fixture:
        qa = Path.home() / ".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"
        if qa.is_dir():
            fixtures.append(("qa-fixture", qa))

    results = [
        validate_fixture(repo_root, lcf2xml_bin, fdir, label)
        for label, fdir in fixtures
    ]
    total_compared = sum(r["values_compared"] for r in results)
    total_divergences = sum(len(r["divergences"]) for r in results)
    overall = "pass" if all(r["status"] == "pass" for r in results) else "fail"
    report = {
        "schema": "sgd.ir_differential_validation.v1",
        "lcf2xml_bin": lcf2xml_bin,
        "status": overall,
        "total_values_compared": total_compared,
        "total_divergences": total_divergences,
        "fixtures": results,
    }
    if args.out_json:
        Path(args.out_json).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))
    return 0 if overall == "pass" else 1


if __name__ == "__main__":
    sys.exit(main())
