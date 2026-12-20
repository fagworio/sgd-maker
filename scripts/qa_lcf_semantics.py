#!/usr/bin/env python3
"""Compare `inspect --json` with liblcf's XML for one saved RM2K3 project."""

from __future__ import annotations

import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET


def child_text(node: ET.Element, name: str) -> str | None:
    value = node.findtext(name)
    return value.strip() if value and value.strip() else None


def child_int(node: ET.Element, name: str) -> int | None:
    value = child_text(node, name)
    try:
        return int(value) if value is not None else None
    except ValueError:
        return None


def child_ints(node: ET.Element, name: str) -> list[int] | None:
    value = child_text(node, name)
    try:
        return [int(part) for part in value.split()] if value is not None else None
    except ValueError:
        return None


def child_bool(node: ET.Element, name: str) -> bool | None:
    return {"T": True, "F": False, "true": True, "false": False, "1": True, "0": False}.get(
        child_text(node, name)
    )


def child_bitset(node: ET.Element, name: str) -> list[bool] | None:
    value = child_text(node, name)
    if value is None:
        return None
    mapping = {"T": True, "F": False, "true": True, "false": False, "1": True, "0": False}
    bits = []
    for part in value.split():
        if part not in mapping:
            return None
        bits.append(mapping[part])
    return bits


def xml_item(node: ET.Element) -> dict:
    return {
        "id": int(node.attrib["id"]),
        "name": child_text(node, "name") or "",
        "item_type": child_int(node, "type"),
        "price": child_int(node, "price"),
        "uses": child_int(node, "uses"),
        "atk_points1": child_int(node, "atk_points1"),
        "def_points1": child_int(node, "def_points1"),
        "spi_points1": child_int(node, "spi_points1"),
        "agi_points1": child_int(node, "agi_points1"),
        "max_hp_points": child_int(node, "max_hp_points"),
        "max_sp_points": child_int(node, "max_sp_points"),
        "atk_points2": child_int(node, "atk_points2"),
        "def_points2": child_int(node, "def_points2"),
        "spi_points2": child_int(node, "spi_points2"),
        "agi_points2": child_int(node, "agi_points2"),
        "skill_id": child_int(node, "skill_id"),
        "switch_id": child_int(node, "switch_id"),
        "occasion_field": child_bool(node, "occasion_field2"),
        "occasion_battle": child_bool(node, "occasion_battle"),
        "two_handed": child_bool(node, "two_handed"),
        "sp_cost": child_int(node, "sp_cost"),
        "hit": child_int(node, "hit"),
        "critical_hit": child_int(node, "critical_hit"),
        "animation_id": child_int(node, "animation_id"),
        "state_chance": child_int(node, "state_chance"),
        "prevent_critical": child_bool(node, "prevent_critical"),
        "raise_evasion": child_bool(node, "raise_evasion"),
        "half_sp_cost": child_bool(node, "half_sp_cost"),
        "no_terrain_damage": child_bool(node, "no_terrain_damage"),
        "cursed": child_bool(node, "cursed"),
        "reverse_state_effect": child_bool(node, "reverse_state_effect"),
        "actor_set": child_bitset(node, "actor_set"),
        "class_set": child_bitset(node, "class_set"),
        "state_set": child_bitset(node, "state_set"),
        "attribute_set": child_bitset(node, "attribute_set"),
    }


def xml_attribute(node: ET.Element) -> dict:
    return {
        "id": int(node.attrib["id"]),
        "name": child_text(node, "name") or "",
        "attribute_type": child_int(node, "type"),
        "a_rate": child_int(node, "a_rate"),
        "b_rate": child_int(node, "b_rate"),
        "c_rate": child_int(node, "c_rate"),
        "d_rate": child_int(node, "d_rate"),
        "e_rate": child_int(node, "e_rate"),
    }


