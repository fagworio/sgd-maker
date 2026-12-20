import json
import os
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

import qa_helper
from qa_helper import (
    GATE_BLOCKED,
    GATE_FAIL,
    GATE_INCOMPLETE,
    GATE_NOT_RUN,
    GATE_PASS,
    GateReport,
    QaDisplaySession,
    QaMcpClient,
    build_gate_report,
    canonical_proposal_sha256,
    compute_fixture_manifest,
    prepare_disposable_qa_workspace,
    run_qa_transaction_cycle,
    safe_remove_qa_dir,
    sha256_file,
    validate_disposable_marker,
    validate_slug,
)


def _create_synthetic_base_fixture(base: pathlib.Path) -> None:
    base.mkdir(parents=True, exist_ok=True)
    (base / "RPG_RT.ldb").write_bytes(b"synthetic-ldb-v1")
    (base / "RPG_RT.lmt").write_bytes(b"synthetic-lmt-v1")
    (base / "RPG_RT.ini").write_text("[RPG_RT]\nGameTitle=QA\n", encoding="utf-8")
    (base / "Map0001.lmu").write_bytes(b"synthetic-lmu-v1")


class QaHelperTests(unittest.TestCase):
    def test_prepare_and_validate_disposable_workspace_with_real_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            base = tmp_path / "base-fixture"
            _create_synthetic_base_fixture(base)
            experiments = tmp_path / "experiments"

            dirs = prepare_disposable_qa_workspace(
                "unit-test-cycle",
                base_fixture=base,
                experiments_root=experiments,
            )
            marker = validate_disposable_marker(
                dirs["project"], expected_root=experiments, verify_manifest=True
            )
            expected_manifest = compute_fixture_manifest(base)
            self.assertEqual(marker["format"], "sgd-maker-disposable-copy-v1")
            self.assertEqual(
                marker["source_manifest_sha256"],
                expected_manifest["source_manifest_sha256"],
            )
            self.assertEqual(
                sha256_file(dirs["project"] / "RPG_RT.ldb"),
                sha256_file(base / "RPG_RT.ldb"),
            )

            # Tampering a fixture file must fail manifest verification
            (dirs["project"] / "RPG_RT.ldb").write_bytes(b"tampered")
            with self.assertRaises(ValueError):
                validate_disposable_marker(
                    dirs["project"], expected_root=experiments, verify_manifest=True
                )

    def test_rejects_invalid_slugs_traversal_symlinks_and_unsafe_deletes(self):
        for bad_slug in ("", "../escape", "/abs", "a/b", "a\\b", "bad..slug", "has space"):
            with self.subTest(bad_slug=bad_slug):
                with self.assertRaises(ValueError):
                    validate_slug(bad_slug)

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            base = tmp_path / "base"
            _create_synthetic_base_fixture(base)
            experiments = tmp_path / "experiments"
            experiments.mkdir()
            outside = tmp_path / "outside"
            outside.mkdir()

            # Outside experiments_root must be rejected
            with self.assertRaises(ValueError):
                safe_remove_qa_dir(outside, experiments_root=experiments)

            # Unmarked directory inside experiments_root must NOT be deleted
            unmarked = experiments / "unmarked"
            (unmarked / "SGD Maker QA Fixture").mkdir(parents=True)
            with self.assertRaises(FileNotFoundError):
                safe_remove_qa_dir(unmarked, experiments_root=experiments)
            self.assertTrue(unmarked.exists())

            # Symlinked target inside experiments_root must be rejected
            link_target = experiments / "symlink-dir"
            os.symlink(outside, link_target)
            with self.assertRaises(ValueError):
                safe_remove_qa_dir(link_target, experiments_root=experiments)

            # Existing workspace with overwrite_existing=False preserves evidence
            prepare_disposable_qa_workspace(
                "keep-me", base_fixture=base, experiments_root=experiments
            )
            with self.assertRaises(FileExistsError):
                prepare_disposable_qa_workspace(
                    "keep-me", base_fixture=base, experiments_root=experiments
                )

    def test_canonical_proposal_sha256_is_order_independent(self):
        a = {"kind": "item", "proposal": {"b": 2, "a": 1, "text": "ação"}}
        b = {"proposal": {"text": "ação", "a": 1, "b": 2}, "kind": "item"}
        self.assertEqual(canonical_proposal_sha256(a), canonical_proposal_sha256(b))
        self.assertEqual(
            canonical_proposal_sha256(a),
            "sha256:90446013c3f20a202c769246f2310ba2001a01cf5625f895b86fabd33cbd94f5",
        )

    def test_gate_report_states_incomplete_blocked_fail_and_pass(self):
        # Missing required gates -> INCOMPLETE (never PASS)
        incomplete = build_gate_report(
            "R10.08-A.2",
            [("preview", GATE_PASS, "ok"), ("apply", GATE_PASS, "ok")],
            operation_profile="database_item",
        )
        self.assertEqual(incomplete["status"], GATE_INCOMPLETE)
        self.assertIn("undo_hashes", incomplete["missing_or_pending_gates"])

        # One BLOCKED gate -> BLOCKED
        blocked = GateReport("R10.08-A.2", operation_profile="database_item")
        for g in blocked.required_gates:
            blocked.record(g, GATE_PASS, "ok")
        blocked.record("runtime_test", GATE_BLOCKED, "missing wine display")
        self.assertEqual(blocked.status, GATE_BLOCKED)

        # One FAIL gate overrides BLOCKED/NOT_RUN -> FAIL
        blocked.record("apply", GATE_FAIL, "hash mismatch")
        self.assertEqual(blocked.status, GATE_FAIL)

        # All required gates PASS -> PASS
        passing = GateReport("R10.08-A.2", operation_profile="database_item")
        for g in passing.required_gates:
            passing.record(g, GATE_PASS, "verified")
        self.assertEqual(passing.status, GATE_PASS)
        self.assertEqual(passing.missing_or_pending_gates, [])

    def test_class_and_actor_class_profiles_require_runtime_and_binary_undo_gates(self):
        for profile in ("database_class", "database_actor_class"):
            with self.subTest(profile=profile):
                report = GateReport("R10.12", operation_profile=profile)
                self.assertEqual(report.status, GATE_INCOMPLETE)
                self.assertEqual(
                    report.missing_or_pending_gates,
                    [
                        "preview",
                        "apply",
                        "liblcf_readback",
                        "editor_rm2k3",
                        "runtime_test",
                        "recover",
                        "undo_hashes",
                    ],
                )

    def test_display_session_closes_only_managed_process_groups_without_killall(self):
        session = QaDisplaySession(display=":199")
        proc = session.launch_process([sys.executable, "-c", "import time; time.sleep(30)"])
        self.assertIsNone(proc.poll())
        with mock.patch("qa_helper.subprocess.run") as run_mock:
            session.close_managed_processes(graceful_timeout_sec=1.0)
            # Must never invoke global killall
            for call in run_mock.call_args_list:
                self.assertNotIn("killall", call.args[0])
        self.assertIsNotNone(proc.poll())

    def test_mcp_client_timeout_and_stderr_drain_without_deadlock(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            base = tmp_path / "base"
            _create_synthetic_base_fixture(base)
            experiments = tmp_path / "experiments"
            dirs = prepare_disposable_qa_workspace(
                "mcp-timeout", base_fixture=base, experiments_root=experiments
            )

            # Create a dummy python script pretending to be an MCP server that spams stderr and hangs on tools/call
            fake_mcp = tmp_path / "fake_mcp.py"
            fake_mcp.write_text(
                "\n".join(
                    [
                        "import json, sys, time",
                        "for i in range(500):",
                        "    sys.stderr.write(f'diag-{i} ' + ('x' * 128) + '\\n')",
                        "sys.stderr.flush()",
                        "for line in sys.stdin:",
                        "    msg = json.loads(line)",
                        "    if msg.get('method') == 'initialize':",
                        "        sys.stdout.write(json.dumps({'jsonrpc':'2.0','id':msg['id'],'result':{}}) + '\\n')",
                        "        sys.stdout.flush()",
                        "    elif msg.get('method') == 'tools/call':",
                        "        time.sleep(10)",
                    ]
                ),
                encoding="utf-8",
            )

            # Patch Popen to run python fake_mcp.py instead of binary
            orig_popen = qa_helper.subprocess.Popen

            def fake_popen(cmd, **kwargs):
                return orig_popen([sys.executable, str(fake_mcp)], **kwargs)

            with mock.patch("qa_helper.subprocess.Popen", side_effect=fake_popen):
                client = QaMcpClient(
                    fake_mcp,
                    dirs["project"],
                    dirs["staging"],
                    timeout_sec=0.4,
                    expected_qa_root=experiments,
                )
                with self.assertRaises(TimeoutError) as ctx:
                    client.tool("project_inspect", {})
                self.assertIn("diag-", str(ctx.exception))

    def test_transaction_cycle_rejects_bad_recovery_undo_and_post_apply_indeterminate(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            base = tmp_path / "base"
            _create_synthetic_base_fixture(base)
            experiments = tmp_path / "experiments"
            fake_bin = tmp_path / "mcp"
            fake_bin.write_text("", encoding="utf-8")

            class FakeMcpClient:
                calls = []
                recover_payload = {"recovery_status": "complete", "project_files_modified": False}
                undo_payload = {"state": "undone", "undo_verified": True}
                raise_after_apply = False

                def __init__(self, *args, **kwargs):
                    self.project_dir = args[1]

                def tool(self, name, arguments):
                    FakeMcpClient.calls.append(name)
                    if name == "project_inspect":
                        return {"project_id": "p1", "project_revision": "r1"}
                    if name == "proposal_validate":
                        return {"data": {"valid": True}}
                    if name == "change_set_stage":
                        return {"data": {"transaction_id": "tx-1", "confirmation_context": {"tx": 1}}}
                    if name == "change_set_approve":
                        return {"data": {"authorization_mode": "qa_automatic", "authorization_sha256": "sha256:aa"}}
                    if name == "change_set_apply":
                        (self.project_dir / "RPG_RT.ldb").write_bytes(b"modified-ldb")
                        return {"data": {"applied_revision": "r2"}}
                    if name == "database_record_read":
                        if FakeMcpClient.raise_after_apply:
                            raise RuntimeError("simulated readback crash")
                        return {"data": {"record": {"id": 1}}}
                    if name == "change_set_recover":
                        return {"data": dict(FakeMcpClient.recover_payload)}
                    if name == "change_set_undo":
                        return {"data": dict(FakeMcpClient.undo_payload)}
                    return {"data": {}}

                def close(self):
                    pass

            with (
                mock.patch("qa_helper.QaMcpClient", FakeMcpClient),
                mock.patch(
                    "qa_helper.lcf2xml_read_ldb_record",
                    return_value={"total_records": 1, "record": {"id": "1"}},
                ),
            ):
                # 1. project_files_modified != False must fail
                FakeMcpClient.calls = []
                FakeMcpClient.recover_payload = {
                    "recovery_status": "complete",
                    "project_files_modified": True,
                }
                with self.assertRaises(AssertionError):
                    run_qa_transaction_cycle(
                        "neg-1",
                        fake_bin,
                        "neg-1-qa",
                        "neg-1-ed",
                        {"kind": "item"},
                        {"new_item_id": 1},
                        base_fixture=base,
                        experiments_root=experiments,
                    )

                # 2. undo_verified != True must fail
                FakeMcpClient.recover_payload = {
                    "recovery_status": "complete",
                    "project_files_modified": False,
                }
                FakeMcpClient.undo_payload = {"state": "applied", "undo_verified": False}
                with self.assertRaises(AssertionError):
                    run_qa_transaction_cycle(
                        "neg-2",
                        fake_bin,
                        "neg-2-qa",
                        "neg-2-ed",
                        {"kind": "item"},
                        {"new_item_id": 1},
                        base_fixture=base,
                        experiments_root=experiments,
                    )

                # 3. Post-apply exception with indeterminate recovery must NOT call undo blindly
                FakeMcpClient.calls = []
                FakeMcpClient.raise_after_apply = True
                FakeMcpClient.recover_payload = {
                    "recovery_status": "indeterminate",
                    "project_files_modified": True,
                }
                with self.assertRaises(RuntimeError) as ctx:
                    run_qa_transaction_cycle(
                        "neg-3",
                        fake_bin,
                        "neg-3-qa",
                        "neg-3-ed",
                        {"kind": "item"},
                        {"new_item_id": 1},
                        base_fixture=base,
                        experiments_root=experiments,
                    )
                self.assertIn("indeterminate/blocked", str(ctx.exception))
                self.assertNotIn("change_set_undo", FakeMcpClient.calls)

    def test_disk_preflight_rejects_insufficient_space(self):
        from collections import namedtuple
        from qa_helper import DiskSpaceError, ensure_sufficient_disk_space

        Usage = namedtuple("Usage", ["total", "used", "free"])
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            with self.assertRaises(DiskSpaceError):
                ensure_sufficient_disk_space(
                    root,
                    required_bytes=100 * 1024 * 1024,
                    safety_margin_bytes=50 * 1024 * 1024,
                    disk_usage_fn=lambda _: Usage(total=10**9, used=9 * 10**8, free=100 * 1024 * 1024),
                )
            ok = ensure_sufficient_disk_space(
                root,
                required_bytes=10 * 1024 * 1024,
                safety_margin_bytes=5 * 1024 * 1024,
                disk_usage_fn=lambda _: Usage(total=10**9, used=0, free=20 * 1024 * 1024),
            )
            self.assertEqual(ok["free_bytes"], 20 * 1024 * 1024)

    def test_cleanup_refuses_pending_or_indiscriminate_and_retains_evidence(self):
        from qa_helper import cleanup_completed_disposable_qa_dirs

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            base = root / "base"
            experiments = root / "experiments"
            retain = root / "retained"
            base.mkdir()
            (base / "RPG_RT.ldb").write_bytes(b"ldb")

            dirs_pending = prepare_disposable_qa_workspace(
                "pending-run",
                base_fixture=base,
                experiments_root=experiments,
                safety_margin_bytes=0,
            )
            (dirs_pending["staging"] / "tx-1").mkdir()
            (dirs_pending["staging"] / "tx-1" / "journal.json").write_text(
                json.dumps({"state": "staged"}), encoding="utf-8"
            )

            with self.assertRaises(ValueError):
                cleanup_completed_disposable_qa_dirs(experiments, [])

            with self.assertRaises(RuntimeError):
                cleanup_completed_disposable_qa_dirs(
                    experiments, ["pending-run"], retain_evidence_dir=retain
                )
            self.assertTrue(dirs_pending["root"].exists())

            dirs_done = prepare_disposable_qa_workspace(
                "done-run",
                base_fixture=base,
                experiments_root=experiments,
                safety_margin_bytes=0,
            )
            (dirs_done["staging"] / "tx-2").mkdir()
            (dirs_done["staging"] / "tx-2" / "journal.json").write_text(
                json.dumps({"state": "undone", "recovery_status": "complete"}),
                encoding="utf-8",
            )
            (dirs_done["evidence"] / "proof.txt").write_text("ok", encoding="utf-8")

            removed = cleanup_completed_disposable_qa_dirs(
                experiments, ["done-run"], retain_evidence_dir=retain
            )
            self.assertEqual(removed, ["done-run"])
            self.assertFalse(dirs_done["root"].exists())
            self.assertEqual((retain / "done-run" / "proof.txt").read_text(encoding="utf-8"), "ok")


if __name__ == "__main__":
    unittest.main()
