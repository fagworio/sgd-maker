#!/usr/bin/env python3
"""Reusable, hardened QA helper for disposable RM2K3 fixture cycles (R10.08+)."""

from __future__ import annotations

import hashlib
import json
import os
import pathlib
import queue
import re
import shutil
import signal
import subprocess
import tempfile
import threading
import time
import xml.etree.ElementTree as ET
from collections import deque
from dataclasses import dataclass, field


DISPOSABLE_FORMAT = "sgd-maker-disposable-copy-v1"
SLUG_PATTERN = re.compile(r"^[a-zA-Z0-9][a-zA-Z0-9_-]{0,63}$")
DEFAULT_MCP_TIMEOUT_SEC = 55.0
DEFAULT_DISK_SAFETY_MARGIN_BYTES = 128 * 1024 * 1024
PENDING_TRANSACTION_STATES = frozenset(
    {"staged", "approved", "applying", "undoing", "indeterminate"}
)


class DiskSpaceError(RuntimeError):
    """Raised when free disk space is below the required preflight + safety margin."""
DEFAULT_EXPERIMENTS_ROOT = (
    pathlib.Path.home() / ".local/share/sgd-maker/qa-fixtures/experiments"
)
DEFAULT_BASE_FIXTURE = (
    pathlib.Path.home() / ".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"
)

GATE_PASS = "PASS"
GATE_FAIL = "FAIL"
GATE_BLOCKED = "BLOCKED"
GATE_NOT_RUN = "NOT_RUN"
GATE_INCOMPLETE = "INCOMPLETE"
VALID_GATE_STATES = {GATE_PASS, GATE_FAIL, GATE_BLOCKED, GATE_NOT_RUN}

REQUIRED_GATES_BY_PROFILE: dict[str, tuple[str, ...]] = {
    "database_item": (
        "preview",
        "apply",
        "liblcf_readback",
        "editor_rm2k3",
        "runtime_test",
        "recover",
        "undo_hashes",
    ),
    "database_equipment": (
        "preview",
        "apply",
        "liblcf_readback",
        "editor_rm2k3",
        "runtime_test",
        "recover",
        "undo_hashes",
    ),
    "database_skill": (
        "preview",
        "apply",
        "liblcf_readback",
        "editor_rm2k3",
        "runtime_test",
        "recover",
        "undo_hashes",
    ),
    "database_class": (
        "preview",
        "apply",
        "liblcf_readback",
        "editor_rm2k3",
        "runtime_test",
        "recover",
        "undo_hashes",
    ),
    "database_actor_class": (
        "preview",
        "apply",
        "liblcf_readback",
        "editor_rm2k3",
        "runtime_test",
        "recover",
        "undo_hashes",
    ),
}


def sha256_file(path: pathlib.Path) -> str:
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def canonical_proposal_sha256(proposal: dict) -> str:
    # Match serde_json::to_vec(Value): UTF-8 characters are emitted directly,
    # rather than escaped as ASCII \uXXXX sequences.
    payload = json.dumps(
        proposal, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    ).encode("utf-8")
    return "sha256:" + hashlib.sha256(payload).hexdigest()


def validate_slug(slug: str) -> str:
    if not isinstance(slug, str) or not SLUG_PATTERN.match(slug) or ".." in slug:
        raise ValueError(f"Invalid QA slug: {slug!r}")
    return slug


def assert_no_symlinks_in_path(target: pathlib.Path, stop_at: pathlib.Path | None = None) -> None:
    current = target
    while True:
        if current.is_symlink():
            raise ValueError(f"Symbolic link is not allowed in QA path: {current}")
        if stop_at is not None and current == stop_at:
            break
        parent = current.parent
        if parent == current:
            break
        current = parent


def assert_contained_within(
    child: pathlib.Path,
    parent: pathlib.Path,
) -> tuple[pathlib.Path, pathlib.Path]:
    assert_no_symlinks_in_path(parent)
    assert_no_symlinks_in_path(child, stop_at=parent)
    resolved_parent = parent.resolve(strict=True)
    resolved_child = child.resolve(strict=False)
    try:
        rel = resolved_child.relative_to(resolved_parent)
    except ValueError as exc:
        raise ValueError(
            f"Path {child} escapes authorized QA root {parent}"
        ) from exc
    if str(rel) in ("", "."):
        raise ValueError("Target path cannot be the QA root directory itself")
    return resolved_child, resolved_parent


