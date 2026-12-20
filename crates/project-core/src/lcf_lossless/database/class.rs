use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use super::super::ldb::{ActorParameterCurves, ActorSkillLearning};
use crate::lcf_binary::encode_varint;

pub const MAX_CLASS_COUNT: u32 = 5000;
pub const MAX_CLASS_NAME_BYTES: usize = 20;
pub const MAX_CLASS_EXP_VALUE: i32 = 999;
pub const CLASS_BATTLE_COMMAND_SLOTS: usize = 7;
pub const CLASS_DEFAULT_PROFILE: &str = "rpgmaker2003-steam-1.1.2.1-class-v1";
/// Slots observed in 8 of the 18 stock classes of the audited RM2K3 database
/// (Attack, Defend, Items, Escape, none, unused, none).
pub const CLASS_DEFAULT_BATTLE_COMMANDS: [i32; CLASS_BATTLE_COMMAND_SLOTS] = [1, 3, 4, 5, 0, -1, 0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseClass<'a> {
    pub id: u32,
    pub name: &'a [u8],
    pub two_weapon: bool,
    pub lock_equipment: bool,
    pub auto_battle: bool,
    pub super_guard: bool,
    pub parameter_curves: &'a ActorParameterCurves,
    pub exp_base: i32,
    pub exp_inflation: i32,
    pub exp_correction: i32,
    pub battler_animation_id: Option<u32>,
    pub skill_learnings: &'a [ActorSkillLearning],
    pub state_ranks: &'a [u8],
    pub attribute_ranks: &'a [u8],
    pub battle_commands: [i32; CLASS_BATTLE_COMMAND_SLOTS],
}

pub fn database_class_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.classes")
}

pub fn append_database_class(
    input: &[u8],
    class: &NewDatabaseClass<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_class_fields(class)?;
    let record = encode_database_class(class);
    let initialized = ensure_classes_collection(input)?;
    let prefix = format!("Database.classes[id={}].Class.", class.id);
    let (rewritten, after) = append_database_record(
        &initialized,
        "Database.classes",
        &prefix,
        "class",
        class.id,
        &record,
    )?;
    let name_path = format!("{prefix}name");
    if unique_chunk(&after, &name_path)?.size != class.name.len() {
        return Err(error(
            "class_creation_postcondition_failed",
            "Re-auditing RPG_RT.ldb did not confirm the appended Class name.",
        ));
    }
    Ok(rewritten)
}

fn ensure_classes_collection(input: &[u8]) -> Result<Vec<u8>, LosslessEditError> {
    let report = crate::lcf_audit::audit_bytes(input);
    if report.status != "ok" || report.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    if report
        .chunks
        .iter()
        .any(|chunk| chunk.logical_path == "Database.classes")
    {
        return Ok(input.to_vec());
    }

    // Some minimal/synthetic databases omit empty collections. Insert only the
    // missing top-level array, in field-ID order, without reserializing peers.
    let insertion_offset = report
        .chunks
        .iter()
        .filter(|chunk| chunk.structure == "Database" && chunk.id > 0x1e)
        .map(|chunk| chunk.offset)
        .min()
        .unwrap_or(input.len());
    if insertion_offset > input.len() {
        return Err(error(
            "lcf_range_invalid",
            "The insertion point for the missing Classes array is invalid.",
        ));
    }
    let mut empty_collection = encode_varint(0x1e);
    empty_collection.extend(encode_varint(1));
    empty_collection.push(0); // zero records
    let mut initialized = Vec::with_capacity(input.len() + empty_collection.len());
    initialized.extend_from_slice(&input[..insertion_offset]);
    initialized.extend_from_slice(&empty_collection);
    initialized.extend_from_slice(&input[insertion_offset..]);
    let after = crate::lcf_audit::audit_bytes(&initialized);
    if after.status != "ok"
        || !after
            .chunks
            .iter()
            .any(|chunk| chunk.logical_path == "Database.classes")
    {
        return Err(error(
            "rewrite_readback_failed",
            "The initialized empty Classes array did not pass structural readback.",
        ));
    }
    Ok(initialized)
}

fn validate_curve(
    values: &[i16],
    min: i16,
    code: &'static str,
    message: &'static str,
) -> Result<(), LosslessEditError> {
    if values.len() != ActorParameterCurves::LEVEL_COUNT
        || values
            .iter()
            .any(|value| !(min..=ActorParameterCurves::MAX_VALUE).contains(value))
    {
        return Err(error(code, message));
    }
    Ok(())
}

pub fn validate_class_parameter_curves(
    curves: &ActorParameterCurves,
) -> Result<(), LosslessEditError> {
    const MESSAGE: &str = "Each class parameter curve must contain exactly 99 values; max_sp allows 0..=9999 and every other curve 1..=9999.";
    validate_curve(&curves.max_hp, 1, "class_parameter_curve_invalid", MESSAGE)?;
    validate_curve(&curves.max_sp, 0, "class_parameter_curve_invalid", MESSAGE)?;
    validate_curve(&curves.attack, 1, "class_parameter_curve_invalid", MESSAGE)?;
    validate_curve(&curves.defense, 1, "class_parameter_curve_invalid", MESSAGE)?;
    validate_curve(&curves.spirit, 1, "class_parameter_curve_invalid", MESSAGE)?;
    validate_curve(&curves.agility, 1, "class_parameter_curve_invalid", MESSAGE)
}

