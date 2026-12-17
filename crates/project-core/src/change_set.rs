//! Preview-only ChangeSet contract for experimental LMU and LDB edits.
//!
//! Planning is performed on caller-provided bytes and returns a new buffer in memory.
//! This module has no filesystem, MCP, CLI, staging, approval, or apply operation.

use crate::lcf_lossless::{
    ActorInitialEquipment, ActorParameterCurves, ActorSkillLearning, DatabaseActorGraphic,
    LosslessEditError, NewDatabaseActor, NewDatabaseSkill, NewNpcEvent, NpcCommand, NpcMovement,
    NpcMovementRoute, NpcPageCondition, NpcPageSpec, append_database_actor, append_database_skill,
    append_npc_event, append_npc_event_with_pages, database_actor_record_count,
    database_skill_record_count, replace_actor_name_windows_1252, replace_event_message_line,
};
use crate::npc_authoring::{NpcCandidatePlan, NpcGraphicReference, NpcLayer};
use crate::passability::{Position, RuntimeState};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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
#[serde(tag = "operation", deny_unknown_fields)]
pub enum ExecutableOperation {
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
        battler_animation_id: Option<u32>,
        encoding: String,
    },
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
        | ExecutableOperation::CreateActor { .. }
        | ExecutableOperation::CreateSkill { .. } => None,
    };
    if operation_map_id.is_some_and(|map_id| context.map_id != map_id) {
        return Err(error(
            "map_identity_mismatch",
            "The ChangeSet map ID does not match the authorized map snapshot.",
        ));
    }
    let expected_file = match &operation {
        ExecutableOperation::ReplaceActorName { .. }
        | ExecutableOperation::CreateActor { .. }
        | ExecutableOperation::CreateSkill { .. } => "RPG_RT.ldb".to_owned(),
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
            if let Some(battler_animation_id) = battler_animation_id {
                summary["battler_animation_id"] = json!(battler_animation_id);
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

fn encoding_serialization_proof(
    requested_encoding: &str,
    context: &ChangeSetContext<'_>,
    validation: &str,
) -> Value {
    json!({
        "contract_version": "1.0",
        "requested_encoding": requested_encoding,
        "effective_encoding": context.effective_encoding,
        "source": context.effective_encoding_source,
        "evidence_sha256": if matches!(
            context.effective_encoding_source,
            "editor_runtime_evidence" | "editor_runtime_evidence_continuity"
        ) {
            context.encoding_evidence_sha256
        } else {
            None
        },
        "validation": validation,
    })
}

fn validate_encoding_evidence_linkage(
    context: &ChangeSetContext<'_>,
) -> Result<(), ChangeSetError> {
    if matches!(
        context.effective_encoding_source,
        "editor_runtime_evidence" | "editor_runtime_evidence_continuity"
    ) && !context
        .encoding_evidence_sha256
        .is_some_and(is_sha256_identifier_for_change_set)
    {
        return Err(error(
            "encoding_evidence_missing",
            "Editor/runtime encoding evidence must be linked to the planned serialization.",
        ));
    }
    Ok(())
}

fn is_sha256_identifier_for_change_set(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

fn default_skill_switch_id() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

fn default_skill_variance() -> u8 {
    4
}

fn default_skill_hit() -> u8 {
    100
}

#[allow(clippy::too_many_arguments)]
fn validate_skill_creation_linkage(
    proposal: &Value,
    skill_id: u32,
    name: &str,
    skill_type: u32,
    scope: u8,
    sp_cost: u16,
    animation_id: u32,
    battler_animation_id: Option<u32>,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("skill")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'skill' and action 'create' for database.skill.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The skill proposal must contain a typed creation object.",
        ));
    };
    let expected_database_references = [(Some("animations"), Some(animation_id))]
        .into_iter()
        .chain([(Some("battler_animations"), battler_animation_id)])
        .filter_map(|(category, id)| Some((category?, id?)))
        .collect::<BTreeSet<_>>();
    let proposal_database_references = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let category = item.get("category").and_then(Value::as_str)?;
                    let id = item
                        .get("id")
                        .and_then(Value::as_u64)
                        .and_then(|id| u32::try_from(id).ok())?;
                    Some((category, id))
                })
                .collect::<BTreeSet<_>>()
        });
    let database_references_match = proposal_database_references
        .as_ref()
        .is_some_and(|refs| refs == &expected_database_references)
        && proposal
            .pointer("/proposal/database_references")
            .and_then(Value::as_array)
            .is_some_and(|items| items.len() == expected_database_references.len());
    let battler_match = match battler_animation_id {
        Some(id) => {
            creation.get("battler_animation_id").and_then(Value::as_u64) == Some(u64::from(id))
        }
        None => creation
            .get("battler_animation_id")
            .is_none_or(Value::is_null),
    };
    if creation.get("new_skill_id").and_then(Value::as_u64) != Some(u64::from(skill_id))
        || creation.get("name").and_then(Value::as_str) != Some(name)
        || creation.get("skill_type").and_then(Value::as_u64) != Some(u64::from(skill_type))
        || creation.get("scope").and_then(Value::as_u64) != Some(u64::from(scope))
        || creation.get("sp_cost").and_then(Value::as_u64) != Some(u64::from(sp_cost))
        || creation.get("animation_id").and_then(Value::as_u64) != Some(u64::from(animation_id))
        || creation.get("default_profile").and_then(Value::as_str)
            != Some("rpgmaker2003-steam-1.1.2.1-skill-v1")
        || !battler_match
        || !database_references_match
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet skill fields and database references must match the reviewed skill proposal.",
        ));
    }
    Ok(())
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
            | ExecutableOperation::CreateActor { .. }
            | ExecutableOperation::CreateSkill { .. },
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