def compute_fixture_manifest(project_dir: pathlib.Path) -> dict:
    assert_no_symlinks_in_path(project_dir)
    critical_files = [
        project_dir / name
        for name in ("RPG_RT.ldb", "RPG_RT.lmt", "RPG_RT.ini", "RPG_RT.exe")
    ]
    critical_files.extend(sorted(project_dir.glob("Map*.lmu")))
    file_hashes: dict[str, str] = {}
    for path in critical_files:
        if path.is_symlink():
            raise ValueError(f"Fixture file cannot be a symlink: {path}")
        if path.is_file():
            file_hashes[path.name] = sha256_file(path)
    if not file_hashes:
        raise ValueError(f"No LCF/project files found in fixture: {project_dir}")
    digest_payload = json.dumps(
        file_hashes, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")
    return {
        "source_manifest_sha256": "sha256:" + hashlib.sha256(digest_payload).hexdigest(),
        "files": file_hashes,
    }


def validate_disposable_marker(
    project_dir: pathlib.Path,
    expected_root: pathlib.Path | None = None,
    verify_manifest: bool = False,
) -> dict:
    if expected_root is not None:
        assert_contained_within(project_dir, expected_root)
    else:
        assert_no_symlinks_in_path(project_dir)
    if not project_dir.is_dir():
        raise FileNotFoundError(f"QA project directory does not exist: {project_dir}")
    marker_path = project_dir / ".sgd-maker-disposable.json"
    if marker_path.is_symlink() or not marker_path.is_file():
        raise FileNotFoundError(f"Disposable marker missing or invalid: {marker_path}")
    data = json.loads(marker_path.read_text(encoding="utf-8"))
    if data.get("format") != DISPOSABLE_FORMAT:
        raise ValueError(f"Invalid disposable marker format: {data.get('format')}")
    manifest_sha = str(data.get("source_manifest_sha256", ""))
    if not manifest_sha.startswith("sha256:") or len(manifest_sha) != 71:
        raise ValueError("Disposable marker is missing a valid source_manifest_sha256")
    if verify_manifest:
        observed = compute_fixture_manifest(project_dir)
        if observed["source_manifest_sha256"] != manifest_sha:
            raise ValueError(
                "Fixture manifest hash does not match .sgd-maker-disposable.json"
            )
    return data


def _dir_size_bytes(root: pathlib.Path) -> int:
    total = 0
    for item in root.rglob("*"):
        if item.is_file() and not item.is_symlink():
            total += item.stat().st_size
    return total


def estimate_qa_workspace_bytes(
    base_fixture: pathlib.Path,
    evidence_reserve_bytes: int = 16 * 1024 * 1024,
) -> int:
    """Estimate disk bytes required for fixture clone, backups, staging, and evidence."""
    fixture_bytes = _dir_size_bytes(base_fixture) if base_fixture.is_dir() else 0
    return fixture_bytes * 3 + evidence_reserve_bytes


def ensure_sufficient_disk_space(
    target_dir: pathlib.Path,
    required_bytes: int,
    safety_margin_bytes: int = DEFAULT_DISK_SAFETY_MARGIN_BYTES,
    disk_usage_fn=shutil.disk_usage,
) -> dict[str, int]:
    """Fail fast if free disk space is below `required_bytes + safety_margin_bytes`."""
    probe = target_dir
    while not probe.exists() and probe.parent != probe:
        probe = probe.parent
    usage = disk_usage_fn(probe)
    needed_total = required_bytes + safety_margin_bytes
    if usage.free < needed_total:
        raise DiskSpaceError(
            f"Insufficient disk space at {probe}: free={usage.free} bytes < needed={needed_total} "
            f"(estimated={required_bytes} + margin={safety_margin_bytes})"
        )
    return {
        "free_bytes": int(usage.free),
        "required_bytes": int(required_bytes),
        "safety_margin_bytes": int(safety_margin_bytes),
    }


def has_pending_or_active_transactions(staging_dir: pathlib.Path) -> bool:
    """Return True if staging contains active journals, pending states, or incomplete recovery."""
    if not staging_dir.exists():
        return False
    for path in staging_dir.rglob("*.json"):
        if path.name not in ("journal.json", "manifest.json", "state.json"):
            continue
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except Exception:
            return True
        if isinstance(data, dict):
            state = str(data.get("state", "")).lower()
            recovery = str(data.get("recovery_status", "")).lower()
            if state in PENDING_TRANSACTION_STATES or (state == "" and path.name == "journal.json"):
                return True
            if recovery and recovery != "complete":
                return True
    return False


def cleanup_completed_disposable_qa_dirs(
    experiments_root: pathlib.Path,
    completed_slugs: list[str],
    retain_evidence_dir: pathlib.Path | None = None,
) -> list[str]:
    """Clean up only explicitly listed completed QA clones after retaining evidence."""
    if not completed_slugs:
        raise ValueError("Refusing indiscriminate cleanup: completed_slugs must be non-empty")
    removed: list[str] = []
    for slug in completed_slugs:
        validate_slug(slug)
        qa_dir = experiments_root / slug
        resolved_target, _ = assert_contained_within(qa_dir, experiments_root)
        if not resolved_target.exists():
            continue
        marker_project = resolved_target / "SGD Maker QA Fixture"
        validate_disposable_marker(marker_project, expected_root=experiments_root)
        if has_pending_or_active_transactions(resolved_target / "staging"):
            raise RuntimeError(
                f"Refusing to remove QA directory with pending/active transaction: {resolved_target}"
            )
        evidence_src = resolved_target / "evidence"
        if retain_evidence_dir is not None and evidence_src.is_dir():
            dest = retain_evidence_dir / slug
            dest.mkdir(parents=True, exist_ok=True)
            for item in evidence_src.iterdir():
                if item.is_file() and not item.is_symlink():
                    shutil.copy2(item, dest / item.name)
        safe_remove_qa_dir(resolved_target, experiments_root=experiments_root)
        removed.append(slug)
    return removed


def safe_remove_qa_dir(
    qa_dir: pathlib.Path,
    experiments_root: pathlib.Path = DEFAULT_EXPERIMENTS_ROOT,
) -> None:
    resolved_target, _ = assert_contained_within(qa_dir, experiments_root)
    if not resolved_target.exists():
        return
    if resolved_target.is_symlink():
        raise ValueError(f"Refusing to remove symlinked QA directory: {resolved_target}")
    marker_project = resolved_target / "SGD Maker QA Fixture"
    validate_disposable_marker(marker_project, expected_root=experiments_root)
    for item in resolved_target.rglob("*"):
        if item.is_symlink():
            raise ValueError(f"Refusing to remove tree containing symlink: {item}")
    shutil.rmtree(resolved_target)


def prepare_disposable_qa_workspace(
    slug: str,
    base_fixture: pathlib.Path = DEFAULT_BASE_FIXTURE,
    experiments_root: pathlib.Path = DEFAULT_EXPERIMENTS_ROOT,
    unique_run: bool = False,
    overwrite_existing: bool = False,
    safety_margin_bytes: int = DEFAULT_DISK_SAFETY_MARGIN_BYTES,
) -> dict[str, pathlib.Path]:
    validate_slug(slug)
    assert_no_symlinks_in_path(base_fixture)
    if not base_fixture.is_dir():
        raise FileNotFoundError(f"Base fixture directory missing: {base_fixture}")
    assert_no_symlinks_in_path(experiments_root)
    experiments_root.mkdir(parents=True, exist_ok=True)
    estimated = estimate_qa_workspace_bytes(base_fixture)
    ensure_sufficient_disk_space(
        experiments_root,
        required_bytes=estimated,
        safety_margin_bytes=safety_margin_bytes,
    )

    run_slug = f"{slug}-{time.strftime('%Y%m%d-%H%M%S')}-{os.getpid()}" if unique_run else slug
    validate_slug(run_slug)
    qa_root = experiments_root / run_slug
    assert_contained_within(qa_root, experiments_root)

    if qa_root.exists():
        if not overwrite_existing:
            raise FileExistsError(
                f"QA workspace already exists (pass unique_run=True or overwrite_existing=True): {qa_root}"
            )
        safe_remove_qa_dir(qa_root, experiments_root=experiments_root)

    manifest = compute_fixture_manifest(base_fixture)
    qa_proj = qa_root / "SGD Maker QA Fixture"
    qa_staging = qa_root / "staging"
    qa_evidence = qa_root / "evidence"
    qa_staging.mkdir(parents=True)
    qa_evidence.mkdir(parents=True)
    shutil.copytree(base_fixture, qa_proj, symlinks=False)

    copied_manifest = compute_fixture_manifest(qa_proj)
    if copied_manifest["source_manifest_sha256"] != manifest["source_manifest_sha256"]:
        raise RuntimeError("Copied QA fixture manifest diverged from base fixture")

    marker = {
        "format": DISPOSABLE_FORMAT,
        "source_manifest_sha256": manifest["source_manifest_sha256"],
        "files": manifest["files"],
    }
    (qa_proj / ".sgd-maker-disposable.json").write_text(
        json.dumps(marker, sort_keys=True, separators=(",", ":")),
        encoding="utf-8",
    )
    validate_disposable_marker(qa_proj, expected_root=experiments_root, verify_manifest=True)
    return {
        "root": qa_root,
        "project": qa_proj,
        "staging": qa_staging,
        "evidence": qa_evidence,
    }


class QaMcpClient:
    """JSON-RPC stdio client for sgd-maker-mcp with bounded timeouts and stderr draining."""

    def __init__(
        self,
        mcp_bin: pathlib.Path,
        project_dir: pathlib.Path,
        staging_dir: pathlib.Path,
        lcf2xml_bin: pathlib.Path | None = None,
        connection_name: str = "sgd-maker-r03-qa",
        timeout_sec: float = DEFAULT_MCP_TIMEOUT_SEC,
        expected_qa_root: pathlib.Path | None = None,
    ) -> None:
        validate_disposable_marker(project_dir, expected_root=expected_qa_root)
        self.timeout_sec = float(timeout_sec)
        env = os.environ.copy()
        local_lib = str(pathlib.Path.home() / ".local/lib")
        env["LD_LIBRARY_PATH"] = (
            local_lib + os.pathsep + env["LD_LIBRARY_PATH"]
            if env.get("LD_LIBRARY_PATH")
            else local_lib
        )
        if lcf2xml_bin is not None:
            env["SGD_MAKER_LCF2XML"] = str(lcf2xml_bin)

        self.proc = subprocess.Popen(
            [
                str(mcp_bin),
                "--project",
                str(project_dir),
                "--staging-root",
                str(staging_dir),
                "--write-root",
                str(project_dir),
                "--qa-automatic",
                "--connection-name",
                connection_name,
            ],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
            env=env,
        )
        self._id = 0
        self._closed = False
        self._stderr_lock = threading.Lock()
        self._stderr_lines: deque[str] = deque(maxlen=200)
        self._stdout_queue: queue.Queue[str | None] = queue.Queue()

        self._stderr_thread = threading.Thread(
            target=self._drain_stderr, daemon=True
        )
        self._stdout_thread = threading.Thread(
            target=self._read_stdout, daemon=True
        )
        self._stderr_thread.start()
        self._stdout_thread.start()

        self.call_raw(
            "initialize",
            {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "sgd-maker-qa-helper", "version": "1.1"},
            },
        )
        self.notify("notifications/initialized", {})

    def _drain_stderr(self) -> None:
        if self.proc.stderr is None:
            return
        try:
            for line in self.proc.stderr:
                with self._stderr_lock:
                    self._stderr_lines.append(line.rstrip("\n"))
        except ValueError:
            pass

    def _read_stdout(self) -> None:
        if self.proc.stdout is None:
            self._stdout_queue.put(None)
            return
        try:
            for line in self.proc.stdout:
                self._stdout_queue.put(line)
        except ValueError:
            pass
        finally:
            self._stdout_queue.put(None)

    def recent_stderr(self) -> str:
        with self._stderr_lock:
            return "\n".join(self._stderr_lines)

    def notify(self, method: str, params: dict) -> None:
        assert self.proc.stdin is not None
        self.proc.stdin.write(
            json.dumps({"jsonrpc": "2.0", "method": method, "params": params}) + "\n"
        )
        self.proc.stdin.flush()

    def call_raw(
        self, method: str, params: dict, timeout_sec: float | None = None
    ) -> dict:
        assert self.proc.stdin is not None
        effective_timeout = (
            self.timeout_sec if timeout_sec is None else float(timeout_sec)
        )
        self._id += 1
        req_id = self._id
        self.proc.stdin.write(
            json.dumps({"jsonrpc": "2.0", "id": req_id, "method": method, "params": params})
            + "\n"
        )
        self.proc.stdin.flush()
        deadline = time.monotonic() + effective_timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                stderr_tail = self.recent_stderr()
                self.close()
                raise TimeoutError(
                    f"MCP timeout after {effective_timeout:.1f}s in {method}. stderr: {stderr_tail}"
                )
            try:
                line = self._stdout_queue.get(timeout=remaining)
            except queue.Empty as exc:
                stderr_tail = self.recent_stderr()
                self.close()
                raise TimeoutError(
                    f"MCP timeout after {effective_timeout:.1f}s in {method}. stderr: {stderr_tail}"
                ) from exc
            if line is None:
                stderr_tail = self.recent_stderr()
                raise RuntimeError(f"MCP EOF for {method}: {stderr_tail}")
            resp = json.loads(line)
            if resp.get("id") == req_id:
                if "error" in resp:
                    raise RuntimeError(f"MCP JSON-RPC error in {method}: {resp['error']}")
                return resp["result"]

    def tool(
        self, name: str, arguments: dict, timeout_sec: float | None = None
    ) -> dict:
        res = self.call_raw(
            "tools/call", {"name": name, "arguments": arguments}, timeout_sec=timeout_sec
        )
        data = json.loads(res["content"][0]["text"])
        if res.get("isError"):
            raise RuntimeError(f"Tool {name} failed: {json.dumps(data, indent=2)}")
        return data

    def close(self) -> None:
        if self._closed:
            return
        self._closed = True
        if self.proc.stdin:
            try:
                self.proc.stdin.close()
            except OSError:
                pass
        try:
            self.proc.wait(timeout=3.0)
        except subprocess.TimeoutExpired:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=2.0)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=2.0)


