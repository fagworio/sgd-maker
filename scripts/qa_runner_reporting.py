"""Safe report writing and explicit QA Runner result classification."""

from __future__ import annotations

import json
import os
import stat
from pathlib import Path
from typing import Any, Iterable


WORKSPACE = Path(__file__).resolve().parent.parent
PROJECT_MARKERS = {
    "RPG_RT.ini",
    "RPG_RT.lmt",
    "RPG_RT.ldb",
    "RPG_RT.exe",
    ".r3proj",
}
CARDINAL_DIRECTIONS = {"up", "right", "down", "left"}


def validate_helper_request(request: Any) -> None:
    if (
        not isinstance(request, dict)
        or not isinstance(request.get("schema_version"), int)
        or isinstance(request.get("schema_version"), bool)
        or request["schema_version"] != 1
    ):
        raise ValueError("EasyRPG helper request must use object schema_version 1.")
    if not isinstance(request.get("case_id"), str) or not request["case_id"]:
        raise ValueError("EasyRPG helper request requires a non-empty case_id.")
    if not isinstance(request.get("project"), str) or not Path(request["project"]).is_absolute():
        raise ValueError("EasyRPG helper request requires an absolute project path.")
    if not isinstance(request.get("map_id"), int) or isinstance(request["map_id"], bool) or request["map_id"] <= 0:
        raise ValueError("EasyRPG helper request requires a positive map_id.")
    direction = request.get("direction")
    if not isinstance(direction, str) or direction not in CARDINAL_DIRECTIONS:
        raise ValueError("EasyRPG helper request direction must be cardinal.")
    for key in ("from",):
        position = request.get(key)
        if not isinstance(position, dict) or any(
            not isinstance(position.get(axis), int) or isinstance(position.get(axis), bool) or position[axis] < 0
            for axis in ("x", "y")
        ):
            raise ValueError(f"EasyRPG helper request requires a non-negative {key} position.")
    for key in ("switches", "variables", "items", "actors"):
        values = request.get(key, {})
        if not isinstance(values, dict) or any(
            not isinstance(identifier, str)
            or not identifier.isdecimal()
            or not 0 < int(identifier) < 2**31
            or (key != "variables" and not isinstance(value, bool))
            or (
                key == "variables"
                and (
                    not isinstance(value, int)
                    or isinstance(value, bool)
                    or not -(2**31) <= value < 2**31
                )
            )
            for identifier, value in values.items()
        ):
            raise ValueError(f"EasyRPG helper request {key} must be a map of positive IDs to valid states.")


def validate_helper_response(response: Any, *, case_id: str, engine_commit: str) -> dict[str, Any]:
    if not isinstance(response, dict):
        raise ValueError("EasyRPG helper response must be a JSON object.")
    schema_version = response.get("schema_version")
    if (
        not isinstance(schema_version, int)
        or isinstance(schema_version, bool)
        or schema_version != 1
        or response.get("case_id") != case_id
    ):
        raise ValueError("EasyRPG helper response schema or case identity is invalid.")
    if response.get("engine_commit") != engine_commit:
        raise ValueError("EasyRPG helper response engine commit is unexpected.")
    status = response.get("status")
    if not isinstance(status, str) or status not in {"PASSABLE", "BLOCKED"}:
        raise ValueError("EasyRPG helper response status is invalid.")
    position = response.get("to")
    if not isinstance(position, dict) or any(
        not isinstance(position.get(axis), int) or isinstance(position.get(axis), bool) or position[axis] < 0
        for axis in ("x", "y")
    ):
        raise ValueError("EasyRPG helper response must include non-negative resulting coordinates.")
    if not isinstance(response.get("move_accepted"), bool):
        raise ValueError("EasyRPG helper response move_accepted must be boolean.")
    return response


def classify_comparison(
    *,
    complete: bool,
    compared: int,
    unknown: int,
    divergences: int,
    inputs_unchanged: bool,
) -> str:
    if not inputs_unchanged:
        return "INTEGRITY_FAILURE"
    if divergences:
        return "DIVERGENCE"
    if not complete:
        return "INCOMPLETE"
    if compared == 0:
        return "NO_COMPARABLE_EDGES"
    if unknown:
        return "PARTIAL"
    return "PASS"


def _is_within(candidate: Path, root: Path) -> bool:
    try:
        candidate.relative_to(root)
        return True
    except ValueError:
        return False


def validate_report_destination(
    destination: Path,
    *,
    protected_projects: Iterable[Path] = (),
    workspace: Path = WORKSPACE,
) -> Path:
    raw = destination.expanduser().absolute()
    if raw.suffix.lower() != ".json":
        raise ValueError("Report destination must have a .json suffix.")
    if raw.exists() or raw.is_symlink():
        raise ValueError("Refusing to overwrite an existing report destination.")
    parent = raw.parent.resolve(strict=True)
    if not parent.is_dir():
        raise ValueError("Report parent must be an existing directory.")
    candidate = parent / raw.name
    if _is_within(candidate, workspace.resolve(strict=True)):
        raise ValueError("Report destination must be outside the source workspace.")
    for project in protected_projects:
        project_root = project.expanduser().resolve(strict=True)
        if _is_within(candidate, project_root):
            raise ValueError("Report destination must be outside every project input.")
    for ancestor in (candidate, *candidate.parents):
        if any((ancestor / marker).exists() for marker in PROJECT_MARKERS):
            raise ValueError("Report destination is inside or above an RPG Maker project root.")
    # Refuse symlinked parent components so a path cannot be redirected after validation.
    current = raw.parent
    while current != current.parent:
        if current.is_symlink():
            raise ValueError("Report destination cannot use symlinked path components.")
        current = current.parent
    return candidate


def write_json_report(
    report: dict[str, Any],
    destination: Path,
    *,
    protected_projects: Iterable[Path] = (),
    workspace: Path = WORKSPACE,
) -> None:
    target = validate_report_destination(
        destination, protected_projects=protected_projects, workspace=workspace
    )
    data = (json.dumps(report, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    fd = os.open(target, flags, stat.S_IRUSR | stat.S_IWUSR)
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
    except BaseException:
        try:
            target.unlink()
        except OSError:
            pass
        raise


def add_result_axes(
    report: dict[str, Any],
    *,
    comparison_status: str,
    execution_status: str = "COMPLETED",
    observed_original_cases: int = 0,
    original_case_count: int = 0,
) -> dict[str, Any]:
    report["execution_status"] = execution_status
    report["comparison_status"] = comparison_status
    report["status"] = comparison_status  # compatibility for existing consumers
    report["original_engine_homologation"] = {
        "status": "PARTIAL" if observed_original_cases else "NOT_RUN",
        "observed_cases": observed_original_cases,
        "total_cases": original_case_count,
        "this_run": "no live RPG Maker session was used",
    }
    return report