def xml_class(node: ET.Element) -> dict:
    parameters = node.find(".//Parameters")
    curves = None
    if parameters is not None:
        curves = {
            field: _child_int_list(parameters, tag)
            for field, tag in (
                ("max_hp", "maxhp"),
                ("max_sp", "maxsp"),
                ("attack", "attack"),
                ("defense", "defense"),
                ("spirit", "spirit"),
                ("agility", "agility"),
            )
        }
        if any(len(values) != 99 for values in curves.values()):
            curves = None
    learnings = []
    for index, learning in enumerate(node.iter("Learning"), start=1):
        raw_id = learning.attrib.get("id", "")
        learnings.append(
            {
                "id": int(raw_id) if raw_id.isdigit() else index,
                "level": child_int(learning, "level"),
                "skill_id": child_int(learning, "skill_id"),
            }
        )
    return {
        "id": int(node.attrib["id"]),
        "name": child_text(node, "name") or "",
        "two_weapon": child_bool(node, "two_weapon"),
        "lock_equipment": child_bool(node, "lock_equipment"),
        "auto_battle": child_bool(node, "auto_battle"),
        "super_guard": child_bool(node, "super_guard"),
        "parameters": curves,
        "exp_base": child_int(node, "exp_base"),
        "exp_inflation": child_int(node, "exp_inflation"),
        "exp_correction": child_int(node, "exp_correction"),
        "battler_animation_id": child_int(node, "battler_animation"),
        "state_ranks": (
            _child_int_list(node, "state_ranks") if child_text(node, "state_ranks") is not None else None
        ),
        "attribute_ranks": (
            _child_int_list(node, "attribute_ranks")
            if child_text(node, "attribute_ranks") is not None
            else None
        ),
        "battle_commands": (
            _child_int_list(node, "battle_commands")
            if child_text(node, "battle_commands") is not None
            else None
        ),
        "skill_count": len(learnings),
        "skills": learnings,
    }


def _child_int_list(node: ET.Element, tag: str) -> list[int]:
    txt = child_text(node, tag)
    if not txt:
        return []
    return [int(tok) for tok in txt.split()]


def xml_enemy_action(node: ET.Element, fallback_id: int) -> dict:
    raw_id = node.attrib.get("id", "")
    action_id = int(raw_id) if raw_id.isdigit() else fallback_id
    return {
        "id": action_id,
        "kind": child_int(node, "kind"),
        "basic": child_int(node, "basic"),
        "skill_id": child_int(node, "skill_id"),
        "enemy_id": child_int(node, "enemy_id"),
        "condition_type": child_int(node, "condition_type"),
        "condition_param1": child_int(node, "condition_param1"),
        "condition_param2": child_int(node, "condition_param2"),
        "switch_id": child_int(node, "switch_id"),
        "switch_on": child_bool(node, "switch_on"),
        "switch_on_id": child_int(node, "switch_on_id"),
        "switch_off": child_bool(node, "switch_off"),
        "switch_off_id": child_int(node, "switch_off_id"),
        "rating": child_int(node, "rating"),
    }


def xml_enemy(node: ET.Element) -> dict:
    actions = [
        xml_enemy_action(act, idx + 1)
        for idx, act in enumerate(node.findall(".//EnemyAction"))
    ]
    return {
        "id": int(node.attrib["id"]),
        "name": child_text(node, "name") or "",
        "battler_name": child_text(node, "battler_name"),
        "battler_hue": child_int(node, "battler_hue"),
        "max_hp": child_int(node, "max_hp"),
        "max_sp": child_int(node, "max_sp"),
        "attack": child_int(node, "attack"),
        "defense": child_int(node, "defense"),
        "spirit": child_int(node, "spirit"),
        "agility": child_int(node, "agility"),
        "transparent": child_bool(node, "transparent"),
        "exp": child_int(node, "exp"),
        "gold": child_int(node, "gold"),
        "drop_id": child_int(node, "drop_id"),
        "drop_prob": child_int(node, "drop_prob"),
        "critical_hit": child_bool(node, "critical_hit"),
        "critical_hit_chance": child_int(node, "critical_hit_chance"),
        "miss": child_bool(node, "miss"),
        "levitate": child_bool(node, "levitate"),
        "state_ranks": _child_int_list(node, "state_ranks"),
        "attribute_ranks": _child_int_list(node, "attribute_ranks"),
        "action_count": len(actions),
        "actions": actions,
    }


