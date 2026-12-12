//! Experimental in-memory edits for RPG Maker 2003 dialogue and map events.
//!
//! This module never writes files and is not exposed through the CLI, MCP, or bridge.
//! The caller must provide the project's text encoding explicitly and keep the output
//! in a disposable copy until editor/Test Play homologation is complete.

use crate::lcf_audit::{self, AuditReport, ChunkRecord};
use crate::lcf_binary::{encode_varint, read_varint};
use encoding_rs::Encoding;
use std::collections::{BTreeMap, HashSet};

const MESSAGE_LINE_CODE: u32 = 20_110;
const MAX_MESSAGE_LINE_BYTES: usize = 4_096;
const MAX_EVENT_NAME_BYTES: usize = 255;
const MAX_EVENT_RECORDS: u32 = 100_000;
const EVENT_COMMAND_TERMINATOR: [u8; 4] = [0; 4];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LosslessEditError {
    pub code: &'static str,
    pub message: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcCloneSpec {
    pub source_event_id: u32,
    pub new_event_id: u32,
    pub new_name: String,
    pub map_width: u32,
    pub map_height: u32,
    pub x: u32,
    pub y: u32,
    pub encoding: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcMessageEdit {
    pub page_id: u32,
    pub command_index: usize,
    pub line: String,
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

/// Adds a new map event by cloning an existing event with a character graphic.
///
/// The source event object is copied byte-for-byte except for its event name and
/// coordinates. Its nested pages, commands, and opaque/unknown chunks are retained.
/// The caller supplies dimensions from project metadata; both LCF tile layers must
/// have a payload size equal to the supplied tile count times two bytes. The new event
/// ID must be the next after the current maximum to avoid collisions. The function
/// returns an LMU buffer and never writes a file.
pub fn clone_event_as_npc(input: &[u8], spec: &NpcCloneSpec) -> Result<Vec<u8>, LosslessEditError> {
    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("lmu") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LMU supported by the current schema.",
        ));
    }
    if spec.new_name.trim().is_empty()
        || spec
            .new_name
            .chars()
            .any(|character| matches!(character, '\0' | '\n' | '\r'))
    {
        return Err(error(
            "event_name_invalid",
            "The new event name must be non-empty and contain no NUL or line break.",
        ));
    }
    let charset = Encoding::for_label(spec.encoding.trim().as_bytes()).ok_or_else(|| {
        error(
            "encoding_unsupported",
            "The requested text encoding is unsupported.",
        )
    })?;
    let (encoded_name, _, had_encoding_errors) = charset.encode(&spec.new_name);
    if had_encoding_errors {
        return Err(error(
            "text_not_representable",
            "The event name contains characters that cannot be represented in the requested encoding.",
        ));
    }
    if encoded_name.is_empty() || encoded_name.len() > MAX_EVENT_NAME_BYTES {
        return Err(error(
            "event_name_too_large",
            "The encoded event name must contain between 1 and 255 bytes.",
        ));
    }

    let events_chunk = unique_chunk(&before, "Map.events")?;
    validate_map_layer_dimensions(input, &before, spec.map_width, spec.map_height)?;
    if spec.x >= spec.map_width || spec.y >= spec.map_height {
        return Err(error(
            "npc_position_out_of_bounds",
            "The new event position is outside the map dimensions.",
        ));
    }
    let records = parse_event_records(input, events_chunk)?;
    let max_event_id = records.iter().map(|record| record.id).max().unwrap_or(0);
    let expected_id = max_event_id.checked_add(1).ok_or_else(|| {
        error(
            "event_id_overflow",
            "The next event ID cannot be represented as u32.",
        )
    })?;
    if spec.new_event_id != expected_id {
        return Err(error(
            "event_id_not_next",
            "The new event ID must be the next ID after the current maximum.",
        ));
    }
    let source = records
        .iter()
        .find(|record| record.id == spec.source_event_id)
        .ok_or_else(|| {
            error(
                "source_event_not_found",
                "The source event to clone does not exist in this map.",
            )
        })?;
    if records
        .iter()
        .any(|record| record.x == spec.x && record.y == spec.y)
    {
        return Err(error(
            "npc_position_occupied",
            "The new event position is already occupied by an event.",
        ));
    }
    let source_prefix = format!("Map.events[id={}].Event.pages[id=", spec.source_event_id);
    let has_character_graphic = before.chunks.iter().any(|chunk| {
        chunk.logical_path.starts_with(&source_prefix)
            && chunk.logical_path.ends_with(".character_name")
            && chunk.size > 0
    });
    if !has_character_graphic {
        return Err(error(
            "source_event_has_no_character_graphic",
            "The source event has no character graphic to use for the NPC.",
        ));
    }

    let object = input
        .get(source.object_start..source.object_end)
        .ok_or_else(|| {
            error(
                "event_record_range_invalid",
                "The source event record range is outside the LMU.",
            )
        })?;
    let rewritten_object = rewrite_event_object(object, &encoded_name, spec.x, spec.y)?;
    let array_payload_end = events_chunk
        .payload_offset
        .checked_add(events_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "An LCF chunk range overflowed."))?;
    let mut count_cursor = events_chunk.payload_offset;
    let record_count = read_varint(input, &mut count_cursor, array_payload_end).map_err(|_| {
        error(
            "event_array_malformed",
            "The map event array count is malformed.",
        )
    })?;
    let next_count = record_count.checked_add(1).ok_or_else(|| {
        error(
            "event_array_overflow",
            "The map event array count cannot be incremented.",
        )
    })?;
    let mut new_array_payload = encode_varint(next_count);
    new_array_payload.extend_from_slice(&input[count_cursor..array_payload_end]);
    new_array_payload.extend(encode_varint(spec.new_event_id));
    new_array_payload.extend(rewritten_object);

    let events_payload_start = events_chunk.offset;
    let events_chunk_bytes = rebuild_chunk(input, events_chunk, &new_array_payload)?;
    let events_patch = Replacement {
        start: events_payload_start,
        end: array_payload_end,
        bytes: events_chunk_bytes,
    };
    let rewritten = apply_replacements(input, 0, input.len(), &[events_patch])?;
    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("lmu") {
        return Err(error(
            "rewrite_readback_failed",
            "The LMU with the cloned event failed structural readback.",
        ));
    }
    if !all_existing_chunks_preserved(&before, &after) {
        return Err(error(
            "opaque_payload_changed",
            "An existing LCF chunk changed while appending the cloned event.",
        ));
    }
    let new_record = parse_event_records(&rewritten, unique_chunk(&after, "Map.events")?)?
        .into_iter()
        .find(|record| record.id == spec.new_event_id)
        .ok_or_else(|| {
            error(
                "rewrite_readback_failed",
                "The cloned event was not present after structural readback.",
            )
        })?;
    if new_record.x != spec.x || new_record.y != spec.y {
        return Err(error(
            "rewrite_readback_failed",
            "The cloned event coordinates did not match the requested position.",
        ));
    }
    Ok(rewritten)
}

