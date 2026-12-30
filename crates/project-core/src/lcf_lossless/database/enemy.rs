use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use super::animation::{ScalarPathErrors, replace_i32_scalar_path};
use crate::lcf_binary::encode_varint;

pub const MAX_ENEMY_COUNT: u32 = 5000;
pub const MAX_ENEMY_NAME_BYTES: usize = 20;
pub const MAX_ENEMY_BATTLER_NAME_BYTES: usize = 64;
pub const MAX_ENEMY_BATTLER_HUE: u16 = 360;
pub const MAX_ENEMY_HP: u32 = 999_999;
pub const MAX_ENEMY_SP: u32 = 9999;
pub const MAX_ENEMY_STAT: u32 = 9999;
pub const MAX_ENEMY_REWARD: u32 = 999_999;
pub const ENEMY_DEFAULT_PROFILE: &str = "rpgmaker2003-steam-1.1.2.1-enemy-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseEnemyAction {
    pub kind: u8,
    pub basic: u8,
    pub skill_id: u32,
    pub enemy_id: u32,
    pub condition_type: u8,
    pub condition_param1: u32,
    pub condition_param2: u32,
    pub switch_id: u32,
    pub switch_on: bool,
    pub switch_on_id: u32,
    pub switch_off: bool,
    pub switch_off_id: u32,
    pub rating: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseEnemy<'a> {
    pub id: u32,
    pub name: &'a [u8],
    pub battler_name: &'a [u8],
    pub battler_hue: u16,
    pub max_hp: u32,
    pub max_sp: u32,
    pub attack: u32,
    pub defense: u32,
    pub spirit: u32,
    pub agility: u32,
    pub transparent: bool,
    pub exp: u32,
    pub gold: u32,
    pub drop_id: u32,
    pub drop_prob: u8,
    pub critical_hit: bool,
    pub critical_hit_chance: u8,
    pub miss: bool,
    pub levitate: bool,
    pub state_ranks: &'a [u8],
    pub attribute_ranks: &'a [u8],
    pub actions: &'a [NewDatabaseEnemyAction],
}

pub fn database_enemy_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.enemies")
}

/// Replaces one existing enemy battler hue with an expected-value guard.
/// Only the selected field and enclosing LDB chunks are rebuilt in memory.
pub fn replace_enemy_battler_hue(
    input: &[u8],
    enemy_id: u32,
    expected_hue: u16,
    replacement_hue: u16,
) -> Result<Vec<u8>, LosslessEditError> {
    if enemy_id == 0 {
        return Err(error("enemy_id_invalid", "Enemy ID must be positive."));
    }
    if expected_hue > MAX_ENEMY_BATTLER_HUE || replacement_hue > MAX_ENEMY_BATTLER_HUE {
        return Err(error(
            "enemy_battler_hue_out_of_range",
            "Enemy battler hue must be between 0 and 360.",
        ));
    }
    let target_path = format!("Database.enemies[id={enemy_id}].Enemy.battler_hue");
    replace_i32_scalar_path(
        input,
        &target_path,
        i32::from(expected_hue),
        i32::from(replacement_hue),
        ScalarPathErrors {
            malformed_code: "enemy_battler_hue_invalid",
            mismatch_code: "enemy_battler_hue_expected_value_mismatch",
            mismatch_message: "The enemy battler hue no longer matches the expected value.",
            malformed_message: "The enemy battler hue field is malformed.",
        },
    )
}

pub fn append_database_enemy(
    input: &[u8],
    enemy: &NewDatabaseEnemy<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_enemy_fields(enemy)?;
    let record = encode_database_enemy(enemy);
    let prefix = format!("Database.enemies[id={}].Enemy.", enemy.id);
    let (rewritten, after) = append_database_record(
        input,
        "Database.enemies",
        &prefix,
        "enemy",
        enemy.id,
        &record,
    )?;
    let name_path = format!("{prefix}name");
    if unique_chunk(&after, &name_path)?.size != enemy.name.len() {
        return Err(error(
            "enemy_creation_postcondition_failed",
            "Re-auditing RPG_RT.ldb did not confirm the appended Enemy name.",
        ));
    }
    Ok(rewritten)
}

fn validate_text_bytes(
    bytes: &[u8],
    max_len: usize,
    allow_empty: bool,
    code: &'static str,
    message: &'static str,
) -> Result<(), LosslessEditError> {
    if (!allow_empty && (bytes.is_empty() || bytes.iter().all(|b| b.is_ascii_whitespace())))
        || bytes.len() > max_len
        || bytes.iter().any(|&b| b < 0x20 || b == 0x7f)
    {
        return Err(error(code, message));
    }
    Ok(())
}