def _child_bool_list(node: ET.Element, tag: str) -> list[bool]:
    txt = child_text(node, tag)
    if not txt:
        return []
    return [tok == "T" for tok in txt.split()]


def xml_troop(node: ET.Element) -> dict:
    members = []
    for idx, m in enumerate(node.findall(".//TroopMember")):
        raw_id = m.attrib.get("id", "")
        members.append({
            "id": int(raw_id) if raw_id.isdigit() else idx + 1,
            "enemy_id": child_int(m, "enemy_id"),
            "x": child_int(m, "x"),
            "y": child_int(m, "y"),
            "invisible": child_bool(m, "invisible"),
        })
    pages = []
    for idx, p in enumerate(node.findall(".//TroopPage")):
        raw_id = p.attrib.get("id", "")
        cond_node = p.find(".//TroopPageCondition")
        cond = None
        if cond_node is not None:
            flags_node = cond_node.find(".//TroopPageCondition_Flags")
            def flag(tag: str) -> bool:
                return bool(flags_node is not None and child_bool(flags_node, tag) is True)
            cond = {
                "switch_a": flag("switch_a"),
                "switch_b": flag("switch_b"),
                "variable": flag("variable"),
                "turn": flag("turn"),
                "fatigue": flag("fatigue"),
                "enemy_hp": flag("enemy_hp"),
                "actor_hp": flag("actor_hp"),
                "turn_enemy": flag("turn_enemy"),
                "turn_actor": flag("turn_actor"),
                "command_actor": flag("command_actor"),
                "switch_a_id": child_int(cond_node, "switch_a_id"),
                "switch_b_id": child_int(cond_node, "switch_b_id"),
                "variable_id": child_int(cond_node, "variable_id"),
                "variable_value": child_int(cond_node, "variable_value"),
                "turn_a": child_int(cond_node, "turn_a"),
                "turn_b": child_int(cond_node, "turn_b"),
                "fatigue_min": child_int(cond_node, "fatigue_min"),
                "fatigue_max": child_int(cond_node, "fatigue_max"),
                "enemy_id": child_int(cond_node, "enemy_id"),
                "enemy_hp_min": child_int(cond_node, "enemy_hp_min"),
                "enemy_hp_max": child_int(cond_node, "enemy_hp_max"),
                "actor_id": child_int(cond_node, "actor_id"),
                "actor_hp_min": child_int(cond_node, "actor_hp_min"),
                "actor_hp_max": child_int(cond_node, "actor_hp_max"),
                "turn_enemy_id": child_int(cond_node, "turn_enemy_id"),
                "turn_enemy_a": child_int(cond_node, "turn_enemy_a"),
                "turn_enemy_b": child_int(cond_node, "turn_enemy_b"),
                "turn_actor_id": child_int(cond_node, "turn_actor_id"),
                "turn_actor_a": child_int(cond_node, "turn_actor_a"),
                "turn_actor_b": child_int(cond_node, "turn_actor_b"),
                "command_actor_id": child_int(cond_node, "command_actor_id"),
                "command_id": child_int(cond_node, "command_id"),
            }
        cmds = []
        for cmd in p.findall(".//EventCommand"):
            cmds.append({
                "code": child_int(cmd, "code") or 0,
                "indent": child_int(cmd, "indent") or 0,
                "string": child_text(cmd, "string") or "",
                "parameters": _child_int_list(cmd, "parameters"),
            })
        pages.append({
            "id": int(raw_id) if raw_id.isdigit() else idx + 1,
            "condition": cond,
            "command_count": len(cmds),
            "commands": cmds,
        })
    return {
        "id": int(node.attrib["id"]),
        "name": child_text(node, "name") or "",
        "auto_alignment": child_bool(node, "auto_alignment"),
        "appear_randomly": child_bool(node, "appear_randomly"),
        "terrain_set": _child_bool_list(node, "terrain_set"),
        "member_count": len(members),
        "members": members,
        "page_count": len(pages),
        "pages": pages,
    }


