#!/usr/bin/env python3
"""Unit tests for scripts/verify_matrix_coherence.py covering all failure and transition modes."""

from __future__ import annotations

import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from verify_matrix_coherence import check_coherence


def make_fixture(tmp: Path, *, md09_status: str = "IN_PROGRESS", all_labs_pass: bool = False) -> tuple[Path, Path]:
    docs = tmp / "docs"
    exp = tmp / "exp"
    (exp / "out" / "captures").mkdir(parents=True)
    docs.mkdir(parents=True)

    prod_bytes = b"PROD_ROM_BYTES"
    qa_bytes = b"QA_ROM_BYTES"
    cap_bytes = b"PNG_BYTES"
    (exp / "out" / "rom_prod_verified.bin").write_bytes(prod_bytes)
    (exp / "out" / "rom_qa_verified.bin").write_bytes(qa_bytes)
    (exp / "out" / "captures" / "cap.png").write_bytes(cap_bytes)

    prod_sha = hashlib.sha256(prod_bytes).hexdigest()
    qa_sha = hashlib.sha256(qa_bytes).hexdigest()
    cap_sha = hashlib.sha256(cap_bytes).hexdigest()

    (docs / "RM2K3_MENU_COMPATIBILITY_MATRIX.json").write_text(json.dumps({
        "entries": [{"id": "MENU.09", "status": "PARTIAL"}]
    }))
    (docs / "RM2K3_MENU_COMPATIBILITY_MATRIX.md").write_text(
        "| `MENU.09` | a | b | c | d | e | `PARTIAL` |\n"
    )
    (docs / "MD09_BATTLE_UI_DIFFERENTIAL.json").write_text(json.dumps({
        "menu_09_status": "PARTIAL"
    }))
    (docs / "MD09_02_RECONCILIATION.json").write_text(json.dumps({
        "gaps": [{"id": "LAB-L", "status": "PASS"}]
    }))
    labs = {
        f"LAB-{ch}": (
            {"status": "PASS", "receipt": f"qa-receipt-{ch}", "revision": "deadbeef"}
            if (all_labs_pass or ch == "L")
            else {"status": "BLOCKED"}
        )
        for ch in "ABCDEFGHIJKL"
    }
    (docs / "MD09_LAB_RESULTS.json").write_text(json.dumps({"labs": labs}))
    (docs / "MD09_ANIMATION_COMPATIBILITY_MATRIX.json").write_text(json.dumps({
        "items": [{"id": "ANIM.01", "feature": "f", "parser": "VERIFIED", "ir": "VERIFIED", "compiler": "VERIFIED", "runtime": "PARTIAL"}]
    }))
    (docs / "MD09_TEST_GATE_REPORT.json").write_text(json.dumps({
        "gates": {
            "lab_l_second_fixture": {"status": "PASS"},
            "deterministic_prod_builds_x2": {"status": "PASS", "sha256": prod_sha},
            "qa_clean_build": {"status": "PASS", "sha256": qa_sha},
        },
        "captures": {"cap.png": cap_sha},
    }))
    (docs / "ROADMAP_CONSOLIDADO.md").write_text(
        f"| MD09.02 (`{md09_status}`) | Compilador | Evidência |\n"
    )
    return docs, exp


class VerifyMatrixCoherenceTests(unittest.TestCase):
    def test_structural_ci_and_local_artifacts_pass(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td))
            errors_ci, _ = check_coherence(docs, exp, verify_local_artifacts=False)
            self.assertEqual(errors_ci, [])
            errors_local, summary = check_coherence(docs, exp, verify_local_artifacts=True)
            self.assertEqual(errors_local, [])
            self.assertEqual(summary["verified_local_artifacts"], 3)

    def test_missing_field_and_contradictory_status(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td))
            (docs / "MD09_BATTLE_UI_DIFFERENTIAL.json").write_text("{}")
            errors, _ = check_coherence(docs, exp)
            self.assertTrue(any("MENU.09 missing required field" in e for e in errors))

            (docs / "MD09_BATTLE_UI_DIFFERENTIAL.json").write_text('{"menu_09_status": "VERIFIED"}')
            errors, _ = check_coherence(docs, exp)
            self.assertTrue(any("MENU.09 mismatch" in e for e in errors))

    def test_stale_or_swapped_local_hash_fails_in_local_mode(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td))
            (exp / "out" / "rom_prod_verified.bin").write_bytes(b"DIFFERENT_ROM")
            errors_ci, _ = check_coherence(docs, exp, verify_local_artifacts=False)
            self.assertEqual(errors_ci, [])
            errors_local, _ = check_coherence(docs, exp, verify_local_artifacts=True)
            self.assertTrue(any("Hash mismatch for deterministic_prod_builds_x2" in e for e in errors_local))

    def test_annotated_capture_hash_is_verified_by_sha_prefix(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td))
            report_path = docs / "MD09_TEST_GATE_REPORT.json"
            report = json.loads(report_path.read_text())
            cap_sha = report["captures"]["cap.png"]
            report["captures"]["cap.png"] = f"{cap_sha} (QA ROM and frame note)"
            report_path.write_text(json.dumps(report))

            errors, summary = check_coherence(docs, exp, verify_local_artifacts=True)
            self.assertEqual(errors, [])
            self.assertEqual(summary["verified_local_artifacts"], 3)

    def test_missing_lab_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td))
            data = json.loads((docs / "MD09_LAB_RESULTS.json").read_text())
            del data["labs"]["LAB-C"]
            (docs / "MD09_LAB_RESULTS.json").write_text(json.dumps(data))
            errors, _ = check_coherence(docs, exp)
            self.assertTrue(any("missing required labs" in e and "LAB-C" in e for e in errors))

    def test_premature_done_fails_and_legitimate_done_passes(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td), md09_status="DONE", all_labs_pass=False)
            errors, _ = check_coherence(docs, exp)
            self.assertTrue(any("Premature MD09.02 DONE" in e for e in errors))

        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td), md09_status="DONE", all_labs_pass=True)
            errors, summary = check_coherence(docs, exp)
            self.assertEqual(errors, [])
            self.assertEqual(summary["md09_02"], "DONE")

    def test_missing_capture_artifact_fails_in_local_mode(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td), md09_status="DONE", all_labs_pass=True)
            (exp / "out" / "captures" / "cap.png").unlink()
            errors_local, _ = check_coherence(docs, exp, verify_local_artifacts=True)
            self.assertTrue(any("Missing local capture artifact" in e for e in errors_local))

    def test_done_without_lab_receipts_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            docs, exp = make_fixture(Path(td), md09_status="DONE", all_labs_pass=True)
            data = json.loads((docs / "MD09_LAB_RESULTS.json").read_text())
            data["labs"]["LAB-A"] = {"status": "PASS"}
            (docs / "MD09_LAB_RESULTS.json").write_text(json.dumps(data))
            errors, _ = check_coherence(docs, exp)
            self.assertTrue(any("missing receipt/evidence or revision" in e and "LAB-A" in e for e in errors))


if __name__ == "__main__":
    unittest.main()
