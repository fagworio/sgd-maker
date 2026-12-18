#!/usr/bin/env python3
"""Lightweight exclusive per-track session lock (outside project-core)."""

from __future__ import annotations

import dataclasses
import json
import os
import pathlib
import time
import uuid

DEFAULT_LOCKS_ROOT = pathlib.Path.home() / ".local/share/sgd-maker/locks"
DEFAULT_STALE_SEC = 1800.0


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


def _pid_alive(pid: int) -> bool:
    if pid <= 0:
        return False
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False
    except PermissionError:
        return True


def _is_stale(record: SessionLockRecord, now: float, stale_sec: float) -> bool:
    if not _pid_alive(record.pid):
        return True
    return (now - record.heartbeat) > stale_sec


def lock_path_for_track(track: str, locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT) -> pathlib.Path:
    if not track or not all(ch.isalnum() or ch in "-_" for ch in track):
        raise ValueError(f"Invalid track identifier: {track!r}")
    return locks_root / f"track-{track}.lock.json"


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
    """Acquire an exclusive lock for `track`, recovering orphaned locks safely."""
    locks_root.mkdir(parents=True, exist_ok=True)
    path = lock_path_for_track(track, locks_root=locks_root)
    now = time.time()
    record = SessionLockRecord(
        goal_id=goal_id,
        track=track,
        session_id=session_id or f"sess-{uuid.uuid4().hex[:12]}",
        baseline=baseline,
        branch=branch,
        worktree=worktree,
        status="active",
        heartbeat=now,
        checkpoint_revision=checkpoint_revision,
        pid=os.getpid(),
    )

    for _ in range(2):
        try:
            fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o644)
            try:
                os.write(fd, json.dumps(record.to_dict(), indent=2).encode("utf-8"))
            finally:
                os.close(fd)
            return record
        except FileExistsError:
            existing_raw = json.loads(path.read_text(encoding="utf-8"))
            existing = SessionLockRecord.from_dict(existing_raw)
            if _is_stale(existing, now, stale_sec):
                # Recover orphaned/stale lock atomically
                try:
                    path.unlink()
                except FileNotFoundError:
                    pass
                continue
            raise RuntimeError(
                f"Track {track!r} is already locked by active session {existing.session_id!r} (pid={existing.pid}, goal={existing.goal_id!r})"
            )
    raise RuntimeError(f"Failed to acquire lock for track {track!r}")


def refresh_track_lock(
    track: str,
    session_id: str,
    *,
    status: str = "active",
    checkpoint_revision: str | None = None,
    locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT,
) -> SessionLockRecord:
    path = lock_path_for_track(track, locks_root=locks_root)
    existing = SessionLockRecord.from_dict(json.loads(path.read_text(encoding="utf-8")))
    if existing.session_id != session_id:
        raise PermissionError(
            f"Cannot refresh lock for track {track!r}: owned by {existing.session_id!r}, not {session_id!r}"
        )
    existing.heartbeat = time.time()
    existing.status = status
    if checkpoint_revision is not None:
        existing.checkpoint_revision = checkpoint_revision
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(existing.to_dict(), indent=2), encoding="utf-8")
    tmp.replace(path)
    return existing


def release_track_lock(
    track: str,
    session_id: str,
    *,
    locks_root: pathlib.Path = DEFAULT_LOCKS_ROOT,
) -> bool:
    path = lock_path_for_track(track, locks_root=locks_root)
    if not path.exists():
        return False
    existing = SessionLockRecord.from_dict(json.loads(path.read_text(encoding="utf-8")))
    if existing.session_id != session_id:
        raise PermissionError(
            f"Cannot release lock for track {track!r}: owned by {existing.session_id!r}, not {session_id!r}"
        )
    path.unlink()
    return True