def lcf2xml_read_ldb_record(
    ldb_path: pathlib.Path,
    collection_tag: str,
    record_tag: str,
    record_id: int,
    lcf2xml_bin: pathlib.Path | None = None,
) -> dict:
    lcf2xml = lcf2xml_bin or (pathlib.Path.home() / ".local/bin/lcf2xml")
    with tempfile.TemporaryDirectory(prefix="sgd-maker-qa-xml-") as tmp:
        tmp_dir = pathlib.Path(tmp)
        shutil.copy2(ldb_path, tmp_dir / "RPG_RT.ldb")
        env = os.environ.copy()
        local_lib = str(pathlib.Path.home() / ".local/lib")
        env["LD_LIBRARY_PATH"] = (
            local_lib + os.pathsep + env["LD_LIBRARY_PATH"]
            if env.get("LD_LIBRARY_PATH")
            else local_lib
        )
        subprocess.run([str(lcf2xml), "--2k3", "RPG_RT.ldb"], cwd=tmp_dir, env=env, check=True)
        tree = ET.parse(tmp_dir / "RPG_RT.edb")
        collection = tree.find(f".//{collection_tag}")
        if collection is None:
            raise ValueError(f"Collection <{collection_tag}> not found in RPG_RT.edb")
        target = None
        for rec in collection:
            if rec.tag == record_tag and rec.attrib.get("id", "").isdigit():
                if int(rec.attrib["id"]) == record_id:
                    target = {child.tag: (child.text or "") for child in rec}
                    break
        return {"total_records": len(collection), "record": target}


