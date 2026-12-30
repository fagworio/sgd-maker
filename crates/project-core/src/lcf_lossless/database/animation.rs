use super::super::codec::{
    LosslessEditError, Replacement, apply_replacements, error, rebuild_chunk, scan_object_end,
    unique_chunk, unmodified_chunks_preserved,
};
use crate::lcf_audit::{self, AuditReport};
use crate::lcf_binary::{encode_varint, read_varint};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) struct ScalarPathErrors {
    pub(super) malformed_code: &'static str,
    pub(super) mismatch_code: &'static str,
    pub(super) mismatch_message: &'static str,
    pub(super) malformed_message: &'static str,
}

/// Numeric animation-cell fields that can be changed without reserializing the
/// rest of the `AnimationCellData` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationCellScalar {
    CellId,
    X,
    Y,
    Zoom,
    ToneRed,
    ToneGreen,
    ToneBlue,
    ToneGray,
    Transparency,
}

impl AnimationCellScalar {
    pub(crate) const fn field_name(self) -> &'static str {
        match self {
            Self::CellId => "cell_id",
            Self::X => "x",
            Self::Y => "y",
            Self::Zoom => "zoom",
            Self::ToneRed => "tone_red",
            Self::ToneGreen => "tone_green",
            Self::ToneBlue => "tone_blue",
            Self::ToneGray => "tone_gray",
            Self::Transparency => "transparency",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationTimingScalar {
    Frame,
    FlashScope,
    FlashRed,
    FlashGreen,
    FlashBlue,
    FlashPower,
    ScreenShake,
    SoundVolume,
    SoundTempo,
    SoundBalance,
}

impl AnimationTimingScalar {
    pub(crate) const fn proposal_name(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::FlashScope => "flash_scope",
            Self::FlashRed => "flash_red",
            Self::FlashGreen => "flash_green",
            Self::FlashBlue => "flash_blue",
            Self::FlashPower => "flash_power",
            Self::ScreenShake => "screen_shake",
            Self::SoundVolume => "sound_volume",
            Self::SoundTempo => "sound_tempo",
            Self::SoundBalance => "sound_balance",
        }
    }

    pub(crate) const fn field_name(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::FlashScope => "flash_scope",
            Self::FlashRed => "flash_red",
            Self::FlashGreen => "flash_green",
            Self::FlashBlue => "flash_blue",
            Self::FlashPower => "flash_power",
            Self::ScreenShake => "screen_shake",
            Self::SoundVolume => "volume",
            Self::SoundTempo => "tempo",
            Self::SoundBalance => "balance",
        }
    }

    const fn sound_field(self) -> bool {
        matches!(
            self,
            Self::SoundVolume | Self::SoundTempo | Self::SoundBalance
        )
    }
}

/// Replaces one existing numeric cell field in an LDB animation in memory.
///
/// The expected value is a compare-and-swap guard. Only the target field and
/// the enclosing animation arrays are rebuilt; sibling records and unknown
/// chunks remain byte-for-byte identical. This is a serialization primitive,
/// not a filesystem writer or transaction authorization.
pub fn replace_animation_cell_scalar(
    input: &[u8],
    animation_id: u32,
    frame_id: u32,
    cell_id: u32,
    field: AnimationCellScalar,
    expected_value: i32,
    replacement_value: i32,
) -> Result<Vec<u8>, LosslessEditError> {
    if animation_id == 0 || frame_id == 0 || cell_id == 0 {
        return Err(error(
            "animation_cell_id_invalid",
            "Animation, frame, and cell IDs must be positive.",
        ));
    }

    let target_path = format!(
        "Database.animations[id={animation_id}].Animation.frames[id={frame_id}].AnimationFrame.cells[id={cell_id}].AnimationCellData.{}",
        field.field_name()
    );
    replace_i32_scalar_path(
        input,
        &target_path,
        expected_value,
        replacement_value,
        ScalarPathErrors {
            malformed_code: "animation_scalar_value_invalid",
            mismatch_code: "animation_cell_expected_value_mismatch",
            mismatch_message: "The animation-cell field no longer matches the expected value.",
            malformed_message: "The animation-cell value is malformed.",
        },
    )
}

