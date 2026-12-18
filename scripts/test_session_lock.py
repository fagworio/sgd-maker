import json
import multiprocessing
import pathlib
import subprocess
import sys
import tempfile
import time
import unittest

from session_lock import (
    acquire_track_lock,
    flock_path_for_track,
    lock_path_for_track,
    refresh_track_lock,
    release_track_lock,
)


def _contender_worker(
    locks_root_str: str,
    track: str,
    worker_id: int,
    barrier,
    queue,
) -> None:
    root = pathlib.Path(locks_root_str)
    barrier.wait(timeout=10.0)
    try:
        rec = acquire_track_lock(
            goal_id="R10.08-D",
            track=track,
            baseline="254ffea",
            branch="main",
            worktree="/tmp/wt",
            session_id=f"worker-{worker_id}",
            locks_root=root,
        )
        time.sleep(0.35)
        release_track_lock(track, rec.session_id, locks_root=root)
        queue.put(("acquired", worker_id))
    except RuntimeError as exc:
        queue.put(("blocked", worker_id, str(exc)))


class SessionLockTests(unittest.TestCase):
    def test_exclusive_acquire_refresh_and_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            rec = acquire_track_lock(
                goal_id="R10.08-D",
                track="ai-studio",
                baseline="254ffea",
                branch="main",
                worktree="/tmp/wt",
                checkpoint_revision="254ffea",
                session_id="sess-1",
                locks_root=root,
            )
            self.assertEqual(rec.status, "active")
            self.assertTrue(flock_path_for_track("ai-studio", locks_root=root).exists())

            with self.assertRaises(RuntimeError):
                acquire_track_lock(
                    goal_id="R10.08-D",
                    track="ai-studio",
                    baseline="254ffea",
                    branch="main",
                    worktree="/tmp/wt",
                    session_id="sess-2",
                    locks_root=root,
                )

            with self.assertRaises(PermissionError):
                release_track_lock("ai-studio", "sess-2", locks_root=root)

            updated = refresh_track_lock(
                "ai-studio", "sess-1", status="completed", checkpoint_revision="abc123", locks_root=root
            )
            self.assertEqual(updated.checkpoint_revision, "abc123")
            self.assertTrue(release_track_lock("ai-studio", "sess-1", locks_root=root))
            self.assertFalse(lock_path_for_track("ai-studio", locks_root=root).exists())

    def test_multiprocess_race_allows_exactly_one_holder(self):
        with tempfile.TemporaryDirectory() as tmp:
            ctx = multiprocessing.get_context("spawn")
            n_workers = 6
            barrier = ctx.Barrier(n_workers)
            queue = ctx.Queue()
            procs = [
                ctx.Process(
                    target=_contender_worker,
                    args=(tmp, "ai-studio", idx, barrier, queue),
                )
                for idx in range(n_workers)
            ]
            for p in procs:
                p.start()
            for p in procs:
                p.join(timeout=15.0)
                self.assertEqual(p.exitcode, 0)

            results = [queue.get(timeout=2.0) for _ in range(n_workers)]
            acquired = [r for r in results if r[0] == "acquired"]
            blocked = [r for r in results if r[0] == "blocked"]
            self.assertEqual(len(acquired), 1, f"expected 1 winner, got {results}")
            self.assertEqual(len(blocked), n_workers - 1)

            # After the winner released, a new acquisition succeeds cleanly.
            root = pathlib.Path(tmp)
            rec = acquire_track_lock(
                goal_id="R10.08-D",
                track="ai-studio",
                baseline="254ffea",
                branch="main",
                worktree="/tmp/wt",
                session_id="after-race",
                locks_root=root,
            )
            self.assertTrue(release_track_lock("ai-studio", rec.session_id, locks_root=root))

    def test_guardian_process_crash_releases_kernel_flock_without_toctou(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            proc = subprocess.Popen(
                [
                    sys.executable,
                    str(pathlib.Path(__file__).resolve().parent / "session_lock.py"),
                    "hold",
                    "--goal-id",
                    "R10.08-D",
                    "--track",
                    "ai-studio",
                    "--baseline",
                    "254ffea",
                    "--branch",
                    "main",
                    "--worktree",
                    "/tmp/wt",
                    "--session-id",
                    "guardian-1",
                    "--locks-root",
                    str(root),
                ],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            try:
                line = proc.stdout.readline()
                info = json.loads(line)
                self.assertEqual(info["session_id"], "guardian-1")

                with self.assertRaises(RuntimeError):
                    acquire_track_lock(
                        goal_id="R10.08-D",
                        track="ai-studio",
                        baseline="254ffea",
                        branch="main",
                        worktree="/tmp/wt",
                        session_id="contender",
                        locks_root=root,
                    )

                # Simulate hard crash (SIGKILL): kernel releases flock immediately
                proc.kill()
                proc.wait(timeout=5.0)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5.0)
                if proc.stdout:
                    proc.stdout.close()
                if proc.stderr:
                    proc.stderr.close()

            rec = acquire_track_lock(
                goal_id="R10.08-D",
                track="ai-studio",
                baseline="254ffea",
                branch="main",
                worktree="/tmp/wt",
                session_id="recovered-after-sigkill",
                locks_root=root,
            )
            self.assertEqual(rec.session_id, "recovered-after-sigkill")
            self.assertTrue(release_track_lock("ai-studio", rec.session_id, locks_root=root))


if __name__ == "__main__":
    unittest.main()
