//! Experimental in-memory LCF edits for RPG Maker 2003.
//!
//! This module never writes files and is not exposed through the CLI, MCP, or bridge.
//! The caller must provide the project's text encoding explicitly and keep the output
//! in a disposable copy until editor/Test Play homologation is complete.

use crate::lcf_audit::{self, AuditReport, ChunkRecord};
use crate::lcf_binary::{encode_varint, read_varint};
use encoding_rs::{Encoding, WINDOWS_1252};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MESSAGE_LINE_CODE: u32 = 20_110;
const SHOW_MESSAGE_CODE: u32 = 10_110;
const CONTROL_SWITCHES_CODE: u32 = 10_210;
const CONTROL_VARIABLES_CODE: u32 = 10_220;
const SHOW_CHOICES_CODE: u32 = 10_140;
const CHOICE_OPTION_CODE: u32 = 20_140;
const CHOICE_END_CODE: u32 = 20_141;
const MAX_MESSAGE_LINE_BYTES: usize = 4_096;
const MAX_EVENT_NAME_BYTES: usize = 11;
const MAX_GRAPHIC_FILENAME_BYTES: usize = 255;
const MAX_EVENT_COMMAND_BYTES: usize = 8_192;
const MAX_ACTOR_NAME_ASCII_BYTES: usize = 12;
const MAX_ACTOR_NAME_WINDOWS_1252_BYTES: usize = 12;
const MAX_NEW_ACTOR_TITLE_ASCII_BYTES: usize = 12;
const MAX_SKILL_NAME_ASCII_BYTES: usize = 20;
const MAX_SKILL_DESCRIPTION_ASCII_BYTES: usize = 50;
const MAX_SKILL_MESSAGE_ASCII_BYTES: usize = 50;
const EVENT_COMMAND_TERMINATOR: [u8; 4] = [0; 4];

/// A new database skill built from explicit typed fields in RPG Maker 2003.
///
/// The builder preserves all existing skill records byte-for-byte and writes
/// only the new skill record to `Database.skills`. It is buffer-only; it does
/// not modify an LDB on disk or authorize a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseSkill<'a> {
    pub id: u32,
    pub name: &'a str,
    pub description: &'a str,
    pub using_message1: &'a str,
    pub using_message2: &'a str,
    pub failure_message: u8,
    pub skill_type: u32,
    pub sp_type: u8,
    pub sp_percent: u8,
    pub sp_cost: u16,
    pub scope: u8,
    pub switch_id: u32,
    pub animation_id: u32,
    pub occasion_field: bool,
    pub occasion_battle: bool,
    pub physical_rate: u8,
    pub magical_rate: u8,
    pub variance: u8,
    pub power: u16,
    pub hit: u8,
    pub affect_hp: bool,
    pub affect_sp: bool,
    pub affect_attack: bool,
    pub affect_defense: bool,
    pub affect_spirit: bool,
    pub affect_agility: bool,
    pub absorb_damage: bool,
    pub ignore_defense: bool,
    pub battler_animation_id: Option<u32>,
}

/// A new database actor with editor-tested blank defaults and optional visuals.
///
/// The builder supplies the blank actor defaults observed from RPG Maker
/// 2003 Steam 1.1.2.1. It is buffer-only; it does not modify an LDB on disk or
/// authorize a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseActor<'a> {
    pub id: u32,
    pub name: &'a str,
    pub title: &'a str,
    pub class_id: Option<u32>,
    pub initial_level: Option<u8>,
    pub final_level: Option<u8>,
    pub parameter_curves: Option<&'a ActorParameterCurves>,
    pub initial_equipment: Option<&'a ActorInitialEquipment>,
    pub skill_learnings: Option<&'a [ActorSkillLearning]>,
    pub battler_animation_id: Option<u32>,
    pub character_graphic: Option<DatabaseActorGraphic<'a>>,
    pub face_graphic: Option<DatabaseActorGraphic<'a>>,
}

/// A skill an actor learns at a specific level. IDs must refer to existing
/// database skills; this type describes the actor's authored learning table.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorSkillLearning {
    pub level: u8,
    pub skill_id: u32,
}

impl ActorSkillLearning {
    pub fn validate_all(learnings: &[Self]) -> Result<(), LosslessEditError> {
        if learnings.is_empty()
            || learnings.len() > 256
            || learnings.iter().any(|learning| {
                !(1..=99).contains(&learning.level)
                    || learning.skill_id == 0
                    || learning.skill_id > i32::MAX as u32
            })
            || learnings
                .windows(2)
                .any(|pair| (pair[0].level, pair[0].skill_id) >= (pair[1].level, pair[1].skill_id))
        {
            return Err(error(
                "actor_skill_learnings_invalid",
                "Actor skill learnings must contain 1–256 unique entries, ordered by level and skill ID, with levels 1–99 and positive skill IDs representable as int32.",
            ));
        }
        Ok(())
    }
}

/// Existing project equipment assigned to the actor's five native equipment slots.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorInitialEquipment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helmet_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory_id: Option<u32>,
}

impl ActorInitialEquipment {
    fn ids(self) -> [Option<u32>; 5] {
        [
            self.weapon_id,
            self.shield_id,
            self.armor_id,
            self.helmet_id,
            self.accessory_id,
        ]
    }

    fn validate(self) -> Result<(), LosslessEditError> {
        let ids = self.ids().into_iter().flatten().collect::<Vec<_>>();
        if ids.is_empty() || ids.iter().any(|id| *id == 0 || *id > i16::MAX as u32) {
            return Err(error(
                "actor_initial_equipment_invalid",
                "Initial equipment must select at least one positive ID representable as int16.",
            ));
        }
        Ok(())
    }

    fn encode_lcf_payload(self) -> [u8; 10] {
        let mut bytes = [0_u8; 10];
        for (index, id) in self.ids().into_iter().enumerate() {
            let value = id.unwrap_or(0) as i16;
            bytes[index * 2..index * 2 + 2].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }
}

/// Explicit RM2K3 actor parameter values, one entry per level 1 through 99.
/// Explicit curve values follow the installed RPG Maker 2003 editor's documented
/// range. Blank/default actor records are serialized separately and are unaffected.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorParameterCurves {
    pub max_hp: Vec<i16>,
    pub max_sp: Vec<i16>,
    pub attack: Vec<i16>,
    pub defense: Vec<i16>,
    pub spirit: Vec<i16>,
    pub agility: Vec<i16>,
}

impl ActorParameterCurves {
    pub const LEVEL_COUNT: usize = 99;
    pub const MIN_VALUE: i16 = 1;
    pub const MAX_VALUE: i16 = 9999;

    fn validate(&self) -> Result<(), LosslessEditError> {
        let curves = [
            &self.max_hp,
            &self.max_sp,
            &self.attack,
            &self.defense,
            &self.spirit,
            &self.agility,
        ];
        for values in curves {
            if values.len() != Self::LEVEL_COUNT
                || values
                    .iter()
                    .any(|value| !(Self::MIN_VALUE..=Self::MAX_VALUE).contains(value))
            {
                return Err(error(
                    "actor_parameter_curve_invalid",
                    "Each explicit actor parameter curve must contain exactly 99 values in the editor-documented range 1..=9999.",
                ));
            }
        }
        Ok(())
    }

    fn encode_lcf_payload(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(Self::LEVEL_COUNT * 6 * 2);
        for values in [
            &self.max_hp,
            &self.max_sp,
            &self.attack,
            &self.defense,
            &self.spirit,
            &self.agility,
        ] {
            for value in values {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes
    }
}

/// A project-local RPG Maker database graphic reference and its native index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseActorGraphic<'a> {
    pub name: &'a str,
    pub index: u8,
}

/// A new, minimal action-button NPC represented entirely in an LMU buffer.
///
/// This encoder appends a fresh event and never clones an existing event. The
/// caller must have already validated the map position, event ID and graphic
/// reference against the same project snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNpcEvent<'a> {
    pub id: u32,
    pub name: &'a str,
    pub x: u32,
    pub y: u32,
    /// RM2K3 event layer: 0 below, 1 same, 2 above.
    pub layer: u8,
    pub character_name: &'a str,
    pub character_index: u8,
    pub greeting: &'a str,
}

/// The small, typed event-page vocabulary supported for NPC authoring.
/// It intentionally cannot carry arbitrary LCF command IDs or parameters.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NpcPageSpec {
    pub id: u32,
    pub order: u8,
    pub condition: NpcPageCondition,
    pub layer: u8,
    pub character_name: String,
    pub character_index: u8,
    pub trigger: NpcTrigger,
    pub movement: NpcMovement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_route: Option<NpcMovementRoute>,
    pub commands: Vec<NpcCommand>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NpcPageCondition {
    Unconditional,
    SwitchOn {
        switch_id: u32,
    },
    VariableCompare {
        variable_id: u32,
        comparison: NpcVariableComparison,
        value: u32,
    },
    SwitchOnAndVariableCompare {
        switch_id: u32,
        variable_id: u32,
        comparison: NpcVariableComparison,
        value: u32,
    },
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcVariableComparison {
    Equal,
    GreaterOrEqual,
    LessOrEqual,
    Greater,
    Less,
    NotEqual,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcVariableOperation {
    Assign,
    Add,
    Subtract,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcTrigger {
    Action,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcMovement {
    #[default]
    Stationary,
    CustomRoute,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcRouteCommand {
    MoveUp,
    MoveRight,
    MoveDown,
    MoveLeft,
    FaceUp,
    FaceRight,
    FaceDown,
    FaceLeft,
}

impl NpcRouteCommand {
    pub(crate) fn lcf_code(self) -> u32 {
        match self {
            Self::MoveUp => 0,
            Self::MoveRight => 1,
            Self::MoveDown => 2,
            Self::MoveLeft => 3,
            Self::FaceUp => 12,
            Self::FaceRight => 13,
            Self::FaceDown => 14,
            Self::FaceLeft => 15,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NpcMovementRoute {
    pub commands: Vec<NpcRouteCommand>,
    pub speed: u8,
    pub frequency: u8,
    pub repeat: bool,
    pub skippable: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NpcCommand {
    ShowMessage {
        lines: Vec<String>,
    },
    ActivateSwitch {
        switch_id: u32,
    },
    ModifyVariable {
        variable_id: u32,
        operation: NpcVariableOperation,
        value: u32,
    },
    ShowChoices {
        cancel_behavior: NpcChoiceCancelBehavior,
        choices: Vec<NpcChoice>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NpcChoiceCancelBehavior {
    Disallow,
    SelectChoice { index: u8 },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NpcChoice {
    pub text: String,
    pub commands: Vec<NpcChoiceCommand>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NpcChoiceCommand {
    ShowMessage { lines: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LosslessEditError {
    pub code: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for LosslessEditError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for LosslessEditError {}

/// Replaces the text of one existing RM2K3 `ShowMessage_2` command in an LMU buffer.
///
/// `command_index` is zero-based across the page's event command list. `encoding` must
/// be an explicit label understood by `encoding_rs`, such as `windows-1252` or
/// `shift_jis`. The function validates the whole LCF container with the shared auditor,
/// then rebuilds only the command chunk, its stored byte-count field, and their two
/// enclosing array chunks. Every other chunk is compared by path and payload hash.
pub fn replace_event_message_line(
    input: &[u8],
    event_id: u32,
    page_id: u32,
    command_index: usize,
    new_text: &str,
    encoding: &str,
) -> Result<Vec<u8>, LosslessEditError> {
    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("lmu") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LMU supported by the current schema.",
        ));
    }

    if new_text
        .chars()
        .any(|character| matches!(character, '\0' | '\n' | '\r'))
    {
        return Err(error(
            "message_line_invalid",
            "A message line cannot contain NUL or line-break characters.",
        ));
    }
    let charset = Encoding::for_label(encoding.trim().as_bytes()).ok_or_else(|| {
        error(
            "encoding_unsupported",
            "The requested text encoding is unsupported.",
        )
    })?;
    let (encoded_text, _, had_encoding_errors) = charset.encode(new_text);
    if had_encoding_errors {
        return Err(error(
            "text_not_representable",
            "The message contains characters that cannot be represented in the requested encoding.",
        ));
    }
    if encoded_text.len() > MAX_MESSAGE_LINE_BYTES {
        return Err(error(
            "message_line_too_large",
            "A message line exceeds the 4096-byte experimental limit.",
        ));
    }

    let event_prefix = format!("Map.events[id={event_id}].Event");
    let page_prefix = format!("{event_prefix}.pages[id={page_id}].EventPage");
    let events_chunk = unique_chunk(&before, "Map.events")?;
    let pages_path = format!("{event_prefix}.pages");
    let pages_chunk = unique_chunk(&before, &pages_path)?;
    let command_chunk = unique_chunk(&before, &format!("{page_prefix}.event_commands"))?;
    let command_size_chunk = unique_chunk(&before, &format!("{page_prefix}.event_commands_size"))?;

    let command_start = command_chunk.payload_offset;
    let command_end = command_start
        .checked_add(command_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "An LCF chunk range overflowed."))?;
    let command_payload = input.get(command_start..command_end).ok_or_else(|| {
        error(
            "lcf_range_invalid",
            "An LCF chunk range is outside the input.",
        )
    })?;
    let replacement = replace_command_text(command_payload, command_index, &encoded_text)?;
    if replacement == command_payload {
        return Ok(input.to_vec());
    }

    let stored_size_start = command_size_chunk.payload_offset;
    let stored_size_end = stored_size_start
        .checked_add(command_size_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "An LCF size field range overflowed."))?;
    let mut size_cursor = stored_size_start;
    let stored_size = read_varint(input, &mut size_cursor, stored_size_end).map_err(|_| {
        error(
            "command_size_invalid",
            "The stored event command size is malformed.",
        )
    })?;
    if size_cursor != stored_size_end || stored_size as usize != command_payload.len() {
        return Err(error(
            "command_size_mismatch",
            "The stored event command byte count does not match its payload.",
        ));
    }

    let command_patch = Replacement {
        start: command_chunk.offset,
        end: command_end,
        bytes: rebuild_chunk(input, command_chunk, &replacement)?,
    };
    let new_size_payload = encode_varint(u32::try_from(replacement.len()).map_err(|_| {
        error(
            "command_size_overflow",
            "The rewritten command payload exceeds u32.",
        )
    })?);
    let size_patch = Replacement {
        start: command_size_chunk.offset,
        end: stored_size_end,
        bytes: rebuild_chunk(input, command_size_chunk, &new_size_payload)?,
    };

    let page_payload_end = pages_chunk
        .payload_offset
        .checked_add(pages_chunk.size)
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The event page array range overflowed.",
            )
        })?;
    let page_payload = apply_replacements(
        input,
        pages_chunk.payload_offset,
        page_payload_end,
        &[command_patch, size_patch],
    )?;
    let page_patch = Replacement {
        start: pages_chunk.offset,
        end: page_payload_end,
        bytes: rebuild_chunk(input, pages_chunk, &page_payload)?,
    };

    let events_payload_end = events_chunk
        .payload_offset
        .checked_add(events_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The event array range overflowed."))?;
    let events_payload = apply_replacements(
        input,
        events_chunk.payload_offset,
        events_payload_end,
        &[page_patch],
    )?;
    let events_patch = Replacement {
        start: events_chunk.offset,
        end: events_payload_end,
        bytes: rebuild_chunk(input, events_chunk, &events_payload)?,
    };
    let rewritten = apply_replacements(input, 0, input.len(), &[events_patch])?;

    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("lmu") {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten LMU failed structural readback.",
        ));
    }
    let changed_paths = [
        events_chunk.logical_path.as_str(),
        pages_chunk.logical_path.as_str(),
        command_chunk.logical_path.as_str(),
        command_size_chunk.logical_path.as_str(),
    ];
    if !unmodified_chunks_preserved(&before, &after, &changed_paths) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LCF chunk outside the selected dialogue and its enclosing arrays changed.",
        ));
    }
    Ok(rewritten)
}

/// Replaces one existing actor name in an LDB buffer using ASCII bytes only.
///
/// The 12-byte bound and ASCII restriction reflect the first RPG Maker editor
/// experiment. ASCII does not identify the file's effective encoding. This
/// function returns a buffer only: it is not connected to ChangeSet, the
/// Transaction Store, CLI, MCP, or any filesystem writer.
pub fn replace_actor_name_ascii(
    input: &[u8],
    actor_id: u32,
    expected_current_name: &str,
    replacement_name: &str,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_actor_name_ascii(expected_current_name)?;
    validate_actor_name_ascii(replacement_name)?;
    replace_actor_name_bytes(
        input,
        actor_id,
        expected_current_name.as_bytes(),
        replacement_name.as_bytes(),
        "The rewritten actor name bytes do not match the requested ASCII value.",
    )
}

/// Replaces one actor name encoded as Windows-1252 in an LDB buffer.
///
/// Windows-1252 was observed in bytes written by RPG Maker 2003 Steam
/// 1.1.2.1 for a disposable QA sample (`João–Ç` -> `4a 6f e3 6f 96 c7`).
/// This remains an in-memory primitive; callers must separately bind the
/// operation to project encoding evidence and transaction policy.
pub fn replace_actor_name_windows_1252(
    input: &[u8],
    actor_id: u32,
    expected_current_name: &str,
    replacement_name: &str,
) -> Result<Vec<u8>, LosslessEditError> {
    let expected = encode_actor_name_windows_1252(expected_current_name)?;
    let replacement = encode_actor_name_windows_1252(replacement_name)?;
    replace_actor_name_bytes(
        input,
        actor_id,
        &expected,
        &replacement,
        "The rewritten actor name bytes do not match the requested Windows-1252 value.",
    )
}

fn replace_actor_name_bytes(
    input: &[u8],
    actor_id: u32,
    expected_current_name: &[u8],
    replacement_name: &[u8],
    readback_message: &'static str,
) -> Result<Vec<u8>, LosslessEditError> {
    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    if actor_id == 0 {
        return Err(error(
            "actor_id_invalid",
            "An RPG Maker actor ID must be greater than zero.",
        ));
    }
    let actors_chunk = unique_chunk(&before, "Database.actors")?;
    let name_path = format!("Database.actors[id={actor_id}].Actor.name");
    let name_chunk = unique_chunk(&before, &name_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The actor name range overflowed."))?;
    if input.get(name_chunk.payload_offset..name_end) != Some(expected_current_name) {
        return Err(error(
            "actor_name_conflict",
            "The actor name bytes do not match the expected current value.",
        ));
    }

    let actors_payload_end = actors_chunk
        .payload_offset
        .checked_add(actors_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The actors array range overflowed."))?;
    let name_patch = Replacement {
        start: name_chunk.offset,
        end: name_end,
        bytes: rebuild_chunk(input, name_chunk, replacement_name)?,
    };
    let actors_payload = apply_replacements(
        input,
        actors_chunk.payload_offset,
        actors_payload_end,
        &[name_patch],
    )?;
    let actors_patch = Replacement {
        start: actors_chunk.offset,
        end: actors_payload_end,
        bytes: rebuild_chunk(input, actors_chunk, &actors_payload)?,
    };
    let rewritten = apply_replacements(input, 0, input.len(), &[actors_patch])?;

    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("ldb") {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten LDB failed structural readback.",
        ));
    }
    let rewritten_name = unique_chunk(&after, &name_path)?;
    let rewritten_name_end = rewritten_name
        .payload_offset
        .checked_add(rewritten_name.size)
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The rewritten actor name range overflowed.",
            )
        })?;
    if rewritten.get(rewritten_name.payload_offset..rewritten_name_end) != Some(replacement_name) {
        return Err(error("rewrite_readback_failed", readback_message));
    }
    if !unmodified_chunks_preserved(
        &before,
        &after,
        &[
            actors_chunk.logical_path.as_str(),
            name_chunk.logical_path.as_str(),
        ],
    ) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LDB chunk outside the selected actor name and actors array changed.",
        ));
    }
    Ok(rewritten)
}

