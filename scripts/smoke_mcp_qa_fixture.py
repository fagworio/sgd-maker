#!/usr/bin/env python3
"""Exercise proposal validation and NPC preview against a disposable RM2K3 fixture."""

import argparse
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


def first_unoccupied_position(
    width: int, height: int, events: list[dict[str, Any]]
) -> tuple[int, int]:
    occupied = {
        (event.get("x"), event.get("y"))
        for event in events
        if isinstance(event.get("x"), int) and isinstance(event.get("y"), int)
    }
    for y in range(height):
        for x in range(width):
            if (x, y) not in occupied:
                return x, y
    raise RuntimeError("O mapa não tem uma coordenada desocupada para o preview.")


def run(mcp_binary: Path, project_root: Path, with_staging: bool = False) -> dict[str, Any]:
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

        map_result = call_tool(process, 4, "map_read", {"id": MAP_ID})["data"]
        map_data = map_result["map"]
        width, height = map_data["width"], map_data["height"]
        if (width, height) != (20, 15):
            raise RuntimeError("O mapa 1 não corresponde às dimensões esperadas da fixture QA.")
        events = map_result["events"]
        event = call_tool(
            process,
            5,
            "event_read",
            {"map_id": MAP_ID, "event_id": SOURCE_EVENT_ID},
        )["data"]["event"]
        if event.get("name") != "Inti":
            raise RuntimeError("O evento 9 não corresponde ao template Inti da fixture QA.")
        x, y = first_unoccupied_position(width, height, events)
        new_event_id = max(item["id"] for item in events) + 1

        proposal = {
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": revision,
            "kind": "npc",
            "title": "NPC preview smoke",
            "summary": "Read-only preview against the disposable QA fixture.",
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
                    "observation": "The existing event supplies the NPC template.",
                },
            ],
            "proposal": {
                "name": "Guardiao MCP Preview",
                "role": "Temporary preview for MCP verification.",
                "map_id": MAP_ID,
                "x": x,
                "y": y,
                "dialogue_concept": "Welcome, traveler.",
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
                    "operation": "event.npc.create_from_template",
                    "map_id": MAP_ID,
                    "source_event_id": SOURCE_EVENT_ID,
                    "new_event_id": new_event_id,
                    "name": proposal["proposal"]["name"],
                    "x": x,
                    "y": y,
                    "page_id": PAGE_ID,
                    "command_index": COMMAND_INDEX,
                    "dialogue_line": "Olá, viajante!",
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
            if (
                proposal["proposal"]["name"] not in readback_xml
                or "Olá, viajante!" not in readback_xml
            ):
                raise RuntimeError("A liblcf não leu o nome e a fala do NPC staged.")

        return {
            "protocol_version": initialize["protocolVersion"],
            "tools": len(tool_names),
            "project_id": project_id,
            "project_revision": revision,
            "snapshot_consistent": inspect["snapshot_consistent"],
            "source_event": {"id": event["id"], "name": event.get("name")},
            "proposal_valid": validation["data"]["valid"],
            "operation": preview["operation"]["operation"],
            "new_event_id": new_event_id,
            "position": {"x": x, "y": y, "passability_verified": False},
            "readback_status": preview["readback_status"],
            "write_applied": preview["write_applied"],
            "staging_status": preview["staging_status"],
            "staged": staged_data,
            "recovery": recovery_data,
            "liblcf_readback": "verified" if with_staging else None,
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
    args = parser.parse_args()
    try:
        print(json.dumps(run(args.mcp, args.project, args.stage), ensure_ascii=False, indent=2))
    except (OSError, KeyError, TypeError, ValueError, RuntimeError, TimeoutError) as error:
        print(f"Falha no smoke da fixture MCP: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
