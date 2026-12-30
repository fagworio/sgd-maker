use super::codec::{
    LosslessEditError, Replacement, apply_replacements, database_collection_record_count, error,
    push_chunk, rebuild_chunk, scan_object_end, unique_chunk, unmodified_chunks_preserved,
};
use crate::lcf_audit::{self, AuditReport};
use crate::lcf_binary::{encode_varint, read_varint};
use encoding_rs::WINDOWS_1252;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_GRAPHIC_FILENAME_BYTES: usize = 255;
const MAX_ACTOR_NAME_ASCII_BYTES: usize = 12;
const MAX_ACTOR_NAME_WINDOWS_1252_BYTES: usize = 12;
const MAX_NEW_ACTOR_TITLE_ASCII_BYTES: usize = 12;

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

    pub(in crate::lcf_lossless) fn encode_lcf_payload(&self) -> Vec<u8> {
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

/// Replaces the map character graphic reference for an existing actor using a
/// lossless compare-and-swap edit. It does not alter the actor's battler
/// animation profile or any BattleCharSet used by that profile.
pub fn replace_actor_battler_graphic(
    input: &[u8],
    actor_id: u32,
    expected_name: &str,
    expected_index: u8,
    replacement_name: &str,
    replacement_index: u8,
) -> Result<Vec<u8>, LosslessEditError> {
    if actor_id == 0 {
        return Err(error(
            "actor_id_invalid",
            "An RPG Maker actor ID must be greater than zero.",
        ));
    }
    validate_database_actor_graphic(
        Some(DatabaseActorGraphic {
            name: expected_name,
            index: expected_index,
        }),
        "character",
    )?;
    validate_database_actor_graphic(
        Some(DatabaseActorGraphic {
            name: replacement_name,
            index: replacement_index,
        }),
        "character",
    )?;

    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    let actors_chunk = unique_chunk(&before, "Database.actors")?;
    let prefix = format!("Database.actors[id={actor_id}].Actor");
    let name_path = format!("{prefix}.character_name");
    let index_path = format!("{prefix}.character_index");
    let name_chunk = unique_chunk(&before, &name_path)?;
    let index_chunk = unique_chunk(&before, &index_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The actor graphic name range is invalid.",
            )
        })?;
    if input.get(name_chunk.payload_offset..name_end) != Some(expected_name.as_bytes()) {
        return Err(error(
            "actor_graphic_expected_value_mismatch",
            "The actor map character filename no longer matches the expected value.",
        ));
    }
    let index_end = index_chunk
        .payload_offset
        .checked_add(index_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The actor graphic index range is invalid.",
            )
        })?;
    let mut cursor = index_chunk.payload_offset;
    let current_index = read_varint(input, &mut cursor, index_end)
        .map_err(|_| error("lcf_range_invalid", "The actor graphic index is malformed."))?;
    if cursor != index_end || current_index != u32::from(expected_index) {
        return Err(error(
            "actor_graphic_expected_value_mismatch",
            "The actor map character index no longer matches the expected value.",
        ));
    }

    let actors_end = actors_chunk
        .payload_offset
        .checked_add(actors_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| error("lcf_range_invalid", "The actors array range is invalid."))?;
    let index_payload = encode_varint(u32::from(replacement_index));
    let mut patches = vec![
        Replacement {
            start: name_chunk.offset,
            end: name_end,
            bytes: rebuild_chunk(input, name_chunk, replacement_name.as_bytes())?,
        },
        Replacement {
            start: index_chunk.offset,
            end: index_end,
            bytes: rebuild_chunk(input, index_chunk, &index_payload)?,
        },
    ];
    patches.sort_by_key(|patch| patch.start);
    let actors_payload =
        apply_replacements(input, actors_chunk.payload_offset, actors_end, &patches)?;
    let actors_patch = Replacement {
        start: actors_chunk.offset,
        end: actors_end,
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
    verify_actor_graphic(
        &rewritten,
        &after,
        actor_id,
        DatabaseActorGraphic {
            name: replacement_name,
            index: replacement_index,
        },
        "character_name",
        "character_index",
    )?;
    if !unmodified_chunks_preserved(
        &before,
        &after,
        &["Database.actors", name_path.as_str(), index_path.as_str()],
    ) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LDB chunk outside the selected actor map character graphic and actors array changed.",
        ));
    }
    Ok(rewritten)
}