/// Appends a fresh database actor using only the editor-tested blank defaults.
///
/// The operation requires the next sequential actor ID and preserves all
/// existing actor records byte-for-byte. It supports printable ASCII names
/// and titles only, bounded to 12 bytes. The output is an in-memory LDB
/// buffer; it is not connected to ChangeSet or any filesystem writer.
pub fn append_database_actor(
    input: &[u8],
    actor: &NewDatabaseActor<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_actor_text(actor.name, MAX_ACTOR_NAME_ASCII_BYTES, "actor_name_invalid")?;
    if !actor.title.is_empty() {
        validate_new_actor_text(
            actor.title,
            MAX_NEW_ACTOR_TITLE_ASCII_BYTES,
            "actor_title_invalid",
        )?;
    }
    validate_database_actor_graphic(actor.character_graphic, "character")?;
    validate_database_actor_graphic(actor.face_graphic, "face")?;
    if let Some(curves) = actor.parameter_curves {
        curves.validate()?;
    }
    if let Some(equipment) = actor.initial_equipment {
        equipment.validate()?;
    }
    if let Some(learnings) = actor.skill_learnings {
        ActorSkillLearning::validate_all(learnings)?;
    }
    if actor
        .battler_animation_id
        .is_some_and(|id| id == 0 || id > i32::MAX as u32)
    {
        return Err(error(
            "actor_battler_animation_id_invalid",
            "A selected battler animation ID must be positive and representable as int32.",
        ));
    }
    if actor.class_id == Some(0) {
        return Err(error(
            "actor_class_id_invalid",
            "A selected actor class ID must be greater than zero; omit it for no class.",
        ));
    }
    match (actor.initial_level, actor.final_level) {
        (None, None) => {}
        (Some(initial), Some(final_level))
            if (1..=99).contains(&initial)
                && (1..=99).contains(&final_level)
                && initial <= final_level => {}
        _ => {
            return Err(error(
                "actor_level_bounds_invalid",
                "Actor initial and final levels must be provided together, range from 1 to 99, and initial must not exceed final.",
            ));
        }
    }
    if actor.id == 0 {
        return Err(error(
            "actor_id_invalid",
            "An RPG Maker actor ID must be greater than zero.",
        ));
    }

    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    let actors_chunk = unique_chunk(&before, "Database.actors")?;
    let payload_end = actors_chunk
        .payload_offset
        .checked_add(actors_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The actor array range is invalid."))?;
    let array = input
        .get(actors_chunk.payload_offset..payload_end)
        .ok_or_else(|| error("lcf_range_invalid", "The actor array range is invalid."))?;
    let (count, next_id, records_start, records_end) = scan_database_actor_array(array)?;
    if actor.id != next_id {
        return Err(error(
            "actor_id_not_next",
            "A new actor must use the next sequential ID reported by the database.",
        ));
    }
    let new_count = count
        .checked_add(1)
        .ok_or_else(|| error("actor_array_overflow", "The actor count exceeds u32."))?;

    let actor_record = encode_default_database_actor(actor)?;
    let mut new_array = encode_varint(new_count);
    new_array.extend_from_slice(&array[records_start..records_end]);
    new_array.extend(encode_varint(actor.id));
    new_array.extend_from_slice(&actor_record);

    let array_patch = Replacement {
        start: actors_chunk.offset,
        end: payload_end,
        bytes: rebuild_chunk(input, actors_chunk, &new_array)?,
    };
    let rewritten = apply_replacements(input, 0, input.len(), &[array_patch])?;
    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("ldb") {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten LDB failed structural readback.",
        ));
    }
    let rewritten_actors_chunk = unique_chunk(&after, "Database.actors")?;
    let rewritten_array_end = rewritten_actors_chunk
        .payload_offset
        .checked_add(rewritten_actors_chunk.size)
        .filter(|end| *end <= rewritten.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The rewritten actor array range is invalid.",
            )
        })?;
    let rewritten_array = rewritten
        .get(rewritten_actors_chunk.payload_offset..rewritten_array_end)
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The rewritten actor array range is invalid.",
            )
        })?;
    let (rewritten_count, _, rewritten_records_start, _) =
        scan_database_actor_array(rewritten_array)?;
    if rewritten_count != count + 1 {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten actor count does not match the requested one-record append.",
        ));
    }
    // Compare the serialized records directly, not just their parsed values.
    let mut preserved_records_end = rewritten_records_start;
    for _ in 0..count {
        read_varint(
            rewritten_array,
            &mut preserved_records_end,
            rewritten_array.len(),
        )
        .map_err(|_| {
            error(
                "rewrite_readback_failed",
                "An existing actor ID could not be reread.",
            )
        })?;
        preserved_records_end =
            scan_object_end(rewritten_array, preserved_records_end).map_err(|_| {
                error(
                    "rewrite_readback_failed",
                    "An existing actor record could not be reread.",
                )
            })?;
    }
    if rewritten_array.get(rewritten_records_start..preserved_records_end)
        != array.get(records_start..records_end)
    {
        return Err(error(
            "existing_actor_record_changed",
            "An actor record that existed before creation was not preserved byte-for-byte.",
        ));
    }
    let name_path = format!("Database.actors[id={}].Actor.name", actor.id);
    let name_chunk = unique_chunk(&after, &name_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The actor name range overflowed."))?;
    if rewritten.get(name_chunk.payload_offset..name_end) != Some(actor.name.as_bytes()) {
        return Err(error(
            "rewrite_readback_failed",
            "The new actor name did not match the requested ASCII value.",
        ));
    }
    if !actor.title.is_empty() {
        let title_path = format!("Database.actors[id={}].Actor.title", actor.id);
        let title_chunk = unique_chunk(&after, &title_path)?;
        let title_end = title_chunk
            .payload_offset
            .checked_add(title_chunk.size)
            .ok_or_else(|| error("lcf_range_invalid", "The actor title range overflowed."))?;
        if rewritten.get(title_chunk.payload_offset..title_end) != Some(actor.title.as_bytes()) {
            return Err(error(
                "rewrite_readback_failed",
                "The new actor title did not match the requested ASCII value.",
            ));
        }
    }
    if !existing_chunks_preserved_around_new_actor(&before, &after, actor.id) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LDB chunk outside the actor array changed during actor creation.",
        ));
    }
    for (graphic, name_field, index_field) in [
        (actor.character_graphic, "character_name", "character_index"),
        (actor.face_graphic, "face_name", "face_index"),
    ] {
        if let Some(graphic) = graphic {
            verify_actor_graphic(
                &rewritten,
                &after,
                actor.id,
                graphic,
                name_field,
                index_field,
            )?;
        }
    }
    Ok(rewritten)
}

fn validate_database_actor_graphic(
    graphic: Option<DatabaseActorGraphic<'_>>,
    kind: &'static str,
) -> Result<(), LosslessEditError> {
    let Some(graphic) = graphic else {
        return Ok(());
    };
    if graphic.name.is_empty()
        || graphic.name.len() > MAX_GRAPHIC_FILENAME_BYTES
        || !graphic.name.is_ascii()
        || graphic
            .name
            .bytes()
            .any(|byte| byte.is_ascii_control() || matches!(byte, b'/' | b'\\'))
    {
        return Err(error(
            "actor_graphic_reference_invalid",
            "An actor graphic reference must be a printable ASCII filename from the authorized project snapshot.",
        ));
    }
    let max_index = if kind == "character" { 7 } else { 8 };
    if graphic.index > max_index {
        return Err(error(
            "actor_graphic_index_invalid",
            "The actor graphic index exceeds the range observed for this RPG Maker 2003 field.",
        ));
    }
    Ok(())
}

fn verify_actor_graphic(
    bytes: &[u8],
    report: &AuditReport,
    actor_id: u32,
    graphic: DatabaseActorGraphic<'_>,
    name_field: &str,
    index_field: &str,
) -> Result<(), LosslessEditError> {
    let prefix = format!("Database.actors[id={actor_id}].Actor");
    let name_chunk = unique_chunk(report, &format!("{prefix}.{name_field}"))?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The actor graphic name range is invalid.",
            )
        })?;
    if bytes.get(name_chunk.payload_offset..name_end) != Some(graphic.name.as_bytes()) {
        return Err(error(
            "rewrite_readback_failed",
            "The created actor graphic filename does not match the authorized reference.",
        ));
    }
    let index_chunk = unique_chunk(report, &format!("{prefix}.{index_field}"))?;
    let index_end = index_chunk
        .payload_offset
        .checked_add(index_chunk.size)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The actor graphic index range is invalid.",
            )
        })?;
    let mut cursor = index_chunk.payload_offset;
    let index = read_varint(bytes, &mut cursor, index_end)
        .map_err(|_| error("lcf_range_invalid", "The actor graphic index is malformed."))?;
    if cursor != index_end || index != u32::from(graphic.index) {
        return Err(error(
            "rewrite_readback_failed",
            "The created actor graphic index does not match the authorized reference.",
        ));
    }
    Ok(())
}

/// Returns the sequential skill-record count from a structurally valid LDB.
pub fn database_skill_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.skills")
}

/// Appends a fresh database skill using explicit typed RPG Maker 2003 fields.
///
/// The operation requires the next sequential skill ID and preserves all
/// existing skill records byte-for-byte. It supports printable ASCII text
/// bounded to conservative editor limits. The output is an in-memory LDB
/// buffer; it is not connected to ChangeSet or any filesystem writer.
pub fn append_database_skill(
    input: &[u8],
    skill: &NewDatabaseSkill<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_skill_fields(skill)?;
    let skill_record = encode_database_skill(skill);
    let new_skill_prefix = format!("Database.skills[id={}].Skill.", skill.id);
    let (rewritten, after) = append_database_record(
        input,
        "Database.skills",
        &new_skill_prefix,
        "skill",
        skill.id,
        &skill_record,
    )?;
    let name_path = format!("{new_skill_prefix}name");
    let name_chunk = unique_chunk(&after, &name_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The skill name range overflowed."))?;
    if rewritten.get(name_chunk.payload_offset..name_end) != Some(skill.name.as_bytes()) {
        return Err(error(
            "rewrite_readback_failed",
            "The new skill name did not match the requested ASCII value.",
        ));
    }
    Ok(rewritten)
}

fn validate_skill_ascii(
    text: &str,
    maximum_bytes: usize,
    allow_empty: bool,
    code: &'static str,
) -> Result<(), LosslessEditError> {
    if (!allow_empty && text.trim().is_empty())
        || !text.is_ascii()
        || text.bytes().any(|byte| byte.is_ascii_control())
        || text.len() > maximum_bytes
    {
        return Err(error(
            code,
            "Skill text fields must be printable ASCII within conservative RPG Maker 2003 limits.",
        ));
    }
    Ok(())
}

fn validate_new_skill_fields(skill: &NewDatabaseSkill<'_>) -> Result<(), LosslessEditError> {
    if skill.id == 0 {
        return Err(error(
            "skill_id_invalid",
            "An RPG Maker skill ID must be greater than zero.",
        ));
    }
    validate_skill_ascii(
        skill.name,
        MAX_SKILL_NAME_ASCII_BYTES,
        false,
        "skill_name_invalid",
    )?;
    validate_skill_ascii(
        skill.description,
        MAX_SKILL_DESCRIPTION_ASCII_BYTES,
        true,
        "skill_description_invalid",
    )?;
    validate_skill_ascii(
        skill.using_message1,
        MAX_SKILL_MESSAGE_ASCII_BYTES,
        true,
        "skill_message_invalid",
    )?;
    validate_skill_ascii(
        skill.using_message2,
        MAX_SKILL_MESSAGE_ASCII_BYTES,
        true,
        "skill_message_invalid",
    )?;
    if skill.failure_message > 3
        || skill.skill_type > 32
        || skill.sp_type > 1
        || skill.sp_percent > 100
        || skill.sp_cost > 9_999
        || skill.scope > 4
        || skill.switch_id == 0
        || skill.animation_id == 0
        || skill.animation_id > i32::MAX as u32
        || skill.physical_rate > 10
        || skill.magical_rate > 10
        || skill.variance > 10
        || skill.power > 9_999
        || skill.hit > 100
        || skill
            .battler_animation_id
            .is_some_and(|id| id == 0 || id > i32::MAX as u32)
    {
        return Err(error(
            "skill_field_out_of_range",
            "One or more skill fields exceed RPG Maker 2003 native limits.",
        ));
    }
    if (skill.sp_type == 0 && skill.sp_percent != 0) || (skill.sp_type == 1 && skill.sp_cost != 0) {
        return Err(error(
            "skill_sp_cost_incompatible",
            "Skill SP cost and percentage must match the selected sp_type.",
        ));
    }
    if skill.absorb_damage && skill.scope > 1 {
        return Err(error(
            "skill_absorb_scope_incompatible",
            "Damage absorption is only valid for enemy-targeted skills.",
        ));
    }
    if !skill.affect_hp
        && !skill.affect_sp
        && !skill.affect_attack
        && !skill.affect_defense
        && !skill.affect_spirit
        && !skill.affect_agility
        && !matches!(skill.skill_type, 1..=3)
    {
        return Err(error(
            "skill_effect_missing",
            "A normal or subskill skill must affect at least one parameter.",
        ));
    }
    Ok(())
}

fn encode_database_skill(skill: &NewDatabaseSkill<'_>) -> Vec<u8> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, skill.name.as_bytes());
    if !skill.description.is_empty() {
        push_chunk(&mut record, 0x02, skill.description.as_bytes());
    }
    if !skill.using_message1.is_empty() {
        push_chunk(&mut record, 0x03, skill.using_message1.as_bytes());
    }
    if !skill.using_message2.is_empty() {
        push_chunk(&mut record, 0x04, skill.using_message2.as_bytes());
    }
    if skill.failure_message != 0 {
        push_chunk(
            &mut record,
            0x07,
            &encode_varint(u32::from(skill.failure_message)),
        );
    }
    push_chunk(&mut record, 0x08, &encode_varint(skill.skill_type));
    if skill.sp_type != 0 {
        push_chunk(&mut record, 0x09, &encode_varint(u32::from(skill.sp_type)));
    }
    if skill.sp_percent != 0 {
        push_chunk(
            &mut record,
            0x0a,
            &encode_varint(u32::from(skill.sp_percent)),
        );
    }
    if skill.sp_cost != 0 {
        push_chunk(&mut record, 0x0b, &encode_varint(u32::from(skill.sp_cost)));
    }
    push_chunk(&mut record, 0x0c, &encode_varint(u32::from(skill.scope)));
    if skill.switch_id != 1 {
        push_chunk(&mut record, 0x0d, &encode_varint(skill.switch_id));
    }
    push_chunk(&mut record, 0x0e, &encode_varint(skill.animation_id));
    push_chunk(&mut record, 0x12, &[u8::from(skill.occasion_field)]);
    push_chunk(&mut record, 0x13, &[u8::from(skill.occasion_battle)]);
    push_chunk(
        &mut record,
        0x15,
        &encode_varint(u32::from(skill.physical_rate)),
    );
    push_chunk(
        &mut record,
        0x16,
        &encode_varint(u32::from(skill.magical_rate)),
    );
    push_chunk(&mut record, 0x17, &encode_varint(u32::from(skill.variance)));
    push_chunk(&mut record, 0x18, &encode_varint(u32::from(skill.power)));
    push_chunk(&mut record, 0x19, &encode_varint(u32::from(skill.hit)));
    for (chunk_id, enabled) in [
        (0x1f_u32, skill.affect_hp),
        (0x20, skill.affect_sp),
        (0x21, skill.affect_attack),
        (0x22, skill.affect_defense),
        (0x23, skill.affect_spirit),
        (0x24, skill.affect_agility),
        (0x25, skill.absorb_damage),
        (0x26, skill.ignore_defense),
    ] {
        if enabled {
            push_chunk(&mut record, chunk_id, &[1]);
        }
    }
    if let Some(battler_animation_id) = skill.battler_animation_id {
        push_chunk(&mut record, 0x31, &encode_varint(battler_animation_id));
    }
    record.extend(encode_varint(0));
    record
}

fn database_collection_record_count(
    input: &[u8],
    collection_path: &str,
) -> Result<u32, LosslessEditError> {
    let report = lcf_audit::audit_bytes(input);
    if report.status != "ok" || report.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    let collection_chunk = unique_chunk(&report, collection_path)?;
    let end = collection_chunk
        .payload_offset
        .checked_add(collection_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The database array range is invalid."))?;
    let array = input
        .get(collection_chunk.payload_offset..end)
        .ok_or_else(|| error("lcf_range_invalid", "The database array range is invalid."))?;
    let (count, _, _, _) = scan_database_sequential_array(array)?;
    Ok(count)
}

fn append_database_record(
    input: &[u8],
    collection_path: &str,
    new_record_prefix: &str,
    label: &str,
    new_id: u32,
    record_payload: &[u8],
) -> Result<(Vec<u8>, AuditReport), LosslessEditError> {
    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    let collection_chunk = unique_chunk(&before, collection_path)?;
    let payload_end = collection_chunk
        .payload_offset
        .checked_add(collection_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The database array range is invalid."))?;
    let array = input
        .get(collection_chunk.payload_offset..payload_end)
        .ok_or_else(|| error("lcf_range_invalid", "The database array range is invalid."))?;
    let (count, next_id, records_start, records_end) = scan_database_sequential_array(array)?;
    if new_id != next_id {
        return Err(error(
            if label == "skill" {
                "skill_id_not_next"
            } else {
                "actor_id_not_next"
            },
            "A new record must use the next sequential ID reported by the database.",
        ));
    }
    let new_count = count
        .checked_add(1)
        .ok_or_else(|| error("database_array_overflow", "The record count exceeds u32."))?;

    let mut new_array = encode_varint(new_count);
    new_array.extend_from_slice(&array[records_start..records_end]);
    new_array.extend(encode_varint(new_id));
    new_array.extend_from_slice(record_payload);

    let array_patch = Replacement {
        start: collection_chunk.offset,
        end: payload_end,
        bytes: rebuild_chunk(input, collection_chunk, &new_array)?,
    };
    let rewritten = apply_replacements(input, 0, input.len(), &[array_patch])?;
    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("ldb") {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten LDB failed structural readback.",
        ));
    }
    let rewritten_chunk = unique_chunk(&after, collection_path)?;
    let rewritten_array_end = rewritten_chunk
        .payload_offset
        .checked_add(rewritten_chunk.size)
        .filter(|end| *end <= rewritten.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The rewritten database array range is invalid.",
            )
        })?;
    let rewritten_array = rewritten
        .get(rewritten_chunk.payload_offset..rewritten_array_end)
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The rewritten database array range is invalid.",
            )
        })?;
    let (rewritten_count, _, rewritten_records_start, _) =
        scan_database_sequential_array(rewritten_array)?;
    if rewritten_count != count + 1 {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten record count does not match the requested one-record append.",
        ));
    }
    let mut preserved_records_end = rewritten_records_start;
    for _ in 0..count {
        read_varint(
            rewritten_array,
            &mut preserved_records_end,
            rewritten_array.len(),
        )
        .map_err(|_| {
            error(
                "rewrite_readback_failed",
                "An existing record ID could not be reread.",
            )
        })?;
        preserved_records_end =
            scan_object_end(rewritten_array, preserved_records_end).map_err(|_| {
                error(
                    "rewrite_readback_failed",
                    "An existing database record could not be reread.",
                )
            })?;
    }
    if rewritten_array.get(rewritten_records_start..preserved_records_end)
        != array.get(records_start..records_end)
    {
        return Err(error(
            if label == "skill" {
                "existing_skill_record_changed"
            } else {
                "existing_actor_record_changed"
            },
            "A record that existed before creation was not preserved byte-for-byte.",
        ));
    }
    if !existing_chunks_preserved_around_new_record(
        &before,
        &after,
        collection_path,
        new_record_prefix,
    ) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LDB chunk outside the target database array changed during creation.",
        ));
    }
    Ok((rewritten, after))
}