struct ActorCreationLinkage<'a> {
    name: &'a str,
    title: &'a str,
    class_id: Option<u32>,
    initial_level: Option<u8>,
    final_level: Option<u8>,
    parameter_curves: Option<&'a ActorParameterCurves>,
    initial_equipment: Option<ActorInitialEquipment>,
    skill_learnings: Option<&'a [ActorSkillLearning]>,
    battler_animation_id: Option<u32>,
    character_graphic: Option<&'a ActorGraphicReference>,
    face_graphic: Option<&'a ActorGraphicReference>,
}

fn validate_actor_creation_linkage(
    proposal: &Value,
    actor_id: u32,
    linkage: ActorCreationLinkage<'_>,
) -> Result<(), ChangeSetError> {
    let ActorCreationLinkage {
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
    } = linkage;
    let payload = proposal
        .get("proposal")
        .ok_or_else(|| error("proposal_invalid", "The proposal has no character payload."))?;
    let creation = payload.get("creation").ok_or_else(|| {
        error(
            "proposal_invalid",
            "The proposal has no actor creation block.",
        )
    })?;
    let graphic_value = |graphic: Option<&ActorGraphicReference>| {
        graphic.map(|graphic| json!({"name": graphic.name, "index": graphic.index}))
    };
    let class_id_matches = match class_id {
        Some(class_id) => {
            creation.get("class_id").and_then(Value::as_u64) == Some(u64::from(class_id))
        }
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("class_id")),
    };
    let levels_match = match (initial_level, final_level) {
        (Some(initial), Some(final_level)) => {
            creation.get("initial_level").and_then(Value::as_u64) == Some(u64::from(initial))
                && creation.get("final_level").and_then(Value::as_u64)
                    == Some(u64::from(final_level))
        }
        (None, None) => creation.as_object().is_some_and(|fields| {
            !fields.contains_key("initial_level") && !fields.contains_key("final_level")
        }),
        _ => false,
    };
    let parameter_curves_match = match parameter_curves {
        Some(curves) => creation.get("parameter_curves") == Some(&json!(curves)),
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("parameter_curves")),
    };
    let initial_equipment_match = match initial_equipment {
        Some(equipment) => creation.get("initial_equipment") == Some(&json!(equipment)),
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("initial_equipment")),
    };
    let skill_learnings_match = match skill_learnings {
        Some(learnings) => creation.get("skill_learnings") == Some(&json!(learnings)),
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("skill_learnings")),
    };
    let battler_animation_match = match battler_animation_id {
        Some(animation_id) => {
            creation.get("battler_animation_id").and_then(Value::as_u64)
                == Some(u64::from(animation_id))
        }
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("battler_animation_id")),
    };
    if proposal.get("kind").and_then(Value::as_str) != Some("character")
        || payload.get("action").and_then(Value::as_str) != Some("create")
        || creation.get("new_actor_id").and_then(Value::as_u64) != Some(u64::from(actor_id))
        || creation.get("name").and_then(Value::as_str) != Some(name)
        || creation.get("title").and_then(Value::as_str) != Some(title)
        || !class_id_matches
        || !levels_match
        || !parameter_curves_match
        || !initial_equipment_match
        || !skill_learnings_match
        || !battler_animation_match
        || creation.get("default_profile").and_then(Value::as_str)
            != Some("rpgmaker2003-steam-1.1.2.1-blank-actor-v1")
        || creation.get("character_graphic") != graphic_value(character_graphic).as_ref()
        || creation.get("face_graphic") != graphic_value(face_graphic).as_ref()
        || payload
            .get("attributes")
            .and_then(Value::as_object)
            .is_some_and(|attributes| !attributes.is_empty())
    {
        return Err(error(
            "actor_creation_proposal_mismatch",
            "Actor creation fields must exactly match the revision-bound Proposal; attributes are not supported.",
        ));
    }
    let database_references = match payload.get("database_references") {
        None => Some(&[][..]),
        Some(value) => value.as_array().map(Vec::as_slice),
    };
    let expected_references = class_id
        .map(|id| ("classes".to_owned(), id))
        .into_iter()
        .chain(initial_equipment.iter().flat_map(|equipment| {
            [
                equipment.weapon_id,
                equipment.shield_id,
                equipment.armor_id,
                equipment.helmet_id,
                equipment.accessory_id,
            ]
            .into_iter()
            .flatten()
            .map(|id| ("equipment".to_owned(), id))
        }))
        .chain(
            skill_learnings
                .into_iter()
                .flatten()
                .map(|learning| ("skills".to_owned(), learning.skill_id)),
        )
        .chain(battler_animation_id.map(|id| ("battler_animations".to_owned(), id)))
        .collect::<std::collections::BTreeSet<_>>();
    let observed_references = database_references.map(|references| {
        references
            .iter()
            .filter_map(|reference| {
                Some((
                    reference.get("category")?.as_str()?.to_owned(),
                    u32::try_from(reference.get("id")?.as_u64()?).ok()?,
                ))
            })
            .collect::<std::collections::BTreeSet<_>>()
    });
    let references_match = if expected_references.is_empty() {
        observed_references
            .as_ref()
            .is_none_or(std::collections::BTreeSet::is_empty)
    } else {
        observed_references.as_ref() == Some(&expected_references)
            && database_references
                .is_some_and(|references| references.len() == expected_references.len())
    };
    if !references_match {
        return Err(error(
            "actor_creation_database_reference_mismatch",
            "Actor creation database references must match the selected class, initial equipment, learned skills and battler animation exactly.",
        ));
    }
    let mut expected_resources = character_graphic
        .map(|graphic| graphic.name.clone())
        .into_iter()
        .chain(face_graphic.map(|graphic| graphic.name.clone()))
        .collect::<Vec<_>>();
    expected_resources.sort();
    expected_resources.dedup();
    let mut proposal_resources = match payload.get("resource_references") {
        None => Vec::new(),
        Some(value) => value
            .as_array()
            .and_then(|resources| {
                resources
                    .iter()
                    .map(Value::as_str)
                    .collect::<Option<Vec<_>>>()
            })
            .map(|resources| resources.into_iter().map(str::to_owned).collect())
            .ok_or_else(|| {
                error(
                    "actor_creation_resource_mismatch",
                    "Actor resource references must be a string array matching the selected graphics.",
                )
            })?,
    };
    proposal_resources.sort();
    if proposal_resources != expected_resources {
        return Err(error(
            "actor_creation_resource_mismatch",
            "Actor graphic references must be explicitly listed and match the typed creation operation exactly.",
        ));
    }
    Ok(())
}