/// Replaces the BattleCharSet reference used by one battler animation pose.
/// The replacement asset must be bound by the caller to the authorized project
/// snapshot and transaction policy.
pub fn replace_battler_animation_pose_graphic(
    input: &[u8],
    battler_animation_id: u32,
    pose_id: u32,
    expected_name: &str,
    expected_index: u8,
    replacement_name: &str,
    replacement_index: u8,
) -> Result<Vec<u8>, LosslessEditError> {
    if battler_animation_id == 0 || pose_id == 0 {
        return Err(error(
            "battler_pose_id_invalid",
            "Battler animation and pose IDs must be greater than zero.",
        ));
    }
    for (name, index) in [
        (expected_name, expected_index),
        (replacement_name, replacement_index),
    ] {
        if name.is_empty()
            || name.len() > MAX_GRAPHIC_FILENAME_BYTES
            || !name.is_ascii()
            || name
                .bytes()
                .any(|byte| byte.is_ascii_control() || matches!(byte, b'/' | b'\\'))
        {
            return Err(error(
                "battler_pose_graphic_reference_invalid",
                "A battler pose graphic must be a printable ASCII filename from the authorized project snapshot.",
            ));
        }
        if index > 7 {
            return Err(error(
                "battler_pose_graphic_index_invalid",
                "The battler pose graphic index exceeds the observed BattleCharSet range.",
            ));
        }
    }

    let before = lcf_audit::audit_bytes(input);
    if before.status != "ok" || before.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    let root_path =
        format!("Database.battleranimations[id={battler_animation_id}].BattlerAnimation.poses");
    let collection_path = "Database.battleranimations";
    let prefix = format!(
        "Database.battleranimations[id={battler_animation_id}].BattlerAnimation.poses[id={pose_id}].BattlerAnimationPose"
    );
    let name_path = format!("{prefix}.battler_name");
    let index_path = format!("{prefix}.battler_index");
    let root = unique_chunk(&before, &root_path)?;
    let collection = unique_chunk(&before, collection_path)?;
    let name_chunk = unique_chunk(&before, &name_path)?;
    let index_chunk = unique_chunk(&before, &index_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The battler pose graphic name range is invalid.",
            )
        })?;
    if input.get(name_chunk.payload_offset..name_end) != Some(expected_name.as_bytes()) {
        return Err(error(
            "battler_pose_graphic_expected_value_mismatch",
            "The battler pose BattleCharSet filename no longer matches the expected value.",
        ));
    }
    let index_end = index_chunk
        .payload_offset
        .checked_add(index_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The battler pose graphic index range is invalid.",
            )
        })?;
    let mut cursor = index_chunk.payload_offset;
    let current_index = read_varint(input, &mut cursor, index_end).map_err(|_| {
        error(
            "lcf_range_invalid",
            "The battler pose graphic index is malformed.",
        )
    })?;
    if cursor != index_end || current_index != u32::from(expected_index) {
        return Err(error(
            "battler_pose_graphic_expected_value_mismatch",
            "The battler pose BattleCharSet index no longer matches the expected value.",
        ));
    }
    let root_end = root
        .payload_offset
        .checked_add(root.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The battler poses array range is invalid.",
            )
        })?;
    let mut patches = vec![
        Replacement {
            start: name_chunk.offset,
            end: name_end,
            bytes: rebuild_chunk(input, name_chunk, replacement_name.as_bytes())?,
        },
        Replacement {
            start: index_chunk.offset,
            end: index_end,
            bytes: rebuild_chunk(
                input,
                index_chunk,
                &encode_varint(u32::from(replacement_index)),
            )?,
        },
    ];
    patches.sort_by_key(|patch| patch.start);
    let poses_payload = apply_replacements(input, root.payload_offset, root_end, &patches)?;
    let poses_patch = Replacement {
        start: root.offset,
        end: root_end,
        bytes: rebuild_chunk(input, root, &poses_payload)?,
    };
    let collection_end = collection
        .payload_offset
        .checked_add(collection.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The battler animations array range is invalid.",
            )
        })?;
    let collection_payload = apply_replacements(
        input,
        collection.payload_offset,
        collection_end,
        &[poses_patch],
    )?;
    let collection_patch = Replacement {
        start: collection.offset,
        end: collection_end,
        bytes: rebuild_chunk(input, collection, &collection_payload)?,
    };
    let rewritten = apply_replacements(input, 0, input.len(), &[collection_patch])?;
    let after = lcf_audit::audit_bytes(&rewritten);
    if after.status != "ok" || after.format.as_deref() != Some("ldb") {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten LDB failed structural readback.",
        ));
    }
    let after_name = unique_chunk(&after, &name_path)?;
    let after_name_end = after_name
        .payload_offset
        .checked_add(after_name.size)
        .filter(|end| *end <= rewritten.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The rewritten battler pose filename range is invalid.",
            )
        })?;
    let after_index = unique_chunk(&after, &index_path)?;
    let after_index_end = after_index
        .payload_offset
        .checked_add(after_index.size)
        .filter(|end| *end <= rewritten.len())
        .ok_or_else(|| {
            error(
                "lcf_range_invalid",
                "The rewritten battler pose index range is invalid.",
            )
        })?;
    let mut after_cursor = after_index.payload_offset;
    let readback_index =
        read_varint(&rewritten, &mut after_cursor, after_index_end).map_err(|_| {
            error(
                "rewrite_readback_failed",
                "The rewritten battler pose index is malformed.",
            )
        })?;
    if rewritten.get(after_name.payload_offset..after_name_end) != Some(replacement_name.as_bytes())
        || after_cursor != after_index_end
        || readback_index != u32::from(replacement_index)
    {
        return Err(error(
            "rewrite_readback_failed",
            "The rewritten battler pose BattleCharSet does not match the requested filename and index.",
        ));
    }
    if !unmodified_chunks_preserved(
        &before,
        &after,
        &[
            collection_path,
            root_path.as_str(),
            name_path.as_str(),
            index_path.as_str(),
        ],
    ) {
        return Err(error(
            "unmodified_chunk_changed",
            "An LDB chunk outside the selected battler pose graphic and poses array changed.",
        ));
    }
    Ok(rewritten)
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
///
pub fn database_actor_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.actors")
}

pub(super) fn existing_chunks_preserved_around_new_actor(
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

pub(super) fn validate_actor_name_ascii(name: &str) -> Result<(), LosslessEditError> {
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

pub(super) fn encode_actor_name_windows_1252(name: &str) -> Result<Vec<u8>, LosslessEditError> {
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