def xml_state(node: ET.Element) -> dict:
    return {
        "id": int(node.attrib["id"]),
        "name": child_text(node, "name") or "",
        "state_type": child_int(node, "type"),
        "color": child_int(node, "color"),
        "priority": child_int(node, "priority"),
        "restriction": child_int(node, "restriction"),
        "a_rate": child_int(node, "a_rate"),
        "b_rate": child_int(node, "b_rate"),
        "c_rate": child_int(node, "c_rate"),
        "d_rate": child_int(node, "d_rate"),
        "e_rate": child_int(node, "e_rate"),
        "hold_turn": child_int(node, "hold_turn"),
        "auto_release_prob": child_int(node, "auto_release_prob"),
        "release_by_damage": child_int(node, "release_by_damage"),
        "affect_type": child_int(node, "affect_type"),
        "affect_attack": child_bool(node, "affect_attack"),
        "affect_defense": child_bool(node, "affect_defense"),
        "affect_spirit": child_bool(node, "affect_spirit"),
        "affect_agility": child_bool(node, "affect_agility"),
        "reduce_hit_ratio": child_int(node, "reduce_hit_ratio"),
        "avoid_attacks": child_bool(node, "avoid_attacks"),
        "reflect_magic": child_bool(node, "reflect_magic"),
        "cursed": child_bool(node, "cursed"),
        "battler_animation_id": child_int(node, "battler_animation_id"),
        "restrict_skill": child_bool(node, "restrict_skill"),
        "restrict_skill_level": child_int(node, "restrict_skill_level"),
        "restrict_magic": child_bool(node, "restrict_magic"),
        "restrict_magic_level": child_int(node, "restrict_magic_level"),
        "hp_change_type": child_int(node, "hp_change_type"),
        "sp_change_type": child_int(node, "sp_change_type"),
        "message_actor": child_text(node, "message_actor"),
        "message_enemy": child_text(node, "message_enemy"),
        "message_already": child_text(node, "message_already"),
        "message_affected": child_text(node, "message_affected"),
        "message_recovery": child_text(node, "message_recovery"),
        "hp_change_max": child_int(node, "hp_change_max"),
        "hp_change_val": child_int(node, "hp_change_val"),
        "hp_change_map_steps": child_int(node, "hp_change_map_steps"),
        "hp_change_map_val": child_int(node, "hp_change_map_val"),
        "sp_change_max": child_int(node, "sp_change_max"),
        "sp_change_val": child_int(node, "sp_change_val"),
        "sp_change_map_steps": child_int(node, "sp_change_map_steps"),
        "sp_change_map_val": child_int(node, "sp_change_map_val"),
    }


def xml_actor(node: ET.Element) -> dict:
    parameters = next(iter(node.iter("Parameters")), None)
    equipment = next(iter(node.iter("Equipment")), None)
    return {
        "id": int(node.attrib["id"]),
        "name": child_text(node, "name") or "",
        "title": child_text(node, "title"),
        "character": child_text(node, "character_name"),
        "character_index": child_int(node, "character_index"),
        "face": child_text(node, "face_name"),
        "face_index": child_int(node, "face_index"),
        "class_id": child_int(node, "class_id"),
        "initial_level": child_int(node, "initial_level"),
        "final_level": child_int(node, "final_level"),
        "parameters": (
            {
                "max_hp": child_ints(parameters, "maxhp"),
                "max_sp": child_ints(parameters, "maxsp"),
                "attack": child_ints(parameters, "attack"),
                "defense": child_ints(parameters, "defense"),
                "spirit": child_ints(parameters, "spirit"),
                "agility": child_ints(parameters, "agility"),
            }
            if parameters is not None
            else None
        ),
        "initial_equipment": (
            {
                "weapon_id": child_int(equipment, "weapon_id"),
                "shield_id": child_int(equipment, "shield_id"),
                "armor_id": child_int(equipment, "armor_id"),
                "helmet_id": child_int(equipment, "helmet_id"),
                "accessory_id": child_int(equipment, "accessory_id"),
            }
            if equipment is not None
            else None
        ),
        "skills": [
            {
                "id": int(skill.attrib["id"]) if skill.attrib.get("id", "").isdigit() else None,
                "level": child_int(skill, "level"),
                "skill_id": child_int(skill, "skill_id"),
            }
            for skill in node.iter("Learning")
        ],
    }


