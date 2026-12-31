#!/usr/bin/env python3
"""Automated coherence gate across RM2K3 menu/animation matrices, roadmap, labs and MD09 reports.

Separates structural CI verification (default) from full local artifact hash verification
(--verify-local-artifacts), and validates MD09.02 status transitions against LAB-A..L evidence.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REQUIRED_LABS = [f"LAB-{ch}" for ch in "ABCDEFGHIJKL"]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def parse_reported_sha256(value: object) -> str | None:
    """Read a SHA-256 at the start of a report value, allowing trailing evidence notes."""
    if not isinstance(value, str):
        return None
    match = re.match(r"^([0-9a-f]{64})(?=$|[\s(])", value)
    return match.group(1) if match else None


def parse_active_md09_02_status(roadmap_text: str) -> str | None:
    """Parse the active MD09.02 status from the roadmap status table row (not historical prose)."""
    m = re.search(r"^\|\s*MD09\.02\s*\(`([A-Z_]+)`\)\s*\|", roadmap_text, re.MULTILINE)
    if m:
        return m.group(1)
    m = re.search(r"`MD09\.02\s+([A-Z_]+)`", roadmap_text)
    return m.group(1) if m else None


def check_coherence(
    docs_dir: Path,
    experiment_dir: Path | None = None,
    verify_local_artifacts: bool = False,
) -> tuple[list[str], dict[str, object]]:
    errors: list[str] = []

    menu_json = json.loads((docs_dir / "RM2K3_MENU_COMPATIBILITY_MATRIX.json").read_text())
    menu_md = (docs_dir / "RM2K3_MENU_COMPATIBILITY_MATRIX.md").read_text()
    battle_diff = json.loads((docs_dir / "MD09_BATTLE_UI_DIFFERENTIAL.json").read_text())
    reconcil = json.loads((docs_dir / "MD09_02_RECONCILIATION.json").read_text())
    lab_res = json.loads((docs_dir / "MD09_LAB_RESULTS.json").read_text())
    anim_matrix = json.loads((docs_dir / "MD09_ANIMATION_COMPATIBILITY_MATRIX.json").read_text())
    gate_report = json.loads((docs_dir / "MD09_TEST_GATE_REPORT.json").read_text())
    roadmap = (docs_dir / "ROADMAP_CONSOLIDADO.md").read_text()

    # 1. MENU.09 must be non-null and agree across JSON, Markdown, and MD09_BATTLE_UI_DIFFERENTIAL.json
    json_menu09 = next(
        (m.get("status") for m in menu_json.get("entries", []) if m.get("id") == "MENU.09"),
        None,
    )
    m = re.search(
        r"\|\s*`MENU\.09`\s*\|[^|]+\|[^|]+\|[^|]+\|[^|]+\|[^|]+\|\s*`([^`]+)`\s*\|",
        menu_md,
    )
    md_menu09 = m.group(1) if m else None
    diff_menu09 = battle_diff.get("menu_09_status")

    if not json_menu09 or not md_menu09 or not diff_menu09:
        errors.append(
            f"MENU.09 missing required field: JSON={json_menu09!r}, MD={md_menu09!r}, DIFF={diff_menu09!r}"
        )
    elif not (json_menu09 == md_menu09 == diff_menu09):
        errors.append(
            f"MENU.09 mismatch: JSON={json_menu09!r}, MD={md_menu09!r}, DIFF={diff_menu09!r}"
        )

    # 2. LAB-L must be non-null and agree across RECONCILIATION, LAB_RESULTS and TEST_GATE_REPORT
    rec_lab_l = next(
        (g.get("status") for g in reconcil.get("gaps", []) if g.get("id") == "LAB-L"),
        None,
    )
    labs = lab_res.get("labs", {})
    res_lab_l = labs.get("LAB-L", {}).get("status") if isinstance(labs, dict) else None
    gate_lab_l = gate_report.get("gates", {}).get("lab_l_second_fixture", {}).get("status")
    if not rec_lab_l or not res_lab_l or not gate_lab_l:
        errors.append(
            f"LAB-L missing required field: REC={rec_lab_l!r}, LAB={res_lab_l!r}, GATE={gate_lab_l!r}"
        )
    elif not (rec_lab_l == res_lab_l == gate_lab_l):
        errors.append(
            f"LAB-L mismatch: RECONCILIATION={rec_lab_l!r}, LAB_RESULTS={res_lab_l!r}, GATE={gate_lab_l!r}"
        )

    # 3. All required LAB-A..L entries must be present with explicit status
    missing_labs = [lid for lid in REQUIRED_LABS if not isinstance(labs.get(lid), dict) or not labs[lid].get("status")]
    if missing_labs:
        errors.append(f"MD09_LAB_RESULTS.json missing required labs: {missing_labs}")
    all_labs_pass = not missing_labs and all(labs[lid].get("status") == "PASS" for lid in REQUIRED_LABS)

    # 4. Animation compatibility matrix must have non-empty items and valid fields
    items = anim_matrix.get("items", [])
    if not items:
        errors.append("MD09_ANIMATION_COMPATIBILITY_MATRIX.json has no items")
    for it in items:
        for req in ("id", "feature", "parser", "ir", "compiler", "runtime"):
            if not it.get(req):
                errors.append(f"MD09_ANIMATION_COMPATIBILITY_MATRIX item {it.get('id')} missing {req}")

    # 5. Roadmap active MD09.02 status must match LAB-A..L evidence (prevents premature DONE)
    md09_02_status = parse_active_md09_02_status(roadmap)
    if not md09_02_status:
        errors.append("ROADMAP_CONSOLIDADO.md missing active MD09.02 status row")
    elif md09_02_status == "DONE":
        if not all_labs_pass:
            non_pass = [lid for lid in REQUIRED_LABS if not isinstance(labs.get(lid), dict) or labs[lid].get("status") != "PASS"]
            errors.append(f"Premature MD09.02 DONE in ROADMAP_CONSOLIDADO.md while labs not PASS: {non_pass}")
        else:
            missing_receipts = [
                lid for lid in REQUIRED_LABS
                if not (labs[lid].get("receipt") or labs[lid].get("evidence"))
                or not labs[lid].get("revision")
            ]
            if missing_receipts:
                errors.append(
                    f"Premature MD09.02 DONE: labs missing receipt/evidence or revision: {missing_receipts}"
                )

    # 6. Gate report must carry valid 64-hex SHA-256 hashes for prod and QA builds
    gates = gate_report.get("gates", {})
    prod_sha = gates.get("deterministic_prod_builds_x2", {}).get("sha256", "")
    qa_sha = gates.get("qa_clean_build", {}).get("sha256", "")
    for build_key, sha in (("deterministic_prod_builds_x2", prod_sha), ("qa_clean_build", qa_sha)):
        if not re.fullmatch(r"[0-9a-f]{64}", sha):
            errors.append(f"MD09_TEST_GATE_REPORT.json {build_key}.sha256 invalid: {sha!r}")

    # 7. Optional full local artifact verification (separate from structural CI check)
    verified_local = 0
    if verify_local_artifacts:
        if experiment_dir is None:
            errors.append("--verify-local-artifacts requires experiment_dir")
        else:
            out_dir = experiment_dir / "out"
            local_checks = [
                ("deterministic_prod_builds_x2", out_dir / "rom_prod_verified.bin", prod_sha),
                ("qa_clean_build", out_dir / "rom_qa_verified.bin", qa_sha),
            ]
            for label, path, expected_sha in local_checks:
                if not path.is_file():
                    errors.append(f"Missing local artifact for {label}: {path}")
                else:
                    actual_sha = sha256_file(path)
                    if actual_sha != expected_sha:
                        errors.append(
                            f"Hash mismatch for {label} ({path.name}): report={expected_sha} actual={actual_sha}"
                        )
                    else:
                        verified_local += 1
            for cap_name, expected_sha in gate_report.get("captures", {}).items():
                parsed_sha = parse_reported_sha256(expected_sha)
                if parsed_sha is None:
                    errors.append(f"MD09_TEST_GATE_REPORT.json captures.{cap_name} has invalid SHA-256: {expected_sha!r}")
                    continue
                cap_path = out_dir / "captures" / cap_name
                if not cap_path.is_file():
                    errors.append(f"Missing local capture artifact: {cap_path}")
                else:
                    actual_sha = sha256_file(cap_path)
                    if actual_sha != parsed_sha:
                        errors.append(
                            f"Capture hash mismatch for {cap_name}: report={parsed_sha} actual={actual_sha}"
                        )
                    else:
                        verified_local += 1

    summary = {
        "menu_09": json_menu09,
        "lab_l": res_lab_l,
        "md09_02": md09_02_status,
        "anim_items": len(items),
        "mode": "local_artifacts" if verify_local_artifacts else "structural_ci",
        "verified_local_artifacts": verified_local,
    }
    return errors, summary


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify MD09/RM2K3 matrix and gate report coherence.")
    parser.add_argument("--docs-dir", type=Path, default=ROOT / "docs")
    parser.add_argument("--experiment-dir", type=Path, default=ROOT / "experiments" / "md08-real-rtp-graphics")
    parser.add_argument(
        "--verify-local-artifacts",
        action="store_true",
        help="Also verify SHA-256 of local built ROMs and captures against MD09_TEST_GATE_REPORT.json",
    )
    args = parser.parse_args(argv)

    errors, summary = check_coherence(
        args.docs_dir,
        experiment_dir=args.experiment_dir,
        verify_local_artifacts=args.verify_local_artifacts,
    )
    if errors:
        for e in errors:
            print(f"COHERENCE FAIL: {e}", file=sys.stderr)
        return 1

    print(
        f"matrix coherence: PASS (mode={summary['mode']}, MD09.02={summary['md09_02']}, "
        f"MENU.09={summary['menu_09']}, LAB-L={summary['lab_l']}, anim_items={summary['anim_items']}, "
        f"verified_local={summary['verified_local_artifacts']})"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
