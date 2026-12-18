use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use crate::lcf_binary::encode_varint;

pub const MAX_STATE_COUNT: u32 = 5000;
pub const MAX_STATE_NAME_BYTES: usize = 20;
pub const MAX_STATE_MESSAGE_BYTES: usize = 50;
pub const STATE_DEFAULT_PROFILE: &str = "rpgmaker2003-steam-1.1.2.1-state-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseState<'a> {
    pub id: u32,
    pub name: &'a [u8],
    pub state_type: u8,
    pub color: u8,
    pub priority: u8,
    pub restriction: u8,
    pub a_rate: u8,
    pub b_rate: u8,
    pub c_rate: u8,
    pub d_rate: u8,
    pub e_rate: u8,
    pub hold_turn: u16,
    pub auto_release_prob: u8,
    pub release_by_damage: u8,
    pub affect_type: u8,
    pub affect_attack: bool,
    pub affect_defense: bool,
    pub affect_spirit: bool,
    pub affect_agility: bool,
    pub reduce_hit_ratio: u8,
    pub avoid_attacks: bool,
    pub reflect_magic: bool,
    pub cursed: bool,
    pub battler_animation_id: u32,
    pub restrict_skill: bool,
    pub restrict_skill_level: u8,
    pub restrict_magic: bool,
    pub restrict_magic_level: u8,
    pub hp_change_type: u8,
    pub sp_change_type: u8,
    pub message_actor: &'a [u8],
    pub message_enemy: &'a [u8],
    pub message_already: &'a [u8],
    pub message_affected: &'a [u8],
    pub message_recovery: &'a [u8],
    pub hp_change_max: u8,
    pub hp_change_val: u16,
    pub hp_change_map_steps: u8,
    pub hp_change_map_val: u16,
    pub sp_change_max: u8,
    pub sp_change_val: u16,
    pub sp_change_map_steps: u8,
    pub sp_change_map_val: u16,
}

pub fn database_state_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.states")
}

