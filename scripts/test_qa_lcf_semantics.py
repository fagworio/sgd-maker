import copy
import unittest
import xml.etree.ElementTree as ET

from qa_lcf_semantics import (
    approval_failures,
    compare_report_semantics,
    xml_attribute,
    xml_class,
    xml_enemy,
    xml_item,
    xml_page,
    xml_state,
    xml_troop,
)


def _sample_xml_page(switch_a: str = "F", tile_id: str | None = None) -> ET.Element:
    tile_xml = f"<tile_id>{tile_id}</tile_id>" if tile_id is not None else ""
    return ET.fromstring(
        f"""
        <EventPage id="0001">
          <condition>
            <EventPageCondition>
              <flags>
                <EventPageCondition_Flags>
                  <switch_a>{switch_a}</switch_a>
                  <switch_b>F</switch_b>
                  <variable>F</variable>
                  <item>F</item>
                  <actor>F</actor>
                  <timer>F</timer>
                  <timer2>F</timer2>
                </EventPageCondition_Flags>
              </flags>
              <switch_a_id>1</switch_a_id>
              <switch_b_id>1</switch_b_id>
              <variable_id>1</variable_id>
              <variable_value>0</variable_value>
              <compare_operator>0</compare_operator>
              <item_id>1</item_id>
              <actor_id>1</actor_id>
              <timer_sec>0</timer_sec>
              <timer2_sec>0</timer2_sec>
            </EventPageCondition>
          </condition>
          {tile_xml}
          <character_name>Actor1</character_name>
          <character_index>0</character_index>
          <character_direction>2</character_direction>
          <character_pattern>1</character_pattern>
          <translucent>F</translucent>
          <move_type>0</move_type>
          <move_frequency>3</move_frequency>
          <move_speed>3</move_speed>
          <move_route>
            <MoveRoute>
              <repeat>T</repeat>
              <skippable>F</skippable>
              <move_commands />
            </MoveRoute>
          </move_route>
          <trigger>0</trigger>
          <layer>1</layer>
          <overlap_forbidden>F</overlap_forbidden>
          <animation_type>0</animation_type>
          <event_commands />
        </EventPage>
        """
    )


def _matching_actual_page() -> dict:
    return {
        "id": 1,
        "condition": {
            "flags_present": True,
            "switch_a": False,
            "switch_a_id": None,
            "switch_b": False,
            "switch_b_id": None,
            "variable": False,
            "variable_id": None,
            "variable_value": None,
            "variable_comparison": None,
            "item": False,
            "item_id": None,
            "actor": False,
            "actor_id": None,
            "timer": False,
            "timer_sec": None,
            "timer2": False,
            "timer2_sec": None,
        },
        "graphic": {
            "tile_id": None,
            "character_name": "Actor1",
            "character_index": 0,
            "character_direction": {"code": 2},
            "character_pattern": 1,
            "translucent": False,
        },
        "movement": {
            "move_type": {"code": 0},
            "move_frequency": 3,
            "move_speed": {"code": 3},
            "route": {"repeat": True, "skippable": False, "commands": []},
        },
        "trigger": {"code": 0},
        "layer": {"code": 1},
        "overlap_forbidden": False,
        "animation_type": {"code": 0},
        "commands": [],
    }


def _baseline_fixture_data():
    expected_maps = [{"id": 1, "name": "World", "parent_id": 0, "source_type": 1}]
    expected_actors = [
        {
            "id": 1,
            "name": "Brian",
            "title": "Hero",
            "character_name": "Actor1",
            "character_index": 0,
            "initial_level": 1,
            "final_level": 99,
            "battler_animation_id": 1,
            "equipment": {
                "weapon_id": 0,
                "shield_id": 0,
                "armor_id": 0,
                "helmet_id": 0,
                "accessory_id": 0,
            },
            "skills": [],
        }
    ]
    expected_switches = [{"id": 1, "name": "Started"}]
    expected_variables = [{"id": 1, "name": "Counter"}]
    expected_events = {(1, 1): {"name": "NPC", "pages": [xml_page(_sample_xml_page())]}}
    report = {
        "status": "ok",
        "diagnostics": [],
        "maps": copy.deepcopy(expected_maps),
        "actors": copy.deepcopy(expected_actors),
        "switches": copy.deepcopy(expected_switches),
        "variables": copy.deepcopy(expected_variables),
        "events": [
            {
                "map_id": 1,
                "id": 1,
                "name": "NPC",
                "page_details": [_matching_actual_page()],
            }
        ],
    }
    return (
        report,
        expected_maps,
        expected_actors,
        expected_switches,
        expected_variables,
        expected_events,
    )