def xml_page(node: ET.Element) -> dict:
    condition = next(iter(node.iter("EventPageCondition")), None)
    flags = next(iter(node.iter("EventPageCondition_Flags")), None)

    def active(name: str) -> bool:
        return flags is not None and child_bool(flags, name) is True

    parsed_condition = None
    if condition is not None:
        parsed_condition = {
            "flags_present": flags is not None,
            "switch_a": active("switch_a"),
            "switch_a_id": child_int(condition, "switch_a_id") if active("switch_a") else None,
            "switch_b": active("switch_b"),
            "switch_b_id": child_int(condition, "switch_b_id") if active("switch_b") else None,
            "variable": active("variable"),
            "variable_id": child_int(condition, "variable_id") if active("variable") else None,
            "variable_value": child_int(condition, "variable_value") if active("variable") else None,
            "variable_comparison": child_int(condition, "compare_operator") if active("variable") else None,
            "item": active("item"),
            "item_id": child_int(condition, "item_id") if active("item") else None,
            "actor": active("actor"),
            "actor_id": child_int(condition, "actor_id") if active("actor") else None,
            "timer": active("timer"),
            "timer_sec": child_int(condition, "timer_sec") if active("timer") else None,
            "timer2": active("timer2"),
            "timer2_sec": child_int(condition, "timer2_sec") if active("timer2") else None,
        }

    route = next(iter(node.iter("MoveRoute")), None)
    parsed_route = None
    if route is not None:
        parsed_route = {
            "repeat": child_bool(route, "repeat"),
            "skippable": child_bool(route, "skippable"),
            "commands": [
                {
                    "code": child_int(command, "command_id"),
                    "parameter_string": child_text(command, "parameter_string"),
                    "parameter_a": child_int(command, "parameter_a"),
                    "parameter_b": child_int(command, "parameter_b"),
                    "parameter_c": child_int(command, "parameter_c"),
                }
                for command in route.iter("MoveCommand")
            ],
        }

    return {
        "id": int(node.attrib["id"]) if node.attrib.get("id", "").isdigit() else None,
        "condition": parsed_condition,
        "graphic": {
            "tile_id": child_int(node, "tile_id"),
            "character_name": child_text(node, "character_name"),
            "character_index": child_int(node, "character_index"),
            "character_direction": child_int(node, "character_direction"),
            "character_pattern": child_int(node, "character_pattern"),
            "translucent": child_bool(node, "translucent"),
        },
        "movement": {
            "move_type": child_int(node, "move_type"),
            "move_frequency": child_int(node, "move_frequency"),
            "move_speed": child_int(node, "move_speed"),
            "route": parsed_route,
        },
        "trigger": child_int(node, "trigger"),
        "layer": child_int(node, "layer"),
        "overlap_forbidden": child_bool(node, "overlap_forbidden"),
        "animation_type": child_int(node, "animation_type"),
        "commands": [
            {
                "code": child_int(command, "code"),
                "indent": child_int(command, "indent"),
                "text": command.findtext("string"),
                "parameters": command.findtext("parameters"),
            }
            for command in node.iter("EventCommand")
        ],
    }


def canonical_page(page: dict) -> dict:
    page = json.loads(json.dumps(page))
    for key in ("trigger", "layer", "animation_type"):
        value = page[key]
        page[key] = value.get("code") if isinstance(value, dict) else None
    for group, keys in (("graphic", ("character_direction",)), ("movement", ("move_type", "move_speed"))):
        for key in keys:
            value = page[group][key]
            page[group][key] = value.get("code") if isinstance(value, dict) else None
    condition = page.get("condition")
    if condition is not None and condition.get("variable_comparison") is not None:
        value = condition["variable_comparison"]
        condition["variable_comparison"] = value.get("code") if isinstance(value, dict) else None
    return page


def file_hashes(root: pathlib.Path) -> dict[str, str]:
    files = [root / name for name in ("RPG_RT.ini", "RPG_RT.ldb", "RPG_RT.lmt", "RPG_RT.exe")]
    files += sorted(root.glob("Map*.lmu"))
    return {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in files if path.is_file()}