def run_qa_transaction_cycle(
    cycle_name: str,
    mcp_bin: pathlib.Path,
    qa_slug: str,
    editor_slug: str,
    proposal_body: dict,
    operation: dict,
    target_file: str = "RPG_RT.ldb",
    readback_category: str = "items",
    readback_id_field: str = "new_item_id",
    xml_collection_tag: str = "items",
    xml_record_tag: str = "Item",
    base_fixture: pathlib.Path = DEFAULT_BASE_FIXTURE,
    experiments_root: pathlib.Path = DEFAULT_EXPERIMENTS_ROOT,
    unique_run: bool = False,
    overwrite_existing: bool = False,
    mcp_timeout_sec: float = DEFAULT_MCP_TIMEOUT_SEC,
) -> dict:
    """Execute full QA_AUTOMATIC MCP cycle with strict recovery/undo invariants."""
    validate_slug(editor_slug)
    dirs = prepare_disposable_qa_workspace(
        qa_slug,
        base_fixture=base_fixture,
        experiments_root=experiments_root,
        unique_run=unique_run,
        overwrite_existing=overwrite_existing,
    )
    editor_root = experiments_root / editor_slug
    assert_contained_within(editor_root, experiments_root)
    if editor_root.exists():
        if not overwrite_existing:
            raise FileExistsError(f"Editor clone already exists: {editor_root}")
        safe_remove_qa_dir(editor_root, experiments_root=experiments_root)
    editor_root.mkdir(parents=True)

    target_path = dirs["project"] / target_file
    before_manifest = compute_fixture_manifest(dirs["project"])
    before_sha256 = sha256_file(target_path)

    mcp = QaMcpClient(
        mcp_bin,
        dirs["project"],
        dirs["staging"],
        timeout_sec=mcp_timeout_sec,
        expected_qa_root=experiments_root,
    )
    tx_id: str | None = None
    ctx: dict | None = None
    auth_sha256: str | None = None
    applied_revision: str | None = None
    apply_succeeded = False
    post_apply_recovery_started = False

    try:
        inspect = mcp.tool("project_inspect", {})
        project_id = inspect["project_id"]
        project_revision = inspect["project_revision"]
        proposal = {
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "title": f"QA {cycle_name}",
            "summary": f"QA transaction cycle for {cycle_name}",
            "evidence": [],
            "assumptions": [],
            "open_questions": [],
            "status": "draft",
            "human_review_required": True,
            **proposal_body,
        }
        val = mcp.tool("proposal_validate", {"proposal": proposal})
        if not val["data"].get("valid"):
            raise RuntimeError(f"proposal_validate failed: {json.dumps(val, indent=2)}")

        change_set = {
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": canonical_proposal_sha256(proposal),
            "human_approval_required": True,
            "operations": [operation],
        }
        mcp.tool("change_set_preview", {"proposal": proposal, "change_set": change_set})
        staged = mcp.tool("change_set_stage", {"proposal": proposal, "change_set": change_set})
        tx_id = staged["data"]["transaction_id"]
        ctx = staged["data"]["confirmation_context"]

        approved = mcp.tool(
            "change_set_approve",
            {
                "transaction_id": tx_id,
                "confirmation_context": ctx,
                "proposal": proposal,
                "change_set": change_set,
            },
        )
        if approved["data"].get("authorization_mode") != "qa_automatic":
            raise AssertionError(
                f"Expected qa_automatic authorization_mode, got {approved['data'].get('authorization_mode')!r}"
            )
        auth_sha256 = approved["data"]["authorization_sha256"]
        applied = mcp.tool(
            "change_set_apply",
            {
                "transaction_id": tx_id,
                "confirmation_context": ctx,
                "proposal": proposal,
                "change_set": change_set,
                "authorization_sha256": auth_sha256,
            },
        )
        apply_succeeded = True
        after_sha256 = sha256_file(target_path)
        applied_revision = applied["data"]["applied_revision"]

        after_manifest = compute_fixture_manifest(dirs["project"])
        for fname, old_hash in before_manifest["files"].items():
            if fname != target_file and after_manifest["files"].get(fname) != old_hash:
                raise AssertionError(
                    f"Unrelated fixture file modified during apply: {fname}"
                )

        record_id = int(operation[readback_id_field])
        readback_mcp = mcp.tool(
            "database_record_read", {"category": readback_category, "id": record_id}
        )
        readback_xml = lcf2xml_read_ldb_record(
            target_path, xml_collection_tag, xml_record_tag, record_id
        )
        if readback_xml.get("record") is None:
            raise AssertionError(
                f"liblcf readback did not find {xml_record_tag} id={record_id}"
            )

        editor_clone = editor_root / "SGD Maker QA Fixture"
        shutil.copytree(dirs["project"], editor_clone, symlinks=False)
        shutil.copy2(target_path, dirs["evidence"] / f"after-apply-{target_file}")

        post_apply_recovery_started = True
        recovered = mcp.tool("change_set_recover", {"confirmation_context": ctx})
        if recovered["data"].get("recovery_status") != "complete":
            raise AssertionError(
                f"Unexpected recovery_status: {recovered['data'].get('recovery_status')!r}"
            )
        if recovered["data"].get("project_files_modified") is not False:
            raise AssertionError(
                "change_set_recover unexpectedly modified project files"
            )

        undone = mcp.tool(
            "change_set_undo",
            {
                "transaction_id": tx_id,
                "confirmation_context": ctx,
                "current_project_revision": applied_revision,
                "authorization_sha256": auth_sha256,
            },
        )
        if undone["data"].get("undo_verified") is not True:
            raise AssertionError("change_set_undo returned undo_verified != True")
        restored_sha256 = sha256_file(target_path)
        if restored_sha256 != before_sha256:
            raise AssertionError(
                f"Undo hash mismatch: {restored_sha256} != {before_sha256}"
            )
        restored_manifest = compute_fixture_manifest(dirs["project"])
        if restored_manifest != before_manifest:
            raise AssertionError("Fixture manifest after undo does not match baseline")

        summary = {
            "cycle": cycle_name,
            "transaction_id": tx_id,
            "record_id": record_id,
            "before_sha256": before_sha256,
            "after_sha256": after_sha256,
            "restored_sha256": restored_sha256,
            "applied_revision": applied_revision,
            "authorization_mode": approved["data"].get("authorization_mode"),
            "authorization_sha256": auth_sha256,
            "recovery": recovered["data"],
            "undo": {
                "state": undone["data"].get("state"),
                "undo_verified": undone["data"].get("undo_verified"),
                "restored_sha256": undone["data"].get("restored_sha256"),
            },
            "lcf2xml": readback_xml,
            "mcp_record": readback_mcp["data"]["record"],
            "editor_clone": str(editor_clone),
        }
        (dirs["evidence"] / "summary.json").write_text(
            json.dumps(summary, indent=2), encoding="utf-8"
        )
        return summary
    except Exception as exc:
        if apply_succeeded and not post_apply_recovery_started and ctx is not None:
            # Diagnose state safely with recover first; never blindly undo on indeterminate state.
            try:
                diag_rec = mcp.tool("change_set_recover", {"confirmation_context": ctx})
            except Exception as rec_exc:
                raise RuntimeError(
                    f"Post-apply failure ({exc}); recovery also failed ({rec_exc}) — state BLOCKED"
                ) from exc
            rec_data = diag_rec.get("data", {})
            if (
                rec_data.get("recovery_status") == "complete"
                and rec_data.get("project_files_modified") is False
                and tx_id is not None
                and applied_revision is not None
                and auth_sha256 is not None
                and sha256_file(target_path) != before_sha256
            ):
                mcp.tool(
                    "change_set_undo",
                    {
                        "transaction_id": tx_id,
                        "confirmation_context": ctx,
                        "current_project_revision": applied_revision,
                        "authorization_sha256": auth_sha256,
                    },
                )
            else:
                raise RuntimeError(
                    f"Post-apply failure ({exc}); recovery left indeterminate/blocked state: {json.dumps(rec_data)}"
                ) from exc
        raise
    finally:
        mcp.close()


