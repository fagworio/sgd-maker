use crate::lcf_audit::{self, AuditReport, ChunkRecord};
use crate::lcf_binary::{encode_varint, read_varint};
use std::collections::BTreeMap;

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
///
pub(super) fn database_collection_record_count(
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

pub(super) fn append_database_record(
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
            match label {
                "skill" => "skill_id_not_next",
                "item" => "item_id_not_next",
                "class" => "class_id_not_next",
                _ => "actor_id_not_next",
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

pub(super) fn scan_database_sequential_array(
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

pub(super) fn existing_chunks_preserved_around_new_record(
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
///
pub(super) fn scan_object_end(input: &[u8], mut cursor: usize) -> Result<usize, LosslessEditError> {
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

pub(super) fn push_chunk(output: &mut Vec<u8>, id: u32, payload: &[u8]) {
    output.extend(encode_varint(id));
    output.extend(encode_varint(payload.len() as u32));
    output.extend_from_slice(payload);
}

pub(super) fn unmodified_chunks_preserved(
    before: &AuditReport,
    after: &AuditReport,
    changed_paths: &[&str],
) -> bool {
    chunk_fingerprints(before, changed_paths) == chunk_fingerprints(after, changed_paths)
}

pub(super) fn chunk_fingerprints(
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

pub(super) fn unique_chunk<'a>(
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
pub(super) struct Replacement {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) bytes: Vec<u8>,
}

pub(super) fn rebuild_chunk(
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

pub(super) fn apply_replacements(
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

pub(super) fn error(code: &'static str, message: &'static str) -> LosslessEditError {
    LosslessEditError { code, message }
}
