#!/usr/bin/env python3
"""Exercise proposal validation and dialogue preview against a disposable RM2K3 fixture."""

import argparse
import copy
import hashlib
import json
import os
import select
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

PROTOCOL_VERSION = "2025-06-18"
MAP_ID = 1
SOURCE_EVENT_ID = 9
PAGE_ID = 1
COMMAND_INDEX = 2


def run_rpgsync_changeset_poc(
    source_lmu: Path, change_set: dict[str, Any], rust_preview: dict[str, Any]
) -> dict[str, Any]:
    """Adapt a validated dialogue ChangeSet with rpgsync in temporary staging."""
    try:
        from rpgsync.lcf import CommandList, LcfFile, write_struct
    except ImportError as error:
        raise RuntimeError(
            "A POC requer rpgsync instalado e disponível em PYTHONPATH."
        ) from error

    operations = change_set.get("operations")
    if not isinstance(operations, list) or len(operations) != 1:
        raise RuntimeError("A POC aceita exatamente uma operação tipada.")
    operation = operations[0]
    if operation.get("operation") != "event.message_line.replace":
        raise RuntimeError("A POC só adapta event.message_line.replace.")
    text = operation.get("text")
    if not isinstance(text, str) or not text or "\n" in text or "\r" in text:
        raise RuntimeError("A POC exige uma única linha de diálogo já validada pelo MCP.")
    encodings = {
        "utf-8": "utf-8",
        "windows-1252": "cp1252",
        "shift_jis": "shift_jis",
        "windows-31j": "cp932",
    }
    encoding = encodings.get(operation.get("encoding"))
    if encoding is None:
        raise RuntimeError("A POC recebeu um encoding fora da allowlist do ChangeSet.")
    try:
        encoded_text = text.encode(encoding, errors="strict")
    except UnicodeEncodeError as error:
        raise RuntimeError("O texto não cabe no encoding declarado.") from error

    before_bytes = source_lmu.read_bytes()
    before_hash = hashlib.sha256(before_bytes).hexdigest()
    expected_before = str(rust_preview.get("before_sha256", "")).removeprefix("sha256:")
    if before_hash != expected_before:
        raise RuntimeError("O LMU mudou depois da validação MCP; POC cancelada.")

    source = LcfFile.parse(before_bytes)
    event = next(
        (item for item in source.root.get("events") if item.id == operation.get("event_id")),
        None,
    )
    if event is None:
        raise RuntimeError("O evento alvo não existe no LMU atual.")
    page = next(
        (item for item in event.struct.get("pages") if item.id == operation.get("page_id")),
        None,
    )
    if page is None:
        raise RuntimeError("A página alvo não existe no evento atual.")
    commands = page.struct.get("event_commands")
    command_index = operation.get("command_index")
    if not isinstance(command_index, int) or not 0 <= command_index < len(commands):
        raise RuntimeError("O índice de comando está fora da página alvo.")
    if commands[command_index].code not in (10110, 20110):
        raise RuntimeError("O comando alvo não é uma linha ShowMessage reconhecida.")

    changed_commands = copy.deepcopy(list(commands))
    changed_commands[command_index].string = encoded_text
    page.struct.set("event_commands", CommandList(changed_commands, trailer=commands.trailer))
    after_bytes = source.to_bytes()
    after_hash = hashlib.sha256(after_bytes).hexdigest()
    expected_after = str(rust_preview.get("after_sha256", "")).removeprefix("sha256:")
    if after_hash != expected_after:
        raise RuntimeError(
            "A saída rpgsync divergiu do Project Core; nenhum arquivo foi publicado."
        )

    unchanged_events = 0
    reread = LcfFile.parse(after_bytes)
    result_events = {item.id: item for item in reread.root.get("events")}
    original_events = LcfFile.parse(before_bytes).root.get("events")
    for original in original_events:
        if original.id == event.id:
            continue
        if original.id not in result_events or write_struct(original.struct) != write_struct(
            result_events[original.id].struct
        ):
            raise RuntimeError(f"O evento não afetado {original.id} foi alterado.")
        unchanged_events += 1
    result_page = next(
        item for item in result_events[event.id].struct.get("pages") if item.id == operation["page_id"]
    )
    if result_page.struct.get("event_commands")[command_index].string != encoded_text:
        raise RuntimeError("O readback rpgsync não confirmou o texto proposto.")

    with tempfile.TemporaryDirectory(prefix="sgd-rpgsync-changeset-poc-") as temporary:
        staging = Path(temporary).resolve(strict=True)
        project_root = source_lmu.parent.resolve(strict=True)
        if (
            staging == project_root
            or staging.is_relative_to(project_root)
            or project_root.is_relative_to(staging)
        ):
            raise RuntimeError("A pasta POC precisa ficar fora e sem sobreposição com o projeto.")
        staged_lmu = staging / source_lmu.name
        with staged_lmu.open("xb") as output:
            output.write(after_bytes)
            output.flush()
            os.fsync(output.fileno())
        if hashlib.sha256(staged_lmu.read_bytes()).hexdigest() != expected_after:
            raise RuntimeError("O arquivo de staging não corresponde ao preview Rust.")
        converter = os.environ.get("SGD_MAKER_LCF2XML")
        if converter:
            readback = subprocess.run(
                [converter, "--2k3", "--encoding", "windows-1252", str(staged_lmu)],
                cwd=staging,
                capture_output=True,
                text=True,
                check=False,
                timeout=30,
            )
            xml_path = staging / "Map0001.emu"
            if readback.returncode != 0 or not xml_path.is_file():
                raise RuntimeError("A liblcf não releu o LMU da POC: " + readback.stderr[:1000])
            if text not in xml_path.read_text(encoding="utf-8"):
                raise RuntimeError("O readback da liblcf não contém o diálogo proposto.")
    if hashlib.sha256(source_lmu.read_bytes()).hexdigest() != before_hash:
        raise RuntimeError("A POC alterou o LMU de origem.")
    return {
        "status": "passed",
        "output_sha256": "sha256:" + after_hash,
        "matches_project_core_preview": True,
        "unchanged_events": unchanged_events,
        "liblcf_readback": bool(os.environ.get("SGD_MAKER_LCF2XML")),
        "project_source_modified": False,
        "staging_removed": True,
    }


