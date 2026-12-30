pub mod animation;
pub mod attribute;
pub mod battler_animation;
pub mod class;
pub mod enemy;
pub mod item;
pub mod skill;
pub mod state;
pub mod troop;

pub use animation::{
    AnimationCellScalar, AnimationTimingScalar, replace_animation_cell_scalar,
    replace_animation_frame_sequence, replace_animation_timing_scalar,
};
pub use attribute::{
    ATTRIBUTE_DEFAULT_PROFILE, MAX_ATTRIBUTE_COUNT, MAX_ATTRIBUTE_NAME_BYTES, MAX_ATTRIBUTE_RATE,
    NewDatabaseAttribute, append_database_attribute, database_attribute_record_count,
};
pub use battler_animation::{
    BATTLER_ANIMATION_SPEEDS, replace_actor_battler_animation, replace_battler_animation_speed,
};
pub use class::{
    CLASS_BATTLE_COMMAND_SLOTS, CLASS_DEFAULT_BATTLE_COMMANDS, CLASS_DEFAULT_PROFILE,
    MAX_CLASS_COUNT, MAX_CLASS_EXP_VALUE, MAX_CLASS_NAME_BYTES, NewDatabaseClass,
    append_database_class, database_class_record_count, validate_class_parameter_curves,
};
pub use enemy::{
    ENEMY_DEFAULT_PROFILE, MAX_ENEMY_BATTLER_HUE, MAX_ENEMY_BATTLER_NAME_BYTES, MAX_ENEMY_COUNT,
    MAX_ENEMY_HP, MAX_ENEMY_NAME_BYTES, MAX_ENEMY_REWARD, MAX_ENEMY_SP, MAX_ENEMY_STAT,
    NewDatabaseEnemy, NewDatabaseEnemyAction, append_database_enemy, database_enemy_record_count,
    replace_enemy_battler_hue,
};
pub use troop::{
    MAX_TROOP_COUNT, MAX_TROOP_MEMBERS, MAX_TROOP_MESSAGE_LINE_BYTES, MAX_TROOP_NAME_BYTES,
    MAX_TROOP_PAGES, MAX_TROOP_X, MAX_TROOP_Y, NewDatabaseTroop, NewDatabaseTroopCommand,
    NewDatabaseTroopMember, NewDatabaseTroopPage, NewDatabaseTroopPageCondition,
    TROOP_DEFAULT_PROFILE, append_database_troop, database_troop_record_count,
};

pub use item::{
    DEFAULT_WEAPON_HIT, EquipmentStats, MAX_EQUIPMENT_STAT, MAX_ITEM_COUNT,
    MAX_ITEM_DESCRIPTION_BYTES, MAX_ITEM_NAME_BYTES, MAX_ITEM_PRICE, MAX_ITEM_RECOVER_HP,
    MAX_ITEM_RECOVER_HP_RATE, MAX_ITEM_RECOVER_SP, MAX_ITEM_RECOVER_SP_RATE, MAX_ITEM_USES,
    MAX_ITEM_WEAPON_ANIMATION_ID, MAX_PERCENT_RATE, MAX_RANGED_TARGET, MAX_RANGED_TRAJECTORY,
    MAX_WEAPON_SP_COST, MIN_EQUIPMENT_STAT, NewDatabaseItem, NewDatabaseItemKind, ProtectiveSlot,
    append_database_item, database_item_record_count, replace_item_weapon_animation_id,
};
pub use skill::{NewDatabaseSkill, append_database_skill, database_skill_record_count};
pub use state::{
    MAX_STATE_COUNT, MAX_STATE_MESSAGE_BYTES, MAX_STATE_NAME_BYTES, NewDatabaseState,
    STATE_DEFAULT_PROFILE, append_database_state, database_state_record_count,
};
