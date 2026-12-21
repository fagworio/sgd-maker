#!/usr/bin/env python3
"""Exclusive per-track session lock backed by fcntl.flock (outside project-core)."""

from __future__ import annotations

import argparse
import dataclasses
import fcntl
import json
import os
import pathlib
import signal
import sys
import tempfile
import time
import uuid

DEFAULT_LOCKS_ROOT = pathlib.Path.home() / ".local/share/sgd-maker/locks"
DEFAULT_STALE_SEC = 1800.0

# Keep held fcntl.flock file descriptors open for the lifetime of the lock in this process.
_HELD_FLOCK_FDS: dict[tuple[str, str], int] = {}


@dataclasses.dataclass
class SessionLockRecord:
    goal_id: str
    track: str
    session_id: str
    baseline: str
    branch: str
    worktree: str
    status: str
    heartbeat: float
    checkpoint_revision: str
    pid: int

    def to_dict(self) -> dict:
        return dataclasses.asdict(self)

    @classmethod
    def from_dict(cls, data: dict) -> SessionLockRecord:
        return cls(
            goal_id=str(data["goal_id"]),
            track=str(data["track"]),
            session_id=str(data["session_id"]),
            baseline=str(data["baseline"]),
            branch=str(data["branch"]),
            worktree=str(data["worktree"]),
            status=str(data["status"]),
            heartbeat=float(data["heartbeat"]),
            checkpoint_revision=str(data["checkpoint_revision"]),
            pid=int(data["pid"]),
        )


def _validate_track(track: str) -> None:
    if not track or not all(ch.isalnum() or ch in "-_" for ch in track):
        raise ValueError(f"Invalid track identifier: {track!r}")


def lock_path_for_track(track: str, locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT) -> pathlib.Path:
    _validate_track(track)
    return locks_root / f"track-{track}.lock.json"


def flock_path_for_track(track: str, locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT) -> pathlib.Path:
    _validate_track(track)
    return locks_root / f"track-{track}.flock"