fn scan_database_sequential_array(
    array: &[u8],
) -> Result<(u32, u32, usize, usize), LosslessEditError> {
    let mut cursor = 0;
    let count = read_varint(array, &mut cursor, array.len()).map_err(|_| {
        error(
            "database_array_invalid",
            "The database record count is malformed.",
        )
    })?;
    if count >= 65_535 {
        return Err(error(
            "database_array_invalid",
            "The database array has reached the conservative 65,535-record limit.",
        ));
    }
    let records_start = cursor;
    let mut maximum_id = 0;
    for _ in 0..count {
        let id = read_varint(array, &mut cursor, array.len()).map_err(|_| {
            error(
                "database_array_invalid",
                "A database record ID is malformed.",
            )
        })?;
        if id == 0 || id <= maximum_id {
            return Err(error(
                "database_array_invalid",
                "Database record IDs must be positive, unique and strictly increasing.",
            ));
        }
        maximum_id = id;
        cursor = scan_object_end(array, cursor)
            .map_err(|_| error("database_array_invalid", "A database record is malformed."))?;
    }
    if cursor != array.len() {
        return Err(error(
            "database_array_invalid",
            "The database array has trailing or malformed bytes.",
        ));
    }
    let next_id = maximum_id.checked_add(1).ok_or_else(|| {
        error(
            "database_array_overflow",
            "The next database record ID exceeds u32.",
        )
    })?;
    Ok((count, next_id, records_start, cursor))
}

fn existing_chunks_preserved_around_new_record(
    before: &AuditReport,
    after: &AuditReport,
    collection_path: &str,
    new_record_prefix: &str,
) -> bool {
    let fingerprints = |report: &AuditReport| {
        let mut result = BTreeMap::new();
        for chunk in &report.chunks {
            if chunk.logical_path == collection_path
                || chunk.logical_path.starts_with(new_record_prefix)
            {
                continue;
            }
            *result
                .entry((
                    chunk.logical_path.clone(),
                    chunk.id,
                    chunk.size,
                    chunk.payload_sha256.clone(),
                ))
                .or_insert(0_usize) += 1;
        }
        result
    };
    fingerprints(before) == fingerprints(after)
}

/// Returns the sequential actor-record count from a structurally valid LDB.
pub fn database_actor_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.actors")
}

fn existing_chunks_preserved_around_new_actor(
    before: &AuditReport,
    after: &AuditReport,
    actor_id: u32,
) -> bool {
    let new_actor_prefix = format!("Database.actors[id={actor_id}].Actor.");
    let fingerprints = |report: &AuditReport| {
        let mut result = BTreeMap::new();
        for chunk in &report.chunks {
            if chunk.logical_path == "Database.actors"
                || chunk.logical_path.starts_with(&new_actor_prefix)
            {
                continue;
            }
            *result
                .entry((
                    chunk.logical_path.clone(),
                    chunk.id,
                    chunk.size,
                    chunk.payload_sha256.clone(),
                ))
                .or_insert(0_usize) += 1;
        }
        result
    };
    fingerprints(before) == fingerprints(after)
}

fn validate_new_actor_text(
    text: &str,
    maximum_bytes: usize,
    code: &'static str,
) -> Result<(), LosslessEditError> {
    if text.trim().is_empty()
        || !text.is_ascii()
        || text.bytes().any(|byte| byte.is_ascii_control())
        || text.len() > maximum_bytes
    {
        return Err(error(
            code,
            "The experimental actor text must be printable ASCII within the conservative 12-byte limit.",
        ));
    }
    Ok(())
}

fn scan_database_actor_array(array: &[u8]) -> Result<(u32, u32, usize, usize), LosslessEditError> {
    let mut cursor = 0;
    let count = read_varint(array, &mut cursor, array.len())
        .map_err(|_| error("actor_array_invalid", "The actor count is malformed."))?;
    if count >= 65_535 {
        return Err(error(
            "actor_array_invalid",
            "The actor array has reached the conservative 65,535-record limit.",
        ));
    }
    let records_start = cursor;
    let mut maximum_id = 0;
    for _ in 0..count {
        let id = read_varint(array, &mut cursor, array.len())
            .map_err(|_| error("actor_array_invalid", "An actor ID is malformed."))?;
        if id == 0 || id <= maximum_id {
            return Err(error(
                "actor_array_invalid",
                "Actor IDs must be positive, unique and strictly increasing.",
            ));
        }
        maximum_id = id;
        cursor = scan_object_end(array, cursor)
            .map_err(|_| error("actor_array_invalid", "An actor record is malformed."))?;
    }
    if cursor != array.len() {
        return Err(error(
            "actor_array_invalid",
            "The actor array has trailing or malformed bytes.",
        ));
    }
    let next_id = maximum_id
        .checked_add(1)
        .ok_or_else(|| error("actor_array_overflow", "The next actor ID exceeds u32."))?;
    Ok((count, next_id, records_start, cursor))
}

fn encode_default_database_actor(
    actor: &NewDatabaseActor<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    let parameters = actor
        .parameter_curves
        .map(ActorParameterCurves::encode_lcf_payload)
        .unwrap_or_else(|| {
            let mut parameters = Vec::with_capacity(99 * 6 * 2);
            for default_value in [1_i16, 0, 1, 1, 1, 1] {
                for _ in 0..99 {
                    parameters.extend_from_slice(&default_value.to_le_bytes());
                }
            }
            parameters
        });
    let equipment = actor
        .initial_equipment
        .map(|equipment| equipment.encode_lcf_payload())
        .unwrap_or([0; 10]);
    let battler_animation = actor.battler_animation_id.map(encode_varint);
    let mut commands = Vec::with_capacity(7 * 4);
    for _ in 0..7 {
        commands.extend_from_slice(&(-1_i32).to_le_bytes());
    }

    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, actor.name.as_bytes());
    if !actor.title.is_empty() {
        push_chunk(&mut record, 0x02, actor.title.as_bytes());
    }
    if let Some(graphic) = actor.character_graphic {
        push_chunk(&mut record, 0x03, graphic.name.as_bytes());
        push_chunk(&mut record, 0x04, &encode_varint(u32::from(graphic.index)));
    }
    if let Some(graphic) = actor.face_graphic {
        push_chunk(&mut record, 0x0f, graphic.name.as_bytes());
        push_chunk(&mut record, 0x10, &encode_varint(u32::from(graphic.index)));
    }
    if let Some(class_id) = actor.class_id {
        push_chunk(&mut record, 0x39, &encode_varint(class_id));
    }
    if let (Some(initial_level), Some(final_level)) = (actor.initial_level, actor.final_level) {
        push_chunk(&mut record, 0x07, &encode_varint(u32::from(initial_level)));
        push_chunk(&mut record, 0x08, &encode_varint(u32::from(final_level)));
    }
    push_chunk(&mut record, 0x1f, &parameters);
    push_chunk(&mut record, 0x33, &equipment);
    if let Some(animation_id) = battler_animation {
        push_chunk(&mut record, 0x3e, &animation_id);
    }
    let learnings = actor
        .skill_learnings
        .map(encode_actor_skill_learnings)
        .unwrap_or_else(|| vec![0]);
    push_chunk(&mut record, 0x3f, &learnings);
    push_chunk(&mut record, 0x48, &[]);
    push_chunk(&mut record, 0x4a, &[]);
    push_chunk(&mut record, 0x50, &commands);
    record.extend(encode_varint(0));
    Ok(record)
}

fn encode_actor_skill_learnings(learnings: &[ActorSkillLearning]) -> Vec<u8> {
    let mut array = encode_varint(learnings.len() as u32);
    for (index, learning) in learnings.iter().enumerate() {
        array.extend(encode_varint(index as u32 + 1));
        let mut record = Vec::new();
        push_chunk(&mut record, 0x01, &encode_varint(u32::from(learning.level)));
        push_chunk(&mut record, 0x02, &encode_varint(learning.skill_id));
        record.push(0);
        array.extend(record);
    }
    array
}

fn validate_actor_name_ascii(name: &str) -> Result<(), LosslessEditError> {
    if name.is_empty() || !name.is_ascii() || name.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(error(
            "actor_name_ascii_invalid",
            "The experimental actor name must be non-empty ASCII without control bytes.",
        ));
    }
    if name.len() > MAX_ACTOR_NAME_ASCII_BYTES {
        return Err(error(
            "actor_name_too_large",
            "The experimental actor name exceeds the 12-byte editor limit.",
        ));
    }
    Ok(())
}

fn encode_actor_name_windows_1252(name: &str) -> Result<Vec<u8>, LosslessEditError> {
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err(error(
            "actor_name_text_invalid",
            "The actor name must be non-empty and contain no control characters.",
        ));
    }
    let (bytes, _, had_errors) = WINDOWS_1252.encode(name);
    if had_errors {
        return Err(error(
            "actor_name_not_representable",
            "The actor name contains characters that Windows-1252 cannot represent.",
        ));
    }
    if name.chars().count() > MAX_ACTOR_NAME_WINDOWS_1252_BYTES
        || bytes.len() > MAX_ACTOR_NAME_WINDOWS_1252_BYTES
    {
        return Err(error(
            "actor_name_too_large",
            "The actor name exceeds the 12-character Windows-1252 editor limit.",
        ));
    }
    Ok(bytes.into_owned())
}

/// Appends one new stationary action-button NPC with a single greeting line.
///
/// Existing event records are copied byte-for-byte. Only the Map.events array
/// chunk is rebuilt; the new record is generated from an explicit minimal
/// schema and is never based on an existing event template. The returned LMU
/// remains an in-memory preview and is not persisted by this module.
pub fn append_npc_event(
    input: &[u8],
    event: &NewNpcEvent<'_>,
    encoding: &str,
) -> Result<Vec<u8>, LosslessEditError> {
    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("lmu") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LMU supported by the current schema.",
        ));
    }
    if event.id == 0 || event.layer > 2 || event.character_index > 7 {
        return Err(error(
            "npc_event_invalid",
            "The NPC event ID, layer or charset index is outside the supported range.",
        ));
    }
    if event.name.trim().is_empty()
        || event.name.chars().any(char::is_control)
        || event.greeting.trim().is_empty()
        || event
            .greeting
            .chars()
            .any(|character| matches!(character, '\0' | '\n' | '\r'))
    {
        return Err(error(
            "npc_event_text_invalid",
            "The NPC name and greeting must be non-empty and contain no control characters or line breaks.",
        ));
    }
    if event.character_name.trim().is_empty()
        || event.character_name.len() > MAX_GRAPHIC_FILENAME_BYTES
        || event.character_name.contains('/')
        || event.character_name.contains('\\')
        || event.character_name.chars().any(char::is_control)
    {
        return Err(error(
            "npc_graphic_reference_invalid",
            "The NPC graphic must be a simple, non-empty charset filename.",
        ));
    }

    let charset = Encoding::for_label(encoding.trim().as_bytes()).ok_or_else(|| {
        error(
            "encoding_unsupported",
            "The requested text encoding is unsupported.",
        )
    })?;
    let encode_text = |text: &str, limit: usize, code: &'static str| {
        let (bytes, _, had_errors) = charset.encode(text);
        if had_errors {
            return Err(error(
                "text_not_representable",
                "The NPC text cannot be represented in the requested project encoding.",
            ));
        }
        if bytes.len() > limit {
            return Err(error(
                code,
                "An encoded NPC text field exceeds its byte limit.",
            ));
        }
        Ok(bytes.into_owned())
    };
    let name = encode_text(event.name, MAX_EVENT_NAME_BYTES, "npc_event_name_too_large")?;
    let graphic = encode_text(
        event.character_name,
        MAX_GRAPHIC_FILENAME_BYTES,
        "npc_graphic_reference_invalid",
    )?;
    let greeting = encode_text(
        event.greeting,
        MAX_MESSAGE_LINE_BYTES,
        "message_line_too_large",
    )?;

    let events_chunk = unique_chunk(&before, "Map.events")?;
    let array_start = events_chunk.payload_offset;
    let array_end = array_start
        .checked_add(events_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The map event array range is invalid."))?;
    let array = input
        .get(array_start..array_end)
        .ok_or_else(|| error("lcf_range_invalid", "The map event array range is invalid."))?;
    let (count, next_id, records_start, existing_end) = scan_event_array(array)?;
    if count == 0 || event.id != next_id {
        return Err(error(
            "npc_event_id_not_next",
            "The first supported NPC preview requires the next sequential event ID.",
        ));
    }

    let commands = encode_greeting_commands(&greeting)?;
    let event_record = encode_npc_event_record(event, &name, &graphic, &commands)?;
    let mut new_array = Vec::with_capacity(array.len() + event_record.len() + 5);
    new_array.extend(encode_varint(count.checked_add(1).ok_or_else(|| {
        error(
            "event_array_count_overflow",
            "The map event count exceeds u32.",
        )
    })?));
    new_array.extend_from_slice(array.get(records_start..existing_end).ok_or_else(|| {
        error(
            "event_array_invalid",
            "The existing map event array is malformed.",
        )
    })?);
    new_array.extend(encode_varint(event.id));
    new_array.extend_from_slice(&event_record);

    let events_end = array_end;
    let events_patch = Replacement {
        start: events_chunk.offset,
        end: events_end,
        bytes: rebuild_chunk(input, events_chunk, &new_array)?,
    };
    let rewritten = apply_replacements(input, 0, input.len(), &[events_patch])?;
    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("lmu") {
        return Err(error(
            "rewrite_readback_failed",
            "The new NPC LMU buffer failed structural readback.",
        ));
    }
    let new_event_prefix = format!("Map.events[id={}].Event", event.id);
    if !after.chunks.iter().any(|chunk| {
        chunk.logical_path == format!("{new_event_prefix}.pages[id=1].EventPage.event_commands")
    }) {
        return Err(error(
            "rewrite_readback_failed",
            "The new NPC event and its page were not present after structural readback.",
        ));
    }
    if !existing_event_chunks_preserved(&before, &after, event.id)
        || !chunks_outside_events_preserved(&before, &after)
    {
        return Err(error(
            "unmodified_chunk_changed",
            "An existing event or a chunk outside Map.events changed while appending the NPC.",
        ));
    }
    Ok(rewritten)
}