def approval_failures(report: dict, mismatches: dict, before: dict, after: dict) -> list[str]:
    failures = []
    if report.get("status") != "ok":
        failures.append("semantic_status_not_ok")
    if report.get("diagnostics"):
        failures.append("semantic_diagnostics_present")
    if mismatches:
        failures.append("semantic_mismatches_present")
    if before != after:
        failures.append("source_hashes_changed")
    return failures


def compare_report_semantics(
    report: dict,
    expected_maps: list[dict],
    expected_actors: list[dict],
    expected_switches: list[dict],
    expected_variables: list[dict],
    expected_events: dict[tuple[int, int], dict],
    expected_items: list[dict] | None = None,
    expected_states: list[dict] | None = None,
    expected_attributes: list[dict] | None = None,
    expected_enemies: list[dict] | None = None,
    expected_troops: list[dict] | None = None,
    expected_classes: list[dict] | None = None,
) -> tuple[int, dict[str, int]]:
    mismatches: dict[str, int] = {}
    compared = 0

    def check(category: str, expected, actual) -> None:
        nonlocal compared
        compared += 1
        if expected != actual:
            mismatches[category] = mismatches.get(category, 0) + 1

    actual_maps = report.get("maps", [])
    check("maps.count", len(expected_maps), len(actual_maps))
    for expected, actual in zip(
        sorted(expected_maps, key=lambda item: item["id"]),
        sorted(actual_maps, key=lambda item: item["id"]),
    ):
        for field in ("id", "name", "parent_id", "source_type"):
            check(f"maps.{field}", expected[field], actual.get(field))

    actual_actors = report.get("actors", [])
    check("actors.count", len(expected_actors), len(actual_actors))
    actual_actor_by_id = {actor["id"]: actor for actor in actual_actors}
    for expected in expected_actors:
        actual = actual_actor_by_id.get(expected["id"], {})
        for field in expected:
            if field != "id":
                check(f"actors.{field}", expected[field], actual.get(field))

    for expected_entries, report_key in (
        (expected_switches, "switches"),
        (expected_variables, "variables"),
    ):
        actual_items = report.get(report_key, [])
        check(f"{report_key}.count", len(expected_entries), len(actual_items))
        actual_by_id = {item["id"]: item for item in actual_items}
        for expected in expected_entries:
            actual = actual_by_id.get(expected["id"], {})
            check(f"{report_key}.name", expected["name"], actual.get("name"))

    actual_events = {(event["map_id"], event["id"]): event for event in report.get("events", [])}
    check("events.count", len(expected_events), len(actual_events))
    for key, expected in expected_events.items():
        actual = actual_events.get(key, {})
        check("events.name", expected["name"], actual.get("name"))
        actual_pages = actual.get("page_details", [])
        check("events.pages", len(expected["pages"]), len(actual_pages))
        for expected_page, actual_page in zip(expected["pages"], actual_pages):
            for field, value in expected_page.items():
                if field != "commands":
                    check(f"pages.{field}", value, canonical_page(actual_page).get(field))
                    continue
                actual_commands = actual_page.get("commands", [])
                check("pages.commands.count", len(value), len(actual_commands))
                for expected_command, actual_command in zip(value, actual_commands):
                    for command_field, command_value in expected_command.items():
                        actual_value = actual_command.get(command_field)
                        if command_field == "text":
                            command_value = (
                                command_value if command_value and command_value.strip() else None
                            )
                            actual_value = (
                                actual_value if actual_value and actual_value.strip() else None
                            )
                        elif command_field == "parameters":
                            command_value = (
                                tuple(command_value.split())
                                if command_value and command_value.strip()
                                else None
                            )
                            actual_value = (
                                tuple(actual_value.split())
                                if actual_value and actual_value.strip()
                                else None
                            )
                        check(
                            f"pages.commands.{command_field}",
                            command_value,
                            actual_value,
                        )
    if expected_items is not None:
        actual_items = report.get("items", [])
        check("items.count", len(expected_items), len(actual_items))
        actual_item_by_id = {item["id"]: item for item in actual_items}
        for expected in expected_items:
            actual = actual_item_by_id.get(expected["id"], {})
            for field in expected:
                if field != "id":
                    check(f"items.{field}", expected[field], actual.get(field))
    if expected_states is not None:
        actual_states = report.get("states", [])
        check("states.count", len(expected_states), len(actual_states))
        actual_state_by_id = {state["id"]: state for state in actual_states}
        for expected in expected_states:
            actual = actual_state_by_id.get(expected["id"], {})
            for field in expected:
                if field != "id":
                    check(f"states.{field}", expected[field], actual.get(field))
    if expected_attributes is not None:
        actual_attrs = report.get("attributes", [])
        check("attributes.count", len(expected_attributes), len(actual_attrs))
        actual_attr_by_id = {attr["id"]: attr for attr in actual_attrs}
        for expected in expected_attributes:
            actual = actual_attr_by_id.get(expected["id"], {})
            for field in expected:
                if field != "id":
                    check(f"attributes.{field}", expected[field], actual.get(field))
    if expected_enemies is not None:
        actual_enemies = report.get("enemies", [])
        check("enemies.count", len(expected_enemies), len(actual_enemies))
        actual_enemy_by_id = {enemy["id"]: enemy for enemy in actual_enemies}
        for expected in expected_enemies:
            actual = actual_enemy_by_id.get(expected["id"], {})
            for field in expected:
                if field != "id":
                    check(f"enemies.{field}", expected[field], actual.get(field))
    if expected_troops is not None:
        actual_troops = report.get("troops", [])
        check("troops.count", len(expected_troops), len(actual_troops))
        actual_troop_by_id = {troop["id"]: troop for troop in actual_troops}
        for expected in expected_troops:
            actual = actual_troop_by_id.get(expected["id"], {})
            for field in expected:
                if field != "id":
                    check(f"troops.{field}", expected[field], actual.get(field))
    if expected_classes is not None:
        actual_classes = report.get("classes", [])
        check("classes.count", len(expected_classes), len(actual_classes))
        actual_class_by_id = {klass["id"]: klass for klass in actual_classes}
        for expected in expected_classes:
            actual = actual_class_by_id.get(expected["id"], {})
            for field in expected:
                if field != "id":
                    check(f"classes.{field}", expected[field], actual.get(field))
    return compared, mismatches