fn validate_actor_name_replacement_linkage(
    proposal: &Value,
    actor_id: u32,
    expected_name: &str,
    name: &str,
) -> Result<(), ChangeSetError> {
    let payload = proposal
        .get("proposal")
        .ok_or_else(|| error("proposal_invalid", "The proposal has no character payload."))?;
    if proposal.get("kind").and_then(Value::as_str) != Some("character")
        || payload.get("target_actor_id").and_then(Value::as_u64) != Some(u64::from(actor_id))
        || payload.get("current_name").and_then(Value::as_str) != Some(expected_name)
        || payload.get("name").and_then(Value::as_str) != Some(name)
    {
        return Err(error(
            "actor_name_proposal_mismatch",
            "The executable actor name must exactly match the reviewed actor ID, current name, and proposed name.",
        ));
    }
    Ok(())
}

struct NpcCandidateLinkage<'a> {
    project_id: &'a str,
    project_revision: &'a str,
    map_id: u32,
    event_id: u32,
    name: &'a str,
    position: Position,
    layer: NpcLayer,
    graphic: &'a NpcGraphicReference,
    movement: NpcMovement,
    movement_route: Option<&'a NpcMovementRoute>,
}

fn validate_npc_candidate_linkage(
    candidate: &NpcCandidatePlan,
    linkage: NpcCandidateLinkage<'_>,
) -> Result<(), ChangeSetError> {
    let page_matches = candidate
        .candidate
        .pages
        .as_slice()
        .first()
        .is_some_and(|page| {
            candidate.candidate.pages.len() == 1
                && page.id == 1
                && page.condition == "unconditional"
                && page.movement
                    == match linkage.movement {
                        NpcMovement::Stationary => "stationary",
                        NpcMovement::CustomRoute => "custom_route",
                    }
                && page.movement_route.as_ref() == linkage.movement_route
                && page.trigger == "action"
                && page.layer == linkage.layer
                && page.graphic.as_ref() == Some(linkage.graphic)
                && matches!(
                    page.interaction,
                    crate::npc_authoring::NpcInteractionPlan::NoCommands
                )
        });
    let linked_to_current_snapshot = candidate.project_id == linkage.project_id
        && candidate.project_revision == linkage.project_revision
        && candidate.candidate.map_id == linkage.map_id
        && candidate.candidate.id == linkage.event_id
        && candidate.candidate.name == linkage.name
        && candidate.candidate.position == linkage.position
        && page_matches
        && candidate.passability.status == "PASSABLE"
        && candidate.passability.occupancy == "PASSABLE"
        && candidate.passability.entry == "PASSABLE"
        && candidate.passability.interaction_access == "PASSABLE"
        && candidate
            .passability
            .reachable_interaction_position
            .is_some()
        && candidate.preservation.preservation_verified
        && candidate.preservation.before_events_sha256
            == candidate.preservation.after_events_sha256
        && candidate.output_scope == "memory_only"
        && !candidate.lcf_bytes_created
        && !candidate.write_applied
        && candidate.human_review_required;
    if !linked_to_current_snapshot {
        return Err(error(
            "npc_candidate_mismatch",
            "The NPC ChangeSet does not exactly match the validated, passable candidate for the current project snapshot.",
        ));
    }
    Ok(())
}