/// Appends the bounded two-page, switch-backed NPC profile used by R07-B04A.
/// The switch must be verified against the authorized snapshot by the caller.
pub fn append_npc_event_with_pages(
    input: &[u8],
    event: &NewNpcEvent<'_>,
    pages: &[NpcPageSpec],
    encoding: &str,
) -> Result<Vec<u8>, LosslessEditError> {
    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("lmu") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a supported LMU.",
        ));
    }
    if event.id == 0 || event.layer > 2 || !(1..=2).contains(&pages.len()) {
        return Err(error(
            "npc_pages_unsupported",
            "This profile requires one supported page or the existing two-page profile and a valid event ID/layer.",
        ));
    }
    if event.name.trim().is_empty() || event.name.chars().any(char::is_control) {
        return Err(error("npc_event_text_invalid", "The NPC name is invalid."));
    }
    if pages.windows(2).any(|pair| {
        pair[0].movement != pair[1].movement || pair[0].movement_route != pair[1].movement_route
    }) {
        return Err(error(
            "npc_page_profile_invalid",
            "All pages in this profile must use the same movement and route.",
        ));
    }
    if event.character_name.trim().is_empty()
        || event.character_name.len() > MAX_GRAPHIC_FILENAME_BYTES
        || event.character_name.contains('/')
        || event.character_name.contains('\\')
        || event.character_name.chars().any(char::is_control)
    {
        return Err(error(
            "npc_graphic_reference_invalid",
            "The NPC graphic must be a simple charset filename.",
        ));
    }
    for (index, page) in pages.iter().enumerate() {
        if page.id != u32::try_from(index + 1).unwrap_or(u32::MAX)
            || page.order != u8::try_from(index + 1).unwrap_or(u8::MAX)
            || page.layer > 2
            || page.character_index > 7
            || page.trigger != NpcTrigger::Action
            || page.layer != event.layer
            || page.character_name != event.character_name
            || page.character_index != event.character_index
        {
            return Err(error(
                "npc_page_profile_invalid",
                "Page order, movement, trigger, graphic or layer is inconsistent.",
            ));
        }
    }

    let charset = Encoding::for_label(encoding.trim().as_bytes()).ok_or_else(|| {
        error(
            "encoding_unsupported",
            "The requested text encoding is unsupported.",
        )
    })?;
    let greeting_matches = pages
        .first()
        .and_then(|page| page.commands.first())
        .is_some_and(|command| match command {
            NpcCommand::ShowMessage { lines } => {
                lines.first().is_some_and(|line| line == event.greeting)
            }
            NpcCommand::ActivateSwitch { .. }
            | NpcCommand::ModifyVariable { .. }
            | NpcCommand::ShowChoices { .. } => false,
        });
    if !greeting_matches {
        return Err(error(
            "npc_dialogue_mismatch",
            "The first page message must match the reviewed NPC greeting.",
        ));
    }
    let encode_text = |text: &str, limit: usize| -> Result<Vec<u8>, LosslessEditError> {
        if text.trim().is_empty() || text.chars().any(|c| matches!(c, '\0' | '\n' | '\r')) {
            return Err(error(
                "npc_event_text_invalid",
                "NPC message lines must be non-empty single lines.",
            ));
        }
        let (bytes, _, had_errors) = charset.encode(text);
        if had_errors {
            return Err(error(
                "text_not_representable",
                "NPC text cannot be represented in the project encoding.",
            ));
        }
        if bytes.len() > limit {
            return Err(error(
                "message_line_too_large",
                "An NPC message exceeds the encoded byte limit.",
            ));
        }
        Ok(bytes.into_owned())
    };
    let name = encode_text(event.name, MAX_EVENT_NAME_BYTES)?;
    let encoded_pages = if pages.len() == 1 {
        let page = &pages[0];
        if page.condition != NpcPageCondition::Unconditional {
            return Err(error(
                "npc_page_profile_invalid",
                "A one-page NPC must have an unconditional page.",
            ));
        }
        let lines = match page.commands.first() {
            Some(NpcCommand::ShowMessage { lines }) => lines,
            _ => {
                return Err(error(
                    "npc_page_profile_invalid",
                    "A one-page NPC must begin with a supported greeting.",
                ));
            }
        };
        if lines.is_empty() || lines.len() > 4 {
            return Err(error(
                "npc_page_profile_invalid",
                "The greeting must contain one to four message lines.",
            ));
        }
        let mut commands = encode_page_commands(
            &lines
                .iter()
                .map(|line| encode_text(line, MAX_MESSAGE_LINE_BYTES))
                .collect::<Result<Vec<_>, _>>()?,
            None,
            None,
        )?;
        if let [
            NpcCommand::ShowMessage { .. },
            NpcCommand::ShowChoices {
                cancel_behavior,
                choices,
            },
        ] = &page.commands[..]
        {
            // The greeting encoder above ends the command list; remove that terminator
            // before appending the one-level native choice block.
            commands.truncate(
                commands
                    .len()
                    .saturating_sub(EVENT_COMMAND_TERMINATOR.len()),
            );
            encode_choice_block(&mut commands, cancel_behavior, choices, &encode_text)?;
            commands.extend_from_slice(&EVENT_COMMAND_TERMINATOR);
        } else if page.commands.len() != 1 {
            return Err(error(
                "npc_page_profile_invalid",
                "A one-page NPC supports a greeting alone or one bounded choice block after the greeting.",
            ));
        }
        if commands.len() > MAX_EVENT_COMMAND_BYTES {
            return Err(error(
                "event_commands_too_large",
                "The NPC commands exceed the experimental limit.",
            ));
        }
        vec![encode_npc_page_record(page, &commands)?]
    } else {
        let [first, second] = pages else {
            unreachable!()
        };
        let NpcPageCondition::Unconditional = first.condition else {
            return Err(error(
                "npc_page_profile_invalid",
                "The first page of a two-page NPC must be unconditional.",
            ));
        };
        let Some(NpcCommand::ShowMessage { lines: first_lines }) = first.commands.first() else {
            return Err(error(
                "npc_page_profile_invalid",
                "The first page must begin with a message.",
            ));
        };
        let Some(NpcCommand::ShowMessage {
            lines: second_lines,
        }) = second.commands.first()
        else {
            return Err(error(
                "npc_page_profile_invalid",
                "The second page must contain a supported message.",
            ));
        };
        if first_lines.is_empty() || second_lines.is_empty() {
            return Err(error(
                "npc_page_profile_invalid",
                "Both pages require at least one message line.",
            ));
        }

        let (variable_change, switch_id) = match first.commands.as_slice() {
            [
                NpcCommand::ShowMessage { .. },
                NpcCommand::ActivateSwitch { switch_id },
            ] => (None, Some(*switch_id)),
            [
                NpcCommand::ShowMessage { .. },
                NpcCommand::ModifyVariable {
                    variable_id,
                    operation,
                    value,
                },
                NpcCommand::ActivateSwitch { switch_id },
            ] => {
                validate_variable_change(*variable_id, *operation, *value)?;
                (Some((*variable_id, *operation, *value)), Some(*switch_id))
            }
            [
                NpcCommand::ShowMessage { .. },
                NpcCommand::ModifyVariable {
                    variable_id,
                    operation,
                    value,
                },
            ] => {
                validate_variable_change(*variable_id, *operation, *value)?;
                (Some((*variable_id, *operation, *value)), None)
            }
            _ => {
                return Err(error(
                    "npc_page_profile_invalid",
                    "Supported two-page profiles are message+switch, message+variable change, or message+variable change+switch on page 1.",
                ));
            }
        };
        if switch_id == Some(0) {
            return Err(error(
                "npc_page_profile_invalid",
                "The page switch ID must be positive when present.",
            ));
        }
        match (&second.condition, variable_change) {
            (
                NpcPageCondition::SwitchOn {
                    switch_id: page_switch,
                },
                None,
            ) if Some(*page_switch) == switch_id => {}
            (
                NpcPageCondition::SwitchOnAndVariableCompare {
                    switch_id: page_switch,
                    variable_id: page_variable,
                    ..
                },
                Some((variable_id, _, _)),
            ) if Some(*page_switch) == switch_id && *page_variable == variable_id => {}
            (
                NpcPageCondition::VariableCompare {
                    variable_id: page_variable,
                    ..
                },
                Some((variable_id, _, _)),
            ) if switch_id.is_none() && *page_variable == variable_id => {}
            _ => {
                return Err(error(
                    "npc_page_profile_invalid",
                    "The second page must match the first page switch and/or modified variable.",
                ));
            }
        }
        let mut encoded_pages = Vec::with_capacity(2);
        for (page_index, page) in pages.iter().enumerate() {
            let NpcCommand::ShowMessage { lines } = &page.commands[0] else {
                unreachable!()
            };
            let encoded_lines = lines
                .iter()
                .map(|line| encode_text(line, MAX_MESSAGE_LINE_BYTES))
                .collect::<Result<Vec<_>, _>>()?;
            let commands = encode_page_commands(
                &encoded_lines,
                (page_index == 0).then_some(variable_change).flatten(),
                (page_index == 0).then_some(switch_id).flatten(),
            )?;
            encoded_pages.push(encode_npc_page_record(page, &commands)?);
        }
        encoded_pages
    };

    let events_chunk = unique_chunk(&before, "Map.events")?;
    let array_start = events_chunk.payload_offset;
    let array_end = array_start
        .checked_add(events_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The map event array range is invalid."))?;
    let array = input
        .get(array_start..array_end)
        .ok_or_else(|| error("lcf_range_invalid", "The map event array range is invalid."))?;
    let (count, next_id, records_start, existing_end) = scan_event_array(array)?;
    if count == 0 || event.id != next_id {
        return Err(error(
            "npc_event_id_not_next",
            "The NPC ID must be the next sequential event ID.",
        ));
    }
    let event_record = encode_npc_event_record_pages(event, &name, &encoded_pages)?;
    let mut new_array = Vec::with_capacity(array.len() + event_record.len() + 5);
    new_array.extend(encode_varint(count.checked_add(1).ok_or_else(|| {
        error(
            "event_array_count_overflow",
            "The map event count exceeds u32.",
        )
    })?));
    new_array.extend_from_slice(array.get(records_start..existing_end).ok_or_else(|| {
        error(
            "event_array_invalid",
            "The existing event array is malformed.",
        )
    })?);
    new_array.extend(encode_varint(event.id));
    new_array.extend_from_slice(&event_record);
    let rewritten = apply_replacements(
        input,
        0,
        input.len(),
        &[Replacement {
            start: events_chunk.offset,
            end: array_end,
            bytes: rebuild_chunk(input, events_chunk, &new_array)?,
        }],
    )?;
    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("lmu") {
        return Err(error(
            "rewrite_readback_failed",
            "The two-page NPC LMU failed structural readback.",
        ));
    }
    if !existing_event_chunks_preserved(&before, &after, event.id)
        || !chunks_outside_events_preserved(&before, &after)
    {
        return Err(error(
            "unmodified_chunk_changed",
            "An existing event record or chunk outside Map.events changed while appending the NPC.",
        ));
    }
    Ok(rewritten)
}

fn existing_event_chunks_preserved(before: &AuditReport, after: &AuditReport, new_id: u32) -> bool {
    let prefix = format!("Map.events[id={new_id}].Event");
    let fingerprints = |report: &AuditReport| {
        let mut chunks = BTreeMap::new();
        for chunk in &report.chunks {
            if chunk.logical_path.starts_with("Map.events[id=")
                && !chunk.logical_path.starts_with(&prefix)
            {
                *chunks
                    .entry((
                        chunk.logical_path.clone(),
                        chunk.id,
                        chunk.size,
                        chunk.payload_sha256.clone(),
                    ))
                    .or_insert(0_usize) += 1;
            }
        }
        chunks
    };
    fingerprints(before) == fingerprints(after)
}

fn chunks_outside_events_preserved(before: &AuditReport, after: &AuditReport) -> bool {
    let fingerprints = |report: &AuditReport| {
        let mut chunks = BTreeMap::new();
        for chunk in &report.chunks {
            if !chunk.logical_path.starts_with("Map.events") {
                *chunks
                    .entry((
                        chunk.logical_path.clone(),
                        chunk.id,
                        chunk.size,
                        chunk.payload_sha256.clone(),
                    ))
                    .or_insert(0_usize) += 1;
            }
        }
        chunks
    };
    fingerprints(before) == fingerprints(after)
}

fn scan_event_array(array: &[u8]) -> Result<(u32, u32, usize, usize), LosslessEditError> {
    let mut cursor = 0;
    let count = read_varint(array, &mut cursor, array.len())
        .map_err(|_| error("event_array_invalid", "The map event count is malformed."))?;
    if count > 65_535 {
        return Err(error(
            "event_array_invalid",
            "The map event count is outside the supported limit.",
        ));
    }
    let records_start = cursor;
    let mut maximum_id = 0;
    for _ in 0..count {
        let id = read_varint(array, &mut cursor, array.len())
            .map_err(|_| error("event_array_invalid", "A map event ID is malformed."))?;
        if id == 0 || id <= maximum_id {
            return Err(error(
                "event_array_invalid",
                "Map event IDs must be positive and strictly increasing.",
            ));
        }
        maximum_id = id;
        cursor = scan_object_end(array, cursor)?;
    }
    if cursor != array.len() {
        return Err(error(
            "event_array_invalid",
            "The map event array has trailing or malformed bytes.",
        ));
    }
    let next_id = maximum_id.checked_add(1).ok_or_else(|| {
        error(
            "event_array_count_overflow",
            "The next event ID exceeds u32.",
        )
    })?;
    Ok((count, next_id, records_start, cursor))
}

fn scan_object_end(input: &[u8], mut cursor: usize) -> Result<usize, LosslessEditError> {
    loop {
        let id = read_varint(input, &mut cursor, input.len())
            .map_err(|_| error("event_array_invalid", "An event object is truncated."))?;
        if id == 0 {
            return Ok(cursor);
        }
        let size = read_varint(input, &mut cursor, input.len())
            .map_err(|_| error("event_array_invalid", "An event chunk size is malformed."))?
            as usize;
        cursor = cursor
            .checked_add(size)
            .filter(|end| *end <= input.len())
            .ok_or_else(|| error("event_array_invalid", "An event chunk exceeds its array."))?;
    }
}

fn encode_npc_event_record(
    event: &NewNpcEvent<'_>,
    name: &[u8],
    graphic: &[u8],
    commands: &[u8],
) -> Result<Vec<u8>, LosslessEditError> {
    let mut condition = Vec::new();
    push_chunk(&mut condition, 0x01, &[0]);
    for (id, value) in [
        (0x02, 1),
        (0x03, 1),
        (0x04, 1),
        (0x05, 0),
        (0x06, 1),
        (0x07, 1),
        (0x08, 0),
        (0x09, 0),
        (0x0a, 1),
    ] {
        push_chunk(&mut condition, id, &encode_varint(value));
    }
    condition.push(0);

    let mut route = Vec::new();
    push_chunk(&mut route, 0x0b, &encode_varint(0));
    push_chunk(&mut route, 0x0c, &[]);
    push_chunk(&mut route, 0x15, &encode_varint(1));
    push_chunk(&mut route, 0x16, &encode_varint(0));
    route.push(0);

    let mut page = Vec::new();
    push_chunk(&mut page, 0x02, &condition);
    push_chunk(&mut page, 0x15, graphic);
    push_chunk(
        &mut page,
        0x16,
        &encode_varint(u32::from(event.character_index)),
    );
    push_chunk(&mut page, 0x17, &encode_varint(2));
    push_chunk(&mut page, 0x18, &encode_varint(1));
    push_chunk(&mut page, 0x19, &encode_varint(0));
    push_chunk(&mut page, 0x1f, &encode_varint(0));
    push_chunk(&mut page, 0x20, &encode_varint(3));
    push_chunk(&mut page, 0x21, &encode_varint(0));
    push_chunk(&mut page, 0x22, &encode_varint(u32::from(event.layer)));
    push_chunk(&mut page, 0x23, &encode_varint(0));
    push_chunk(&mut page, 0x24, &encode_varint(0));
    push_chunk(&mut page, 0x25, &encode_varint(3));
    push_chunk(&mut page, 0x29, &route);
    push_chunk(
        &mut page,
        0x33,
        &encode_varint(u32::try_from(commands.len()).map_err(|_| {
            error(
                "event_commands_too_large",
                "The NPC event commands exceed u32.",
            )
        })?),
    );
    push_chunk(&mut page, 0x34, commands);
    page.push(0);

    let mut pages = encode_varint(1);
    pages.extend(encode_varint(1));
    pages.extend(page);

    let mut event_record = Vec::new();
    push_chunk(&mut event_record, 0x01, name);
    push_chunk(&mut event_record, 0x02, &encode_varint(event.x));
    push_chunk(&mut event_record, 0x03, &encode_varint(event.y));
    push_chunk(&mut event_record, 0x05, &pages);
    event_record.push(0);
    Ok(event_record)
}

fn encode_npc_event_record_pages(
    event: &NewNpcEvent<'_>,
    name: &[u8],
    pages: &[Vec<u8>],
) -> Result<Vec<u8>, LosslessEditError> {
    let mut page_array = encode_varint(
        u32::try_from(pages.len())
            .map_err(|_| error("npc_pages_unsupported", "The page count exceeds u32."))?,
    );
    for (index, page) in pages.iter().enumerate() {
        page_array
            .extend(encode_varint(u32::try_from(index + 1).map_err(|_| {
                error("npc_pages_unsupported", "A page ID exceeds u32.")
            })?));
        page_array.extend_from_slice(page);
    }
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, name);
    push_chunk(&mut record, 0x02, &encode_varint(event.x));
    push_chunk(&mut record, 0x03, &encode_varint(event.y));
    push_chunk(&mut record, 0x05, &page_array);
    record.push(0);
    Ok(record)
}

fn encode_npc_page_record(
    spec: &NpcPageSpec,
    commands: &[u8],
) -> Result<Vec<u8>, LosslessEditError> {
    let mut condition = Vec::new();
    let (flags, switch_a_id, variable_id, variable_value, comparison) = match spec.condition {
        NpcPageCondition::Unconditional => (0, 1, 1, 0, 1),
        NpcPageCondition::SwitchOn { switch_id } => (1, switch_id, 1, 0, 1),
        NpcPageCondition::VariableCompare {
            variable_id,
            comparison,
            value,
        } => (4, 1, variable_id, value, comparison_code(comparison)),
        NpcPageCondition::SwitchOnAndVariableCompare {
            switch_id,
            variable_id,
            comparison,
            value,
        } => (
            5,
            switch_id,
            variable_id,
            value,
            comparison_code(comparison),
        ),
    };
    if switch_a_id == 0 || variable_id == 0 || variable_value > 9_999_999 {
        return Err(error(
            "npc_page_condition_invalid",
            "Page condition references and numeric values must fit the supported RM2K3 profile.",
        ));
    }
    push_chunk(&mut condition, 0x01, &[flags]);
    for (id, value) in [
        (0x02, switch_a_id),
        (0x03, 1),
        (0x04, variable_id),
        (0x05, variable_value),
        (0x06, 1),
        (0x07, 1),
        (0x08, 0),
        (0x09, 0),
        (0x0a, comparison),
    ] {
        push_chunk(&mut condition, id, &encode_varint(value));
    }
    condition.push(0);

    let graphic = spec.character_name.as_bytes();
    let (move_type, move_frequency, move_speed, route) = match (
        &spec.movement,
        &spec.movement_route,
    ) {
        (NpcMovement::Stationary, None) => {
            let mut route = Vec::new();
            push_chunk(&mut route, 0x0b, &encode_varint(0));
            push_chunk(&mut route, 0x0c, &[]);
            push_chunk(&mut route, 0x15, &encode_varint(1));
            push_chunk(&mut route, 0x16, &encode_varint(0));
            route.push(0);
            (0, 3, 3, route)
        }
        (NpcMovement::Stationary, Some(_)) | (NpcMovement::CustomRoute, None) => {
            return Err(error(
                "npc_movement_route_mismatch",
                "Stationary movement must omit a route, and custom_route must include one.",
            ));
        }
        (NpcMovement::CustomRoute, Some(spec)) => {
            if !(1..=6).contains(&spec.speed)
                || !(1..=8).contains(&spec.frequency)
                || spec.commands.is_empty()
                || spec.commands.len() > 64
                || !spec.commands.iter().any(|command| {
                    matches!(
                        command,
                        NpcRouteCommand::MoveUp
                            | NpcRouteCommand::MoveRight
                            | NpcRouteCommand::MoveDown
                            | NpcRouteCommand::MoveLeft
                    )
                })
            {
                return Err(error(
                    "npc_movement_route_invalid",
                    "A custom route requires 1–64 commands, at least one cardinal move, speed 1–6 and frequency 1–8.",
                ));
            }
            let mut encoded_commands = Vec::new();
            for command in &spec.commands {
                encoded_commands.extend(encode_varint(command.lcf_code()));
            }
            let command_bytes = u32::try_from(encoded_commands.len()).map_err(|_| {
                error(
                    "npc_movement_route_too_large",
                    "The encoded movement route exceeds the LCF size limit.",
                )
            })?;
            let mut route = Vec::new();
            push_chunk(&mut route, 0x0b, &encode_varint(command_bytes));
            push_chunk(&mut route, 0x0c, &encoded_commands);
            push_chunk(&mut route, 0x15, &encode_varint(u32::from(spec.repeat)));
            push_chunk(&mut route, 0x16, &encode_varint(u32::from(spec.skippable)));
            route.push(0);
            (6, u32::from(spec.frequency), u32::from(spec.speed), route)
        }
    };

    let mut page = Vec::new();
    push_chunk(&mut page, 0x02, &condition);
    push_chunk(&mut page, 0x15, graphic);
    push_chunk(
        &mut page,
        0x16,
        &encode_varint(u32::from(spec.character_index)),
    );
    push_chunk(&mut page, 0x17, &encode_varint(2));
    push_chunk(&mut page, 0x18, &encode_varint(1));
    push_chunk(&mut page, 0x19, &encode_varint(0));
    push_chunk(&mut page, 0x1f, &encode_varint(move_type));
    push_chunk(&mut page, 0x20, &encode_varint(move_frequency));
    push_chunk(&mut page, 0x21, &encode_varint(0));
    push_chunk(&mut page, 0x22, &encode_varint(u32::from(spec.layer)));
    push_chunk(&mut page, 0x23, &encode_varint(0));
    push_chunk(&mut page, 0x24, &encode_varint(0));
    push_chunk(&mut page, 0x25, &encode_varint(move_speed));
    push_chunk(&mut page, 0x29, &route);
    push_chunk(
        &mut page,
        0x33,
        &encode_varint(
            u32::try_from(commands.len())
                .map_err(|_| error("event_commands_too_large", "The NPC commands exceed u32."))?,
        ),
    );
    push_chunk(&mut page, 0x34, commands);
    page.push(0);
    Ok(page)
}

