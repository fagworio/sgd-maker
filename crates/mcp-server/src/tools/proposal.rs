use crate::handlers::database::{
    validate_attribute_creation_candidate, validate_class_creation_candidate,
    validate_enemy_creation_candidate, validate_item_creation_candidate,
    validate_skill_creation_candidate, validate_state_creation_candidate,
    validate_troop_creation_candidate,
};
use crate::*;
use crate::{
    MAX_CONTEXT_DIAGNOSTICS, MAX_PROPOSAL_BYTES, MAX_SCHEMA_DIAGNOSTICS, core_error_result,
    error_result, success_result,
};
use rmcp::model::{CallToolResult, JsonObject};
use serde_json::{Value, json};
use sgd_maker_project_core::lcf_lossless::ActorParameterCurves;
use sgd_maker_project_core::{ProjectSession, ProposalContextIndex};
use std::sync::{Arc, OnceLock};

pub(crate) fn proposal_args_schema() -> Arc<JsonObject> {
    let properties =
        serde_json::Map::from_iter([("proposal".to_string(), proposal_contract_schema().clone())]);
    Arc::new(
        json!({
            "type": "object",
            "properties": properties,
            "required": ["proposal"],
            "additionalProperties": false
        })
        .as_object()
        .expect("proposal tool schema is an object")
        .clone(),
    )
}

pub(crate) fn proposal_contract_schema() -> &'static Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../plugins/sgd-maker-ai-studio/schemas/proposal-v1.schema.json"
        ))
        .expect("the canonical proposal schema must be valid JSON")
    })
}

pub(crate) fn proposal_validator() -> &'static jsonschema::Validator {
    static VALIDATOR: OnceLock<jsonschema::Validator> = OnceLock::new();
    VALIDATOR.get_or_init(|| {
        jsonschema::draft202012::new(proposal_contract_schema())
            .expect("the canonical proposal schema must be valid Draft 2020-12")
    })
}

pub(crate) fn validate_proposal(project: &ProjectSession, proposal: Value) -> CallToolResult {
    let encoded = match serde_json::to_vec(&proposal) {
        Ok(encoded) => encoded,
        Err(_) => return error_result("invalid_proposal", "O draft não é JSON válido."),
    };
    if encoded.len() > MAX_PROPOSAL_BYTES {
        return error_result(
            "proposal_too_large",
            "O draft excede o limite de 64 KiB para validação.",
        );
    }

    let context_index = match project.proposal_context_index() {
        Ok(index) => index,
        Err(error) => return core_error_result(error),
    };

    let mut schema_errors = proposal_validator()
        .iter_errors(&proposal)
        .take(MAX_SCHEMA_DIAGNOSTICS + 1)
        .map(|error| {
            json!({
                "instance_path": error.instance_path().as_str().chars().take(500).collect::<String>(),
                "schema_path": error.schema_path().as_str().chars().take(500).collect::<String>(),
                "message": error.to_string().chars().take(500).collect::<String>(),
            })
        })
        .collect::<Vec<_>>();
    let schema_errors_truncated = schema_errors.len() > MAX_SCHEMA_DIAGNOSTICS;
    schema_errors.truncate(MAX_SCHEMA_DIAGNOSTICS);

    let mut context_errors = project_diagnostic_errors(&context_index);
    if proposal.get("project_id").and_then(Value::as_str) != Some(project.project_id()) {
        context_errors.push(json!({
            "code": "project_identity_mismatch",
            "message": "O draft não identifica o projeto autorizado nesta sessão.",
        }));
    }
    if proposal.get("project_revision").and_then(Value::as_str) != Some(project.project_revision())
    {
        context_errors.push(json!({
            "code": "project_revision_mismatch",
            "message": "O draft não corresponde à revisão atual do projeto; atualize o contexto e gere uma nova proposta.",
        }));
    }
    context_errors.extend(validate_proposal_project_context(&context_index, &proposal));
    context_errors.extend(validate_evidence_references(
        &context_index,
        project.project_id(),
        &proposal,
    ));

    if let Err(error) = project.project_inspect() {
        return core_error_result(error);
    }

    let passability_diagnostic = proposal_passability_diagnostic(project, &proposal);

    let evidence_reference_status = evidence_reference_status(
        &proposal,
        &schema_errors,
        schema_errors_truncated,
        &context_errors,
    );
    let valid = schema_errors.is_empty() && context_errors.is_empty();
    let context_errors_truncated = context_errors.len() > MAX_CONTEXT_DIAGNOSTICS;
    context_errors.truncate(MAX_CONTEXT_DIAGNOSTICS);
    let project_diagnostics_truncated = context_index.diagnostics.len() > MAX_SCHEMA_DIAGNOSTICS;
    let project_diagnostics = context_index
        .diagnostics
        .iter()
        .take(MAX_SCHEMA_DIAGNOSTICS)
        .cloned()
        .collect::<Vec<_>>();
    success_result(json!({
        "contract_version": "1.0",
        "project_id": project.project_id(),
        "project_revision": project.project_revision(),
        "snapshot_consistent": true,
        "data": {
            "valid": valid,
            "passability_diagnostic": passability_diagnostic,
            "schema_errors": schema_errors,
            "schema_errors_truncated": schema_errors_truncated,
            "context_errors": context_errors,
            "context_errors_truncated": context_errors_truncated,
            "project_diagnostics": {
                "status": context_index.status,
                "items": project_diagnostics,
                "truncated": project_diagnostics_truncated,
            },
            "evidence_verification": {
                "record_references": evidence_reference_status,
                "observations": "not_verified",
            },
            "write_applied": false,
            "human_review_required": true,
        }
    }))
}

