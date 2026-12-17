use crate::*;
use crate::{core_error_result, error_result, parse, parse_empty, success_result};
use rmcp::model::{CallToolResult, JsonObject};
use serde_json::{Value, json};
use sgd_maker_project_core::ProjectSession;
use std::sync::Arc;

pub(crate) fn refresh_project_report(
    project: &ProjectSession,
    previous_revision: &str,
    arguments: Value,
) -> CallToolResult {
    if let Err(message) = parse_empty(arguments) {
        return error_result("invalid_arguments", &message);
    }
    let revision_changed = project.project_revision() != previous_revision;
    let mut report = match project.project_inspect() {
        Ok(report) => report,
        Err(error) => return core_error_result(error),
    };
    let Some(data) = report
        .as_object_mut()
        .and_then(|envelope| envelope.get_mut("data"))
        .and_then(Value::as_object_mut)
    else {
        return error_result(
            "internal_error",
            "A resposta de atualização não corresponde ao contrato do Project Core.",
        );
    };
    data.insert(
        "refresh".to_owned(),
        json!({
            "previous_revision": previous_revision,
            "revision_changed": revision_changed,
        }),
    );
    success_result(report)
}

pub(crate) fn schema(required: &[&str]) -> Arc<JsonObject> {
    object_schema(&[], required)
}

pub(crate) fn page_schema() -> Arc<JsonObject> {
    object_schema(
        &[
            ("offset", "integer", "Índice inicial; padrão 0."),
            (
                "limit",
                "integer",
                "Itens por página, de 1 a 100; padrão 50.",
            ),
        ],
        &[],
    )
}

pub(crate) fn variable_usage_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "variable_id": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 4294967295_u64,
                    "description": "ID de variável existente. Quando omitido, lista as variáveis com contagens paginadas."
                },
                "offset": { "type": "integer", "minimum": 0, "description": "Índice inicial; padrão 0." },
                "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Itens por página, de 1 a 100; padrão 50." }
            },
            "additionalProperties": false
        })
        .as_object()
        .expect("variable usage schema is an object")
        .clone(),
    )
}

pub(crate) fn switch_usage_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "switch_id": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 4294967295_u64,
                    "description": "ID de switch existente. Quando omitido, lista os switches com contagens paginadas."
                },
                "offset": { "type": "integer", "minimum": 0, "description": "Índice inicial; padrão 0." },
                "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Itens por página, de 1 a 100; padrão 50." }
            },
            "additionalProperties": false
        })
        .as_object()
        .expect("switch usage schema is an object")
        .clone(),
    )
}