fn encode_page_commands(
    lines: &[Vec<u8>],
    modify_variable: Option<(u32, NpcVariableOperation, u32)>,
    activate_switch: Option<u32>,
) -> Result<Vec<u8>, LosslessEditError> {
    let mut commands = Vec::new();
    for (code, text) in std::iter::once((SHOW_MESSAGE_CODE, &[][..])).chain(
        lines
            .iter()
            .map(|line| (MESSAGE_LINE_CODE, line.as_slice())),
    ) {
        commands.extend(encode_varint(code));
        commands.extend(encode_varint(0));
        commands.extend(encode_varint(u32::try_from(text.len()).map_err(|_| {
            error("message_line_too_large", "An NPC message line exceeds u32.")
        })?));
        commands.extend_from_slice(text);
        commands.extend(encode_varint(0));
    }
    if let Some((variable_id, operation, value)) = modify_variable {
        validate_variable_change(variable_id, operation, value)?;
        let operation_code = match operation {
            NpcVariableOperation::Assign => 0,
            NpcVariableOperation::Add => 1,
            NpcVariableOperation::Subtract => 2,
        };
        commands.extend(encode_varint(CONTROL_VARIABLES_CODE));
        commands.extend(encode_varint(0));
        commands.extend(encode_varint(0));
        commands.extend(encode_varint(7));
        for parameter in [0, variable_id, variable_id, operation_code, 0, value, 0] {
            commands.extend(encode_varint(parameter));
        }
    }
    if let Some(switch_id) = activate_switch {
        commands.extend(encode_varint(CONTROL_SWITCHES_CODE));
        commands.extend(encode_varint(0));
        commands.extend(encode_varint(0));
        commands.extend(encode_varint(4));
        for parameter in [0, switch_id, 0, 0] {
            commands.extend(encode_varint(parameter));
        }
    }
    commands.extend_from_slice(&EVENT_COMMAND_TERMINATOR);
    if commands.len() > MAX_EVENT_COMMAND_BYTES {
        return Err(error(
            "event_commands_too_large",
            "The NPC commands exceed the experimental limit.",
        ));
    }
    Ok(commands)
}

fn validate_variable_change(
    variable_id: u32,
    operation: NpcVariableOperation,
    value: u32,
) -> Result<(), LosslessEditError> {
    if variable_id == 0 || value > 9_999_999 {
        return Err(error(
            "npc_variable_change_invalid",
            "Variable IDs must be positive and values must not exceed 9,999,999.",
        ));
    }
    if operation != NpcVariableOperation::Assign && value == 0 {
        return Err(error(
            "npc_variable_change_invalid",
            "Increment and decrement amounts must be positive.",
        ));
    }
    Ok(())
}

fn comparison_code(comparison: NpcVariableComparison) -> u32 {
    match comparison {
        NpcVariableComparison::Equal => 0,
        NpcVariableComparison::GreaterOrEqual => 1,
        NpcVariableComparison::LessOrEqual => 2,
        NpcVariableComparison::Greater => 3,
        NpcVariableComparison::Less => 4,
        NpcVariableComparison::NotEqual => 5,
    }
}

fn encode_choice_block<F>(
    output: &mut Vec<u8>,
    cancel_behavior: &NpcChoiceCancelBehavior,
    choices: &[NpcChoice],
    encode_text: &F,
) -> Result<(), LosslessEditError>
where
    F: Fn(&str, usize) -> Result<Vec<u8>, LosslessEditError>,
{
    if choices.len() != 2 {
        return Err(error(
            "npc_choice_count_unsupported",
            "The initial choice profile requires exactly two alternatives.",
        ));
    }
    let cancel_parameter = match cancel_behavior {
        NpcChoiceCancelBehavior::Disallow => 0,
        NpcChoiceCancelBehavior::SelectChoice { index } if usize::from(*index) < choices.len() => {
            u32::from(*index) + 1
        }
        NpcChoiceCancelBehavior::SelectChoice { .. } => {
            return Err(error(
                "npc_choice_cancel_invalid",
                "The cancel choice index must refer to one of the two alternatives.",
            ));
        }
    };

    output.extend(encode_varint(SHOW_CHOICES_CODE));
    output.extend(encode_varint(0));
    output.extend(encode_varint(0));
    output.extend(encode_varint(1));
    output.extend(encode_varint(cancel_parameter));

    for (index, choice) in choices.iter().enumerate() {
        let label = encode_text(&choice.text, 16).map_err(|_| {
            error(
                "npc_choice_label_invalid",
                "Each choice label must be non-empty and fit the 16-byte native limit in the selected encoding.",
            )
        })?;
        if choice.commands.len() != 1 {
            return Err(error(
                "npc_choice_branch_unsupported",
                "Each choice branch must contain exactly one message command; nested choices and other commands are unsupported.",
            ));
        }
        output.extend(encode_varint(CHOICE_OPTION_CODE));
        output.extend(encode_varint(0));
        output.extend(encode_varint(u32::try_from(label.len()).map_err(|_| {
            error("npc_choice_label_invalid", "The choice label is too large.")
        })?));
        output.extend_from_slice(&label);
        output.extend(encode_varint(1));
        output.extend(encode_varint(u32::try_from(index).map_err(|_| {
            error(
                "npc_choice_count_unsupported",
                "The choice index is not representable.",
            )
        })?));

        let NpcChoiceCommand::ShowMessage { lines } = &choice.commands[0];
        if lines.is_empty() || lines.len() > 4 {
            return Err(error(
                "npc_choice_branch_invalid",
                "Each choice branch must contain one to four message lines.",
            ));
        }
        output.extend(encode_varint(SHOW_MESSAGE_CODE));
        output.extend(encode_varint(1));
        output.extend(encode_varint(0));
        output.extend(encode_varint(0));
        for line in lines {
            let bytes = encode_text(line, MAX_MESSAGE_LINE_BYTES)?;
            output.extend(encode_varint(MESSAGE_LINE_CODE));
            output.extend(encode_varint(1));
            output.extend(encode_varint(u32::try_from(bytes.len()).map_err(|_| {
                error(
                    "message_line_too_large",
                    "A choice response line exceeds u32.",
                )
            })?));
            output.extend_from_slice(&bytes);
            output.extend(encode_varint(0));
        }
    }
    output.extend(encode_varint(CHOICE_END_CODE));
    output.extend(encode_varint(0));
    output.extend(encode_varint(0));
    output.extend(encode_varint(0));
    Ok(())
}

fn encode_greeting_commands(greeting: &[u8]) -> Result<Vec<u8>, LosslessEditError> {
    let mut commands = Vec::new();
    for (code, text) in [(SHOW_MESSAGE_CODE, &[][..]), (MESSAGE_LINE_CODE, greeting)] {
        commands.extend(encode_varint(code));
        commands.extend(encode_varint(0));
        commands.extend(encode_varint(u32::try_from(text.len()).map_err(|_| {
            error("message_line_too_large", "The greeting line exceeds u32.")
        })?));
        commands.extend_from_slice(text);
        commands.extend(encode_varint(0));
    }
    commands.extend_from_slice(&EVENT_COMMAND_TERMINATOR);
    if commands.len() > MAX_EVENT_COMMAND_BYTES {
        return Err(error(
            "event_commands_too_large",
            "The NPC greeting commands exceed the experimental limit.",
        ));
    }
    Ok(commands)
}

fn push_chunk(output: &mut Vec<u8>, id: u32, payload: &[u8]) {
    output.extend(encode_varint(id));
    output.extend(encode_varint(payload.len() as u32));
    output.extend_from_slice(payload);
}

fn unmodified_chunks_preserved(
    before: &AuditReport,
    after: &AuditReport,
    changed_paths: &[&str],
) -> bool {
    chunk_fingerprints(before, changed_paths) == chunk_fingerprints(after, changed_paths)
}

fn chunk_fingerprints(
    report: &AuditReport,
    excluded_paths: &[&str],
) -> BTreeMap<(String, u32, usize, String), usize> {
    let mut fingerprints = BTreeMap::new();
    for chunk in &report.chunks {
        if excluded_paths.contains(&chunk.logical_path.as_str()) {
            continue;
        }
        *fingerprints
            .entry((
                chunk.logical_path.clone(),
                chunk.id,
                chunk.size,
                chunk.payload_sha256.clone(),
            ))
            .or_insert(0) += 1;
    }
    fingerprints
}

fn replace_command_text(
    input: &[u8],
    command_index: usize,
    replacement_text: &[u8],
) -> Result<Vec<u8>, LosslessEditError> {
    let mut cursor = 0;
    let mut index = 0_usize;
    let mut replacement = None;
    loop {
        if input.get(cursor..cursor + EVENT_COMMAND_TERMINATOR.len())
            == Some(EVENT_COMMAND_TERMINATOR.as_slice())
        {
            if cursor + EVENT_COMMAND_TERMINATOR.len() != input.len() {
                return Err(error(
                    "event_commands_trailing_bytes",
                    "The event command stream has bytes after its terminator.",
                ));
            }
            break;
        }
        let start = cursor;
        let code = read_varint(input, &mut cursor, input.len()).map_err(|_| {
            error(
                "event_command_malformed",
                "An event command code is malformed.",
            )
        })?;
        if code == 0 {
            return Err(error(
                "event_command_terminator_invalid",
                "The event command terminator must contain exactly four zero bytes.",
            ));
        }
        read_varint(input, &mut cursor, input.len()).map_err(|_| {
            error(
                "event_command_malformed",
                "An event command indent is malformed.",
            )
        })?;
        let text_length_start = cursor;
        let text_len = read_varint(input, &mut cursor, input.len()).map_err(|_| {
            error(
                "event_command_malformed",
                "An event command string length is malformed.",
            )
        })? as usize;
        let text_start = cursor;
        let text_end = text_start
            .checked_add(text_len)
            .filter(|end| *end <= input.len())
            .ok_or_else(|| {
                error(
                    "event_command_malformed",
                    "An event command string is truncated.",
                )
            })?;
        cursor = text_end;
        let parameters = read_varint(input, &mut cursor, input.len()).map_err(|_| {
            error(
                "event_command_malformed",
                "An event command parameter count is malformed.",
            )
        })?;
        if parameters > 65_535 {
            return Err(error(
                "event_command_parameter_limit",
                "An event command exceeds the 65535-parameter limit.",
            ));
        }
        for _ in 0..parameters {
            read_varint(input, &mut cursor, input.len()).map_err(|_| {
                error(
                    "event_command_malformed",
                    "An event command parameter is malformed.",
                )
            })?;
        }
        if index == command_index {
            if code != MESSAGE_LINE_CODE {
                return Err(error(
                    "target_is_not_message_line",
                    "The selected command is not an RM2K3 ShowMessage_2 text line.",
                ));
            }
            let mut command =
                Vec::with_capacity(cursor - start - text_len + replacement_text.len());
            command.extend_from_slice(&input[start..text_length_start]);
            command.extend(encode_varint(
                u32::try_from(replacement_text.len()).map_err(|_| {
                    error(
                        "message_line_too_large",
                        "The encoded message line exceeds u32.",
                    )
                })?,
            ));
            command.extend_from_slice(replacement_text);
            command.extend_from_slice(&input[text_end..cursor]);
            replacement = Some((start, cursor, command));
        }
        index = index.saturating_add(1);
    }
    let (start, end, bytes) = replacement.ok_or_else(|| {
        error(
            "message_line_not_found",
            "The selected event command index does not exist in this page.",
        )
    })?;
    let mut output = Vec::with_capacity(
        input
            .len()
            .saturating_add(bytes.len())
            .saturating_sub(end - start),
    );
    output.extend_from_slice(&input[..start]);
    output.extend(bytes);
    output.extend_from_slice(&input[end..]);
    Ok(output)
}

fn unique_chunk<'a>(
    report: &'a AuditReport,
    logical_path: &str,
) -> Result<&'a ChunkRecord, LosslessEditError> {
    let mut matches = report
        .chunks
        .iter()
        .filter(|chunk| chunk.logical_path == logical_path);
    let Some(found) = matches.next() else {
        return Err(error(
            "target_record_not_found",
            "The requested record or field does not exist in the LCF file.",
        ));
    };
    if matches.next().is_some() {
        return Err(error(
            "target_record_ambiguous",
            "The requested record ID appears more than once in the LCF file.",
        ));
    }
    Ok(found)
}

#[derive(Clone)]
struct Replacement {
    start: usize,
    end: usize,
    bytes: Vec<u8>,
}

fn rebuild_chunk(
    input: &[u8],
    chunk: &ChunkRecord,
    new_payload: &[u8],
) -> Result<Vec<u8>, LosslessEditError> {
    let mut id_end = chunk.offset;
    let id = read_varint(input, &mut id_end, input.len())
        .map_err(|_| error("lcf_chunk_header_invalid", "An LCF chunk ID is malformed."))?;
    if id != chunk.id || id_end > chunk.payload_offset || new_payload.len() > u32::MAX as usize {
        return Err(error(
            "lcf_chunk_header_invalid",
            "An LCF chunk header or replacement size is invalid.",
        ));
    }
    let mut output = input[chunk.offset..id_end].to_vec();
    output.extend(encode_varint(new_payload.len() as u32));
    output.extend_from_slice(new_payload);
    Ok(output)
}

fn apply_replacements(
    input: &[u8],
    start: usize,
    end: usize,
    replacements: &[Replacement],
) -> Result<Vec<u8>, LosslessEditError> {
    let Some(_) = input.get(start..end) else {
        return Err(error(
            "lcf_range_invalid",
            "A replacement range is outside the input.",
        ));
    };
    let mut replacements = replacements.to_vec();
    replacements.sort_by_key(|replacement| replacement.start);
    let mut cursor = start;
    let mut output = Vec::new();
    for replacement in replacements {
        if replacement.start < cursor
            || replacement.end < replacement.start
            || replacement.end > end
        {
            return Err(error(
                "lcf_replacement_overlap",
                "LCF replacement ranges overlap or exceed their containing chunk.",
            ));
        }
        output.extend_from_slice(&input[cursor..replacement.start]);
        output.extend(replacement.bytes);
        cursor = replacement.end;
    }
    output.extend_from_slice(&input[cursor..end]);
    Ok(output)
}

