#!/usr/bin/env python3
"""Run `cargo test --workspace` and emit a structured per-crate summary."""

from __future__ import annotations

import json
import re
import subprocess
import sys

RUNNING_RE = re.compile(r"^\s*Running\s+(?:unittests|tests)\s+\S+\s+\(([^)]+)\)")
DOC_RE = re.compile(r"^\s*Doc-tests\s+(\S+)")
RESULT_RE = re.compile(
    r"^\s*test result:\s+(\w+)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;"
)


def parse_cargo_test_output(output: str) -> dict:
    crates: list[dict] = []
    current_name: str | None = None
    current_kind = "unit"
    for line in output.splitlines():
        if m := RUNNING_RE.match(line):
            path_part = m.group(1)
            # Extract crate name from target/debug/build/<crate>-<hash>/... or deps/<crate>-<hash>
            seg = path_part.split("/")[-1]
            crate = seg.rsplit("-", 1)[0].replace("_", "-")
            current_name = crate
            current_kind = "unit"
        elif m := DOC_RE.match(line):
            current_name = m.group(1).replace("_", "-")
            current_kind = "doctest"
        elif (m := RESULT_RE.match(line)) and current_name is not None:
            crates.append(
                {
                    "crate": current_name,
                    "kind": current_kind,
                    "status": m.group(1),
                    "passed": int(m.group(2)),
                    "failed": int(m.group(3)),
                    "ignored": int(m.group(4)),
                }
            )
            current_name = None

    totals = {
        "passed": sum(c["passed"] for c in crates),
        "failed": sum(c["failed"] for c in crates),
        "ignored": sum(c["ignored"] for c in crates),
    }
    return {"crates": crates, "totals": totals}


def main() -> int:
    proc = subprocess.run(
        ["cargo", "test", "--workspace"],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        check=False,
    )
    summary = parse_cargo_test_output(proc.stdout)
    summary["exit_code"] = proc.returncode
    print(json.dumps(summary, indent=2))
    return proc.returncode


if __name__ == "__main__":
    sys.exit(main())