pub(crate) fn proposal_passability_diagnostic(project: &ProjectSession, proposal: &Value) -> Value {
    if proposal.get("kind").and_then(Value::as_str) != Some("npc") {
        return Value::Null;
    }
    if proposal.get("project_id").and_then(Value::as_str) != Some(project.project_id())
        || proposal.get("project_revision").and_then(Value::as_str)
            != Some(project.project_revision())
    {
        return json!({
            "status": "NOT_EVALUATED",
            "scope": "advisory",
            "affects_structural_validity": false,
            "reason": "proposal_identity_or_revision_mismatch",
        });
    }
    let Some(payload) = proposal.get("proposal") else {
        return Value::Null;
    };
    let map_id = payload
        .get("map_id")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok());
    let x = payload
        .get("x")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok());
    let y = payload
        .get("y")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok());
    let (Some(map_id), Some(x), Some(y)) = (map_id, x, y) else {
        return json!({
            "status": "NOT_EVALUATED",
            "scope": "advisory",
            "affects_structural_validity": false,
            "reason": "npc_position_missing_or_invalid",
        });
    };

    let query = MapPassabilityQuery {
        map_id,
        mode: QueryMode::Candidates,
        direction: None,
        from: None,
        to: None,
        start: None,
        goal: None,
        center: Some(Position { x, y }),
        origin: None,
        radius: Some(0),
        candidate_limit: Some(1),
        hypothetical_blocked_positions: Vec::new(),
        runtime_state: RuntimeState::default(),
        max_nodes: Some(2_500),
    };
    match project.map_passability(&query) {
        Ok(envelope) => {
            let analysis = envelope.get("data").cloned().unwrap_or(Value::Null);
            json!({
                "scope": "advisory",
                "affects_structural_validity": false,
                "project_id": envelope.get("project_id"),
                "project_revision": envelope.get("project_revision"),
                "map_id": map_id,
                "position": {"x": x, "y": y},
                "status": analysis.get("status").and_then(Value::as_str).unwrap_or("UNKNOWN"),
                "analysis": analysis,
            })
        }
        Err(error) => json!({
            "scope": "advisory",
            "affects_structural_validity": false,
            "project_id": project.project_id(),
            "project_revision": project.project_revision(),
            "map_id": map_id,
            "position": {"x": x, "y": y},
            "status": if error.code == "coordinate_out_of_bounds" { "BLOCKED" } else { "UNKNOWN" },
            "reason": { "code": error.code, "message": error.message },
        }),
    }
}

