import json
import tempfile
import unittest
from pathlib import Path

from qa_runner_reporting import (
    classify_comparison,
    validate_helper_request,
    validate_helper_response,
    validate_report_destination,
    write_json_report,
)


class QaRunnerReportingTests(unittest.TestCase):
    def test_comparison_states_distinguish_partial_empty_divergence_and_integrity(self):
        common = {"compared": 8, "unknown": 2, "divergences": 0, "inputs_unchanged": True}
        self.assertEqual(classify_comparison(complete=True, **common), "PARTIAL")
        self.assertEqual(
            classify_comparison(
                complete=True,
                compared=10,
                unknown=0,
                divergences=0,
                inputs_unchanged=True,
            ),
            "PASS",
        )
        self.assertEqual(
            classify_comparison(
                complete=True,
                compared=0,
                unknown=10,
                divergences=0,
                inputs_unchanged=True,
            ),
            "NO_COMPARABLE_EDGES",
        )
        self.assertEqual(classify_comparison(complete=True, compared=8, unknown=0, divergences=1, inputs_unchanged=True), "DIVERGENCE")
        self.assertEqual(classify_comparison(complete=True, compared=8, unknown=0, divergences=0, inputs_unchanged=False), "INTEGRITY_FAILURE")
        self.assertEqual(classify_comparison(complete=False, compared=1, unknown=0, divergences=0, inputs_unchanged=True), "INCOMPLETE")

    def test_helper_request_rejects_missing_identity_and_invalid_runtime_values(self):
        valid = {
            "schema_version": 1,
            "case_id": "floor-east",
            "project": "/tmp/project",
            "map_id": 2,
            "from": {"x": 1, "y": 1},
            "direction": "right",
            "switches": {"1": True},
            "variables": {"100": 1},
        }
        validate_helper_request(valid)
        for update in (
            {"schema_version": 2},
            {"schema_version": True},
            {"case_id": ""},
            {"direction": "diagonal"},
            {"direction": []},
            {"map_id": True},
            {"switches": {"1": 1}},
            {"variables": {"0": 1}},
            {"variables": {"1": 2**31}},
            {"from": {"x": -1, "y": 1}},
        ):
            invalid = valid | update
            with self.subTest(update=update), self.assertRaises(ValueError):
                validate_helper_request(invalid)

    def test_helper_response_rejects_identity_status_and_coordinate_contract_errors(self):
        valid = {
            "schema_version": 1,
            "case_id": "floor-east",
            "engine_commit": "abc",
            "status": "PASSABLE",
            "to": {"x": 2, "y": 1},
            "move_accepted": True,
        }
        validate_helper_response(valid, case_id="floor-east", engine_commit="abc")
        for update in (
            {"schema_version": 2},
            {"schema_version": True},
            {"case_id": "other"},
            {"engine_commit": "unknown"},
            {"status": "UNKNOWN"},
            {"status": []},
            {"to": {"x": True, "y": 1}},
            {"move_accepted": 1},
        ):
            invalid = valid | update
            with self.subTest(update=update), self.assertRaises(ValueError):
                validate_helper_response(invalid, case_id="floor-east", engine_commit="abc")

    def test_report_output_is_exclusive_and_refuses_project_or_workspace_paths(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            workspace = root / "workspace"
            workspace.mkdir()
            project = root / "project"
            project.mkdir()
            (project / "RPG_RT.ini").write_text("", encoding="utf-8")
            nested = project / "reports"
            nested.mkdir()
            with self.assertRaises(ValueError):
                validate_report_destination(nested / "report.json", protected_projects=(project,), workspace=workspace)
            with self.assertRaises(ValueError):
                validate_report_destination(workspace / "report.json", workspace=workspace)
            with self.assertRaises(ValueError):
                validate_report_destination(root / "report.txt", workspace=workspace)
            safe = root / "safe.json"
            write_json_report({"ok": True}, safe, workspace=workspace)
            self.assertEqual(json.loads(safe.read_text(encoding="utf-8")), {"ok": True})
            with self.assertRaises(ValueError):
                write_json_report({"overwrite": True}, safe, workspace=workspace)
            alias = root / "alias.json"
            alias.symlink_to(safe)
            with self.assertRaises(ValueError):
                validate_report_destination(alias, workspace=workspace)


if __name__ == "__main__":
    unittest.main()
