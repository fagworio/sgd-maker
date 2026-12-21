import pathlib
import tempfile
import unittest

from dag_scheduler import ScheduleError, classify_tasks, load_tasks
from session_lock import acquire_track_lock, inspect_track_lock, release_track_lock


def task(task_id, *, deps=(), locks=(), state="READY"):
    return {
        "id": task_id,
        "depends_on": list(deps),
        "resources": [],
        "files": [],
        "contracts": [],
        "locks": list(locks),
        "acceptance": [],
        "state": state,
    }


class DagSchedulerTests(unittest.TestCase):
    def test_parser_consolidation_declares_both_shared_and_md08_locks(self):
        manifest = pathlib.Path(__file__).resolve().parents[1] / "docs/task-graph.json"
        tasks = {item["id"]: item for item in load_tasks(manifest)}
        self.assertEqual(set(tasks["parser-consolidation"]["locks"]), {"megadrive", "shared-architecture"})

    def test_locked_task_does_not_block_independent_ready_task(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            holder = acquire_track_lock(
                goal_id="md08",
                track="megadrive",
                baseline="abc",
                branch="feat/md08",
                worktree="/tmp/md08",
                session_id="md08-holder",
                locks_root=root,
            )
            tasks = [
                task("base", state="COMPLETED"),
                task("md08", deps=("base",), locks=("megadrive",)),
                task("parser-audit", deps=("base",), locks=("shared-architecture",)),
                task("ir", deps=("parser-audit",)),
            ]
            try:
                states = {item["id"]: item["effective_state"] for item in classify_tasks(tasks, root)}
                self.assertEqual(states, {
                    "base": "COMPLETED",
                    "md08": "WAITING_LOCK",
                    "parser-audit": "READY",
                    "ir": "WAITING_DEPENDENCY",
                })
            finally:
                release_track_lock("megadrive", holder.session_id, locks_root=root)

    def test_lock_probe_reports_owner_and_does_not_release_or_replace_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            holder = acquire_track_lock(
                goal_id="track-a",
                track="renderer",
                baseline="abc",
                branch="track/a",
                worktree="/tmp/a",
                session_id="owner-a",
                locks_root=root,
            )
            try:
                result = inspect_track_lock("renderer", locks_root=root)
                self.assertFalse(result["available"])
                self.assertEqual(result["owner"]["session_id"], holder.session_id)
                with self.assertRaises(RuntimeError):
                    acquire_track_lock(
                        goal_id="track-b",
                        track="renderer",
                        baseline="abc",
                        branch="track/b",
                        worktree="/tmp/b",
                        session_id="owner-b",
                        locks_root=root,
                    )
            finally:
                release_track_lock("renderer", holder.session_id, locks_root=root)

    def test_in_progress_requires_matching_live_lock_holder(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            active = task("active", locks=("runtime",), state="IN_PROGRESS")
            active["goal_id"] = "goal-active"
            with self.assertRaisesRegex(ScheduleError, "not backed"):
                classify_tasks([active], root)

            holder = acquire_track_lock(
                goal_id="different-goal",
                track="runtime",
                baseline="abc",
                branch="main",
                worktree="/tmp/runtime",
                session_id="runtime-owner",
                locks_root=root,
            )
            try:
                with self.assertRaisesRegex(ScheduleError, "not backed"):
                    classify_tasks([active], root)
            finally:
                release_track_lock("runtime", holder.session_id, locks_root=root)

    def test_review_required_task_stays_out_of_ready_queue_when_lock_is_free(self):
        with tempfile.TemporaryDirectory() as tmp:
            pending_review = task("r10-12", state="REVIEW_REQUIRED")
            pending_review["review_note"] = "uncommitted worktree changes"
            result = classify_tasks([pending_review], pathlib.Path(tmp))[0]
            self.assertEqual(result["effective_state"], "REVIEW_REQUIRED")

    def test_manifest_rejects_dependency_cycle(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / "tasks.json"
            path.write_text(
                '{"schema_version":1,"tasks":['
                '{"id":"a","depends_on":["b"],"resources":[],"files":[],"contracts":[],"locks":[],"acceptance":[],"state":"READY"},'
                '{"id":"b","depends_on":["a"],"resources":[],"files":[],"contracts":[],"locks":[],"acceptance":[],"state":"READY"}'
                ']}'
            )
            with self.assertRaisesRegex(ScheduleError, "cycle"):
                load_tasks(path)

    def test_manifest_rejects_unknown_dependency_and_invalid_state(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / "tasks.json"
            path.write_text(
                '{"schema_version":1,"tasks":['
                '{"id":"a","depends_on":["missing"],"resources":[],"files":[],"contracts":[],"locks":[],"acceptance":[],"state":"READY"}'
                ']}'
            )
            with self.assertRaisesRegex(ScheduleError, "unknown dependency"):
                load_tasks(path)

            path.write_text(
                '{"schema_version":1,"tasks":['
                '{"id":"a","depends_on":[],"resources":[],"files":[],"contracts":[],"locks":[],"acceptance":[],"state":"PLANNED"}'
                ']}'
            )
            with self.assertRaisesRegex(ScheduleError, "invalid state"):
                load_tasks(path)

            path.write_text(
                '{"schema_version":1,"tasks":['
                '{"id":"a","depends_on":[{}],"resources":[],"files":[],"contracts":[],"locks":[],"acceptance":[],"state":"READY"}'
                ']}'
            )
            with self.assertRaisesRegex(ScheduleError, "array of non-empty strings"):
                load_tasks(path)


if __name__ == "__main__":
    unittest.main()
