#!/usr/bin/env python3
"""Exercise read-only proposals, passability, and dialogue preview on a disposable RM2K3 fixture."""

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
# The fixture INI does not declare a text encoding. Keep this probe ASCII-safe
# instead of assigning an unverified encoding to non-ASCII bytes.
DIALOGUE_TEXT = "Hello, Codex!"


def project_input_hashes(project_root: Path) -> dict[str, str]:
    inputs = [
        path
        for path in project_root.iterdir()
        if path.is_file()
        and (
            path.name.lower() in {"rpg_rt.ldb", "rpg_rt.lmt", "rpg_rt.ini", "rpg_rt.exe"}
            or (path.name.lower().startswith("map") and path.name.lower().endswith(".lmu"))
        )
    ]
    return {
        path.name: hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sorted(inputs, key=lambda item: item.name.lower())
    }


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


def run_passability_samples(
    process: subprocess.Popen[str], project_id: str, revision: str
) -> list[dict[str, Any]]:
    """Recheck R01 moves, runtime-tested edges, and an unresolved fixture route."""
    samples = [
        (2, {"x": 10, "y": 6}, {"x": 10, "y": 7}, 0, "PASSABLE", "open_floor"),
        (2, {"x": 10, "y": 6}, {"x": 9, "y": 6}, 0, "PASSABLE", "west_open_floor"),
        (2, {"x": 10, "y": 6}, {"x": 10, "y": 5}, 0, "BLOCKED", "alex_page_1"),
        (2, {"x": 10, "y": 6}, {"x": 10, "y": 5}, 1, "PASSABLE", "alex_page_2"),
        (2, {"x": 5, "y": 6}, {"x": 4, "y": 6}, 0, "BLOCKED", "west_wall"),
        (
            2,
            {"x": 2, "y": 12},
            {"x": 2, "y": 11},
            0,
            "BLOCKED",
            "upper_mask0_over_lower_autotile28",
        ),
        (2, {"x": 5, "y": 1}, {"x": 4, "y": 1}, 0, "PASSABLE", "autotile_35_west"),
        (2, {"x": 4, "y": 1}, {"x": 5, "y": 1}, 0, "PASSABLE", "autotile_35_reverse_east"),
        (2, {"x": 4, "y": 1}, {"x": 3, "y": 1}, 0, "BLOCKED", "upper_layer_wall"),
        (2, {"x": 18, "y": 2}, {"x": 17, "y": 2}, 0, "BLOCKED", "autotile_32_solid_wall"),
        (2, {"x": 18, "y": 2}, {"x": 18, "y": 3}, 0, "PASSABLE", "autotile_16_floor_control"),
        (3, {"x": 10, "y": 8}, {"x": 9, "y": 8}, 0, "PASSABLE", "autotile_46_left"),
        (3, {"x": 9, "y": 8}, {"x": 10, "y": 8}, 0, "PASSABLE", "autotile_46_right"),
        (3, {"x": 4, "y": 3}, {"x": 4, "y": 2}, 0, "PASSABLE", "autotile_42_approach"),
        (3, {"x": 4, "y": 2}, {"x": 4, "y": 3}, 0, "PASSABLE", "autotile_42_return"),
        (3, {"x": 4, "y": 2}, {"x": 3, "y": 2}, 0, "BLOCKED", "autotile_46_mask0_solid"),
        (3, {"x": 3, "y": 2}, {"x": 4, "y": 2}, 0, "BLOCKED", "autotile_46_mask0_exit_solid"),
        (2, {"x": 9, "y": 13}, {"x": 9, "y": 14}, 0, "PASSABLE", "autotile_34_down"),
        (2, {"x": 9, "y": 14}, {"x": 10, "y": 14}, 0, "PASSABLE", "autotile_34_right"),
        (2, {"x": 10, "y": 14}, {"x": 9, "y": 14}, 0, "PASSABLE", "autotile_34_left"),
        (2, {"x": 9, "y": 14}, {"x": 9, "y": 13}, 0, "PASSABLE", "autotile_34_up"),
        (2, {"x": 6, "y": 8}, {"x": 6, "y": 9}, 0, "PASSABLE", "upper_layer_down_no_pass_above"),
        (2, {"x": 6, "y": 9}, {"x": 6, "y": 8}, 0, "PASSABLE", "upper_layer_up_no_pass_above"),
    ]
    results = []
    for request_id, (map_id, origin, destination, variable_100, expected, case) in enumerate(
        samples, start=30
    ):
        response = call_tool(
            process,
            request_id,
            "map_passability",
            {
                "map_id": map_id,
                "mode": "move",
                "from": origin,
                "to": destination,
                "runtime_state": {"variables": {"100": variable_100}},
            },
        )
        data = response.get("data", {})
        if (
            response.get("project_id") != project_id
            or response.get("project_revision") != revision
            or response.get("snapshot_consistent") is not True
            or data.get("map_id") != map_id
            or data.get("status") != expected
            or data.get("analysis_complete") is not True
        ):
            raise RuntimeError(
                f"A amostra de passabilidade {case} divergiu: esperado {expected}, recebido {data}."
            )
        if case in {
            "autotile_32_solid_wall",
            "autotile_16_floor_control",
            "autotile_46_left",
            "autotile_46_right",
            "autotile_42_approach",
            "autotile_42_return",
            "autotile_46_mask0_solid",
            "autotile_46_mask0_exit_solid",
            "autotile_34_down",
            "autotile_34_right",
            "autotile_34_left",
            "autotile_34_up",
            "upper_mask0_over_lower_autotile28",
        }:
            destination_details = data.get("details", {}).get("destination", {})
            expected_destination = {
                "autotile_32_solid_wall": {
                    "lower_tile_id": 4532,
                    "lower_autotile_id": 32,
                    "lower_mask": 48,
                    "upper_tile_id": 10000,
                    "upper_mask": 31,
                    "rule": "lower_layer_direction_block",
                },
                "autotile_16_floor_control": {
                    "lower_tile_id": 4066,
                    "lower_autotile_id": 16,
                    "lower_mask": 15,
                },
                "autotile_46_left": {
                    "lower_tile_id": 4096,
                    "lower_autotile_id": 46,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "autotile_46_right": {
                    "lower_tile_id": 4217,
                    "lower_autotile_id": 17,
                    "lower_mask": 15,
                },
                "autotile_42_approach": {
                    "lower_tile_id": 4142,
                    "lower_autotile_id": 42,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "autotile_42_return": {
                    "lower_tile_id": 4107,
                    "lower_autotile_id": 7,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "autotile_46_mask0_solid": {
                    "lower_tile_id": 4196,
                    "lower_autotile_id": 46,
                    "lower_mask": 0,
                    "rule": "lower_layer_direction_block",
                },
                "autotile_46_mask0_exit_solid": {
                    "lower_tile_id": 4142,
                    "lower_autotile_id": 42,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "autotile_34_down": {
                    "lower_tile_id": 4234,
                    "lower_autotile_id": 34,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "autotile_34_right": {
                    "lower_tile_id": 4201,
                    "lower_autotile_id": 1,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "autotile_34_left": {
                    "lower_tile_id": 4234,
                    "lower_autotile_id": 34,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "autotile_34_up": {
                    "lower_tile_id": 4000,
                    "lower_autotile_id": 0,
                    "lower_mask": 15,
                    "rule": "lower_layer_direction_allow",
                },
                "upper_mask0_over_lower_autotile28": {
                    "lower_tile_id": 4078,
                    "upper_tile_id": 10010,
                    "upper_mask": 0,
                    "rule": "upper_layer_direction_block",
                },
            }[case]
            if any(
                destination_details.get(key) != value
                for key, value in expected_destination.items()
            ):
                raise RuntimeError(
                    f"A amostra {case} retornou detalhes de tile inesperados: {destination_details}."
                )
            if case == "autotile_32_solid_wall" and data.get("details", {}).get(
                "event_collision", {}
            ).get("status") != "NOT_NEEDED":
                raise RuntimeError("O bloqueio autotile 32 deve independer de colisão de evento.")
            if case == "upper_mask0_over_lower_autotile28" and data.get("details", {}).get(
                "event_collision", {}
            ).get("status") != "NOT_NEEDED":
                raise RuntimeError(
                    "O bloqueio da camada superior deve ocorrer antes da colisão de evento."
                )
            if case in {
                "autotile_46_left",
                "autotile_46_right",
                "autotile_42_approach",
                "autotile_42_return",
                "autotile_46_mask0_solid",
                "autotile_46_mask0_exit_solid",
                "autotile_34_right",
                "autotile_34_up",
            }:
                source_details = data.get("details", {}).get("source", {})
                expected_source = {
                    "autotile_46_left": {
                        "lower_tile_id": 4217,
                        "lower_autotile_id": 17,
                        "lower_mask": 15,
                    },
                    "autotile_46_right": {
                        "lower_tile_id": 4096,
                        "lower_autotile_id": 46,
                        "lower_mask": 15,
                    },
                    "autotile_42_approach": {
                        "lower_tile_id": 4107,
                        "lower_autotile_id": 7,
                        "lower_mask": 15,
                        "rule": "lower_layer_direction_allow",
                    },
                    "autotile_42_return": {
                        "lower_tile_id": 4142,
                        "lower_autotile_id": 42,
                        "lower_mask": 15,
                        "rule": "lower_layer_direction_allow",
                    },
                    "autotile_46_mask0_solid": {
                        "lower_tile_id": 4142,
                        "lower_autotile_id": 42,
                        "lower_mask": 15,
                    },
                    "autotile_46_mask0_exit_solid": {
                        "lower_tile_id": 4196,
                        "lower_autotile_id": 46,
                        "lower_mask": 0,
                        "rule": "lower_layer_direction_block",
                    },
                    "autotile_34_right": {
                        "lower_tile_id": 4234,
                        "lower_autotile_id": 34,
                        "lower_mask": 15,
                        "rule": "lower_layer_direction_allow",
                    },
                    "autotile_34_up": {
                        "lower_tile_id": 4234,
                        "lower_autotile_id": 34,
                        "lower_mask": 15,
                        "rule": "lower_layer_direction_allow",
                    },
                }[case]
                if any(
                    source_details.get(key) != value
                    for key, value in expected_source.items()
                ):
                    raise RuntimeError(
                        f"A amostra {case} retornou tile de origem inesperado: {source_details}."
                    )
                expected_collision = (
                    "NOT_NEEDED"
                    if case in {"autotile_46_mask0_solid", "autotile_46_mask0_exit_solid"}
                    else "PASSABLE"
                )
                if data.get("details", {}).get("event_collision", {}).get(
                    "status"
                ) != expected_collision:
                    raise RuntimeError(
                        f"A amostra {case} retornou colisão de evento inesperada."
                    )
        if case == "upper_layer_down_no_pass_above":
            details = data.get("details", {})
            source_details = details.get("source", {})
            destination_details = details.get("destination", {})
            if any(
                source_details.get(key) != value
                for key, value in {
                    "upper_tile_id": 10100,
                    "upper_mask": 15,
                    "rule": "upper_layer_allows_direction_without_above_flag",
                }.items()
            ) or any(
                destination_details.get(key) != value
                for key, value in {
                    "lower_tile_id": 4533,
                    "lower_autotile_id": 33,
                    "lower_mask": 48,
                    "upper_tile_id": 10000,
                    "upper_mask": 31,
                    "rule": "lower_wall_autotile_opening",
                }.items()
            ):
                raise RuntimeError(
                    "A amostra upper_layer_down_no_pass_above retornou tiles ou regra inesperados."
                )
            if details.get("event_collision", {}).get("status") != "PASSABLE":
                raise RuntimeError(
                    "A amostra upper_layer_down_no_pass_above deve estar livre de colisões."
                )
        if case == "upper_layer_up_no_pass_above":
            details = data.get("details", {})
            source_details = details.get("source", {})
            destination_details = details.get("destination", {})
            if any(
                source_details.get(key) != value
                for key, value in {
                    "lower_tile_id": 4533,
                    "lower_autotile_id": 33,
                    "lower_mask": 48,
                    "upper_tile_id": 10000,
                    "upper_mask": 31,
                    "rule": "lower_wall_autotile_opening",
                }.items()
            ) or any(
                destination_details.get(key) != value
                for key, value in {"upper_tile_id": 10100, "upper_mask": 15}.items()
            ):
                raise RuntimeError(
                    "A amostra upper_layer_up_no_pass_above retornou tiles ou regra inesperados."
                )
            if details.get("event_collision", {}).get("status") != "PASSABLE":
                raise RuntimeError(
                    "A amostra upper_layer_up_no_pass_above deve estar livre de colisões."
                )
        results.append(
            {
                "case": case,
                "map_id": map_id,
                "from": origin,
                "to": destination,
                "variable_100": variable_100,
                "expected": expected,
                "actual": data["status"],
                "destination": data.get("details", {}).get("destination", {}),
            }
        )
    route_response = call_tool(
        process,
        50,
        "map_passability",
        {
            "map_id": 2,
            "mode": "route",
            "start": {"x": 10, "y": 6},
            "goal": {"x": 5, "y": 1},
            "runtime_state": {"variables": {"100": 1}},
        },
    )
    route = route_response.get("data", {})
    if (
        route_response.get("project_id") != project_id
        or route_response.get("project_revision") != revision
        or route_response.get("snapshot_consistent") is not True
        or route.get("map_id") != 2
        or route.get("status") != "UNKNOWN"
        or route.get("reachable") is not None
        or route.get("reason") != "unknown_edges_prevented_conclusion"
        or route.get("unknown_edges_seen") != 2
    ):
        raise RuntimeError(
            "A rota do início original ao autotile 35 deve permanecer UNKNOWN por arestas não modeladas: "
            f"{route}."
        )
    results.append(
        {
            "case": "basement_route_unknown",
            "map_id": 2,
            "from": {"x": 10, "y": 6},
            "to": {"x": 5, "y": 1},
            "expected": "UNKNOWN",
            "actual": route["status"],
            "reason": route["reason"],
            "unknown_edges_seen": route["unknown_edges_seen"],
        }
    )
    observed_route_response = call_tool(
        process,
        51,
        "map_passability",
        {
            "map_id": 2,
            "mode": "route",
            "start": {"x": 10, "y": 6},
            "goal": {"x": 6, "y": 8},
            "max_nodes": 500,
            "runtime_state": {"variables": {"100": 0}},
        },
    )
    observed_route = observed_route_response.get("data", {})
    expected_path = [
        {"x": 10, "y": 6},
        {"x": 10, "y": 7},
        {"x": 10, "y": 8},
        {"x": 9, "y": 8},
        {"x": 8, "y": 8},
        {"x": 7, "y": 8},
        {"x": 6, "y": 8},
    ]
    if (
        observed_route_response.get("project_id") != project_id
        or observed_route_response.get("project_revision") != revision
        or observed_route_response.get("snapshot_consistent") is not True
        or observed_route.get("map_id") != 2
        or observed_route.get("status") != "PASSABLE"
        or observed_route.get("reachable") is not True
        or observed_route.get("analysis_complete") is not True
        or observed_route.get("path") != expected_path
        or observed_route.get("step_directions")
        != ["down", "down", "left", "left", "left", "left"]
    ):
        raise RuntimeError(
            "A rota homologada até (6,8) divergiu do Test Play: "
            f"{observed_route}."
        )
    results.append(
        {
            "case": "testplay_route_to_upper_layer_sample",
            "map_id": 2,
            "from": {"x": 10, "y": 6},
            "to": {"x": 6, "y": 8},
            "expected": "PASSABLE",
            "actual": observed_route["status"],
            "path": observed_route["path"],
            "step_directions": observed_route["step_directions"],
        }
    )
    bounded_route_response = call_tool(
        process,
        52,
        "map_passability",
        {
            "map_id": 2,
            "mode": "route",
            "start": {"x": 10, "y": 6},
            "goal": {"x": 6, "y": 8},
            "max_nodes": 1,
            "runtime_state": {"variables": {"100": 0}},
        },
    )
    bounded_route = bounded_route_response.get("data", {})
    if (
        bounded_route_response.get("project_id") != project_id
        or bounded_route_response.get("project_revision") != revision
        or bounded_route_response.get("snapshot_consistent") is not True
        or bounded_route.get("status") != "UNKNOWN"
        or bounded_route.get("reachable") is not None
        or bounded_route.get("analysis_complete") is not False
        or bounded_route.get("reason") != "node_limit_reached"
        or bounded_route.get("nodes_visited") != 1
        or bounded_route.get("max_nodes") != 1
    ):
        raise RuntimeError(
            "A rota truncada pelo limite de nós não permaneceu UNKNOWN: "
            f"{bounded_route}."
        )
    results.append(
        {
            "case": "route_node_limit_unknown",
            "map_id": 2,
            "from": {"x": 10, "y": 6},
            "to": {"x": 6, "y": 8},
            "max_nodes": 1,
            "expected": "UNKNOWN",
            "actual": bounded_route["status"],
            "reason": bounded_route["reason"],
            "analysis_complete": bounded_route["analysis_complete"],
            "nodes_visited": bounded_route["nodes_visited"],
        }
    )
    return results


def run_dynamic_event_boundary_check(
    process: subprocess.Popen[str], project_id: str, revision: str
) -> list[dict[str, Any]]:
    """Keep incomplete World Map event state conservative in every runtime case."""
    cases = [
        ("missing", None, "UNKNOWN", "event_runtime_state_unknown"),
        ("inactive", 0, "PASSABLE", None),
        ("moving", 1, "UNKNOWN", "event_movement_unmodeled"),
        ("autonomous", 2, "UNKNOWN", "autonomous_event_unmodeled"),
    ]
    results = []
    for request_id, (case, variable_100, expected, reason) in enumerate(cases, start=20):
        arguments: dict[str, Any] = {
            "map_id": 3,
            "mode": "move",
            "from": {"x": 10, "y": 6},
            "to": {"x": 10, "y": 7},
        }
        if variable_100 is not None:
            arguments["runtime_state"] = {"variables": {"100": variable_100}}
        response = call_tool(process, request_id, "map_passability", arguments)
        data = response.get("data", {})
        reason_data = data.get("reason")
        actual_reason = reason_data.get("code") if isinstance(reason_data, dict) else None
        if (
            response.get("project_id") != project_id
            or response.get("project_revision") != revision
            or response.get("snapshot_consistent") is not True
            or data.get("map_id") != 3
            or data.get("status") != expected
            or actual_reason != reason
        ):
            raise RuntimeError(
                f"A fronteira dinâmica {case} divergiu: esperado {expected}/{reason}, "
                f"recebido {data.get('status')}/{actual_reason}."
            )
        results.append(
            {
                "case": case,
                "variable_100": variable_100,
                "expected": expected,
                "actual": data["status"],
                "reason": actual_reason,
            }
        )
    return results


def run_passability_position_check(
    process: subprocess.Popen[str], project_id: str, revision: str
) -> dict[str, Any]:
    """Verify candidate search and advisory NPC proposal diagnostics on the QA clone."""
    map_id = 2  # Brian's House, used by the existing R01 movement observations.
    map_response = call_tool(process, 40, "map_read", {"id": map_id})
    map_data = map_response["data"]["map"]
    if map_response.get("project_id") != project_id or map_response.get("project_revision") != revision:
        raise RuntimeError("A leitura do mapa de passabilidade divergiu do snapshot autorizado.")
    width = map_data.get("width")
    height = map_data.get("height")
    if not isinstance(width, int) or not isinstance(height, int):
        raise RuntimeError("O mapa 2 não retornou dimensões para validar candidatos.")

    occupied = {
        (event.get("x"), event.get("y"))
        for event in map_response["data"].get("events", [])
        if isinstance(event.get("x"), int) and isinstance(event.get("y"), int)
    }
    candidates = call_tool(
        process,
        41,
        "map_passability",
        {
            "map_id": map_id,
            "mode": "candidates",
            "center": {"x": 10, "y": 6},
            "radius": 2,
            "candidate_limit": 20,
        },
    )
    data = candidates.get("data", {})
    if (
        candidates.get("project_id") != project_id
        or candidates.get("project_revision") != revision
        or candidates.get("snapshot_consistent") is not True
        or data.get("mode") != "candidates"
    ):
        raise RuntimeError("A busca de candidatos não manteve identidade e revisão do snapshot.")
    selected = next(
        (
            item
            for item in data.get("candidates", [])
            if item.get("occupancy", {}).get("status") == "PASSABLE"
            and item.get("entry_status", {}).get("status") == "PASSABLE"
            and (item.get("position", {}).get("x"), item.get("position", {}).get("y")) not in occupied
        ),
        None,
    )
    if selected is None:
        raise RuntimeError("A busca não encontrou uma coordenada livre com entrada conhecida na área R01.")
    position = selected["position"]
    if not (0 <= position["x"] < width and 0 <= position["y"] < height):
        raise RuntimeError("O MCP retornou uma coordenada candidata fora dos limites do mapa.")

    hypothetical_route = call_tool(
        process,
        43,
        "map_passability",
        {
            "map_id": map_id,
            "mode": "route",
            "start": {"x": 10, "y": 6},
            "goal": {"x": 10, "y": 7},
            "hypothetical_blocked_positions": [{"x": 10, "y": 7}],
        },
    )
    route_data = hypothetical_route.get("data", {})
    if (
        hypothetical_route.get("project_id") != project_id
        or hypothetical_route.get("project_revision") != revision
        or route_data.get("mode") != "route"
        or route_data.get("status") != "BLOCKED"
        or route_data.get("reason") != "route_endpoint_occupied_by_hypothetical_event"
    ):
        raise RuntimeError("A rota não simulou o tile do NPC como ocupado.")

    adjacent_access = call_tool(
        process,
        44,
        "map_passability",
        {
            "map_id": map_id,
            "mode": "candidates",
            "center": {"x": 10, "y": 7},
            "origin": {"x": 10, "y": 6},
            "radius": 0,
            "candidate_limit": 1,
        },
    )
    access_data = adjacent_access.get("data", {})
    if (
        adjacent_access.get("project_id") != project_id
        or adjacent_access.get("project_revision") != revision
        or adjacent_access.get("snapshot_consistent") is not True
        or access_data.get("mode") != "candidates"
        or access_data.get("status") != "PASSABLE"
        or access_data.get("candidates", [{}])[0]
        .get("interaction_access", {})
        .get("candidate_blocked_during_route")
        is not True
    ):
        raise RuntimeError("O acesso adjacente explícito não foi confirmado pelo MCP.")

    observed_route_candidate = call_tool(
        process,
        45,
        "map_passability",
        {
            "map_id": map_id,
            "mode": "candidates",
            "center": {"x": 6, "y": 8},
            "origin": {"x": 10, "y": 6},
            "radius": 0,
            "candidate_limit": 1,
        },
    )
    observed_candidate_data = observed_route_candidate.get("data", {})
    observed_candidate = observed_candidate_data.get("candidates", [{}])[0]
    observed_access = observed_candidate.get("interaction_access", {})
    if (
        observed_route_candidate.get("project_id") != project_id
        or observed_route_candidate.get("project_revision") != revision
        or observed_route_candidate.get("snapshot_consistent") is not True
        or observed_candidate_data.get("status") != "PASSABLE"
        or observed_candidate.get("position") != {"x": 6, "y": 8}
        or observed_candidate.get("occupancy", {}).get("status") != "PASSABLE"
        or observed_candidate.get("entry_status", {}).get("status") != "PASSABLE"
        or observed_access.get("status") != "PASSABLE"
        or observed_access.get("candidate_blocked_during_route") is not True
    ):
        raise RuntimeError(
            "A posição livre na rota observada não validou acesso de interação "
            f"com o tile do candidato ocupado: {observed_candidate_data}."
        )

    occupied_event_candidate = call_tool(
        process,
        46,
        "map_passability",
        {
            "map_id": map_id,
            "mode": "candidates",
            "center": {"x": 12, "y": 4},
            "origin": {"x": 10, "y": 6},
            "radius": 0,
            "candidate_limit": 1,
        },
    )
    occupied_event_data = occupied_event_candidate.get("data", {})
    occupied_candidates = occupied_event_data.get("blocked_candidates", [])
    occupied_candidate = occupied_candidates[0] if occupied_candidates else {}
    if (
        occupied_event_candidate.get("project_id") != project_id
        or occupied_event_candidate.get("project_revision") != revision
        or occupied_event_candidate.get("snapshot_consistent") is not True
        or occupied_event_data.get("status") != "BLOCKED"
        or occupied_event_data.get("candidates") != []
        or occupied_candidate.get("position") != {"x": 12, "y": 4}
        or occupied_candidate.get("occupancy", {}).get("status") != "BLOCKED"
        or occupied_candidate.get("occupancy", {}).get("reason")
        != "event_occupies_candidate_position"
    ):
        raise RuntimeError(
            "A posição ocupada pelo evento Basement não foi rejeitada como candidata: "
            f"{occupied_event_data}."
        )

    proposal = {
        "contract_version": "1.0",
        "project_id": project_id,
        "project_revision": revision,
        "kind": "npc",
        "title": "Advisory passability smoke",
        "summary": "Validate the read-only NPC placement diagnostic without creating an event.",
        "evidence": [
            {
                "tool": "map_read",
                "record_id": str(map_id),
                "observation": "Map dimensions and occupied event coordinates were read.",
            }
        ],
        "proposal": {
            "name": "QA candidate",
            "role": "Read-only passability smoke proposal",
            "map_id": map_id,
            "x": position["x"],
            "y": position["y"],
            "dialogue_concept": "No event is created by this proposal.",
        },
        "assumptions": [],
        "open_questions": [],
        "status": "draft",
        "human_review_required": True,
    }
    validation = call_tool(process, 42, "proposal_validate", {"proposal": proposal})
    validation_data = validation.get("data", {})
    diagnostic = validation_data.get("passability_diagnostic", {})
    if (
        validation.get("project_id") != project_id
        or validation.get("project_revision") != revision
        or validation.get("snapshot_consistent") is not True
        or validation_data.get("valid") is not True
        or diagnostic.get("status") != "UNKNOWN"
        or diagnostic.get("scope") != "advisory"
        or diagnostic.get("affects_structural_validity") is not False
        or diagnostic.get("analysis", {}).get("mode") != "candidates"
        or diagnostic.get("analysis", {}).get("origin") is not None
    ):
        raise RuntimeError("O diagnóstico NPC desconhecido afetou a validação estrutural ou perdeu o vínculo do snapshot.")
    return {
        "map_id": map_id,
        "candidate_search_status": data.get("status"),
        "candidate_search_complete": data.get("analysis_complete"),
        "selected_position": position,
        "hypothetical_route_status": route_data.get("status"),
        "explicit_origin_adjacent_access_status": access_data.get("status"),
        "observed_route_candidate_status": observed_candidate_data.get("status"),
        "observed_route_candidate_position": observed_candidate.get("position"),
        "observed_route_candidate_interaction_access": observed_access.get("status"),
        "occupied_event_candidate_status": occupied_event_data.get("status"),
        "occupied_event_candidate_reason": occupied_candidate.get("occupancy", {}).get("reason"),
        "proposal_valid": validation_data["valid"],
        "proposal_passability_status": diagnostic["status"],
        "unknown_access_due_to_missing_origin": diagnostic["analysis"]["candidates"][0]["interaction_access"]["reason"],
    }


def run_npc_candidate_plan_check(
    process: subprocess.Popen[str], project_id: str, revision: str
) -> dict[str, Any]:
    """Exercise only the new NPC candidate planner on the existing R01 clone."""
    result = call_tool(
        process,
        47,
        "npc_candidate_plan",
        {
            "project_id": project_id,
            "project_revision": revision,
            "map_id": 2,
            "event_id": 20,
            "name": "R07 NPC Candidate",
            "position": {"x": 8, "y": 6},
            "layer": "same",
            "origin": {"x": 10, "y": 6},
            "runtime_state": {"variables": {"100": 0}},
        },
    )
    data = result.get("data", {})
    candidate = data.get("candidate", {})
    preservation = data.get("preservation", {})
    passability = data.get("passability", {})
    if (
        result.get("project_id") != project_id
        or result.get("project_revision") != revision
        or result.get("snapshot_consistent") is not True
        or data.get("output_scope") != "memory_only"
        or data.get("lcf_bytes_created") is not False
        or data.get("write_applied") is not False
        or data.get("human_review_required") is not True
        or candidate.get("id") != 20
        or candidate.get("map_id") != 2
        or candidate.get("position") != {"x": 8, "y": 6}
        or candidate.get("pages", [{}])[0].get("interaction") != "no_commands"
        or passability.get("status") != "PASSABLE"
        or passability.get("entry") != "PASSABLE"
        or passability.get("interaction_access") != "PASSABLE"
        or passability.get("reachable_interaction_position") != {"x": 8, "y": 5}
        or preservation.get("existing_event_count") != 19
        or preservation.get("preservation_verified") is not True
        or preservation.get("before_events_sha256") != preservation.get("after_events_sha256")
    ):
        raise RuntimeError(f"O planejamento read-only do candidato NPC divergiu: {data}.")
    return {
        "event_id": candidate["id"],
        "position": candidate["position"],
        "interaction": candidate["pages"][0]["interaction"],
        "passability": passability,
        "existing_event_count": preservation["existing_event_count"],
        "preservation_verified": preservation["preservation_verified"],
        "output_scope": data["output_scope"],
        "lcf_bytes_created": data["lcf_bytes_created"],
        "write_applied": data["write_applied"],
    }


def run(
    mcp_binary: Path,
    project_root: Path,
    with_staging: bool = False,
    with_rpgsync_poc: bool = False,
    with_write: bool = False,
    with_passability: bool = False,
    with_npc_candidate: bool = False,
) -> dict[str, Any]:
    project_root = project_root.resolve(strict=True)
    if project_root.name != "SGD Maker QA Fixture":
        raise RuntimeError("O caminho informado não é a fixture 'SGD Maker QA Fixture'.")
    source_lmu = project_root / "Map0001.lmu"
    before_hash = hashlib.sha256(source_lmu.read_bytes()).hexdigest()
    if with_write and not (project_root / ".sgd-maker-disposable.json").is_file():
        raise RuntimeError("--write-check exige o marcador local de cópia descartável.")
    if with_write and not with_staging:
        raise RuntimeError("--write-check exige também --stage.")
    original_project_hashes = project_input_hashes(project_root)
    staging_temp = tempfile.TemporaryDirectory(prefix="sgd-maker-smoke-staging-") if with_staging else None
    command = [str(mcp_binary.resolve(strict=True)), "--project", str(project_root)]
    if staging_temp is not None:
        command.extend(["--staging-root", staging_temp.name])
    if with_write:
        command.extend(["--write-root", str(project_root)])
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
        if with_passability and "map_passability" not in tool_names:
            raise RuntimeError("O binário MCP não anuncia map_passability; compile a versão atual.")
        if with_npc_candidate and "npc_candidate_plan" not in tool_names:
            raise RuntimeError("O binário MCP não anuncia as ferramentas R07 read-only atuais.")
        if ("change_set_stage" in tool_names) != with_staging or (
            "change_set_recover" in tool_names
        ) != with_write:
            raise RuntimeError("A ferramenta de staging não respeitou o opt-in de startup.")
        write_tools = {"change_set_approve", "change_set_apply", "change_set_undo"}
        if (write_tools.issubset(tool_names)) != with_write:
            raise RuntimeError("As ferramentas de transação não respeitaram o opt-in de startup.")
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
        if with_write:
            denied_recovery = rpc_request(
                process,
                95,
                "tools/call",
                {
                    "name": "change_set_recover",
                    "arguments": {"staging_root": "/tmp/other-project"},
                },
            )
            if denied_recovery.get("isError") is not True:
                raise RuntimeError("Recovery aceitou um caminho arbitrário em argumentos.")
            for request_id, name in [(92, "change_set_approve"), (93, "change_set_apply"), (94, "change_set_undo")]:
                denied = rpc_request(
                    process,
                    request_id,
                    "tools/call",
                    {"name": name, "arguments": {}},
                )
                if denied.get("isError") is not True:
                    raise RuntimeError(f"A ferramenta {name} aceitou argumentos incompletos.")
        else:
            denied_recovery = rpc_request(
                process,
                95,
                "tools/call",
                {"name": "change_set_recover", "arguments": {}},
            )
            if denied_recovery.get("isError") is not True:
                raise RuntimeError("O servidor sem --write-root aceitou recovery.")
            for request_id, name in [(92, "change_set_approve"), (93, "change_set_apply"), (94, "change_set_undo")]:
                denied = rpc_request(
                    process,
                    request_id,
                    "tools/call",
                    {"name": name, "arguments": {}},
                )
                if denied.get("isError") is not True:
                    raise RuntimeError(f"O servidor sem raiz de escrita aceitou {name}.")

        inspect = call_tool(process, 3, "project_inspect", {})
        if inspect.get("snapshot_consistent") is not True:
            raise RuntimeError("O snapshot da fixture não está consistente.")
        project_id = inspect["project_id"]
        revision = inspect["project_revision"]
        passability_samples = (
            run_passability_samples(process, project_id, revision) if with_passability else None
        )
        dynamic_event_boundaries = (
            run_dynamic_event_boundary_check(process, project_id, revision)
            if with_passability
            else None
        )
        passability_position_check = (
            run_passability_position_check(process, project_id, revision) if with_passability else None
        )
        npc_candidate_plan_check = (
            run_npc_candidate_plan_check(process, project_id, revision)
            if with_npc_candidate
            else None
        )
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
        page = next(
            (item for item in event.get("page_details", []) if item.get("id") == PAGE_ID),
            None,
        )
        if page is None:
            raise RuntimeError("A página alvo do diálogo não existe no evento Inti.")
        commands = page.get("commands", [])
        if not 0 <= COMMAND_INDEX < len(commands) or commands[COMMAND_INDEX].get("code") != 20110:
            raise RuntimeError("O índice alvo não aponta para uma linha ShowMessage_2 suportada.")
        before_dialogue = commands[COMMAND_INDEX].get("text")
        if not isinstance(before_dialogue, str) or not before_dialogue:
            raise RuntimeError("A linha de diálogo original não contém texto para substituir.")
        proposal = {
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": revision,
            "kind": "event",
            "title": "Dialogue preview smoke",
            "summary": "Replace one reviewed dialogue line with an accented Portuguese greeting.",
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
                "dialogue_text": DIALOGUE_TEXT,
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
        after_project_hashes = project_input_hashes(project_root)
        if after_project_hashes != original_project_hashes:
            raise RuntimeError("Um arquivo de entrada do projeto mudou durante o smoke MCP.")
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
            if with_write:
                recovery_data = call_tool(process, 11, "change_set_recover", {})["data"]
                if (
                    recovery_data.get("recovery_status") != "complete"
                    or recovery_data.get("removed_incomplete_count") != 0
                    or staged_data["transaction_id"] not in recovery_data.get("retained_staged", [])
                    or recovery_data.get("project_root_touched") is not True
                    or recovery_data.get("project_lcf_files_modified") is not False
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
            cli_binary = Path(
                os.environ.get("SGD_MAKER_CLI", str(mcp_binary.resolve().with_name("sgd-maker")))
            )
            audit = subprocess.run(
                [str(cli_binary.resolve(strict=True)), "audit-lcf", str(readback_map), "--json"],
                cwd=readback_dir,
                capture_output=True,
                text=True,
                check=False,
                timeout=30,
            )
            if audit.returncode != 0:
                raise RuntimeError("O auditor estrutural rejeitou o LMU staged: " + audit.stderr[:1000])
            try:
                audit_report = json.loads(audit.stdout)
            except json.JSONDecodeError as error:
                raise RuntimeError("O auditor estrutural não retornou JSON válido.") from error
            if audit_report.get("status") != "ok" or audit_report.get("diagnostics"):
                raise RuntimeError("O auditor estrutural retornou status/diagnósticos inesperados.")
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
            if event["name"] not in readback_xml or DIALOGUE_TEXT not in readback_xml:
                raise RuntimeError("A liblcf não releu a fala e o evento staged.")

        return {
            "protocol_version": initialize["protocolVersion"],
            "tools": len(tool_names),
            "project_id": project_id,
            "project_revision": revision,
            "snapshot_consistent": inspect["snapshot_consistent"],
            "source_event": {"id": event["id"], "name": event.get("name")},
            "dialogue_before": before_dialogue,
            "dialogue_after": DIALOGUE_TEXT,
            "proposal_valid": validation["data"]["valid"],
            "operation": preview["operation"]["operation"],
            "target_event": {"id": SOURCE_EVENT_ID, "page_id": PAGE_ID, "command_index": COMMAND_INDEX},
            "readback_status": preview["readback_status"],
            "write_applied": preview["write_applied"],
            "staging_status": preview["staging_status"],
            "staged": staged_data,
            "recovery": recovery_data,
            "structural_audit": "ok" if with_staging else None,
            "liblcf_readback": "verified" if with_staging else None,
            "rpgsync_poc": rpgsync_poc,
            "passability_samples": passability_samples,
            "dynamic_event_boundaries": dynamic_event_boundaries,
            "passability_position_check": passability_position_check,
            "npc_candidate_plan_check": npc_candidate_plan_check,
            "source_lmu_sha256": after_hash,
            "project_input_hashes_unchanged": True,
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
    parser.add_argument(
        "--write-check",
        action="store_true",
        help="Confirma opt-in e rejeição de argumentos inválidos; não aprova nem aplica alterações.",
    )
    parser.add_argument(
        "--passability-check",
        action="store_true",
        help="Testa as amostras R01, fronteiras de evento dinâmico e diagnóstico de candidatos/proposta NPC.",
    )
    parser.add_argument(
        "--npc-candidate-check",
        action="store_true",
        help="Testa somente o planejamento NPC read-only em memória na fixture R01 existente.",
    )
    args = parser.parse_args()
    try:
        print(
            json.dumps(
                run(
                    args.mcp,
                    args.project,
                    args.stage,
                    args.rpgsync_poc,
                    args.write_check,
                    args.passability_check,
                    args.npc_candidate_check,
                ),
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
