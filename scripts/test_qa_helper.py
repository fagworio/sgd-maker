import pathlib
import tempfile
import unittest

from qa_helper import (
    build_gate_report,
    canonical_proposal_sha256,
    prepare_disposable_qa_workspace,
    sha256_file,
    validate_disposable_marker,
)


class QaHelperTests(unittest.TestCase):
    def test_prepare_and_validate_disposable_workspace(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            base = tmp_path / "base-fixture"
            base.mkdir()
            (base / "RPG_RT.ldb").write_bytes(b"synthetic-ldb")
            experiments = tmp_path / "experiments"

            dirs = prepare_disposable_qa_workspace(
                "unit-test-cycle",
                base_fixture=base,
                experiments_root=experiments,
            )
            marker = validate_disposable_marker(dirs["project"])
            self.assertEqual(marker["format"], "sgd-maker-disposable-copy-v1")
            self.assertEqual(
                sha256_file(dirs["project"] / "RPG_RT.ldb"),
                sha256_file(base / "RPG_RT.ldb"),
            )

    def test_canonical_proposal_sha256_is_order_independent(self):
        a = {"kind": "item", "proposal": {"b": 2, "a": 1}}
        b = {"proposal": {"a": 1, "b": 2}, "kind": "item"}
        self.assertEqual(canonical_proposal_sha256(a), canonical_proposal_sha256(b))
        self.assertTrue(canonical_proposal_sha256(a).startswith("sha256:"))

    def test_build_gate_report_requires_all_checks_passing(self):
        passing = build_gate_report(
            "R10.08-A.1",
            [("lcf2xml", True, "85 items"), ("undo", True, "hash matched")],
        )
        self.assertEqual(passing["status"], "pass")

        failing = build_gate_report(
            "R10.08-A.1",
            [("window_opened", True, "ok"), ("runtime_effect", False, "not observed")],
        )
        self.assertEqual(failing["status"], "fail")


if __name__ == "__main__":
    unittest.main()