fn validate_message_replacement_linkage(
    proposal: &Value,
    map_id: u32,
    event_id: u32,
    page_id: u32,
    command_index: usize,
    text: &str,
) -> Result<(), ChangeSetError> {
    let target = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("event")
        && target
            .and_then(|value| value.get("map_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(map_id))
        && target
            .and_then(|value| value.get("target_event_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(event_id))
        && target
            .and_then(|value| value.get("target_page_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(page_id))
        && u64::try_from(command_index).ok()
            == target
                .and_then(|value| value.get("target_command_index"))
                .and_then(Value::as_u64)
        && target
            .and_then(|value| value.get("dialogue_text"))
            .and_then(Value::as_str)
            == Some(text);
    if !matches {
        return Err(error(
            "message_replacement_mismatch",
            "The dialogue replacement target and exact text must match the reviewed event proposal.",
        ));
    }
    Ok(())
}

fn npc_layer_code(layer: NpcLayer) -> u8 {
    match layer {
        NpcLayer::Below => 0,
        NpcLayer::Same => 1,
        NpcLayer::Above => 2,
    }
}

fn validate_command_index(command_index: usize) -> Result<(), ChangeSetError> {
    if command_index > u32::MAX as usize {
        return Err(error(
            "command_index_out_of_range",
            "The event command index exceeds the supported u32 range.",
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
fn validate_project_encoding(
    text: &str,
    requested_encoding: &str,
    effective_encoding: Option<&str>,
) -> Result<&'static str, ChangeSetError> {
    validate_project_encoding_with_source(
        text,
        requested_encoding,
        effective_encoding,
        "rpg_rt_ini",
    )
}

fn validate_project_encoding_with_source(
    text: &str,
    requested_encoding: &str,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Result<&'static str, ChangeSetError> {
    let requested = encoding_rs::Encoding::for_label(requested_encoding.trim().as_bytes())
        .ok_or_else(|| {
            error(
                "encoding_unsupported",
                "The requested text encoding is unsupported.",
            )
        })?;
    match effective_encoding {
        Some("ambiguous") => Err(error(
            "project_encoding_ambiguous",
            "RPG_RT.ini declares conflicting project encodings.",
        )),
        Some(value) if value.starts_with("unsupported:") => Err(error(
            "project_encoding_unsupported",
            "RPG_RT.ini declares an encoding unsupported by this build.",
        )),
        Some(value) if value.eq_ignore_ascii_case(requested.name()) => {
            match effective_encoding_source {
                "editor_runtime_evidence" => Ok("editor_runtime_evidence_matched"),
                "editor_runtime_evidence_continuity" => {
                    Ok("editor_runtime_evidence_continuity_verified")
                }
                _ => Ok("rpg_rt_ini_declared_and_matched"),
            }
        }
        Some(_) => Err(error(
            "project_encoding_mismatch",
            "The ChangeSet encoding does not match the project encoding declared in RPG_RT.ini.",
        )),
        None if text.is_ascii() => Ok("ascii_safe_encoding_unverified"),
        None => Err(error(
            "project_encoding_unverified",
            "Non-ASCII dialogue is blocked because RPG_RT.ini does not declare the effective project encoding.",
        )),
    }
}

fn binary_diff_summary(before: &[u8], after: &[u8]) -> DiffSummary {
    let prefix = before
        .iter()
        .zip(after)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(after[prefix..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    DiffSummary {
        first_changed_offset: prefix,
        bytes_removed: before.len().saturating_sub(prefix + suffix),
        bytes_added: after.len().saturating_sub(prefix + suffix),
    }
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(71);
    encoded.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

fn error(code: &'static str, message: &'static str) -> ChangeSetError {
    ChangeSetError { code, message }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcf_lossless::tests::{fixture_lmu_for_changeset, ldb_fixture};
    use serde_json::json;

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
