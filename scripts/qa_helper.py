#!/usr/bin/env python3
"""Reusable QA helper for disposable RM2K3 fixture cycles (R10.08+)."""

from __future__ import annotations

import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field


DISPOSABLE_FORMAT = "sgd-maker-disposable-copy-v1"
DEFAULT_EXPERIMENTS_ROOT = (
    pathlib.Path.home() / ".local/share/sgd-maker/qa-fixtures/experiments"
)
DEFAULT_BASE_FIXTURE = (
    pathlib.Path.home() / ".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture"
)


def sha256_file(path: pathlib.Path) -> str:
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def canonical_proposal_sha256(proposal: dict) -> str:
    payload = json.dumps(proposal, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return "sha256:" + hashlib.sha256(payload).hexdigest()


def validate_disposable_marker(project_dir: pathlib.Path) -> dict:
    marker_path = project_dir / ".sgd-maker-disposable.json"
    if not marker_path.is_file():
        raise FileNotFoundError(f"Disposable marker missing: {marker_path}")
    data = json.loads(marker_path.read_text(encoding="utf-8"))
    if data.get("format") != DISPOSABLE_FORMAT:
        raise ValueError(f"Invalid disposable marker format: {data.get('format')}")
    if not str(data.get("source_manifest_sha256", "")).startswith("sha256:"):
        raise ValueError("Disposable marker is missing source_manifest_sha256")
    return data


def prepare_disposable_qa_workspace(
    slug: str,
    base_fixture: pathlib.Path = DEFAULT_BASE_FIXTURE,
    experiments_root: pathlib.Path = DEFAULT_EXPERIMENTS_ROOT,
    source_manifest_sha256: str = "sha256:0a691095ab63ce0432b1162161f709ec29454a8b21f558d87f74609817f48fa5",
) -> dict[str, pathlib.Path]:
    qa_root = experiments_root / slug
    if qa_root.exists():
        shutil.rmtree(qa_root)
    qa_proj = qa_root / "SGD Maker QA Fixture"
    qa_staging = qa_root / "staging"
    qa_evidence = qa_root / "evidence"
    qa_staging.mkdir(parents=True)
    qa_evidence.mkdir(parents=True)
    shutil.copytree(base_fixture, qa_proj)
    marker = {
        "format": DISPOSABLE_FORMAT,
        "source_manifest_sha256": source_manifest_sha256,
    }
    (qa_proj / ".sgd-maker-disposable.json").write_text(
        json.dumps(marker, separators=(",", ":")),
        encoding="utf-8",
    )
    validate_disposable_marker(qa_proj)
    return {
        "root": qa_root,
        "project": qa_proj,
        "staging": qa_staging,
        "evidence": qa_evidence,
    }


class QaMcpClient:
    """JSON-RPC stdio client for sgd-maker-mcp in dedicated QA_AUTOMATIC mode."""

    def __init__(
        self,
        mcp_bin: pathlib.Path,
        project_dir: pathlib.Path,
        staging_dir: pathlib.Path,
        lcf2xml_bin: pathlib.Path | None = None,
        connection_name: str = "sgd-maker-r03-qa",
    ) -> None:
        validate_disposable_marker(project_dir)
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
            env=env,
        )
        self._id = 0
        self.call_raw(
            "initialize",
            {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "sgd-maker-qa-helper", "version": "1.0"},
            },
        )
        self.notify("notifications/initialized", {})

    def notify(self, method: str, params: dict) -> None:
        assert self.proc.stdin is not None
        self.proc.stdin.write(
            json.dumps({"jsonrpc": "2.0", "method": method, "params": params}) + "\n"
        )
        self.proc.stdin.flush()

    def call_raw(self, method: str, params: dict) -> dict:
        assert self.proc.stdin is not None and self.proc.stdout is not None
        self._id += 1
        req_id = self._id
        self.proc.stdin.write(
            json.dumps({"jsonrpc": "2.0", "id": req_id, "method": method, "params": params})
            + "\n"
        )
        self.proc.stdin.flush()
        while True:
            line = self.proc.stdout.readline()
            if not line:
                err = self.proc.stderr.read() if self.proc.stderr else ""
                raise RuntimeError(f"MCP EOF for {method}: {err}")
            resp = json.loads(line)
            if resp.get("id") == req_id:
                if "error" in resp:
                    raise RuntimeError(f"MCP JSON-RPC error in {method}: {resp['error']}")
                return resp["result"]

    def tool(self, name: str, arguments: dict) -> dict:
        res = self.call_raw("tools/call", {"name": name, "arguments": arguments})
        data = json.loads(res["content"][0]["text"])
        if res.get("isError"):
            raise RuntimeError(f"Tool {name} failed: {json.dumps(data, indent=2)}")
        return data

    def close(self) -> None:
        if self.proc.stdin:
            self.proc.stdin.close()
        self.proc.wait(timeout=10)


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
) -> dict:
    """Execute full QA_AUTOMATIC MCP cycle with lcf2xml readback, recover, and undo."""
    dirs = prepare_disposable_qa_workspace(
        qa_slug, base_fixture=base_fixture, experiments_root=experiments_root
    )
    editor_root = experiments_root / editor_slug
    if editor_root.exists():
        shutil.rmtree(editor_root)
    editor_root.mkdir(parents=True)

    target_path = dirs["project"] / target_file
    before_sha256 = sha256_file(target_path)

    mcp = QaMcpClient(mcp_bin, dirs["project"], dirs["staging"])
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
        after_sha256 = sha256_file(target_path)
        applied_revision = applied["data"]["applied_revision"]

        record_id = int(operation[readback_id_field])
        readback_mcp = mcp.tool(
            "database_record_read", {"category": readback_category, "id": record_id}
        )
        readback_xml = lcf2xml_read_ldb_record(
            target_path, xml_collection_tag, xml_record_tag, record_id
        )

        editor_clone = editor_root / "SGD Maker QA Fixture"
        shutil.copytree(dirs["project"], editor_clone)
        shutil.copy2(target_path, dirs["evidence"] / f"after-apply-{target_file}")

        recovered = mcp.tool("change_set_recover", {"confirmation_context": ctx})
        undone = mcp.tool(
            "change_set_undo",
            {
                "transaction_id": tx_id,
                "confirmation_context": ctx,
                "current_project_revision": applied_revision,
                "authorization_sha256": auth_sha256,
            },
        )
        restored_sha256 = sha256_file(target_path)
        if restored_sha256 != before_sha256:
            raise AssertionError(
                f"Undo hash mismatch: {restored_sha256} != {before_sha256}"
            )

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
    finally:
        mcp.close()


