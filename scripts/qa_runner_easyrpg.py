#!/usr/bin/env python3
"""Run the recorded R01 movement batch against Rust MCP and EasyRPG, read-only."""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

from smoke_mcp_qa_fixture import PROTOCOL_VERSION, call_tool, project_input_hashes, rpc_request
from qa_runner_reporting import (
    add_result_axes,
    classify_comparison,
    validate_helper_request,
    validate_helper_response,
    validate_report_destination,
    write_json_report,
)

PLAYER_COMMIT = "546b1bb690e9eafc0da8bd6e987bff517703e01b"
CASES = [
    {
        "id": "open_floor_down",
        "map_id": 2,
        "from": {"x": 10, "y": 6},
        "to": {"x": 10, "y": 7},
        "direction": "down",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": "PASSABLE; R01 Test Play movement from (10,6) to (10,7)",
    },
    {
        "id": "west_wall",
        "map_id": 2,
        "from": {"x": 5, "y": 6},
        "to": {"x": 4, "y": 6},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "BLOCKED",
        "original_rpg_maker": "BLOCKED; R01 Test Play west-wall observation",
    },
    {
        "id": "alex_page_1_blocks",
        "map_id": 2,
        "from": {"x": 10, "y": 6},
        "to": {"x": 10, "y": 5},
        "direction": "up",
        "variables": {"100": 0},
        "expected": "BLOCKED",
        "original_rpg_maker": "BLOCKED; R01 Test Play ALEX interaction with variable 100=0",
    },
    {
        "id": "alex_page_2_allows",
        "map_id": 2,
        "from": {"x": 10, "y": 6},
        "to": {"x": 10, "y": 5},
        "direction": "up",
        "variables": {"100": 1},
        "expected": "PASSABLE",
        "original_rpg_maker": "PASSABLE; R01 Test Play ALEX page 2 with variable 100=1",
    },
    {
        "id": "west_open_floor",
        "map_id": 2,
        "from": {"x": 10, "y": 6},
        "to": {"x": 9, "y": 6},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "upper_mask0_over_lower_autotile28",
        "map_id": 2,
        "from": {"x": 2, "y": 12},
        "to": {"x": 2, "y": 11},
        "direction": "up",
        "variables": {"100": 0},
        "expected": "BLOCKED",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_35_west",
        "map_id": 2,
        "from": {"x": 5, "y": 1},
        "to": {"x": 4, "y": 1},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_35_reverse_east",
        "map_id": 2,
        "from": {"x": 4, "y": 1},
        "to": {"x": 5, "y": 1},
        "direction": "right",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "upper_layer_wall",
        "map_id": 2,
        "from": {"x": 4, "y": 1},
        "to": {"x": 3, "y": 1},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "BLOCKED",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_32_solid_wall",
        "map_id": 2,
        "from": {"x": 18, "y": 2},
        "to": {"x": 17, "y": 2},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "BLOCKED",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_16_floor_control",
        "map_id": 2,
        "from": {"x": 18, "y": 2},
        "to": {"x": 18, "y": 3},
        "direction": "down",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_46_left",
        "map_id": 3,
        "from": {"x": 10, "y": 8},
        "to": {"x": 9, "y": 8},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_46_right",
        "map_id": 3,
        "from": {"x": 9, "y": 8},
        "to": {"x": 10, "y": 8},
        "direction": "right",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_42_approach",
        "map_id": 3,
        "from": {"x": 4, "y": 3},
        "to": {"x": 4, "y": 2},
        "direction": "up",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_42_return",
        "map_id": 3,
        "from": {"x": 4, "y": 2},
        "to": {"x": 4, "y": 3},
        "direction": "down",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_46_mask0_solid",
        "map_id": 3,
        "from": {"x": 4, "y": 2},
        "to": {"x": 3, "y": 2},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "BLOCKED",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_46_mask0_exit_solid",
        "map_id": 3,
        "from": {"x": 3, "y": 2},
        "to": {"x": 4, "y": 2},
        "direction": "right",
        "variables": {"100": 0},
        "expected": "BLOCKED",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_34_down",
        "map_id": 2,
        "from": {"x": 9, "y": 13},
        "to": {"x": 9, "y": 14},
        "direction": "down",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_34_right",
        "map_id": 2,
        "from": {"x": 9, "y": 14},
        "to": {"x": 10, "y": 14},
        "direction": "right",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_34_left",
        "map_id": 2,
        "from": {"x": 10, "y": 14},
        "to": {"x": 9, "y": 14},
        "direction": "left",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "autotile_34_up",
        "map_id": 2,
        "from": {"x": 9, "y": 14},
        "to": {"x": 9, "y": 13},
        "direction": "up",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "upper_layer_down_no_pass_above",
        "map_id": 2,
        "from": {"x": 6, "y": 8},
        "to": {"x": 6, "y": 9},
        "direction": "down",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
    {
        "id": "upper_layer_up_no_pass_above",
        "map_id": 2,
        "from": {"x": 6, "y": 9},
        "to": {"x": 6, "y": 8},
        "direction": "up",
        "variables": {"100": 0},
        "expected": "PASSABLE",
        "original_rpg_maker": None,
    },
]


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_easy_case(runner: Path, project: Path, case: dict[str, Any]) -> tuple[dict[str, Any], float]:
    request = {
        "schema_version": 1,
        "case_id": case["id"],
        "project": str(project),
        "map_id": case["map_id"],
        "from": case["from"],
        "direction": case["direction"],
        "switches": case.get("switches", {}),
        "variables": case.get("variables", {}),
        "items": case.get("items", {}),
        "actors": case.get("actors", {}),
    }
    validate_helper_request(request)
    started = time.perf_counter()
    completed = subprocess.run(
        [str(runner)],
        input=json.dumps(request, separators=(",", ":")) + "\n",
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    elapsed_ms = (time.perf_counter() - started) * 1000
    if completed.returncode:
        raise RuntimeError(
            f"EasyRPG helper failed for {case['id']}: {completed.stderr.strip()[:1000]}"
        )
    result = validate_helper_response(
        json.loads(completed.stdout), case_id=case["id"], engine_commit=PLAYER_COMMIT
    )
    return result, elapsed_ms


def run(mcp: Path, runner: Path, project: Path) -> dict[str, Any]:
    project = project.resolve(strict=True)
    allowed_root = (Path.home() / ".local/share/sgd-maker/qa-fixtures/experiments/r01-final").resolve(strict=True)
    if project != (allowed_root / "SGD Maker QA Fixture").resolve(strict=True):
        raise RuntimeError("Only the existing disposable R01-final clone is allowed for this POC.")
    if not project.is_dir() or any(path.is_symlink() for path in project.iterdir()):
        raise RuntimeError("Project must be the existing directory clone without root symlinks.")
    if not runner.is_file() or not mcp.is_file():
        raise RuntimeError("MCP binary and EasyRPG helper must exist.")

    before_hashes = project_input_hashes(project)
    process = subprocess.Popen(
        [str(mcp.resolve(strict=True)), "--project", str(project)],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    results: list[dict[str, Any]] = []
    try:
        initialized = rpc_request(
            process,
            1,
            "initialize",
            {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "sgd-maker-easyrpg-qa", "version": "0.1"},
            },
        )
        if initialized.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError("Unexpected MCP protocol version.")
        assert process.stdin is not None
        process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}}) + "\n")
        process.stdin.flush()
        listed = rpc_request(process, 2, "tools/list", {})
        tools = listed.get("tools", [])
        names = {item.get("name") for item in tools}
        forbidden = {"change_set_stage", "change_set_recover", "change_set_approve", "change_set_apply", "change_set_undo"}
        if (
            len(tools) != 16
            or names & forbidden
            or "map_passability" not in names
            or "npc_candidate_plan" not in names
        ):
            raise RuntimeError(f"Unexpected MCP read-only catalog: count={len(tools)}, forbidden={sorted(names & forbidden)}")
        inspect = call_tool(process, 3, "project_inspect", {})
        if inspect.get("snapshot_consistent") is not True:
            raise RuntimeError("MCP project snapshot is inconsistent.")

        for index, case in enumerate(CASES, start=10):
            rust = call_tool(
                process,
                index,
                "map_passability",
                {
                    "map_id": case["map_id"],
                    "mode": "move",
                    "from": case["from"],
                    "to": case["to"],
                    "runtime_state": {
                        "switches": case.get("switches", {}),
                        "variables": case.get("variables", {}),
                        "items": case.get("items", {}),
                        "actors": case.get("actors", {}),
                    },
                },
            )
            rust_data = rust.get("data", {})
            if (
                rust.get("project_id") != inspect.get("project_id")
                or rust.get("project_revision") != inspect.get("project_revision")
                or rust.get("snapshot_consistent") is not True
                or rust_data.get("analysis_complete") is not True
            ):
                raise RuntimeError(f"MCP response lost snapshot identity or completeness for {case['id']}.")
            easy, elapsed_ms = run_easy_case(runner, project, case)
            rust_status = rust_data.get("status")
            rust_attempted_to = rust_data.get("to", case["from"])
            # Rust reports the requested destination even when blocked; EasyRPG reports
            # the actual actor position. Compare statuses and normalize the Rust result.
            rust_actor_position = case["to"] if rust_status == "PASSABLE" else case["from"]
            easy_matches = easy.get("status") == rust_status and easy.get("to") == rust_actor_position
            results.append(
                {
                    "case_id": case["id"],
                    "expected": case["expected"],
                    "rust": {
                        "status": rust_status,
                        "requested_to": rust_attempted_to,
                        "expected_actor_position": rust_actor_position,
                        "diagnostics": rust_data.get("diagnostics", []),
                    },
                    "easyrpg": {"status": easy.get("status"), "to": easy.get("to"), "move_accepted": easy.get("move_accepted"), "elapsed_ms": round(elapsed_ms, 3)},
                    "original_rpg_maker_historical": case["original_rpg_maker"],
                    "rust_matches_easy_rpg": easy_matches,
                    "both_match_expected": (
                        rust_status == case["expected"]
                        and easy.get("status") == case["expected"]
                        and rust_attempted_to == case["to"]
                        and easy.get("to") == rust_actor_position
                    ),
                }
            )
    finally:
        if process.stdin is not None:
            process.stdin.close()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.terminate()
            try:
                process.wait(timeout=2)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=2)

    after_hashes = project_input_hashes(project)
    report = {
        "schema_version": 1,
        "status": "PASS" if all(item["rust_matches_easy_rpg"] and item["both_match_expected"] for item in results) else "DIVERGENCE",
        "project": str(project),
        "project_id": inspect["project_id"],
        "project_revision": inspect["project_revision"],
        "snapshot_consistent": inspect["snapshot_consistent"],
        "mcp_tool_count": len(tools),
        "mcp_read_only": True,
        "easyrpg_player_commit": PLAYER_COMMIT,
        "cases": results,
        "elapsed_easy_rpg_ms": {item["case_id"]: item["easyrpg"]["elapsed_ms"] for item in results},
        "hashes_before": before_hashes,
        "hashes_after": after_hashes,
        "project_inputs_unchanged": before_hashes == after_hashes,
        "graphical_timing_comparison": "not measured; existing Test Play evidence has no comparable wall-clock measurements and no new graphical samples were created",
    }
    observed = sum(item.get("original_rpg_maker_historical") is not None for item in results)
    return add_result_axes(
        report,
        comparison_status=classify_comparison(
            complete=len(results) == len(CASES),
            compared=len(results),
            unknown=0,
            divergences=sum(not item["rust_matches_easy_rpg"] or not item["both_match_expected"] for item in results),
            inputs_unchanged=before_hashes == after_hashes,
        ),
        observed_original_cases=observed,
        original_case_count=len(results),
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--mcp", type=Path, required=True)
    parser.add_argument("--runner", type=Path, required=True)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        if args.output:
            validate_report_destination(args.output, protected_projects=(args.project,))
        report = run(args.mcp, args.runner, args.project)
    except Exception as error:
        print(f"QA Runner failed: {error}", file=sys.stderr)
        return 2
    if args.output:
        write_json_report(report, args.output, protected_projects=(args.project,))
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["comparison_status"] in ("PASS", "PARTIAL") and report["project_inputs_unchanged"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