def run(project: pathlib.Path) -> int:
    project = project.resolve(strict=True)
    if not project.is_dir():
        raise SystemExit("project path must be a directory")
    for name in ("RPG_RT.ldb", "RPG_RT.lmt"):
        if not (project / name).is_file():
            raise SystemExit(f"required project file missing: {name}")

    home = pathlib.Path.home()
    env = os.environ.copy()
    env["PATH"] = str(home / ".cargo/bin") + os.pathsep + str(home / ".local/bin") + os.pathsep + env.get("PATH", "")
    env["LD_LIBRARY_PATH"] = str(home / ".local/lib") + (os.pathsep + env["LD_LIBRARY_PATH"] if env.get("LD_LIBRARY_PATH") else "")
    cargo = shutil.which("cargo", path=env["PATH"])
    lcf2xml = shutil.which("lcf2xml", path=env["PATH"])
    if cargo is None or lcf2xml is None:
        raise SystemExit("cargo and lcf2xml must be available")

    before = file_hashes(project)
    inspect = subprocess.run(
        [cargo, "run", "--quiet", "-p", "sgd-maker", "--", "inspect", str(project), "--json"],
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    if inspect.returncode != 0:
        raise SystemExit(f"sgd-maker inspect failed with exit {inspect.returncode}")
    report = json.loads(inspect.stdout)

    with tempfile.TemporaryDirectory(prefix="sgd-maker-lcf-qa-") as temp_name:
        temp = pathlib.Path(temp_name)
        lcf_names = ["RPG_RT.ldb", "RPG_RT.lmt", *[path.name for path in sorted(project.glob("Map*.lmu"))]]
        for name in lcf_names:
            shutil.copyfile(project / name, temp / name)
        convert = subprocess.run(
            [lcf2xml, "--2k3", *lcf_names], cwd=temp, capture_output=True, text=True, env=env, check=False
        )
        if convert.returncode != 0:
            raise SystemExit(f"lcf2xml failed with exit {convert.returncode}")

        lmt = ET.parse(temp / "RPG_RT.emt").getroot()
        expected_maps = []
        for node in lmt.iter("MapInfo"):
            if node.attrib.get("id", "").isdigit():
                expected_maps.append(
                    {
                        "id": int(node.attrib["id"]),
                        "name": child_text(node, "name") or "",
                        "parent_id": child_int(node, "parent_map"),
                        "source_type": child_int(node, "type"),
                    }
                )

        database = ET.parse(temp / "RPG_RT.edb").getroot()
        expected_actors = [xml_actor(actor) for actor in database.iter("Actor") if actor.attrib.get("id", "").isdigit()]
        expected_switches = [
            {"id": int(item.attrib["id"]), "name": child_text(item, "name")}
            for item in database.iter("Switch")
            if item.attrib.get("id", "").isdigit()
        ]
        expected_variables = [
            {"id": int(item.attrib["id"]), "name": child_text(item, "name")}
            for item in database.iter("Variable")
            if item.attrib.get("id", "").isdigit()
        ]
        expected_items = [
            xml_item(item) for item in database.iter("Item") if item.attrib.get("id", "").isdigit()
        ]
        expected_states = [
            xml_state(state) for state in database.iter("State") if state.attrib.get("id", "").isdigit()
        ]
        expected_attributes = [
            xml_attribute(attr) for attr in database.iter("Attribute") if attr.attrib.get("id", "").isdigit()
        ]
        expected_enemies = [
            xml_enemy(enemy) for enemy in database.iter("Enemy") if enemy.attrib.get("id", "").isdigit()
        ]
        expected_troops = [
            xml_troop(troop) for troop in database.iter("Troop") if troop.attrib.get("id", "").isdigit()
        ]
        expected_classes = [
            xml_class(klass) for klass in database.iter("Class") if klass.attrib.get("id", "").isdigit()
        ]

        expected_events = {}
        for map_file in sorted(project.glob("Map*.lmu")):
            map_id = int(map_file.stem[3:])
            xml_map = ET.parse(temp / f"{map_file.stem}.emu").getroot()
            for event in xml_map.iter("Event"):
                if event.attrib.get("id", "").isdigit():
                    expected_events[(map_id, int(event.attrib["id"]))] = {
                        "name": child_text(event, "name") or "",
                        "pages": [xml_page(page) for page in event.iter("EventPage")],
                    }
        compared, mismatches = compare_report_semantics(
            report,
            expected_maps,
            expected_actors,
            expected_switches,
            expected_variables,
            expected_events,
            expected_items=expected_items,
            expected_states=expected_states,
            expected_attributes=expected_attributes,
            expected_enemies=expected_enemies,
            expected_troops=expected_troops,
            expected_classes=expected_classes,
        )

    after = file_hashes(project)
    approval = approval_failures(report, mismatches, before, after)
    result = {
        "status": "pass" if not approval else "fail",
        "liblcf_xml_conversion_exit": convert.returncode,
        "inspected_maps": len(report.get("maps", [])),
        "inspected_actors": len(report.get("actors", [])),
        "inspected_classes": len(report.get("classes", [])),
        "inspected_switches": len(report.get("switches", [])),
        "inspected_variables": len(report.get("variables", [])),
        "inspected_items": len(report.get("items", [])),
        "inspected_states": len(report.get("states", [])),
        "inspected_attributes": len(report.get("attributes", [])),
        "inspected_events": len(report.get("events", [])),
        "compared_values": compared,
        "mismatch_counts": mismatches,
        "diagnostic_codes": [item.get("code") for item in report.get("diagnostics", [])],
        "approval_failures": approval,
        "source_files_hashed": len(before),
        "source_hashes_unchanged": before == after,
    }
    print(json.dumps(result, ensure_ascii=False, sort_keys=True))
    return 0 if result["status"] == "pass" else 1


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 scripts/qa_lcf_semantics.py PROJECT_DIR")
    raise SystemExit(run(pathlib.Path(sys.argv[1])))
