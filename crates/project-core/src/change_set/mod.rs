//! Preview-only ChangeSet contract for experimental LMU and LDB edits.
//!
//! Planning is performed on caller-provided bytes and returns a new buffer in memory.
//! This module has no filesystem, MCP, CLI, staging, approval, or apply operation.

pub mod database;
pub mod preview;

use crate::lcf_lossless::{
    ATTRIBUTE_DEFAULT_PROFILE, ActorInitialEquipment, ActorParameterCurves, ActorSkillLearning,
    AnimationCellScalar, AnimationTimingScalar, BATTLER_ANIMATION_SPEEDS, CLASS_DEFAULT_PROFILE,
    DatabaseActorGraphic, ENEMY_DEFAULT_PROFILE, LosslessEditError, NewDatabaseActor,
    NewDatabaseSkill, NewNpcEvent, NpcCommand, NpcMovement, NpcPageCondition, NpcPageSpec,
    STATE_DEFAULT_PROFILE, TROOP_DEFAULT_PROFILE, append_database_actor, append_database_attribute,
    append_database_class, append_database_enemy, append_database_item, append_database_skill,
    append_database_state, append_database_troop, append_npc_event, append_npc_event_with_pages,
    database_actor_record_count, database_attribute_record_count, database_class_record_count,
    database_enemy_record_count, database_item_record_count, database_skill_record_count,
    database_state_record_count, database_troop_record_count, replace_actor_battler_animation,
    replace_actor_battler_graphic, replace_actor_name_windows_1252, replace_animation_cell_scalar,
    replace_animation_frame_sequence, replace_animation_timing_scalar,
    replace_battler_animation_pose_graphic, replace_battler_animation_speed,
    replace_enemy_battler_hue, replace_event_message_line, replace_item_weapon_animation_id,
};
use crate::npc_authoring::{NpcCandidatePlan, NpcGraphicReference, NpcLayer};
use crate::passability::{Position, RuntimeState};
use database::attribute::{
    CreateAttributeOperation, build_new_database_attribute, validate_attribute_creation_linkage,
};
use database::class::{
    CreateClassOperation, build_new_database_class, validate_class_creation_linkage,
};
use database::enemy::{
    CreateEnemyOperation, build_new_database_enemy, validate_enemy_creation_linkage,
};
use database::item::{
    CreateItemOperation, ITEM_DEFAULT_PROFILE, ItemKindPayload, build_new_database_item,
    encode_item_text_bytes, validate_item_creation_linkage,
};
use database::skill::{
    default_skill_hit, default_skill_switch_id, default_skill_variance, default_true,
    validate_skill_creation_linkage,
};
use database::state::{
    CreateStateOperation, build_new_database_state, validate_state_creation_linkage,
};
use database::troop::{
    CreateTroopOperation, build_new_database_troop, validate_troop_creation_linkage,
};
use database::{
    ActorCreationLinkage, validate_actor_creation_linkage, validate_actor_name_replacement_linkage,
};
use preview::{
    NpcCandidateLinkage, binary_diff_summary, encoding_serialization_proof, error, npc_layer_code,
    sha256, validate_command_index, validate_encoding_evidence_linkage,
    validate_message_replacement_linkage, validate_npc_candidate_linkage,
    validate_project_encoding_with_source,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CONTRACT_VERSION: &str = "1.0";
const MAX_CHANGESET_OPERATIONS: usize = 1;
const MAX_CHANGESET_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeSet {
    pub contract_version: String,
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub human_approval_required: bool,
    pub operations: Vec<ExecutableOperation>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorGraphicReference {
    pub name: String,
    pub index: u8,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattlerPoseGraphicReference {
    pub name: String,
    pub index: u8,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "operation", deny_unknown_fields)]
pub enum ExecutableOperation {
    #[serde(rename = "database.animation.timing.scalar.replace")]
    ReplaceAnimationTimingScalar {
        animation_id: u32,
        timing_id: u32,
        field: AnimationTimingScalar,
        expected_value: i32,
        replacement_value: i32,
    },
    #[serde(rename = "database.animation.cell.scalar.replace")]
    ReplaceAnimationCellScalar {
        animation_id: u32,
        frame_id: u32,
        cell_id: u32,
        field: AnimationCellScalar,
        expected_value: i32,
        replacement_value: i32,
    },
    #[serde(rename = "database.animation.frame.sequence.replace")]
    ReplaceAnimationFrameSequence {
        animation_id: u32,
        expected_frame_ids: Vec<u32>,
        replacement_frame_ids: Vec<u32>,
    },
    #[serde(rename = "database.enemy.battler_hue.replace")]
    ReplaceEnemyBattlerHue {
        enemy_id: u32,
        expected_hue: u16,
        replacement_hue: u16,
    },
    #[serde(rename = "database.battler_animation.speed.replace")]
    ReplaceBattlerAnimationSpeed {
        battler_animation_id: u32,
        expected_speed: i32,
        replacement_speed: i32,
    },
    #[serde(rename = "database.actor.battler_graphic.replace")]
    ReplaceActorBattlerGraphic {
        actor_id: u32,
        expected_character_name: String,
        expected_character_index: u8,
        replacement_character_name: String,
        replacement_character_index: u8,
    },
    #[serde(rename = "database.actor.battler_animation.replace")]
    ReplaceActorBattlerAnimation {
        actor_id: u32,
        expected_battler_animation_id: u32,
        replacement_battler_animation_id: u32,
    },
    #[serde(rename = "database.item.weapon_animation.replace")]
    ReplaceItemWeaponAnimationId {
        item_id: u32,
        expected_weapon_animation_id: i32,
        replacement_weapon_animation_id: i32,
    },
    #[serde(rename = "database.battler_animation.pose.graphic.replace")]
    ReplaceBattlerAnimationPoseGraphic {
        battler_animation_id: u32,
        pose_id: u32,
        expected_battler_graphic: BattlerPoseGraphicReference,
        replacement_battler_graphic: BattlerPoseGraphicReference,
    },
    #[serde(rename = "database.actor_name.replace")]
    ReplaceActorName {
        actor_id: u32,
        expected_name: String,
        name: String,
        encoding: String,
    },
    #[serde(rename = "database.actor.create")]
    CreateActor {
        new_actor_id: u32,
        name: String,
        title: String,
        encoding: String,
        #[serde(default)]
        class_id: Option<u32>,
        #[serde(default)]
        initial_level: Option<u8>,
        #[serde(default)]
        final_level: Option<u8>,
        #[serde(default)]
        parameter_curves: Option<ActorParameterCurves>,
        #[serde(default)]
        initial_equipment: Option<ActorInitialEquipment>,
        #[serde(default)]
        skill_learnings: Option<Vec<ActorSkillLearning>>,
        #[serde(default)]
        battler_animation_id: Option<u32>,
        #[serde(default)]
        character_graphic: Option<ActorGraphicReference>,
        #[serde(default)]
        face_graphic: Option<ActorGraphicReference>,
    },
    #[serde(rename = "database.skill.create")]
    CreateSkill {
        new_skill_id: u32,
        name: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        using_message1: String,
        #[serde(default)]
        using_message2: String,
        #[serde(default)]
        failure_message: u8,
        skill_type: u32,
        #[serde(default)]
        sp_type: u8,
        #[serde(default)]
        sp_percent: u8,
        #[serde(default)]
        sp_cost: u16,
        scope: u8,
        #[serde(default = "default_skill_switch_id")]
        switch_id: u32,
        animation_id: u32,
        #[serde(default = "default_true")]
        occasion_field: bool,
        #[serde(default)]
        occasion_battle: bool,
        #[serde(default)]
        physical_rate: u8,
        #[serde(default)]
        magical_rate: u8,
        #[serde(default = "default_skill_variance")]
        variance: u8,
        #[serde(default)]
        power: u16,
        #[serde(default = "default_skill_hit")]
        hit: u8,
        #[serde(default)]
        affect_hp: bool,
        #[serde(default)]
        affect_sp: bool,
        #[serde(default)]
        affect_attack: bool,
        #[serde(default)]
        affect_defense: bool,
        #[serde(default)]
        affect_spirit: bool,
        #[serde(default)]
        affect_agility: bool,
        #[serde(default)]
        absorb_damage: bool,
        #[serde(default)]
        ignore_defense: bool,
        #[serde(default)]
        state_effects: Vec<u32>,
        #[serde(default)]
        attribute_effects: Vec<u32>,
        #[serde(default)]
        battler_animation_id: Option<u32>,
        encoding: String,
    },
    #[serde(rename = "database.item.create")]
    CreateItem(CreateItemOperation),
    #[serde(rename = "database.state.create")]
    CreateState(CreateStateOperation),
    #[serde(rename = "database.attribute.create")]
    CreateAttribute(CreateAttributeOperation),
    #[serde(rename = "database.class.create")]
    CreateClass(CreateClassOperation),
    #[serde(rename = "database.enemy.create")]
    CreateEnemy(CreateEnemyOperation),
    #[serde(rename = "database.troop.create")]
    CreateTroop(CreateTroopOperation),
    #[serde(rename = "event.message_line.replace")]
    ReplaceEventMessageLine {
        map_id: u32,
        event_id: u32,
        page_id: u32,
        command_index: usize,
        text: String,
        encoding: String,
    },
    #[serde(rename = "event.npc.create_from_template")]
    CreateNpcFromTemplate {
        map_id: u32,
        source_event_id: u32,
        new_event_id: u32,
        name: String,
        x: u32,
        y: u32,
        page_id: u32,
        command_index: usize,
        dialogue_line: String,
        encoding: String,
    },
    #[serde(rename = "event.npc.create")]
    CreateNpc {
        map_id: u32,
        new_event_id: u32,
        name: String,
        x: u32,
        y: u32,
        layer: NpcLayer,
        origin: Position,
        runtime_state: RuntimeState,
        graphic: NpcGraphicReference,
        dialogue_text: String,
        #[serde(default)]
        pages: Option<Vec<NpcPageSpec>>,
        encoding: String,
    },
}

pub struct ChangeSetContext<'a> {
    pub project_id: &'a str,
    pub project_revision: &'a str,
    pub proposal: &'a Value,
    pub map_id: u32,
    pub source_file: &'a str,
    pub effective_encoding: Option<&'a str>,
    pub effective_encoding_source: &'a str,
    pub encoding_evidence_sha256: Option<&'a str>,
    pub source_lmu: &'a [u8],
    pub npc_candidate: Option<&'a NpcCandidatePlan>,
    pub available_switch_ids: Option<&'a BTreeSet<u32>>,
    pub available_variable_ids: Option<&'a BTreeSet<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSummary {
    pub first_changed_offset: usize,
    pub bytes_removed: usize,
    pub bytes_added: usize,
}

#[derive(Debug)]
pub struct ChangePreview {
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub source_file: String,
    pub operation: Value,
    pub before_sha256: String,
    pub after_sha256: String,
    pub diff: DiffSummary,
    pub readback_status: &'static str,
    pub staging_status: &'static str,
    pub write_applied: bool,
    pub human_approval_required: bool,
    /// Planned bytes remain in memory; callers must not publish them to a real project.
    pub planned_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeSetError {
    pub code: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for ChangeSetError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ChangeSetError {}

impl From<LosslessEditError> for ChangeSetError {
    fn from(error: LosslessEditError) -> Self {
        Self {
            code: error.code,
            message: error.message,
        }
    }
}

/// Parses and plans a one-operation ChangeSet against an authorized project snapshot.
///
/// The expected identity/revision must come from the caller's project session. The
/// proposal digest is over compact `serde_json` serialization of the parsed proposal.
/// The source filename is resolved by the caller from the authorized map record.
pub fn plan_change_set(
    change_set_json: &[u8],
    context: &ChangeSetContext<'_>,
) -> Result<ChangePreview, ChangeSetError> {
    if change_set_json.len() > MAX_CHANGESET_BYTES {
        return Err(error(
            "changeset_too_large",
            "The ChangeSet exceeds the 64 KiB experimental limit.",
        ));
    }
    let change_set: ChangeSet = serde_json::from_slice(change_set_json).map_err(|_| {
        error(
            "changeset_invalid",
            "The ChangeSet does not match the executable contract.",
        )
    })?;
    if change_set.contract_version != CONTRACT_VERSION {
        return Err(error(
            "changeset_version_unsupported",
            "The ChangeSet contract version is not supported.",
        ));
    }
    if change_set.project_id != context.project_id {
        return Err(error(
            "project_identity_mismatch",
            "The ChangeSet belongs to a different authorized project.",
        ));
    }
    if change_set.project_revision != context.project_revision {
        return Err(error(
            "project_revision_mismatch",
            "The ChangeSet does not match the current authorized project revision.",
        ));
    }
    if !change_set.human_approval_required {
        return Err(error(
            "human_approval_required",
            "Every executable ChangeSet must require separate human approval.",
        ));
    }
    if change_set.operations.len() != MAX_CHANGESET_OPERATIONS {
        return Err(error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        ));
    }
    let proposal_sha256 = proposal_sha256(context.proposal)?;
    if change_set.proposal_sha256 != proposal_sha256 {
        return Err(error(
            "proposal_hash_mismatch",
            "The ChangeSet is not bound to the supplied proposal JSON.",
        ));
    }

    let operation = change_set.operations.into_iter().next().ok_or_else(|| {
        error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        )
    })?;
    let operation_map_id = match &operation {
        ExecutableOperation::ReplaceEventMessageLine { map_id, .. }
        | ExecutableOperation::CreateNpcFromTemplate { map_id, .. }
        | ExecutableOperation::CreateNpc { map_id, .. } => Some(*map_id),
        ExecutableOperation::ReplaceActorName { .. }
        | ExecutableOperation::ReplaceActorBattlerGraphic { .. }
        | ExecutableOperation::ReplaceActorBattlerAnimation { .. }
        | ExecutableOperation::ReplaceItemWeaponAnimationId { .. }
        | ExecutableOperation::ReplaceBattlerAnimationPoseGraphic { .. }
        | ExecutableOperation::ReplaceEnemyBattlerHue { .. }
        | ExecutableOperation::ReplaceBattlerAnimationSpeed { .. }
        | ExecutableOperation::ReplaceAnimationTimingScalar { .. }
        | ExecutableOperation::ReplaceAnimationCellScalar { .. }
        | ExecutableOperation::ReplaceAnimationFrameSequence { .. }
        | ExecutableOperation::CreateActor { .. }
        | ExecutableOperation::CreateSkill { .. }
        | ExecutableOperation::CreateItem(_)
        | ExecutableOperation::CreateState(_)
        | ExecutableOperation::CreateAttribute(_)
        | ExecutableOperation::CreateClass(_)
        | ExecutableOperation::CreateEnemy(_)
        | ExecutableOperation::CreateTroop(_) => None,
    };
    if operation_map_id.is_some_and(|map_id| context.map_id != map_id) {
        return Err(error(
            "map_identity_mismatch",
            "The ChangeSet map ID does not match the authorized map snapshot.",
        ));
    }
    let expected_file = match &operation {
        ExecutableOperation::ReplaceActorName { .. }
        | ExecutableOperation::ReplaceActorBattlerGraphic { .. }
        | ExecutableOperation::ReplaceActorBattlerAnimation { .. }
        | ExecutableOperation::ReplaceItemWeaponAnimationId { .. }
        | ExecutableOperation::ReplaceBattlerAnimationPoseGraphic { .. }
        | ExecutableOperation::ReplaceEnemyBattlerHue { .. }
        | ExecutableOperation::ReplaceBattlerAnimationSpeed { .. }
        | ExecutableOperation::ReplaceAnimationTimingScalar { .. }
        | ExecutableOperation::ReplaceAnimationCellScalar { .. }
        | ExecutableOperation::ReplaceAnimationFrameSequence { .. }
        | ExecutableOperation::CreateActor { .. }
        | ExecutableOperation::CreateSkill { .. }
        | ExecutableOperation::CreateItem(_)
        | ExecutableOperation::CreateState(_)
        | ExecutableOperation::CreateAttribute(_)
        | ExecutableOperation::CreateClass(_)
        | ExecutableOperation::CreateEnemy(_)
        | ExecutableOperation::CreateTroop(_) => "RPG_RT.ldb".to_owned(),
        _ => operation_map_id
            .map(|map_id| format!("Map{map_id:04}.lmu"))
            .unwrap_or_default(),
    };
    if context
        .source_file
        .chars()
        .any(|character| matches!(character, '/' | '\\'))
        || !context.source_file.eq_ignore_ascii_case(&expected_file)
    {
        return Err(error(
            "source_file_mismatch",
            "The supplied authorized LCF filename does not match the ChangeSet target.",
        ));
    }
    let (planned_bytes, operation_summary) = match operation {
        ExecutableOperation::ReplaceAnimationTimingScalar {
            animation_id,
            timing_id,
            field,
            expected_value,
            replacement_value,
        } => {
            validate_animation_timing_replacement_linkage(
                context.proposal,
                animation_id,
                timing_id,
                field,
                expected_value,
                replacement_value,
            )?;
            let planned = replace_animation_timing_scalar(
                context.source_lmu,
                animation_id,
                timing_id,
                field,
                expected_value,
                replacement_value,
            )?;
            (
                planned,
                json!({
                    "operation": "database.animation.timing.scalar.replace",
                    "animation_id": animation_id,
                    "timing_id": timing_id,
                    "field": field,
                    "expected_value": expected_value,
                    "replacement_value": replacement_value,
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceAnimationCellScalar {
            animation_id,
            frame_id,
            cell_id,
            field,
            expected_value,
            replacement_value,
        } => {
            validate_animation_cell_replacement_linkage(
                context.proposal,
                animation_id,
                frame_id,
                cell_id,
                field,
                expected_value,
                replacement_value,
            )?;
            let planned = replace_animation_cell_scalar(
                context.source_lmu,
                animation_id,
                frame_id,
                cell_id,
                field,
                expected_value,
                replacement_value,
            )?;
            (
                planned,
                json!({
                    "operation": "database.animation.cell.scalar.replace",
                    "animation_id": animation_id,
                    "frame_id": frame_id,
                    "cell_id": cell_id,
                    "field": field,
                    "expected_value": expected_value,
                    "replacement_value": replacement_value,
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceAnimationFrameSequence {
            animation_id,
            expected_frame_ids,
            replacement_frame_ids,
        } => {
            validate_animation_frame_sequence_linkage(
                context.proposal,
                animation_id,
                &expected_frame_ids,
                &replacement_frame_ids,
            )?;
            let planned = replace_animation_frame_sequence(
                context.source_lmu,
                animation_id,
                &expected_frame_ids,
                &replacement_frame_ids,
            )?;
            (
                planned,
                json!({
                    "operation": "database.animation.frame.sequence.replace",
                    "animation_id": animation_id,
                    "expected_frame_ids": expected_frame_ids,
                    "replacement_frame_ids": replacement_frame_ids,
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceEnemyBattlerHue {
            enemy_id,
            expected_hue,
            replacement_hue,
        } => {
            validate_enemy_battler_hue_replacement_linkage(
                context.proposal,
                enemy_id,
                expected_hue,
                replacement_hue,
            )?;
            let planned = replace_enemy_battler_hue(
                context.source_lmu,
                enemy_id,
                expected_hue,
                replacement_hue,
            )?;
            (
                planned,
                json!({
                    "operation": "database.enemy.battler_hue.replace",
                    "enemy_id": enemy_id,
                    "expected_hue": expected_hue,
                    "replacement_hue": replacement_hue,
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceBattlerAnimationSpeed {
            battler_animation_id,
            expected_speed,
            replacement_speed,
        } => {
            validate_battler_animation_speed_linkage(
                context.proposal,
                battler_animation_id,
                expected_speed,
                replacement_speed,
            )?;
            if !BATTLER_ANIMATION_SPEEDS.contains(&expected_speed)
                || !BATTLER_ANIMATION_SPEEDS.contains(&replacement_speed)
            {
                return Err(error(
                    "battler_animation_speed_invalid",
                    "Battler animation speed must be one of 8, 14, or 20.",
                ));
            }
            let planned = replace_battler_animation_speed(
                context.source_lmu,
                battler_animation_id,
                expected_speed,
                replacement_speed,
            )?;
            (
                planned,
                json!({
                    "operation": "database.battler_animation.speed.replace",
                    "battler_animation_id": battler_animation_id,
                    "expected_speed": expected_speed,
                    "replacement_speed": replacement_speed,
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceActorBattlerGraphic {
            actor_id,
            expected_character_name,
            expected_character_index,
            replacement_character_name,
            replacement_character_index,
        } => {
            validate_actor_battler_graphic_linkage(
                context.proposal,
                actor_id,
                &expected_character_name,
                expected_character_index,
                &replacement_character_name,
                replacement_character_index,
            )?;
            let planned = replace_actor_battler_graphic(
                context.source_lmu,
                actor_id,
                &expected_character_name,
                expected_character_index,
                &replacement_character_name,
                replacement_character_index,
            )?;
            (
                planned,
                json!({
                    "operation": "database.actor.battler_graphic.replace",
                    "actor_id": actor_id,
                    "expected_character_graphic": {
                        "name": expected_character_name,
                        "index": expected_character_index
                    },
                    "replacement_character_graphic": {
                        "name": replacement_character_name,
                        "index": replacement_character_index
                    },
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceActorBattlerAnimation {
            actor_id,
            expected_battler_animation_id,
            replacement_battler_animation_id,
        } => {
            validate_actor_battler_animation_linkage(
                context.proposal,
                actor_id,
                expected_battler_animation_id,
                replacement_battler_animation_id,
            )?;
            let planned = replace_actor_battler_animation(
                context.source_lmu,
                actor_id,
                expected_battler_animation_id,
                replacement_battler_animation_id,
            )?;
            (
                planned,
                json!({
                    "operation": "database.actor.battler_animation.replace",
                    "actor_id": actor_id,
                    "expected_battler_animation_id": expected_battler_animation_id,
                    "replacement_battler_animation_id": replacement_battler_animation_id,
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceItemWeaponAnimationId {
            item_id,
            expected_weapon_animation_id,
            replacement_weapon_animation_id,
        } => {
            validate_item_weapon_animation_linkage(
                context.proposal,
                item_id,
                expected_weapon_animation_id,
                replacement_weapon_animation_id,
            )?;
            let planned = replace_item_weapon_animation_id(
                context.source_lmu,
                item_id,
                expected_weapon_animation_id,
                replacement_weapon_animation_id,
            )?;
            (
                planned,
                json!({
                    "operation": "database.item.weapon_animation.replace",
                    "item_id": item_id,
                    "expected_weapon_animation_id": expected_weapon_animation_id,
                    "replacement_weapon_animation_id": replacement_weapon_animation_id,
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceBattlerAnimationPoseGraphic {
            battler_animation_id,
            pose_id,
            expected_battler_graphic,
            replacement_battler_graphic,
        } => {
            validate_battler_pose_graphic_linkage(
                context.proposal,
                battler_animation_id,
                pose_id,
                &expected_battler_graphic.name,
                expected_battler_graphic.index,
                &replacement_battler_graphic.name,
                replacement_battler_graphic.index,
            )?;
            let planned = replace_battler_animation_pose_graphic(
                context.source_lmu,
                battler_animation_id,
                pose_id,
                &expected_battler_graphic.name,
                expected_battler_graphic.index,
                &replacement_battler_graphic.name,
                replacement_battler_graphic.index,
            )?;
            (
                planned,
                json!({
                    "operation": "database.battler_animation.pose.graphic.replace",
                    "battler_animation_id": battler_animation_id,
                    "pose_id": pose_id,
                    "expected_battler_graphic": {
                        "name": expected_battler_graphic.name,
                        "index": expected_battler_graphic.index
                    },
                    "replacement_battler_graphic": {
                        "name": replacement_battler_graphic.name,
                        "index": replacement_battler_graphic.index
                    },
                    "preservation_verified": true,
                    "readback_verified": true,
                }),
            )
        }
        ExecutableOperation::ReplaceActorName {
            actor_id,
            expected_name,
            name,
            encoding,
        } => {
            if !encoding.eq_ignore_ascii_case("windows-1252")
                || !context
                    .effective_encoding
                    .is_some_and(|effective| effective.eq_ignore_ascii_case("windows-1252"))
                || !matches!(
                    context.effective_encoding_source,
                    "editor_runtime_evidence" | "editor_runtime_evidence_continuity"
                )
            {
                return Err(error(
                    "project_encoding_unverified",
                    "Actor name planning requires Windows-1252 evidence for this exact project revision.",
                ));
            }
            let encoding_validation = validate_project_encoding_with_source(
                &name,
                &encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            validate_encoding_evidence_linkage(context)?;
            validate_actor_name_replacement_linkage(
                context.proposal,
                actor_id,
                &expected_name,
                &name,
            )?;
            let planned = replace_actor_name_windows_1252(
                context.source_lmu,
                actor_id,
                &expected_name,
                &name,
            )?;
            (
                planned,
                json!({
                    "operation": "database.actor_name.replace",
                    "actor_id": actor_id,
                    "expected_name": expected_name,
                    "name": name,
                    "encoding": "windows-1252",
                    "encoding_validation": encoding_validation,
                    "encoding_serialization": encoding_serialization_proof(
                        &encoding,
                        context,
                        encoding_validation,
                    ),
                }),
            )
        }
        ExecutableOperation::CreateActor {
            new_actor_id,
            name,
            title,
            encoding,
            class_id,
            initial_level,
            final_level,
            parameter_curves,
            initial_equipment,
            skill_learnings,
            battler_animation_id,
            character_graphic,
            face_graphic,
        } => {
            if encoding != "ascii" {
                return Err(error(
                    "actor_creation_encoding_unsupported",
                    "The experimental actor creation preview currently accepts ASCII only.",
                ));
            }
            validate_actor_creation_linkage(
                context.proposal,
                new_actor_id,
                ActorCreationLinkage {
                    name: &name,
                    title: &title,
                    class_id,
                    initial_level,
                    final_level,
                    parameter_curves: parameter_curves.as_ref(),
                    initial_equipment,
                    skill_learnings: skill_learnings.as_deref(),
                    battler_animation_id,
                    character_graphic: character_graphic.as_ref(),
                    face_graphic: face_graphic.as_ref(),
                },
            )?;
            let existing_actor_count = database_actor_record_count(context.source_lmu)?;
            let planned = append_database_actor(
                context.source_lmu,
                &NewDatabaseActor {
                    id: new_actor_id,
                    name: &name,
                    title: &title,
                    class_id,
                    initial_level,
                    final_level,
                    parameter_curves: parameter_curves.as_ref(),
                    initial_equipment: initial_equipment.as_ref(),
                    skill_learnings: skill_learnings.as_deref(),
                    battler_animation_id,
                    character_graphic: character_graphic.as_ref().map(|graphic| {
                        DatabaseActorGraphic {
                            name: &graphic.name,
                            index: graphic.index,
                        }
                    }),
                    face_graphic: face_graphic.as_ref().map(|graphic| DatabaseActorGraphic {
                        name: &graphic.name,
                        index: graphic.index,
                    }),
                },
            )?;
            let mut summary = json!({
                "operation": "database.actor.create",
                "new_actor_id": new_actor_id,
                "name": name,
                "title": title,
                "encoding": "ascii",
                "default_profile": "rpgmaker2003-steam-1.1.2.1-blank-actor-v1",
                "created_from_blank_defaults": parameter_curves.is_none() && initial_equipment.is_none() && skill_learnings.is_none() && battler_animation_id.is_none(),
                "existing_actor_count": existing_actor_count,
                "preservation_verified": true,
            });
            if let Some(class_id) = class_id {
                summary["class_id"] = json!(class_id);
            }
            if let (Some(initial), Some(final_level)) = (initial_level, final_level) {
                summary["initial_level"] = json!(initial);
                summary["final_level"] = json!(final_level);
            }
            if let Some(curves) = parameter_curves {
                summary["parameter_curves"] = json!(curves);
            }
            if let Some(equipment) = initial_equipment {
                summary["initial_equipment"] = json!(equipment);
            }
            if let Some(learnings) = skill_learnings {
                summary["skill_learnings"] = json!(learnings);
            }
            if let Some(animation_id) = battler_animation_id {
                summary["battler_animation_id"] = json!(animation_id);
            }
            if let Some(graphic) = character_graphic {
                summary["character_graphic"] =
                    json!({"name": graphic.name, "index": graphic.index});
            }
            if let Some(graphic) = face_graphic {
                summary["face_graphic"] = json!({"name": graphic.name, "index": graphic.index});
            }
            (planned, summary)
        }
        ExecutableOperation::CreateSkill {
            new_skill_id,
            name,
            description,
            using_message1,
            using_message2,
            failure_message,
            skill_type,
            sp_type,
            sp_percent,
            sp_cost,
            scope,
            switch_id,
            animation_id,
            occasion_field,
            occasion_battle,
            physical_rate,
            magical_rate,
            variance,
            power,
            hit,
            affect_hp,
            affect_sp,
            affect_attack,
            affect_defense,
            affect_spirit,
            affect_agility,
            absorb_damage,
            ignore_defense,
            state_effects,
            attribute_effects,
            battler_animation_id,
            encoding,
        } => {
            if encoding != "ascii" {
                return Err(error(
                    "skill_creation_encoding_unsupported",
                    "The experimental skill creation preview currently accepts ASCII only.",
                ));
            }
            validate_skill_creation_linkage(
                context.proposal,
                new_skill_id,
                &name,
                skill_type,
                scope,
                sp_cost,
                animation_id,
                battler_animation_id,
            )?;
            let existing_skill_count = database_skill_record_count(context.source_lmu)?;
            let planned = append_database_skill(
                context.source_lmu,
                &NewDatabaseSkill {
                    id: new_skill_id,
                    name: &name,
                    description: &description,
                    using_message1: &using_message1,
                    using_message2: &using_message2,
                    failure_message,
                    skill_type,
                    sp_type,
                    sp_percent,
                    sp_cost,
                    scope,
                    switch_id,
                    animation_id,
                    occasion_field,
                    occasion_battle,
                    physical_rate,
                    magical_rate,
                    variance,
                    power,
                    hit,
                    affect_hp,
                    affect_sp,
                    affect_attack,
                    affect_defense,
                    affect_spirit,
                    affect_agility,
                    absorb_damage,
                    ignore_defense,
                    state_effects: state_effects.clone(),
                    attribute_effects: attribute_effects.clone(),
                    battler_animation_id,
                },
            )?;
            let mut summary = json!({
                "operation": "database.skill.create",
                "new_skill_id": new_skill_id,
                "name": name,
                "description": description,
                "using_message1": using_message1,
                "using_message2": using_message2,
                "failure_message": failure_message,
                "skill_type": skill_type,
                "sp_type": sp_type,
                "sp_percent": sp_percent,
                "sp_cost": sp_cost,
                "scope": scope,
                "switch_id": switch_id,
                "animation_id": animation_id,
                "occasion_field": occasion_field,
                "occasion_battle": occasion_battle,
                "physical_rate": physical_rate,
                "magical_rate": magical_rate,
                "variance": variance,
                "power": power,
                "hit": hit,
                "affect_hp": affect_hp,
                "affect_sp": affect_sp,
                "affect_attack": affect_attack,
                "affect_defense": affect_defense,
                "affect_spirit": affect_spirit,
                "affect_agility": affect_agility,
                "absorb_damage": absorb_damage,
                "ignore_defense": ignore_defense,
                "encoding": "ascii",
                "default_profile": "rpgmaker2003-steam-1.1.2.1-skill-v1",
                "existing_skill_count": existing_skill_count,
                "preservation_verified": true,
            });
            if !state_effects.is_empty() {
                summary["state_effects"] = json!(state_effects);
            }
            if !attribute_effects.is_empty() {
                summary["attribute_effects"] = json!(attribute_effects);
            }
            if let Some(battler_animation_id) = battler_animation_id {
                summary["battler_animation_id"] = json!(battler_animation_id);
            }
            (planned, summary)
        }
        ExecutableOperation::CreateItem(op) => {
            validate_item_creation_linkage(context.proposal, &op)?;
            if op.encoding == "windows-1252" {
                validate_encoding_evidence_linkage(context)?;
            }
            let name_bytes = encode_item_text_bytes(
                &op.name,
                &op.encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            let description_bytes = encode_item_text_bytes(
                &op.description,
                &op.encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            let existing_item_count = database_item_record_count(context.source_lmu)?;
            let new_item = build_new_database_item(&op, &name_bytes, &description_bytes);
            let planned = append_database_item(context.source_lmu, &new_item)?;
            let mut summary = json!({
                "operation": "database.item.create",
                "new_item_id": op.new_item_id,
                "item_type": op.kind.item_type_str(),
                "name": op.name,
                "description": op.description,
                "price": op.price,
                "encoding": op.encoding,
                "default_profile": ITEM_DEFAULT_PROFILE,
                "existing_item_count": existing_item_count,
                "preservation_verified": true,
            });
            if let ItemKindPayload::Medicine {
                uses,
                entire_party,
                recover_hp_rate,
                recover_hp,
                recover_sp_rate,
                recover_sp,
                occasion_field,
                ko_only,
                cured_state_ids,
                usable_actor_ids,
                usable_class_ids,
            } = &op.kind
            {
                summary["uses"] = json!(uses);
                summary["entire_party"] = json!(entire_party);
                summary["recover_hp_rate"] = json!(recover_hp_rate);
                summary["recover_hp"] = json!(recover_hp);
                summary["recover_sp_rate"] = json!(recover_sp_rate);
                summary["recover_sp"] = json!(recover_sp);
                summary["occasion_field"] = json!(occasion_field);
                summary["ko_only"] = json!(ko_only);
                summary["cured_state_ids"] = json!(cured_state_ids);
                if let Some(actors) = usable_actor_ids {
                    summary["usable_actor_ids"] = json!(actors);
                }
                if let Some(classes) = usable_class_ids {
                    summary["usable_class_ids"] = json!(classes);
                }
            } else if let ItemKindPayload::Weapon {
                atk,
                def,
                spi,
                agi,
                two_handed,
                sp_cost,
                hit,
                critical_hit,
                animation_id,
                preemptive,
                dual_attack,
                attack_all,
                ignore_evasion,
                cursed,
                use_skill,
                skill_id,
                state_chance,
                state_ids,
                attribute_ids,
                usable_actor_ids,
                usable_class_ids,
                weapon_animation,
                ranged_trajectory,
                ranged_target,
            } = &op.kind
            {
                summary["atk"] = json!(atk);
                summary["def"] = json!(def);
                summary["spi"] = json!(spi);
                summary["agi"] = json!(agi);
                summary["two_handed"] = json!(two_handed);
                summary["sp_cost"] = json!(sp_cost);
                summary["hit"] = json!(hit);
                summary["critical_hit"] = json!(critical_hit);
                summary["animation_id"] = json!(animation_id);
                summary["preemptive"] = json!(preemptive);
                summary["dual_attack"] = json!(dual_attack);
                summary["attack_all"] = json!(attack_all);
                summary["ignore_evasion"] = json!(ignore_evasion);
                summary["cursed"] = json!(cursed);
                summary["use_skill"] = json!(use_skill);
                summary["skill_id"] = json!(skill_id);
                summary["state_chance"] = json!(state_chance);
                summary["state_ids"] = json!(state_ids);
                summary["attribute_ids"] = json!(attribute_ids);
                summary["usable_actor_ids"] = json!(usable_actor_ids);
                summary["usable_class_ids"] = json!(usable_class_ids);
                if let Some(wanim) = weapon_animation {
                    summary["weapon_animation"] = json!(wanim);
                }
                summary["ranged_trajectory"] = json!(ranged_trajectory);
                summary["ranged_target"] = json!(ranged_target);
            } else if let Some((_, fields)) = op.kind.protective_parts() {
                summary["atk"] = json!(fields.atk);
                summary["def"] = json!(fields.def);
                summary["spi"] = json!(fields.spi);
                summary["agi"] = json!(fields.agi);
                summary["prevent_critical"] = json!(fields.prevent_critical);
                summary["raise_evasion"] = json!(fields.raise_evasion);
                summary["half_sp_cost"] = json!(fields.half_sp_cost);
                summary["no_terrain_damage"] = json!(fields.no_terrain_damage);
                summary["cursed"] = json!(fields.cursed);
                summary["use_skill"] = json!(fields.use_skill);
                summary["skill_id"] = json!(fields.skill_id);
                summary["state_chance"] = json!(fields.state_chance);
                summary["reverse_state_effect"] = json!(fields.reverse_state_effect);
                summary["state_ids"] = json!(fields.state_ids);
                summary["attribute_ids"] = json!(fields.attribute_ids);
                summary["usable_actor_ids"] = json!(fields.usable_actor_ids);
                summary["usable_class_ids"] = json!(fields.usable_class_ids);
            } else if let ItemKindPayload::Book {
                uses,
                skill_id,
                usable_actor_ids,
                usable_class_ids,
            } = &op.kind
            {
                summary["uses"] = json!(uses);
                summary["skill_id"] = json!(skill_id);
                summary["usable_actor_ids"] = json!(usable_actor_ids);
                summary["usable_class_ids"] = json!(usable_class_ids);
            } else if let ItemKindPayload::Special {
                uses,
                using_message,
                skill_id,
                usable_actor_ids,
                usable_class_ids,
            } = &op.kind
            {
                summary["uses"] = json!(uses);
                summary["using_message"] = json!(using_message);
                summary["skill_id"] = json!(skill_id);
                summary["usable_actor_ids"] = json!(usable_actor_ids);
                summary["usable_class_ids"] = json!(usable_class_ids);
            } else if let ItemKindPayload::Switch {
                uses,
                switch_id,
                occasion_field,
                occasion_battle,
            } = &op.kind
            {
                summary["uses"] = json!(uses);
                summary["switch_id"] = json!(switch_id);
                summary["occasion_field"] = json!(occasion_field);
                summary["occasion_battle"] = json!(occasion_battle);
            } else if let ItemKindPayload::Material {
                uses,
                max_hp_points,
                max_sp_points,
                atk_points2,
                def_points2,
                spi_points2,
                agi_points2,
                usable_actor_ids,
                usable_class_ids,
            } = &op.kind
            {
                summary["uses"] = json!(uses);
                summary["max_hp_points"] = json!(max_hp_points);
                summary["max_sp_points"] = json!(max_sp_points);
                summary["atk_points2"] = json!(atk_points2);
                summary["def_points2"] = json!(def_points2);
                summary["spi_points2"] = json!(spi_points2);
                summary["agi_points2"] = json!(agi_points2);
                summary["usable_actor_ids"] = json!(usable_actor_ids);
                summary["usable_class_ids"] = json!(usable_class_ids);
            }
            (planned, summary)
        }
        ExecutableOperation::CreateState(op) => {
            validate_state_creation_linkage(context.proposal, &op)?;
            let encode_field = |val: &str| {
                encode_item_text_bytes(
                    val,
                    &op.encoding,
                    context.effective_encoding,
                    context.effective_encoding_source,
                )
            };
            let name_bytes = encode_field(&op.name)?;
            let msg_actor = encode_field(&op.message_actor)?;
            let msg_enemy = encode_field(&op.message_enemy)?;
            let msg_already = encode_field(&op.message_already)?;
            let msg_affected = encode_field(&op.message_affected)?;
            let msg_recovery = encode_field(&op.message_recovery)?;
            let existing_state_count = database_state_record_count(context.source_lmu)?;
            let new_state = build_new_database_state(
                &op,
                &name_bytes,
                &msg_actor,
                &msg_enemy,
                &msg_already,
                &msg_affected,
                &msg_recovery,
            );
            let planned = append_database_state(context.source_lmu, &new_state)?;
            let mut summary = serde_json::to_value(&op).map_err(|_| {
                error(
                    "state_serialization_failed",
                    "Failed to serialize state summary.",
                )
            })?;
            if let Some(obj) = summary.as_object_mut() {
                obj.insert("operation".to_owned(), json!("database.state.create"));
                obj.insert("default_profile".to_owned(), json!(STATE_DEFAULT_PROFILE));
                obj.insert(
                    "existing_state_count".to_owned(),
                    json!(existing_state_count),
                );
                obj.insert("preservation_verified".to_owned(), json!(true));
            }
            (planned, summary)
        }
        ExecutableOperation::CreateAttribute(op) => {
            validate_attribute_creation_linkage(context.proposal, &op)?;
            let name_bytes = encode_item_text_bytes(
                &op.name,
                &op.encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            let existing_attribute_count = database_attribute_record_count(context.source_lmu)?;
            let new_attr = build_new_database_attribute(&op, &name_bytes);
            let planned = append_database_attribute(context.source_lmu, &new_attr)?;
            let mut summary = serde_json::to_value(&op).map_err(|_| {
                error(
                    "attribute_serialization_failed",
                    "Failed to serialize attribute summary.",
                )
            })?;
            if let Some(obj) = summary.as_object_mut() {
                obj.insert("operation".to_owned(), json!("database.attribute.create"));
                obj.insert(
                    "default_profile".to_owned(),
                    json!(ATTRIBUTE_DEFAULT_PROFILE),
                );
                obj.insert(
                    "existing_attribute_count".to_owned(),
                    json!(existing_attribute_count),
                );
                obj.insert("preservation_verified".to_owned(), json!(true));
            }
            (planned, summary)
        }
        ExecutableOperation::CreateClass(op) => {
            validate_class_creation_linkage(context.proposal, &op)?;
            let name_bytes = encode_item_text_bytes(
                &op.name,
                &op.encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            let existing_class_count = database_class_record_count(context.source_lmu)?;
            let new_class = build_new_database_class(&op, &name_bytes);
            let planned = append_database_class(context.source_lmu, &new_class)?;
            let mut summary = serde_json::to_value(&op).map_err(|_| {
                error(
                    "class_serialization_failed",
                    "Failed to serialize class summary.",
                )
            })?;
            if let Some(obj) = summary.as_object_mut() {
                obj.insert("operation".to_owned(), json!("database.class.create"));
                obj.insert("default_profile".to_owned(), json!(CLASS_DEFAULT_PROFILE));
                obj.insert(
                    "existing_class_count".to_owned(),
                    json!(existing_class_count),
                );
                obj.insert("preservation_verified".to_owned(), json!(true));
            }
            (planned, summary)
        }
        ExecutableOperation::CreateEnemy(op) => {
            validate_enemy_creation_linkage(context.proposal, &op)?;
            let name_bytes = encode_item_text_bytes(
                &op.name,
                &op.encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            let battler_name_bytes = encode_item_text_bytes(
                &op.battler_name,
                &op.encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            let existing_enemy_count = database_enemy_record_count(context.source_lmu)?;
            let mut actions_buf = Vec::new();
            let new_enemy =
                build_new_database_enemy(&op, &name_bytes, &battler_name_bytes, &mut actions_buf);
            let planned = append_database_enemy(context.source_lmu, &new_enemy)?;
            let mut summary = serde_json::to_value(&op).map_err(|_| {
                error(
                    "enemy_serialization_failed",
                    "Failed to serialize enemy summary.",
                )
            })?;
            if let Some(obj) = summary.as_object_mut() {
                obj.insert("operation".to_owned(), json!("database.enemy.create"));
                obj.insert("default_profile".to_owned(), json!(ENEMY_DEFAULT_PROFILE));
                obj.insert(
                    "existing_enemy_count".to_owned(),
                    json!(existing_enemy_count),
                );
                obj.insert("preservation_verified".to_owned(), json!(true));
            }
            (planned, summary)
        }
        ExecutableOperation::CreateTroop(op) => {
            validate_troop_creation_linkage(context.proposal, &op)?;
            let name_bytes = encode_item_text_bytes(
                &op.name,
                &op.encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            let existing_troop_count = database_troop_record_count(context.source_lmu)?;
            let mut members_buf = Vec::new();
            let mut pages_buf = Vec::new();
            let new_troop = build_new_database_troop(
                &op,
                &name_bytes,
                context.effective_encoding,
                context.effective_encoding_source,
                &mut members_buf,
                &mut pages_buf,
            )?;
            let planned = append_database_troop(context.source_lmu, &new_troop)?;
            let mut summary = serde_json::to_value(&op).map_err(|_| {
                error(
                    "troop_serialization_failed",
                    "Failed to serialize troop summary.",
                )
            })?;
            if let Some(obj) = summary.as_object_mut() {
                obj.insert("operation".to_owned(), json!("database.troop.create"));
                obj.insert("default_profile".to_owned(), json!(TROOP_DEFAULT_PROFILE));
                obj.insert(
                    "existing_troop_count".to_owned(),
                    json!(existing_troop_count),
                );
                obj.insert("preservation_verified".to_owned(), json!(true));
            }
            (planned, summary)
        }
        ExecutableOperation::ReplaceEventMessageLine {
            map_id,
            event_id,
            page_id,
            command_index,
            text,
            encoding,
        } => {
            validate_message_replacement_linkage(
                context.proposal,
                map_id,
                event_id,
                page_id,
                command_index,
                &text,
            )?;
            validate_command_index(command_index)?;
            let encoding_validation = validate_project_encoding_with_source(
                &text,
                &encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            validate_encoding_evidence_linkage(context)?;
            let planned = replace_event_message_line(
                context.source_lmu,
                event_id,
                page_id,
                command_index,
                &text,
                &encoding,
            )?;
            (
                planned,
                json!({
                    "operation": "event.message_line.replace",
                    "event_id": event_id,
                    "page_id": page_id,
                    "command_index": command_index,
                    "text": text,
                    "encoding": encoding,
                    "encoding_validation": encoding_validation,
                    "encoding_serialization": encoding_serialization_proof(
                        &encoding,
                        context,
                        encoding_validation,
                    ),
                }),
            )
        }
        ExecutableOperation::CreateNpcFromTemplate { .. } => {
            return Err(error(
                "npc_template_behavior_inheritance_unsupported",
                "Creating an NPC by cloning an existing event is disabled because the source pages and commands would carry unrequested behavior.",
            ));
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
            encoding,
        } => {
            let mut authored_text = String::with_capacity(name.len() + dialogue_text.len());
            authored_text.push_str(&name);
            authored_text.push_str(&dialogue_text);
            if let Some(pages) = &pages {
                for page in pages {
                    for command in &page.commands {
                        match command {
                            NpcCommand::ShowMessage { lines } => {
                                authored_text.extend(lines.iter().map(String::as_str));
                            }
                            NpcCommand::ShowChoices { choices, .. } => {
                                for choice in choices {
                                    authored_text.push_str(&choice.text);
                                    for branch_command in &choice.commands {
                                        match branch_command {
                                            crate::lcf_lossless::NpcChoiceCommand::ShowMessage { lines } => {
                                                authored_text.extend(lines.iter().map(String::as_str));
                                            }
                                        }
                                    }
                                }
                            }
                            NpcCommand::ActivateSwitch { .. }
                            | NpcCommand::ModifyVariable { .. } => {}
                        }
                    }
                }
            }
            let encoding_validation = validate_project_encoding_with_source(
                &authored_text,
                &encoding,
                context.effective_encoding,
                context.effective_encoding_source,
            )?;
            validate_encoding_evidence_linkage(context)?;
            let candidate = context.npc_candidate.ok_or_else(|| {
                error(
                    "npc_candidate_unverified",
                    "NPC byte planning requires a matching passability and occupancy plan from the authorized project snapshot.",
                )
            })?;
            validate_npc_candidate_linkage(
                candidate,
                NpcCandidateLinkage {
                    project_id: context.project_id,
                    project_revision: context.project_revision,
                    map_id,
                    event_id: new_event_id,
                    name: &name,
                    position: Position { x, y },
                    layer,
                    graphic: &graphic,
                    movement: pages
                        .as_ref()
                        .and_then(|pages| pages.first())
                        .map(|page| page.movement)
                        .unwrap_or(NpcMovement::Stationary),
                    movement_route: pages
                        .as_ref()
                        .and_then(|pages| pages.first())
                        .and_then(|page| page.movement_route.as_ref()),
                },
            )?;
            let npc_event = NewNpcEvent {
                id: new_event_id,
                name: &name,
                x,
                y,
                layer: npc_layer_code(layer),
                character_name: &graphic.filename,
                character_index: graphic.index,
                greeting: &dialogue_text,
            };
            let planned = if let Some(pages) = &pages {
                if let Some(proposal_pages) = context
                    .proposal
                    .get("proposal")
                    .and_then(|proposal| proposal.get("pages"))
                {
                    if proposal_pages
                        != &serde_json::to_value(pages).map_err(|_| {
                            error(
                                "proposal_serialization_failed",
                                "The proposed NPC pages could not be serialized.",
                            )
                        })?
                    {
                        return Err(error(
                            "npc_pages_mismatch",
                            "The executable NPC page commands must exactly match the reviewed proposal pages.",
                        ));
                    }
                } else {
                    return Err(error(
                        "npc_pages_missing_from_proposal",
                        "NPC page commands must be present in the reviewed proposal.",
                    ));
                }
                if context
                    .proposal
                    .get("proposal")
                    .and_then(|proposal| proposal.get("dialogue_text"))
                    .and_then(Value::as_str)
                    != Some(dialogue_text.as_str())
                {
                    return Err(error(
                        "npc_dialogue_mismatch",
                        "The executable NPC greeting must exactly match the reviewed proposal.",
                    ));
                }
                for page in pages {
                    match page.condition {
                        NpcPageCondition::SwitchOn { switch_id }
                            if !context
                                .available_switch_ids
                                .is_some_and(|ids| ids.contains(&switch_id)) =>
                        {
                            return Err(error(
                                "npc_switch_reference_missing",
                                "A page condition references a switch that does not exist in the project.",
                            ));
                        }
                        _ => {}
                    }
                    match page.condition {
                        NpcPageCondition::VariableCompare { variable_id, .. }
                        | NpcPageCondition::SwitchOnAndVariableCompare { variable_id, .. }
                            if !context
                                .available_variable_ids
                                .is_some_and(|ids| ids.contains(&variable_id)) =>
                        {
                            return Err(error(
                                "npc_variable_reference_missing",
                                "A page condition references a variable that does not exist in the project.",
                            ));
                        }
                        _ => {}
                    }
                    for command in &page.commands {
                        if let NpcCommand::ActivateSwitch { switch_id } = command
                            && !context
                                .available_switch_ids
                                .is_some_and(|ids| ids.contains(switch_id))
                        {
                            return Err(error(
                                "npc_switch_reference_missing",
                                "A page command references a switch that does not exist in the project.",
                            ));
                        }
                        if let NpcCommand::ModifyVariable { variable_id, .. } = command
                            && !context
                                .available_variable_ids
                                .is_some_and(|ids| ids.contains(variable_id))
                        {
                            return Err(error(
                                "npc_variable_reference_missing",
                                "A command references a variable that does not exist in the project.",
                            ));
                        }
                    }
                }
                let first_line = pages
                    .first()
                    .and_then(|page| page.commands.first())
                    .and_then(|command| match command {
                        NpcCommand::ShowMessage { lines } => lines.first().map(String::as_str),
                        NpcCommand::ActivateSwitch { .. }
                        | NpcCommand::ModifyVariable { .. }
                        | NpcCommand::ShowChoices { .. } => None,
                    });
                if first_line != Some(dialogue_text.as_str()) {
                    return Err(error(
                        "npc_dialogue_mismatch",
                        "dialogue_text must equal the first line of page 1 for proposal compatibility.",
                    ));
                }
                append_npc_event_with_pages(context.source_lmu, &npc_event, pages, &encoding)?
            } else {
                append_npc_event(context.source_lmu, &npc_event, &encoding)?
            };
            let runtime_state = json!({
                "switches": runtime_state.switches,
                "variables": runtime_state.variables,
                "items": runtime_state.items,
                "actors": runtime_state.actors,
            });
            (
                planned,
                json!({
                    "operation": "event.npc.create",
                    "map_id": map_id,
                    "new_event_id": new_event_id,
                    "name": name,
                    "position": { "x": x, "y": y },
                    "layer": layer,
                    "origin": origin,
                    "runtime_state": runtime_state,
                    "graphic": graphic,
                    "dialogue_text": dialogue_text,
                    "pages": pages,
                    "encoding": encoding,
                    "encoding_validation": encoding_validation,
                    "encoding_serialization": encoding_serialization_proof(
                        &encoding,
                        context,
                        encoding_validation,
                    ),
                    "passability": candidate.passability,
                    "preservation": candidate.preservation,
                }),
            )
        }
    };
    let before_sha256 = sha256(context.source_lmu);
    let after_sha256 = sha256(&planned_bytes);
    let diff = binary_diff_summary(context.source_lmu, &planned_bytes);
    Ok(ChangePreview {
        project_id: change_set.project_id,
        project_revision: change_set.project_revision,
        proposal_sha256,
        source_file: context.source_file.to_string(),
        operation: operation_summary,
        before_sha256,
        after_sha256,
        diff,
        readback_status: "structural_pass",
        staging_status: "not_staged",
        write_applied: false,
        human_approval_required: true,
        planned_bytes,
    })
}

pub fn target_map_id(change_set_json: &[u8]) -> Result<u32, ChangeSetError> {
    if change_set_json.len() > MAX_CHANGESET_BYTES {
        return Err(error(
            "changeset_too_large",
            "The ChangeSet exceeds the 64 KiB experimental limit.",
        ));
    }
    let change_set: ChangeSet = serde_json::from_slice(change_set_json).map_err(|_| {
        error(
            "changeset_invalid",
            "The ChangeSet does not match the executable contract.",
        )
    })?;
    if change_set.operations.len() != MAX_CHANGESET_OPERATIONS {
        return Err(error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        ));
    }
    match change_set.operations.into_iter().next() {
        Some(
            ExecutableOperation::ReplaceActorName { .. }
            | ExecutableOperation::ReplaceActorBattlerGraphic { .. }
            | ExecutableOperation::ReplaceActorBattlerAnimation { .. }
            | ExecutableOperation::ReplaceItemWeaponAnimationId { .. }
            | ExecutableOperation::ReplaceBattlerAnimationPoseGraphic { .. }
            | ExecutableOperation::ReplaceEnemyBattlerHue { .. }
            | ExecutableOperation::ReplaceBattlerAnimationSpeed { .. }
            | ExecutableOperation::ReplaceAnimationTimingScalar { .. }
            | ExecutableOperation::ReplaceAnimationCellScalar { .. }
            | ExecutableOperation::ReplaceAnimationFrameSequence { .. }
            | ExecutableOperation::CreateActor { .. }
            | ExecutableOperation::CreateSkill { .. }
            | ExecutableOperation::CreateItem(_)
            | ExecutableOperation::CreateState(_)
            | ExecutableOperation::CreateAttribute(_)
            | ExecutableOperation::CreateClass(_)
            | ExecutableOperation::CreateEnemy(_)
            | ExecutableOperation::CreateTroop(_),
        ) => Err(error(
            "operation_target_not_map",
            "The database operation targets RPG_RT.ldb, not a map.",
        )),
        Some(ExecutableOperation::ReplaceEventMessageLine { map_id, .. })
        | Some(ExecutableOperation::CreateNpcFromTemplate { map_id, .. })
        | Some(ExecutableOperation::CreateNpc { map_id, .. }) => Ok(map_id),
        None => Err(error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        )),
    }
}

fn validate_actor_battler_graphic_linkage(
    proposal: &Value,
    actor_id: u32,
    expected_name: &str,
    expected_index: u8,
    replacement_name: &str,
    replacement_index: u8,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let expected_graphic = json!({"name": expected_name, "index": expected_index});
    let replacement_graphic = json!({"name": replacement_name, "index": replacement_index});
    let expected_resources = [replacement_name];
    let resource_references_match = payload
        .and_then(|value| value.get("resource_references"))
        .and_then(Value::as_array)
        .is_some_and(|resources| {
            resources.len() == expected_resources.len()
                && resources
                    .iter()
                    .zip(expected_resources)
                    .all(|(resource, expected)| resource.as_str() == Some(expected))
        });
    if proposal.get("kind").and_then(Value::as_str) != Some("actor_battler_graphic")
        || payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            != Some("replace")
        || payload
            .and_then(|value| value.get("actor_id"))
            .and_then(Value::as_u64)
            != Some(u64::from(actor_id))
        || payload.and_then(|value| value.get("expected_character_graphic"))
            != Some(&expected_graphic)
        || payload.and_then(|value| value.get("replacement_character_graphic"))
            != Some(&replacement_graphic)
        || !resource_references_match
    {
        return Err(error(
            "actor_battler_graphic_proposal_mismatch",
            "Actor ID, graphics and replacement resource must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_battler_pose_graphic_linkage(
    proposal: &Value,
    battler_animation_id: u32,
    pose_id: u32,
    expected_name: &str,
    expected_index: u8,
    replacement_name: &str,
    replacement_index: u8,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let expected_graphic = json!({"name": expected_name, "index": expected_index});
    let replacement_graphic = json!({"name": replacement_name, "index": replacement_index});
    let resource_matches = payload
        .and_then(|value| value.get("resource_references"))
        .and_then(Value::as_array)
        .is_some_and(|resources| {
            resources.len() == 1 && resources[0].as_str() == Some(replacement_name)
        });
    if proposal.get("kind").and_then(Value::as_str) != Some("battler_pose_graphic")
        || payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            != Some("replace")
        || payload
            .and_then(|value| value.get("battler_animation_id"))
            .and_then(Value::as_u64)
            != Some(u64::from(battler_animation_id))
        || payload
            .and_then(|value| value.get("pose_id"))
            .and_then(Value::as_u64)
            != Some(u64::from(pose_id))
        || payload.and_then(|value| value.get("expected_battler_graphic"))
            != Some(&expected_graphic)
        || payload.and_then(|value| value.get("replacement_battler_graphic"))
            != Some(&replacement_graphic)
        || !resource_matches
    {
        return Err(error(
            "battler_pose_graphic_proposal_mismatch",
            "Battler animation, pose, graphics and replacement resource must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_actor_battler_animation_linkage(
    proposal: &Value,
    actor_id: u32,
    expected_battler_animation_id: u32,
    replacement_battler_animation_id: u32,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("actor_battler_animation")
        && payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            == Some("replace")
        && payload
            .and_then(|value| value.get("actor_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(actor_id))
        && payload
            .and_then(|value| value.get("expected_battler_animation_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(expected_battler_animation_id))
        && payload
            .and_then(|value| value.get("replacement_battler_animation_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(replacement_battler_animation_id));
    if !matches {
        return Err(error(
            "actor_battler_animation_proposal_mismatch",
            "The actor and battler-animation IDs must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_item_weapon_animation_linkage(
    proposal: &Value,
    item_id: u32,
    expected_weapon_animation_id: i32,
    replacement_weapon_animation_id: i32,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("item_weapon_animation")
        && payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            == Some("replace_weapon_animation")
        && payload
            .and_then(|value| value.get("target_item_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(item_id))
        && payload
            .and_then(|value| value.get("expected_weapon_animation_id"))
            .and_then(Value::as_i64)
            == Some(i64::from(expected_weapon_animation_id))
        && payload
            .and_then(|value| value.get("replacement_weapon_animation_id"))
            .and_then(Value::as_i64)
            == Some(i64::from(replacement_weapon_animation_id));
    if !matches {
        return Err(error(
            "item_weapon_animation_proposal_mismatch",
            "The weapon item and selected animation IDs must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_enemy_battler_hue_replacement_linkage(
    proposal: &Value,
    enemy_id: u32,
    expected_hue: u16,
    replacement_hue: u16,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("enemy_battler_hue")
        && payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            == Some("replace_scalar")
        && payload
            .and_then(|value| value.get("enemy_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(enemy_id))
        && payload
            .and_then(|value| value.get("expected_hue"))
            .and_then(Value::as_u64)
            == Some(u64::from(expected_hue))
        && payload
            .and_then(|value| value.get("replacement_hue"))
            .and_then(Value::as_u64)
            == Some(u64::from(replacement_hue));
    if !matches {
        return Err(error(
            "enemy_battler_hue_proposal_mismatch",
            "Enemy ID and hue values must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_battler_animation_speed_linkage(
    proposal: &Value,
    battler_animation_id: u32,
    expected_speed: i32,
    replacement_speed: i32,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("battler_animation_speed")
        && payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            == Some("replace_scalar")
        && payload
            .and_then(|value| value.get("battler_animation_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(battler_animation_id))
        && payload
            .and_then(|value| value.get("expected_speed"))
            .and_then(Value::as_i64)
            == Some(i64::from(expected_speed))
        && payload
            .and_then(|value| value.get("replacement_speed"))
            .and_then(Value::as_i64)
            == Some(i64::from(replacement_speed));
    if !matches {
        return Err(error(
            "battler_animation_speed_proposal_mismatch",
            "Battler animation ID and speed values must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_animation_timing_replacement_linkage(
    proposal: &Value,
    animation_id: u32,
    timing_id: u32,
    field: AnimationTimingScalar,
    expected_value: i32,
    replacement_value: i32,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("animation_timing")
        && payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            == Some("replace_scalar")
        && payload
            .and_then(|value| value.get("animation_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(animation_id))
        && payload
            .and_then(|value| value.get("timing_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(timing_id))
        && payload
            .and_then(|value| value.get("field"))
            .and_then(Value::as_str)
            == Some(field.proposal_name())
        && payload
            .and_then(|value| value.get("expected_value"))
            .and_then(Value::as_i64)
            == Some(i64::from(expected_value))
        && payload
            .and_then(|value| value.get("replacement_value"))
            .and_then(Value::as_i64)
            == Some(i64::from(replacement_value));
    if !matches {
        return Err(error(
            "animation_timing_proposal_mismatch",
            "The animation timing field and values must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_animation_cell_replacement_linkage(
    proposal: &Value,
    animation_id: u32,
    frame_id: u32,
    cell_id: u32,
    field: AnimationCellScalar,
    expected_value: i32,
    replacement_value: i32,
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("animation_cell")
        && payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            == Some("replace_scalar")
        && payload
            .and_then(|value| value.get("animation_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(animation_id))
        && payload
            .and_then(|value| value.get("frame_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(frame_id))
        && payload
            .and_then(|value| value.get("cell_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(cell_id))
        && payload
            .and_then(|value| value.get("field"))
            .and_then(Value::as_str)
            == Some(field.field_name())
        && payload
            .and_then(|value| value.get("expected_value"))
            .and_then(Value::as_i64)
            == Some(i64::from(expected_value))
        && payload
            .and_then(|value| value.get("replacement_value"))
            .and_then(Value::as_i64)
            == Some(i64::from(replacement_value));
    if !matches {
        return Err(error(
            "animation_cell_proposal_mismatch",
            "The animation cell field and values must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

fn validate_animation_frame_sequence_linkage(
    proposal: &Value,
    animation_id: u32,
    expected_frame_ids: &[u32],
    replacement_frame_ids: &[u32],
) -> Result<(), ChangeSetError> {
    let payload = proposal.get("proposal");
    let expected = serde_json::to_value(expected_frame_ids).ok();
    let replacement = serde_json::to_value(replacement_frame_ids).ok();
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("animation_frame_sequence")
        && payload
            .and_then(|value| value.get("action"))
            .and_then(Value::as_str)
            == Some("replace_sequence")
        && payload
            .and_then(|value| value.get("animation_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(animation_id))
        && payload.and_then(|value| value.get("expected_frame_ids")) == expected.as_ref()
        && payload.and_then(|value| value.get("replacement_frame_ids")) == replacement.as_ref();
    if !matches {
        return Err(error(
            "animation_frame_sequence_proposal_mismatch",
            "Animation ID and frame sequences must match the reviewed proposal exactly.",
        ));
    }
    Ok(())
}

pub fn proposal_sha256(proposal: &Value) -> Result<String, ChangeSetError> {
    let bytes = serde_json::to_vec(proposal).map_err(|_| {
        error(
            "proposal_serialization_failed",
            "The proposal could not be serialized for ChangeSet binding.",
        )
    })?;
    Ok(sha256(&bytes))
}

#[cfg(test)]
mod tests {
    use super::preview::validate_project_encoding;
    use super::*;
    use crate::lcf_lossless::tests::{fixture_lmu_for_changeset, ldb_fixture};
    use serde_json::json;
    use std::collections::BTreeSet;

    fn proposal() -> Value {
        json!({
            "contract_version": "1.0",
            "kind": "event",
            "title": "Dialog line change",
            "proposal": {
                "map_id": 1,
                "target_event_id": 7,
                "target_page_id": 1,
                "target_command_index": 1,
                "dialogue_text": "Bem-vindo.",
            }
        })
    }

    fn change_set(proposal: &Value) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "project_revision": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "proposal_sha256": proposal_sha256(proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "event.message_line.replace",
                "map_id": 1,
                "event_id": 7,
                "page_id": 1,
                "command_index": 1,
                "text": "Bem-vindo.",
                "encoding": "windows-1252",
            }],
        }))
        .unwrap()
    }

    fn npc_candidate() -> NpcCandidatePlan {
        NpcCandidatePlan {
            contract_version: "1.0",
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                .to_owned(),
            project_revision:
                "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_owned(),
            candidate: crate::npc_authoring::NpcEventCandidate {
                map_id: 1,
                id: 8,
                name: "Comerciante".to_owned(),
                position: Position { x: 4, y: 5 },
                pages: vec![crate::npc_authoring::NpcPageCandidate {
                    id: 1,
                    condition: "unconditional",
                    movement: "stationary",
                    movement_route: None,
                    trigger: "action",
                    layer: NpcLayer::Same,
                    graphic: Some(NpcGraphicReference {
                        filename: "People2".to_owned(),
                        index: 3,
                    }),
                    interaction: crate::npc_authoring::NpcInteractionPlan::NoCommands,
                }],
            },
            passability: crate::npc_authoring::NpcPassabilityEvidence {
                status: "PASSABLE".to_owned(),
                occupancy: "PASSABLE".to_owned(),
                entry: "PASSABLE".to_owned(),
                interaction_access: "PASSABLE".to_owned(),
                reachable_interaction_position: Some(Position { x: 4, y: 4 }),
                route: None,
            },
            preservation: crate::npc_authoring::NpcPreservationEvidence {
                existing_event_count: 1,
                before_events_sha256: "sha256:events".to_owned(),
                after_events_sha256: "sha256:events".to_owned(),
                preservation_verified: true,
            },
            output_scope: "memory_only",
            lcf_bytes_created: false,
            write_applied: false,
            human_review_required: true,
        }
    }

    fn npc_proposal() -> Value {
        json!({
            "contract_version": "1.0",
            "project_id": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "project_revision": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "kind": "npc",
            "proposal": {
                "map_id": 1,
                "new_event_id": 8,
                "name": "Comerciante",
                "x": 4,
                "y": 5,
                "layer": "same",
                "origin": { "x": 4, "y": 4 },
                "runtime_state": {
                    "switches": {}, "variables": {}, "items": {}, "actors": {}
                },
                "graphic": { "filename": "People2", "index": 3 },
                "dialogue_text": "Olá, viajante!"
            }
        })
    }

    fn npc_change_set(proposal: &Value) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "project_revision": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "proposal_sha256": proposal_sha256(proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "event.npc.create",
                "map_id": 1,
                "new_event_id": 8,
                "name": "Comerciante",
                "x": 4,
                "y": 5,
                "layer": "same",
                "origin": { "x": 4, "y": 4 },
                "runtime_state": {},
                "graphic": { "filename": "People2", "index": 3 },
                "dialogue_text": "Olá, viajante!",
                "encoding": "windows-1252"
            }]
        }))
        .unwrap()
    }

    fn event_fingerprints(bytes: &[u8], event_id: u32) -> Vec<(String, u32, usize, String)> {
        crate::lcf_audit::audit_bytes(bytes)
            .chunks
            .into_iter()
            .filter(|chunk| {
                chunk
                    .logical_path
                    .starts_with(&format!("Map.events[id={event_id}]."))
            })
            .map(|chunk| {
                (
                    chunk.logical_path,
                    chunk.id,
                    chunk.size,
                    chunk.payload_sha256,
                )
            })
            .collect()
    }

    fn planning_context<'a>(proposal: &'a Value, source_lmu: &'a [u8]) -> ChangeSetContext<'a> {
        ChangeSetContext {
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            project_revision: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            proposal,
            map_id: 1,
            source_file: "Map0001.lmu",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        }
    }

    #[test]
    fn actor_name_changeset_plans_only_with_revision_bound_encoding_and_exact_proposal() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "character",
            "proposal": {
                "name": "Explorador Q",
                "target_actor_id": 1,
                "current_name": "Brian",
                "base_actor_id": 1,
                "role": "QA only",
                "attributes": {}
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.actor_name.replace",
                "actor_id": 1,
                "expected_name": "Brian",
                "name": "Explorador Q",
                "encoding": "windows-1252"
            }]
        }))
        .unwrap();
        let ldb = ldb_fixture(1, b"Brian");
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: Some("windows-1252"),
            effective_encoding_source: "editor_runtime_evidence",
            encoding_evidence_sha256: Some(
                "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            ),
            source_lmu: &ldb,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };

        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.actor_name.replace"
        );
        assert_eq!(
            preview.operation["encoding_serialization"]["evidence_sha256"],
            context.encoding_evidence_sha256.unwrap()
        );
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);
        assert_eq!(
            crate::lcf_audit::audit_bytes(&preview.planned_bytes).status,
            "ok"
        );

        let mut stale_proposal = proposal.clone();
        stale_proposal["proposal"]["current_name"] = json!("Other");
        let stale_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&stale_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.actor_name.replace",
                "actor_id": 1,
                "expected_name": "Brian",
                "name": "Explorador Q",
                "encoding": "windows-1252"
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &stale_change_set,
                &ChangeSetContext {
                    proposal: &stale_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "actor_name_proposal_mismatch"
        );
    }

    #[test]
    fn animation_cell_scalar_changeset_is_bound_to_exact_proposal_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "animation_cell",
            "proposal": {
                "action": "replace_scalar",
                "animation_id": 1,
                "frame_id": 1,
                "cell_id": 1,
                "field": "x",
                "expected_value": 10,
                "replacement_value": 300
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.animation.cell.scalar.replace",
                "animation_id": 1,
                "frame_id": 1,
                "cell_id": 1,
                "field": "x",
                "expected_value": 10,
                "replacement_value": 300
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_animation_fixture();
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };

        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.animation.cell.scalar.replace"
        );
        assert_eq!(preview.operation["preservation_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);
        assert_eq!(
            crate::lcf_audit::audit_bytes(&preview.planned_bytes).status,
            "ok"
        );

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_value"] = json!(301);
        let mismatched_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.animation.cell.scalar.replace",
                "animation_id": 1,
                "frame_id": 1,
                "cell_id": 1,
                "field": "x",
                "expected_value": 10,
                "replacement_value": 300
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatched_change_set,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "animation_cell_proposal_mismatch"
        );
    }

    #[test]
    fn animation_frame_sequence_changeset_is_bound_to_exact_order_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "animation_frame_sequence",
            "proposal": {
                "action": "replace_sequence",
                "animation_id": 1,
                "expected_frame_ids": [1, 2],
                "replacement_frame_ids": [2, 1]
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.animation.frame.sequence.replace",
                "animation_id": 1,
                "expected_frame_ids": [1, 2],
                "replacement_frame_ids": [2, 1]
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_animation_fixture();
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(
            preview.operation["operation"],
            "database.animation.frame.sequence.replace"
        );
        assert_eq!(preview.operation["preservation_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);
        assert_eq!(
            crate::lcf_audit::audit_bytes(&preview.planned_bytes).status,
            "ok"
        );

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_frame_ids"] = json!([1, 2]);
        let mismatched = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.animation.frame.sequence.replace",
                "animation_id": 1,
                "expected_frame_ids": [1, 2],
                "replacement_frame_ids": [2, 1]
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatched,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "animation_frame_sequence_proposal_mismatch"
        );
    }

    #[test]
    fn animation_timing_scalar_changeset_is_bound_and_plans_nested_sound_field() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "animation_timing",
            "proposal": {
                "action": "replace_scalar",
                "animation_id": 1,
                "timing_id": 1,
                "field": "sound_volume",
                "expected_value": 80,
                "replacement_value": 200
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.animation.timing.scalar.replace",
                "animation_id": 1,
                "timing_id": 1,
                "field": "sound_volume",
                "expected_value": 80,
                "replacement_value": 200
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_animation_fixture();
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(
            preview.operation["operation"],
            "database.animation.timing.scalar.replace"
        );
        assert_eq!(preview.operation["field"], "sound_volume");
        assert_eq!(preview.operation["readback_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert_eq!(
            crate::lcf_audit::audit_bytes(&preview.planned_bytes).status,
            "ok"
        );
    }

    #[test]
    fn enemy_battler_hue_changeset_is_bound_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "enemy_battler_hue",
            "proposal": {
                "action": "replace_scalar",
                "enemy_id": 1,
                "expected_hue": 17,
                "replacement_hue": 240
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.enemy.battler_hue.replace",
                "enemy_id": 1,
                "expected_hue": 17,
                "replacement_hue": 240
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_enemy_fixture(1, 17);
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.enemy.battler_hue.replace"
        );
        assert_eq!(preview.operation["readback_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_hue"] = json!(241);
        let mismatch_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.enemy.battler_hue.replace",
                "enemy_id": 1,
                "expected_hue": 17,
                "replacement_hue": 240
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatch_change_set,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "enemy_battler_hue_proposal_mismatch"
        );
    }

    #[test]
    fn battler_animation_speed_changeset_is_bound_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "battler_animation_speed",
            "proposal": {
                "action": "replace_scalar",
                "battler_animation_id": 1,
                "expected_speed": 20,
                "replacement_speed": 8
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.battler_animation.speed.replace",
                "battler_animation_id": 1,
                "expected_speed": 20,
                "replacement_speed": 8
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_battler_animation_fixture(1, 20);
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.battler_animation.speed.replace"
        );
        assert_eq!(preview.operation["readback_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_speed"] = json!(14);
        let mismatch_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.battler_animation.speed.replace",
                "battler_animation_id": 1,
                "expected_speed": 20,
                "replacement_speed": 8
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatch_change_set,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "battler_animation_speed_proposal_mismatch"
        );
    }

    #[test]
    fn actor_battler_graphic_changeset_is_proposal_bound_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "actor_battler_graphic",
            "proposal": {
                "action": "replace",
                "actor_id": 2,
                "expected_character_graphic": {"name": "People2", "index": 3},
                "replacement_character_graphic": {"name": "Actor4", "index": 6},
                "resource_references": ["Actor4"]
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.actor.battler_graphic.replace",
                "actor_id": 2,
                "expected_character_name": "People2",
                "expected_character_index": 3,
                "replacement_character_name": "Actor4",
                "replacement_character_index": 6
            }]
        }))
        .unwrap();
        let base = crate::lcf_lossless::tests::ldb_fixture(1, b"Brian");
        let source = append_database_actor(
            &base,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: Some(DatabaseActorGraphic {
                    name: "People2",
                    index: 3,
                }),
                face_graphic: None,
            },
        )
        .unwrap();
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.actor.battler_graphic.replace"
        );
        assert_eq!(preview.operation["readback_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_character_graphic"]["index"] = json!(5);
        let mismatched_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.actor.battler_graphic.replace",
                "actor_id": 2,
                "expected_character_name": "People2",
                "expected_character_index": 3,
                "replacement_character_name": "Actor4",
                "replacement_character_index": 6
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatched_change_set,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "actor_battler_graphic_proposal_mismatch"
        );
    }

    #[test]
    fn actor_battler_animation_changeset_is_proposal_bound_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "actor_battler_animation",
            "proposal": {
                "action": "replace",
                "actor_id": 1,
                "expected_battler_animation_id": 2,
                "replacement_battler_animation_id": 3
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.actor.battler_animation.replace",
                "actor_id": 1,
                "expected_battler_animation_id": 2,
                "replacement_battler_animation_id": 3
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_actor_battler_animation_fixture(1, 2);
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.actor.battler_animation.replace"
        );
        assert_eq!(preview.operation["readback_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);
        assert_eq!(
            preview.planned_bytes,
            replace_actor_battler_animation(&source, 1, 2, 3).unwrap()
        );

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_battler_animation_id"] = json!(4);
        let mismatch_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.actor.battler_animation.replace",
                "actor_id": 1,
                "expected_battler_animation_id": 2,
                "replacement_battler_animation_id": 3
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatch_change_set,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "actor_battler_animation_proposal_mismatch"
        );
    }

    #[test]
    fn item_weapon_animation_changeset_is_proposal_bound_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "item_weapon_animation",
            "proposal": {
                "action": "replace_weapon_animation",
                "target_item_id": 2,
                "expected_weapon_animation_id": 13,
                "replacement_weapon_animation_id": 14
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.item.weapon_animation.replace",
                "item_id": 2,
                "expected_weapon_animation_id": 13,
                "replacement_weapon_animation_id": 14
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_weapon_item_animation_fixture(2, 13);
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(
            preview.operation["operation"],
            "database.item.weapon_animation.replace"
        );
        assert_eq!(preview.operation["readback_verified"], true);
        assert_ne!(preview.before_sha256, preview.after_sha256);
        let restored = replace_item_weapon_animation_id(&preview.planned_bytes, 2, 14, 13).unwrap();
        assert_eq!(restored, source);

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_weapon_animation_id"] = json!(15);
        let mismatched_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.item.weapon_animation.replace",
                "item_id": 2,
                "expected_weapon_animation_id": 13,
                "replacement_weapon_animation_id": 14
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatched_change_set,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "item_weapon_animation_proposal_mismatch"
        );
    }

    #[test]
    fn battler_pose_graphic_changeset_is_proposal_bound_and_plans_in_memory() {
        let project_id = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "kind": "battler_pose_graphic",
            "proposal": {
                "action": "replace",
                "battler_animation_id": 1,
                "pose_id": 1,
                "expected_battler_graphic": {"name": "People2", "index": 3},
                "replacement_battler_graphic": {"name": "Actor4", "index": 6},
                "resource_references": ["Actor4"]
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.battler_animation.pose.graphic.replace",
                "battler_animation_id": 1,
                "pose_id": 1,
                "expected_battler_graphic": {"name": "People2", "index": 3},
                "replacement_battler_graphic": {"name": "Actor4", "index": 6}
            }]
        }))
        .unwrap();
        let source = crate::lcf_lossless::tests::ldb_battler_pose_graphic_fixture();
        let context = ChangeSetContext {
            project_id,
            project_revision,
            proposal: &proposal,
            map_id: 0,
            source_file: "RPG_RT.ldb",
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&change_set, &context).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.battler_animation.pose.graphic.replace"
        );
        assert_eq!(preview.operation["readback_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert!(!preview.write_applied);
        assert_eq!(
            preview.planned_bytes,
            replace_battler_animation_pose_graphic(&source, 1, 1, "People2", 3, "Actor4", 6)
                .unwrap()
        );

        let mut mismatched_proposal = proposal.clone();
        mismatched_proposal["proposal"]["replacement_battler_graphic"]["index"] = json!(5);
        let mismatch_change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": project_id,
            "project_revision": project_revision,
            "proposal_sha256": proposal_sha256(&mismatched_proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.battler_animation.pose.graphic.replace",
                "battler_animation_id": 1,
                "pose_id": 1,
                "expected_battler_graphic": {"name": "People2", "index": 3},
                "replacement_battler_graphic": {"name": "Actor4", "index": 6}
            }]
        }))
        .unwrap();
        assert_eq!(
            plan_change_set(
                &mismatch_change_set,
                &ChangeSetContext {
                    proposal: &mismatched_proposal,
                    ..context
                }
            )
            .unwrap_err()
            .code,
            "battler_pose_graphic_proposal_mismatch"
        );
    }

    #[test]
    fn project_encoding_requires_a_declared_match_for_non_ascii_text() {
        assert_eq!(
            validate_project_encoding("Hello", "windows-1252", None).unwrap(),
            "ascii_safe_encoding_unverified"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", None)
                .unwrap_err()
                .code,
            "project_encoding_unverified"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("windows-1252")).unwrap(),
            "rpg_rt_ini_declared_and_matched"
        );
        assert_eq!(
            validate_project_encoding_with_source(
                "Olá",
                "windows-1252",
                Some("windows-1252"),
                "editor_runtime_evidence",
            )
            .unwrap(),
            "editor_runtime_evidence_matched"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("Shift_JIS"))
                .unwrap_err()
                .code,
            "project_encoding_mismatch"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("unsupported:cp9999"))
                .unwrap_err()
                .code,
            "project_encoding_unsupported"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("ambiguous"))
                .unwrap_err()
                .code,
            "project_encoding_ambiguous"
        );
    }

    #[test]
    fn plan_is_bound_to_project_revision_and_proposal_and_has_no_write_effect() {
        let proposal = proposal();
        let source = fixture_lmu_for_changeset();
        let context = planning_context(&proposal, &source);
        let planned = plan_change_set(&change_set(&proposal), &context).unwrap();

        assert_ne!(planned.before_sha256, planned.after_sha256);
        assert!(planned.diff.bytes_added > 0);
        assert_eq!(planned.readback_status, "structural_pass");
        assert_eq!(planned.staging_status, "not_staged");
        assert!(!planned.write_applied);
        assert!(planned.human_approval_required);
        assert_eq!(planned.source_file, "Map0001.lmu");
        assert_eq!(planned.operation["operation"], "event.message_line.replace");
    }

    #[test]
    fn preview_binds_editor_runtime_encoding_evidence_to_serialized_dialogue() {
        let mut proposal = proposal();
        proposal["proposal"]["dialogue_text"] = json!("Olá, viajante!");
        let mut changeset: Value = serde_json::from_slice(&change_set(&proposal)).unwrap();
        changeset["operations"][0]["text"] = json!("Olá, viajante!");
        let source = fixture_lmu_for_changeset();
        let mut context = planning_context(&proposal, &source);
        context.effective_encoding = Some("windows-1252");
        context.effective_encoding_source = "editor_runtime_evidence";
        context.encoding_evidence_sha256 =
            Some("sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");

        let preview = plan_change_set(&serde_json::to_vec(&changeset).unwrap(), &context).unwrap();

        assert_eq!(
            preview.operation["encoding_validation"],
            "editor_runtime_evidence_matched"
        );
        assert_eq!(
            preview.operation["encoding_serialization"],
            json!({
                "contract_version": "1.0",
                "requested_encoding": "windows-1252",
                "effective_encoding": "windows-1252",
                "source": "editor_runtime_evidence",
                "evidence_sha256": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "validation": "editor_runtime_evidence_matched",
            })
        );

        context.effective_encoding_source = "editor_runtime_evidence_continuity";
        let continued_preview =
            plan_change_set(&serde_json::to_vec(&changeset).unwrap(), &context).unwrap();
        assert_eq!(
            continued_preview.operation["encoding_validation"],
            "editor_runtime_evidence_continuity_verified"
        );
        assert_eq!(
            continued_preview.operation["encoding_serialization"]["evidence_sha256"],
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );

        context.encoding_evidence_sha256 = None;
        assert_eq!(
            plan_change_set(&serde_json::to_vec(&changeset).unwrap(), &context)
                .unwrap_err()
                .code,
            "encoding_evidence_missing"
        );
    }

    #[test]
    fn message_replacement_must_match_reviewed_proposal_target_and_text() {
        let proposal = proposal();
        let source = fixture_lmu_for_changeset();
        let context = planning_context(&proposal, &source);
        for (field, value) in [
            ("event_id", json!(8)),
            ("page_id", json!(2)),
            ("command_index", json!(2)),
            ("text", json!("Different reviewed text")),
        ] {
            let mut changeset: Value = serde_json::from_slice(&change_set(&proposal)).unwrap();
            changeset["operations"][0][field] = value;
            assert_eq!(
                plan_change_set(&serde_json::to_vec(&changeset).unwrap(), &context)
                    .unwrap_err()
                    .code,
                "message_replacement_mismatch",
                "field {field} diverged from the reviewed proposal",
            );
        }
    }

    #[test]
    fn fresh_npc_operation_requires_matching_candidate_and_only_returns_buffer() {
        let proposal = npc_proposal();
        let source = fixture_lmu_for_changeset();
        let mut context = ChangeSetContext {
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            project_revision: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            proposal: &proposal,
            map_id: 1,
            source_file: "Map0001.lmu",
            effective_encoding: Some("windows-1252"),
            effective_encoding_source: "rpg_rt_ini",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: None,
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let changeset = npc_change_set(&proposal);
        assert_eq!(
            plan_change_set(&changeset, &context).unwrap_err().code,
            "npc_candidate_unverified"
        );

        let candidate = npc_candidate();
        let switch_ids = BTreeSet::new();
        context.npc_candidate = Some(&candidate);
        context.available_switch_ids = Some(&switch_ids);
        let planned = plan_change_set(&changeset, &context).unwrap();
        let after = crate::lcf_audit::audit_bytes(&planned.planned_bytes);
        assert_eq!(after.status, "ok");
        assert!(
            after
                .chunks
                .iter()
                .any(|chunk| { chunk.logical_path == "Map.events[id=8].Event.name" })
        );
        assert!(
            after
                .chunks
                .iter()
                .any(|chunk| { chunk.logical_path == "Map.events[id=7].Event.name" })
        );
        assert_eq!(
            event_fingerprints(&source, 7),
            event_fingerprints(&planned.planned_bytes, 7)
        );
        assert_eq!(planned.operation["operation"], "event.npc.create");
        assert_eq!(
            planned.operation["passability"]["interaction_access"],
            "PASSABLE"
        );
        assert_eq!(planned.readback_status, "structural_pass");
        assert_eq!(planned.staging_status, "not_staged");
        assert!(!planned.write_applied);
        assert!(planned.human_approval_required);
    }

    #[test]
    fn two_page_npc_changeset_binds_pages_and_rejects_missing_switch_references() {
        let page_specs = vec![
            NpcPageSpec {
                id: 1,
                order: 1,
                condition: NpcPageCondition::Unconditional,
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 3,
                trigger: crate::lcf_lossless::NpcTrigger::Action,
                movement: crate::lcf_lossless::NpcMovement::Stationary,
                movement_route: None,
                commands: vec![
                    NpcCommand::ShowMessage {
                        lines: vec!["Ola, viajante! Esta e sua primeira visita?".to_owned()],
                    },
                    NpcCommand::ActivateSwitch { switch_id: 1 },
                ],
            },
            NpcPageSpec {
                id: 2,
                order: 2,
                condition: NpcPageCondition::SwitchOn { switch_id: 1 },
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 3,
                trigger: crate::lcf_lossless::NpcTrigger::Action,
                movement: crate::lcf_lossless::NpcMovement::Stationary,
                movement_route: None,
                commands: vec![NpcCommand::ShowMessage {
                    lines: vec!["Bem-vindo de volta, viajante!".to_owned()],
                }],
            },
        ];
        let mut proposal = npc_proposal();
        proposal["proposal"]["dialogue_text"] = json!("Ola, viajante! Esta e sua primeira visita?");
        proposal["proposal"]["pages"] = serde_json::to_value(&page_specs).unwrap();
        let mut change_set_value: Value =
            serde_json::from_slice(&npc_change_set(&proposal)).unwrap();
        change_set_value["operations"][0]["dialogue_text"] =
            proposal["proposal"]["dialogue_text"].clone();
        change_set_value["operations"][0]["pages"] = serde_json::to_value(&page_specs).unwrap();
        change_set_value["operations"][0]["encoding"] = json!("windows-1252");
        let bytes = serde_json::to_vec(&change_set_value).unwrap();
        let source = fixture_lmu_for_changeset();
        let candidate = npc_candidate();
        let switch_ids = BTreeSet::from([1]);
        let context = ChangeSetContext {
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            project_revision: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            proposal: &proposal,
            map_id: 1,
            source_file: "Map0001.lmu",
            effective_encoding: Some("windows-1252"),
            effective_encoding_source: "rpg_rt_ini",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: Some(&candidate),
            available_switch_ids: Some(&switch_ids),
            available_variable_ids: None,
        };
        let preview = plan_change_set(&bytes, &context).unwrap();
        assert_eq!(
            preview.operation["pages"],
            serde_json::to_value(&page_specs).unwrap()
        );
        assert_eq!(
            preview.operation["preservation"]["preservation_verified"],
            true
        );
        assert!(!preview.write_applied);

        let missing_switches = BTreeSet::from([2]);
        let missing_context = ChangeSetContext {
            available_switch_ids: Some(&missing_switches),
            ..context
        };
        assert_eq!(
            plan_change_set(&bytes, &missing_context).unwrap_err().code,
            "npc_switch_reference_missing"
        );
    }

    #[test]
    fn visit_counter_changeset_binds_existing_switch_and_variable_references() {
        let page_specs = vec![
            NpcPageSpec {
                id: 1,
                order: 1,
                condition: NpcPageCondition::Unconditional,
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 3,
                trigger: crate::lcf_lossless::NpcTrigger::Action,
                movement: crate::lcf_lossless::NpcMovement::Stationary,
                movement_route: None,
                commands: vec![
                    NpcCommand::ShowMessage {
                        lines: vec!["Ola! Volte novamente.".to_owned()],
                    },
                    NpcCommand::ModifyVariable {
                        variable_id: 100,
                        operation: crate::lcf_lossless::NpcVariableOperation::Add,
                        value: 1,
                    },
                    NpcCommand::ActivateSwitch { switch_id: 1 },
                ],
            },
            NpcPageSpec {
                id: 2,
                order: 2,
                condition: NpcPageCondition::SwitchOnAndVariableCompare {
                    switch_id: 1,
                    variable_id: 100,
                    comparison: crate::lcf_lossless::NpcVariableComparison::GreaterOrEqual,
                    value: 2,
                },
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 3,
                trigger: crate::lcf_lossless::NpcTrigger::Action,
                movement: crate::lcf_lossless::NpcMovement::Stationary,
                movement_route: None,
                commands: vec![NpcCommand::ShowMessage {
                    lines: vec!["Agora voce pode entrar!".to_owned()],
                }],
            },
        ];
        let mut proposal = npc_proposal();
        proposal["proposal"]["dialogue_text"] = json!("Ola! Volte novamente.");
        proposal["proposal"]["pages"] = serde_json::to_value(&page_specs).unwrap();
        let mut change_set_value: Value =
            serde_json::from_slice(&npc_change_set(&proposal)).unwrap();
        change_set_value["operations"][0]["dialogue_text"] =
            proposal["proposal"]["dialogue_text"].clone();
        change_set_value["operations"][0]["pages"] = serde_json::to_value(&page_specs).unwrap();
        change_set_value["operations"][0]["encoding"] = json!("windows-1252");
        let bytes = serde_json::to_vec(&change_set_value).unwrap();
        let source = fixture_lmu_for_changeset();
        let candidate = npc_candidate();
        let switch_ids = BTreeSet::from([1]);
        let variable_ids = BTreeSet::from([100]);
        let context = ChangeSetContext {
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            project_revision: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            proposal: &proposal,
            map_id: 1,
            source_file: "Map0001.lmu",
            effective_encoding: Some("windows-1252"),
            effective_encoding_source: "rpg_rt_ini",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: Some(&candidate),
            available_switch_ids: Some(&switch_ids),
            available_variable_ids: Some(&variable_ids),
        };
        let preview = plan_change_set(&bytes, &context).unwrap();
        assert_eq!(
            preview.operation["pages"],
            serde_json::to_value(&page_specs).unwrap()
        );
        assert_eq!(preview.readback_status, "structural_pass");
        assert_eq!(preview.staging_status, "not_staged");
        assert!(!preview.write_applied);

        let missing_variables = BTreeSet::from([101]);
        let missing_context = ChangeSetContext {
            available_variable_ids: Some(&missing_variables),
            ..context
        };
        assert_eq!(
            plan_change_set(&bytes, &missing_context).unwrap_err().code,
            "npc_variable_reference_missing"
        );
    }

    #[test]
    fn one_page_choice_npc_requires_exact_proposal_and_changeset_branch_match() {
        let page_specs = vec![NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 3,
            trigger: crate::lcf_lossless::NpcTrigger::Action,
            movement: crate::lcf_lossless::NpcMovement::Stationary,
            movement_route: None,
            commands: vec![
                NpcCommand::ShowMessage {
                    lines: vec!["Ola, viajante!".to_owned()],
                },
                NpcCommand::ShowChoices {
                    cancel_behavior: crate::lcf_lossless::NpcChoiceCancelBehavior::SelectChoice {
                        index: 1,
                    },
                    choices: vec![
                        crate::lcf_lossless::NpcChoice {
                            text: "Cidade".to_owned(),
                            commands: vec![crate::lcf_lossless::NpcChoiceCommand::ShowMessage {
                                lines: vec!["Visite a praca.".to_owned()],
                            }],
                        },
                        crate::lcf_lossless::NpcChoice {
                            text: "Agora nao.".to_owned(),
                            commands: vec![crate::lcf_lossless::NpcChoiceCommand::ShowMessage {
                                lines: vec!["Ate logo.".to_owned()],
                            }],
                        },
                    ],
                },
            ],
        }];
        let mut proposal = npc_proposal();
        proposal["proposal"]["dialogue_text"] = json!("Ola, viajante!");
        proposal["proposal"]["pages"] = serde_json::to_value(&page_specs).unwrap();
        let mut changeset: Value = serde_json::from_slice(&npc_change_set(&proposal)).unwrap();
        changeset["operations"][0]["dialogue_text"] = json!("Ola, viajante!");
        changeset["operations"][0]["pages"] = serde_json::to_value(&page_specs).unwrap();
        let bytes = serde_json::to_vec(&changeset).unwrap();
        let source = fixture_lmu_for_changeset();
        let candidate = npc_candidate();
        let context = ChangeSetContext {
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            project_revision: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            proposal: &proposal,
            map_id: 1,
            source_file: "Map0001.lmu",
            effective_encoding: Some("windows-1252"),
            effective_encoding_source: "rpg_rt_ini",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: Some(&candidate),
            available_switch_ids: None,
            available_variable_ids: None,
        };
        let preview = plan_change_set(&bytes, &context).unwrap();
        assert_eq!(
            preview.operation["pages"],
            serde_json::to_value(&page_specs).unwrap()
        );
        assert!(!preview.write_applied);

        changeset["operations"][0]["pages"][0]["commands"][1]["choices"][0]["text"] =
            json!("Different");
        let tampered = serde_json::to_vec(&changeset).unwrap();
        assert_eq!(
            plan_change_set(&tampered, &context).unwrap_err().code,
            "npc_pages_mismatch"
        );

        let mut non_ascii_proposal = proposal.clone();
        non_ascii_proposal["proposal"]["pages"][0]["commands"][1]["choices"][0]["commands"][0]["lines"]
            [0] = json!("Visite a praça.");
        let mut non_ascii_changeset: Value =
            serde_json::from_slice(&npc_change_set(&non_ascii_proposal)).unwrap();
        non_ascii_changeset["operations"][0]["dialogue_text"] = json!("Ola, viajante!");
        non_ascii_changeset["operations"][0]["pages"] =
            non_ascii_proposal["proposal"]["pages"].clone();
        let non_ascii_context = ChangeSetContext {
            effective_encoding: None,
            effective_encoding_source: "unverified",
            encoding_evidence_sha256: None,
            proposal: &non_ascii_proposal,
            ..context
        };
        assert_eq!(
            plan_change_set(
                &serde_json::to_vec(&non_ascii_changeset).unwrap(),
                &non_ascii_context
            )
            .unwrap_err()
            .code,
            "project_encoding_unverified"
        );
    }

    #[test]
    fn fresh_npc_operation_rejects_candidate_mismatch_and_unreviewed_changes() {
        let proposal = npc_proposal();
        let source = fixture_lmu_for_changeset();
        let changeset = npc_change_set(&proposal);
        let mut candidate = npc_candidate();
        candidate.passability.interaction_access = "UNKNOWN".to_owned();
        let context = ChangeSetContext {
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            project_revision: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            proposal: &proposal,
            map_id: 1,
            source_file: "Map0001.lmu",
            effective_encoding: Some("windows-1252"),
            effective_encoding_source: "rpg_rt_ini",
            encoding_evidence_sha256: None,
            source_lmu: &source,
            npc_candidate: Some(&candidate),
            available_switch_ids: None,
            available_variable_ids: None,
        };
        assert_eq!(
            plan_change_set(&changeset, &context).unwrap_err().code,
            "npc_candidate_mismatch"
        );
    }

    #[test]
    fn rejects_stale_identity_revision_proposal_hash_and_unapproved_contract() {
        let proposal = proposal();
        let base = change_set(&proposal);
        let source = fixture_lmu_for_changeset();
        let mut context = planning_context(&proposal, &source);
        context.project_id =
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
        let identity_error = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(identity_error.code, "project_identity_mismatch");

        context.project_id =
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        context.project_revision =
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
        let stale_revision = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(stale_revision.code, "project_revision_mismatch");

        context.project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let different_proposal = json!({ "different": true });
        context.proposal = &different_proposal;
        let hash_error = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(hash_error.code, "proposal_hash_mismatch");

        context.proposal = &proposal;
        let unapproved = String::from_utf8(base).unwrap().replace(
            "\"human_approval_required\":true",
            "\"human_approval_required\":false",
        );
        let approval_error = plan_change_set(unapproved.as_bytes(), &context).unwrap_err();
        assert_eq!(approval_error.code, "human_approval_required");
    }

    #[test]
    fn rejects_another_map_path_and_multi_operation_batch() {
        let proposal = proposal();
        let base = change_set(&proposal);
        let source = fixture_lmu_for_changeset();
        let mut context = planning_context(&proposal, &source);
        context.source_file = "../Map0001.lmu";
        let path_error = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(path_error.code, "source_file_mismatch");

        let mut multiple: Value = serde_json::from_slice(&base).unwrap();
        let first = multiple["operations"][0].clone();
        multiple["operations"].as_array_mut().unwrap().push(first);
        let multiple = serde_json::to_vec(&multiple).unwrap();
        let count_error =
            plan_change_set(&multiple, &planning_context(&proposal, &source)).unwrap_err();
        assert_eq!(count_error.code, "operation_count_unsupported");
    }

    #[test]
    fn npc_template_clone_is_rejected_until_unrequested_behavior_can_be_removed() {
        let proposal = json!({
            "contract_version": "1.0",
            "kind": "npc",
            "title": "Create QA NPC",
            "proposal": { "name": "Guardiao QA", "map_id": 1, "x": 4, "y": 5 }
        });
        let mut changeset: Value = serde_json::from_slice(&change_set(&proposal)).unwrap();
        changeset["operations"][0] = json!({
            "operation": "event.npc.create_from_template",
            "map_id": 1,
            "source_event_id": 7,
            "new_event_id": 8,
            "name": "Guardiao QA",
            "x": 4,
            "y": 5,
            "page_id": 1,
            "command_index": 1,
            "dialogue_line": "Bem-vindo, viajante!",
            "encoding": "windows-1252"
        });
        let changeset = serde_json::to_vec(&changeset).unwrap();
        let source = fixture_lmu_for_changeset();
        let context = planning_context(&proposal, &source);
        assert_eq!(
            plan_change_set(&changeset, &context).unwrap_err().code,
            "npc_template_behavior_inheritance_unsupported"
        );
    }
}
