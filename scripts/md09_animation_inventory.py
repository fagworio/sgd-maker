#!/usr/bin/env python3
"""MD09.01 — Canonical Animation & Combat Resource Inventory + LCF-to-IR Differential.

Read-only tool over the authorized QA Fixture and official RM2K3 RTP.
Generates:
  - docs/MD09_ANIMATION_INVENTORY.json
  - docs/MD09_ANIMATION_INVENTORY.md
  - docs/MD09_ANIMATION_COMPATIBILITY_MATRIX.json
  - docs/MD09_LCF_IR_DIFFERENTIAL.json
  - docs/MD09_ASSET_MANIFEST.json
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path
from PIL import Image


REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_PROJECT = Path.home() / ".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"
DEFAULT_RTP = Path.home() / ".local/share/Steam/steamapps/common/RPG Maker 2003/RTP"
DOCS_DIR = REPO_ROOT / "docs"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def run_md01_dump_ir(project_dir: Path) -> dict:
    env = os.environ.copy()
    local_lib = str(Path.home() / ".local/lib")
    env["LD_LIBRARY_PATH"] = f"{local_lib}:{env.get('LD_LIBRARY_PATH', '')}".rstrip(":")
    cmd = [
        "cargo",
        "run",
        "--quiet",
        "--manifest-path",
        str(REPO_ROOT / "integrations/md-ir/Cargo.toml"),
        "--bin",
        "md01_dump_ir",
        "--",
        str(project_dir),
    ]
    out = subprocess.check_output(cmd, env=env, text=True)
    return json.loads(out)


def parse_ldb_via_lcf2xml(project_dir: Path) -> ET.Element:
    env = os.environ.copy()
    local_lib = str(Path.home() / ".local/lib")
    env["LD_LIBRARY_PATH"] = f"{local_lib}:{env.get('LD_LIBRARY_PATH', '')}".rstrip(":")
    with tempfile.TemporaryDirectory(prefix="md09_lcf2xml_") as td:
        tmp_dir = Path(td)
        shutil.copy2(project_dir / "RPG_RT.ldb", tmp_dir / "RPG_RT.ldb")
        if (project_dir / "RPG_RT.ini").exists():
            shutil.copy2(project_dir / "RPG_RT.ini", tmp_dir / "RPG_RT.ini")
        subprocess.run(
            ["lcf2xml", str(tmp_dir / "RPG_RT.ldb")],
            cwd=str(tmp_dir),
            env=env,
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        edb_path = tmp_dir / "RPG_RT.edb"
        return ET.parse(edb_path).getroot()


def xml_text(node: ET.Element, tag: str, default: str = "") -> str:
    el = node.find(tag)
    return (el.text or "") if el is not None else default


def xml_int(node: ET.Element, tag: str, default: int = 0) -> int:
    el = node.find(tag)
    if el is None or el.text is None or el.text.strip() == "":
        return default
    return int(el.text.strip())


def xml_bool(node: ET.Element, tag: str, default: bool = False) -> bool:
    el = node.find(tag)
    if el is None or el.text is None:
        return default
    return el.text.strip().upper() in ("T", "TRUE", "1")


def resolve_asset(category: str, logical_name: str, project_dir: Path, rtp_dir: Path) -> dict:
    exts = [".png", ".bmp", ".xyz"]
    for origin, root in (("project", project_dir), ("rtp", rtp_dir)):
        cat_dir = root / category
        if not cat_dir.is_dir():
            continue
        for ext in exts:
            cand = cat_dir / f"{logical_name}{ext}"
            if cand.is_file():
                meta: dict = {
                    "category": category,
                    "logical_name": logical_name,
                    "status": "resolved",
                    "origin": origin,
                    "format": ext.lstrip(".").upper(),
                    "size_bytes": cand.stat().st_size,
                    "sha256": sha256_file(cand),
                }
                if ext in (".png", ".bmp"):
                    with Image.open(cand) as img:
                        meta["width"] = img.width
                        meta["height"] = img.height
                        meta["mode"] = img.mode
                        meta["has_transparency"] = (
                            "transparency" in img.info or img.mode in ("P", "RGBA", "LA")
                        )
                return meta
    return {
        "category": category,
        "logical_name": logical_name,
        "status": "missing",
        "origin": None,
    }


def main() -> int:
    project_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_PROJECT
    rtp_dir = Path(sys.argv[2]) if len(sys.argv) > 2 else DEFAULT_RTP

    ldb_sha = sha256_file(project_dir / "RPG_RT.ldb")
    ir_bundle = run_md01_dump_ir(project_dir)
    ir_doc = ir_bundle.get("document", ir_bundle)
    ldb_root = parse_ldb_via_lcf2xml(project_dir)

    # 1. Differential LCF (lcf2xml) vs IR for Animations, BattlerAnimations, Actors, Classes, Items, Skills, States, Enemies
    diffs: list[dict] = []
    comparisons = 0

    def cmp(scope: str, rec_id: int, field: str, lcf_val, ir_val):
        nonlocal comparisons
        comparisons += 1
        if lcf_val != ir_val:
            diffs.append({
                "scope": scope,
                "id": rec_id,
                "field": field,
                "lcf": lcf_val,
                "ir": ir_val,
            })

    ir_anims = {a["id"]: a for a in ir_doc.get("animations", [])}
    xml_anims = ldb_root.findall(".//Animation")
    cmp("animations", 0, "count", len(xml_anims), len(ir_anims))
    for xa in xml_anims:
        aid = int(xa.attrib["id"])
        ia = ir_anims.get(aid)
        if ia is None:
            diffs.append({"scope": "animation", "id": aid, "field": "record", "lcf": "present", "ir": "missing"})
            continue
        cmp("animation", aid, "name", xml_text(xa, "name"), ia["name"])
        cmp("animation", aid, "animation_name", xml_text(xa, "animation_name") or None, ia.get("animation_name"))
        cmp("animation", aid, "large", xml_bool(xa, "large", False), bool(ia.get("large", False)))
        cmp("animation", aid, "scope", xml_int(xa, "scope", 0), ia.get("scope", 0))
        cmp("animation", aid, "position", xml_int(xa, "position", 2), ia.get("position", 2))
        xframes = xa.findall("./frames/AnimationFrame")
        iframes = ia.get("frames", [])
        cmp("animation", aid, "frame_count", len(xframes), len(iframes))
        for xf, inf in zip(xframes, iframes):
            frame_id = int(xf.attrib.get("id", "0"))
            cmp("animation_frame", aid, f"frame_{frame_id}.id", frame_id, inf.get("id", 0))
            xcells = xf.findall("./cells/AnimationCellData")
            icells = inf.get("cells", [])
            cmp("animation_frame", aid, f"frame_{frame_id}.cell_count", len(xcells), len(icells))
            for xc, ic in zip(xcells, icells):
                cell_id = int(xc.attrib.get("id", "0"))
                prefix = f"frame_{frame_id}.cell_{cell_id}"
                cmp("animation_cell", aid, f"{prefix}.id", cell_id, ic.get("id", 0))
                for field, default in (
                    ("valid", 0),
                    ("cell_id", 0),
                    ("x", 0),
                    ("y", 0),
                    ("zoom", 100),
                    ("tone_red", 100),
                    ("tone_green", 100),
                    ("tone_blue", 100),
                    ("tone_gray", 100),
                    ("transparency", 0),
                ):
                    cmp("animation_cell", aid, f"{prefix}.{field}", xml_int(xc, field, default), ic.get(field, default))
        xtimings = xa.findall("./timings/AnimationTiming")
        itimings = ia.get("timings", [])
        cmp("animation", aid, "timing_count", len(xtimings), len(itimings))
        for xt, it in zip(xtimings, itimings):
            tid = int(xt.attrib.get("id", "0"))
            cmp("animation_timing", aid, f"t{tid}.id", tid, it.get("id", 0))
            cmp("animation_timing", aid, f"t{tid}.frame", xml_int(xt, "frame", 0), it.get("frame", 0))
            xse = xt.find("./se/Sound")
            xse_name = (xml_text(xse, "name") or None) if xse is not None else None
            cmp("animation_timing", aid, f"t{tid}.se_name", xse_name, it.get("se_name"))
            for field, default in (("volume", 100), ("tempo", 100), ("balance", 50)):
                cmp("animation_timing", aid, f"t{tid}.se_{field}", xml_int(xse, field, default) if xse is not None else default, it.get(f"se_{field}", default))
            cmp("animation_timing", aid, f"t{tid}.flash_scope", xml_int(xt, "flash_scope", 0), it.get("flash_scope", 0))
            for field in ("flash_red", "flash_green", "flash_blue"):
                cmp("animation_timing", aid, f"t{tid}.{field}", xml_int(xt, field, 0), it.get(field, 0))
            cmp("animation_timing", aid, f"t{tid}.flash_power", xml_int(xt, "flash_power", 31), it.get("flash_power", 31))
            cmp("animation_timing", aid, f"t{tid}.screen_shake", xml_int(xt, "screen_shake", 0), it.get("screen_shake", 0))

    ir_banims = {b["id"]: b for b in ir_doc.get("battler_animations", [])}
    xml_banims = ldb_root.findall(".//BattlerAnimation")
    cmp("battler_animations", 0, "count", len(xml_banims), len(ir_banims))
    for xb in xml_banims:
        bid = int(xb.attrib["id"])
        ib = ir_banims.get(bid)
        if ib is None:
            diffs.append({"scope": "battler_animation", "id": bid, "field": "record", "lcf": "present", "ir": "missing"})
            continue
        cmp("battler_animation", bid, "name", xml_text(xb, "name"), ib["name"])
        cmp("battler_animation", bid, "speed", xml_int(xb, "speed", 0), ib.get("speed", 0))
        xposes = xb.findall("./poses/BattlerAnimationPose")
        iposes = ib.get("poses", [])
        cmp("battler_animation", bid, "pose_count", len(xposes), len(iposes))
        for xp, ip in zip(xposes, iposes):
            pid = int(xp.attrib.get("id", "0"))
            cmp("battler_pose", bid, f"p{pid}.battler_name", xml_text(xp, "battler_name") or None, ip.get("battler_name"))
            cmp("battler_pose", bid, f"p{pid}.battler_index", xml_int(xp, "battler_index", 0), ip.get("battler_index", 0))
            cmp("battler_pose", bid, f"p{pid}.animation_type", xml_int(xp, "animation_type", 0), ip.get("animation_type", 0))
            cmp("battler_pose", bid, f"p{pid}.battle_animation_id", xml_int(xp, "battle_animation_id", 1), ip.get("battle_animation_id", 1))
        xweps = xb.findall("./weapons/BattlerAnimationWeapon")
        iweps = ib.get("weapons", [])
        cmp("battler_animation", bid, "weapon_count", len(xweps), len(iweps))
        for xw, iw in zip(xweps, iweps):
            wid = int(xw.attrib.get("id", "0"))
            cmp("battler_weapon", bid, f"w{wid}.weapon_name", xml_text(xw, "weapon_name") or None, iw.get("weapon_name"))
            cmp("battler_weapon", bid, f"w{wid}.weapon_index", xml_int(xw, "weapon_index", 0), iw.get("weapon_index", 0))

    # 1b. Differential the animation-bearing references outside Animation records.
    def compare_record_count(scope: str, xml_nodes: list[ET.Element], ir_records: list[dict]):
        cmp(scope, 0, "count", len(xml_nodes), len(ir_records))
        by_id = {record["id"]: record for record in ir_records}
        for node in xml_nodes:
            record_id = int(node.attrib.get("id", "0"))
            if record_id not in by_id:
                diffs.append({"scope": scope, "id": record_id, "field": "record", "lcf": "present", "ir": "missing"})
        return by_id

    xml_actors = ldb_root.findall(".//Actor")
    ir_actors_by_id = compare_record_count("actors", xml_actors, ir_doc.get("actors", []))
    for xa in xml_actors:
        actor_id = int(xa.attrib.get("id", "0"))
        ia = ir_actors_by_id.get(actor_id)
        if ia is not None:
            cmp("actor_reference", actor_id, "class_id", xml_int(xa, "class_id", 1), ia.get("class_id", 1))
            cmp("actor_reference", actor_id, "battler_animation_id", xml_int(xa, "battler_animation", 0), ia.get("battler_animation_id", 0))

    xml_classes = ldb_root.findall(".//Class")
    ir_classes_by_id = compare_record_count("classes", xml_classes, ir_doc.get("classes", []))
    for xc in xml_classes:
        class_id = int(xc.attrib.get("id", "0"))
        ic = ir_classes_by_id.get(class_id)
        if ic is not None:
            cmp("class_reference", class_id, "battler_animation_id", xml_int(xc, "battler_animation", 0), ic.get("battler_animation_id", 0))

    xml_items = ldb_root.findall(".//Item")
    ir_items_by_id = compare_record_count("items", xml_items, ir_doc.get("items", []))
    for xi in xml_items:
        item_id = int(xi.attrib.get("id", "0"))
        ii = ir_items_by_id.get(item_id)
        if ii is None or ii.get("equipment_stats") is None:
            continue
        stats = ii["equipment_stats"]
        cmp("item_animation_reference", item_id, "animation_id", xml_int(xi, "animation_id", 0), stats.get("animation_id"))
        cmp("item_animation_reference", item_id, "weapon_animation", xml_int(xi, "weapon_animation", 0), stats.get("weapon_animation"))

    xml_skills = ldb_root.findall(".//Skill")
    ir_skills_by_id = compare_record_count("skills", xml_skills, ir_doc.get("skills", []))
    for xs in xml_skills:
        skill_id = int(xs.attrib.get("id", "0"))
        ins = ir_skills_by_id.get(skill_id)
        if ins is not None:
            cmp("skill_animation_reference", skill_id, "animation_id", xml_int(xs, "animation_id", 0), ins.get("animation_id", 0))

    xml_states = ldb_root.findall(".//State")
    ir_states_by_id = compare_record_count("states", xml_states, ir_doc.get("states", []))
    for xs in xml_states:
        state_id = int(xs.attrib.get("id", "0"))
        ist = ir_states_by_id.get(state_id)
        if ist is not None:
            cmp("state_animation_reference", state_id, "battler_animation_id", xml_int(xs, "battler_animation_id", 0), ist.get("battler_animation_id", 0))

    xml_enemies = ldb_root.findall(".//Enemy")
    ir_enemies_by_id = compare_record_count("enemies", xml_enemies, ir_doc.get("enemies", []))
    for xe in xml_enemies:
        enemy_id = int(xe.attrib.get("id", "0"))
        ie = ir_enemies_by_id.get(enemy_id)
        if ie is None:
            continue
        cmp("enemy_graphic_reference", enemy_id, "battler_name", xml_text(xe, "battler_name") or None, ie.get("battler_name"))
        cmp("enemy_graphic_reference", enemy_id, "battler_hue", xml_int(xe, "battler_hue", 0), ie.get("battler_hue", 0))
        cmp("enemy_graphic_reference", enemy_id, "transparent", xml_bool(xe, "transparent", False), ie.get("transparent", False))

    xml_troops = ldb_root.findall(".//Troop")
    ir_troops_by_id = compare_record_count("troops", xml_troops, ir_doc.get("troops", []))
    for xt in xml_troops:
        troop_id = int(xt.attrib.get("id", "0"))
        itr = ir_troops_by_id.get(troop_id)
        if itr is None:
            continue
        xml_members = xt.findall("./members/TroopMember")
        ir_members = itr.get("members", [])
        cmp("troop_enemy_reference", troop_id, "member_count", len(xml_members), len(ir_members))
        for xm, im in zip(xml_members, ir_members):
            member_id = int(xm.attrib.get("id", "0"))
            prefix = f"member_{member_id}"
            cmp("troop_enemy_reference", troop_id, f"{prefix}.id", member_id, im.get("id", 0))
            for field, default in (("enemy_id", 0), ("x", 0), ("y", 0)):
                cmp("troop_enemy_reference", troop_id, f"{prefix}.{field}", xml_int(xm, field, default), im.get(field, default))
            cmp("troop_enemy_reference", troop_id, f"{prefix}.invisible", xml_bool(xm, "invisible", False), im.get("invisible", False))

    # 2. Collect all graphic references across BattleCharSet, BattleWeapon, Battle, Battle2, Monster
    referenced: dict[tuple[str, str], list[str]] = {}

    def add_ref(cat: str, name: str | None, who: str):
        if not name or not name.strip():
            return
        referenced.setdefault((cat, name.strip()), []).append(who)

    for b in ir_doc.get("battler_animations", []):
        for p in b.get("poses", []):
            if p.get("animation_type", 0) == 0:
                add_ref("BattleCharSet", p.get("battler_name"), f"battler_animation:{b['id']}:pose:{p.get('id')}")
        for w in b.get("weapons", []):
            add_ref("BattleWeapon", w.get("weapon_name"), f"battler_animation:{b['id']}:weapon:{w.get('id')}")

    for a in ir_doc.get("animations", []):
        cat = "Battle2" if a.get("large") else "Battle"
        add_ref(cat, a.get("animation_name"), f"animation:{a['id']}")

    for e in ir_doc.get("enemies", []):
        add_ref("Monster", e.get("battler_name"), f"enemy:{e['id']}")

    asset_manifest_entries = []
    for (cat, name), refs in sorted(referenced.items()):
        entry = resolve_asset(cat, name, project_dir, rtp_dir)
        entry["referenced_by_count"] = len(refs)
        entry["referenced_by_sample"] = refs[:6]
        asset_manifest_entries.append(entry)

    # 3. Relationship graph summary
    relationships = {
        "actors_to_battler_animations": [
            {"actor_id": a["id"], "name": a["name"], "battler_animation_id": a.get("battler_animation_id"), "class_id": a.get("class_id")}
            for a in ir_doc.get("actors", [])
        ],
        "classes_to_battler_animations": [
            {"class_id": c["id"], "name": c["name"], "battler_animation_id": c.get("battler_animation_id")}
            for c in ir_doc.get("classes", [])
        ],
        "weapons_to_animations": [
            {
                "item_id": it["id"],
                "name": it["name"],
                "animation_id": it["equipment_stats"].get("animation_id"),
                "weapon_animation": it["equipment_stats"].get("weapon_animation"),
            }
            for it in ir_doc.get("items", [])
            if it.get("kind") == "weapon" and it.get("equipment_stats")
        ],
        "skills_to_animations": [
            {"skill_id": s["id"], "name": s["name"], "animation_id": s.get("animation_id"), "scope": s.get("scope")}
            for s in ir_doc.get("skills", [])
            if s.get("animation_id")
        ],
        "states_to_battler_animations": [
            {"state_id": st["id"], "name": st["name"], "battler_animation_id": st.get("battler_animation_id")}
            for st in ir_doc.get("states", [])
        ],
        "troops_to_enemies": [
            {
                "troop_id": t["id"],
                "name": t["name"],
                "auto_alignment": t.get("auto_alignment"),
                "members": [
                    {"enemy_id": m.get("enemy_id"), "x": m.get("x"), "y": m.get("y"), "invisible": m.get("invisible")}
                    for m in t.get("members", [])
                ],
            }
            for t in ir_doc.get("troops", [])
        ],
    }

    total_frames = sum(len(a.get("frames", [])) for a in ir_doc.get("animations", []))
    total_timings = sum(len(a.get("timings", [])) for a in ir_doc.get("animations", []))
    total_poses = sum(len(b.get("poses", [])) for b in ir_doc.get("battler_animations", []))
    total_weapons = sum(len(b.get("weapons", [])) for b in ir_doc.get("battler_animations", []))
    resolved_count = sum(1 for a in asset_manifest_entries if a["status"] == "resolved")
    missing_count = sum(1 for a in asset_manifest_entries if a["status"] == "missing")

    inventory = {
        "schema_version": "sgd.md09_animation_inventory.v1",
        "stage": "MD09.01",
        "source_project": project_dir.name,
        "ldb_sha256": ldb_sha,
        "ir_schema_version": ir_doc.get("ir_version") or ir_doc.get("schema_version") or "1.5",
        "summary": {
            "animations": len(ir_doc.get("animations", [])),
            "animation_frames": total_frames,
            "animation_timings": total_timings,
            "battler_animations": len(ir_doc.get("battler_animations", [])),
            "battler_poses": total_poses,
            "battler_weapons": total_weapons,
            "actors": len(ir_doc.get("actors", [])),
            "classes": len(ir_doc.get("classes", [])),
            "weapons": len(relationships["weapons_to_animations"]),
            "skills_with_animation": len(relationships["skills_to_animations"]),
            "states": len(ir_doc.get("states", [])),
            "enemies": len(ir_doc.get("enemies", [])),
            "troops": len(ir_doc.get("troops", [])),
            "referenced_graphic_assets": len(asset_manifest_entries),
            "resolved_graphic_assets": resolved_count,
            "missing_graphic_assets": missing_count,
        },
        "relationships": relationships,
    }

    differential = {
        "schema_version": "sgd.md09_lcf_ir_differential.v1",
        "stage": "MD09.01",
        "source_project": project_dir.name,
        "ldb_sha256": ldb_sha,
        "comparisons": comparisons,
        "divergences_count": len(diffs),
        "status": "PASS" if len(diffs) == 0 else "FAIL",
        "divergences": diffs,
    }

    asset_manifest = {
        "schema_version": "sgd.md09_asset_manifest.v1",
        "stage": "MD09.01",
        "source_project": project_dir.name,
        "ldb_sha256": ldb_sha,
        "resolved": resolved_count,
        "missing": missing_count,
        "assets": asset_manifest_entries,
    }

    compat_matrix = {
        "schema_version": "sgd.md09_animation_compatibility_matrix.v1",
        "stage": "MD09.01",
        "items": [
            {"id": "ANIM.01", "feature": "BattleCharSet poses (idle, attack, defend, damage, skill, victory, KO)", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "VERIFIED_MD09.02", "runtime": "PARTIAL_MD08"},
            {"id": "ANIM.02", "feature": "BattleWeapon independent weapon sprites and indices", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "VERIFIED_MD09.02", "runtime": "PLANNED_MD09.04"},
            {"id": "ANIM.03", "feature": "Animation frames & cells (cell_id, x, y, zoom, tone, transparency)", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "VERIFIED_MD09.02", "runtime": "PLANNED_MD09.04"},
            {"id": "ANIM.04", "feature": "AnimationTiming (frame, SE sound, flash_scope/RGB/power, screen_shake)", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "VERIFIED_MD09.02", "runtime": "PLANNED_MD09.05"},
            {"id": "ANIM.05", "feature": "Actor/Class/Weapon/Skill/State/Enemy/Troop animation references", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "VERIFIED_MD09.02", "runtime": "PLANNED_MD09.06"},
            {"id": "ANIM.06", "feature": "Enemy battler_hue & transparent flags", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "VERIFIED_MD09.02", "runtime": "PLANNED_MD09.03"},
            {"id": "ANIM.07", "feature": "Battle2 large animations (128x128 cells in a 5x5, 640x640 sheet)", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "PARTIAL_MD09.02_BATTLE2_FIXTURE_GAP", "runtime": "PLANNED_MD09.04"},
        ],
    }

    DOCS_DIR.mkdir(parents=True, exist_ok=True)
    (DOCS_DIR / "MD09_ANIMATION_INVENTORY.json").write_text(json.dumps(inventory, indent=2, ensure_ascii=False) + "\n")
    (DOCS_DIR / "MD09_LCF_IR_DIFFERENTIAL.json").write_text(json.dumps(differential, indent=2, ensure_ascii=False) + "\n")
    (DOCS_DIR / "MD09_ASSET_MANIFEST.json").write_text(json.dumps(asset_manifest, indent=2, ensure_ascii=False) + "\n")
    (DOCS_DIR / "MD09_ANIMATION_COMPATIBILITY_MATRIX.json").write_text(json.dumps(compat_matrix, indent=2, ensure_ascii=False) + "\n")

    md_lines = [
        "# MD09.01 — Inventário Canônico de Animações e Recursos de Combate",
        "",
        f"- **Projeto QA auditado:** `{project_dir.name}` (`RPG_RT.ldb` SHA-256: `{ldb_sha}`)",
        f"- **Versão da IR:** `{inventory['ir_schema_version']}`",
        f"- **Diferencial LCF (`lcf2xml`) × IR (`md01_dump_ir`):** **{comparisons} comparações, {len(diffs)} divergências (`{differential['status']}`)**",
        "",
        "## 1. Resumo Quantitativo do Banco de Dados",
        "",
        "| Categoria | Quantidade |",
        "| --- | ---: |",
        f"| `Animation` (efeitos/magias) | {inventory['summary']['animations']} |",
        f"| `AnimationFrame` (quadros totais) | {inventory['summary']['animation_frames']} |",
        f"| `AnimationTiming` (eventos SFX/Flash/Shake) | {inventory['summary']['animation_timings']} |",
        f"| `BattlerAnimation` (conjuntos de poses/armas) | {inventory['summary']['battler_animations']} |",
        f"| `BattlerAnimationPose` (poses totais) | {inventory['summary']['battler_poses']} |",
        f"| `BattlerAnimationWeapon` (armas totais) | {inventory['summary']['battler_weapons']} |",
        f"| Atores / Classes / Estados | {inventory['summary']['actors']} / {inventory['summary']['classes']} / {inventory['summary']['states']} |",
        f"| Armas (Item) / Habilidades com animação | {inventory['summary']['weapons']} / {inventory['summary']['skills_with_animation']} |",
        f"| Inimigos / Tropas | {inventory['summary']['enemies']} / {inventory['summary']['troops']} |",
        f"| Recursos gráficos referenciados (`resolved` / `missing`) | {inventory['summary']['referenced_graphic_assets']} ({resolved_count} / {missing_count}) |",
        "",
        "## 2. Cobertura Semântica (MD09.01)",
        "",
        "| ID | Capacidade | Parser | IR | Compilador | Runtime |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for it in compat_matrix["items"]:
        md_lines.append(f"| `{it['id']}` | {it['feature']} | `{it['parser']}` | `{it['ir']}` | `{it['compiler']}` | `{it['runtime']}` |")
    md_lines.extend([
        "",
        "## 3. Artefatos Gerados",
        "",
        "- [`MD09_ANIMATION_INVENTORY.json`](MD09_ANIMATION_INVENTORY.json)",
        "- [`MD09_ANIMATION_COMPATIBILITY_MATRIX.json`](MD09_ANIMATION_COMPATIBILITY_MATRIX.json)",
        "- [`MD09_LCF_IR_DIFFERENTIAL.json`](MD09_LCF_IR_DIFFERENTIAL.json)",
        "- [`MD09_ASSET_MANIFEST.json`](MD09_ASSET_MANIFEST.json)",
        "",
    ])
    (DOCS_DIR / "MD09_ANIMATION_INVENTORY.md").write_text("\n".join(md_lines))

    print(f"MD09.01 INVENTORY OK: {comparisons} comparisons, {len(diffs)} divergences, {resolved_count}/{len(asset_manifest_entries)} assets resolved")
    return 0 if len(diffs) == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
