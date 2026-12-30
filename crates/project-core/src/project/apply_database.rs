use super::{CoreError, ProposalContextIndex};
use crate::change_set::{self, ChangeSet, ExecutableOperation};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn bind_proposal_to_change_set(
    proposal: &Value,
    change_set: &ChangeSet,
    project_id: &str,
    project_revision: &str,
) -> Result<(), CoreError> {
    if proposal.get("project_id").and_then(Value::as_str) != Some(project_id) {
        return Err(CoreError::new(
            "proposal_project_mismatch",
            "A proposta não pertence ao projeto autorizado desta sessão.",
        ));
    }
    if proposal.get("project_revision").and_then(Value::as_str) != Some(project_revision) {
        return Err(CoreError::new(
            "proposal_revision_mismatch",
            "A proposta não corresponde à revisão atual do projeto autorizado.",
        ));
    }

    let [operation] = change_set.operations.as_slice() else {
        return Err(CoreError::new(
            "operation_count_unsupported",
            "O preview aceita exatamente uma operação.",
        ));
    };
    let payload = proposal.get("proposal").ok_or_else(|| {
        CoreError::new(
            "proposal_invalid",
            "A proposta não contém o objeto proposal.",
        )
    })?;
    let proposal_map_id = payload
        .get("map_id")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok());

    let matches = match operation {
        ExecutableOperation::ReplaceAnimationTimingScalar {
            animation_id,
            timing_id,
            field,
            expected_value,
            replacement_value,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("animation_timing")
                && payload.get("action").and_then(Value::as_str) == Some("replace_scalar")
                && payload.get("animation_id").and_then(Value::as_u64)
                    == Some(u64::from(*animation_id))
                && payload.get("timing_id").and_then(Value::as_u64) == Some(u64::from(*timing_id))
                && payload.get("field").and_then(Value::as_str) == Some(field.proposal_name())
                && payload.get("expected_value").and_then(Value::as_i64)
                    == Some(i64::from(*expected_value))
                && payload.get("replacement_value").and_then(Value::as_i64)
                    == Some(i64::from(*replacement_value))
        }
        ExecutableOperation::ReplaceAnimationCellScalar {
            animation_id,
            frame_id,
            cell_id,
            field,
            expected_value,
            replacement_value,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("animation_cell")
                && payload.get("action").and_then(Value::as_str) == Some("replace_scalar")
                && payload.get("animation_id").and_then(Value::as_u64)
                    == Some(u64::from(*animation_id))
                && payload.get("frame_id").and_then(Value::as_u64) == Some(u64::from(*frame_id))
                && payload.get("cell_id").and_then(Value::as_u64) == Some(u64::from(*cell_id))
                && payload.get("field").and_then(Value::as_str) == Some(field.field_name())
                && payload.get("expected_value").and_then(Value::as_i64)
                    == Some(i64::from(*expected_value))
                && payload.get("replacement_value").and_then(Value::as_i64)
                    == Some(i64::from(*replacement_value))
        }
        ExecutableOperation::ReplaceAnimationFrameSequence {
            animation_id,
            expected_frame_ids,
            replacement_frame_ids,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("animation_frame_sequence")
                && payload.get("action").and_then(Value::as_str) == Some("replace_sequence")
                && payload.get("animation_id").and_then(Value::as_u64)
                    == Some(u64::from(*animation_id))
                && payload.get("expected_frame_ids")
                    == serde_json::to_value(expected_frame_ids).ok().as_ref()
                && payload.get("replacement_frame_ids")
                    == serde_json::to_value(replacement_frame_ids).ok().as_ref()
        }
        ExecutableOperation::ReplaceActorName {
            actor_id,
            expected_name,
            name,
            ..
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("character")
                && payload.get("target_actor_id").and_then(Value::as_u64)
                    == Some(u64::from(*actor_id))
                && payload.get("current_name").and_then(Value::as_str)
                    == Some(expected_name.as_str())
                && payload.get("name").and_then(Value::as_str) == Some(name.as_str())
        }
        ExecutableOperation::ReplaceActorBattlerGraphic {
            actor_id,
            expected_character_name,
            expected_character_index,
            replacement_character_name,
            replacement_character_index,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("actor_battler_graphic")
                && payload.get("action").and_then(Value::as_str) == Some("replace")
                && payload.get("actor_id").and_then(Value::as_u64) == Some(u64::from(*actor_id))
                && payload.get("expected_character_graphic")
                    == Some(
                        &json!({"name": expected_character_name, "index": expected_character_index}),
                    )
                && payload.get("replacement_character_graphic")
                    == Some(
                        &json!({"name": replacement_character_name, "index": replacement_character_index}),
                    )
                && payload.get("resource_references") == Some(&json!([replacement_character_name]))
        }
        ExecutableOperation::ReplaceActorBattlerAnimation {
            actor_id,
            expected_battler_animation_id,
            replacement_battler_animation_id,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("actor_battler_animation")
                && payload.get("action").and_then(Value::as_str) == Some("replace")
                && payload.get("actor_id").and_then(Value::as_u64) == Some(u64::from(*actor_id))
                && payload
                    .get("expected_battler_animation_id")
                    .and_then(Value::as_u64)
                    == Some(u64::from(*expected_battler_animation_id))
                && payload
                    .get("replacement_battler_animation_id")
                    .and_then(Value::as_u64)
                    == Some(u64::from(*replacement_battler_animation_id))
        }
        ExecutableOperation::ReplaceItemWeaponAnimationId {
            item_id,
            expected_weapon_animation_id,
            replacement_weapon_animation_id,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("item_weapon_animation")
                && payload.get("action").and_then(Value::as_str) == Some("replace_weapon_animation")
                && payload.get("target_item_id").and_then(Value::as_u64)
                    == Some(u64::from(*item_id))
                && payload
                    .get("expected_weapon_animation_id")
                    .and_then(Value::as_i64)
                    == Some(i64::from(*expected_weapon_animation_id))
                && payload
                    .get("replacement_weapon_animation_id")
                    .and_then(Value::as_i64)
                    == Some(i64::from(*replacement_weapon_animation_id))
        }
        ExecutableOperation::ReplaceBattlerAnimationPoseGraphic {
            battler_animation_id,
            pose_id,
            expected_battler_graphic,
            replacement_battler_graphic,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("battler_pose_graphic")
                && payload.get("action").and_then(Value::as_str) == Some("replace")
                && payload.get("battler_animation_id").and_then(Value::as_u64)
                    == Some(u64::from(*battler_animation_id))
                && payload.get("pose_id").and_then(Value::as_u64) == Some(u64::from(*pose_id))
                && payload.get("expected_battler_graphic")
                    == Some(
                        &json!({"name": expected_battler_graphic.name, "index": expected_battler_graphic.index}),
                    )
                && payload.get("replacement_battler_graphic")
                    == Some(
                        &json!({"name": replacement_battler_graphic.name, "index": replacement_battler_graphic.index}),
                    )
                && payload.get("resource_references")
                    == Some(&json!([replacement_battler_graphic.name]))
        }
        ExecutableOperation::ReplaceEnemyBattlerHue {
            enemy_id,
            expected_hue,
            replacement_hue,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("enemy_battler_hue")
                && payload.get("action").and_then(Value::as_str) == Some("replace_scalar")
                && payload.get("enemy_id").and_then(Value::as_u64) == Some(u64::from(*enemy_id))
                && payload.get("expected_hue").and_then(Value::as_u64)
                    == Some(u64::from(*expected_hue))
                && payload.get("replacement_hue").and_then(Value::as_u64)
                    == Some(u64::from(*replacement_hue))
        }
        ExecutableOperation::ReplaceBattlerAnimationSpeed {
            battler_animation_id,
            expected_speed,
            replacement_speed,
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("battler_animation_speed")
                && payload.get("action").and_then(Value::as_str) == Some("replace_scalar")
                && payload.get("battler_animation_id").and_then(Value::as_u64)
                    == Some(u64::from(*battler_animation_id))
                && payload.get("expected_speed").and_then(Value::as_i64)
                    == Some(i64::from(*expected_speed))
                && payload.get("replacement_speed").and_then(Value::as_i64)
                    == Some(i64::from(*replacement_speed))
        }
        ExecutableOperation::CreateActor {
            new_actor_id,
            name,
            title,
            class_id,
            initial_level,
            final_level,
            parameter_curves,
            initial_equipment,
            skill_learnings,
            battler_animation_id,
            character_graphic,
            face_graphic,
            ..
        } => {
            let creation = payload.get("creation");
            let graphic_value = |graphic: Option<&change_set::ActorGraphicReference>| {
                graphic.map(|graphic| json!({"name": graphic.name, "index": graphic.index}))
            };
            let mut expected_resources = [
                character_graphic
                    .as_ref()
                    .map(|graphic| graphic.name.as_str()),
                face_graphic.as_ref().map(|graphic| graphic.name.as_str()),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
            expected_resources.sort_unstable();
            expected_resources.dedup();
            let proposal_resources = payload
                .get("resource_references")
                .and_then(Value::as_array)
                .and_then(|resources| {
                    resources
                        .iter()
                        .map(Value::as_str)
                        .collect::<Option<Vec<_>>>()
                });
            let mut proposal_resources = proposal_resources;
            if let Some(resources) = &mut proposal_resources {
                resources.sort_unstable();
            }
            let expected_database_references = class_id
                .map(|id| ("classes", id))
                .into_iter()
                .chain(initial_equipment.iter().flat_map(|equipment| {
                    [
                        ("equipment", equipment.weapon_id),
                        ("equipment", equipment.shield_id),
                        ("equipment", equipment.armor_id),
                        ("equipment", equipment.helmet_id),
                        ("equipment", equipment.accessory_id),
                    ]
                    .into_iter()
                    .filter_map(|(category, id)| id.map(|id| (category, id)))
                }))
                .chain(
                    skill_learnings
                        .iter()
                        .flatten()
                        .map(|learning| ("skills", learning.skill_id)),
                )
                .chain(battler_animation_id.map(|id| ("battler_animations", id)))
                .collect::<BTreeSet<_>>();
            let observed_database_references = payload
                .get("database_references")
                .and_then(Value::as_array)
                .map(|references| {
                    references
                        .iter()
                        .filter_map(|reference| {
                            let category = reference.get("category")?.as_str()?;
                            let id = reference
                                .get("id")?
                                .as_u64()
                                .and_then(|id| u32::try_from(id).ok())?;
                            Some((category.to_owned(), id))
                        })
                        .collect::<BTreeSet<_>>()
                });
            let expected_database_references = expected_database_references
                .into_iter()
                .map(|(category, id)| (category.to_owned(), id))
                .collect::<BTreeSet<_>>();
            let database_references_match = if expected_database_references.is_empty() {
                observed_database_references
                    .as_ref()
                    .is_none_or(|references| references.is_empty())
            } else {
                observed_database_references.as_ref() == Some(&expected_database_references)
                    && payload
                        .get("database_references")
                        .and_then(Value::as_array)
                        .is_some_and(|references| {
                            references.len() == expected_database_references.len()
                        })
            };
            let levels_match = match (initial_level, final_level) {
                (Some(initial), Some(final_level)) => {
                    creation
                        .and_then(|value| value.get("initial_level"))
                        .and_then(Value::as_u64)
                        == Some(u64::from(*initial))
                        && creation
                            .and_then(|value| value.get("final_level"))
                            .and_then(Value::as_u64)
                            == Some(u64::from(*final_level))
                }
                (None, None) => creation.is_some_and(|value| {
                    !value.as_object().is_some_and(|fields| {
                        fields.contains_key("initial_level") || fields.contains_key("final_level")
                    })
                }),
                _ => false,
            };
            let parameter_curves_match = match parameter_curves {
                Some(curves) => {
                    creation.and_then(|value| value.get("parameter_curves")) == Some(&json!(curves))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("parameter_curves"))
                }),
            };
            let initial_equipment_match = match initial_equipment {
                Some(equipment) => {
                    creation.and_then(|value| value.get("initial_equipment"))
                        == Some(&json!(equipment))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("initial_equipment"))
                }),
            };
            let skill_learnings_match = match skill_learnings {
                Some(learnings) => {
                    creation.and_then(|value| value.get("skill_learnings"))
                        == Some(&json!(learnings))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("skill_learnings"))
                }),
            };
            let battler_animation_match = match battler_animation_id {
                Some(animation_id) => {
                    creation.and_then(|value| value.get("battler_animation_id"))
                        == Some(&json!(animation_id))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("battler_animation_id"))
                }),
            };
            proposal.get("kind").and_then(Value::as_str) == Some("character")
                && payload.get("action").and_then(Value::as_str) == Some("create")
                && creation
                    .and_then(|value| value.get("new_actor_id"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*new_actor_id))
                && creation
                    .and_then(|value| value.get("name"))
                    .and_then(Value::as_str)
                    == Some(name.as_str())
                && creation
                    .and_then(|value| value.get("title"))
                    .and_then(Value::as_str)
                    == Some(title.as_str())
                && creation
                    .and_then(|value| value.get("class_id"))
                    .and_then(Value::as_u64)
                    == class_id.map(u64::from)
                && levels_match
                && parameter_curves_match
                && initial_equipment_match
                && skill_learnings_match
                && battler_animation_match
                && creation
                    .and_then(|value| value.get("default_profile"))
                    .and_then(Value::as_str)
                    == Some("rpgmaker2003-steam-1.1.2.1-blank-actor-v1")
                && creation.and_then(|value| value.get("character_graphic"))
                    == graphic_value(character_graphic.as_ref()).as_ref()
                && creation.and_then(|value| value.get("face_graphic"))
                    == graphic_value(face_graphic.as_ref()).as_ref()
                && payload
                    .get("attributes")
                    .and_then(Value::as_object)
                    .is_some_and(serde_json::Map::is_empty)
                && database_references_match
                && (expected_resources.is_empty() && payload.get("resource_references").is_none()
                    || proposal_resources.as_ref() == Some(&expected_resources))
        }
        ExecutableOperation::CreateNpcFromTemplate {
            map_id,
            source_event_id,
            name,
            x,
            y,
            dialogue_line,
            ..
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("npc")
                && proposal_map_id == Some(*map_id)
                && payload.get("template_event_id").and_then(Value::as_u64)
                    == Some(u64::from(*source_event_id))
                && payload.get("name").and_then(Value::as_str) == Some(name.as_str())
                && payload.get("x").and_then(Value::as_u64) == Some(u64::from(*x))
                && payload.get("y").and_then(Value::as_u64) == Some(u64::from(*y))
                && payload.get("dialogue_text").and_then(Value::as_str)
                    == Some(dialogue_line.as_str())
        }
        ExecutableOperation::ReplaceEventMessageLine {
            map_id,
            event_id,
            page_id,
            command_index,
            text,
            ..
        } => {
            let kind = proposal.get("kind").and_then(Value::as_str);
            matches!(kind, Some("npc" | "event"))
                && proposal_map_id == Some(*map_id)
                && payload.get("target_event_id").and_then(Value::as_u64)
                    == Some(u64::from(*event_id))
                && payload.get("target_page_id").and_then(Value::as_u64)
                    == Some(u64::from(*page_id))
                && u32::try_from(*command_index).ok().is_some_and(|expected| {
                    payload.get("target_command_index").and_then(Value::as_u64)
                        == Some(u64::from(expected))
                })
                && payload.get("dialogue_text").and_then(Value::as_str) == Some(text.as_str())
        }
        ExecutableOperation::CreateNpc {
            map_id,
            new_event_id,
            name,
            x,
            y,
            layer,
            origin,
            runtime_state,
            graphic,
            dialogue_text,
            pages,
            ..
        } => {
            let encoded_layer = serde_json::to_value(layer).ok();
            let encoded_origin = serde_json::to_value(origin).ok();
            let encoded_graphic = serde_json::to_value(graphic).ok();
            let requested_runtime_state = payload.get("runtime_state").cloned().and_then(|value| {
                serde_json::from_value::<crate::passability::RuntimeState>(value).ok()
            });
            proposal.get("kind").and_then(Value::as_str) == Some("npc")
                && proposal_map_id == Some(*map_id)
                && payload.get("new_event_id").and_then(Value::as_u64)
                    == Some(u64::from(*new_event_id))
                && payload.get("name").and_then(Value::as_str) == Some(name.as_str())
                && payload.get("x").and_then(Value::as_u64) == Some(u64::from(*x))
                && payload.get("y").and_then(Value::as_u64) == Some(u64::from(*y))
                && encoded_layer
                    .as_ref()
                    .is_some_and(|value| payload.get("layer") == Some(value))
                && encoded_origin
                    .as_ref()
                    .is_some_and(|value| payload.get("origin") == Some(value))
                && requested_runtime_state.as_ref() == Some(runtime_state)
                && encoded_graphic
                    .as_ref()
                    .is_some_and(|value| payload.get("graphic") == Some(value))
                && payload.get("dialogue_text").and_then(Value::as_str)
                    == Some(dialogue_text.as_str())
                && match pages {
                    Some(pages) => serde_json::to_value(pages)
                        .ok()
                        .is_some_and(|value| payload.get("pages") == Some(&value)),
                    None => payload.get("pages").is_none(),
                }
        }
        ExecutableOperation::CreateSkill {
            new_skill_id,
            name,
            skill_type,
            scope,
            sp_cost,
            animation_id,
            battler_animation_id,
            ..
        } => {
            let creation = payload.get("creation");
            proposal.get("kind").and_then(Value::as_str) == Some("skill")
                && payload.get("action").and_then(Value::as_str) == Some("create")
                && creation
                    .and_then(|value| value.get("new_skill_id"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*new_skill_id))
                && creation
                    .and_then(|value| value.get("name"))
                    .and_then(Value::as_str)
                    == Some(name.as_str())
                && creation
                    .and_then(|value| value.get("skill_type"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*skill_type))
                && creation
                    .and_then(|value| value.get("scope"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*scope))
                && creation
                    .and_then(|value| value.get("sp_cost"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*sp_cost))
                && creation
                    .and_then(|value| value.get("animation_id"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*animation_id))
                && creation
                    .and_then(|value| value.get("battler_animation_id"))
                    .and_then(Value::as_u64)
                    == battler_animation_id.map(u64::from)
        }
        ExecutableOperation::CreateItem(op) => {
            change_set::database::item::validate_item_creation_linkage(proposal, op).is_ok()
        }
        ExecutableOperation::CreateState(op) => {
            change_set::database::state::validate_state_creation_linkage(proposal, op).is_ok()
        }
        ExecutableOperation::CreateAttribute(op) => {
            change_set::database::attribute::validate_attribute_creation_linkage(proposal, op)
                .is_ok()
        }
        ExecutableOperation::CreateClass(op) => {
            change_set::database::class::validate_class_creation_linkage(proposal, op).is_ok()
        }
        ExecutableOperation::CreateEnemy(op) => {
            change_set::database::enemy::validate_enemy_creation_linkage(proposal, op).is_ok()
        }
        ExecutableOperation::CreateTroop(op) => {
            change_set::database::troop::validate_troop_creation_linkage(proposal, op).is_ok()
        }
    };

    if !matches {
        return Err(CoreError::new(
            "proposal_operation_mismatch",
            "Mapa, alvo, texto e dados de criação do ChangeSet precisam corresponder aos campos executáveis explicitamente revisados na proposta.",
        ));
    }
    Ok(())
}