fn validate_new_enemy_fields(enemy: &NewDatabaseEnemy<'_>) -> Result<(), LosslessEditError> {
    if enemy.id == 0 || enemy.id > MAX_ENEMY_COUNT {
        return Err(error(
            "enemy_id_out_of_range",
            "new_enemy_id must be within 1..=5000.",
        ));
    }
    validate_text_bytes(
        enemy.name,
        MAX_ENEMY_NAME_BYTES,
        false,
        "enemy_name_invalid",
        "Enemy name must be non-empty and 1..=20 bytes without control chars.",
    )?;
    validate_text_bytes(
        enemy.battler_name,
        MAX_ENEMY_BATTLER_NAME_BYTES,
        true,
        "enemy_battler_name_invalid",
        "Enemy battler_name must be 0..=64 bytes without control chars.",
    )?;
    if enemy.battler_name.iter().any(|&b| b == b'/' || b == b'\\')
        || enemy.battler_name.windows(2).any(|w| w == b"..")
    {
        return Err(error(
            "enemy_battler_name_invalid",
            "Enemy battler_name must not contain path separators or '..'.",
        ));
    }
    if enemy.battler_hue > MAX_ENEMY_BATTLER_HUE {
        return Err(error(
            "enemy_battler_hue_out_of_range",
            "battler_hue must be within 0..=360.",
        ));
    }
    if enemy.max_hp == 0 || enemy.max_hp > MAX_ENEMY_HP {
        return Err(error(
            "enemy_max_hp_out_of_range",
            "max_hp must be within 1..=999999.",
        ));
    }
    if enemy.max_sp > MAX_ENEMY_SP {
        return Err(error(
            "enemy_max_sp_out_of_range",
            "max_sp must be within 0..=9999.",
        ));
    }
    for (label, value) in [
        ("attack", enemy.attack),
        ("defense", enemy.defense),
        ("spirit", enemy.spirit),
        ("agility", enemy.agility),
    ] {
        if value == 0 || value > MAX_ENEMY_STAT {
            return Err(error(
                "enemy_stat_out_of_range",
                if label == "attack" {
                    "attack must be within 1..=9999."
                } else {
                    "attack, defense, spirit and agility must be within 1..=9999."
                },
            ));
        }
    }
    if enemy.exp > MAX_ENEMY_REWARD || enemy.gold > MAX_ENEMY_REWARD {
        return Err(error(
            "enemy_reward_out_of_range",
            "exp and gold must be within 0..=999999.",
        ));
    }
    if enemy.drop_id > MAX_ENEMY_COUNT {
        return Err(error(
            "enemy_drop_id_out_of_range",
            "drop_id must be within 0..=5000.",
        ));
    }
    if enemy.drop_prob > 100 {
        return Err(error(
            "enemy_drop_prob_out_of_range",
            "drop_prob must be within 0..=100.",
        ));
    }
    if enemy.critical_hit_chance == 0 || enemy.critical_hit_chance > 100 {
        return Err(error(
            "enemy_critical_chance_out_of_range",
            "critical_hit_chance must be within 1..=100.",
        ));
    }
    if enemy.state_ranks.iter().any(|&rank| rank > 4) {
        return Err(error(
            "enemy_state_rank_out_of_range",
            "state_ranks values must be within 0..=4 (A..E).",
        ));
    }
    if enemy.attribute_ranks.iter().any(|&rank| rank > 4) {
        return Err(error(
            "enemy_attribute_rank_out_of_range",
            "attribute_ranks values must be within 0..=4 (A..E).",
        ));
    }
    for action in enemy.actions {
        validate_enemy_action(action)?;
    }
    Ok(())
}

fn validate_enemy_action(action: &NewDatabaseEnemyAction) -> Result<(), LosslessEditError> {
    if action.kind > 2 {
        return Err(error(
            "enemy_action_kind_invalid",
            "EnemyAction kind must be 0 (basic), 1 (skill), or 2 (transform).",
        ));
    }
    if action.basic > 7 {
        return Err(error(
            "enemy_action_basic_invalid",
            "EnemyAction basic must be within 0..=7.",
        ));
    }
    if action.skill_id == 0 || action.skill_id > MAX_ENEMY_COUNT {
        return Err(error(
            "enemy_action_skill_id_out_of_range",
            "EnemyAction skill_id must be within 1..=5000.",
        ));
    }
    if action.enemy_id == 0 || action.enemy_id > MAX_ENEMY_COUNT {
        return Err(error(
            "enemy_action_enemy_id_out_of_range",
            "EnemyAction enemy_id must be within 1..=5000.",
        ));
    }
    if action.condition_type > 7 {
        return Err(error(
            "enemy_action_condition_type_invalid",
            "EnemyAction condition_type must be within 0..=7.",
        ));
    }
    if action.switch_id == 0
        || action.switch_id > MAX_ENEMY_COUNT
        || action.switch_on_id == 0
        || action.switch_on_id > MAX_ENEMY_COUNT
        || action.switch_off_id == 0
        || action.switch_off_id > MAX_ENEMY_COUNT
    {
        return Err(error(
            "enemy_action_switch_id_out_of_range",
            "EnemyAction switch IDs must be within 1..=5000.",
        ));
    }
    if action.rating == 0 || action.rating > 100 {
        return Err(error(
            "enemy_action_rating_out_of_range",
            "EnemyAction rating must be within 1..=100.",
        ));
    }
    Ok(())
}

