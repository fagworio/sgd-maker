use super::codec::{
    LosslessEditError, Replacement, apply_replacements, error, push_chunk, rebuild_chunk,
    scan_object_end, unique_chunk, unmodified_chunks_preserved,
};
use crate::lcf_audit::{self, AuditReport};
use crate::lcf_binary::{encode_varint, read_varint};
use encoding_rs::Encoding;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) const MESSAGE_LINE_CODE: u32 = 20_110;
pub(super) const SHOW_MESSAGE_CODE: u32 = 10_110;
pub(super) const CONTROL_SWITCHES_CODE: u32 = 10_210;
pub(super) const CONTROL_VARIABLES_CODE: u32 = 10_220;
pub(super) const SHOW_CHOICES_CODE: u32 = 10_140;
pub(super) const CHOICE_OPTION_CODE: u32 = 20_140;
pub(super) const CHOICE_END_CODE: u32 = 20_141;
pub(super) const MAX_MESSAGE_LINE_BYTES: usize = 4_096;
const MAX_EVENT_NAME_BYTES: usize = 11;
const MAX_GRAPHIC_FILENAME_BYTES: usize = 255;
const MAX_EVENT_COMMAND_BYTES: usize = 8_192;
pub(super) const EVENT_COMMAND_TERMINATOR: [u8; 4] = [0; 4];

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

pub(super) fn existing_event_chunks_preserved(
    before: &AuditReport,
    after: &AuditReport,
    new_id: u32,
) -> bool {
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

pub(super) fn chunks_outside_events_preserved(before: &AuditReport, after: &AuditReport) -> bool {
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