def _atomic_write_json(path: pathlib.Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(
        prefix=f".{path.name}.",
        suffix=".tmp",
        dir=str(path.parent),
    )
    tmp_path = pathlib.Path(tmp_name)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as fh:
            fh.write(json.dumps(payload, indent=2))
            fh.flush()
            os.fsync(fh.fileno())
        os.replace(tmp_path, path)
    except BaseException:
        try:
            tmp_path.unlink()
        except FileNotFoundError:
            pass
        raise


def _read_metadata_if_present(path: pathlib.Path) -> SessionLockRecord | None:
    try:
        return SessionLockRecord.from_dict(json.loads(path.read_text(encoding="utf-8")))
    except (FileNotFoundError, json.JSONDecodeError, KeyError, ValueError):
        return None


def _close_held_flock(key: tuple[str, str]) -> None:
    fd = _HELD_FLOCK_FDS.pop(key, None)
    if fd is not None:
        try:
            fcntl.flock(fd, fcntl.LOCK_UN)
        finally:
            os.close(fd)


def acquire_track_lock(
    *,
    goal_id: str,
    track: str,
    baseline: str,
    branch: str,
    worktree: str,
    checkpoint_revision: str = "",
    session_id: str | None = None,
    locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT,
    stale_sec: float = DEFAULT_STALE_SEC,
) -> SessionLockRecord:
    """Acquire an exclusive kernel fcntl.flock on a stable inode and write atomic JSON metadata."""
    del stale_sec  # Kernel flock guarantees exclusion even across crashed holders.
    _validate_track(track)
    locks_root.mkdir(parents=True, exist_ok=True)
    canonical_root = str(locks_root.resolve())
    key = (canonical_root, track)
    flock_path = flock_path_for_track(track, locks_root=locks_root)
    meta_path = lock_path_for_track(track, locks_root=locks_root)

    if key in _HELD_FLOCK_FDS:
        existing = _read_metadata_if_present(meta_path)
        detail = (
            f"active session {existing.session_id!r} (pid={existing.pid}, goal={existing.goal_id!r})"
            if existing is not None
            else f"current process pid={os.getpid()}"
        )
        raise RuntimeError(f"Track {track!r} is already locked by {detail}")

    fd = os.open(flock_path, os.O_CREAT | os.O_RDWR, 0o644)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        os.close(fd)
        existing = _read_metadata_if_present(meta_path)
        if existing is not None:
            raise RuntimeError(
                f"Track {track!r} is already locked by active session {existing.session_id!r} (pid={existing.pid}, goal={existing.goal_id!r})"
            ) from None
        raise RuntimeError(f"Track {track!r} is already locked by another active process") from None
    except BaseException:
        os.close(fd)
        raise

    record = SessionLockRecord(
        goal_id=goal_id,
        track=track,
        session_id=session_id or f"sess-{uuid.uuid4().hex[:12]}",
        baseline=baseline,
        branch=branch,
        worktree=worktree,
        status="active",
        heartbeat=time.time(),
        checkpoint_revision=checkpoint_revision,
        pid=os.getpid(),
    )
    try:
        _atomic_write_json(meta_path, record.to_dict())
    except BaseException:
        try:
            fcntl.flock(fd, fcntl.LOCK_UN)
        finally:
            os.close(fd)
        raise

    _HELD_FLOCK_FDS[key] = fd
    return record


def refresh_track_lock(
    track: str,
    session_id: str,
    *,
    status: str = "active",
    checkpoint_revision: str | None = None,
    locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT,
) -> SessionLockRecord:
    meta_path = lock_path_for_track(track, locks_root=locks_root)
    existing = SessionLockRecord.from_dict(json.loads(meta_path.read_text(encoding="utf-8")))
    if existing.session_id != session_id:
        raise PermissionError(
            f"Cannot refresh lock for track {track!r}: owned by {existing.session_id!r}, not {session_id!r}"
        )
    existing.heartbeat = time.time()
    existing.status = status
    if checkpoint_revision is not None:
        existing.checkpoint_revision = checkpoint_revision
    _atomic_write_json(meta_path, existing.to_dict())
    return existing


def release_track_lock(
    track: str,
    session_id: str,
    *,
    locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT,
) -> bool:
    meta_path = lock_path_for_track(track, locks_root=locks_root)
    if not meta_path.exists():
        return False
    existing = SessionLockRecord.from_dict(json.loads(meta_path.read_text(encoding="utf-8")))
    if existing.session_id != session_id:
        raise PermissionError(
            f"Cannot release lock for track {track!r}: owned by {existing.session_id!r}, not {session_id!r}"
        )
    try:
        meta_path.unlink()
    except FileNotFoundError:
        pass
    key = (str(locks_root.resolve()), track)
    _close_held_flock(key)
    return True


def inspect_track_lock(
    track: str,
    *,
    locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT,
) -> dict[str, object]:
    """Probe the kernel lock without changing its metadata or disturbing its owner."""
    flock_path = flock_path_for_track(track, locks_root=locks_root)
    meta_path = lock_path_for_track(track, locks_root=locks_root)
    metadata = _read_metadata_if_present(meta_path)
    if not flock_path.exists():
        return {"track": track, "available": True, "owner": None}

    fd = os.open(flock_path, os.O_RDWR)
    try:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            owner = metadata.to_dict() if metadata is not None else None
            return {"track": track, "available": False, "owner": owner}
        else:
            fcntl.flock(fd, fcntl.LOCK_UN)
            return {"track": track, "available": True, "owner": None}
    finally:
        os.close(fd)


def acquire_track_locks(
    *,
    goal_id: str,
    tracks: list[str],
    baseline: str,
    branch: str,
    worktree: str,
    checkpoint_revision: str = "",
    session_id: str | None = None,
    locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT,
) -> list[SessionLockRecord]:
    """Acquire a lock bundle in canonical order, rolling back only this bundle on failure."""
    ordered = sorted(set(tracks))
    if not ordered:
        raise ValueError("at least one track lock is required")
    if len(ordered) != len(tracks):
        raise ValueError("duplicate track lock in bundle")
    acquired: list[SessionLockRecord] = []
    try:
        for track in ordered:
            suffix = f"-{track}" if session_id is not None and len(ordered) > 1 else ""
            acquired.append(
                acquire_track_lock(
                    goal_id=goal_id,
                    track=track,
                    baseline=baseline,
                    branch=branch,
                    worktree=worktree,
                    checkpoint_revision=checkpoint_revision,
                    session_id=f"{session_id}{suffix}" if session_id is not None else None,
                    locks_root=locks_root,
                )
            )
    except BaseException:
        for record in reversed(acquired):
            release_track_lock(record.track, record.session_id, locks_root=locks_root)
        raise
    return acquired


def release_track_locks(
    records: list[SessionLockRecord], *, locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT
) -> None:
    """Release a successfully acquired bundle in reverse canonical order."""
    for record in reversed(records):
        release_track_lock(record.track, record.session_id, locks_root=locks_root)


def _guardian_main(args: argparse.Namespace) -> int:
    locks_root = pathlib.Path(args.locks_root)
    record = acquire_track_lock(
        goal_id=args.goal_id,
        track=args.track,
        baseline=args.baseline,
        branch=args.branch,
        worktree=args.worktree,
        checkpoint_revision=args.checkpoint_revision,
        session_id=args.session_id,
        locks_root=locks_root,
    )
    stop = False

    def _handle_sig(_signum, _frame):
        nonlocal stop
        stop = True

    signal.signal(signal.SIGTERM, _handle_sig)
    signal.signal(signal.SIGINT, _handle_sig)
    print(json.dumps(record.to_dict()), flush=True)
    try:
        while not stop:
            time.sleep(0.5)
    finally:
        release_track_lock(args.track, record.session_id, locks_root=locks_root)
    return 0


def _bundle_guardian_main(args: argparse.Namespace) -> int:
    locks_root = pathlib.Path(args.locks_root)
    records = acquire_track_locks(
        goal_id=args.goal_id,
        tracks=args.track,
        baseline=args.baseline,
        branch=args.branch,
        worktree=args.worktree,
        checkpoint_revision=args.checkpoint_revision,
        session_id=args.session_id,
        locks_root=locks_root,
    )
    stop = False

    def _handle_sig(_signum, _frame):
        nonlocal stop
        stop = True

    signal.signal(signal.SIGTERM, _handle_sig)
    signal.signal(signal.SIGINT, _handle_sig)
    print(json.dumps([record.to_dict() for record in records]), flush=True)
    try:
        while not stop:
            time.sleep(0.5)
    finally:
        release_track_locks(records, locks_root=locks_root)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Manage exclusive fcntl.flock track locks.")
    sub = parser.add_subparsers(dest="cmd", required=True)
    hold = sub.add_parser("hold", help="Acquire lock and hold it until SIGTERM/SIGINT.")
    hold.add_argument("--goal-id", required=True)
    hold.add_argument("--track", required=True)
    hold.add_argument("--baseline", required=True)
    hold.add_argument("--branch", required=True)
    hold.add_argument("--worktree", required=True)
    hold.add_argument("--checkpoint-revision", default="")
    hold.add_argument("--session-id", default=None)
    hold.add_argument("--locks-root", default=str(DEFAULT_LOCKS_ROOT))
    bundle = sub.add_parser("hold-bundle", help="Acquire ordered track locks and hold them as one session.")
    bundle.add_argument("--goal-id", required=True)
    bundle.add_argument("--track", action="append", required=True)
    bundle.add_argument("--baseline", required=True)
    bundle.add_argument("--branch", required=True)
    bundle.add_argument("--worktree", required=True)
    bundle.add_argument("--checkpoint-revision", default="")
    bundle.add_argument("--session-id", default=None)
    bundle.add_argument("--locks-root", default=str(DEFAULT_LOCKS_ROOT))
    probe = sub.add_parser("probe", help="Report kernel lock availability without taking ownership.")
    probe.add_argument("--track", required=True)
    probe.add_argument("--locks-root", default=str(DEFAULT_LOCKS_ROOT))
    args = parser.parse_args()
    if args.cmd == "hold":
        return _guardian_main(args)
    if args.cmd == "hold-bundle":
        return _bundle_guardian_main(args)
    if args.cmd == "probe":
        print(json.dumps(inspect_track_lock(args.track, locks_root=pathlib.Path(args.locks_root))))
        return 0
    return 2


if __name__ == "__main__":
    sys.exit(main())