class QaDisplaySession:
    """Isolated X11/Xephyr helpers that manage only processes launched by this session."""

    def __init__(self, display: str = ":100", wineprefix: pathlib.Path | None = None) -> None:
        self.display = display
        self.wineprefix = wineprefix
        uid = os.getuid()
        disp_num = display.lstrip(":")
        runtime_base = os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{uid}")
        self.xauthority = f"{runtime_base}/sgd-maker-qa-desktop-{disp_num}/Xauthority"
        self._managed_processes: list[subprocess.Popen] = []

    def env(self, software_gl: bool = False) -> dict[str, str]:
        env = os.environ.copy()
        env["DISPLAY"] = self.display
        env["XAUTHORITY"] = self.xauthority
        if self.wineprefix is not None:
            env["WINEPREFIX"] = str(self.wineprefix)
        if software_gl:
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
        return env

    def launch_process(
        self,
        command: list[str],
        cwd: pathlib.Path | None = None,
        software_gl: bool = False,
    ) -> subprocess.Popen:
        proc = subprocess.Popen(
            command,
            cwd=str(cwd) if cwd else None,
            env=self.env(software_gl=software_gl),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
        self._managed_processes.append(proc)
        return proc

    def close_managed_processes(self, graceful_timeout_sec: float = 3.0) -> None:
        for proc in self._managed_processes:
            if proc.poll() is not None:
                continue
            try:
                pgid = os.getpgid(proc.pid)
                os.killpg(pgid, signal.SIGTERM)
            except ProcessLookupError:
                continue
            try:
                proc.wait(timeout=graceful_timeout_sec)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
                except ProcessLookupError:
                    pass
                proc.wait(timeout=2.0)
        self._managed_processes.clear()

    def find_window(self, title_substring: str, timeout_sec: float = 10.0) -> str:
        deadline = time.monotonic() + timeout_sec
        while time.monotonic() < deadline:
            res = subprocess.run(
                ["wmctrl", "-l"],
                env=self.env(),
                capture_output=True,
                text=True,
                check=False,
            )
            for line in res.stdout.splitlines():
                if title_substring.lower() in line.lower():
                    return line.split()[0]
            time.sleep(0.4)
        raise TimeoutError(f"Window matching {title_substring!r} not found")

    def activate_and_send_key(self, window_id: str, key: str, hold_sec: float = 0.15) -> None:
        env = self.env()
        subprocess.run(["xdotool", "windowactivate", "--sync", window_id], env=env, check=True)
        subprocess.run(["xdotool", "keydown", key], env=env, check=True)
        time.sleep(hold_sec)
        subprocess.run(["xdotool", "keyup", key], env=env, check=True)

    def capture_screenshot(self, output_path: pathlib.Path, size: str = "1280x900") -> str:
        output_path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [
                "ffmpeg",
                "-y",
                "-f",
                "x11grab",
                "-video_size",
                size,
                "-i",
                self.display,
                "-frames:v",
                "1",
                str(output_path),
            ],
            env=self.env(),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=True,
        )
        return sha256_file(output_path)