/// Replaces one existing numeric timing or sound field in an LDB animation in memory.
/// The operation uses the same compare-and-swap and byte-preserving rebuild as cells.
pub fn replace_animation_timing_scalar(
    input: &[u8],
    animation_id: u32,
    timing_id: u32,
    field: AnimationTimingScalar,
    expected_value: i32,
    replacement_value: i32,
) -> Result<Vec<u8>, LosslessEditError> {
    if animation_id == 0 || timing_id == 0 {
        return Err(error(
            "animation_timing_id_invalid",
            "Animation and timing IDs must be positive.",
        ));
    }
    let target_path = if field.sound_field() {
        format!(
            "Database.animations[id={animation_id}].Animation.timings[id={timing_id}].AnimationTiming.se.Sound.{}",
            field.field_name()
        )
    } else {
        format!(
            "Database.animations[id={animation_id}].Animation.timings[id={timing_id}].AnimationTiming.{}",
            field.field_name()
        )
    };
    replace_i32_scalar_path(
        input,
        &target_path,
        expected_value,
        replacement_value,
        ScalarPathErrors {
            malformed_code: "animation_scalar_value_invalid",
            mismatch_code: "animation_timing_expected_value_mismatch",
            mismatch_message: "The animation timing field no longer matches the expected value.",
            malformed_message: "The animation timing value is malformed.",
        },
    )
}

/// Reorders the complete opaque frame objects among the existing stable frame
/// IDs. The replacement list names source frame contents in destination ID
/// order; IDs remain sorted and no frame or unknown chunk is created or lost.
pub fn replace_animation_frame_sequence(
    input: &[u8],
    animation_id: u32,
    expected_frame_ids: &[u32],
    replacement_frame_ids: &[u32],
) -> Result<Vec<u8>, LosslessEditError> {
    if animation_id == 0
        || expected_frame_ids.is_empty()
        || expected_frame_ids.len() != replacement_frame_ids.len()
        || expected_frame_ids.len() > 1000
        || expected_frame_ids.contains(&0)
        || replacement_frame_ids.contains(&0)
    {
        return Err(error(
            "animation_frame_sequence_invalid",
            "The frame sequence must contain the same nonempty bounded number of positive IDs.",
        ));
    }

    let mut expected_set = expected_frame_ids.to_vec();
    let mut replacement_set = replacement_frame_ids.to_vec();
    expected_set.sort_unstable();
    replacement_set.sort_unstable();
    if expected_set.windows(2).any(|pair| pair[0] == pair[1]) || replacement_set != expected_set {
        return Err(error(
            "animation_frame_sequence_invalid",
            "The replacement sequence must be an exact permutation of the expected frame IDs.",
        ));
    }

    let before = lcf_audit::audit_bytes(input);
    require_valid_ldb(&before)?;
    let target_path = format!("Database.animations[id={animation_id}].Animation.frames");
    let target = unique_chunk(&before, &target_path)?;
    let payload_end = target
        .payload_offset
        .checked_add(target.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The animation frame array is invalid."))?;
    let payload = input
        .get(target.payload_offset..payload_end)
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The animation frame array is truncated.",
            )
        })?;
    let records = scan_animation_frame_records(payload)?;
    let actual_ids = records.iter().map(|record| record.0).collect::<Vec<_>>();
    if actual_ids != expected_frame_ids {
        return Err(error(
            "animation_frame_sequence_expected_mismatch",
            "The animation frame IDs no longer match the expected sequence.",
        ));
    }
    let records_by_id = records
        .iter()
        .map(|(id, start, end)| (*id, (*start, *end)))
        .collect::<BTreeMap<_, _>>();

    let mut reordered = encode_varint(records.len() as u32);
    for (destination, source_id) in actual_ids.iter().zip(replacement_frame_ids) {
        let (start, end) = records_by_id.get(source_id).copied().ok_or_else(|| {
            error(
                "animation_frame_sequence_invalid",
                "A replacement frame ID is missing from the existing animation.",
            )
        })?;
        reordered.extend(encode_varint(*destination));
        reordered.extend_from_slice(&payload[start..end]);
    }

    let target_chunk_bytes = rebuild_chunk(input, target, &reordered)?;
    let mut changed_paths = vec![target_path.clone()];
    let mut ancestors = before
        .chunks
        .iter()
        .filter(|chunk| {
            chunk.logical_path != target_path
                && (target_path.starts_with(&format!("{}.", chunk.logical_path))
                    || target_path.starts_with(&format!("{}[", chunk.logical_path)))
        })
        .map(|chunk| chunk.logical_path.clone())
        .collect::<Vec<_>>();
    for frame_id in &actual_ids {
        let frame_path = format!("{target_path}[id={frame_id}].AnimationFrame");
        changed_paths.extend(
            before
                .chunks
                .iter()
                .filter(|chunk| {
                    chunk.logical_path == frame_path
                        || chunk.logical_path.starts_with(&format!("{frame_path}."))
                })
                .map(|chunk| chunk.logical_path.clone()),
        );
    }
    ancestors.sort_by_key(|path| std::cmp::Reverse(path.len()));

    let mut rewritten = apply_replacements(
        input,
        0,
        input.len(),
        &[Replacement {
            start: target.offset,
            end: payload_end,
            bytes: target_chunk_bytes.clone(),
        }],
    )?;
    let mut size_delta = target_chunk_bytes.len() as isize
        - (target.payload_offset + target.size - target.offset) as isize;
    for ancestor_path in ancestors {
        let ancestor = unique_chunk(&before, &ancestor_path)?;
        let ancestor_end = ancestor
            .payload_offset
            .checked_add(ancestor.size)
            .and_then(|end| end.checked_add_signed(size_delta))
            .filter(|end| *end <= rewritten.len())
            .ok_or_else(|| error("lcf_range_invalid", "An enclosing LCF array is invalid."))?;
        let ancestor_payload = rewritten
            .get(ancestor.payload_offset..ancestor_end)
            .ok_or_else(|| error("lcf_range_invalid", "An enclosing LCF array is truncated."))?;
        let ancestor_bytes = rebuild_chunk(&rewritten, ancestor, ancestor_payload)?;
        let old_ancestor_len = ancestor.payload_offset + ancestor.size - ancestor.offset;
        rewritten = apply_replacements(
            &rewritten,
            0,
            rewritten.len(),
            &[Replacement {
                start: ancestor.offset,
                end: ancestor_end,
                bytes: ancestor_bytes.clone(),
            }],
        )?;
        size_delta = ancestor_bytes.len() as isize - old_ancestor_len as isize;
        changed_paths.push(ancestor_path);
    }

    let after = lcf_audit::audit_bytes(&rewritten);
    require_valid_ldb(&after)?;
    let target_after = unique_chunk(&after, &target_path)?;
    let after_end = target_after
        .payload_offset
        .checked_add(target_after.size)
        .filter(|end| *end <= rewritten.len())
        .ok_or_else(|| error("lcf_range_invalid", "The rewritten frame array is invalid."))?;
    let after_payload = &rewritten[target_after.payload_offset..after_end];
    let after_records = scan_animation_frame_records(after_payload)?;
    if after_records
        .iter()
        .map(|record| record.0)
        .collect::<Vec<_>>()
        != actual_ids
    {
        return Err(error(
            "rewrite_readback_failed",
            "The stable frame IDs changed during sequence replacement.",
        ));
    }
    for (index, (_, start, end)) in after_records.iter().enumerate() {
        let source_id = replacement_frame_ids[index];
        let (source_start, source_end) = records_by_id[&source_id];
        if after_payload[*start..*end] != payload[source_start..source_end] {
            return Err(error(
                "rewrite_readback_failed",
                "A frame object did not match its requested source after readback.",
            ));
        }
    }
    for frame_id in &actual_ids {
        let frame_path = format!("{target_path}[id={frame_id}].AnimationFrame");
        changed_paths.extend(
            after
                .chunks
                .iter()
                .filter(|chunk| {
                    chunk.logical_path == frame_path
                        || chunk.logical_path.starts_with(&format!("{frame_path}."))
                })
                .map(|chunk| chunk.logical_path.clone()),
        );
    }
    let changed_refs = changed_paths.iter().map(String::as_str).collect::<Vec<_>>();
    if !unmodified_chunks_preserved(&before, &after, &changed_refs) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LDB chunk outside the reordered frame sequence changed.",
        ));
    }
    Ok(rewritten)
}