pub(crate) fn map_passability_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "map_id": { "type": "integer", "minimum": 0 },
                "mode": { "type": "string", "enum": ["move", "route", "candidates"] },
                "direction": { "type": "string", "enum": ["up", "right", "down", "left"] },
                "from": { "$ref": "#/$defs/position" },
                "to": { "$ref": "#/$defs/position" },
                "start": { "$ref": "#/$defs/position" },
                "goal": { "$ref": "#/$defs/position" },
                "center": { "$ref": "#/$defs/position" },
                "origin": { "$ref": "#/$defs/position" },
                "radius": { "type": "integer", "minimum": 0, "maximum": 4 },
                "candidate_limit": { "type": "integer", "minimum": 1, "maximum": 20 },
                "hypothetical_blocked_positions": {
                    "type": "array",
                    "items": { "$ref": "#/$defs/position" },
                    "maxItems": 32
                },
                "runtime_state": {
                    "type": "object",
                    "properties": {
                        "switches": { "type": "object", "patternProperties": { "^[1-9][0-9]*$": { "type": "boolean" } }, "additionalProperties": false },
                        "variables": { "type": "object", "patternProperties": { "^[1-9][0-9]*$": { "type": "integer" } }, "additionalProperties": false },
                        "items": { "type": "object", "patternProperties": { "^[1-9][0-9]*$": { "type": "boolean" } }, "additionalProperties": false },
                        "actors": { "type": "object", "patternProperties": { "^[1-9][0-9]*$": { "type": "boolean" } }, "additionalProperties": false }
                    },
                    "additionalProperties": false
                },
                "max_nodes": { "type": "integer", "minimum": 1, "maximum": 10000 }
            },
            "$defs": {
                "position": {
                    "type": "object",
                    "properties": {
                        "x": { "type": "integer", "minimum": 0, "maximum": 4294967295_u64 },
                        "y": { "type": "integer", "minimum": 0, "maximum": 4294967295_u64 }
                    },
                    "required": ["x", "y"],
                    "additionalProperties": false
                }
            },
            "allOf": [
                {
                    "if": { "properties": { "mode": { "const": "move" } }, "required": ["mode"] },
                    "then": {
                        "required": ["from", "to"],
                        "not": { "anyOf": [
                            { "required": ["start"] }, { "required": ["goal"] }, { "required": ["max_nodes"] },
                            { "required": ["center"] }, { "required": ["origin"] }, { "required": ["radius"] },
                            { "required": ["candidate_limit"] }, { "required": ["hypothetical_blocked_positions"] }
                        ] }
                    }
                },
                {
                    "if": { "properties": { "mode": { "const": "route" } }, "required": ["mode"] },
                    "then": {
                        "required": ["start", "goal"],
                        "not": { "anyOf": [
                            { "required": ["from"] }, { "required": ["to"] }, { "required": ["center"] },
                            { "required": ["origin"] }, { "required": ["radius"] }, { "required": ["candidate_limit"] }, { "required": ["direction"] }
                        ] }
                    }
                },
                {
                    "if": { "properties": { "mode": { "const": "candidates" } }, "required": ["mode"] },
                    "then": {
                        "required": ["center"],
                        "not": { "anyOf": [
                            { "required": ["from"] }, { "required": ["to"] }, { "required": ["start"] },
                            { "required": ["goal"] }, { "required": ["hypothetical_blocked_positions"] }, { "required": ["direction"] }
                        ] }
                    }
                }
            ],
            "required": ["map_id", "mode"],
            "additionalProperties": false
        })
        .as_object()
        .expect("map passability arguments are an object schema")
        .clone(),
    )
}

pub(crate) fn npc_candidate_plan_schema() -> Arc<JsonObject> {
    let runtime_map = json!({
        "type": "object",
        "patternProperties": {
        "^[1-9][0-9]*$": { "type": "integer", "minimum": -2147483648, "maximum": 2147483647 }
        },
        "maxProperties": 256,
        "additionalProperties": false
    });
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "project_id": { "type": "string", "minLength": 1, "maxLength": 128 },
                "project_revision": { "type": "string", "minLength": 1, "maxLength": 128 },
                "map_id": { "type": "integer", "minimum": 0, "maximum": 4294967295_u64 },
                "event_id": { "type": "integer", "minimum": 1, "maximum": 4294967295_u64 },
                "name": { "type": "string", "maxLength": 128 },
                "position": { "$ref": "#/$defs/position" },
                "layer": { "type": "string", "enum": ["below", "same", "above"] },
                "origin": { "$ref": "#/$defs/position" },
                "runtime_state": {
                    "type": "object",
                    "properties": {
                        "switches": { "type": "object", "patternProperties": { "^[1-9][0-9]*$": { "type": "boolean" } }, "maxProperties": 256, "additionalProperties": false },
                        "variables": runtime_map.clone(),
                        "items": { "type": "object", "patternProperties": { "^[1-9][0-9]*$": { "type": "boolean" } }, "maxProperties": 256, "additionalProperties": false },
                        "actors": { "type": "object", "patternProperties": { "^[1-9][0-9]*$": { "type": "boolean" } }, "maxProperties": 256, "additionalProperties": false }
                    },
                    "additionalProperties": false
                },
                    "graphic": {
                    "type": "object",
                    "properties": {
                        "filename": { "type": "string", "minLength": 1, "maxLength": 255, "pattern": "^[^/\\\\]+$" },
                        "index": { "type": "integer", "minimum": 0, "maximum": 7 }
                    },
                    "required": ["filename", "index"],
                    "additionalProperties": false
                },
                "movement": { "type": "string", "enum": ["stationary", "custom_route"] },
                "movement_route": {
                    "type": "object",
                    "properties": {
                        "commands": { "type": "array", "minItems": 1, "maxItems": 64, "items": { "type": "string", "enum": ["move_up", "move_right", "move_down", "move_left", "face_up", "face_right", "face_down", "face_left"] } },
                        "speed": { "type": "integer", "minimum": 1, "maximum": 6 },
                        "frequency": { "type": "integer", "minimum": 1, "maximum": 8 },
                        "repeat": { "type": "boolean" },
                        "skippable": { "type": "boolean" }
                    },
                    "required": ["commands", "speed", "frequency", "repeat", "skippable"],
                    "additionalProperties": false
                }
            },
            "$defs": {
                "position": {
                    "type": "object",
                    "properties": {
                        "x": { "type": "integer", "minimum": 0, "maximum": 4294967295_u64 },
                        "y": { "type": "integer", "minimum": 0, "maximum": 4294967295_u64 }
                    },
                    "required": ["x", "y"],
                    "additionalProperties": false
                }
            },
            "required": ["project_id", "project_revision", "map_id", "event_id", "name", "position", "layer", "origin"],
            "allOf": [
                { "if": { "properties": { "movement": { "const": "custom_route" } }, "required": ["movement"] }, "then": { "required": ["movement_route"] } },
                { "if": { "properties": { "movement": { "const": "stationary" } }, "required": ["movement"] }, "then": { "not": { "required": ["movement_route"] } } },
                { "if": { "required": ["movement_route"] }, "then": { "properties": { "movement": { "const": "custom_route" } }, "required": ["movement"] } }
            ],
            "additionalProperties": false
        })
        .as_object()
        .expect("NPC candidate plan arguments are an object schema")
        .clone(),
    )
}

