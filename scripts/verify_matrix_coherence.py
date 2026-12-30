#!/usr/bin/env python3
"""Automated coherence gate across RM2K3 menu/animation matrices, roadmap and MD09 reports."""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"


def main() -> int:
    errors: list[str] = []

    menu_json = json.loads((DOCS / "RM2K3_MENU_COMPATIBILITY_MATRIX.json").read_text())
    menu_md = (DOCS / "RM2K3_MENU_COMPATIBILITY_MATRIX.md").read_text()
    battle_diff = json.loads((DOCS / "MD09_BATTLE_UI_DIFFERENTIAL.json").read_text())
    reconcil = json.loads((DOCS / "MD09_02_RECONCILIATION.json").read_text())
    lab_res = json.loads((DOCS / "MD09_LAB_RESULTS.json").read_text())
    anim_matrix = json.loads((DOCS / "MD09_ANIMATION_COMPATIBILITY_MATRIX.json").read_text())
    gate_report = json.loads((DOCS / "MD09_TEST_GATE_REPORT.json").read_text())
    roadmap = (DOCS / "ROADMAP_CONSOLIDADO.md").read_text()

    # 1. MENU.09 must be non-null and agree across JSON, Markdown, and MD09_BATTLE_UI_DIFFERENTIAL.json
    json_menu09 = next((m.get("status") for m in menu_json.get("entries", []) if m.get("id") == "MENU.09"), None)
    m = re.search(r"\|\s*`MENU\.09`\s*\|[^|]+\|[^|]+\|[^|]+\|[^|]+\|[^|]+\|\s*`([^`]+)`\s*\|", menu_md)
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

    # 2. LAB-L must be non-null and agree across MD09_02_RECONCILIATION.json, MD09_LAB_RESULTS.json and MD09_TEST_GATE_REPORT.json
    rec_lab_l = next((g.get("status") for g in reconcil.get("gaps", []) if g.get("id") == "LAB-L"), None)
    res_lab_l = lab_res.get("labs", {}).get("LAB-L", {}).get("status")
    gate_lab_l = gate_report.get("gates", {}).get("lab_l_second_fixture", {}).get("status")
    if not rec_lab_l or not res_lab_l or not gate_lab_l:
        errors.append(
            f"LAB-L missing required field: REC={rec_lab_l!r}, LAB={res_lab_l!r}, GATE={gate_lab_l!r}"
        )
    elif not (rec_lab_l == res_lab_l == gate_lab_l):
        errors.append(
            f"LAB-L mismatch: RECONCILIATION={rec_lab_l!r}, LAB_RESULTS={res_lab_l!r}, GATE={gate_lab_l!r}"
        )

    # 3. Animation compatibility matrix must have non-empty items and valid fields
    items = anim_matrix.get("items", [])
    if not items:
        errors.append("MD09_ANIMATION_COMPATIBILITY_MATRIX.json has no items")
    for it in items:
        for req in ("id", "feature", "parser", "ir", "compiler", "runtime"):
            if not it.get(req):
                errors.append(f"MD09_ANIMATION_COMPATIBILITY_MATRIX item {it.get('id')} missing {req}")

    # 4. Roadmap must record MD09.02 status explicitly (and keep IN_PROGRESS while LAB-A..K are blocked)
    if not re.search(r"MD09\.02\s*(?:`|\()?IN_PROGRESS", roadmap):
        errors.append("ROADMAP_CONSOLIDADO.md missing explicit MD09.02 IN_PROGRESS status")

    # 5. Gate report must carry valid 64-hex SHA-256 hashes for prod and QA builds
    for build_key in ("deterministic_prod_builds_x2", "qa_clean_build"):
        sha = gate_report.get("gates", {}).get(build_key, {}).get("sha256", "")
        if not re.fullmatch(r"[0-9a-f]{64}", sha):
            errors.append(f"MD09_TEST_GATE_REPORT.json {build_key}.sha256 invalid: {sha!r}")

    if errors:
        for e in errors:
            print(f"COHERENCE FAIL: {e}", file=sys.stderr)
        return 1

    print(
        f"matrix coherence: PASS (MENU.09={json_menu09}, LAB-L={res_lab_l}, anim_items={len(items)})"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
