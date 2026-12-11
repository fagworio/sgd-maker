import unittest

from qa_lcf_semantics import approval_failures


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


if __name__ == "__main__":
    unittest.main()