fn scan_animation_frame_records(
    array: &[u8],
) -> Result<Vec<(u32, usize, usize)>, LosslessEditError> {
    let mut cursor = 0;
    let count = read_varint(array, &mut cursor, array.len()).map_err(|_| {
        error(
            "animation_frame_array_invalid",
            "The frame count is malformed.",
        )
    })?;
    if count == 0 || count > 1000 {
        return Err(error(
            "animation_frame_array_invalid",
            "The animation must contain between one and 1,000 frames.",
        ));
    }
    let mut records = Vec::with_capacity(count as usize);
    let mut previous_id = 0;
    for _ in 0..count {
        let id = read_varint(array, &mut cursor, array.len())
            .map_err(|_| error("animation_frame_array_invalid", "A frame ID is malformed."))?;
        if id == 0 || id <= previous_id {
            return Err(error(
                "animation_frame_array_invalid",
                "Frame IDs must be positive, unique, and strictly increasing.",
            ));
        }
        previous_id = id;
        let start = cursor;
        cursor = scan_object_end(array, cursor).map_err(|_| {
            error(
                "animation_frame_array_invalid",
                "A frame object is malformed.",
            )
        })?;
        records.push((id, start, cursor));
    }
    if cursor != array.len() {
        return Err(error(
            "animation_frame_array_invalid",
            "The frame array contains trailing bytes.",
        ));
    }
    Ok(records)
}

