#!/usr/bin/env python3
"""Differentially check existing disposable item/actor-conditioned event copies."""

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

from qa_runner_easyrpg import PLAYER_COMMIT
from smoke_mcp_qa_fixture import PROTOCOL_VERSION, call_tool, project_input_hashes, rpc_request

EXPERIMENT_ROOT = Path.home() / ".local/share/sgd-maker/qa-fixtures/experiments"
CASES = (
    {
        "kind": "actor",
        "project": EXPERIMENT_ROOT / "r07-item-actor-conditions-2026-12-14/SGD Maker QA Fixture Item Actor",
        "condition": "actor",
        "state_key": "actors",
        "state_id": "1",
    },
    {
        "kind": "item",
        "project": EXPERIMENT_ROOT / "r07-item-condition-testplay-2026-12-14/project/SGD Maker QA Fixture",
        "condition": "item",
        "state_key": "items",
        "state_id": "1",
    },
)


def run_project(mcp: Path, runner: Path, case: dict[str, Any]) -> dict[str, Any]:
    configured_project = case["project"]
    project = configured_project.resolve(strict=True)
    if project != configured_project or any(p.is_symlink() for p in project.iterdir()):
        raise RuntimeError("The disposable project root must not contain root symlinks.")
    before = project_input_hashes(project)
    process = subprocess.Popen(
        [str(mcp.resolve(strict=True)), "--project", str(project)],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    results = []
    try:
        initialized = rpc_request(
            process,
            1,
            "initialize",
            {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "sgd-maker-party-condition-qa", "version": "1.0"},
            },
        )
        if initialized.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError("Unexpected MCP protocol version.")
        if process.stdin is None:
            raise RuntimeError("MCP stdin was not opened.")
        process.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}\n')
        process.stdin.flush()
        tools = rpc_request(process, 2, "tools/list", {}).get("tools", [])
        names = {tool.get("name") for tool in tools}
        if len(tools) != 15 or names & {
            "change_set_stage", "change_set_recover", "change_set_approve", "change_set_apply", "change_set_undo"
        }:
            raise RuntimeError("MCP must expose only the standard 15 read-only tools.")
        inspect = call_tool(process, 3, "project_inspect", {})
        if inspect.get("snapshot_consistent") is not True:
            raise RuntimeError("Project snapshot is inconsistent.")
        event = call_tool(process, 4, "event_read", {"map_id": 2, "event_id": 11})["data"]["event"]
        page = next(p for p in event["page_details"] if p["id"] == 1)
        condition = page["condition"]
        if condition.get(case["condition"]) is not True:
            raise RuntimeError(f"Page 1 is not conditioned on {case['condition']} in this copy.")

        for value in (False, True):
            state = {case["state_key"]: {case["state_id"]: value}}
            runtime = {"variables": {"100": 0}, **state}
            response = call_tool(
                process,
                5 + int(value),
                "map_passability",
                {
                    "map_id": 2,
                    "mode": "move",
                    "from": {"x": 10, "y": 6},
                    "to": {"x": 10, "y": 5},
                    "runtime_state": runtime,
                },
            )
            if (
                response.get("project_id") != inspect.get("project_id")
                or response.get("project_revision") != inspect.get("project_revision")
                or response.get("snapshot_consistent") is not True
            ):
                raise RuntimeError("Passability response changed project identity or revision.")
            rust = response.get("data", {}).get("status")
            easy_request = {
                "schema_version": 1,
                "case_id": f"{case['kind']}-{str(value).lower()}",
                "project": str(project),
                "map_id": 2,
                "from": {"x": 10, "y": 6},
                "direction": "up",
                "variables": {"100": 0},
                "switches": {},
                "items": state.get("items", {}),
                "actors": state.get("actors", {}),
            }
            completed = subprocess.run(
                [str(runner.resolve(strict=True))],
                input=json.dumps(easy_request) + "\n",
                capture_output=True,
                text=True,
                timeout=30,
                check=False,
            )
            if completed.returncode:
                raise RuntimeError(completed.stderr[-1000:])
            easy = json.loads(completed.stdout)
            expected = "BLOCKED" if value else "PASSABLE"
            if rust != expected or easy.get("status") != expected:
                raise RuntimeError(
                    f"{case['kind']}={value}: expected {expected}, Rust={rust}, EasyRPG={easy.get('status')}"
                )
            results.append({"state": value, "rust": rust, "easyrpg": easy.get("status"), "matches": True})
    finally:
        if process.stdin is not None:
            process.stdin.close()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.terminate()
            process.wait(timeout=2)
    after = project_input_hashes(project)
    if before != after:
        raise RuntimeError("The disposable project input hashes changed during the read-only comparison.")
    return {
        "kind": case["kind"],
        "project": str(project),
        "project_id": inspect["project_id"],
        "project_revision": inspect["project_revision"],
        "snapshot_consistent": True,
        "mcp_read_only": True,
        "easyrpg_player_commit": PLAYER_COMMIT,
        "cases": results,
        "project_inputs_unchanged": True,
        "hashes": before,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mcp", type=Path, required=True)
    parser.add_argument("--runner", type=Path, required=True)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        report = {"status": "PASS", "experiments": [run_project(args.mcp, args.runner, case) for case in CASES]}
    except Exception as error:
        print(f"QA party-condition comparison failed: {error}", file=sys.stderr)
        return 2
    serialized = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        args.output.write_text(serialized, encoding="utf-8")
    print(serialized, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