pub fn append_database_state(
    input: &[u8],
    state: &NewDatabaseState<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_state_limits(state)?;
    let record = encode_database_state(state);
    let prefix = format!("Database.states[id={}].State.", state.id);
    let (rewritten, after) = append_database_record(
        input,
        "Database.states",
        &prefix,
        "state",
        state.id,
        &record,
    )?;
    let name_path = format!("{prefix}name");
    let name_chunk = unique_chunk(&after, &name_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The state name range overflowed."))?;
    if rewritten.get(name_chunk.payload_offset..name_end) != Some(state.name) {
        return Err(error(
            "rewrite_readback_failed",
            "The new state name did not match the requested encoded bytes.",
        ));
    }
    Ok(rewritten)
}

fn validate_new_state_limits(state: &NewDatabaseState<'_>) -> Result<(), LosslessEditError> {
    if state.id <= 1 || state.id > MAX_STATE_COUNT {
        return Err(error(
            "state_id_invalid",
            "New state ID must be within 2..=5000 (State #1 Death is reserved).",
        ));
    }
    if state.name.is_empty() || state.name.len() > MAX_STATE_NAME_BYTES {
        return Err(error(
            "state_name_invalid",
            "State name must be 1..=20 encoded bytes.",
        ));
    }
    for msg in [
        state.message_actor,
        state.message_enemy,
        state.message_already,
        state.message_affected,
        state.message_recovery,
    ] {
        if msg.len() > MAX_STATE_MESSAGE_BYTES {
            return Err(error(
                "state_message_too_long",
                "State battle message exceeds 50 encoded bytes.",
            ));
        }
    }
    if state.state_type > 1 {
        return Err(error("state_type_invalid", "state_type must be 0 or 1."));
    }
    if state.color > 19 {
        return Err(error(
            "state_color_out_of_range",
            "color must be within 0..=19.",
        ));
    }
    if state.priority == 0 || state.priority > 100 {
        return Err(error(
            "state_priority_out_of_range",
            "priority must be within 1..=100.",
        ));
    }
    if state.restriction > 3 {
        return Err(error(
            "state_restriction_invalid",
            "restriction must be within 0..=3.",
        ));
    }
    for rate in [
        state.a_rate,
        state.b_rate,
        state.c_rate,
        state.d_rate,
        state.e_rate,
        state.auto_release_prob,
        state.release_by_damage,
        state.reduce_hit_ratio,
        state.hp_change_max,
        state.hp_change_map_steps,
        state.sp_change_max,
        state.sp_change_map_steps,
    ] {
        if rate > 100 {
            return Err(error(
                "state_percent_out_of_range",
                "Percentage/step rate fields must be within 0..=100.",
            ));
        }
    }
    if state.hold_turn > 999 {
        return Err(error(
            "state_hold_turn_out_of_range",
            "hold_turn must be within 0..=999.",
        ));
    }
    if state.affect_type > 2 || state.hp_change_type > 2 || state.sp_change_type > 2 {
        return Err(error(
            "state_enum_out_of_range",
            "affect_type, hp_change_type, and sp_change_type must be within 0..=2.",
        ));
    }
    if state.restrict_skill_level > 10 || state.restrict_magic_level > 10 {
        return Err(error(
            "state_restrict_level_out_of_range",
            "restrict_skill_level and restrict_magic_level must be within 0..=10.",
        ));
    }
    if state.hp_change_val > 999
        || state.hp_change_map_val > 999
        || state.sp_change_val > 999
        || state.sp_change_map_val > 999
    {
        return Err(error(
            "state_change_val_out_of_range",
            "hp/sp flat change values must be within 0..=999.",
        ));
    }
    if state.battler_animation_id > 5000 {
        return Err(error(
            "state_battler_animation_out_of_range",
            "battler_animation_id must be within 0..=5000.",
        ));
    }
    Ok(())
}

fn encode_database_state(state: &NewDatabaseState<'_>) -> Vec<u8> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, state.name);
    if state.state_type != 0 {
        push_chunk(
            &mut record,
            0x02,
            &encode_varint(u32::from(state.state_type)),
        );
    }
    if state.color != 6 {
        push_chunk(&mut record, 0x03, &encode_varint(u32::from(state.color)));
    }
    if state.priority != 50 {
        push_chunk(&mut record, 0x04, &encode_varint(u32::from(state.priority)));
    }
    if state.restriction != 0 {
        push_chunk(
            &mut record,
            0x05,
            &encode_varint(u32::from(state.restriction)),
        );
    }
    for (chunk_id, val, default) in [
        (0x0b, state.a_rate, 100),
        (0x0c, state.b_rate, 80),
        (0x0d, state.c_rate, 60),
        (0x0e, state.d_rate, 30),
        (0x0f, state.e_rate, 0),
    ] {
        if val != default {
            push_chunk(&mut record, chunk_id, &encode_varint(u32::from(val)));
        }
    }
    if state.hold_turn != 0 {
        push_chunk(
            &mut record,
            0x15,
            &encode_varint(u32::from(state.hold_turn)),
        );
    }
    if state.auto_release_prob != 0 {
        push_chunk(
            &mut record,
            0x16,
            &encode_varint(u32::from(state.auto_release_prob)),
        );
    }
    if state.release_by_damage != 0 {
        push_chunk(
            &mut record,
            0x17,
            &encode_varint(u32::from(state.release_by_damage)),
        );
    }
    if state.affect_type != 0 {
        push_chunk(
            &mut record,
            0x1e,
            &encode_varint(u32::from(state.affect_type)),
        );
    }
    for (chunk_id, flag) in [
        (0x1f, state.affect_attack),
        (0x20, state.affect_defense),
        (0x21, state.affect_spirit),
        (0x22, state.affect_agility),
    ] {
        if flag {
            push_chunk(&mut record, chunk_id, &[0x01]);
        }
    }
    if state.reduce_hit_ratio != 100 {
        push_chunk(
            &mut record,
            0x23,
            &encode_varint(u32::from(state.reduce_hit_ratio)),
        );
    }
    for (chunk_id, flag) in [
        (0x24, state.avoid_attacks),
        (0x25, state.reflect_magic),
        (0x26, state.cursed),
    ] {
        if flag {
            push_chunk(&mut record, chunk_id, &[0x01]);
        }
    }
    if state.battler_animation_id != 100 {
        push_chunk(
            &mut record,
            0x27,
            &encode_varint(state.battler_animation_id),
        );
    }
    if state.restrict_skill {
        push_chunk(&mut record, 0x29, &[0x01]);
    }
    if state.restrict_skill_level != 0 {
        push_chunk(
            &mut record,
            0x2a,
            &encode_varint(u32::from(state.restrict_skill_level)),
        );
    }
    if state.restrict_magic {
        push_chunk(&mut record, 0x2b, &[0x01]);
    }
    if state.restrict_magic_level != 0 {
        push_chunk(
            &mut record,
            0x2c,
            &encode_varint(u32::from(state.restrict_magic_level)),
        );
    }
    if state.hp_change_type != 0 {
        push_chunk(
            &mut record,
            0x2d,
            &encode_varint(u32::from(state.hp_change_type)),
        );
    }
    if state.sp_change_type != 0 {
        push_chunk(
            &mut record,
            0x2e,
            &encode_varint(u32::from(state.sp_change_type)),
        );
    }
    for (chunk_id, msg) in [
        (0x33, state.message_actor),
        (0x34, state.message_enemy),
        (0x35, state.message_already),
        (0x36, state.message_affected),
        (0x37, state.message_recovery),
    ] {
        if !msg.is_empty() {
            push_chunk(&mut record, chunk_id, msg);
        }
    }
    for (chunk_id, val) in [
        (0x3d, u32::from(state.hp_change_max)),
        (0x3e, u32::from(state.hp_change_val)),
        (0x3f, u32::from(state.hp_change_map_steps)),
        (0x40, u32::from(state.hp_change_map_val)),
        (0x41, u32::from(state.sp_change_max)),
        (0x42, u32::from(state.sp_change_val)),
        (0x43, u32::from(state.sp_change_map_steps)),
        (0x44, u32::from(state.sp_change_map_val)),
    ] {
        if val != 0 {
            push_chunk(&mut record, chunk_id, &encode_varint(val));
        }
    }
    record.push(0x00);
    record
}