class QaDisplaySession:
    """Stable X11/Xephyr helpers for RM2K3 editor and RPG_RT.exe QA captures."""

    def __init__(self, display: str = ":100") -> None:
        self.display = display
        uid = os.getuid()
        disp_num = display.lstrip(":")
        runtime_base = os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{uid}")
        self.xauthority = f"{runtime_base}/sgd-maker-qa-desktop-{disp_num}/Xauthority"

    def env(self, software_gl: bool = False) -> dict[str, str]:
        env = os.environ.copy()
        env["DISPLAY"] = self.display
        env["XAUTHORITY"] = self.xauthority
        if software_gl:
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
        return env

    @staticmethod
    def close_wine_processes() -> None:
        subprocess.run(["killall", "-9", "rpg2003.exe", "RPG_RT.exe"], check=False)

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
    passed: bool
    evidence: str


@dataclass
class GateReport:
    phase: str
    checks: list[GateCheck] = field(default_factory=list)

    def add(self, name: str, passed: bool, evidence: str) -> None:
        self.checks.append(GateCheck(name=name, passed=bool(passed), evidence=evidence))

    @property
    def status(self) -> str:
        return "pass" if self.checks and all(c.passed for c in self.checks) else "fail"

    def to_dict(self) -> dict:
        return {
            "phase": self.phase,
            "status": self.status,
            "checks": [
                {"name": c.name, "passed": c.passed, "evidence": c.evidence}
                for c in self.checks
            ],
        }


def build_gate_report(phase: str, checks: list[tuple[str, bool, str]]) -> dict:
    report = GateReport(phase=phase)
    for name, passed, evidence in checks:
        report.add(name, passed, evidence)
    return report.to_dict()
