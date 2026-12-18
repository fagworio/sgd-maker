import json
import pathlib
import tempfile
import time
import unittest

from session_lock import (
    acquire_track_lock,
    lock_path_for_track,
    refresh_track_lock,
    release_track_lock,
)


class SessionLockTests(unittest.TestCase):
    def test_exclusive_acquire_refresh_and_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            rec = acquire_track_lock(
                goal_id="R10.08-C",
                track="A",
                baseline="47126c7",
                branch="main",
                worktree="/tmp/wt",
                checkpoint_revision="47126c7",
                session_id="sess-1",
                locks_root=root,
            )
            self.assertEqual(rec.status, "active")

            with self.assertRaises(RuntimeError):
                acquire_track_lock(
                    goal_id="R10.08-C",
                    track="A",
                    baseline="47126c7",
                    branch="main",
                    worktree="/tmp/wt",
                    session_id="sess-2",
                    locks_root=root,
                )

            with self.assertRaises(PermissionError):
                release_track_lock("A", "sess-2", locks_root=root)

            updated = refresh_track_lock(
                "A", "sess-1", status="completed", checkpoint_revision="abc123", locks_root=root
            )
            self.assertEqual(updated.checkpoint_revision, "abc123")
            self.assertTrue(release_track_lock("A", "sess-1", locks_root=root))
            self.assertFalse(lock_path_for_track("A", locks_root=root).exists())

    def test_recovers_orphaned_lock_from_dead_pid_or_expired_heartbeat(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            path = lock_path_for_track("B", locks_root=root)
            path.write_text(
                json.dumps(
                    {
                        "goal_id": "MD01",
                        "track": "B",
                        "session_id": "orphan-sess",
                        "baseline": "82f3a15",
                        "branch": "feat/md01-ir-model",
                        "worktree": "/tmp/md01",
                        "status": "active",
                        "heartbeat": time.time() - 10,
                        "checkpoint_revision": "30f1e43",
                        "pid": 999999999,
                    }
                ),
                encoding="utf-8",
            )
            recovered = acquire_track_lock(
                goal_id="MD02",
                track="B",
                baseline="47126c7",
                branch="feat/md02",
                worktree="/tmp/md02",
                session_id="sess-new",
                locks_root=root,
            )
            self.assertEqual(recovered.session_id, "sess-new")
            self.assertTrue(release_track_lock("B", "sess-new", locks_root=root))


if __name__ == "__main__":
    unittest.main()
