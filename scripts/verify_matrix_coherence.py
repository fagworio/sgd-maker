#!/usr/bin/env python3
"""Automated coherence gate across RM2K3 menu/animation matrices and MD09 reports."""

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

    # 1. MENU.09 must agree across JSON, Markdown, and MD09_BATTLE_UI_DIFFERENTIAL.json
    json_menu09 = next((m["status"] for m in menu_json["entries"] if m["id"] == "MENU.09"), None)
    m = re.search(r"\|\s*`MENU\.09`\s*\|[^|]+\|[^|]+\|[^|]+\|[^|]+\|[^|]+\|\s*`([^`]+)`\s*\|", menu_md)
    md_menu09 = m.group(1) if m else None
    diff_menu09 = battle_diff.get("menu_09_status")

    if not (json_menu09 == md_menu09 == diff_menu09):
        errors.append(
            f"MENU.09 mismatch: JSON={json_menu09!r}, MD={md_menu09!r}, DIFF={diff_menu09!r}"
        )

    # 2. LAB-L must agree between MD09_02_RECONCILIATION.json and MD09_LAB_RESULTS.json
    rec_lab_l = next((g["status"] for g in reconcil["gaps"] if g["id"] == "LAB-L"), None)
    res_lab_l = lab_res.get("labs", {}).get("LAB-L", {}).get("status")
    if rec_lab_l != res_lab_l:
        errors.append(f"LAB-L mismatch: RECONCILIATION={rec_lab_l!r}, LAB_RESULTS={res_lab_l!r}")

    if errors:
        for e in errors:
            print(f"COHERENCE FAIL: {e}", file=sys.stderr)
        return 1

    print(f"matrix coherence: PASS (MENU.09={json_menu09}, LAB-L={res_lab_l})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