pub(crate) fn id_schema() -> Arc<JsonObject> {
    object_schema(&[("id", "integer", "ID do registro.")], &["id"])
}

pub(crate) fn database_category_schema() -> Value {
    json!({
        "type": "string",
        "enum": ["classes", "skills", "equipment", "items", "enemies", "troops", "states", "animations", "battler_animations"],
        "description": "Categoria tipada do LDB. equipment seleciona Items de tipo arma, escudo, armadura, elmo ou acessório. battler_animations são as poses de batalha de RM2K3, separadas das animações comuns."
    })
}

pub(crate) fn database_catalog_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "category": database_category_schema(),
                "offset": { "type": "integer", "minimum": 0, "default": 0 },
                "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 50 }
            },
            "required": ["category"],
            "additionalProperties": false
        })
        .as_object()
        .expect("database catalog schema is an object")
        .clone(),
    )
}

pub(crate) fn database_record_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "category": database_category_schema(),
                "id": { "type": "integer", "minimum": 0, "maximum": 4294967295_u64 }
            },
            "required": ["category", "id"],
            "additionalProperties": false
        })
        .as_object()
        .expect("database record schema is an object")
        .clone(),
    )
}

pub(crate) fn object_schema(
    properties: &[(&str, &str, &str)],
    required: &[&str],
) -> Arc<JsonObject> {
    let properties = properties
        .iter()
        .map(|(name, kind, description)| {
            (
                (*name).to_string(),
                json!({ "type": kind, "description": description }),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    Arc::new(
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
        .as_object()
        .expect("tool schemas are objects")
        .clone(),
    )
}

pub(crate) fn plan_npc_candidate(project: &ProjectSession, arguments: Value) -> CallToolResult {
    let encoded_len = serde_json::to_vec(&arguments).map_or(usize::MAX, |bytes| bytes.len());
    if encoded_len > MAX_NPC_CANDIDATE_REQUEST_BYTES {
        return error_result(
            "npc_candidate_request_too_large",
            "A solicitação do candidato NPC excede o limite de 16 KiB.",
        );
    }
    let request =
        match parse::<sgd_maker_project_core::npc_authoring::NpcCandidateRequest>(arguments) {
            Ok(request) => request,
            Err(message) => return error_result("invalid_arguments", &message),
        };
    match project.plan_npc_candidate(request) {
        Ok(plan) => {
            let project_id = plan.project_id.clone();
            let project_revision = plan.project_revision.clone();
            match serde_json::to_value(plan) {
                Ok(data) => success_result(json!({
                    "contract_version": "1.0",
                    "project_id": project_id,
                    "project_revision": project_revision,
                    "revision_scope": "lcf_ini_runtime_inputs",
                    "snapshot_consistent": true,
                    "data": data
                })),
                Err(_) => error_result(
                    "internal_error",
                    "A proposta NPC em memória não pôde ser serializada.",
                ),
            }
        }
        Err(error) => core_error_result(error),
    }
}
