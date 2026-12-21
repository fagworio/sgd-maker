#!/usr/bin/env python3
"""Dependency-aware task classification using the project's existing track locks."""

from __future__ import annotations

import argparse
import json
import pathlib
import sys
from collections import defaultdict, deque

from session_lock import inspect_track_lock

TASK_STATES = {
    "READY",
    "IN_PROGRESS",
    "WAITING_LOCK",
    "WAITING_DEPENDENCY",
    "BLOCKED",
    "REVIEW_REQUIRED",
    "COMPLETED",
}
TERMINAL_STATES = {"COMPLETED"}


class ScheduleError(ValueError):
    pass


def load_tasks(path: pathlib.Path) -> list[dict]:
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict) or data.get("schema_version") != 1 or not isinstance(data.get("tasks"), list):
        raise ScheduleError("manifest must have schema_version=1 and a tasks array")
    tasks = data["tasks"]
    by_id: dict[str, dict] = {}
    for task in tasks:
        if not isinstance(task, dict) or not isinstance(task.get("id"), str) or not task["id"]:
            raise ScheduleError("each task must have a non-empty string id")
        if task["id"] in by_id:
            raise ScheduleError(f"duplicate task id: {task['id']}")
        state = task.get("state")
        if not isinstance(state, str) or state not in TASK_STATES:
            raise ScheduleError(f"task {task['id']}: invalid state {state!r}")
        for field in ("depends_on", "resources", "files", "contracts", "locks", "acceptance"):
            values = task.get(field)
            if not isinstance(values, list) or any(not isinstance(value, str) or not value for value in values):
                raise ScheduleError(f"task {task['id']}: {field} must be an array of non-empty strings")
        by_id[task["id"]] = task

    indegree: dict[str, int] = {task_id: 0 for task_id in by_id}
    children: dict[str, list[str]] = defaultdict(list)
    for task_id, task in by_id.items():
        if len(set(task["depends_on"])) != len(task["depends_on"]):
            raise ScheduleError(f"task {task_id}: duplicate dependency")
        for dep in task["depends_on"]:
            if dep not in by_id:
                raise ScheduleError(f"task {task_id}: unknown dependency {dep!r}")
            if dep == task_id:
                raise ScheduleError(f"task {task_id}: self dependency")
            indegree[task_id] += 1
            children[dep].append(task_id)

    ready = deque(task_id for task_id, degree in indegree.items() if degree == 0)
    visited = 0
    while ready:
        task_id = ready.popleft()
        visited += 1
        for child in children[task_id]:
            indegree[child] -= 1
            if indegree[child] == 0:
                ready.append(child)
    if visited != len(by_id):
        raise ScheduleError("task dependencies contain a cycle")
    return tasks


def classify_tasks(tasks: list[dict], locks_root: pathlib.Path) -> list[dict]:
    by_id = {task["id"]: task for task in tasks}
    result = []
    for task in tasks:
        item = dict(task)
        current = task["state"]
        if current == "IN_PROGRESS":
            if not task["locks"] or not task.get("goal_id"):
                raise ScheduleError(f"task {task['id']}: IN_PROGRESS requires goal_id and at least one lock")
            for lock in task["locks"]:
                probe = inspect_track_lock(lock, locks_root=locks_root)
                owner = probe["owner"]
                if probe["available"] or owner is None or owner.get("goal_id") != task["goal_id"]:
                    raise ScheduleError(
                        f"task {task['id']}: IN_PROGRESS is not backed by its active {lock!r} lock"
                    )
            item["effective_state"] = current
            item["waiting_for"] = []
            result.append(item)
            continue
        if current in TERMINAL_STATES or current in {"BLOCKED", "REVIEW_REQUIRED"}:
            item["effective_state"] = current
            item["waiting_for"] = []
            result.append(item)
            continue

        incomplete = [dep for dep in task["depends_on"] if by_id[dep]["state"] != "COMPLETED"]
        if incomplete:
            item["effective_state"] = "WAITING_DEPENDENCY"
            item["waiting_for"] = incomplete
            result.append(item)
            continue

        occupied = []
        for lock in task["locks"]:
            probe = inspect_track_lock(lock, locks_root=locks_root)
            if not probe["available"]:
                occupied.append({"track": lock, "owner": probe["owner"]})
        item["effective_state"] = "WAITING_LOCK" if occupied else "READY"
        item["waiting_for"] = occupied
        result.append(item)
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=pathlib.Path)
    parser.add_argument("--locks-root", type=pathlib.Path, default=pathlib.Path.home() / ".local/share/sgd-maker/locks")
    args = parser.parse_args()
    try:
        tasks = load_tasks(args.manifest)
        print(json.dumps({"tasks": classify_tasks(tasks, args.locks_root)}, indent=2))
    except (OSError, json.JSONDecodeError, ScheduleError, ValueError) as exc:
        print(f"dag-scheduler: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