def rpc_request(
    process: subprocess.Popen[str], request_id: int, method: str, params: dict[str, Any]
) -> dict[str, Any]:
    if process.stdin is None or process.stdout is None:
        raise RuntimeError("Os pipes JSON-RPC do servidor MCP não foram abertos.")
    request = {
        "jsonrpc": "2.0",
        "id": request_id,
        "method": method,
        "params": params,
    }
    process.stdin.write(json.dumps(request, separators=(",", ":")) + "\n")
    process.stdin.flush()
    ready, _, _ = select.select([process.stdout], [], [], 15)
    if not ready:
        raise TimeoutError(f"O servidor MCP excedeu o timeout em {method}.")
    line = process.stdout.readline()
    if not line:
        raise RuntimeError(f"O servidor MCP encerrou sem responder a {method}.")
    response = json.loads(line)
    if response.get("id") != request_id:
        raise RuntimeError("O servidor MCP retornou um ID JSON-RPC inesperado.")
    if "error" in response:
        raise RuntimeError(f"Erro JSON-RPC MCP: {response['error']}")
    return response["result"]


def call_tool(
    process: subprocess.Popen[str], request_id: int, name: str, arguments: dict[str, Any]
) -> dict[str, Any]:
    result = rpc_request(
        process,
        request_id,
        "tools/call",
        {"name": name, "arguments": arguments},
    )
    if result.get("isError"):
        raise RuntimeError(f"A ferramenta {name} retornou erro: {result}")
    structured = result.get("structuredContent")
    if not isinstance(structured, dict):
        raise RuntimeError(f"A ferramenta {name} não retornou structuredContent.")
    return structured