fn validate_new_class_fields(class: &NewDatabaseClass<'_>) -> Result<(), LosslessEditError> {
    if class.id == 0 || class.id > MAX_CLASS_COUNT {
        return Err(error(
            "class_id_out_of_range",
            "new_class_id must be within 1..=5000.",
        ));
    }
    if class.name.is_empty()
        || class.name.iter().all(|b| b.is_ascii_whitespace())
        || class.name.len() > MAX_CLASS_NAME_BYTES
        || class.name.iter().any(|&b| b < 0x20 || b == 0x7f)
    {
        return Err(error(
            "class_name_invalid",
            "Class name must be non-empty and 1..=20 bytes without control chars.",
        ));
    }
    validate_class_parameter_curves(class.parameter_curves)?;
    if !(1..=MAX_CLASS_EXP_VALUE).contains(&class.exp_base)
        || !(1..=MAX_CLASS_EXP_VALUE).contains(&class.exp_inflation)
        || !(-MAX_CLASS_EXP_VALUE..=MAX_CLASS_EXP_VALUE).contains(&class.exp_correction)
    {
        return Err(error(
            "class_exp_curve_out_of_range",
            "exp_base and exp_inflation must be within 1..=999 and exp_correction within -999..=999.",
        ));
    }
    if class
        .battler_animation_id
        .is_some_and(|id| id == 0 || id > MAX_CLASS_COUNT)
    {
        return Err(error(
            "class_battler_animation_out_of_range",
            "battler_animation_id must be within 1..=5000.",
        ));
    }
    if !class.skill_learnings.is_empty() {
        ActorSkillLearning::validate_all(class.skill_learnings)?;
    }
    if class.state_ranks.len() > MAX_CLASS_COUNT as usize
        || class.state_ranks.iter().any(|&rank| rank > 4)
    {
        return Err(error(
            "class_state_rank_out_of_range",
            "state_ranks values must be within 0..=4 (A..E).",
        ));
    }
    if class.attribute_ranks.len() > MAX_CLASS_COUNT as usize
        || class.attribute_ranks.iter().any(|&rank| rank > 4)
    {
        return Err(error(
            "class_attribute_rank_out_of_range",
            "attribute_ranks values must be within 0..=4 (A..E).",
        ));
    }
    if class
        .battle_commands
        .iter()
        .any(|&command| !(-1..=MAX_CLASS_COUNT as i32).contains(&command))
    {
        return Err(error(
            "class_battle_command_out_of_range",
            "battle_commands entries must be -1 or within 0..=5000.",
        ));
    }
    Ok(())
}

fn encode_class_skill_learnings(learnings: &[ActorSkillLearning]) -> Vec<u8> {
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

fn encode_database_class(class: &NewDatabaseClass<'_>) -> Vec<u8> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, class.name);
    for (tag, enabled) in [
        (0x15, class.two_weapon),
        (0x16, class.lock_equipment),
        (0x17, class.auto_battle),
        (0x18, class.super_guard),
    ] {
        if enabled {
            push_chunk(&mut record, tag, &encode_varint(1));
        }
    }
    push_chunk(
        &mut record,
        0x1f,
        &class.parameter_curves.encode_lcf_payload(),
    );
    push_chunk(&mut record, 0x29, &encode_varint(class.exp_base as u32));
    push_chunk(
        &mut record,
        0x2a,
        &encode_varint(class.exp_inflation as u32),
    );
    // exp_correction is a signed int32 stored as a varint of its two's-complement bits.
    push_chunk(
        &mut record,
        0x2b,
        &encode_varint(class.exp_correction as u32),
    );
    if let Some(animation_id) = class.battler_animation_id {
        push_chunk(&mut record, 0x3e, &encode_varint(animation_id));
    }
    let learnings = if class.skill_learnings.is_empty() {
        vec![0]
    } else {
        encode_class_skill_learnings(class.skill_learnings)
    };
    push_chunk(&mut record, 0x3f, &learnings);
    if class.state_ranks.is_empty() {
        push_chunk(&mut record, 0x48, &[]);
    } else {
        push_chunk(
            &mut record,
            0x47,
            &encode_varint(class.state_ranks.len() as u32),
        );
        push_chunk(&mut record, 0x48, class.state_ranks);
    }
    if class.attribute_ranks.is_empty() {
        push_chunk(&mut record, 0x4a, &[]);
    } else {
        push_chunk(
            &mut record,
            0x49,
            &encode_varint(class.attribute_ranks.len() as u32),
        );
        push_chunk(&mut record, 0x4a, class.attribute_ranks);
    }
    let mut commands = Vec::with_capacity(CLASS_BATTLE_COMMAND_SLOTS * 4);
    for command in class.battle_commands {
        commands.extend_from_slice(&command.to_le_bytes());
    }
    push_chunk(&mut record, 0x50, &commands);
    record.extend(encode_varint(0));
    record
}