pub(super) fn replace_i32_scalar_path(
    input: &[u8],
    target_path: &str,
    expected_value: i32,
    replacement_value: i32,
    errors: ScalarPathErrors,
) -> Result<Vec<u8>, LosslessEditError> {
    let before = lcf_audit::audit_bytes(input);
    require_valid_ldb(&before)?;
    let target = unique_chunk(&before, target_path)?;
    let payload_end = target
        .payload_offset
        .checked_add(target.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The scalar field range is invalid."))?;
    let current_value = decode_i32_chunk(
        input
            .get(target.payload_offset..payload_end)
            .ok_or_else(|| error("lcf_range_invalid", "The scalar field is truncated."))?,
        errors.malformed_code,
        errors.malformed_message,
    )?;
    if current_value != expected_value {
        return Err(error(errors.mismatch_code, errors.mismatch_message));
    }

    let mut encoded_value = Vec::new();
    encoded_value.extend(encode_varint(replacement_value as u32));
    let target_chunk_bytes = rebuild_chunk(input, target, &encoded_value)?;
    let mut changed_paths = vec![target_path.to_owned()];
    let mut ancestors = before
        .chunks
        .iter()
        .filter(|chunk| {
            chunk.logical_path != target_path
                && (target_path.starts_with(&format!("{}.", chunk.logical_path))
                    || target_path.starts_with(&format!("{}[", chunk.logical_path)))
        })
        .map(|chunk| chunk.logical_path.clone())
        .collect::<Vec<_>>();
    ancestors.sort_by_key(|path| std::cmp::Reverse(path.len()));

    let target_end = target.payload_offset + target.size;
    let mut rewritten = apply_replacements(
        input,
        0,
        input.len(),
        &[Replacement {
            start: target.offset,
            end: target_end,
            bytes: target_chunk_bytes.clone(),
        }],
    )?;
    let mut size_delta = target_chunk_bytes.len() as isize
        - (target.payload_offset + target.size - target.offset) as isize;
    for ancestor_path in ancestors {
        let ancestor = unique_chunk(&before, &ancestor_path)?;
        let ancestor_end = ancestor
            .payload_offset
            .checked_add(ancestor.size)
            .and_then(|end| end.checked_add_signed(size_delta))
            .filter(|end| *end <= rewritten.len())
            .ok_or_else(|| error("lcf_range_invalid", "An enclosing LCF array is invalid."))?;
        if ancestor.payload_offset > ancestor_end {
            return Err(error(
                "lcf_range_invalid",
                "An enclosing LCF array has an invalid payload range.",
            ));
        }
        let payload = rewritten
            .get(ancestor.payload_offset..ancestor_end)
            .ok_or_else(|| error("lcf_range_invalid", "An enclosing LCF array is truncated."))?;
        let ancestor_bytes = rebuild_chunk(&rewritten, ancestor, payload)?;
        let old_ancestor_len = ancestor.payload_offset + ancestor.size - ancestor.offset;
        rewritten = apply_replacements(
            &rewritten,
            0,
            rewritten.len(),
            &[Replacement {
                start: ancestor.offset,
                end: ancestor_end,
                bytes: ancestor_bytes.clone(),
            }],
        )?;
        size_delta = ancestor_bytes.len() as isize - old_ancestor_len as isize;
        changed_paths.push(ancestor_path);
    }

    let after = lcf_audit::audit_bytes(&rewritten);
    require_valid_ldb(&after)?;
    let target_after = unique_chunk(&after, target_path)?;
    let target_after_end = target_after
        .payload_offset
        .checked_add(target_after.size)
        .filter(|end| *end <= rewritten.len())
        .ok_or_else(|| error("lcf_range_invalid", "The updated scalar field is invalid."))?;
    let actual_value = decode_i32_chunk(
        rewritten
            .get(target_after.payload_offset..target_after_end)
            .ok_or_else(|| {
                error(
                    "lcf_range_invalid",
                    "The updated scalar field is truncated.",
                )
            })?,
        errors.malformed_code,
        errors.malformed_message,
    )?;
    if actual_value != replacement_value {
        return Err(error(
            "rewrite_readback_failed",
            "The scalar value did not match the requested replacement.",
        ));
    }
    let changed_refs = changed_paths.iter().map(String::as_str).collect::<Vec<_>>();
    if !unmodified_chunks_preserved(&before, &after, &changed_refs) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LDB chunk outside the updated scalar path changed.",
        ));
    }
    Ok(rewritten)
}

fn require_valid_ldb(report: &AuditReport) -> Result<(), LosslessEditError> {
    if report.status != "ok" || report.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    Ok(())
}

fn decode_i32_chunk(
    payload: &[u8],
    malformed_code: &'static str,
    malformed_message: &'static str,
) -> Result<i32, LosslessEditError> {
    let mut cursor = 0;
    let value = read_varint(payload, &mut cursor, payload.len())
        .map_err(|_| error(malformed_code, malformed_message))? as i32;
    if cursor != payload.len() {
        return Err(error(
            malformed_code,
            "The scalar field has trailing bytes.",
        ));
    }
    Ok(value)
}
