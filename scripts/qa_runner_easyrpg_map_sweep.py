#!/usr/bin/env python3
"""Compare every internal directed edge on one R01 map with EasyRPG Player."""

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

from qa_runner_easyrpg import PLAYER_COMMIT
from smoke_mcp_qa_fixture import (
    PROTOCOL_VERSION,
    call_tool,
    project_input_hashes,
    rpc_request,
)
from qa_runner_reporting import (
    add_result_axes,
    classify_comparison,
    validate_helper_request,
    validate_helper_response,
    validate_report_destination,
    write_json_report,
)

RUNTIME_VARIABLES = {"100": 0}
DIRECTIONS = (("up", 0, -1), ("right", 1, 0), ("down", 0, 1), ("left", -1, 0))


def run_easy_case(
    runner: Path, project: Path, map_id: int, case_id: str, x: int, y: int, direction: str
) -> dict[str, Any]:
    request = {
        "schema_version": 1,
        "case_id": case_id,
        "project": str(project),
        "map_id": map_id,
        "from": {"x": x, "y": y},
        "direction": direction,
        "switches": {},
        "variables": RUNTIME_VARIABLES,
    }
    validate_helper_request(request)
    completed = subprocess.run(
        [str(runner)],
        input=json.dumps(request, separators=(",", ":")) + "\n",
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    if completed.returncode:
        raise RuntimeError(f"EasyRPG helper failed for {case_id}: {completed.stderr.strip()[:1000]}")
    return validate_helper_response(
        json.loads(completed.stdout), case_id=case_id, engine_commit=PLAYER_COMMIT
    )


def run(
    mcp: Path,
    runner: Path,
    project: Path,
    map_id: int,
    edge_limit: int | None,
) -> dict[str, Any]:
    project = project.resolve(strict=True)
    allowed_root = (Path.home() / ".local/share/sgd-maker/qa-fixtures/experiments/r01-final").resolve(strict=True)
    if project != (allowed_root / "SGD Maker QA Fixture").resolve(strict=True):
        raise RuntimeError("Only the existing disposable R01-final clone is allowed.")
    if not project.is_dir() or any(path.is_symlink() for path in project.iterdir()):
        raise RuntimeError("The project must be the existing directory clone without root symlinks.")
    if not mcp.is_file() or not runner.is_file():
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
    report: dict[str, Any] = {
        "schema_version": 1,
        "status": "INCOMPLETE",
        "map_id": map_id,
        "runtime_state": {"variables": RUNTIME_VARIABLES},
        "mcp_read_only": True,
        "easyrpg_player_commit": PLAYER_COMMIT,
        "edge_count": 0,
        "compared": 0,
        "status_counts": {"PASSABLE": 0, "BLOCKED": 0, "UNKNOWN": 0, "other": 0},
        "unknown_edges": [],
        "mismatches": [],
        "hashes_before": before_hashes,
    }
    started = time.perf_counter()
    try:
        initialized = rpc_request(
            process,
            1,
            "initialize",
            {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "sgd-maker-easyrpg-map-sweep", "version": "1.0"},
            },
        )
        if initialized.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError("The MCP server negotiated an unexpected protocol version.")
        if process.stdin is None:
            raise RuntimeError("The MCP stdin pipe was not opened.")
        process.stdin.write(
            json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}}) + "\n"
        )
        process.stdin.flush()
        tools = rpc_request(process, 2, "tools/list", {}).get("tools", [])
        names = {item.get("name") for item in tools}
        forbidden = {
            "change_set_stage",
            "change_set_recover",
            "change_set_approve",
            "change_set_apply",
            "change_set_undo",
        }
        if len(tools) != 15 or names & forbidden or "map_passability" not in names:
            raise RuntimeError("The MCP process did not expose the expected 15-tool read-only catalog.")
        inspect = call_tool(process, 3, "project_inspect", {})
        if inspect.get("snapshot_consistent") is not True:
            raise RuntimeError("The project snapshot is inconsistent.")
        report.update(
            project=str(project),
            project_id=inspect["project_id"],
            project_revision=inspect["project_revision"],
            snapshot_consistent=True,
            mcp_tool_count=len(tools),
        )
        map_data = call_tool(process, 4, "map_read", {"id": map_id})["data"]["map"]
        report.update(map_name=map_data["name"], width=map_data["width"], height=map_data["height"])
        full_edge_count = sum(
            1
            for y in range(map_data["height"])
            for x in range(map_data["width"])
            for _, dx, dy in DIRECTIONS
            if 0 <= x + dx < map_data["width"] and 0 <= y + dy < map_data["height"]
        )
        if edge_limit is not None and not 1 <= edge_limit <= full_edge_count:
            raise RuntimeError(f"--edge-limit must be between 1 and {full_edge_count}.")
        report["full_map_edge_count"] = full_edge_count
        request_id = 10
        for y in range(map_data["height"]):
            for x in range(map_data["width"]):
                for direction, dx, dy in DIRECTIONS:
                    nx, ny = x + dx, y + dy
                    if nx < 0 or ny < 0 or nx >= map_data["width"] or ny >= map_data["height"]:
                        continue
                    if edge_limit is not None and report["edge_count"] >= edge_limit:
                        break
                    rust = call_tool(
                        process,
                        request_id,
                        "map_passability",
                        {
                            "map_id": map_id,
                            "mode": "move",
                            "from": {"x": x, "y": y},
                            "to": {"x": nx, "y": ny},
                            "direction": direction,
                            "runtime_state": {"variables": RUNTIME_VARIABLES},
                        },
                    )
                    request_id += 1
                    if (
                        rust.get("project_id") != inspect["project_id"]
                        or rust.get("project_revision") != inspect["project_revision"]
                        or rust.get("snapshot_consistent") is not True
                    ):
                        raise RuntimeError("A passability response changed project identity or revision.")
                    data = rust.get("data", {})
                    status = data.get("status")
                    if status not in ("PASSABLE", "BLOCKED", "UNKNOWN"):
                        raise RuntimeError(f"The MCP returned an invalid passability status: {status!r}.")
                    report["edge_count"] += 1
                    report["status_counts"][status] += 1
                    edge = {
                        "from": {"x": x, "y": y},
                        "to": {"x": nx, "y": ny},
                        "direction": direction,
                    }
                    if status == "UNKNOWN" or data.get("analysis_complete") is not True:
                        if len(report["unknown_edges"]) < 64:
                            report["unknown_edges"].append(
                                {
                                    **edge,
                                    "reason": data.get("reason"),
                                    "details": data.get("details"),
                                    "diagnostics": data.get("diagnostics", []),
                                }
                            )
                    elif status in ("PASSABLE", "BLOCKED"):
                        easy = run_easy_case(
                            runner,
                            project,
                            map_id,
                            f"m{map_id}-{x}-{y}-{direction}",
                            x,
                            y,
                            direction,
                        )
                        expected_position = {"x": nx, "y": ny} if status == "PASSABLE" else {"x": x, "y": y}
                        report["compared"] += 1
                        if easy.get("status") != status or easy.get("to") != expected_position:
                            report["mismatches"].append(
                                {
                                    **edge,
                                    "rust_status": status,
                                    "easyrpg_status": easy.get("status"),
                                    "easyrpg_position": easy.get("to"),
                                    "expected_easyrpg_position": expected_position,
                                    "diagnostics": data.get("diagnostics", []),
                                }
                            )
                    if report["edge_count"] % 100 == 0:
                        elapsed = time.perf_counter() - started
                        print(
                            f"edges={report['edge_count']} compared={report['compared']} "
                            f"unknown={report['status_counts']['UNKNOWN']} "
                            f"mismatches={len(report['mismatches'])} elapsed_s={elapsed:.1f}",
                            file=sys.stderr,
                            flush=True,
                        )
                if edge_limit is not None and report["edge_count"] >= edge_limit:
                    break
            if edge_limit is not None and report["edge_count"] >= edge_limit:
                break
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
    report["elapsed_ms"] = round((time.perf_counter() - started) * 1000, 1)
    report["hashes_after"] = after_hashes
    report["project_inputs_unchanged"] = before_hashes == after_hashes
    complete = report["edge_count"] == full_edge_count
    comparison_status = classify_comparison(
        complete=complete,
        compared=report["compared"],
        unknown=report["status_counts"]["UNKNOWN"],
        divergences=len(report["mismatches"]),
        inputs_unchanged=report["project_inputs_unchanged"],
    )
    add_result_axes(report, comparison_status=comparison_status)
    report["execution_status"] = "COMPLETED"
    report["analysis_complete"] = complete
    report["unknown_edges_truncated"] = report["status_counts"]["UNKNOWN"] > len(report["unknown_edges"])
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--mcp", type=Path, required=True)
    parser.add_argument("--runner", type=Path, required=True)
    parser.add_argument("--map-id", type=int, choices=(1, 2, 3), default=2)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--edge-limit", type=int, help="Run a bounded smoke prefix instead of the full map.")
    args = parser.parse_args()
    try:
        if args.output:
            validate_report_destination(args.output, protected_projects=(args.project,))
        report = run(args.mcp, args.runner, args.project, args.map_id, args.edge_limit)
    except Exception as error:
        print(f"QA map sweep failed: {error}", file=sys.stderr)
        return 2
    if args.output:
        write_json_report(report, args.output, protected_projects=(args.project,))
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return (
        0
        if report["execution_status"] == "COMPLETED"
        and report["project_inputs_unchanged"]
        and report["comparison_status"] in ("PASS", "PARTIAL", "NO_COMPARABLE_EDGES", "INCOMPLETE")
        else 1
    )


if __name__ == "__main__":
    raise SystemExit(main())
