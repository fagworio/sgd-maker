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
    acquire_track_locks,
    flock_path_for_track,
    inspect_track_lock,
    lock_path_for_track,
    release_track_locks,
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


def _bundle_contender_worker(locks_root_str: str, worker_id: int, tracks: list[str], barrier, queue) -> None:
    barrier.wait(timeout=10.0)
    try:
        records = acquire_track_locks(
            goal_id="DAG-1",
            tracks=tracks,
            baseline="abc",
            branch=f"track-{worker_id}",
            worktree=f"/tmp/wt-{worker_id}",
            session_id=f"bundle-worker-{worker_id}",
            locks_root=pathlib.Path(locks_root_str),
        )
        time.sleep(0.25)
        release_track_locks(records, locks_root=pathlib.Path(locks_root_str))
        queue.put(("acquired", worker_id))
    except RuntimeError as exc:
        queue.put(("blocked", worker_id, str(exc)))


class SessionLockTests(unittest.TestCase):
    def test_hold_bundle_cli_holds_and_releases_every_track(self):
        with tempfile.TemporaryDirectory() as tmp:
            proc = subprocess.Popen(
                [
                    sys.executable,
                    str(pathlib.Path(__file__).resolve().parent / "session_lock.py"),
                    "hold-bundle",
                    "--goal-id",
                    "bundle-cli",
                    "--track",
                    "shared-architecture",
                    "--track",
                    "megadrive",
                    "--baseline",
                    "abc",
                    "--branch",
                    "codex/test",
                    "--worktree",
                    "/tmp/wt",
                    "--session-id",
                    "cli-bundle",
                    "--locks-root",
                    tmp,
                ],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            try:
                records = json.loads(proc.stdout.readline())
                self.assertEqual([record["track"] for record in records], ["megadrive", "shared-architecture"])
                self.assertFalse(inspect_track_lock("megadrive", locks_root=pathlib.Path(tmp))["available"])
                self.assertFalse(inspect_track_lock("shared-architecture", locks_root=pathlib.Path(tmp))["available"])
                proc.terminate()
                proc.wait(timeout=5.0)
                self.assertEqual(proc.returncode, 0)
                self.assertTrue(inspect_track_lock("megadrive", locks_root=pathlib.Path(tmp))["available"])
                self.assertTrue(inspect_track_lock("shared-architecture", locks_root=pathlib.Path(tmp))["available"])
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5.0)
                if proc.stdout:
                    proc.stdout.close()
                if proc.stderr:
                    proc.stderr.close()

    def test_independent_track_locks_can_be_held_simultaneously(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            md = acquire_track_lock(
                goal_id="md08",
                track="megadrive",
                baseline="abc",
                branch="track-md",
                worktree="/tmp/md",
                session_id="md-holder",
                locks_root=root,
            )
            ai = None
            try:
                ai = acquire_track_lock(
                    goal_id="r10-12",
                    track="ai-studio",
                    baseline="abc",
                    branch="track-ai",
                    worktree="/tmp/ai",
                    session_id="ai-holder",
                    locks_root=root,
                )
                self.assertFalse(inspect_track_lock("megadrive", locks_root=root)["available"])
                self.assertFalse(inspect_track_lock("ai-studio", locks_root=root)["available"])
            finally:
                if ai is not None:
                    release_track_lock("ai-studio", ai.session_id, locks_root=root)
                release_track_lock("megadrive", md.session_id, locks_root=root)

    def test_opposite_bundle_orders_do_not_deadlock(self):
        with tempfile.TemporaryDirectory() as tmp:
            ctx = multiprocessing.get_context("spawn")
            barrier = ctx.Barrier(2)
            queue = ctx.Queue()
            proc_a = ctx.Process(
                target=_bundle_contender_worker,
                args=(tmp, 1, ["shared-architecture", "megadrive"], barrier, queue),
            )
            proc_b = ctx.Process(
                target=_bundle_contender_worker,
                args=(tmp, 2, ["megadrive", "shared-architecture"], barrier, queue),
            )
            proc_a.start()
            proc_b.start()
            proc_a.join(timeout=10.0)
            proc_b.join(timeout=10.0)
            if proc_a.is_alive():
                proc_a.kill()
                proc_a.join(timeout=5.0)
            if proc_b.is_alive():
                proc_b.kill()
                proc_b.join(timeout=5.0)
            self.assertEqual(proc_a.exitcode, 0)
            self.assertEqual(proc_b.exitcode, 0)
            results = [queue.get(timeout=2.0) for _ in range(2)]
            self.assertEqual(sum(result[0] == "acquired" for result in results), 1, results)
            self.assertEqual(sum(result[0] == "blocked" for result in results), 1, results)

    def test_bundle_acquires_canonical_order_and_releases_in_reverse(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            records = acquire_track_locks(
                goal_id="DAG-1",
                tracks=["shared-architecture", "megadrive"],
                baseline="abc",
                branch="codex/test",
                worktree="/tmp/wt",
                session_id="bundle",
                locks_root=root,
            )
            self.assertEqual([record.track for record in records], ["megadrive", "shared-architecture"])
            self.assertEqual([record.session_id for record in records], ["bundle-megadrive", "bundle-shared-architecture"])
            release_track_locks(records, locks_root=root)
            self.assertTrue(inspect_track_lock("megadrive", locks_root=root)["available"])
            self.assertTrue(inspect_track_lock("shared-architecture", locks_root=root)["available"])

    def test_bundle_conflict_rolls_back_only_acquired_locks(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            owner = acquire_track_lock(
                goal_id="other",
                track="shared-architecture",
                baseline="abc",
                branch="main",
                worktree="/tmp/owner",
                session_id="other-owner",
                locks_root=root,
            )
            try:
                with self.assertRaises(RuntimeError):
                    acquire_track_locks(
                        goal_id="DAG-1",
                        tracks=["shared-architecture", "megadrive"],
                        baseline="abc",
                        branch="codex/test",
                        worktree="/tmp/wt",
                        session_id="bundle-fail",
                        locks_root=root,
                    )
                self.assertTrue(inspect_track_lock("megadrive", locks_root=root)["available"])
                self.assertEqual(
                    inspect_track_lock("shared-architecture", locks_root=root)["owner"]["session_id"],
                    owner.session_id,
                )
            finally:
                release_track_lock("shared-architecture", owner.session_id, locks_root=root)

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