class ApprovalPolicyTests(unittest.TestCase):
    def test_clean_report_without_mismatches_or_source_changes_passes(self):
        self.assertEqual(
            approval_failures({"status": "ok", "diagnostics": []}, {}, {"a": "x"}, {"a": "x"}),
            [],
        )

    def test_warning_or_error_diagnostic_prevents_pass(self):
        for severity in ("warning", "error"):
            with self.subTest(severity=severity):
                report = {
                    "status": "partial" if severity == "warning" else "error",
                    "diagnostics": [{"severity": severity}],
                }
                failures = approval_failures(report, {}, {}, {})
                self.assertIn("semantic_status_not_ok", failures)
                self.assertIn("semantic_diagnostics_present", failures)

    def test_mismatches_and_hash_changes_prevent_pass(self):
        failures = approval_failures(
            {"status": "ok", "diagnostics": []},
            {"actors.name": 1},
            {"a": "old"},
            {"a": "new"},
        )
        self.assertIn("semantic_mismatches_present", failures)
        self.assertIn("source_hashes_changed", failures)

    def test_matching_page_condition_and_graphic_pass_without_mismatches(self):
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events
        )
        self.assertEqual(mismatches, {})

    def test_negative_condition_mismatch_is_detected(self):
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        report["events"][0]["page_details"][0]["condition"]["switch_a"] = True
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events
        )
        self.assertEqual(mismatches, {"pages.condition": 1})

    def test_negative_graphic_tile_id_mismatch_is_detected(self):
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        report["events"][0]["page_details"][0]["graphic"]["tile_id"] = 10000
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events
        )
        self.assertEqual(mismatches, {"pages.graphic": 1})

    def test_negative_database_actor_name_mismatch_is_detected(self):
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        report["actors"][0]["name"] = "Tampered"
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events
        )
        self.assertEqual(mismatches, {"actors.name": 1})

    def test_class_semantics_compare_parameters_flags_and_learning_records(self):
        curve = " ".join(str(value) for value in range(1, 100))
        class_node = ET.fromstring(
            f"""
            <Class id="0001"><name>ScoutQA</name><two_weapon>F</two_weapon>
              <lock_equipment>F</lock_equipment><auto_battle>F</auto_battle>
              <super_guard>T</super_guard>
              <parameters><Parameters><maxhp>{curve}</maxhp><maxsp>{curve}</maxsp>
                <attack>{curve}</attack><defense>{curve}</defense>
                <spirit>{curve}</spirit><agility>{curve}</agility></Parameters></parameters>
              <exp_base>1</exp_base><exp_inflation>677</exp_inflation><exp_correction>-5</exp_correction>
              <skills><Learning id="0001"><level>5</level><skill_id>1</skill_id></Learning></skills>
              <state_ranks>2</state_ranks><attribute_ranks>1</attribute_ranks>
              <battle_commands>1 3 4 5 0 -1 0</battle_commands>
            </Class>
            """
        )
        expected_class = xml_class(class_node)
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        report["classes"] = [copy.deepcopy(expected_class)]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_classes=[expected_class]
        )
        self.assertEqual(mismatches, {})

        report["classes"][0]["super_guard"] = False
        report["classes"][0]["skills"][0]["skill_id"] = 2
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_classes=[expected_class]
        )
        self.assertEqual(mismatches, {"classes.super_guard": 1, "classes.skills": 1})

    def test_weapon_semantics_pass_and_negative_mismatches_are_detected(self):
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        item_xml = ET.fromstring(
            """
            <Item id="0001">
              <name>Bronze Sword</name>
              <type>1</type>
              <price>120</price>
              <atk_points1>18</atk_points1>
              <def_points1>-2</def_points1>
              <spi_points1>0</spi_points1>
              <agi_points1>3</agi_points1>
              <two_handed>T</two_handed>
              <sp_cost>0</sp_cost>
              <hit>90</hit>
              <critical_hit>10</critical_hit>
              <animation_id>1</animation_id>
              <state_chance>0</state_chance>
              <actor_set>T F</actor_set>
              <class_set>T</class_set>
              <state_set>F</state_set>
            </Item>
            """
        )
        expected_items = [xml_item(item_xml)]
        report["items"] = [
            {
                "id": 1,
                "name": "Bronze Sword",
                "item_type": 1,
                "price": 120,
                "atk_points1": 18,
                "def_points1": -2,
                "spi_points1": 0,
                "agi_points1": 3,
                "two_handed": True,
                "sp_cost": 0,
                "hit": 90,
                "critical_hit": 10,
                "animation_id": 1,
                "state_chance": 0,
                "prevent_critical": None,
                "raise_evasion": None,
                "half_sp_cost": None,
                "no_terrain_damage": None,
                "cursed": None,
                "reverse_state_effect": None,
                "actor_set": [True, False],
                "class_set": [True],
                "state_set": [False],
                "attribute_set": None,
            }
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_items=expected_items
        )
        self.assertEqual(mismatches, {})

        for field, bad_value in (
            ("atk_points1", 99),
            ("two_handed", False),
            ("animation_id", 2),
            ("actor_set", [False, True]),
        ):
            tampered = copy.deepcopy(report)
            tampered["items"][0][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_items=expected_items
            )
            self.assertEqual(bad_mismatches, {f"items.{field}": 1})

    def test_protective_equipment_semantics_and_negative_mismatches(self):
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        armor_xml = ET.fromstring(
            """
            <Item id="0003">
              <name>Steel Plate</name>
              <type>3</type>
              <price>450</price>
              <atk_points1>0</atk_points1>
              <def_points1>22</def_points1>
              <spi_points1>4</spi_points1>
              <agi_points1>-4</agi_points1>
              <two_handed>F</two_handed>
              <sp_cost>0</sp_cost>
              <hit>90</hit>
              <critical_hit>0</critical_hit>
              <animation_id>1</animation_id>
              <state_chance>50</state_chance>
              <prevent_critical>T</prevent_critical>
              <raise_evasion>F</raise_evasion>
              <half_sp_cost>T</half_sp_cost>
              <no_terrain_damage>T</no_terrain_damage>
              <cursed>F</cursed>
              <reverse_state_effect>T</reverse_state_effect>
              <actor_set>T</actor_set>
              <class_set></class_set>
              <state_set>F T</state_set>
              <attribute_set>T</attribute_set>
            </Item>
            """
        )
        expected_items = [xml_item(armor_xml)]
        report["items"] = [
            {
                "id": 3,
                "name": "Steel Plate",
                "item_type": 3,
                "price": 450,
                "atk_points1": 0,
                "def_points1": 22,
                "spi_points1": 4,
                "agi_points1": -4,
                "two_handed": False,
                "sp_cost": 0,
                "hit": 90,
                "critical_hit": 0,
                "animation_id": 1,
                "state_chance": 50,
                "prevent_critical": True,
                "raise_evasion": False,
                "half_sp_cost": True,
                "no_terrain_damage": True,
                "cursed": False,
                "reverse_state_effect": True,
                "actor_set": [True],
                "class_set": None,
                "state_set": [False, True],
                "attribute_set": [True],
            }
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_items=expected_items
        )
        self.assertEqual(mismatches, {})

        for field, bad_value in (
            ("def_points1", 10),
            ("prevent_critical", False),
            ("half_sp_cost", False),
            ("no_terrain_damage", False),
            ("reverse_state_effect", False),
            ("state_set", [True, False]),
            ("attribute_set", [False]),
        ):
            tampered = copy.deepcopy(report)
            tampered["items"][0][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_items=expected_items
            )
            self.assertEqual(bad_mismatches, {f"items.{field}": 1})

    def test_book_and_material_semantics_and_negative_mismatches(self):
        report, maps, actors, switches, variables, events = _baseline_fixture_data()
        book_xml = ET.fromstring(
            """
            <Item id="0006">
              <name>Tome of Spark</name>
              <type>7</type>
              <price>100</price>
              <uses>1</uses>
              <skill_id>1</skill_id>
              <two_handed>F</two_handed>
              <prevent_critical>F</prevent_critical>
              <raise_evasion>F</raise_evasion>
              <half_sp_cost>F</half_sp_cost>
              <no_terrain_damage>F</no_terrain_damage>
              <cursed>F</cursed>
              <reverse_state_effect>F</reverse_state_effect>
              <actor_set>T</actor_set>
              <class_set></class_set>
              <state_set></state_set>
              <attribute_set></attribute_set>
            </Item>
            """
        )
        material_xml = ET.fromstring(
            """
            <Item id="0007">
              <name>Vitality Herb</name>
              <type>8</type>
              <price>200</price>
              <uses>1</uses>
              <max_hp_points>30</max_hp_points>
              <max_sp_points>10</max_sp_points>
              <atk_points2>5</atk_points2>
              <def_points2>4</def_points2>
              <spi_points2>3</spi_points2>
              <agi_points2>2</agi_points2>
              <two_handed>F</two_handed>
              <prevent_critical>F</prevent_critical>
              <raise_evasion>F</raise_evasion>
              <half_sp_cost>F</half_sp_cost>
              <no_terrain_damage>F</no_terrain_damage>
              <cursed>F</cursed>
              <reverse_state_effect>F</reverse_state_effect>
              <actor_set>T</actor_set>
              <class_set></class_set>
              <state_set></state_set>
              <attribute_set></attribute_set>
            </Item>
            """
        )
        expected_items = [xml_item(book_xml), xml_item(material_xml)]
        report["items"] = [
            {
                "id": 6,
                "name": "Tome of Spark",
                "item_type": 7,
                "price": 100,
                "uses": 1,
                "skill_id": 1,
                "two_handed": False,
                "prevent_critical": False,
                "raise_evasion": False,
                "half_sp_cost": False,
                "no_terrain_damage": False,
                "cursed": False,
                "reverse_state_effect": False,
                "actor_set": [True],
                "class_set": None,
                "state_set": None,
                "attribute_set": None,
            },
            {
                "id": 7,
                "name": "Vitality Herb",
                "item_type": 8,
                "price": 200,
                "uses": 1,
                "max_hp_points": 30,
                "max_sp_points": 10,
                "atk_points2": 5,
                "def_points2": 4,
                "spi_points2": 3,
                "agi_points2": 2,
                "two_handed": False,
                "prevent_critical": False,
                "raise_evasion": False,
                "half_sp_cost": False,
                "no_terrain_damage": False,
                "cursed": False,
                "reverse_state_effect": False,
                "actor_set": [True],
                "class_set": None,
                "state_set": None,
                "attribute_set": None,
            },
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_items=expected_items
        )
        self.assertEqual(mismatches, {})

        for idx, field, bad_value in (
            (0, "skill_id", 99),
            (0, "uses", 3),
            (1, "max_hp_points", 999),
            (1, "atk_points2", -10),
        ):
            tampered = copy.deepcopy(report)
            tampered["items"][idx][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_items=expected_items
            )
            self.assertEqual(bad_mismatches, {f"items.{field}": 1})

    def test_special_and_switch_items_validate_and_detect_semantic_tampering(self) -> None:
        report = {
            "actors": [],
            "switches": [],
            "variables": [],
            "maps": [],
            "items": [],
        }
        maps = []
        actors = []
        switches = []
        variables = []
        events = {}
        special_xml = ET.fromstring(
            """
            <Item id="0008">
              <name>Scroll of Spark</name>
              <type>9</type>
              <price>150</price>
              <uses>1</uses>
              <using_message>1</using_message>
              <skill_id>1</skill_id>
              <two_handed>F</two_handed>
              <prevent_critical>F</prevent_critical>
              <raise_evasion>F</raise_evasion>
              <half_sp_cost>F</half_sp_cost>
              <no_terrain_damage>F</no_terrain_damage>
              <cursed>F</cursed>
              <reverse_state_effect>F</reverse_state_effect>
              <actor_set>T</actor_set>
              <class_set></class_set>
              <state_set></state_set>
              <attribute_set></attribute_set>
            </Item>
            """
        )
        switch_xml = ET.fromstring(
            """
            <Item id="0009">
              <name>Signal Beacon</name>
              <type>10</type>
              <price>100</price>
              <uses>1</uses>
              <switch_id>1</switch_id>
              <occasion_field2>T</occasion_field2>
              <occasion_battle>F</occasion_battle>
              <two_handed>F</two_handed>
              <prevent_critical>F</prevent_critical>
              <raise_evasion>F</raise_evasion>
              <half_sp_cost>F</half_sp_cost>
              <no_terrain_damage>F</no_terrain_damage>
              <cursed>F</cursed>
              <reverse_state_effect>F</reverse_state_effect>
              <actor_set></actor_set>
              <class_set></class_set>
              <state_set></state_set>
              <attribute_set></attribute_set>
            </Item>
            """
        )
        expected_items = [xml_item(special_xml), xml_item(switch_xml)]
        report["items"] = [
            {
                "id": 8,
                "name": "Scroll of Spark",
                "item_type": 9,
                "price": 150,
                "uses": 1,
                "using_message": 1,
                "skill_id": 1,
                "two_handed": False,
                "prevent_critical": False,
                "raise_evasion": False,
                "half_sp_cost": False,
                "no_terrain_damage": False,
                "cursed": False,
                "reverse_state_effect": False,
                "actor_set": [True],
                "class_set": None,
                "state_set": None,
                "attribute_set": None,
            },
            {
                "id": 9,
                "name": "Signal Beacon",
                "item_type": 10,
                "price": 100,
                "uses": 1,
                "switch_id": 1,
                "occasion_field": True,
                "occasion_battle": False,
                "two_handed": False,
                "prevent_critical": False,
                "raise_evasion": False,
                "half_sp_cost": False,
                "no_terrain_damage": False,
                "cursed": False,
                "reverse_state_effect": False,
                "actor_set": None,
                "class_set": None,
                "state_set": None,
                "attribute_set": None,
            },
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_items=expected_items
        )
        self.assertEqual(mismatches, {})

        for idx, field, bad_value in (
            (0, "skill_id", 99),
            (0, "uses", 4),
            (1, "switch_id", 88),
            (1, "occasion_field", False),
        ):
            tampered = copy.deepcopy(report)
            tampered["items"][idx][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_items=expected_items
            )
            self.assertEqual(bad_mismatches, {f"items.{field}": 1})

    def test_state_semantics_and_negative_mismatches(self) -> None:
        report = {
            "actors": [],
            "switches": [],
            "variables": [],
            "maps": [],
            "items": [],
            "states": [],
        }
        maps = []
        actors = []
        switches = []
        variables = []
        events = {}
        state_xml = ET.fromstring(
            """
            <State id="0002">
              <name>Bleed</name>
              <type>0</type>
              <color>5</color>
              <priority>50</priority>
              <restriction>0</restriction>
              <a_rate>100</a_rate>
              <b_rate>80</b_rate>
              <c_rate>60</c_rate>
              <d_rate>30</d_rate>
              <e_rate>0</e_rate>
              <hold_turn>0</hold_turn>
              <auto_release_prob>0</auto_release_prob>
              <release_by_damage>0</release_by_damage>
              <affect_type>2</affect_type>
              <affect_attack>F</affect_attack>
              <affect_defense>T</affect_defense>
              <affect_spirit>F</affect_spirit>
              <affect_agility>F</affect_agility>
              <reduce_hit_ratio>100</reduce_hit_ratio>
              <avoid_attacks>F</avoid_attacks>
              <reflect_magic>F</reflect_magic>
              <cursed>F</cursed>
              <battler_animation_id>100</battler_animation_id>
              <restrict_skill>F</restrict_skill>
              <restrict_skill_level>0</restrict_skill_level>
              <restrict_magic>F</restrict_magic>
              <restrict_magic_level>0</restrict_magic_level>
              <hp_change_type>0</hp_change_type>
              <sp_change_type>0</sp_change_type>
              <message_actor />
              <message_enemy />
              <message_already />
              <message_affected />
              <message_recovery />
              <hp_change_max>0</hp_change_max>
              <hp_change_val>15</hp_change_val>
              <hp_change_map_steps>0</hp_change_map_steps>
              <hp_change_map_val>0</hp_change_map_val>
              <sp_change_max>0</sp_change_max>
              <sp_change_val>0</sp_change_val>
              <sp_change_map_steps>0</sp_change_map_steps>
              <sp_change_map_val>0</sp_change_map_val>
            </State>
            """
        )
        expected_states = [xml_state(state_xml)]
        report["states"] = [
            {
                "id": 2,
                "name": "Bleed",
                "state_type": 0,
                "color": 5,
                "priority": 50,
                "restriction": 0,
                "a_rate": 100,
                "b_rate": 80,
                "c_rate": 60,
                "d_rate": 30,
                "e_rate": 0,
                "hold_turn": 0,
                "auto_release_prob": 0,
                "release_by_damage": 0,
                "affect_type": 2,
                "affect_attack": False,
                "affect_defense": True,
                "affect_spirit": False,
                "affect_agility": False,
                "reduce_hit_ratio": 100,
                "avoid_attacks": False,
                "reflect_magic": False,
                "cursed": False,
                "battler_animation_id": 100,
                "restrict_skill": False,
                "restrict_skill_level": 0,
                "restrict_magic": False,
                "restrict_magic_level": 0,
                "hp_change_type": 0,
                "sp_change_type": 0,
                "message_actor": None,
                "message_enemy": None,
                "message_already": None,
                "message_affected": None,
                "message_recovery": None,
                "hp_change_max": 0,
                "hp_change_val": 15,
                "hp_change_map_steps": 0,
                "hp_change_map_val": 0,
                "sp_change_max": 0,
                "sp_change_val": 0,
                "sp_change_map_steps": 0,
                "sp_change_map_val": 0,
            }
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_states=expected_states
        )
        self.assertEqual(mismatches, {})

        for field, bad_value in (
            ("state_type", 1),
            ("affect_defense", False),
            ("hp_change_val", 99),
            ("priority", 10),
        ):
            tampered = copy.deepcopy(report)
            tampered["states"][0][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_states=expected_states
            )
            self.assertEqual(bad_mismatches, {f"states.{field}": 1})

    def test_attribute_semantics_and_negative_mismatches(self) -> None:
        report = {
            "actors": [],
            "switches": [],
            "variables": [],
            "maps": [],
            "items": [],
            "states": [],
            "attributes": [],
        }
        maps = []
        actors = []
        switches = []
        variables = []
        events = {}
        attr_xml = ET.fromstring(
            """
            <Attribute id="0001">
              <name>Slash</name>
              <type>0</type>
              <a_rate>150</a_rate>
              <b_rate>125</b_rate>
              <c_rate>100</c_rate>
              <d_rate>75</d_rate>
              <e_rate>50</e_rate>
            </Attribute>
            """
        )
        expected_attributes = [xml_attribute(attr_xml)]
        report["attributes"] = [
            {
                "id": 1,
                "name": "Slash",
                "attribute_type": 0,
                "a_rate": 150,
                "b_rate": 125,
                "c_rate": 100,
                "d_rate": 75,
                "e_rate": 50,
            }
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_attributes=expected_attributes
        )
        self.assertEqual(mismatches, {})

        for field, bad_value in (
            ("attribute_type", 1),
            ("a_rate", 300),
            ("c_rate", 200),
            ("e_rate", 10),
        ):
            tampered = copy.deepcopy(report)
            tampered["attributes"][0][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_attributes=expected_attributes
            )
            self.assertEqual(bad_mismatches, {f"attributes.{field}": 1})

    def test_enemy_semantics_and_negative_mismatches(self) -> None:
        report = {
            "actors": [],
            "switches": [],
            "variables": [],
            "maps": [],
            "items": [],
            "states": [],
            "attributes": [],
            "enemies": [],
        }
        maps = []
        actors = []
        switches = []
        variables = []
        events = {}
        enemy_xml = ET.fromstring(
            """
            <Enemy id="0001">
              <name>SynthSlime</name>
              <battler_name>SynthMonster</battler_name>
              <battler_hue>0</battler_hue>
              <max_hp>120</max_hp>
              <max_sp>10</max_sp>
              <attack>30</attack>
              <defense>18</defense>
              <spirit>10</spirit>
              <agility>22</agility>
              <transparent>F</transparent>
              <exp>40</exp>
              <gold>25</gold>
              <drop_id>1</drop_id>
              <drop_prob>50</drop_prob>
              <critical_hit>T</critical_hit>
              <critical_hit_chance>20</critical_hit_chance>
              <miss>F</miss>
              <levitate>T</levitate>
              <state_ranks>1 2</state_ranks>
              <attribute_ranks>0 2</attribute_ranks>
              <actions>
                <EnemyAction id="0001">
                  <kind>1</kind>
                  <basic>0</basic>
                  <skill_id>1</skill_id>
                  <enemy_id>1</enemy_id>
                  <condition_type>0</condition_type>
                  <condition_param1>0</condition_param1>
                  <condition_param2>0</condition_param2>
                  <switch_id>1</switch_id>
                  <switch_on>F</switch_on>
                  <switch_on_id>1</switch_on_id>
                  <switch_off>F</switch_off>
                  <switch_off_id>1</switch_off_id>
                  <rating>70</rating>
                </EnemyAction>
              </actions>
            </Enemy>
            """
        )
        expected_enemies = [xml_enemy(enemy_xml)]
        report["enemies"] = [
            {
                "id": 1,
                "name": "SynthSlime",
                "battler_name": "SynthMonster",
                "battler_hue": 0,
                "max_hp": 120,
                "max_sp": 10,
                "attack": 30,
                "defense": 18,
                "spirit": 10,
                "agility": 22,
                "transparent": False,
                "exp": 40,
                "gold": 25,
                "drop_id": 1,
                "drop_prob": 50,
                "critical_hit": True,
                "critical_hit_chance": 20,
                "miss": False,
                "levitate": True,
                "state_ranks": [1, 2],
                "attribute_ranks": [0, 2],
                "action_count": 1,
                "actions": [
                    {
                        "id": 1,
                        "kind": 1,
                        "basic": 0,
                        "skill_id": 1,
                        "enemy_id": 1,
                        "condition_type": 0,
                        "condition_param1": 0,
                        "condition_param2": 0,
                        "switch_id": 1,
                        "switch_on": False,
                        "switch_on_id": 1,
                        "switch_off": False,
                        "switch_off_id": 1,
                        "rating": 70,
                    }
                ],
            }
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_enemies=expected_enemies
        )
        self.assertEqual(mismatches, {})

        for field, bad_value in (
            ("max_hp", 999),
            ("levitate", False),
            ("drop_id", 2),
            ("state_ranks", [2, 2]),
        ):
            tampered = copy.deepcopy(report)
            tampered["enemies"][0][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_enemies=expected_enemies
            )
            self.assertEqual(bad_mismatches, {f"enemies.{field}": 1})

    def test_troop_semantics_and_negative_mismatches(self) -> None:
        report = {
            "actors": [],
            "switches": [],
            "variables": [],
            "maps": [],
            "items": [],
            "states": [],
            "attributes": [],
            "enemies": [],
            "troops": [],
        }
        maps = []
        actors = []
        switches = []
        variables = []
        events = {}
        troop_xml = ET.fromstring(
            """
            <Troop id="0001">
              <name>SynthTroop1</name>
              <auto_alignment>F</auto_alignment>
              <appear_randomly>F</appear_randomly>
              <terrain_set>T F</terrain_set>
              <members>
                <TroopMember id="0001">
                  <enemy_id>1</enemy_id>
                  <x>120</x>
                  <y>100</y>
                  <invisible>F</invisible>
                </TroopMember>
              </members>
              <pages>
                <TroopPage id="0001">
                  <condition>
                    <TroopPageCondition>
                      <flags>
                        <TroopPageCondition_Flags>
                          <switch_a>F</switch_a><switch_b>F</switch_b><variable>F</variable>
                          <turn>T</turn><fatigue>F</fatigue><enemy_hp>F</enemy_hp>
                          <actor_hp>F</actor_hp><turn_enemy>F</turn_enemy><turn_actor>F</turn_actor>
                          <command_actor>F</command_actor>
                        </TroopPageCondition_Flags>
                      </flags>
                      <switch_a_id>1</switch_a_id><switch_b_id>1</switch_b_id>
                      <variable_id>1</variable_id><variable_value>0</variable_value>
                      <turn_a>0</turn_a><turn_b>0</turn_b>
                      <fatigue_min>0</fatigue_min><fatigue_max>100</fatigue_max>
                      <enemy_id>0</enemy_id><enemy_hp_min>0</enemy_hp_min><enemy_hp_max>100</enemy_hp_max>
                      <actor_id>1</actor_id><actor_hp_min>0</actor_hp_min><actor_hp_max>100</actor_hp_max>
                      <turn_enemy_id>0</turn_enemy_id><turn_enemy_a>0</turn_enemy_a><turn_enemy_b>0</turn_enemy_b>
                      <turn_actor_id>1</turn_actor_id><turn_actor_a>0</turn_actor_a><turn_actor_b>0</turn_actor_b>
                      <command_actor_id>1</command_actor_id><command_id>1</command_id>
                    </TroopPageCondition>
                  </condition>
                  <event_commands>
                    <EventCommand><code >0</code><indent>0</indent><string></string><parameters></parameters></EventCommand>
                  </event_commands>
                </TroopPage>
              </pages>
            </Troop>
            """
        )
        expected_troops = [xml_troop(troop_xml)]
        report["troops"] = [
            {
                "id": 1,
                "name": "SynthTroop1",
                "auto_alignment": False,
                "appear_randomly": False,
                "terrain_set": [True, False],
                "member_count": 1,
                "members": [{"id": 1, "enemy_id": 1, "x": 120, "y": 100, "invisible": False}],
                "page_count": 1,
                "pages": [
                    {
                        "id": 1,
                        "condition": {
                            "switch_a": False, "switch_b": False, "variable": False,
                            "turn": True, "fatigue": False, "enemy_hp": False,
                            "actor_hp": False, "turn_enemy": False, "turn_actor": False,
                            "command_actor": False,
                            "switch_a_id": 1, "switch_b_id": 1,
                            "variable_id": 1, "variable_value": 0,
                            "turn_a": 0, "turn_b": 0,
                            "fatigue_min": 0, "fatigue_max": 100,
                            "enemy_id": 0, "enemy_hp_min": 0, "enemy_hp_max": 100,
                            "actor_id": 1, "actor_hp_min": 0, "actor_hp_max": 100,
                            "turn_enemy_id": 0, "turn_enemy_a": 0, "turn_enemy_b": 0,
                            "turn_actor_id": 1, "turn_actor_a": 0, "turn_actor_b": 0,
                            "command_actor_id": 1, "command_id": 1,
                        },
                        "command_count": 1,
                        "commands": [{"code": 0, "indent": 0, "string": "", "parameters": []}],
                    }
                ],
            }
        ]
        _, mismatches = compare_report_semantics(
            report, maps, actors, switches, variables, events, expected_troops=expected_troops
        )
        self.assertEqual(mismatches, {})

        for field, bad_value in (
            ("name", "WrongTroop"),
            ("terrain_set", [False, False]),
            ("members", [{"id": 1, "enemy_id": 1, "x": 99, "y": 100, "invisible": False}]),
        ):
            tampered = copy.deepcopy(report)
            tampered["troops"][0][field] = bad_value
            _, bad_mismatches = compare_report_semantics(
                tampered, maps, actors, switches, variables, events, expected_troops=expected_troops
            )
            self.assertEqual(bad_mismatches, {f"troops.{field}": 1})


if __name__ == "__main__":
    unittest.main()
