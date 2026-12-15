#!/usr/bin/env python3
"""Differentially check existing disposable event-condition and page-priority copies."""

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

from qa_runner_easyrpg import PLAYER_COMMIT
from smoke_mcp_qa_fixture import PROTOCOL_VERSION, call_tool, project_input_hashes, rpc_request
from qa_runner_reporting import (
    add_result_axes,
    classify_comparison,
    validate_helper_request,
    validate_helper_response,
    validate_report_destination,
    write_json_report,
)

EXPERIMENT_ROOT = Path.home() / ".local/share/sgd-maker/qa-fixtures/experiments"
CASES = (
    {
        "kind": "actor",
        "project": EXPERIMENT_ROOT / "r07-item-actor-conditions-2026-12-14/SGD Maker QA Fixture Item Actor",
        "page1_condition": {"actor": True, "actor_id": 1},
        "state_key": "actors",
        "state_id": "1",
    },
    {
        "kind": "item",
        "project": EXPERIMENT_ROOT / "r07-item-condition-testplay-2026-12-14/project/SGD Maker QA Fixture",
        "page1_condition": {"item": True, "item_id": 1},
        "state_key": "items",
        "state_id": "1",
    },
    {
        "kind": "switch_conjunction",
        "project": EXPERIMENT_ROOT / "r07-switch-ab-condition-2026-12-14/SGD Maker QA Fixture",
        "page1_condition": {"switch_a": True, "switch_a_id": 1, "switch_b": True, "switch_b_id": 2},
        "scenarios": [
            {"state": {"switches": {"1": False, "2": False}}, "expected": "PASSABLE"},
            {"state": {"switches": {"1": False, "2": True}}, "expected": "PASSABLE"},
            {"state": {"switches": {"1": True, "2": False}}, "expected": "PASSABLE"},
            {"state": {"switches": {"1": True, "2": True}}, "expected": "BLOCKED"},
            {
                "state": {"switches": {"1": True}},
                "expected": "UNKNOWN",
                "expected_diagnostic": {"event_id": 11, "reason": "switch_2_state_unknown"},
                "compare": False,
            },
        ],
    },
    {
        "kind": "higher_page_priority",
        "project": EXPERIMENT_ROOT / "r07-upper-priority-2026-12-14/project/SGD Maker QA Fixture",
        "page1_condition": {
            "switch_a": False,
            "switch_b": False,
            "variable": False,
            "item": False,
            "actor": False,
            "timer": False,
            "timer2": False,
        },
        "page2_condition": {"variable": True, "variable_id": 100},
        "default_runtime": {},
        "scenarios": [
            {"state": {"variables": {"100": 0}}, "expected": "BLOCKED"},
            {"state": {"variables": {"100": 1}}, "expected": "PASSABLE"},
            {
                "state": {},
                "expected": "UNKNOWN",
                "expected_diagnostic": {"event_id": 11, "reason": "variable_100_state_unknown"},
                "compare": False,
            },
        ],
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
                "clientInfo": {"name": "sgd-maker-event-condition-qa", "version": "1.0"},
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
        if len(tools) != 16 or names & {
            "change_set_stage", "change_set_recover", "change_set_approve", "change_set_apply", "change_set_undo"
        } or "npc_candidate_plan" not in names:
            raise RuntimeError("MCP must expose the 16-tool read-only catalog and no mutation tools.")
        inspect = call_tool(process, 3, "project_inspect", {})
        if inspect.get("snapshot_consistent") is not True:
            raise RuntimeError("Project snapshot is inconsistent.")
        event = call_tool(process, 4, "event_read", {"map_id": 2, "event_id": 11})["data"]["event"]
        pages = {p["id"]: p for p in event["page_details"]}
        for page_key in ("page1_condition", "page2_condition"):
            if page_key in case:
                page_id = int(page_key[4])
                for field, expected_value in case[page_key].items():
                    if pages[page_id]["condition"].get(field) != expected_value:
                        raise RuntimeError(f"Page {page_id} condition {field} differs from the reviewed case.")

        scenarios = case.get("scenarios")
        if scenarios is None:
            scenarios = [
                {"state": {case["state_key"]: {case["state_id"]: value}}, "expected": "BLOCKED" if value else "PASSABLE"}
                for value in (False, True)
            ]
        for index, scenario in enumerate(scenarios):
            runtime = {**case.get("default_runtime", {"variables": {"100": 0}}), **scenario["state"]}
            response = call_tool(
                process,
                5 + index,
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
            if rust != scenario["expected"]:
                raise RuntimeError(f"{case['kind']} scenario {index}: expected {scenario['expected']}, Rust={rust}")
            if "expected_diagnostic" in scenario:
                data = response.get("data", {})
                diagnostics = data.get("details", {}).get("event_collision", {}).get("diagnostics", [])
                expected_diagnostic = scenario["expected_diagnostic"]
                if (
                    data.get("analysis_complete") is not False
                    or data.get("details", {}).get("event_collision", {}).get("status") != "UNKNOWN"
                    or not any(
                        diagnostic.get("event_id") == expected_diagnostic["event_id"]
                        and diagnostic.get("reason") == expected_diagnostic["reason"]
                        for diagnostic in diagnostics
                    )
                ):
                    raise RuntimeError(
                        f"{case['kind']} scenario {index}: UNKNOWN lacked expected missing-state diagnostic "
                        f"{expected_diagnostic}; data={data}"
                    )
            if scenario.get("compare", True) is False:
                if case["kind"] == "higher_page_priority":
                    page_request = {
                        "schema_version": 1,
                        "operation": "event_page",
                        "case_id": f"{case['kind']}-page-missing-state-{index}",
                        "project": str(project),
                        "map_id": 2,
                        "event_id": 11,
                        "states": [runtime],
                    }
                    rejected = subprocess.run(
                        [str(runner.resolve(strict=True))],
                        input=json.dumps(page_request) + "\n",
                        capture_output=True,
                        text=True,
                        timeout=30,
                        check=False,
                    )
                    if rejected.returncode == 0 or "variables ID 100" not in rejected.stderr:
                        raise RuntimeError(
                            "event_page must reject an omitted active-page condition value; "
                            f"returncode={rejected.returncode}, stderr={rejected.stderr[-1000:]}"
                        )
                    results.append(
                        {
                            "state": scenario["state"],
                            "rust": rust,
                            "diagnostic": scenario.get("expected_diagnostic"),
                            "comparison": "not_compared",
                            "event_page": "rejected_missing_variable_100",
                            "matches": True,
                        }
                    )
                    continue
                results.append(
                    {
                        "state": scenario["state"],
                        "rust": rust,
                        "diagnostic": scenario.get("expected_diagnostic"),
                        "comparison": "not_compared",
                        "matches": True,
                    }
                )
                continue
            easy_request = {
                "schema_version": 1,
                "case_id": f"{case['kind']}-{index}",
                "project": str(project),
                "map_id": 2,
                "from": {"x": 10, "y": 6},
                "direction": "up",
                "variables": runtime.get("variables", {}),
                "switches": runtime.get("switches", {}),
                "items": runtime.get("items", {}),
                "actors": runtime.get("actors", {}),
            }
            validate_helper_request(easy_request)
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
            easy = validate_helper_response(
                json.loads(completed.stdout),
                case_id=easy_request["case_id"],
                engine_commit=PLAYER_COMMIT,
            )
            expected = scenario["expected"]
            if rust != expected or easy.get("status") != expected:
                raise RuntimeError(
                    f"{case['kind']} scenario {index}: expected {expected}, Rust={rust}, EasyRPG={easy.get('status')}"
                )
            result = {"state": scenario["state"], "rust": rust, "easyrpg": easy.get("status"), "matches": True}
            if case["kind"] == "higher_page_priority":
                page_request = {
                    "schema_version": 1,
                    "operation": "event_page",
                    "case_id": f"{case['kind']}-active-page-{index}",
                    "project": str(project),
                    "map_id": 2,
                    "event_id": 11,
                    "states": [runtime],
                }
                page_completed = subprocess.run(
                    [str(runner.resolve(strict=True))],
                    input=json.dumps(page_request) + "\n",
                    capture_output=True,
                    text=True,
                    timeout=30,
                    check=False,
                )
                if page_completed.returncode:
                    raise RuntimeError(page_completed.stderr[-1000:])
                page_observation = json.loads(page_completed.stdout)["observations"][0]
                expected_page = 1 if runtime.get("variables", {}).get("100") == 0 else 2
                if page_observation.get("active_page_id") != expected_page:
                    raise RuntimeError(
                        f"{case['kind']} scenario {index}: expected active page {expected_page}, "
                        f"EasyRPG={page_observation.get('active_page_id')}"
                    )
                result["easyrpg_active_page_id"] = expected_page
            results.append(result)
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
        projects = tuple(case["project"] for case in CASES)
        if args.output:
            validate_report_destination(args.output, protected_projects=projects)
        report = {"experiments": [run_project(args.mcp, args.runner, case) for case in CASES]}
    except Exception as error:
        print(f"QA event-condition comparison failed: {error}", file=sys.stderr)
        return 2
    comparisons = [
        case
        for experiment in report["experiments"]
        for case in experiment["cases"]
        if case.get("comparison") != "not_compared"
    ]
    unknown_probes = sum(
        case.get("comparison") == "not_compared"
        for experiment in report["experiments"]
        for case in experiment["cases"]
    )
    add_result_axes(
        report,
        comparison_status=classify_comparison(
            complete=True,
            compared=len(comparisons),
            unknown=0,
            divergences=sum(case.get("matches") is not True for case in comparisons),
            inputs_unchanged=all(item["project_inputs_unchanged"] for item in report["experiments"]),
        ),
    )
    report["expected_unknown_probes"] = unknown_probes
    if args.output:
        write_json_report(report, args.output, protected_projects=projects)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["comparison_status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
