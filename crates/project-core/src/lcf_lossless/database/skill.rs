use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use crate::lcf_binary::encode_varint;

const MAX_SKILL_NAME_ASCII_BYTES: usize = 20;
const MAX_SKILL_DESCRIPTION_ASCII_BYTES: usize = 50;
const MAX_SKILL_MESSAGE_ASCII_BYTES: usize = 50;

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
    pub state_effects: Vec<u32>,
    pub attribute_effects: Vec<u32>,
    pub battler_animation_id: Option<u32>,
}

/// A new database actor with editor-tested blank defaults and optional visuals.
///
/// The builder supplies the blank actor defaults observed from RPG Maker
/// 2003 Steam 1.1.2.1. It is buffer-only; it does not modify an LDB on disk or
/// authorize a transaction.
///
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
        && skill.state_effects.is_empty()
        && skill.attribute_effects.is_empty()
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
    if !skill.state_effects.is_empty() {
        super::item::push_bool_bitset(&mut record, 0x29, 0x2a, Some(&skill.state_effects));
    }
    if !skill.attribute_effects.is_empty() {
        super::item::push_bool_bitset(&mut record, 0x2b, 0x2c, Some(&skill.attribute_effects));
    }
    if let Some(battler_animation_id) = skill.battler_animation_id {
        push_chunk(&mut record, 0x31, &encode_varint(battler_animation_id));
    }
    record.extend(encode_varint(0));
    record
}
