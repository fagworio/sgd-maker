import json
import pathlib
import unittest

import jsonschema

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
SCHEMAS_DIR = REPO_ROOT / "plugins/sgd-maker-ai-studio/schemas"


class StateSchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.proposal_schema = json.loads(
            (SCHEMAS_DIR / "proposal-v1.schema.json").read_text(encoding="utf-8")
        )
        cls.changeset_schema = json.loads(
            (SCHEMAS_DIR / "changeset-v1.schema.json").read_text(encoding="utf-8")
        )

    def _valid_proposal(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "kind": "state",
            "title": "Create Bleed state",
            "summary": "Create Bleed state",
            "evidence": [],
            "assumptions": [],
            "open_questions": [],
            "status": "draft",
            "human_review_required": True,
            "proposal": {
                "action": "create",
                "creation": {
                    "new_state_id": 11,
                    "name": "Bleed",
                    "encoding": "ascii",
                    "state_type": 0,
                    "color": 5,
                    "priority": 65,
                    "hp_change_type": 0,
                    "hp_change_val": 15,
                    "default_profile": "rpgmaker2003-steam-1.1.2.1-state-v1",
                },
                "database_references": [],
            },
        }

    def _valid_changeset(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "proposal_sha256": "sha256:2222222222222222222222222222222222222222222222222222222222222222",
            "human_approval_required": True,
            "operations": [
                {
                    "operation": "database.state.create",
                    "new_state_id": 11,
                    "name": "Bleed",
                    "encoding": "ascii",
                    "state_type": 0,
                    "color": 5,
                    "priority": 65,
                    "hp_change_type": 0,
                    "hp_change_val": 15,
                }
            ],
        }

    def test_valid_state_proposal_and_changeset_pass(self) -> None:
        jsonschema.validate(self._valid_proposal(), self.proposal_schema)
        jsonschema.validate(self._valid_changeset(), self.changeset_schema)

    def test_state_schemas_reject_invalid_types_unknown_properties_and_missing_required(self) -> None:
        # Invalid types
        bad_prop = self._valid_proposal()
        bad_prop["proposal"]["creation"]["hp_change_val"] = "fifteen"
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_prop, self.proposal_schema)

        bad_cs = self._valid_changeset()
        bad_cs["operations"][0]["new_state_id"] = "eleven"
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_cs, self.changeset_schema)

        # Unknown properties (additionalProperties: false)
        extra_prop = self._valid_proposal()
        extra_prop["proposal"]["creation"]["unexpected_field"] = 123
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(extra_prop, self.proposal_schema)

        extra_cs = self._valid_changeset()
        extra_cs["operations"][0]["unexpected_field"] = True
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(extra_cs, self.changeset_schema)

        # Missing required fields
        missing_prop = self._valid_proposal()
        del missing_prop["kind"]
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(missing_prop, self.proposal_schema)

        missing_cs = self._valid_changeset()
        del missing_cs["operations"][0]["name"]
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(missing_cs, self.changeset_schema)


class AttributeSchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.proposal_schema = json.loads(
            (SCHEMAS_DIR / "proposal-v1.schema.json").read_text(encoding="utf-8")
        )
        cls.changeset_schema = json.loads(
            (SCHEMAS_DIR / "changeset-v1.schema.json").read_text(encoding="utf-8")
        )

    def _valid_proposal(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "kind": "attribute",
            "title": "Create Arcane attribute",
            "summary": "Create Arcane attribute",
            "evidence": [],
            "assumptions": [],
            "open_questions": [],
            "status": "draft",
            "human_review_required": True,
            "proposal": {
                "action": "create",
                "creation": {
                    "new_attribute_id": 18,
                    "name": "Arcane",
                    "encoding": "ascii",
                    "attribute_type": "magical",
                    "a_rate": 250,
                    "b_rate": 175,
                    "c_rate": 120,
                    "d_rate": 60,
                    "e_rate": 10,
                    "default_profile": "rpgmaker2003-steam-1.1.2.1-attribute-v1",
                },
                "database_references": [],
            },
        }

    def _valid_changeset(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "proposal_sha256": "sha256:2222222222222222222222222222222222222222222222222222222222222222",
            "human_approval_required": True,
            "operations": [
                {
                    "operation": "database.attribute.create",
                    "new_attribute_id": 18,
                    "name": "Arcane",
                    "encoding": "ascii",
                    "attribute_type": "magical",
                    "a_rate": 250,
                }
            ],
        }

    def test_valid_attribute_proposal_and_changeset_pass(self) -> None:
        jsonschema.validate(self._valid_proposal(), self.proposal_schema)
        jsonschema.validate(self._valid_changeset(), self.changeset_schema)

    def test_attribute_schemas_reject_invalid_types_unknown_props_and_missing_required(self) -> None:
        bad_prop = self._valid_proposal()
        bad_prop["proposal"]["creation"]["a_rate"] = 1001
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_prop, self.proposal_schema)

        extra_cs = self._valid_changeset()
        extra_cs["operations"][0]["unexpected_field"] = 1
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(extra_cs, self.changeset_schema)

        missing_cs = self._valid_changeset()
        del missing_cs["operations"][0]["attribute_type"]
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(missing_cs, self.changeset_schema)


class EnemySchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.proposal_schema = json.loads(
            (SCHEMAS_DIR / "proposal-v1.schema.json").read_text(encoding="utf-8")
        )
        cls.changeset_schema = json.loads(
            (SCHEMAS_DIR / "changeset-v1.schema.json").read_text(encoding="utf-8")
        )

    def _valid_proposal(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "kind": "enemy",
            "title": "Create enemy",
            "summary": "Create synthetic enemy",
            "evidence": [],
            "assumptions": [],
            "open_questions": [],
            "status": "draft",
            "human_review_required": True,
            "proposal": {
                "action": "create",
                "creation": {
                    "new_enemy_id": 116,
                    "name": "IronSlimeQA",
                    "encoding": "ascii",
                    "battler_name": "Slime",
                    "max_hp": 120,
                    "max_sp": 10,
                    "attack": 30,
                    "defense": 18,
                    "spirit": 10,
                    "agility": 22,
                    "state_ranks": [2, 1],
                    "attribute_ranks": [0, 2],
                    "actions": [
                        {"kind": 0, "basic": 0, "condition_type": 0, "rating": 50}
                    ],
                    "default_profile": "rpgmaker2003-steam-1.1.2.1-enemy-v1",
                },
                "database_references": [],
            },
        }

    def _valid_changeset(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "proposal_sha256": "sha256:2222222222222222222222222222222222222222222222222222222222222222",
            "human_approval_required": True,
            "operations": [
                {
                    "operation": "database.enemy.create",
                    "new_enemy_id": 116,
                    "name": "IronSlimeQA",
                    "encoding": "ascii",
                    "battler_name": "Slime",
                    "max_hp": 120,
                    "actions": [{"kind": 0, "basic": 0, "rating": 50}],
                }
            ],
        }

    def test_valid_enemy_proposal_and_changeset_pass(self) -> None:
        jsonschema.validate(self._valid_proposal(), self.proposal_schema)
        jsonschema.validate(self._valid_changeset(), self.changeset_schema)

    def test_enemy_schemas_reject_invalid_types_unknown_props_and_missing_required(self) -> None:
        bad_prop = self._valid_proposal()
        bad_prop["proposal"]["creation"]["max_hp"] = 0
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_prop, self.proposal_schema)

        bad_rank = self._valid_proposal()
        bad_rank["proposal"]["creation"]["state_ranks"] = [5]
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_rank, self.proposal_schema)

        extra_cs = self._valid_changeset()
        extra_cs["operations"][0]["unexpected_field"] = 1
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(extra_cs, self.changeset_schema)

        missing_cs = self._valid_changeset()
        del missing_cs["operations"][0]["new_enemy_id"]
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(missing_cs, self.changeset_schema)


class ClassSchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.proposal_schema = json.loads(
            (SCHEMAS_DIR / "proposal-v1.schema.json").read_text(encoding="utf-8")
        )
        cls.changeset_schema = json.loads(
            (SCHEMAS_DIR / "changeset-v1.schema.json").read_text(encoding="utf-8")
        )

    def _valid_proposal(self) -> dict:
        curve = [100] * 99
        return {
            "contract_version": "1.0",
            "project_id": "sha256:" + "0" * 64,
            "project_revision": "sha256:" + "1" * 64,
            "kind": "class",
            "title": "Create class",
            "summary": "Create one test class",
            "evidence": [],
            "assumptions": [],
            "open_questions": [],
            "status": "draft",
            "human_review_required": True,
            "proposal": {
                "action": "create",
                "creation": {
                    "new_class_id": 19,
                    "name": "ClassQA",
                    "encoding": "ascii",
                    "parameter_curves": {
                        "max_hp": curve,
                        "max_sp": [0] * 99,
                        "attack": curve,
                        "defense": curve,
                        "spirit": curve,
                        "agility": curve,
                    },
                    "default_profile": "rpgmaker2003-steam-1.1.2.1-class-v1",
                },
                "database_references": [],
            },
        }

    def _valid_changeset(self) -> dict:
        creation = self._valid_proposal()["proposal"]["creation"]
        return {
            "contract_version": "1.0",
            "project_id": "sha256:" + "0" * 64,
            "project_revision": "sha256:" + "1" * 64,
            "proposal_sha256": "sha256:" + "2" * 64,
            "human_approval_required": True,
            "operations": [
                {
                    "operation": "database.class.create",
                    **{k: v for k, v in creation.items() if k != "default_profile"},
                    "default_profile": creation["default_profile"],
                    "existing_class_count": 18,
                    "preservation_verified": True,
                }
            ],
        }

    def test_valid_class_proposal_and_changeset_pass(self) -> None:
        jsonschema.validate(self._valid_proposal(), self.proposal_schema)
        jsonschema.validate(self._valid_changeset(), self.changeset_schema)

    def test_class_schemas_reject_invalid_curves_unknown_fields_and_missing_fields(self) -> None:
        bad_curve = self._valid_proposal()
        bad_curve["proposal"]["creation"]["parameter_curves"]["attack"] = [0] * 98
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_curve, self.proposal_schema)

        extra_cs = self._valid_changeset()
        extra_cs["operations"][0]["unexpected_field"] = True
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(extra_cs, self.changeset_schema)

        missing_cs = self._valid_changeset()
        del missing_cs["operations"][0]["parameter_curves"]
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(missing_cs, self.changeset_schema)


class TroopSchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.proposal_schema = json.loads(
            (SCHEMAS_DIR / "proposal-v1.schema.json").read_text(encoding="utf-8")
        )
        cls.changeset_schema = json.loads(
            (SCHEMAS_DIR / "changeset-v1.schema.json").read_text(encoding="utf-8")
        )

    def _valid_proposal(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "kind": "troop",
            "title": "Create troop",
            "summary": "Create synthetic troop",
            "evidence": [],
            "assumptions": [],
            "open_questions": [],
            "status": "draft",
            "human_review_required": True,
            "proposal": {
                "action": "create",
                "creation": {
                    "new_troop_id": 89,
                    "name": "AmbushQA",
                    "encoding": "ascii",
                    "members": [
                        {"enemy_id": 1, "x": 120, "y": 100, "invisible": False}
                    ],
                    "terrain_set": [True, False],
                    "pages": [
                        {
                            "condition": {"turn": True, "turn_a": 0, "turn_b": 0},
                            "commands": [
                                {"kind": "show_message", "lines": ["Ambush!"]},
                                {"kind": "control_switches", "switch_id": 1, "value": True},
                            ],
                        }
                    ],
                    "default_profile": "rpgmaker2003-steam-1.1.2.1-troop-v1",
                },
                "database_references": [],
            },
        }

    def _valid_changeset(self) -> dict:
        return {
            "contract_version": "1.0",
            "project_id": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "project_revision": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "proposal_sha256": "sha256:2222222222222222222222222222222222222222222222222222222222222222",
            "human_approval_required": True,
            "operations": [
                {
                    "operation": "database.troop.create",
                    "new_troop_id": 89,
                    "name": "AmbushQA",
                    "encoding": "ascii",
                    "members": [{"enemy_id": 1, "x": 120, "y": 100}],
                }
            ],
        }

    def test_valid_troop_proposal_and_changeset_pass(self) -> None:
        jsonschema.validate(self._valid_proposal(), self.proposal_schema)
        jsonschema.validate(self._valid_changeset(), self.changeset_schema)

    def test_troop_schemas_reject_invalid_bounds_commands_and_missing_required(self) -> None:
        bad_pos = self._valid_proposal()
        bad_pos["proposal"]["creation"]["members"][0]["x"] = 321
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_pos, self.proposal_schema)

        bad_cmd = self._valid_proposal()
        bad_cmd["proposal"]["creation"]["pages"][0]["commands"][0] = {"kind": "call_common_event"}
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(bad_cmd, self.proposal_schema)

        extra_cs = self._valid_changeset()
        extra_cs["operations"][0]["unexpected_field"] = 1
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(extra_cs, self.changeset_schema)

        missing_cs = self._valid_changeset()
        del missing_cs["operations"][0]["members"]
        with self.assertRaises(jsonschema.ValidationError):
            jsonschema.validate(missing_cs, self.changeset_schema)


if __name__ == "__main__":
    unittest.main()