pub(crate) fn project_diagnostic_errors(context: &ProposalContextIndex) -> Vec<Value> {
    let errors = context
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.get("severity").and_then(Value::as_str) == Some("error"))
        .count();
    if !matches!(context.status.as_str(), "ok" | "partial") || errors > 0 {
        vec![json!({
            "code": "project_diagnostics_unresolved",
            "message": "A inspeção semântica do projeto contém erros; corrija ou revise esses diagnósticos antes de considerar a proposta contextualizada.",
        })]
    } else {
        Vec::new()
    }
}

pub(crate) fn validate_proposal_project_context(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    let Some(kind) = proposal.get("kind").and_then(Value::as_str) else {
        return Vec::new();
    };
    if kind == "character" {
        let mut errors = validate_actor_references(context, proposal, kind);
        errors.extend(validate_actor_creation_candidate(context, proposal));
        errors.extend(validate_character_database_references(context, proposal));
        errors.extend(validate_character_resource_references(context, proposal));
        return errors;
    }
    if kind == "skill" {
        let mut errors = validate_skill_creation_candidate(context, proposal);
        errors.extend(validate_character_database_references(context, proposal));
        return errors;
    }
    if kind == "item" {
        return validate_item_creation_candidate(context, proposal);
    }
    if kind == "state" {
        return validate_state_creation_candidate(context, proposal);
    }
    if kind == "attribute" {
        return validate_attribute_creation_candidate(context, proposal);
    }
    if kind == "class" {
        return validate_class_creation_candidate(context, proposal);
    }
    if kind == "enemy" {
        return validate_enemy_creation_candidate(context, proposal);
    }
    if kind == "troop" {
        return validate_troop_creation_candidate(context, proposal);
    }
    if !matches!(kind, "npc" | "event") {
        return Vec::new();
    }
    let Some(raw_map_id) = proposal.pointer("/proposal/map_id").and_then(Value::as_u64) else {
        return Vec::new();
    };
    let Ok(map_id) = u32::try_from(raw_map_id) else {
        return vec![json!({
            "code": "map_id_out_of_range",
            "message": "O ID do mapa excede o intervalo u32 aceito pelo RPG Maker 2003.",
        })];
    };
    let Some(map) = context.maps.get(&map_id) else {
        return vec![json!({
            "code": "map_not_found",
            "message": format!("O mapa {map_id} não existe na sessão autorizada."),
        })];
    };
    if map.node_type != "map" {
        return vec![json!({
            "code": "map_not_playable",
            "message": format!("O ID {map_id} não corresponde a um mapa jogável."),
        })];
    }
    let mut errors = validate_actor_references(context, proposal, kind);
    if kind == "event" {
        errors.extend(validate_numeric_references(
            context,
            proposal,
            "switch_references",
            "switches",
        ));
        errors.extend(validate_numeric_references(
            context,
            proposal,
            "variable_references",
            "variables",
        ));
    }
    if kind == "npc" {
        errors.extend(map_position_context_errors(proposal, map, &context.events));
        errors.extend(validate_npc_page_references(context, proposal));
    }
    errors
}