/// Clones a character event, assigns a new name and position, then replaces one
/// existing message line in the cloned page. All work stays in memory.
pub fn create_npc_from_event(
    input: &[u8],
    clone_spec: &NpcCloneSpec,
    message_edit: &NpcMessageEdit,
) -> Result<Vec<u8>, LosslessEditError> {
    let cloned = clone_event_as_npc(input, clone_spec)?;
    replace_event_message_line(
        &cloned,
        clone_spec.new_event_id,
        message_edit.page_id,
        message_edit.command_index,
        &message_edit.line,
        &clone_spec.encoding,
    )
}

#[derive(Clone, Copy)]
struct EventRecordRef {
    id: u32,
    object_start: usize,
    object_end: usize,
    x: u32,
    y: u32,
}

fn validate_map_layer_dimensions(
    input: &[u8],
    report: &AuditReport,
    map_width: u32,
    map_height: u32,
) -> Result<(), LosslessEditError> {
    if map_width == 0 || map_height == 0 {
        return Err(error(
            "map_dimensions_unavailable",
            "The map dimensions must be supplied and non-zero.",
        ));
    }
    let expected_layer_bytes = usize::try_from(map_width)
        .ok()
        .and_then(|width| {
            usize::try_from(map_height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|tile_count| tile_count.checked_mul(2))
        .ok_or_else(|| {
            error(
                "map_dimensions_unavailable",
                "The supplied map dimensions exceed supported arithmetic limits.",
            )
        })?;
    for path in ["Map.lower_layer", "Map.upper_layer"] {
        let chunk = unique_chunk(report, path)?;
        let end = chunk
            .payload_offset
            .checked_add(chunk.size)
            .filter(|end| *end <= input.len())
            .ok_or_else(|| error("lcf_range_invalid", "A map layer range is invalid."))?;
        if end - chunk.payload_offset != expected_layer_bytes {
            return Err(error(
                "map_dimensions_mismatch",
                "The supplied map dimensions do not match both tile layer payloads.",
            ));
        }
    }
    Ok(())
}

fn parse_event_records(
    input: &[u8],
    events_chunk: &ChunkRecord,
) -> Result<Vec<EventRecordRef>, LosslessEditError> {
    let array_end = events_chunk
        .payload_offset
        .checked_add(events_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The map event array range is invalid."))?;
    let mut cursor = events_chunk.payload_offset;
    let count = read_varint(input, &mut cursor, array_end).map_err(|_| {
        error(
            "event_array_malformed",
            "The map event array count is malformed.",
        )
    })?;
    if count > MAX_EVENT_RECORDS {
        return Err(error(
            "event_array_limit_exceeded",
            "The map event array exceeds the experimental 100000-record limit.",
        ));
    }
    let mut records = Vec::with_capacity(count as usize);
    let mut ids = HashSet::with_capacity(count as usize);
    for _ in 0..count {
        let id = read_varint(input, &mut cursor, array_end).map_err(|_| {
            error(
                "event_array_malformed",
                "An event ID in the map array is malformed.",
            )
        })?;
        if id == 0 || !ids.insert(id) {
            return Err(error(
                "event_id_invalid",
                "The map event array contains a zero or duplicate event ID.",
            ));
        }
        let object_start = cursor;
        let mut x = None;
        let mut y = None;
        let object_end = loop {
            let field_start = cursor;
            let field_id = read_varint(input, &mut cursor, array_end)
                .map_err(|_| error("event_record_malformed", "An event field ID is malformed."))?;
            if field_id == 0 {
                break cursor;
            }
            let size = read_varint(input, &mut cursor, array_end).map_err(|_| {
                error(
                    "event_record_malformed",
                    "An event field size is malformed.",
                )
            })? as usize;
            let payload_start = cursor;
            let field_end = payload_start
                .checked_add(size)
                .filter(|end| *end <= array_end)
                .ok_or_else(|| {
                    error(
                        "event_record_malformed",
                        "An event field exceeds the map event array.",
                    )
                })?;
            let coordinate = match field_id {
                2 => Some(&mut x),
                3 => Some(&mut y),
                _ => None,
            };
            if let Some(coordinate) = coordinate {
                if coordinate.is_some() {
                    return Err(error(
                        "event_coordinate_invalid",
                        "An event contains a duplicate coordinate field.",
                    ));
                }
                let mut value_cursor = payload_start;
                let value = read_varint(input, &mut value_cursor, field_end).map_err(|_| {
                    error(
                        "event_coordinate_invalid",
                        "An event coordinate is malformed.",
                    )
                })?;
                if value_cursor != field_end {
                    return Err(error(
                        "event_coordinate_invalid",
                        "An event coordinate contains trailing bytes.",
                    ));
                }
                *coordinate = Some(value);
            }
            if field_end <= field_start {
                return Err(error(
                    "event_record_malformed",
                    "An event field did not advance the record parser.",
                ));
            }
            cursor = field_end;
        };
        records.push(EventRecordRef {
            id,
            object_start,
            object_end,
            // liblcf defaults omitted event coordinates to zero.
            x: x.unwrap_or(0),
            y: y.unwrap_or(0),
        });
    }
    if cursor != array_end {
        return Err(error(
            "event_array_malformed",
            "The map event array has trailing bytes after its records.",
        ));
    }
    Ok(records)
}

fn rewrite_event_object(
    input: &[u8],
    new_name: &[u8],
    x: u32,
    y: u32,
) -> Result<Vec<u8>, LosslessEditError> {
    let mut cursor = 0;
    let mut counts = [0_u8; 3];
    let mut output = Vec::with_capacity(input.len().saturating_add(new_name.len()));
    loop {
        let chunk_start = cursor;
        let id = read_varint(input, &mut cursor, input.len()).map_err(|_| {
            error(
                "event_record_malformed",
                "The source event object has a malformed field ID.",
            )
        })?;
        if id == 0 {
            if cursor != input.len() {
                return Err(error(
                    "event_record_malformed",
                    "The source event object has trailing bytes after its terminator.",
                ));
            }
            output.extend_from_slice(&input[chunk_start..cursor]);
            break;
        }
        let size = read_varint(input, &mut cursor, input.len()).map_err(|_| {
            error(
                "event_record_malformed",
                "The source event object has a malformed field size.",
            )
        })? as usize;
        let payload_start = cursor;
        let field_end = payload_start
            .checked_add(size)
            .filter(|end| *end <= input.len())
            .ok_or_else(|| {
                error(
                    "event_record_malformed",
                    "A source event field exceeds its object.",
                )
            })?;
        let replacement = match id {
            1..=3 => {
                let index = (id - 1) as usize;
                counts[index] = counts[index].saturating_add(1);
                if counts[index] != 1 {
                    return Err(error(
                        "event_field_ambiguous",
                        "The source event has duplicate name or coordinate fields.",
                    ));
                }
                let payload = match id {
                    1 => new_name.to_vec(),
                    2 => encode_varint(x),
                    _ => encode_varint(y),
                };
                Some(encode_chunk(id, &payload))
            }
            _ => None,
        };
        if let Some(replacement) = replacement {
            output.extend(replacement);
        } else {
            output.extend_from_slice(&input[chunk_start..field_end]);
        }
        cursor = field_end;
    }
    if counts != [1, 1, 1] {
        return Err(error(
            "event_required_fields_missing",
            "The source event must contain exactly one name, x, and y field.",
        ));
    }
    Ok(output)
}

fn encode_chunk(id: u32, payload: &[u8]) -> Vec<u8> {
    let mut output = encode_varint(id);
    output.extend(encode_varint(payload.len() as u32));
    output.extend_from_slice(payload);
    output
}

fn all_existing_chunks_preserved(before: &AuditReport, after: &AuditReport) -> bool {
    let mut available = chunk_fingerprints(after, &["Map.events"]);
    for (fingerprint, expected_count) in chunk_fingerprints(before, &["Map.events"]) {
        let Some(available_count) = available.get_mut(&fingerprint) else {
            return false;
        };
        if *available_count < expected_count {
            return false;
        }
        *available_count -= expected_count;
    }
    true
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
            "The requested event, page, or command field does not exist in this LMU.",
        ));
    };
    if matches.next().is_some() {
        return Err(error(
            "target_record_ambiguous",
            "The requested event or page ID appears more than once in this LMU.",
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

    fn npc_spec(
        source_event_id: u32,
        new_event_id: u32,
        new_name: &str,
        x: u32,
        y: u32,
    ) -> NpcCloneSpec {
        NpcCloneSpec {
            source_event_id,
            new_event_id,
            new_name: new_name.to_owned(),
            map_width: 10,
            map_height: 10,
            x,
            y,
            encoding: "windows-1252".to_owned(),
        }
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
    fn creates_npc_from_existing_character_event_without_changing_source_records() {
        let original = lmu_fixture(b"Ol\xe1, viajante");
        let before = lcf_audit::audit_bytes(&original);
        let clone_spec = npc_spec(7, 8, "Guardiao QA", 4, 5);
        let message_edit = NpcMessageEdit {
            page_id: 1,
            command_index: 1,
            line: "Bem-vindo, viajante!".to_owned(),
        };
        let rewritten = create_npc_from_event(&original, &clone_spec, &message_edit).unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_eq!(after.status, "ok");
        assert!(all_existing_chunks_preserved(&before, &after));
        let before_events = unique_chunk(&before, "Map.events").unwrap();
        let after_events = unique_chunk(&after, "Map.events").unwrap();
        let before_records = parse_event_records(&original, before_events).unwrap();
        let after_records = parse_event_records(&rewritten, after_events).unwrap();
        for before_record in before_records {
            let after_record = after_records
                .iter()
                .find(|record| record.id == before_record.id)
                .unwrap();
            assert_eq!(
                &original[before_record.object_start..before_record.object_end],
                &rewritten[after_record.object_start..after_record.object_end]
            );
        }

        let name = unique_chunk(&after, "Map.events[id=8].Event.name").unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Guardiao QA"
        );
        for (field, expected) in [("x", 4), ("y", 5)] {
            let chunk = unique_chunk(&after, &format!("Map.events[id=8].Event.{field}")).unwrap();
            let mut cursor = chunk.payload_offset;
            let value =
                read_varint(&rewritten, &mut cursor, chunk.payload_offset + chunk.size).unwrap();
            assert_eq!(value, expected);
        }

        let source_commands = unique_chunk(
            &after,
            "Map.events[id=7].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let source_payload = &rewritten
            [source_commands.payload_offset..source_commands.payload_offset + source_commands.size];
        assert!(
            source_payload
                .windows(b"Ol\xe1, viajante".len())
                .any(|window| window == b"Ol\xe1, viajante")
        );

        let cloned_commands = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let cloned_payload = &rewritten
            [cloned_commands.payload_offset..cloned_commands.payload_offset + cloned_commands.size];
        assert!(
            cloned_payload
                .windows(b"Bem-vindo, viajante!".len())
                .any(|window| window == b"Bem-vindo, viajante!")
        );

        let source_extension =
            unique_chunk(&before, "Map.events[id=7].Event.unknown_0x7c").unwrap();
        let cloned_extension = unique_chunk(&after, "Map.events[id=8].Event.unknown_0x7c").unwrap();
        assert_eq!(
            source_extension.payload_sha256,
            cloned_extension.payload_sha256
        );
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Map.events[id=8].Event.pages[id=1].EventPage.unknown_0x7b"
                && !chunk.recognized
        }));
    }

    #[test]
    fn npc_creation_rejects_occupied_out_of_bounds_and_non_next_ids() {
        let original = lmu_fixture(b"Hello");
        let occupied =
            clone_event_as_npc(&original, &npc_spec(7, 8, "Guardiao", 2, 3)).unwrap_err();
        assert_eq!(occupied.code, "npc_position_occupied");

        let out_of_bounds =
            clone_event_as_npc(&original, &npc_spec(7, 8, "Guardiao", 10, 0)).unwrap_err();
        assert_eq!(out_of_bounds.code, "npc_position_out_of_bounds");

        let wrong_id =
            clone_event_as_npc(&original, &npc_spec(7, 9, "Guardiao", 4, 5)).unwrap_err();
        assert_eq!(wrong_id.code, "event_id_not_next");

        let missing_source =
            clone_event_as_npc(&original, &npc_spec(99, 8, "Guardiao", 4, 5)).unwrap_err();
        assert_eq!(missing_source.code, "source_event_not_found");

        let mut mismatched_spec = npc_spec(7, 8, "Guardiao", 4, 5);
        mismatched_spec.map_width = 9;
        let mismatched_dimensions = clone_event_as_npc(&original, &mismatched_spec).unwrap_err();
        assert_eq!(mismatched_dimensions.code, "map_dimensions_mismatch");
    }

    #[test]
    fn npc_creation_rejects_invalid_names_and_encodings() {
        let original = lmu_fixture(b"Hello");
        let blank = clone_event_as_npc(&original, &npc_spec(7, 8, "  ", 4, 5)).unwrap_err();
        assert_eq!(blank.code, "event_name_invalid");

        let mut unsupported_spec = npc_spec(7, 8, "Guardiao", 4, 5);
        unsupported_spec.encoding = "no-such-encoding".to_owned();
        let unsupported = clone_event_as_npc(&original, &unsupported_spec).unwrap_err();
        assert_eq!(unsupported.code, "encoding_unsupported");

        let unrepresentable =
            clone_event_as_npc(&original, &npc_spec(7, 8, "Guardião 😀", 4, 5)).unwrap_err();
        assert_eq!(unrepresentable.code, "text_not_representable");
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
    fn rewritten_lmu_is_readable_by_installed_liblcf_when_configured() {
        let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") else {
            return;
        };
        let directory = unique_temp_directory();
        let map_path = directory.join("Map0001.lmu");
        let clone_spec = npc_spec(7, 8, "NPC QA", 4, 5);
        let message_edit = NpcMessageEdit {
            page_id: 1,
            command_index: 1,
            line: "Bem-vindo, viajante!".to_owned(),
        };
        let rewritten = create_npc_from_event(
            &lmu_fixture(b"Ol\xe1, viajante"),
            &clone_spec,
            &message_edit,
        )
        .unwrap();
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
        assert!(xml.contains("NPC QA"));
        assert!(xml.contains("Bem-vindo, viajante!"));
        fs::remove_dir_all(directory).unwrap();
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
}