@dataclass
class GateCheck:
    name: str
    state: str
    evidence: str


@dataclass
class GateReport:
    phase: str
    operation_profile: str = "database_item"
    required_gates: tuple[str, ...] | None = None
    checks: dict[str, GateCheck] = field(default_factory=dict)

    def __post_init__(self) -> None:
        if self.required_gates is None:
            self.required_gates = REQUIRED_GATES_BY_PROFILE.get(
                self.operation_profile, ()
            )
        for gate_name in self.required_gates:
            if gate_name not in self.checks:
                self.checks[gate_name] = GateCheck(
                    name=gate_name, state=GATE_NOT_RUN, evidence="pending"
                )

    def record(self, name: str, state: str, evidence: str) -> None:
        if state not in VALID_GATE_STATES:
            raise ValueError(f"Invalid gate state: {state!r}")
        self.checks[name] = GateCheck(name=name, state=state, evidence=evidence)

    @property
    def missing_or_pending_gates(self) -> list[str]:
        required = self.required_gates or ()
        return [
            name
            for name in required
            if name not in self.checks or self.checks[name].state == GATE_NOT_RUN
        ]

    @property
    def status(self) -> str:
        if any(c.state == GATE_FAIL for c in self.checks.values()):
            return GATE_FAIL
        if any(c.state == GATE_BLOCKED for c in self.checks.values()):
            return GATE_BLOCKED
        if not self.checks or self.missing_or_pending_gates:
            return GATE_INCOMPLETE
        if all(c.state == GATE_PASS for c in self.checks.values()):
            return GATE_PASS
        return GATE_INCOMPLETE

    def to_dict(self) -> dict:
        return {
            "phase": self.phase,
            "operation_profile": self.operation_profile,
            "status": self.status,
            "required_gates": list(self.required_gates or ()),
            "missing_or_pending_gates": self.missing_or_pending_gates,
            "checks": [
                {"name": c.name, "state": c.state, "evidence": c.evidence}
                for c in self.checks.values()
            ],
        }


def build_gate_report(
    phase: str,
    checks: list[tuple[str, str, str]],
    operation_profile: str = "database_item",
    required_gates: tuple[str, ...] | None = None,
) -> dict:
    report = GateReport(
        phase=phase,
        operation_profile=operation_profile,
        required_gates=required_gates,
    )
    for name, state, evidence in checks:
        report.record(name, state, evidence)
    return report.to_dict()