fn error(code: &'static str, message: &'static str) -> LosslessEditError {
    LosslessEditError { code, message }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    fn chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut result = encode_varint(id);
        result.extend(encode_varint(payload.len() as u32));
        result.extend_from_slice(payload);
        result
    }

    fn object(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut result = chunks.concat();
        result.push(0);
        result
    }

    pub(crate) fn ldb_fixture(actor_id: u32, actor_name: &[u8]) -> Vec<u8> {
        let actor = object(&[
            chunk(0x01, actor_name),
            chunk(0x02, b"QA actor"),
            chunk(0x7e, b"actor-extension"),
        ]);
        let mut actors = encode_varint(1);
        actors.extend(encode_varint(actor_id));
        actors.extend(actor);
        let database = object(&[chunk(0x0b, &actors), chunk(0x7f, b"database-extension")]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    fn text_command(code: u32, text: &[u8]) -> Vec<u8> {
        let mut command = encode_varint(code);
        command.extend(encode_varint(0));
        command.extend(encode_varint(text.len() as u32));
        command.extend_from_slice(text);
        command.extend(encode_varint(0));
        command
    }

    fn lmu_fixture(message: &[u8]) -> Vec<u8> {
        let mut commands = text_command(10_110, b"");
        commands.extend(text_command(MESSAGE_LINE_CODE, message));
        commands.extend(EVENT_COMMAND_TERMINATOR);

        let page = object(&[
            chunk(
                0x02,
                &object(&[
                    chunk(0x01, &encode_varint(0)),
                    chunk(0x07, &encode_varint(1)),
                ]),
            ),
            chunk(0x15, b"Hero1"),
            chunk(0x16, &encode_varint(0)),
            chunk(0x17, &encode_varint(2)),
            chunk(0x18, &encode_varint(1)),
            chunk(0x19, &encode_varint(0)),
            chunk(0x1f, &encode_varint(0)),
            chunk(0x20, &encode_varint(3)),
            chunk(0x21, &encode_varint(0)),
            chunk(0x22, &encode_varint(1)),
            chunk(0x23, &encode_varint(0)),
            chunk(0x24, &encode_varint(0)),
            chunk(0x25, &encode_varint(3)),
            chunk(0x33, &encode_varint(commands.len() as u32)),
            chunk(0x34, &commands),
            chunk(0x7b, b"page-extension"),
        ]);
        let mut page_array = encode_varint(1);
        page_array.extend(encode_varint(1));
        page_array.extend(page);
        let event = object(&[
            chunk(0x01, b"Guardiao"),
            chunk(0x02, &encode_varint(2)),
            chunk(0x03, &encode_varint(3)),
            chunk(0x05, &page_array),
            chunk(0x7c, b"event-extension"),
        ]);
        let mut event_array = encode_varint(1);
        event_array.extend(encode_varint(7));
        event_array.extend(event);
        let map = object(&[
            chunk(0x01, &encode_varint(1)),
            chunk(0x47, &[0; 200]),
            chunk(0x48, &[0; 200]),
            chunk(0x51, &event_array),
            chunk(0x7d, b"root-extension"),
        ]);
        let mut result = encode_varint(10);
        result.extend_from_slice(b"LcfMapUnit");
        result.extend(map);
        result
    }

    pub(crate) fn fixture_lmu_for_changeset() -> Vec<u8> {
        lmu_fixture(b"Ol\xe1, viajante")
    }

    fn unique_temp_directory() -> PathBuf {
        let index = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("sgd-maker-lossless-{}-{index}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn byte_identical_text_is_a_binary_noop() {
        let original = lmu_fixture(b"Ol\xe1, viajante");
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Olá, viajante", "windows-1252")
                .unwrap();
        assert_eq!(rewritten, original);
    }

    #[test]
    fn actor_name_ascii_replacement_preserves_unknown_ldb_chunks() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);

        let rewritten = replace_actor_name_ascii(&original, 1, "Brian", "Explorador Q").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Explorador Q"
        );
        assert_eq!(after.status, "ok");
        assert_eq!(after.format.as_deref(), Some("ldb"));
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
        assert_eq!(
            before
                .chunks
                .iter()
                .filter(|chunk| !chunk.recognized)
                .count(),
            2
        );
        assert_eq!(
            after
                .chunks
                .iter()
                .filter(|chunk| !chunk.recognized)
                .count(),
            2
        );
        for unknown_path in [
            "Database.actors[id=1].Actor.unknown_0x7e",
            "Database.unknown_0x7f",
        ] {
            assert_eq!(
                unique_chunk(&before, unknown_path).unwrap().payload_sha256,
                unique_chunk(&after, unknown_path).unwrap().payload_sha256
            );
        }
    }

    #[test]
    fn actor_name_ascii_replacement_rejects_stale_and_invalid_inputs() {
        let original = ldb_fixture(1, b"Brian");

        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Stale", "New Name")
                .unwrap_err()
                .code,
            "actor_name_conflict"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "This name is too long")
                .unwrap_err()
                .code,
            "actor_name_too_large"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "Guardião")
                .unwrap_err()
                .code,
            "actor_name_ascii_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "Guard\n")
                .unwrap_err()
                .code,
            "actor_name_ascii_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "")
                .unwrap_err()
                .code,
            "actor_name_ascii_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 0, "Brian", "Guarda")
                .unwrap_err()
                .code,
            "actor_id_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 2, "Brian", "Guarda")
                .unwrap_err()
                .code,
            "target_record_not_found"
        );
        assert_eq!(
            replace_actor_name_ascii(b"not an ldb", 1, "Brian", "Guarda")
                .unwrap_err()
                .code,
            "lcf_structure_unverified"
        );
    }

    #[test]
    fn database_actor_creation_appends_fresh_defaults_and_preserves_old_records() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Exploradora",
                title: "Ruinas",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_eq!(after.status, "ok");
        assert_eq!(after.format.as_deref(), Some("ldb"));
        assert!(existing_chunks_preserved_around_new_actor(
            &before, &after, 2
        ));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=1].Actor.unknown_0x7e" && !chunk.recognized
        }));

        let name = unique_chunk(&after, "Database.actors[id=2].Actor.name").unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Exploradora"
        );
        let title = unique_chunk(&after, "Database.actors[id=2].Actor.title").unwrap();
        assert_eq!(
            &rewritten[title.payload_offset..title.payload_offset + title.size],
            b"Ruinas"
        );

        let parameters = unique_chunk(&after, "Database.actors[id=2].Actor.parameters").unwrap();
        assert_eq!(parameters.size, 99 * 6 * 2);
        let parameter_bytes =
            &rewritten[parameters.payload_offset..parameters.payload_offset + parameters.size];
        for (index, expected) in [1_i16, 0, 1, 1, 1, 1].into_iter().enumerate() {
            let start = index * 99 * 2;
            let end = start + 99 * 2;
            let (values, remainder) = parameter_bytes[start..end].as_chunks::<2>();
            assert!(remainder.is_empty());
            assert!(
                values
                    .iter()
                    .all(|value| i16::from_le_bytes(*value) == expected)
            );
        }
        let equipment =
            unique_chunk(&after, "Database.actors[id=2].Actor.initial_equipment").unwrap();
        assert_eq!(
            &rewritten[equipment.payload_offset..equipment.payload_offset + equipment.size],
            &[0; 10]
        );
        let commands = unique_chunk(&after, "Database.actors[id=2].Actor.battle_commands").unwrap();
        assert_eq!(commands.size, 7 * 4);
        let (commands, remainder) = rewritten
            [commands.payload_offset..commands.payload_offset + commands.size]
            .as_chunks::<4>();
        assert!(remainder.is_empty());
        assert!(
            commands
                .iter()
                .all(|value| i32::from_le_bytes(*value) == -1)
        );

        let boundary = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "ActorName123",
                title: "TitleField12",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        assert_eq!(lcf_audit::audit_bytes(&boundary).status, "ok");
    }

    #[test]
    fn database_actor_creation_serializes_explicit_parameter_curves_and_rejects_invalid_shapes() {
        let original = ldb_fixture(1, b"Brian");
        let curves = ActorParameterCurves {
            max_hp: vec![101; 99],
            max_sp: vec![202; 99],
            attack: vec![303; 99],
            defense: vec![404; 99],
            spirit: vec![505; 99],
            agility: vec![606; 99],
        };
        let equipment = ActorInitialEquipment {
            weapon_id: Some(17),
            shield_id: Some(44),
            armor_id: Some(55),
            helmet_id: Some(67),
            accessory_id: Some(76),
        };
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&curves),
                initial_equipment: Some(&equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let audit = lcf_audit::audit_bytes(&rewritten);
        let chunk = unique_chunk(&audit, "Database.actors[id=2].Actor.parameters").unwrap();
        let payload = &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size];
        assert_eq!(payload.len(), ActorParameterCurves::LEVEL_COUNT * 6 * 2);
        for (index, expected) in [101_i16, 202, 303, 404, 505, 606].into_iter().enumerate() {
            let start = index * ActorParameterCurves::LEVEL_COUNT * 2;
            let end = start + ActorParameterCurves::LEVEL_COUNT * 2;
            let (values, remainder) = payload[start..end].as_chunks::<2>();
            assert!(remainder.is_empty());
            assert!(
                values
                    .iter()
                    .all(|value| i16::from_le_bytes(*value) == expected)
            );
        }
        assert!(existing_chunks_preserved_around_new_actor(
            &lcf_audit::audit_bytes(&original),
            &audit,
            2
        ));
        let equipment_chunk =
            unique_chunk(&audit, "Database.actors[id=2].Actor.initial_equipment").unwrap();
        let equipment_bytes = &rewritten
            [equipment_chunk.payload_offset..equipment_chunk.payload_offset + equipment_chunk.size];
        let (equipment_values, remainder) = equipment_bytes.as_chunks::<2>();
        assert!(remainder.is_empty());
        assert_eq!(
            equipment_values
                .iter()
                .map(|value| i16::from_le_bytes(*value))
                .collect::<Vec<_>>(),
            [17, 44, 55, 67, 76]
        );

        let mut short_curve = curves.clone();
        short_curve.max_hp.pop();
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&short_curve),
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_parameter_curve_invalid");

        for invalid_value in [0, 10_000] {
            let mut invalid_curve = curves.clone();
            invalid_curve.max_hp[0] = invalid_value;
            let invalid = append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Explorer",
                    title: "Ruins",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: Some(&invalid_curve),
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
            )
            .unwrap_err();
            assert_eq!(invalid.code, "actor_parameter_curve_invalid");
        }

        let invalid_equipment = ActorInitialEquipment {
            weapon_id: Some(i16::MAX as u32 + 1),
            ..equipment
        };
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&curves),
                initial_equipment: Some(&invalid_equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_initial_equipment_invalid");

        let empty_equipment = ActorInitialEquipment {
            weapon_id: None,
            shield_id: None,
            armor_id: None,
            helmet_id: None,
            accessory_id: None,
        };
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: Some(&empty_equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_initial_equipment_invalid");

        let mut negative_curve = curves;
        negative_curve.attack[0] = -1;
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&negative_curve),
                initial_equipment: Some(&equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_parameter_curve_invalid");
    }

    #[test]
    fn database_actor_creation_serializes_ordered_skill_learnings() {
        let original = ldb_fixture(1, b"Brian");
        let learnings = [
            ActorSkillLearning {
                level: 1,
                skill_id: 7,
            },
            ActorSkillLearning {
                level: 5,
                skill_id: 36,
            },
        ];
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: Some(&learnings),
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let audit = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(audit.status, "ok");
        let skill_array = unique_chunk(&audit, "Database.actors[id=2].Actor.skills").unwrap();
        assert!(skill_array.size > 1);
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.skills[id=1].Learning.level"
        }));
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.skills[id=1].Learning.skill_id"
        }));
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.skills[id=2].Learning.level"
        }));
        assert!(existing_chunks_preserved_around_new_actor(
            &lcf_audit::audit_bytes(&original),
            &audit,
            2
        ));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let ldb_path = directory.join("RPG_RT.ldb");
            fs::write(&ldb_path, &rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&ldb_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("RPG_RT.edb")).unwrap();
            assert!(xml.contains(
                "<Learning id=\"0001\">\n      <level>1</level>\n      <skill_id>7</skill_id>"
            ));
            assert!(xml.contains(
                "<Learning id=\"0002\">\n      <level>5</level>\n      <skill_id>36</skill_id>"
            ));
            fs::remove_dir_all(directory).unwrap();
        }

        for invalid_learnings in [
            vec![],
            vec![ActorSkillLearning {
                level: 0,
                skill_id: 7,
            }],
            vec![ActorSkillLearning {
                level: 100,
                skill_id: 7,
            }],
            vec![ActorSkillLearning {
                level: 1,
                skill_id: 0,
            }],
            vec![ActorSkillLearning {
                level: 1,
                skill_id: i32::MAX as u32 + 1,
            }],
            vec![
                ActorSkillLearning {
                    level: 5,
                    skill_id: 36,
                },
                ActorSkillLearning {
                    level: 1,
                    skill_id: 7,
                },
            ],
            vec![
                ActorSkillLearning {
                    level: 1,
                    skill_id: 7,
                },
                ActorSkillLearning {
                    level: 1,
                    skill_id: 7,
                },
            ],
        ] {
            let invalid = append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Explorer",
                    title: "Ruins",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: Some(&invalid_learnings),
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
            )
            .unwrap_err();
            assert_eq!(invalid.code, "actor_skill_learnings_invalid");
        }
    }

    #[test]
    fn database_actor_creation_serializes_and_validates_battler_animation_id() {
        let original = ldb_fixture(1, b"Brian");
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: Some(2),
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let audit = lcf_audit::audit_bytes(&rewritten);
        let chunk = unique_chunk(&audit, "Database.actors[id=2].Actor.battler_animation").unwrap();
        assert_eq!(chunk.size, 1);
        assert!(existing_chunks_preserved_around_new_actor(
            &lcf_audit::audit_bytes(&original),
            &audit,
            2
        ));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let ldb_path = directory.join("RPG_RT.ldb");
            fs::write(&ldb_path, &rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&ldb_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("RPG_RT.edb")).unwrap();
            assert!(xml.contains("<battler_animation>2</battler_animation>"));
            fs::remove_dir_all(directory).unwrap();
        }

        for invalid_id in [0, i32::MAX as u32 + 1] {
            let error = append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Explorer",
                    title: "Ruins",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: Some(invalid_id),
                    character_graphic: None,
                    face_graphic: None,
                },
            )
            .unwrap_err();
            assert_eq!(error.code, "actor_battler_animation_id_invalid");
        }
    }

    #[test]
    fn database_actor_creation_applies_only_explicit_graphic_references() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Exploradora",
                title: "Ruinas",
                class_id: Some(1),
                initial_level: Some(3),
                final_level: Some(45),
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: Some(DatabaseActorGraphic {
                    name: "Actor4",
                    index: 0,
                }),
                face_graphic: Some(DatabaseActorGraphic {
                    name: "Actor2",
                    index: 8,
                }),
            },
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert!(existing_chunks_preserved_around_new_actor(
            &before, &after, 2
        ));
        let class_id = unique_chunk(&after, "Database.actors[id=2].Actor.class_id").unwrap();
        assert_eq!(
            &rewritten[class_id.payload_offset..class_id.payload_offset + class_id.size],
            &[1]
        );
        for (field, expected) in [("initial_level", 3_u8), ("final_level", 45_u8)] {
            let chunk =
                unique_chunk(&after, &format!("Database.actors[id=2].Actor.{field}")).unwrap();
            assert_eq!(
                &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size],
                &[expected]
            );
        }
        for (field, expected) in [
            ("character_name", b"Actor4".as_slice()),
            ("face_name", b"Actor2"),
        ] {
            let chunk =
                unique_chunk(&after, &format!("Database.actors[id=2].Actor.{field}")).unwrap();
            assert_eq!(
                rewritten.get(chunk.payload_offset..chunk.payload_offset + chunk.size),
                Some(expected)
            );
        }
        for (field, expected) in [("character_index", 0_u32), ("face_index", 8_u32)] {
            let chunk =
                unique_chunk(&after, &format!("Database.actors[id=2].Actor.{field}")).unwrap();
            let mut cursor = chunk.payload_offset;
            assert_eq!(
                read_varint(&rewritten, &mut cursor, chunk.payload_offset + chunk.size).unwrap(),
                expected
            );
            assert_eq!(cursor, chunk.payload_offset + chunk.size);
        }

        assert_eq!(
            append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Exploradora",
                    title: "Ruinas",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: Some(DatabaseActorGraphic {
                        name: "../Actor4",
                        index: 0,
                    }),
                    face_graphic: None,
                },
            )
            .unwrap_err()
            .code,
            "actor_graphic_reference_invalid"
        );
        assert_eq!(
            append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Exploradora",
                    title: "Ruinas",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: Some(DatabaseActorGraphic {
                        name: "Actor2",
                        index: 9,
                    }),
                },
            )
            .unwrap_err()
            .code,
            "actor_graphic_index_invalid"
        );
    }

    #[test]
    fn database_actor_creation_rejects_unsafe_text_and_unavailable_ids() {
        let original = ldb_fixture(1, b"Brian");
        for (actor, expected_code) in [
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "",
                    class_id: Some(0),
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_class_id_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: Some(1),
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_level_bounds_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: Some(50),
                    final_level: Some(49),
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_level_bounds_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 1,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_id_not_next",
            ),
            (
                NewDatabaseActor {
                    id: 3,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_id_not_next",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "ActorName1234",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_name_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "Guardiã",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_name_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "Guardiã",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "Title is too long",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "TitleField123",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "   ",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
        ] {
            assert_eq!(
                append_database_actor(&original, &actor).unwrap_err().code,
                expected_code
            );
        }
        assert_eq!(
            append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                }
            )
            .unwrap_err()
            .code,
            "actor_name_invalid"
        );
    }

    #[test]
    fn actor_name_windows_1252_replacement_preserves_unknown_ldb_chunks() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);

        let rewritten = replace_actor_name_windows_1252(&original, 1, "Brian", "João–Ç").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Jo\xe3o\x96\xc7"
        );
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
        for unknown_path in [
            "Database.actors[id=1].Actor.unknown_0x7e",
            "Database.unknown_0x7f",
        ] {
            assert_eq!(
                unique_chunk(&before, unknown_path).unwrap().payload_sha256,
                unique_chunk(&after, unknown_path).unwrap().payload_sha256
            );
        }
    }

    #[test]
    fn actor_name_windows_1252_replacement_rejects_unrepresentable_and_oversized_text() {
        let original = ldb_fixture(1, b"Brian");

        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brian", "漢字")
                .unwrap_err()
                .code,
            "actor_name_not_representable"
        );
        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brian", "Name\n")
                .unwrap_err()
                .code,
            "actor_name_text_invalid"
        );
        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brian", "á".repeat(13).as_str())
                .unwrap_err()
                .code,
            "actor_name_too_large"
        );
        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brían", "Novo")
                .unwrap_err()
                .code,
            "actor_name_conflict"
        );
    }

    #[test]
    fn actor_name_windows_1252_replacement_accepts_twelve_single_byte_characters() {
        let original = ldb_fixture(1, b"Brian");
        let replacement = "á".repeat(12);

        let rewritten =
            replace_actor_name_windows_1252(&original, 1, "Brian", &replacement).unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let name = unique_chunk(&after, "Database.actors[id=1].Actor.name").unwrap();
        assert_eq!(name.size, 12);
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            [0xe1; 12]
        );
    }

    #[test]
    #[ignore = "requires SGD_MAKER_R10_QA_LDB to point to the disposable fixture LDB"]
    fn r10_03_buffer_only_actor_name_edit_accepts_real_qa_ldb() {
        let path = std::env::var_os("SGD_MAKER_R10_QA_LDB")
            .expect("set SGD_MAKER_R10_QA_LDB to an explicit disposable LDB");
        let original = fs::read(path).unwrap();
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        assert_eq!(before.format.as_deref(), Some("ldb"));
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&before, name_path).unwrap();
        assert_eq!(
            &original[name.payload_offset..name.payload_offset + name.size],
            b"Brian"
        );

        let rewritten = replace_actor_name_ascii(&original, 1, "Brian", "Explorador Q").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let rewritten_name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[rewritten_name.payload_offset
                ..rewritten_name.payload_offset + rewritten_name.size],
            b"Explorador Q"
        );
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
    }

    #[test]
    #[ignore = "requires SGD_MAKER_R10_QA_LDB to point to an editor-saved disposable LDB"]
    fn r10_03_windows_1252_actor_name_edit_accepts_real_editor_sample_in_memory() {
        let path = std::env::var_os("SGD_MAKER_R10_QA_LDB")
            .expect("set SGD_MAKER_R10_QA_LDB to an explicit disposable LDB");
        let original = fs::read(path).unwrap();
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        assert_eq!(before.format.as_deref(), Some("ldb"));
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&before, name_path).unwrap();
        assert_eq!(
            &original[name.payload_offset..name.payload_offset + name.size],
            b"Jo\xe3o\x96\xc7"
        );

        let rewritten = replace_actor_name_windows_1252(&original, 1, "João–Ç", "Guardiã").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let rewritten_name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[rewritten_name.payload_offset
                ..rewritten_name.payload_offset + rewritten_name.size],
            b"Guardi\xe3"
        );
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
    }

    #[test]
    fn message_edit_encodes_shift_jis_and_updates_command_length() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "こんにちは", "shift_jis").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");

        let command_path = "Map.events[id=7].Event.pages[id=1].EventPage.event_commands";
        let size_path = "Map.events[id=7].Event.pages[id=1].EventPage.event_commands_size";
        let command = unique_chunk(&after, command_path).unwrap();
        let command_bytes =
            &rewritten[command.payload_offset..command.payload_offset + command.size];
        let (encoded, _, had_encoding_errors) = Encoding::for_label(b"shift_jis")
            .unwrap()
            .encode("こんにちは");
        assert!(!had_encoding_errors);
        assert!(
            command_bytes
                .windows(encoded.len())
                .any(|window| window == encoded.as_ref())
        );
        assert!(command_bytes.starts_with(&text_command(10_110, b"")));
        assert!(command_bytes.ends_with(&EVENT_COMMAND_TERMINATOR));

        let size_chunk = unique_chunk(&after, size_path).unwrap();
        let mut cursor = size_chunk.payload_offset;
        let stored_size = read_varint(
            &rewritten,
            &mut cursor,
            size_chunk.payload_offset + size_chunk.size,
        )
        .unwrap();
        assert_eq!(cursor, size_chunk.payload_offset + size_chunk.size);
        assert_eq!(stored_size as usize, command.size);

        let changed_paths = [
            "Map.events",
            "Map.events[id=7].Event.pages",
            command_path,
            size_path,
        ];
        assert!(unmodified_chunks_preserved(&before, &after, &changed_paths));

        let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") else {
            return;
        };
        let directory = unique_temp_directory();
        let map_path = directory.join("Map0001.lmu");
        fs::write(&map_path, rewritten).unwrap();
        let result = Command::new(converter)
            .args(["--2k3", "--encoding", "shift_jis"])
            .arg(&map_path)
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
        assert!(xml.contains("こんにちは"));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn message_line_edit_preserves_header_and_rejects_first_message_line() {
        let original = lmu_fixture(b"Original continuation");
        let before = lcf_audit::audit_bytes(&original);
        let command_path = "Map.events[id=7].Event.pages[id=1].EventPage.event_commands";
        let before_chunk = unique_chunk(&before, command_path).unwrap();
        let before_commands =
            &original[before_chunk.payload_offset..before_chunk.payload_offset + before_chunk.size];
        let header = text_command(10_110, b"");
        assert!(before_commands.starts_with(&header));

        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Edited continuation", "windows-1252")
                .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let after_chunk = unique_chunk(&after, command_path).unwrap();
        let after_commands =
            &rewritten[after_chunk.payload_offset..after_chunk.payload_offset + after_chunk.size];
        assert!(after_commands.starts_with(&header));
        assert!(
            after_commands
                .windows(b"Edited continuation".len())
                .any(|window| window == b"Edited continuation")
        );

        let error = replace_event_message_line(&original, 7, 1, 0, "Must reject", "windows-1252")
            .unwrap_err();
        assert_eq!(error.code, "target_is_not_message_line");
    }

    #[test]
    fn changes_one_message_and_preserves_unknown_and_other_opaque_chunks() {
        let original = lmu_fixture(b"Ol\xe1, viajante");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Bem-vindo, viajante!", "windows-1252")
                .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_ne!(rewritten, original);
        assert_eq!(after.status, "ok");
        let page_path = "Map.events[id=7].Event.pages[id=1].EventPage";
        let command_path = format!("{page_path}.event_commands");
        let size_path = format!("{page_path}.event_commands_size");
        let pages_path = "Map.events[id=7].Event.pages";
        let changed_paths = [
            "Map.events",
            pages_path,
            command_path.as_str(),
            size_path.as_str(),
        ];
        assert!(unmodified_chunks_preserved(&before, &after, &changed_paths,));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Map.events[id=7].Event.pages[id=1].EventPage.unknown_0x7b"
                && !chunk.recognized
        }));
    }

    #[test]
    fn appends_fresh_npc_event_and_preserves_existing_records_and_unknown_chunks() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Comerciante",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Olá, viajante!",
        };

        let rewritten = append_npc_event(&original, &event, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_eq!(after.status, "ok");
        assert!(
            after
                .chunks
                .iter()
                .any(|chunk| chunk.logical_path == "Map.events[id=7].Event.name")
        );
        assert!(
            after
                .chunks
                .iter()
                .any(|chunk| chunk.logical_path == "Map.events[id=8].Event.name")
        );
        assert!(existing_event_chunks_preserved(&before, &after, 8));
        assert!(chunks_outside_events_preserved(&before, &after));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Map.events[id=7].Event.unknown_0x7c" && !chunk.recognized
        }));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Map.events[id=8].Event.pages[id=1].EventPage.event_commands"
        }));
        let changed_again =
            replace_event_message_line(&rewritten, 8, 1, 1, "Até logo!", "windows-1252").unwrap();
        assert_ne!(changed_again, rewritten);
    }

    #[test]
    fn appends_two_page_switch_npc_with_typed_commands_and_preserves_existing_events() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Mercador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Ola, viajante! Esta e sua primeira visita?",
        };
        let pages = [
            NpcPageSpec {
                id: 1,
                order: 1,
                condition: NpcPageCondition::Unconditional,
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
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
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
                movement_route: None,
                commands: vec![NpcCommand::ShowMessage {
                    lines: vec!["Bem-vindo de volta, viajante!".to_owned()],
                }],
            },
        ];

        let rewritten =
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));
        let stationary_prefix = "Map.events[id=8].Event.pages[id=1].EventPage";
        for (field, expected) in [
            ("move_type", &[0][..]),
            ("move_frequency", &[3][..]),
            ("move_speed", &[3][..]),
        ] {
            let chunk = unique_chunk(&after, &format!("{stationary_prefix}.{field}")).unwrap();
            assert_eq!(
                &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size],
                expected
            );
        }
        let stationary_route_prefix = format!("{stationary_prefix}.move_route.MoveRoute");
        for (field, expected) in [
            ("move_commands_size", &[0][..]),
            ("move_commands", &[][..]),
            ("repeat", &[1][..]),
            ("skippable", &[0][..]),
        ] {
            let chunk =
                unique_chunk(&after, &format!("{stationary_route_prefix}.{field}")).unwrap();
            assert_eq!(
                &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size],
                expected
            );
        }
        let page_2_condition = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.flags",
        )
        .unwrap();
        assert_eq!(rewritten[page_2_condition.payload_offset], 1);
        let page_2_switch = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.switch_a_id",
        )
        .unwrap();
        let mut cursor = page_2_switch.payload_offset;
        assert_eq!(
            read_varint(
                &rewritten,
                &mut cursor,
                page_2_switch.payload_offset + page_2_switch.size
            )
            .unwrap(),
            1
        );
        let page_1_commands = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let commands = &rewritten
            [page_1_commands.payload_offset..page_1_commands.payload_offset + page_1_commands.size];
        let switch_command_prefix = [
            encode_varint(CONTROL_SWITCHES_CODE),
            encode_varint(0),
            encode_varint(0),
            encode_varint(4),
        ]
        .concat();
        let switch_command_offset = commands
            .windows(switch_command_prefix.len())
            .position(|window| window == switch_command_prefix)
            .expect("switch activation command is encoded");
        let mut switch_parameter_cursor = switch_command_offset + switch_command_prefix.len();
        let switch_parameters = (0..4)
            .map(|_| read_varint(commands, &mut switch_parameter_cursor, commands.len()).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(switch_parameters, [0, 1, 0, 0]);
        assert!(commands.ends_with(&EVENT_COMMAND_TERMINATOR));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("switch_a>T"));
            assert!(xml.contains("<code>10210</code>"));
            assert!(xml.contains("<switch_a_id>1</switch_a_id>"));
            assert!(xml.contains("<parameters>0 1 0 0</parameters>"));
            assert!(xml.contains("Bem-vindo de volta, viajante!"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn encodes_bounded_cardinal_custom_route_and_preserves_stationary_writer_shape() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Guardiao",
            x: 8,
            y: 6,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Estou patrulhando esta area.",
        };
        let route = NpcMovementRoute {
            commands: vec![
                NpcRouteCommand::FaceRight,
                NpcRouteCommand::MoveRight,
                NpcRouteCommand::MoveRight,
                NpcRouteCommand::MoveRight,
                NpcRouteCommand::FaceLeft,
                NpcRouteCommand::MoveLeft,
                NpcRouteCommand::MoveLeft,
                NpcRouteCommand::MoveLeft,
            ],
            speed: 3,
            frequency: 3,
            repeat: true,
            skippable: false,
        };
        let pages = [NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 7,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::CustomRoute,
            movement_route: Some(route),
            commands: vec![NpcCommand::ShowMessage {
                lines: vec!["Estou patrulhando esta area.".to_owned()],
            }],
        }];

        let rewritten =
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));

        let raw_payload = |path: &str| {
            let chunk = unique_chunk(&after, path).unwrap();
            &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size]
        };
        let page_prefix = "Map.events[id=8].Event.pages[id=1].EventPage";
        assert_eq!(raw_payload(&format!("{page_prefix}.move_type")), &[6]);
        assert_eq!(raw_payload(&format!("{page_prefix}.move_frequency")), &[3]);
        assert_eq!(raw_payload(&format!("{page_prefix}.move_speed")), &[3]);
        let route_prefix = format!("{page_prefix}.move_route.MoveRoute");
        assert_eq!(
            raw_payload(&format!("{route_prefix}.move_commands_size")),
            &[8]
        );
        assert_eq!(
            raw_payload(&format!("{route_prefix}.move_commands")),
            &[13, 1, 1, 1, 15, 3, 3, 3]
        );
        assert_eq!(raw_payload(&format!("{route_prefix}.repeat")), &[1]);
        assert_eq!(raw_payload(&format!("{route_prefix}.skippable")), &[0]);

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            let document = roxmltree::Document::parse(&xml).unwrap();
            let page = document
                .descendants()
                .find(|node| {
                    node.has_tag_name("EventPage")
                        && node
                            .children()
                            .find(|child| child.has_tag_name("move_type"))
                            .and_then(|child| child.text())
                            == Some("6")
                })
                .unwrap();
            assert_eq!(
                page.descendants()
                    .find(|node| node.has_tag_name("move_type"))
                    .and_then(|node| node.text()),
                Some("6")
            );
            assert_eq!(
                page.descendants()
                    .find(|node| node.has_tag_name("move_speed"))
                    .and_then(|node| node.text()),
                Some("3")
            );
            assert_eq!(
                page.descendants()
                    .find(|node| node.has_tag_name("move_frequency"))
                    .and_then(|node| node.text()),
                Some("3")
            );
            let route = page
                .descendants()
                .find(|node| node.has_tag_name("MoveRoute"))
                .unwrap();
            assert_eq!(
                route
                    .children()
                    .find(|node| node.has_tag_name("repeat"))
                    .and_then(|node| node.text()),
                Some("T")
            );
            assert_eq!(
                route
                    .children()
                    .find(|node| node.has_tag_name("skippable"))
                    .and_then(|node| node.text()),
                Some("F")
            );
            let command_ids = route
                .descendants()
                .filter(|node| node.has_tag_name("MoveCommand"))
                .filter_map(|command| {
                    command
                        .children()
                        .find(|node| node.has_tag_name("command_id"))
                        .and_then(|node| node.text())
                })
                .collect::<Vec<_>>();
            assert_eq!(command_ids, ["13", "1", "1", "1", "15", "3", "3", "3"]);
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn rejects_custom_routes_with_invalid_speed_or_page_movement_mismatch() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Guardiao",
            x: 8,
            y: 6,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Estou patrulhando esta area.",
        };
        let make_page = |movement, movement_route| NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 7,
            trigger: NpcTrigger::Action,
            movement,
            movement_route,
            commands: vec![NpcCommand::ShowMessage {
                lines: vec!["Estou patrulhando esta area.".to_owned()],
            }],
        };
        let mut route = NpcMovementRoute {
            commands: vec![NpcRouteCommand::MoveRight, NpcRouteCommand::MoveLeft],
            speed: 7,
            frequency: 3,
            repeat: true,
            skippable: false,
        };
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &event,
                &[make_page(NpcMovement::CustomRoute, Some(route.clone()))],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "npc_movement_route_invalid"
        );
        route.speed = 3;
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &event,
                &[
                    make_page(NpcMovement::CustomRoute, Some(route)),
                    NpcPageSpec {
                        id: 2,
                        order: 2,
                        condition: NpcPageCondition::Unconditional,
                        layer: 1,
                        character_name: "People2".to_owned(),
                        character_index: 7,
                        trigger: NpcTrigger::Action,
                        movement: NpcMovement::Stationary,
                        movement_route: None,
                        commands: vec![NpcCommand::ShowMessage {
                            lines: vec!["Outra pagina".to_owned()],
                        }],
                    },
                ],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "npc_page_profile_invalid"
        );
    }

    #[test]
    fn appends_visit_counter_with_switch_and_variable_page_condition() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Guardiao",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Ola! Volte novamente.",
        };
        let page = |id, order, condition, commands| NpcPageSpec {
            id,
            order,
            condition,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 7,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands,
        };
        let pages = [
            page(
                1,
                1,
                NpcPageCondition::Unconditional,
                vec![
                    NpcCommand::ShowMessage {
                        lines: vec!["Ola! Volte novamente.".to_owned()],
                    },
                    NpcCommand::ModifyVariable {
                        variable_id: 100,
                        operation: NpcVariableOperation::Add,
                        value: 1,
                    },
                    NpcCommand::ActivateSwitch { switch_id: 5 },
                ],
            ),
            page(
                2,
                2,
                NpcPageCondition::SwitchOnAndVariableCompare {
                    switch_id: 5,
                    variable_id: 100,
                    comparison: NpcVariableComparison::GreaterOrEqual,
                    value: 2,
                },
                vec![NpcCommand::ShowMessage {
                    lines: vec!["Agora voce pode entrar!".to_owned()],
                }],
            ),
        ];

        let rewritten =
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));

        let page_2_flags = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.flags",
        )
        .unwrap();
        assert_eq!(rewritten[page_2_flags.payload_offset], 5);
        for (field, expected) in [
            ("variable_id", 100),
            ("variable_value", 2),
            ("compare_operator", 1),
        ] {
            let chunk = unique_chunk(
                &after,
                &format!(
                    "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.{field}"
                ),
            )
            .unwrap();
            let mut cursor = chunk.payload_offset;
            assert_eq!(
                read_varint(&rewritten, &mut cursor, chunk.payload_offset + chunk.size).unwrap(),
                expected
            );
        }

        let page_1_commands = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let commands = &rewritten
            [page_1_commands.payload_offset..page_1_commands.payload_offset + page_1_commands.size];
        let variable_command = [CONTROL_VARIABLES_CODE, 0, 0, 7, 0, 100, 100, 1, 0, 1, 0]
            .into_iter()
            .flat_map(encode_varint)
            .collect::<Vec<_>>();
        assert!(
            commands
                .windows(variable_command.len())
                .any(|window| window == variable_command)
        );

        let invalid = [
            NpcCommand::ShowMessage {
                lines: vec!["Ola! Volte novamente.".to_owned()],
            },
            NpcCommand::ModifyVariable {
                variable_id: 100,
                operation: NpcVariableOperation::Add,
                value: 0,
            },
            NpcCommand::ActivateSwitch { switch_id: 5 },
        ];
        let invalid_pages = [
            page(1, 1, NpcPageCondition::Unconditional, invalid.to_vec()),
            pages[1].clone(),
        ];
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &invalid_pages, "windows-1252")
                .unwrap_err()
                .code,
            "npc_variable_change_invalid"
        );

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("<switch_a>T</switch_a>"));
            assert!(xml.contains("<variable>T</variable>"));
            assert!(xml.contains("<variable_id>100</variable_id>"));
            assert!(xml.contains("<variable_value>2</variable_value>"));
            assert!(xml.contains("<compare_operator>1</compare_operator>"));
            assert!(xml.contains("<code>10220</code>"));
            assert!(xml.contains("<parameters>0 100 100 1 0 1 0</parameters>"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn appends_variable_only_page_condition_for_each_comparator() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Contador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Primeira visita.",
        };
        let comparisons = [
            (NpcVariableComparison::Equal, 0),
            (NpcVariableComparison::GreaterOrEqual, 1),
            (NpcVariableComparison::LessOrEqual, 2),
            (NpcVariableComparison::Greater, 3),
            (NpcVariableComparison::Less, 4),
            (NpcVariableComparison::NotEqual, 5),
        ];
        let operations = [
            (NpcVariableOperation::Assign, 3, 0),
            (NpcVariableOperation::Add, 1, 1),
            (NpcVariableOperation::Subtract, 1, 2),
        ];
        let mut last_rewritten = Vec::new();

        for (comparison, expected_code) in comparisons {
            for (operation, value, expected_operation_code) in operations {
                let pages = [
                    NpcPageSpec {
                        id: 1,
                        order: 1,
                        condition: NpcPageCondition::Unconditional,
                        layer: 1,
                        character_name: "People2".to_owned(),
                        character_index: 7,
                        trigger: NpcTrigger::Action,
                        movement: NpcMovement::Stationary,
                        movement_route: None,
                        commands: vec![
                            NpcCommand::ShowMessage {
                                lines: vec!["Primeira visita.".to_owned()],
                            },
                            NpcCommand::ModifyVariable {
                                variable_id: 100,
                                operation,
                                value,
                            },
                        ],
                    },
                    NpcPageSpec {
                        id: 2,
                        order: 2,
                        condition: NpcPageCondition::VariableCompare {
                            variable_id: 100,
                            comparison,
                            value: 3,
                        },
                        layer: 1,
                        character_name: "People2".to_owned(),
                        character_index: 7,
                        trigger: NpcTrigger::Action,
                        movement: NpcMovement::Stationary,
                        movement_route: None,
                        commands: vec![NpcCommand::ShowMessage {
                            lines: vec!["Visita registrada.".to_owned()],
                        }],
                    },
                ];
                last_rewritten =
                    append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
                let report = lcf_audit::audit_bytes(&last_rewritten);
                let flags = unique_chunk(
                    &report,
                    "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.flags",
                )
                .unwrap();
                assert_eq!(last_rewritten[flags.payload_offset], 4);
                let operator = unique_chunk(
                    &report,
                    "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.compare_operator",
                )
                .unwrap();
                let mut cursor = operator.payload_offset;
                assert_eq!(
                    read_varint(
                        &last_rewritten,
                        &mut cursor,
                        operator.payload_offset + operator.size
                    )
                    .unwrap(),
                    expected_code
                );
                let command_chunk = unique_chunk(
                    &report,
                    "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
                )
                .unwrap();
                let command_bytes = &last_rewritten[command_chunk.payload_offset
                    ..command_chunk.payload_offset + command_chunk.size];
                let expected_command = [
                    CONTROL_VARIABLES_CODE,
                    0,
                    0,
                    7,
                    0,
                    100,
                    100,
                    expected_operation_code,
                    0,
                    value,
                    0,
                ]
                .into_iter()
                .flat_map(encode_varint)
                .collect::<Vec<_>>();
                assert!(
                    command_bytes
                        .windows(expected_command.len())
                        .any(|window| window == expected_command)
                );
            }
        }

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, last_rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("<variable>T</variable>"));
            assert!(xml.contains("<variable_id>100</variable_id>"));
            assert!(xml.contains("<compare_operator>5</compare_operator>"));
            assert!(xml.contains("<code>10220</code>"));
            assert!(xml.contains("<parameters>0 100 100 2 0 1 0</parameters>"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn appends_one_page_choice_npc_with_native_branches_and_preserves_existing_events() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Mercador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Ola, viajante! Posso ajudar?",
        };
        let page = NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 3,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands: vec![
                NpcCommand::ShowMessage {
                    lines: vec!["Ola, viajante! Posso ajudar?".to_owned()],
                },
                NpcCommand::ShowChoices {
                    cancel_behavior: NpcChoiceCancelBehavior::SelectChoice { index: 1 },
                    choices: vec![
                        NpcChoice {
                            text: "Cidade".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Visite a praca.".to_owned()],
                            }],
                        },
                        NpcChoice {
                            text: "Agora nao.".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Ate logo, viajante!".to_owned()],
                            }],
                        },
                    ],
                },
            ],
        };
        let rewritten = append_npc_event_with_pages(
            &original,
            &event,
            std::slice::from_ref(&page),
            "windows-1252",
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));
        let page_commands = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let commands = &rewritten
            [page_commands.payload_offset..page_commands.payload_offset + page_commands.size];
        let choice_prefix = [
            encode_varint(SHOW_CHOICES_CODE),
            encode_varint(0),
            encode_varint(0),
            encode_varint(1),
            encode_varint(2),
        ]
        .concat();
        assert!(
            commands
                .windows(choice_prefix.len())
                .any(|window| window == choice_prefix)
        );
        assert!(
            commands
                .windows(b"Visite a praca.".len())
                .any(|window| window == b"Visite a praca.")
        );
        assert!(
            commands
                .windows(b"Ate logo, viajante!".len())
                .any(|window| window == b"Ate logo, viajante!")
        );
        assert!(commands.ends_with(&EVENT_COMMAND_TERMINATOR));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0001.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
            assert!(xml.contains("<code>10140</code>"));
            assert!(xml.contains("<code>20140</code>"));
            assert!(xml.contains("<parameters>2</parameters>"));
            assert!(xml.contains("Cidade"));
            assert!(xml.contains("Ate logo, viajante!"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn brazilian_portuguese_npc_round_trips_windows_1252_text_and_keeps_other_events() {
        let original = lmu_fixture(b"Existing event");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Guardião",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Olá, viajante!",
        };
        let page = NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 3,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands: vec![
                NpcCommand::ShowMessage {
                    lines: vec![
                        "Olá, viajante!".to_owned(),
                        "Você está pronto para a missão?".to_owned(),
                    ],
                },
                NpcCommand::ShowChoices {
                    cancel_behavior: NpcChoiceCancelBehavior::SelectChoice { index: 1 },
                    choices: vec![
                        NpcChoice {
                            text: "Aceitar missão".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Ótimo! Sua missão começa agora.".to_owned()],
                            }],
                        },
                        NpcChoice {
                            text: "Agora não".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Até logo, viajante!".to_owned()],
                            }],
                        },
                    ],
                },
            ],
        };
        let rewritten = append_npc_event_with_pages(
            &original,
            &event,
            std::slice::from_ref(&page),
            "windows-1252",
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        for text in [
            "Guardião",
            "Olá, viajante!",
            "Você está pronto para a missão?",
            "Aceitar missão",
            "Agora não",
            "Ótimo! Sua missão começa agora.",
            "Até logo, viajante!",
        ] {
            let (bytes, _, had_errors) = Encoding::for_label(b"windows-1252").unwrap().encode(text);
            assert!(!had_errors, "{text}");
            assert!(rewritten.windows(bytes.len()).any(|window| window == bytes));
        }
        let mut oversized_label_page = page.clone();
        let NpcCommand::ShowChoices { choices, .. } = &mut oversized_label_page.commands[1] else {
            panic!("choice command")
        };
        choices[0].text = "é".repeat(17);
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &event,
                &[oversized_label_page],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "npc_choice_label_invalid"
        );
        assert_eq!(
            append_npc_event_with_pages(&original, &event, std::slice::from_ref(&page), "unknown")
                .unwrap_err()
                .code,
            "encoding_unsupported"
        );
        let mut unrepresentable_page = page.clone();
        let NpcCommand::ShowMessage { lines } = &mut unrepresentable_page.commands[0] else {
            panic!("greeting message")
        };
        lines[0] = "Olá 😀".to_owned();
        let unrepresentable_event = NewNpcEvent {
            greeting: "Olá 😀",
            ..event.clone()
        };
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &unrepresentable_event,
                &[unrepresentable_page],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "text_not_representable"
        );
        let mut oversized_line_page = page.clone();
        let NpcCommand::ShowMessage { lines } = &mut oversized_line_page.commands[0] else {
            panic!("greeting message")
        };
        lines[0] = "x".repeat(MAX_MESSAGE_LINE_BYTES + 1);
        let oversized_line = "x".repeat(MAX_MESSAGE_LINE_BYTES + 1);
        let oversized_line_event = NewNpcEvent {
            greeting: &oversized_line,
            ..event.clone()
        };
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &oversized_line_event,
                &[oversized_line_page],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "message_line_too_large"
        );

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0001.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
            for text in [
                "Guardião",
                "Olá, viajante!",
                "Você está pronto para a missão?",
                "Aceitar missão",
                "Agora não",
                "Ótimo! Sua missão começa agora.",
                "Até logo, viajante!",
            ] {
                assert!(xml.contains(text), "missing {text}");
            }
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn choice_npc_rejects_invalid_cancel_and_unsupported_branch_commands() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Mercador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Ola",
        };
        let make_page = |cancel_behavior, first_commands| NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 3,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands: vec![
                NpcCommand::ShowMessage {
                    lines: vec!["Ola".to_owned()],
                },
                NpcCommand::ShowChoices {
                    cancel_behavior,
                    choices: vec![
                        NpcChoice {
                            text: "A".to_owned(),
                            commands: first_commands,
                        },
                        NpcChoice {
                            text: "B".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["B".to_owned()],
                            }],
                        },
                    ],
                },
            ],
        };
        let invalid_cancel = make_page(
            NpcChoiceCancelBehavior::SelectChoice { index: 2 },
            vec![NpcChoiceCommand::ShowMessage {
                lines: vec!["A".to_owned()],
            }],
        );
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &[invalid_cancel], "windows-1252")
                .unwrap_err()
                .code,
            "npc_choice_cancel_invalid"
        );
        let unsupported_branch = make_page(
            NpcChoiceCancelBehavior::Disallow,
            vec![
                NpcChoiceCommand::ShowMessage {
                    lines: vec!["A".to_owned()],
                },
                NpcChoiceCommand::ShowMessage {
                    lines: vec!["B".to_owned()],
                },
            ],
        );
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &[unsupported_branch], "windows-1252")
                .unwrap_err()
                .code,
            "npc_choice_branch_unsupported"
        );
    }

    #[test]
    fn two_page_npc_rejects_wrong_switch_order_and_unsupported_command_payloads() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Merchant",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Hello",
        };
        let mut pages = [
            NpcPageSpec {
                id: 1,
                order: 1,
                condition: NpcPageCondition::Unconditional,
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
                movement_route: None,
                commands: vec![
                    NpcCommand::ShowMessage {
                        lines: vec!["Hello".to_owned()],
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
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
                movement_route: None,
                commands: vec![NpcCommand::ShowMessage {
                    lines: vec!["Again".to_owned()],
                }],
            },
        ];
        pages[1].condition = NpcPageCondition::SwitchOn { switch_id: 2 };
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252")
                .unwrap_err()
                .code,
            "npc_page_profile_invalid"
        );
        pages[1].condition = NpcPageCondition::SwitchOn { switch_id: 1 };
        pages[0].commands[1] = NpcCommand::ActivateSwitch { switch_id: 0 };
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252")
                .unwrap_err()
                .code,
            "npc_page_profile_invalid"
        );
    }

    #[test]
    fn rejects_unsafe_or_noncanonical_new_npc_event_requests() {
        let original = lmu_fixture(b"Hello");
        let mut event = NewNpcEvent {
            id: 8,
            name: "Comerciante",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Hello",
        };
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    id: 9,
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_id_not_next"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    layer: 3,
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_invalid"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    name: "NPC with a long name",
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_name_too_large"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    greeting: "Olá 😀",
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "text_not_representable"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    greeting: "line 1\nline 2",
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_text_invalid"
        );
        event.character_name = "../People2";
        assert_eq!(
            append_npc_event(&original, &event, "windows-1252")
                .unwrap_err()
                .code,
            "npc_graphic_reference_invalid"
        );
    }

    #[test]
    fn message_edit_detects_reordered_known_fields_in_an_unmodified_object() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Welcome", "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let page_path = "Map.events[id=7].Event.pages[id=1].EventPage";
        let condition_path = format!("{page_path}.condition");
        let flags_path = format!("{condition_path}.EventPageCondition.flags");
        let actor_path = format!("{condition_path}.EventPageCondition.actor_id");
        let condition = unique_chunk(&after, &condition_path).unwrap();
        let flags = unique_chunk(&after, &flags_path).unwrap();
        let actor = unique_chunk(&after, &actor_path).unwrap();
        let flags_end = flags.payload_offset + flags.size;
        let actor_end = actor.payload_offset + actor.size;
        assert_eq!(flags_end, actor.offset);

        let condition_end = condition.payload_offset + condition.size;
        let mut reordered_payload = Vec::new();
        reordered_payload.extend_from_slice(&rewritten[condition.payload_offset..flags.offset]);
        reordered_payload.extend_from_slice(&rewritten[actor.offset..actor_end]);
        reordered_payload.extend_from_slice(&rewritten[flags.offset..flags_end]);
        reordered_payload.extend_from_slice(&rewritten[actor_end..condition_end]);
        let reordered_chunk = rebuild_chunk(&rewritten, condition, &reordered_payload).unwrap();
        let reordered = apply_replacements(
            &rewritten,
            0,
            rewritten.len(),
            &[Replacement {
                start: condition.offset,
                end: condition_end,
                bytes: reordered_chunk,
            }],
        )
        .unwrap();
        let reordered_report = lcf_audit::audit_bytes(&reordered);
        assert_eq!(reordered_report.status, "ok");
        assert_ne!(
            condition.payload_sha256,
            unique_chunk(&reordered_report, &condition_path)
                .unwrap()
                .payload_sha256
        );
        assert_eq!(
            flags.payload_sha256,
            unique_chunk(&reordered_report, &flags_path)
                .unwrap()
                .payload_sha256
        );
        assert_eq!(
            actor.payload_sha256,
            unique_chunk(&reordered_report, &actor_path)
                .unwrap()
                .payload_sha256
        );

        let command_path = format!("{page_path}.event_commands");
        let size_path = format!("{page_path}.event_commands_size");
        let changed_paths = [
            "Map.events",
            "Map.events[id=7].Event.pages",
            command_path.as_str(),
            size_path.as_str(),
        ];
        assert!(!unmodified_chunks_preserved(
            &before,
            &reordered_report,
            &changed_paths,
        ));
    }

    #[test]
    fn rejects_malformed_commands_wrong_target_and_unrepresentable_text() {
        let original = lmu_fixture(b"Hello");
        let wrong_index =
            replace_event_message_line(&original, 7, 1, 0, "Alterar", "windows-1252").unwrap_err();
        assert_eq!(wrong_index.code, "target_is_not_message_line");

        let unrepresentable =
            replace_event_message_line(&original, 7, 1, 1, "Olá 😀", "windows-1252").unwrap_err();
        assert_eq!(unrepresentable.code, "text_not_representable");

        let mut malformed = lmu_fixture(b"Hello");
        let report = lcf_audit::audit_bytes(&malformed);
        let command = report
            .chunks
            .iter()
            .find(|chunk| chunk.logical_path.ends_with(".event_commands"))
            .unwrap();
        malformed[command.payload_offset + command.size - 1] = 1;
        let error =
            replace_event_message_line(&malformed, 7, 1, 1, "Alterar", "windows-1252").unwrap_err();
        assert_eq!(error.code, "event_command_terminator_invalid");
    }

    #[test]
    fn real_disposable_fixture_dialogue_rewrite_reads_back_when_configured() {
        let (Ok(source_path), Ok(converter)) = (
            std::env::var("SGD_MAKER_REAL_LMU_FIXTURE"),
            std::env::var("SGD_MAKER_LCF2XML"),
        ) else {
            return;
        };
        let source_path = PathBuf::from(source_path);
        let original = fs::read(&source_path).unwrap();
        let rewritten =
            replace_event_message_line(&original, 9, 1, 2, "R03: Olá, viajante!", "windows-1252")
                .unwrap();

        let directory = unique_temp_directory();
        let map_path = directory.join("Map0001.lmu");
        fs::write(&map_path, rewritten).unwrap();
        let result = Command::new(converter)
            .args(["--2k3", "--encoding", "windows-1252"])
            .arg(&map_path)
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
        assert!(xml.contains("R03: Olá, viajante!"));
        assert_eq!(fs::read(&source_path).unwrap(), original);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn real_disposable_fixture_npc_preview_preserves_existing_events_when_configured() {
        let Ok(source_path) = std::env::var("SGD_MAKER_NPC_PREVIEW_LMU") else {
            return;
        };
        let source_path = PathBuf::from(source_path);
        let original = fs::read(&source_path).unwrap();
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        let max_id = before
            .chunks
            .iter()
            .filter_map(|chunk| {
                let id = chunk.logical_path.strip_prefix("Map.events[id=")?;
                let (id, _) = id.split_once("].Event")?;
                id.parse::<u32>().ok()
            })
            .max()
            .expect("the disposable fixture map must contain at least one event");
        let event = NewNpcEvent {
            id: max_id + 1,
            name: "Comerciante",
            x: 8,
            y: 6,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Olá, viajante!",
        };
        let rewritten = append_npc_event(&original, &event, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == format!("Map.events[id={}].Event.name", event.id)
        }));
        let trigger = unique_chunk(
            &after,
            &format!(
                "Map.events[id={}].Event.pages[id=1].EventPage.trigger",
                event.id
            ),
        )
        .unwrap();
        assert_eq!(
            rewritten[trigger.payload_offset], 0,
            "action-button trigger"
        );
        assert_eq!(fs::read(&source_path).unwrap(), original);

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("Comerciante"));
            assert!(xml.contains("Olá, viajante!"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    fn sample_ldb_with_one_skill_and_unknown_chunk() -> Vec<u8> {
        let mut skill_record = Vec::new();
        skill_record.extend(chunk(0x01, b"Slash"));
        skill_record.extend(chunk(0x08, &encode_varint(0)));
        skill_record.extend(chunk(0x0c, &encode_varint(0)));
        skill_record.extend(chunk(0x0e, &encode_varint(1)));
        skill_record.extend(chunk(0x1f, &[1]));
        skill_record.extend(chunk(0x7e, b"skill-opaque"));
        skill_record.push(0);

        let mut skills = encode_varint(1);
        skills.extend(encode_varint(1));
        skills.extend(skill_record);

        let mut actors = encode_varint(1);
        actors.extend(encode_varint(1));
        actors.extend(chunk(0x01, b"Brian"));
        actors.push(0);

        let mut ldb = encode_varint(b"LcfDataBase".len() as u32);
        ldb.extend_from_slice(b"LcfDataBase");
        ldb.extend(chunk(0x0b, &actors));
        ldb.extend(chunk(0x0c, &skills));
        ldb.extend(chunk(0x7e, b"root-opaque"));
        ldb.push(0);
        ldb
    }

    fn valid_offensive_skill(id: u32) -> NewDatabaseSkill<'static> {
        NewDatabaseSkill {
            id,
            name: "Flame Strike",
            description: "Deals fire damage to one enemy",
            using_message1: "casts Flame Strike!",
            using_message2: "",
            failure_message: 0,
            skill_type: 0,
            sp_type: 0,
            sp_percent: 0,
            sp_cost: 4,
            scope: 0,
            switch_id: 1,
            animation_id: 45,
            occasion_field: false,
            occasion_battle: true,
            physical_rate: 0,
            magical_rate: 4,
            variance: 4,
            power: 45,
            hit: 100,
            affect_hp: true,
            affect_sp: false,
            affect_attack: false,
            affect_defense: false,
            affect_spirit: false,
            affect_agility: false,
            absorb_damage: false,
            ignore_defense: false,
            battler_animation_id: Some(13),
        }
    }

    #[test]
    fn append_database_skill_creates_offensive_and_recovery_and_preserves_unknown_chunks() {
        let input = sample_ldb_with_one_skill_and_unknown_chunk();
        assert_eq!(database_skill_record_count(&input).unwrap(), 1);

        let after_offensive = append_database_skill(&input, &valid_offensive_skill(2)).unwrap();
        assert_eq!(database_skill_record_count(&after_offensive).unwrap(), 2);
        let audit_off = lcf_audit::audit_bytes(&after_offensive);
        assert_eq!(audit_off.status, "ok");
        assert!(audit_off.chunks.iter().any(|c| c.logical_path
            == "Database.skills[id=1].Skill.unknown_0x7e"
            && !c.recognized));
        assert!(
            audit_off
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.unknown_0x7e" && !c.recognized)
        );
        assert_eq!(
            unique_chunk(&audit_off, "Database.skills[id=2].Skill.name")
                .unwrap()
                .size,
            "Flame Strike".len()
        );

        let recovery = NewDatabaseSkill {
            id: 3,
            name: "Field Mend",
            description: "Restores 40 HP to one ally",
            using_message1: "casts Field Mend!",
            using_message2: "",
            failure_message: 0,
            skill_type: 5,
            sp_type: 0,
            sp_percent: 0,
            sp_cost: 3,
            scope: 3,
            switch_id: 1,
            animation_id: 45,
            occasion_field: true,
            occasion_battle: false,
            physical_rate: 0,
            magical_rate: 2,
            variance: 2,
            power: 40,
            hit: 100,
            affect_hp: true,
            affect_sp: false,
            affect_attack: false,
            affect_defense: false,
            affect_spirit: false,
            affect_agility: false,
            absorb_damage: false,
            ignore_defense: false,
            battler_animation_id: Some(13),
        };
        let after_recovery = append_database_skill(&after_offensive, &recovery).unwrap();
        assert_eq!(database_skill_record_count(&after_recovery).unwrap(), 3);
    }

    #[test]
    fn append_database_skill_rejects_invalid_ids_bounds_encoding_and_incompatible_fields() {
        let input = sample_ldb_with_one_skill_and_unknown_chunk();

        assert_eq!(
            append_database_skill(&input, &valid_offensive_skill(1))
                .unwrap_err()
                .code,
            "skill_id_not_next"
        );
        assert_eq!(
            append_database_skill(&input, &valid_offensive_skill(0))
                .unwrap_err()
                .code,
            "skill_id_invalid"
        );

        let mut bad_name = valid_offensive_skill(2);
        bad_name.name = "NameExceeding20Bytes!";
        assert_eq!(
            append_database_skill(&input, &bad_name).unwrap_err().code,
            "skill_name_invalid"
        );

        let mut non_ascii = valid_offensive_skill(2);
        non_ascii.name = "Fogo Ç";
        assert_eq!(
            append_database_skill(&input, &non_ascii).unwrap_err().code,
            "skill_name_invalid"
        );

        let mut out_of_bounds = valid_offensive_skill(2);
        out_of_bounds.power = 10_000;
        assert_eq!(
            append_database_skill(&input, &out_of_bounds)
                .unwrap_err()
                .code,
            "skill_field_out_of_range"
        );

        let mut bad_sp = valid_offensive_skill(2);
        bad_sp.sp_type = 0;
        bad_sp.sp_percent = 10;
        assert_eq!(
            append_database_skill(&input, &bad_sp).unwrap_err().code,
            "skill_sp_cost_incompatible"
        );

        let mut bad_absorb = valid_offensive_skill(2);
        bad_absorb.scope = 3; // ally
        bad_absorb.absorb_damage = true;
        assert_eq!(
            append_database_skill(&input, &bad_absorb).unwrap_err().code,
            "skill_absorb_scope_incompatible"
        );

        let mut no_effect = valid_offensive_skill(2);
        no_effect.affect_hp = false;
        assert_eq!(
            append_database_skill(&input, &no_effect).unwrap_err().code,
            "skill_effect_missing"
        );
    }

    #[test]
    fn r10_07_5a_lcf_ber_and_truncation_edge_properties() {
        for (value, expected_len) in [
            (0u32, 1usize),
            (127, 1),
            (128, 2),
            (16_383, 2),
            (16_384, 3),
            (1_048_575, 3),
            (u32::MAX, 5),
        ] {
            let encoded = encode_varint(value);
            assert_eq!(encoded.len(), expected_len);
            if expected_len > 1 {
                assert!(encoded[..expected_len - 1].iter().all(|b| b & 0x80 != 0));
            }
            assert_eq!(encoded[expected_len - 1] & 0x80, 0);
        }

        let input = sample_ldb_with_one_skill_and_unknown_chunk();
        for cut in [
            0usize,
            5,
            input.len() / 2,
            (input.len() / 2).saturating_add(1),
        ] {
            assert!(append_database_skill(&input[..cut], &valid_offensive_skill(2)).is_err());
        }
    }

    #[test]
    fn r10_07_5a_lcf_skill_and_actor_golden_sha256_stability() {
        use sha2::{Digest, Sha256};

        let ldb_skills = sample_ldb_with_one_skill_and_unknown_chunk();
        let out_off = append_database_skill(&ldb_skills, &valid_offensive_skill(2)).unwrap();
        let mut rec = valid_offensive_skill(2);
        rec.name = "Field Mend";
        rec.description = "Restores 40 HP";
        rec.sp_cost = 3;
        rec.power = 40;
        rec.scope = 3;
        rec.occasion_battle = true;
        let out_rec = append_database_skill(&ldb_skills, &rec).unwrap();

        let hash_off = format!("{:x}", Sha256::digest(&out_off));
        let hash_rec = format!("{:x}", Sha256::digest(&out_rec));
        assert_ne!(hash_off, hash_rec);
        assert_eq!(database_skill_record_count(&out_off).unwrap(), 2);
        assert_eq!(database_skill_record_count(&out_rec).unwrap(), 2);
        assert_eq!(
            hash_off,
            format!(
                "{:x}",
                Sha256::digest(
                    append_database_skill(&ldb_skills, &valid_offensive_skill(2)).unwrap()
                )
            )
        );

        let ldb_actor = ldb_fixture(1, b"Brian");
        let blank_actor = NewDatabaseActor {
            id: 2,
            name: "Exploradora",
            title: "Ruinas",
            initial_level: Some(1),
            final_level: Some(99),
            class_id: None,
            parameter_curves: None,
            initial_equipment: None,
            skill_learnings: None,
            character_graphic: None,
            face_graphic: None,
            battler_animation_id: None,
        };
        let out_actor = append_database_actor(&ldb_actor, &blank_actor).unwrap();
        assert_eq!(database_actor_record_count(&out_actor).unwrap(), 2);
        assert_eq!(
            format!("{:x}", Sha256::digest(&out_actor)),
            format!(
                "{:x}",
                Sha256::digest(append_database_actor(&ldb_actor, &blank_actor).unwrap())
            )
        );
    }
}