def run(
    mcp_binary: Path,
    project_root: Path,
    with_staging: bool = False,
    with_rpgsync_poc: bool = False,
) -> dict[str, Any]:
    project_root = project_root.resolve(strict=True)
    if project_root.name != "SGD Maker QA Fixture":
        raise RuntimeError("O caminho informado não é a fixture 'SGD Maker QA Fixture'.")
    source_lmu = project_root / "Map0001.lmu"
    before_hash = hashlib.sha256(source_lmu.read_bytes()).hexdigest()
    staging_temp = tempfile.TemporaryDirectory(prefix="sgd-maker-smoke-staging-") if with_staging else None
    command = [str(mcp_binary.resolve(strict=True)), "--project", str(project_root)]
    if staging_temp is not None:
        command.extend(["--staging-root", staging_temp.name])
    process = subprocess.Popen(
        command,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    try:
        initialize = rpc_request(
            process,
            1,
            "initialize",
            {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "sgd-maker-qa-smoke", "version": "1.0"},
            },
        )
        if initialize.get("protocolVersion") != PROTOCOL_VERSION:
            raise RuntimeError("O servidor MCP negociou uma versão de protocolo inesperada.")
        if process.stdin is None:
            raise RuntimeError("O pipe stdin do servidor MCP não foi aberto.")
        process.stdin.write(
            json.dumps(
                {"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}},
                separators=(",", ":"),
            )
            + "\n"
        )
        process.stdin.flush()

        tool_list = rpc_request(process, 2, "tools/list", {})
        tool_names = {tool["name"] for tool in tool_list["tools"]}
        required_tools = {
            "project_inspect",
            "project_refresh",
            "map_read",
            "event_read",
            "proposal_validate",
            "change_set_preview",
        }
        if not required_tools.issubset(tool_names):
            missing = sorted(required_tools - tool_names)
            raise RuntimeError(f"Ferramentas MCP necessárias não anunciadas: {missing}")
        if ("change_set_stage" in tool_names) != with_staging or (
            "change_set_recover" in tool_names
        ) != with_staging:
            raise RuntimeError("A ferramenta de staging não respeitou o opt-in de startup.")
        if not with_staging:
            for request_id, name, arguments in [
                (90, "change_set_stage", {"proposal": {}, "change_set": {}}),
                (91, "change_set_recover", {}),
            ]:
                denied = rpc_request(
                    process,
                    request_id,
                    "tools/call",
                    {"name": name, "arguments": arguments},
                )
                if denied.get("isError") is not True:
                    raise RuntimeError(f"O servidor sem staging habilitado aceitou {name}.")

        inspect = call_tool(process, 3, "project_inspect", {})
        if inspect.get("snapshot_consistent") is not True:
            raise RuntimeError("O snapshot da fixture não está consistente.")
        project_id = inspect["project_id"]
        revision = inspect["project_revision"]
        refreshed = call_tool(process, 12, "project_refresh", {})
        refresh_metadata = refreshed.get("data", {}).get("refresh", {})
        if (
            refreshed.get("project_id") != project_id
            or refreshed.get("project_revision") != revision
            or refresh_metadata.get("previous_revision") != revision
            or refresh_metadata.get("revision_changed") is not False
        ):
            raise RuntimeError("O refresh MCP não manteve a identidade e revisão estáveis da fixture.")

        map_result = call_tool(process, 4, "map_read", {"id": MAP_ID})["data"]
        map_data = map_result["map"]
        width, height = map_data["width"], map_data["height"]
        if (width, height) != (20, 15):
            raise RuntimeError("O mapa 1 não corresponde às dimensões esperadas da fixture QA.")
        event = call_tool(
            process,
            5,
            "event_read",
            {"map_id": MAP_ID, "event_id": SOURCE_EVENT_ID},
        )["data"]["event"]
        if event.get("name") != "Inti":
            raise RuntimeError("O evento 9 não corresponde ao evento Inti da fixture QA.")
        proposal = {
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": revision,
            "kind": "event",
            "title": "Dialogue preview smoke",
            "summary": "Read-only replacement of one reviewed dialogue line.",
            "evidence": [
                {
                    "tool": "project_inspect",
                    "record_id": project_id,
                    "observation": "Fixture snapshot is consistent.",
                },
                {
                    "tool": "map_read",
                    "record_id": str(MAP_ID),
                    "observation": "Map dimensions and event coordinates were read.",
                },
                {
                    "tool": "event_read",
                    "record_id": f"{MAP_ID}:{SOURCE_EVENT_ID}",
                    "observation": "The existing event and target page were read.",
                },
            ],
            "proposal": {
                "name": event["name"],
                "map_id": MAP_ID,
                "trigger": "action button",
                "steps": [{"intent": "Replace one existing dialogue line.", "evidence": [f"{MAP_ID}:{SOURCE_EVENT_ID}"]}],
                "target_event_id": SOURCE_EVENT_ID,
                "target_page_id": PAGE_ID,
                "target_command_index": COMMAND_INDEX,
                "dialogue_text": "Hello, traveler!",
            },
            "assumptions": [],
            "open_questions": [],
            "status": "draft",
            "human_review_required": True,
        }
        proposal_bytes = json.dumps(
            proposal,
            ensure_ascii=False,
            sort_keys=True,
            separators=(",", ":"),
        ).encode("utf-8")
        change_set = {
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": revision,
            "proposal_sha256": "sha256:" + hashlib.sha256(proposal_bytes).hexdigest(),
            "human_approval_required": True,
            "operations": [
                {
                    "operation": "event.message_line.replace",
                    "map_id": MAP_ID,
                    "event_id": SOURCE_EVENT_ID,
                    "page_id": PAGE_ID,
                    "command_index": COMMAND_INDEX,
                    "text": proposal["proposal"]["dialogue_text"],
                    "encoding": "windows-1252",
                }
            ],
        }

        validation = call_tool(process, 6, "proposal_validate", {"proposal": proposal})
        if validation["data"]["valid"] is not True:
            raise RuntimeError(f"A proposta da fixture foi rejeitada: {validation['data']}")
        if (
            validation["data"]["evidence_verification"]["record_references"]
            != "all_resolved"
        ):
            raise RuntimeError("As referências da proposta não foram todas resolvidas.")
        preview = call_tool(
            process,
            7,
            "change_set_preview",
            {"proposal": proposal, "change_set": change_set},
        )["data"]
        rpgsync_poc = (
            run_rpgsync_changeset_poc(source_lmu, change_set, preview)
            if with_rpgsync_poc
            else None
        )
        inspect_after = call_tool(process, 8, "project_inspect", {})
        after_hash = hashlib.sha256(source_lmu.read_bytes()).hexdigest()
        if after_hash != before_hash:
            raise RuntimeError("Map0001.lmu mudou durante o smoke read-only.")
        if inspect_after.get("project_revision") != revision:
            raise RuntimeError("A revisão da fixture mudou durante o smoke read-only.")
        if (
            preview.get("write_applied") is not False
            or preview.get("staging_status") != "not_staged"
        ):
            raise RuntimeError("O preview reportou escrita ou staging inesperado.")
        if preview.get("passability_verified") is not False:
            raise RuntimeError("O preview não pode alegar passabilidade homologada.")
        if preview.get("readback_status") != "structural_pass":
            raise RuntimeError("O preview não passou pela releitura estrutural.")
        if preview.get("after_sha256") == preview.get("before_sha256"):
            raise RuntimeError("O preview não produziu uma transformação binária.")

        staged_data = None
        recovery_data = None
        if with_staging:
            staged_data = call_tool(
                process,
                9,
                "change_set_stage",
                {"proposal": proposal, "change_set": change_set},
            )["data"]
            if (
                staged_data.get("staging_verified") is not True
                or staged_data.get("write_applied") is not False
                or staged_data.get("project_source_modified") is not False
                or staged_data.get("passability_verified") is not False
                or staged_data.get("state") != "staged"
                or str(staging_temp.name) in json.dumps(staged_data)
            ):
                raise RuntimeError("O staging não confirmou o estado esperado sem apply.")
            staging_root = Path(staging_temp.name)
            manifests = list(staging_root.glob("*/tx-*/manifest.json"))
            if len(manifests) != 1:
                raise RuntimeError("O staging não criou exatamente um manifesto de transação.")
            manifest_path = manifests[0]
            bundle_dir = manifest_path.parent
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
            if (
                manifest.get("state") != "staged"
                or hashlib.sha256((bundle_dir / "before.lmu").read_bytes()).hexdigest()
                != before_hash
                or hashlib.sha256((bundle_dir / "after.lmu").read_bytes()).hexdigest()
                != preview["after_sha256"].removeprefix("sha256:")
            ):
                raise RuntimeError("Os bytes staged não correspondem aos hashes verificados.")
            inspect_after_stage = call_tool(process, 10, "project_inspect", {})
            if inspect_after_stage.get("project_revision") != revision:
                raise RuntimeError("A revisão do projeto mudou após staging.")
            if hashlib.sha256(source_lmu.read_bytes()).hexdigest() != before_hash:
                raise RuntimeError("Map0001.lmu mudou após staging.")
            recovery_data = call_tool(process, 11, "change_set_recover", {})["data"]
            if (
                recovery_data.get("recovery_status") != "complete"
                or recovery_data.get("removed_incomplete_count") != 0
                or staged_data["transaction_id"] not in recovery_data.get("retained_staged", [])
                or recovery_data.get("project_files_modified") is not False
                or not manifest_path.exists()
            ):
                raise RuntimeError("A recuperação não preservou o bundle staged verificado.")
            converter = os.environ.get("SGD_MAKER_LCF2XML")
            if not converter:
                raise RuntimeError(
                    "Defina SGD_MAKER_LCF2XML para reler os bytes staged pela liblcf."
                )
            readback_dir = Path(staging_temp.name) / "liblcf-readback"
            readback_dir.mkdir()
            readback_map = readback_dir / "Map0001.lmu"
            readback_map.write_bytes((bundle_dir / "after.lmu").read_bytes())
            readback = subprocess.run(
                [converter, "--2k3", "--encoding", "windows-1252", str(readback_map)],
                cwd=readback_dir,
                capture_output=True,
                text=True,
                check=False,
            )
            if readback.returncode != 0:
                raise RuntimeError(
                    "A liblcf rejeitou o LMU staged: " + readback.stderr[:1000]
                )
            readback_xml = (readback_dir / "Map0001.emu").read_text(encoding="utf-8")
            if event["name"] not in readback_xml or "Hello, traveler!" not in readback_xml:
                raise RuntimeError("A liblcf não releu a fala e o evento staged.")

        return {
            "protocol_version": initialize["protocolVersion"],
            "tools": len(tool_names),
            "project_id": project_id,
            "project_revision": revision,
            "snapshot_consistent": inspect["snapshot_consistent"],
            "source_event": {"id": event["id"], "name": event.get("name")},
            "proposal_valid": validation["data"]["valid"],
            "operation": preview["operation"]["operation"],
            "target_event": {"id": SOURCE_EVENT_ID, "page_id": PAGE_ID, "command_index": COMMAND_INDEX},
            "readback_status": preview["readback_status"],
            "write_applied": preview["write_applied"],
            "staging_status": preview["staging_status"],
            "staged": staged_data,
            "recovery": recovery_data,
            "liblcf_readback": "verified" if with_staging else None,
            "rpgsync_poc": rpgsync_poc,
            "source_lmu_sha256": after_hash,
        }
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)
        if staging_temp is not None:
            staging_temp.cleanup()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--project",
        required=True,
        type=Path,
        help="Caminho da fixture RPG Maker descartável SGD Maker QA Fixture.",
    )
    parser.add_argument(
        "--mcp",
        type=Path,
        default=Path("target/release/sgd-maker-mcp"),
        help="Caminho do binário sgd-maker-mcp.",
    )
    parser.add_argument(
        "--stage",
        action="store_true",
        help="Testa staging readback apenas em diretório temporário descartável.",
    )
    parser.add_argument(
        "--rpgsync-poc",
        action="store_true",
        help="Adapta o ChangeSet validado pelo MCP com rpgsync em staging descartável.",
    )
    args = parser.parse_args()
    try:
        print(
            json.dumps(
                run(args.mcp, args.project, args.stage, args.rpgsync_poc),
                ensure_ascii=False,
                indent=2,
            )
        )
    except (OSError, KeyError, TypeError, ValueError, RuntimeError, TimeoutError) as error:
        print(f"Falha no smoke da fixture MCP: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