pub fn validate_skill_creation_context(
    new_skill_id: u32,
    skill_type: u32,
    switch_id: u32,
    animation_id: u32,
    battler_animation_id: Option<u32>,
    context: &ProposalContextIndex,
) -> Result<(), CoreError> {
    let next_skill_id = context
        .database_record_ids
        .get("skills")
        .and_then(|ids| ids.iter().next_back().copied())
        .unwrap_or(0)
        .checked_add(1);
    if context
        .database_record_ids
        .get("skills")
        .is_some_and(|ids| ids.contains(&new_skill_id))
    {
        return Err(CoreError::new(
            "skill_id_unavailable",
            format!("O ID de habilidade {new_skill_id} já está ocupado no snapshot autorizado."),
        ));
    }
    if next_skill_id != Some(new_skill_id) {
        return Err(CoreError::new(
            "skill_id_not_next",
            "Uma nova habilidade deve usar o próximo ID sequencial disponível no snapshot.",
        ));
    }
    if !context
        .database_record_ids
        .get("animations")
        .is_some_and(|ids| ids.contains(&animation_id))
    {
        return Err(CoreError::new(
            "skill_animation_not_found",
            format!("A animação de batalha {animation_id} não existe no snapshot autorizado."),
        ));
    }
    if let Some(battler_animation_id) = battler_animation_id
        && !context
            .database_record_ids
            .get("battler_animations")
            .is_some_and(|ids| ids.contains(&battler_animation_id))
    {
        return Err(CoreError::new(
            "skill_battler_animation_not_found",
            format!(
                "A animação de battler {battler_animation_id} não existe no snapshot autorizado."
            ),
        ));
    }
    if skill_type == 3 && !context.switch_ids.contains(&switch_id) {
        return Err(CoreError::new(
            "skill_switch_not_found",
            format!("O switch {switch_id} não existe no snapshot autorizado."),
        ));
    }
    Ok(())
}