fn encode_database_enemy(enemy: &NewDatabaseEnemy<'_>) -> Vec<u8> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, enemy.name);
    if !enemy.battler_name.is_empty() {
        push_chunk(&mut record, 0x02, enemy.battler_name);
    }
    if enemy.battler_hue != 0 {
        push_chunk(
            &mut record,
            0x03,
            &encode_varint(u32::from(enemy.battler_hue)),
        );
    }
    push_chunk(&mut record, 0x04, &encode_varint(enemy.max_hp));
    push_chunk(&mut record, 0x05, &encode_varint(enemy.max_sp));
    push_chunk(&mut record, 0x06, &encode_varint(enemy.attack));
    push_chunk(&mut record, 0x07, &encode_varint(enemy.defense));
    push_chunk(&mut record, 0x08, &encode_varint(enemy.spirit));
    push_chunk(&mut record, 0x09, &encode_varint(enemy.agility));
    if enemy.transparent {
        push_chunk(&mut record, 0x0a, &encode_varint(1));
    }
    if enemy.exp != 0 {
        push_chunk(&mut record, 0x0b, &encode_varint(enemy.exp));
    }
    if enemy.gold != 0 {
        push_chunk(&mut record, 0x0c, &encode_varint(enemy.gold));
    }
    if enemy.drop_id != 0 {
        push_chunk(&mut record, 0x0d, &encode_varint(enemy.drop_id));
    }
    if enemy.drop_prob != 100 {
        push_chunk(
            &mut record,
            0x0e,
            &encode_varint(u32::from(enemy.drop_prob)),
        );
    }
    if enemy.critical_hit {
        push_chunk(&mut record, 0x15, &encode_varint(1));
    }
    if enemy.critical_hit_chance != 30 {
        push_chunk(
            &mut record,
            0x16,
            &encode_varint(u32::from(enemy.critical_hit_chance)),
        );
    }
    if enemy.miss {
        push_chunk(&mut record, 0x1a, &encode_varint(1));
    }
    if enemy.levitate {
        push_chunk(&mut record, 0x1c, &encode_varint(1));
    }
    if enemy.state_ranks.is_empty() {
        push_chunk(&mut record, 0x20, &[]);
    } else {
        push_chunk(
            &mut record,
            0x1f,
            &encode_varint(enemy.state_ranks.len() as u32),
        );
        push_chunk(&mut record, 0x20, enemy.state_ranks);
    }
    if !enemy.attribute_ranks.is_empty() {
        push_chunk(
            &mut record,
            0x21,
            &encode_varint(enemy.attribute_ranks.len() as u32),
        );
        push_chunk(&mut record, 0x22, enemy.attribute_ranks);
    }
    if !enemy.actions.is_empty() {
        let mut actions_buf = encode_varint(enemy.actions.len() as u32);
        for (idx, action) in enemy.actions.iter().enumerate() {
            actions_buf.extend(encode_varint((idx + 1) as u32));
            push_chunk(
                &mut actions_buf,
                0x01,
                &encode_varint(u32::from(action.kind)),
            );
            push_chunk(
                &mut actions_buf,
                0x02,
                &encode_varint(u32::from(action.basic)),
            );
            if action.skill_id != 1 {
                push_chunk(&mut actions_buf, 0x03, &encode_varint(action.skill_id));
            }
            if action.enemy_id != 1 {
                push_chunk(&mut actions_buf, 0x04, &encode_varint(action.enemy_id));
            }
            push_chunk(
                &mut actions_buf,
                0x05,
                &encode_varint(u32::from(action.condition_type)),
            );
            if action.condition_param1 != 0 {
                push_chunk(
                    &mut actions_buf,
                    0x06,
                    &encode_varint(action.condition_param1),
                );
            }
            if action.condition_param2 != 0 {
                push_chunk(
                    &mut actions_buf,
                    0x07,
                    &encode_varint(action.condition_param2),
                );
            }
            if action.switch_id != 1 {
                push_chunk(&mut actions_buf, 0x08, &encode_varint(action.switch_id));
            }
            if action.switch_on {
                push_chunk(&mut actions_buf, 0x09, &encode_varint(1));
            }
            if action.switch_on_id != 1 {
                push_chunk(&mut actions_buf, 0x0a, &encode_varint(action.switch_on_id));
            }
            if action.switch_off {
                push_chunk(&mut actions_buf, 0x0b, &encode_varint(1));
            }
            if action.switch_off_id != 1 {
                push_chunk(&mut actions_buf, 0x0c, &encode_varint(action.switch_off_id));
            }
            if action.rating != 50 {
                push_chunk(
                    &mut actions_buf,
                    0x0d,
                    &encode_varint(u32::from(action.rating)),
                );
            }
            actions_buf.extend(encode_varint(0));
        }
        push_chunk(&mut record, 0x2a, &actions_buf);
    }
    record.extend(encode_varint(0));
    record
}