pub(crate) fn validate_actor_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    if proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create") {
        return Vec::new();
    }
    let Some(actor_id) = proposal
        .pointer("/proposal/creation/new_actor_id")
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok())
    else {
        return Vec::new();
    };
    let next_actor_id = context
        .actor_ids
        .iter()
        .next_back()
        .copied()
        .unwrap_or(0)
        .checked_add(1);
    let mut errors = Vec::new();
    if context.actor_ids.contains(&actor_id) {
        errors.push(json!({
            "code": "actor_id_unavailable",
            "field": "creation.new_actor_id",
            "id": actor_id,
            "message": "O ID proposto já está ocupado no snapshot autorizado.",
        }));
    } else if next_actor_id != Some(actor_id) {
        errors.push(json!({
            "code": "actor_id_not_next",
            "field": "creation.new_actor_id",
            "id": actor_id,
            "next_actor_id": next_actor_id,
            "message": "A criação experimental exige o próximo ID sequencial disponível no snapshot.",
        }));
    }
    let payload = proposal.get("proposal");
    let unsupported_attributes = payload
        .and_then(|value| value.get("attributes"))
        .and_then(Value::as_object)
        .is_some_and(|attributes| !attributes.is_empty());
    let creation = proposal
        .pointer("/proposal/creation")
        .and_then(Value::as_object);
    let class_id = creation
        .and_then(|value| value.get("class_id"))
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id > 0);
    let level_values = creation.map(|value| {
        (
            value.get("initial_level"),
            value.get("final_level"),
            value.contains_key("initial_level"),
            value.contains_key("final_level"),
        )
    });
    let level_bounds_match = match level_values {
        Some((None, None, false, false)) => true,
        Some((Some(initial), Some(final_level), true, true)) => {
            let initial = initial.as_u64();
            let final_level = final_level.as_u64();
            initial.is_some_and(|value| (1..=99).contains(&value))
                && final_level.is_some_and(|value| (1..=99).contains(&value))
                && initial <= final_level
        }
        _ => false,
    };
    let parameter_curves = creation.and_then(|value| value.get("parameter_curves"));
    let parameter_curves_valid = parameter_curves.is_none_or(|curves| {
        let Some(curves) = curves.as_object() else {
            return false;
        };
        let names = ["max_hp", "max_sp", "attack", "defense", "spirit", "agility"];
        curves.len() == names.len()
            && names.iter().all(|name| {
                curves
                    .get(*name)
                    .and_then(Value::as_array)
                    .is_some_and(|values| {
                        values.len() == 99
                            && values.iter().all(|value| {
                                value.as_u64().is_some_and(|value| {
                                    (ActorParameterCurves::MIN_VALUE as u64
                                        ..=ActorParameterCurves::MAX_VALUE as u64)
                                        .contains(&value)
                                })
                            })
                    })
            })
    });
    let equipment_fields = [
        ("weapon_id", 1_u32),
        ("shield_id", 2),
        ("armor_id", 3),
        ("helmet_id", 4),
        ("accessory_id", 5),
    ];
    let initial_equipment = creation.and_then(|value| value.get("initial_equipment"));
    let equipment_permissions_allow = |item_id: u32| {
        let Some(permissions) = context.equipment_permissions.get(&item_id) else {
            return false;
        };
        let allowed = |bits: &[bool], candidate_id: Option<u32>| {
            candidate_id
                .and_then(|id| id.checked_sub(1))
                .and_then(|index| bits.get(index as usize))
                == Some(&true)
        };
        let actor_allowed = permissions
            .actors
            .as_deref()
            .filter(|bits| !bits.is_empty())
            .is_none_or(|actor_permissions| allowed(actor_permissions, Some(actor_id)));
        let class_allowed = permissions
            .classes
            .as_deref()
            .filter(|bits| !bits.is_empty())
            .is_none_or(|class_permissions| allowed(class_permissions, class_id));
        actor_allowed && class_allowed
    };
    let initial_equipment_valid = initial_equipment.is_none_or(|equipment| {
        let Some(equipment) = equipment.as_object() else {
            return false;
        };
        !equipment.is_empty()
            && equipment.len() <= equipment_fields.len()
            && !(equipment
                .get("weapon_id")
                .and_then(Value::as_u64)
                .and_then(|id| u32::try_from(id).ok())
                .is_some_and(|weapon_id| {
                    equipment.contains_key("shield_id")
                        && context
                            .equipment_permissions
                            .get(&weapon_id)
                            .and_then(|permissions| permissions.two_handed)
                            == Some(true)
                }))
            && equipment.iter().all(|(slot, value)| {
                let Some((_, expected_type)) =
                    equipment_fields.iter().find(|(name, _)| name == slot)
                else {
                    return false;
                };
                value
                    .as_u64()
                    .filter(|id| (1..=i16::MAX as u64).contains(id))
                    .and_then(|id| u32::try_from(id).ok())
                    .is_some_and(|id| {
                        context.equipment_types.get(&id) == Some(expected_type)
                            && equipment_permissions_allow(id)
                    })
            })
    });
    let skill_learnings = creation.and_then(|value| value.get("skill_learnings"));
    let skill_learnings_valid = skill_learnings.is_none_or(|value| {
        let Some(learnings) = value.as_array() else {
            return false;
        };
        !learnings.is_empty()
            && learnings.len() <= 256
            && learnings.iter().all(|learning| {
                learning
                    .get("level")
                    .and_then(Value::as_u64)
                    .is_some_and(|level| (1..=99).contains(&level))
                    && learning
                        .get("skill_id")
                        .and_then(Value::as_u64)
                        .is_some_and(|id| (1..=i32::MAX as u64).contains(&id))
            })
            && learnings.windows(2).all(|pair| {
                let key = |learning: &Value| {
                    Some((
                        learning.get("level")?.as_u64()?,
                        learning.get("skill_id")?.as_u64()?,
                    ))
                };
                key(&pair[0]) < key(&pair[1])
            })
    });
    let battler_animation_id = creation.and_then(|value| value.get("battler_animation_id"));
    let battler_animation_valid = battler_animation_id.is_none_or(|value| {
        value
            .as_u64()
            .is_some_and(|id| (1..=i32::MAX as u64).contains(&id))
    });
    let database_references = payload.and_then(|value| value.get("database_references"));
    let mut expected_database_references = class_id
        .map(|id| ("classes".to_owned(), id))
        .into_iter()
        .collect::<Vec<_>>();
    if let Some(equipment) = initial_equipment.and_then(Value::as_object) {
        expected_database_references.extend(equipment.values().filter_map(|value| {
            value
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .map(|id| ("equipment".to_owned(), id))
        }));
    }
    if let Some(learnings) = skill_learnings.and_then(Value::as_array) {
        expected_database_references.extend(
            learnings
                .iter()
                .filter_map(|learning| learning.get("skill_id")?.as_u64())
                .filter_map(|id| u32::try_from(id).ok())
                .map(|id| ("skills".to_owned(), id)),
        );
    }
    if let Some(animation_id) = battler_animation_id
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok())
    {
        expected_database_references.push(("battler_animations".to_owned(), animation_id));
    }
    expected_database_references.sort();
    expected_database_references.dedup();
    let mut observed_database_references =
        database_references
            .and_then(Value::as_array)
            .map(|references| {
                references
                    .iter()
                    .filter_map(|reference| {
                        Some((
                            reference.get("category")?.as_str()?.to_owned(),
                            u32::try_from(reference.get("id")?.as_u64()?).ok()?,
                        ))
                    })
                    .collect::<Vec<_>>()
            });
    if let Some(references) = &mut observed_database_references {
        references.sort();
    }
    let database_reference_matches = if expected_database_references.is_empty() {
        observed_database_references
            .as_ref()
            .is_none_or(Vec::is_empty)
    } else {
        observed_database_references.as_ref() == Some(&expected_database_references)
            && database_references
                .and_then(Value::as_array)
                .is_some_and(|references| references.len() == expected_database_references.len())
    };
    if unsupported_attributes {
        errors.push(json!({
            "code": "actor_creation_fields_unsupported",
            "message": "A criação não aceita atributos conceituais nem campos não tipados; habilidades aprendidas e equipamento devem usar seus campos de criação dedicados.",
        }));
    }
    if !database_reference_matches {
        errors.push(json!({
            "code": "actor_creation_database_reference_mismatch",
            "field": "database_references",
            "message": "database_references precisa corresponder exatamente à classe, equipamentos, habilidades e battler animation selecionados na criação.",
        }));
    }
    if !level_bounds_match {
        errors.push(json!({
            "code": "actor_creation_level_bounds_invalid",
            "field": "creation.initial_level/final_level",
            "message": "Optional actor level bounds must both be present, use integer values from 1 to 99, and initial_level must not exceed final_level.",
        }));
    }
    if !parameter_curves_valid {
        errors.push(json!({
            "code": "actor_creation_parameter_curves_invalid",
            "field": "creation.parameter_curves",
            "message": "Each optional actor parameter curve must contain exactly 99 non-negative values representable as signed 16-bit LCF values.",
        }));
    }
    if !initial_equipment_valid {
        errors.push(json!({
            "code": "actor_creation_initial_equipment_invalid",
            "field": "creation.initial_equipment",
            "message": "Cada slot exige equipment existente, tipo nativo correto e permissão explícita para o novo ator e sua classe quando o registro restringe esses conjuntos.",
        }));
    }
    if !skill_learnings_valid {
        errors.push(json!({
            "code": "actor_creation_skill_learnings_invalid",
            "field": "creation.skill_learnings",
            "message": "Habilidades aprendidas exigem 1–256 pares únicos em ordem crescente de nível e ID, com nível 1–99 e IDs int32 positivos existentes no banco.",
        }));
    }
    if !battler_animation_valid {
        errors.push(json!({
            "code": "actor_creation_battler_animation_invalid",
            "field": "creation.battler_animation_id",
            "message": "battler_animation_id must be a positive int32 ID from the current battler_animations catalog and have an exact database_references entry.",
        }));
    }
    let mut expected_resources = ["character_graphic", "face_graphic"]
        .into_iter()
        .filter_map(|field| {
            creation
                .and_then(|creation| creation.get(field))
                .and_then(|graphic| graphic.get("name"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect::<Vec<_>>();
    expected_resources.sort();
    expected_resources.dedup();
    let proposed_resources = match payload.and_then(|value| value.get("resource_references")) {
        None => Vec::new(),
        Some(value) => match value.as_array().and_then(|references| {
            references
                .iter()
                .map(Value::as_str)
                .collect::<Option<Vec<_>>>()
        }) {
            Some(references) => references.into_iter().map(str::to_owned).collect(),
            None => {
                errors.push(json!({
                    "code": "actor_creation_resource_mismatch",
                    "field": "resource_references",
                    "message": "resource_references precisa ser uma lista de nomes de recursos textuais.",
                }));
                Vec::new()
            }
        },
    };
    let mut proposed_resources = proposed_resources;
    proposed_resources.sort();
    if proposed_resources != expected_resources {
        errors.push(json!({
            "code": "actor_creation_resource_mismatch",
            "field": "resource_references",
            "message": "Liste em resource_references exatamente os Charset e FaceSet selecionados na criação; não inclua recursos sem uso.",
        }));
    }
    errors
}

pub(crate) fn validate_npc_page_references(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    let Some(pages) = proposal
        .pointer("/proposal/pages")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut switch_ids = Vec::new();
    let mut variable_ids = Vec::new();
    for page in pages {
        if let Some(id) = page
            .pointer("/condition/switch_id")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
        {
            switch_ids.push(id);
        }
        if let Some(id) = page
            .pointer("/condition/variable_id")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
        {
            variable_ids.push(id);
        }
        if let Some(commands) = page.get("commands").and_then(Value::as_array) {
            for command in commands {
                if command.get("kind").and_then(Value::as_str) == Some("activate_switch")
                    && let Some(id) = command
                        .get("switch_id")
                        .and_then(Value::as_u64)
                        .and_then(|value| u32::try_from(value).ok())
                {
                    switch_ids.push(id);
                }
                if command.get("kind").and_then(Value::as_str) == Some("modify_variable")
                    && let Some(id) = command
                        .get("variable_id")
                        .and_then(Value::as_u64)
                        .and_then(|value| u32::try_from(value).ok())
                {
                    variable_ids.push(id);
                }
            }
        }
    }
    switch_ids.sort_unstable();
    switch_ids.dedup();
    let mut errors = switch_ids
        .into_iter()
        .filter(|id| !context.switch_ids.contains(id))
        .map(|id| json!({
            "code": "record_reference_not_found",
            "field": "pages",
            "id": id,
            "message": format!("A referência à switch {id} das páginas do NPC não existe no projeto autorizado."),
        }))
        .collect::<Vec<_>>();
    variable_ids.sort_unstable();
    variable_ids.dedup();
    errors.extend(
        variable_ids
            .into_iter()
            .filter(|id| !context.variable_ids.contains(id))
            .map(|id| json!({
                "code": "record_reference_not_found",
                "field": "pages",
                "id": id,
                "message": format!("A referência à variável {id} das páginas do NPC não existe no projeto autorizado."),
            })),
    );
    errors
}

pub(crate) fn validate_actor_references(
    context: &ProposalContextIndex,
    proposal: &Value,
    kind: &str,
) -> Vec<Value> {
    let mut diagnostics = Vec::new();
    if kind == "character"
        && let Some(id) = proposal
            .pointer("/proposal/target_actor_id")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
        && !context.actor_ids.contains(&id)
    {
        diagnostics.push(json!({
            "code": "actor_not_found",
            "field": "target_actor_id",
            "message": "O ator alvo não existe no projeto autorizado.",
        }));
    }
    let field = match kind {
        "npc" => "actor_id",
        "character" => "base_actor_id",
        _ => return diagnostics,
    };
    let Some(value) = proposal.pointer(&format!("/proposal/{field}")) else {
        return diagnostics;
    };
    if value.is_null() {
        return diagnostics;
    }
    let Some(id) = value.as_u64().and_then(|value| u32::try_from(value).ok()) else {
        return diagnostics;
    };
    if context.actor_ids.contains(&id) {
        diagnostics
    } else {
        diagnostics.push(json!({
            "code": "actor_not_found",
            "message": format!("O ator referenciado pelo campo {field} não existe no projeto autorizado."),
        }));
        diagnostics
    }
}

pub(crate) fn validate_character_database_references(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    let Some(references) = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    references
        .iter()
        .filter_map(|reference| {
            let category = reference.get("category")?.as_str()?;
            let id = reference.get("id")?.as_u64().and_then(|value| u32::try_from(value).ok())?;
            let exists = context
                .database_record_ids
                .get(category)
                .is_some_and(|ids| ids.contains(&id));
            (!exists).then(|| {
                json!({
                    "code": "database_record_not_found",
                    "field": "database_references",
                    "category": category,
                    "id": id,
                    "message": format!("A referência {category}:{id} não existe no banco de dados do projeto autorizado."),
                })
            })
        })
        .collect()
}

pub(crate) fn validate_character_resource_references(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    let Some(references) = proposal
        .pointer("/proposal/resource_references")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    references
        .iter()
        .filter_map(Value::as_str)
        .filter(|reference| !context.asset_values.contains(*reference))
        .map(|reference| {
            json!({
                "code": "asset_reference_not_found",
                "field": "resource_references",
                "record_id": reference,
                "message": format!("A referência de recurso {reference} não existe no snapshot do projeto autorizado."),
            })
        })
        .collect()
}

pub(crate) fn validate_numeric_references(
    context: &ProposalContextIndex,
    proposal: &Value,
    field: &str,
    collection: &str,
) -> Vec<Value> {
    let values = proposal
        .pointer(&format!("/proposal/{field}"))
        .and_then(Value::as_array);
    let Some(values) = values else {
        return Vec::new();
    };
    let records = match collection {
        "switches" => &context.switch_ids,
        "variables" => &context.variable_ids,
        _ => return Vec::new(),
    };
    let mut errors = Vec::new();
    for value in values {
        let Some(id) = value.as_u64().and_then(|value| u32::try_from(value).ok()) else {
            continue;
        };
        if !records.contains(&id) {
            errors.push(json!({
                "code": "record_reference_not_found",
                "field": field,
                "id": id,
                "message": format!("A referência de {collection} com ID {id} não existe no projeto autorizado."),
            }));
        }
    }
    errors
}

pub(crate) fn validate_evidence_references(
    context: &ProposalContextIndex,
    project_id: &str,
    proposal: &Value,
) -> Vec<Value> {
    let Some(evidence) = proposal.get("evidence").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    for (index, item) in evidence.iter().enumerate() {
        let (Some(tool), Some(record_id)) = (
            item.get("tool").and_then(Value::as_str),
            item.get("record_id").and_then(Value::as_str),
        ) else {
            continue;
        };
        let exists = match tool {
            "project_inspect" | "project_refresh" | "project_validate" => record_id == project_id,
            "map_list" => record_id
                .parse::<u32>()
                .ok()
                .is_some_and(|id| context.maps.contains_key(&id)),
            "map_read" => record_id
                .parse::<u32>()
                .ok()
                .and_then(|id| context.maps.get(&id))
                .is_some_and(|map| map.node_type == "map"),
            "event_read" => record_id
                .split_once(':')
                .and_then(|(map, event)| {
                    Some((map.parse::<u32>().ok()?, event.parse::<u32>().ok()?))
                })
                .is_some_and(|(map_id, event_id)| {
                    context
                        .events
                        .iter()
                        .any(|event| event.map_id == map_id && event.id == event_id)
                }),
            "actor_list" | "actor_read" => record_id
                .parse::<u32>()
                .ok()
                .is_some_and(|id| context.actor_ids.contains(&id)),
            "database_catalog_list" | "database_record_read" => {
                database_record_evidence_exists(context, record_id)
            }
            "switch_list" | "switch_usage" => record_id
                .parse::<u32>()
                .ok()
                .is_some_and(|id| context.switch_ids.contains(&id)),
            "variable_list" | "variable_usage" => record_id
                .parse::<u32>()
                .ok()
                .is_some_and(|id| context.variable_ids.contains(&id)),
            "asset_list" => context.asset_values.contains(record_id),
            "lcf_audit" => context.lcf_files.contains(record_id),
            _ => false,
        };
        if !exists {
            errors.push(json!({
                "code": "evidence_record_not_found",
                "index": index,
                "tool": tool,
                "message": "A referência da evidência não corresponde a um registro retornado pelo projeto autorizado.",
            }));
        }
    }
    errors
}

pub(crate) fn database_record_evidence_exists(
    context: &ProposalContextIndex,
    record_id: &str,
) -> bool {
    let Some((category, id)) = record_id.split_once(':') else {
        return false;
    };
    let Some(id) = id.parse::<u32>().ok() else {
        return false;
    };
    context
        .database_record_ids
        .get(category)
        .is_some_and(|ids| ids.contains(&id))
}

pub(crate) fn evidence_reference_status(
    proposal: &Value,
    schema_errors: &[Value],
    schema_errors_truncated: bool,
    context_errors: &[Value],
) -> &'static str {
    if context_errors
        .iter()
        .any(|error| error.get("code").and_then(Value::as_str) == Some("evidence_record_not_found"))
    {
        return "some_unresolved";
    }

    let Some(evidence) = proposal.get("evidence").and_then(Value::as_array) else {
        return "not_verified";
    };
    let evidence_schema_errors = schema_errors.iter().any(|error| {
        error
            .get("instance_path")
            .and_then(Value::as_str)
            .is_some_and(|path| path == "/evidence" || path.starts_with("/evidence/"))
    });
    if schema_errors_truncated
        || evidence_schema_errors
        || evidence.iter().any(|item| {
            item.get("tool")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
                || item
                    .get("record_id")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
        })
    {
        return "not_verified";
    }

    "all_resolved"
}

pub(crate) fn map_position_context_errors(
    proposal: &Value,
    map: &ProposalMapContext,
    events: &[sgd_maker_project_core::ProposalEventContext],
) -> Vec<Value> {
    let (Some(width), Some(height)) = (map.width, map.height) else {
        return vec![json!({
            "code": "map_dimensions_unavailable",
            "message": "O mapa não tem dimensões confiáveis para validar a posição do NPC.",
        })];
    };
    let x = proposal.pointer("/proposal/x").and_then(Value::as_u64);
    let y = proposal.pointer("/proposal/y").and_then(Value::as_u64);
    let Some((x, y)) = x.zip(y) else {
        return vec![json!({
            "code": "npc_position_invalid",
            "message": "A posição do NPC deve conter coordenadas inteiras não negativas.",
        })];
    };
    let mut errors = Vec::new();
    if x >= u64::from(width) || y >= u64::from(height) {
        errors.push(json!({
            "code": "npc_position_out_of_bounds",
            "message": format!("A posição do NPC deve ficar dentro do mapa, cujos índices válidos são x=0..{} e y=0..{}.", width.saturating_sub(1), height.saturating_sub(1)),
        }));
    }
    if events.iter().any(|event| {
        event.map_id == map.id
            && event.x == i32::try_from(x).ok()
            && event.y == i32::try_from(y).ok()
    }) {
        errors.push(json!({
            "code": "npc_position_occupied",
            "message": "A posição do NPC já está ocupada por um evento existente no mapa.",
        }));
    }
    errors
}