pub(super) fn validate_actor_equipment_compatibility(
    actor_id: u32,
    class_id: Option<u32>,
    equipment: crate::lcf_lossless::ActorInitialEquipment,
    context: &ProposalContextIndex,
) -> Result<(), CoreError> {
    let slots = [
        ("weapon_id", equipment.weapon_id, 1),
        ("shield_id", equipment.shield_id, 2),
        ("armor_id", equipment.armor_id, 3),
        ("helmet_id", equipment.helmet_id, 4),
        ("accessory_id", equipment.accessory_id, 5),
    ];
    for (slot, item_id, expected_type) in slots {
        let Some(item_id) = item_id else {
            continue;
        };
        if context.equipment_types.get(&item_id) != Some(&expected_type) {
            return Err(CoreError::new(
                "actor_equipment_slot_mismatch",
                format!(
                    "O equipamento {item_id} não corresponde ao slot {slot} no snapshot atual."
                ),
            ));
        }
        let permissions = context.equipment_permissions.get(&item_id).ok_or_else(|| {
            CoreError::new(
                "actor_equipment_permissions_unknown",
                format!("As permissões do equipamento {item_id} não puderam ser lidas."),
            )
        })?;
        let actor_index = usize::try_from(actor_id.saturating_sub(1)).unwrap_or(usize::MAX);
        if permissions
            .actors
            .as_ref()
            .and_then(|bits| bits.get(actor_index))
            != Some(&true)
        {
            return Err(CoreError::new(
                "actor_equipment_actor_incompatible",
                format!("O equipamento {item_id} não declara permissão para o ator {actor_id}."),
            ));
        }
        if let Some(class_id) = class_id {
            let class_index = usize::try_from(class_id.saturating_sub(1)).unwrap_or(usize::MAX);
            if permissions
                .classes
                .as_ref()
                .and_then(|bits| bits.get(class_index))
                != Some(&true)
            {
                return Err(CoreError::new(
                    "actor_equipment_class_incompatible",
                    format!(
                        "O equipamento {item_id} não declara permissão para a classe {class_id}."
                    ),
                ));
            }
        }
    }
    if let Some(weapon_id) = equipment.weapon_id
        && equipment.shield_id.is_some()
        && context
            .equipment_permissions
            .get(&weapon_id)
            .and_then(|permissions| permissions.two_handed)
            == Some(true)
    {
        return Err(CoreError::new(
            "actor_equipment_two_handed_conflict",
            "Uma arma de duas mãos não pode ser equipada junto com um escudo.",
        ));
    }
    Ok(())
}
