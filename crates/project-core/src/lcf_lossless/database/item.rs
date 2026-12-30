use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use super::animation::{ScalarPathErrors, replace_i32_scalar_path};
use crate::lcf_audit;
use crate::lcf_binary::{encode_varint, read_varint};

pub const MAX_ITEM_COUNT: u32 = 5_000;
pub const MAX_ITEM_NAME_BYTES: usize = 20;
pub const MAX_ITEM_DESCRIPTION_BYTES: usize = 50;
pub const MAX_ITEM_PRICE: u32 = 999_999;
pub const MAX_ITEM_USES: u8 = 5;
pub const MAX_ITEM_RECOVER_HP: u16 = 999;
pub const MAX_ITEM_RECOVER_HP_RATE: u8 = 100;
pub const MAX_ITEM_RECOVER_SP: u16 = 999;
pub const MAX_ITEM_RECOVER_SP_RATE: u8 = 100;
pub const MIN_EQUIPMENT_STAT: i16 = -500;
pub const MAX_EQUIPMENT_STAT: i16 = 500;
pub const MAX_WEAPON_SP_COST: u16 = 999;
pub const MAX_PERCENT_RATE: u8 = 100;
pub const DEFAULT_WEAPON_HIT: u8 = 90;
pub const MAX_RANGED_TRAJECTORY: u8 = 1;
pub const MAX_RANGED_TARGET: u8 = 3;
pub const MAX_ITEM_WEAPON_ANIMATION_ID: i32 = 32;

/// Changes the selected CBA weapon animation for an existing weapon item.
///
/// This targets the scalar `Item.weapon_animation` field (LCF chunk `0x45`),
/// not `Item.animation_id` (the enemy-facing battle animation) or the per-actor
/// `Item.animation_data` records. The selected ID is limited to the 32 weapon
/// animation slots documented by RPG Maker 2003. The field must already exist
/// and match the expected value; this function never inserts a missing field.
pub fn replace_item_weapon_animation_id(
    input: &[u8],
    item_id: u32,
    expected_weapon_animation_id: i32,
    replacement_weapon_animation_id: i32,
) -> Result<Vec<u8>, LosslessEditError> {
    if !(1..=MAX_ITEM_COUNT).contains(&item_id) {
        return Err(error(
            "item_weapon_animation_item_id_invalid",
            "Item ID must be within 1..=5000.",
        ));
    }
    if !(1..=MAX_ITEM_WEAPON_ANIMATION_ID).contains(&expected_weapon_animation_id)
        || !(1..=MAX_ITEM_WEAPON_ANIMATION_ID).contains(&replacement_weapon_animation_id)
    {
        return Err(error(
            "item_weapon_animation_id_invalid",
            "A selected weapon animation ID must be within 1..=32.",
        ));
    }

    let report = lcf_audit::audit_bytes(input);
    if report.status != "ok" || report.format.as_deref() != Some("ldb") {
        return Err(error(
            "lcf_structure_unverified",
            "The input is not a structurally valid LDB supported by the current schema.",
        ));
    }
    let type_path = format!("Database.items[id={item_id}].Item.type");
    let type_chunk = unique_chunk(&report, &type_path)?;
    let type_end = type_chunk
        .payload_offset
        .checked_add(type_chunk.size)
        .filter(|end| *end <= input.len())
        .ok_or_else(|| {
            error(
                "item_weapon_animation_type_malformed",
                "Item type field is truncated.",
            )
        })?;
    let mut type_cursor = type_chunk.payload_offset;
    let item_type = read_varint(input, &mut type_cursor, type_end).map_err(|_| {
        error(
            "item_weapon_animation_type_malformed",
            "Item type field is malformed.",
        )
    })? as i32;
    if type_cursor != type_end || item_type != 1 {
        return Err(error(
            "item_weapon_animation_target_not_weapon",
            "Item.weapon_animation can only be changed for an existing Weapon (type 1).",
        ));
    }

    let field_path = format!("Database.items[id={item_id}].Item.weapon_animation");
    replace_i32_scalar_path(
        input,
        &field_path,
        expected_weapon_animation_id,
        replacement_weapon_animation_id,
        ScalarPathErrors {
            malformed_code: "item_weapon_animation_malformed",
            mismatch_code: "item_weapon_animation_expected_value_mismatch",
            mismatch_message: "The weapon item animation no longer matches the expected value.",
            malformed_message: "The weapon item animation field is malformed.",
        },
    )
}

/// Shared attribute modifiers (`-500..=500`) across all 5 RM2K3 equipment types.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EquipmentStats {
    pub atk: i16,
    pub def: i16,
    pub spi: i16,
    pub agi: i16,
}

/// Protective equipment slot (`type = 2..=5`) sharing the same LDB chunk structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectiveSlot {
    Shield,
    Armor,
    Helmet,
    Accessory,
}

impl ProtectiveSlot {
    pub const fn type_code(self) -> u32 {
        match self {
            Self::Shield => 2,
            Self::Armor => 3,
            Self::Helmet => 4,
            Self::Accessory => 5,
        }
    }
}

/// Type-specific payload for creating a new RPG Maker 2003 `Item` record (`R10.08-A/B1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewDatabaseItemKind<'a> {
    Common,
    Medicine {
        uses: u8,
        entire_party: bool,
        recover_hp_rate: u8,
        recover_hp: u16,
        recover_sp_rate: u8,
        recover_sp: u16,
        occasion_field_only: bool,
        ko_only: bool,
        cured_state_ids: &'a [u32],
        usable_actor_ids: Option<&'a [u32]>,
        usable_class_ids: Option<&'a [u32]>,
    },
    Weapon {
        stats: EquipmentStats,
        two_handed: bool,
        sp_cost: u16,
        hit: u8,
        critical_hit: u8,
        animation_id: u32,
        preemptive: bool,
        dual_attack: bool,
        attack_all: bool,
        ignore_evasion: bool,
        cursed: bool,
        use_skill: bool,
        skill_id: u32,
        state_chance: u8,
        state_ids: &'a [u32],
        attribute_ids: &'a [u32],
        usable_actor_ids: &'a [u32],
        usable_class_ids: &'a [u32],
        weapon_animation: Option<u32>,
        ranged_trajectory: u8,
        ranged_target: u8,
    },
    ProtectiveEquipment {
        slot: ProtectiveSlot,
        stats: EquipmentStats,
        prevent_critical: bool,
        raise_evasion: bool,
        half_sp_cost: bool,
        no_terrain_damage: bool,
        cursed: bool,
        use_skill: bool,
        skill_id: u32,
        state_chance: u8,
        reverse_state_effect: bool,
        state_ids: &'a [u32],
        attribute_ids: &'a [u32],
        usable_actor_ids: &'a [u32],
        usable_class_ids: &'a [u32],
    },
    Book {
        uses: u8,
        skill_id: u32,
        usable_actor_ids: &'a [u32],
        usable_class_ids: &'a [u32],
    },
    Material {
        uses: u8,
        max_hp_points: i16,
        max_sp_points: i16,
        atk_points2: i16,
        def_points2: i16,
        spi_points2: i16,
        agi_points2: i16,
        usable_actor_ids: &'a [u32],
        usable_class_ids: &'a [u32],
    },
    Special {
        uses: u8,
        using_message: u8,
        skill_id: u32,
        usable_actor_ids: &'a [u32],
        usable_class_ids: &'a [u32],
    },
    Switch {
        uses: u8,
        switch_id: u32,
        occasion_field: bool,
        occasion_battle: bool,
    },
}

/// A new database item built from explicit typed fields in RPG Maker 2003.
///
/// The builder preserves all existing item records byte-for-byte and writes
/// only the new item record to `Database.items`. It is buffer-only; it does
/// not modify an LDB on disk or authorize a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseItem<'a> {
    pub id: u32,
    pub name: &'a [u8],
    pub description: &'a [u8],
    pub price: u32,
    pub kind: NewDatabaseItemKind<'a>,
}

/// Returns the number of existing records in `Database.items`.
pub fn database_item_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.items")
}

/// Appends a fresh database item (`Common` or `Medicine`) using explicit typed fields.
///
/// The operation requires the next sequential item ID and preserves all
/// existing item records byte-for-byte. The output is an in-memory LDB buffer;
/// it is not connected to ChangeSet or any filesystem writer.
pub fn append_database_item(
    input: &[u8],
    item: &NewDatabaseItem<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_item_fields(item)?;
    let item_record = encode_database_item(item);
    let new_item_prefix = format!("Database.items[id={}].Item.", item.id);
    let (rewritten, after) = append_database_record(
        input,
        "Database.items",
        &new_item_prefix,
        "item",
        item.id,
        &item_record,
    )?;
    let name_path = format!("{new_item_prefix}name");
    let name_chunk = unique_chunk(&after, &name_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The item name range overflowed."))?;
    if rewritten.get(name_chunk.payload_offset..name_end) != Some(item.name) {
        return Err(error(
            "rewrite_readback_failed",
            "The new item name did not match the requested encoded bytes.",
        ));
    }
    Ok(rewritten)
}

fn validate_item_text_bytes(
    bytes: &[u8],
    maximum_bytes: usize,
    allow_empty: bool,
    code: &'static str,
) -> Result<(), LosslessEditError> {
    let is_blank = bytes.iter().all(|b| b.is_ascii_whitespace());
    if (!allow_empty && (bytes.is_empty() || is_blank))
        || bytes.iter().any(|b| *b < 0x20 || *b == 0x7f)
        || bytes.len() > maximum_bytes
    {
        return Err(error(
            code,
            "Item text fields must contain printable single-byte text within RPG Maker 2003 limits.",
        ));
    }
    Ok(())
}

fn validate_id_list(ids: &[u32], code: &'static str) -> Result<(), LosslessEditError> {
    if ids.iter().any(|id| *id == 0 || *id > MAX_ITEM_COUNT) {
        return Err(error(code, "Item reference IDs must be within 1..=5000."));
    }
    Ok(())
}

fn validate_new_item_fields(item: &NewDatabaseItem<'_>) -> Result<(), LosslessEditError> {
    if item.id == 0 || item.id > MAX_ITEM_COUNT {
        return Err(error(
            "item_id_invalid",
            "An RPG Maker item ID must be within 1..=5000.",
        ));
    }
    validate_item_text_bytes(item.name, MAX_ITEM_NAME_BYTES, false, "item_name_invalid")?;
    validate_item_text_bytes(
        item.description,
        MAX_ITEM_DESCRIPTION_BYTES,
        true,
        "item_description_invalid",
    )?;
    if item.price > MAX_ITEM_PRICE {
        return Err(error(
            "item_price_out_of_range",
            "An item price must be within 0..=999999.",
        ));
    }
    match &item.kind {
        NewDatabaseItemKind::Common => {}
        NewDatabaseItemKind::Medicine {
            uses,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            if *uses > MAX_ITEM_USES {
                return Err(error(
                    "item_uses_out_of_range",
                    "Medicine uses must be within 0..=5 (0 = unlimited).",
                ));
            }
            if *recover_hp_rate > MAX_ITEM_RECOVER_HP_RATE {
                return Err(error(
                    "item_recover_hp_rate_out_of_range",
                    "Medicine recover_hp_rate must be within 0..=100.",
                ));
            }
            if *recover_hp > MAX_ITEM_RECOVER_HP {
                return Err(error(
                    "item_recover_hp_out_of_range",
                    "Medicine recover_hp must be within 0..=999.",
                ));
            }
            if *recover_sp_rate > MAX_ITEM_RECOVER_SP_RATE {
                return Err(error(
                    "item_recover_sp_rate_out_of_range",
                    "Medicine recover_sp_rate must be within 0..=100.",
                ));
            }
            if *recover_sp > MAX_ITEM_RECOVER_SP {
                return Err(error(
                    "item_recover_sp_out_of_range",
                    "Medicine recover_sp must be within 0..=999.",
                ));
            }
            let has_effect = *recover_hp > 0
                || *recover_hp_rate > 0
                || *recover_sp > 0
                || *recover_sp_rate > 0
                || !cured_state_ids.is_empty();
            if !has_effect {
                return Err(error(
                    "medicine_effect_missing",
                    "A Medicine item must have at least one active effect (HP, SP, or cured state).",
                ));
            }
            validate_id_list(cured_state_ids, "item_state_id_invalid")?;
            if let Some(actors) = usable_actor_ids {
                validate_id_list(actors, "item_actor_id_invalid")?;
            }
            if let Some(classes) = usable_class_ids {
                validate_id_list(classes, "item_class_id_invalid")?;
            }
        }
        NewDatabaseItemKind::Weapon {
            stats,
            sp_cost,
            hit,
            critical_hit,
            animation_id,
            use_skill,
            skill_id,
            state_chance,
            state_ids,
            attribute_ids,
            usable_actor_ids,
            usable_class_ids,
            ranged_trajectory,
            ranged_target,
            ..
        } => {
            validate_equipment_common(
                stats,
                *state_chance,
                *use_skill,
                *skill_id,
                state_ids,
                attribute_ids,
                usable_actor_ids,
                usable_class_ids,
                true,
            )?;
            if *sp_cost > MAX_WEAPON_SP_COST {
                return Err(error(
                    "weapon_sp_cost_out_of_range",
                    "Weapon sp_cost must be within 0..=999.",
                ));
            }
            if *hit > MAX_PERCENT_RATE {
                return Err(error(
                    "weapon_hit_out_of_range",
                    "Weapon hit must be within 0..=100.",
                ));
            }
            if *critical_hit > MAX_PERCENT_RATE {
                return Err(error(
                    "weapon_critical_hit_out_of_range",
                    "Weapon critical_hit must be within 0..=100.",
                ));
            }
            if *animation_id == 0 {
                return Err(error(
                    "weapon_animation_id_invalid",
                    "Weapon animation_id must be greater than zero.",
                ));
            }
            if *ranged_trajectory > MAX_RANGED_TRAJECTORY {
                return Err(error(
                    "weapon_ranged_trajectory_invalid",
                    "Weapon ranged_trajectory must be 0 or 1.",
                ));
            }
            if *ranged_target > MAX_RANGED_TARGET {
                return Err(error(
                    "weapon_ranged_target_invalid",
                    "Weapon ranged_target must be within 0..=3.",
                ));
            }
        }
        NewDatabaseItemKind::ProtectiveEquipment {
            stats,
            use_skill,
            skill_id,
            state_chance,
            state_ids,
            attribute_ids,
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            validate_equipment_common(
                stats,
                *state_chance,
                *use_skill,
                *skill_id,
                state_ids,
                attribute_ids,
                usable_actor_ids,
                usable_class_ids,
                false,
            )?;
        }
        NewDatabaseItemKind::Book {
            uses,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => {
            if *uses > 5 {
                return Err(error(
                    "book_uses_out_of_range",
                    "Book uses must be within 0..=5.",
                ));
            }
            if *skill_id == 0 || *skill_id > 5000 {
                return Err(error(
                    "book_skill_id_out_of_range",
                    "Book skill_id must be within 1..=5000.",
                ));
            }
            validate_id_list(usable_actor_ids, "item_actor_id_invalid")?;
            validate_id_list(usable_class_ids, "item_class_id_invalid")?;
        }
        NewDatabaseItemKind::Switch {
            uses,
            switch_id,
            occasion_field,
            occasion_battle,
        } => {
            if *uses > 5 {
                return Err(error(
                    "switch_uses_out_of_range",
                    "Switch uses must be within 0..=5.",
                ));
            }
            if *switch_id == 0 || *switch_id > 5000 {
                return Err(error(
                    "switch_id_out_of_range",
                    "Switch switch_id must be within 1..=5000.",
                ));
            }
            if !*occasion_field && !*occasion_battle {
                return Err(error(
                    "switch_occasion_missing",
                    "Switch item requires at least one of occasion_field or occasion_battle.",
                ));
            }
        }
        NewDatabaseItemKind::Special {
            uses,
            using_message,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => {
            if *uses > 5 {
                return Err(error(
                    "special_uses_out_of_range",
                    "Special uses must be within 0..=5.",
                ));
            }
            if *using_message > 1 {
                return Err(error(
                    "special_using_message_out_of_range",
                    "Special using_message must be 0 or 1.",
                ));
            }
            if *skill_id == 0 || *skill_id > 5000 {
                return Err(error(
                    "special_skill_id_out_of_range",
                    "Special skill_id must be within 1..=5000.",
                ));
            }
            validate_id_list(usable_actor_ids, "item_actor_id_invalid")?;
            validate_id_list(usable_class_ids, "item_class_id_invalid")?;
        }
        NewDatabaseItemKind::Material {
            uses,
            max_hp_points,
            max_sp_points,
            atk_points2,
            def_points2,
            spi_points2,
            agi_points2,
            usable_actor_ids,
            usable_class_ids,
        } => {
            if *uses > 5 {
                return Err(error(
                    "material_uses_out_of_range",
                    "Material uses must be within 0..=5.",
                ));
            }
            if !(-500..=500).contains(max_hp_points) {
                return Err(error(
                    "material_max_hp_out_of_range",
                    "Material max_hp_points must be within -500..=500.",
                ));
            }
            if !(-500..=500).contains(max_sp_points) {
                return Err(error(
                    "material_max_sp_out_of_range",
                    "Material max_sp_points must be within -500..=500.",
                ));
            }
            for (code, val) in [
                ("material_atk_out_of_range", *atk_points2),
                ("material_def_out_of_range", *def_points2),
                ("material_spi_out_of_range", *spi_points2),
                ("material_agi_out_of_range", *agi_points2),
            ] {
                if !(-50..=50).contains(&val) {
                    return Err(error(
                        code,
                        "Material stat modifier must be within -50..=50.",
                    ));
                }
            }
            if *max_hp_points == 0
                && *max_sp_points == 0
                && *atk_points2 == 0
                && *def_points2 == 0
                && *spi_points2 == 0
                && *agi_points2 == 0
            {
                return Err(error(
                    "material_effect_missing",
                    "A Material item must modify at least one stat.",
                ));
            }
            validate_id_list(usable_actor_ids, "item_actor_id_invalid")?;
            validate_id_list(usable_class_ids, "item_class_id_invalid")?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_equipment_common(
    stats: &EquipmentStats,
    state_chance: u8,
    use_skill: bool,
    skill_id: u32,
    state_ids: &[u32],
    attribute_ids: &[u32],
    usable_actor_ids: &[u32],
    usable_class_ids: &[u32],
    is_weapon: bool,
) -> Result<(), LosslessEditError> {
    let stat_codes = if is_weapon {
        [
            (stats.atk, "weapon_atk_out_of_range"),
            (stats.def, "weapon_def_out_of_range"),
            (stats.spi, "weapon_spi_out_of_range"),
            (stats.agi, "weapon_agi_out_of_range"),
        ]
    } else {
        [
            (stats.atk, "equipment_atk_out_of_range"),
            (stats.def, "equipment_def_out_of_range"),
            (stats.spi, "equipment_spi_out_of_range"),
            (stats.agi, "equipment_agi_out_of_range"),
        ]
    };
    for (val, code) in stat_codes {
        if !(MIN_EQUIPMENT_STAT..=MAX_EQUIPMENT_STAT).contains(&val) {
            return Err(error(
                code,
                "Equipment stat modifiers must be within -500..=500.",
            ));
        }
    }
    if state_chance > MAX_PERCENT_RATE {
        return Err(error(
            if is_weapon {
                "weapon_state_chance_out_of_range"
            } else {
                "equipment_state_chance_out_of_range"
            },
            "Equipment state_chance must be within 0..=100.",
        ));
    }
    if use_skill && skill_id == 0 {
        return Err(error(
            if is_weapon {
                "weapon_skill_id_invalid"
            } else {
                "equipment_skill_id_invalid"
            },
            "Equipment skill_id must be greater than zero when use_skill is enabled.",
        ));
    }
    validate_id_list(state_ids, "item_state_id_invalid")?;
    validate_id_list(attribute_ids, "item_attribute_id_invalid")?;
    validate_id_list(usable_actor_ids, "item_actor_id_invalid")?;
    validate_id_list(usable_class_ids, "item_class_id_invalid")?;
    Ok(())
}

pub(super) fn push_bool_bitset(
    record: &mut Vec<u8>,
    size_chunk_id: u32,
    data_chunk_id: u32,
    ids: Option<&[u32]>,
) {
    let Some(ids) = ids.filter(|slice| !slice.is_empty()) else {
        push_chunk(record, data_chunk_id, &[]);
        return;
    };
    let max_id = ids.iter().copied().max().unwrap_or(0) as usize;
    let mut bytes = vec![0u8; max_id];
    for &id in ids {
        if let Some(slot) = id
            .checked_sub(1)
            .and_then(|idx| bytes.get_mut(idx as usize))
        {
            *slot = 1;
        }
    }
    push_chunk(record, size_chunk_id, &encode_varint(max_id as u32));
    push_chunk(record, data_chunk_id, &bytes);
}

fn push_equipment_stats_chunks(record: &mut Vec<u8>, stats: &EquipmentStats) {
    for (chunk_id, val) in [
        (0x0b, stats.atk),
        (0x0c, stats.def),
        (0x0d, stats.spi),
        (0x0e, stats.agi),
    ] {
        if val != 0 {
            push_chunk(record, chunk_id, &encode_varint(i32::from(val) as u32));
        }
    }
}

fn encode_database_item(item: &NewDatabaseItem<'_>) -> Vec<u8> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, item.name);
    if !item.description.is_empty() {
        push_chunk(&mut record, 0x02, item.description);
    }
    let item_type = match item.kind {
        NewDatabaseItemKind::Common => 0u32,
        NewDatabaseItemKind::Medicine { .. } => 6u32,
        NewDatabaseItemKind::Weapon { .. } => 1u32,
        NewDatabaseItemKind::ProtectiveEquipment { slot, .. } => slot.type_code(),
        NewDatabaseItemKind::Book { .. } => 7,
        NewDatabaseItemKind::Material { .. } => 8,
        NewDatabaseItemKind::Special { .. } => 9,
        NewDatabaseItemKind::Switch { .. } => 10,
    };
    push_chunk(&mut record, 0x03, &encode_varint(item_type));
    if item.price > 0 {
        push_chunk(&mut record, 0x05, &encode_varint(item.price));
    }
    match &item.kind {
        NewDatabaseItemKind::Common => {
            push_chunk(&mut record, 0x0f, &[0x00]); // two_handed
            push_chunk(&mut record, 0x1f, &[0x00]); // entire_party
            push_chunk(&mut record, 0x33, &[0x00]); // using_message
            push_bool_bitset(&mut record, 0x3d, 0x3e, None); // actor_set
            push_bool_bitset(&mut record, 0x3f, 0x40, None); // state_set
            push_bool_bitset(&mut record, 0x41, 0x42, None); // attribute_set
            push_chunk(&mut record, 0x46, &[0x01, 0x01, 0x00]); // animation_data
            push_bool_bitset(&mut record, 0x48, 0x49, None); // class_set
        }
        NewDatabaseItemKind::Medicine {
            uses,
            entire_party,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            occasion_field_only,
            ko_only,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
        } => {
            if *uses != 1 {
                push_chunk(&mut record, 0x06, &encode_varint(u32::from(*uses)));
            }
            push_chunk(&mut record, 0x0f, &[0x00]); // two_handed
            push_chunk(&mut record, 0x1f, &[u8::from(*entire_party)]);
            if *recover_hp_rate > 0 {
                push_chunk(
                    &mut record,
                    0x20,
                    &encode_varint(u32::from(*recover_hp_rate)),
                );
            }
            if *recover_hp > 0 {
                push_chunk(&mut record, 0x21, &encode_varint(u32::from(*recover_hp)));
            }
            if *recover_sp_rate > 0 {
                push_chunk(
                    &mut record,
                    0x22,
                    &encode_varint(u32::from(*recover_sp_rate)),
                );
            }
            if *recover_sp > 0 {
                push_chunk(&mut record, 0x23, &encode_varint(u32::from(*recover_sp)));
            }
            if *occasion_field_only {
                push_chunk(&mut record, 0x25, &[0x01]);
            }
            if *ko_only {
                push_chunk(&mut record, 0x26, &[0x01]);
            }
            push_chunk(&mut record, 0x33, &[0x00]); // using_message
            push_bool_bitset(&mut record, 0x3d, 0x3e, *usable_actor_ids);
            push_bool_bitset(&mut record, 0x3f, 0x40, Some(cured_state_ids));
            push_bool_bitset(&mut record, 0x41, 0x42, None); // attribute_set
            push_chunk(&mut record, 0x46, &[0x01, 0x01, 0x00]); // animation_data
            push_bool_bitset(&mut record, 0x48, 0x49, *usable_class_ids);
        }
        NewDatabaseItemKind::Weapon {
            stats,
            two_handed,
            sp_cost,
            hit,
            critical_hit,
            animation_id,
            preemptive,
            dual_attack,
            attack_all,
            ignore_evasion,
            cursed,
            use_skill,
            skill_id,
            state_chance,
            state_ids,
            attribute_ids,
            usable_actor_ids,
            usable_class_ids,
            weapon_animation,
            ranged_trajectory,
            ranged_target,
        } => {
            push_equipment_stats_chunks(&mut record, stats);
            push_chunk(&mut record, 0x0f, &[u8::from(*two_handed)]);
            if *sp_cost > 0 {
                push_chunk(&mut record, 0x10, &encode_varint(u32::from(*sp_cost)));
            }
            if *hit != DEFAULT_WEAPON_HIT {
                push_chunk(&mut record, 0x11, &encode_varint(u32::from(*hit)));
            }
            if *critical_hit > 0 {
                push_chunk(&mut record, 0x12, &encode_varint(u32::from(*critical_hit)));
            }
            if *animation_id != 1 {
                push_chunk(&mut record, 0x14, &encode_varint(*animation_id));
            }
            if *preemptive {
                push_chunk(&mut record, 0x15, &[0x01]);
            }
            if *dual_attack {
                push_chunk(&mut record, 0x16, &[0x01]);
            }
            if *attack_all {
                push_chunk(&mut record, 0x17, &[0x01]);
            }
            if *ignore_evasion {
                push_chunk(&mut record, 0x18, &[0x01]);
            }
            if *cursed {
                push_chunk(&mut record, 0x1d, &[0x01]);
            }
            push_chunk(&mut record, 0x1f, &[0x00]); // entire_party
            push_chunk(&mut record, 0x33, &[0x00]); // using_message
            if *use_skill {
                push_chunk(&mut record, 0x35, &encode_varint(*skill_id));
            }
            push_bool_bitset(&mut record, 0x3d, 0x3e, Some(usable_actor_ids));
            push_bool_bitset(&mut record, 0x3f, 0x40, Some(state_ids));
            push_bool_bitset(&mut record, 0x41, 0x42, Some(attribute_ids));
            if *state_chance > 0 {
                push_chunk(&mut record, 0x43, &encode_varint(u32::from(*state_chance)));
            }
            if let Some(wanim) = weapon_animation {
                push_chunk(&mut record, 0x45, &encode_varint(*wanim));
            }
            push_chunk(&mut record, 0x46, &[0x01, 0x01, 0x00]); // animation_data
            if *use_skill {
                push_chunk(&mut record, 0x47, &[0x01]);
            }
            push_bool_bitset(&mut record, 0x48, 0x49, Some(usable_class_ids));
            if *ranged_trajectory > 0 {
                push_chunk(
                    &mut record,
                    0x4b,
                    &encode_varint(u32::from(*ranged_trajectory)),
                );
            }
            if *ranged_target > 0 {
                push_chunk(&mut record, 0x4c, &encode_varint(u32::from(*ranged_target)));
            }
        }
        NewDatabaseItemKind::ProtectiveEquipment {
            stats,
            prevent_critical,
            raise_evasion,
            half_sp_cost,
            no_terrain_damage,
            cursed,
            use_skill,
            skill_id,
            state_chance,
            reverse_state_effect,
            state_ids,
            attribute_ids,
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            push_equipment_stats_chunks(&mut record, stats);
            if *prevent_critical {
                push_chunk(&mut record, 0x19, &[0x01]);
            }
            if *raise_evasion {
                push_chunk(&mut record, 0x1a, &[0x01]);
            }
            if *half_sp_cost {
                push_chunk(&mut record, 0x1b, &[0x01]);
            }
            if *no_terrain_damage {
                push_chunk(&mut record, 0x1c, &[0x01]);
            }
            if *cursed {
                push_chunk(&mut record, 0x1d, &[0x01]);
            }
            push_chunk(&mut record, 0x1f, &[0x00]); // entire_party
            push_chunk(&mut record, 0x33, &[0x00]); // using_message
            if *use_skill {
                push_chunk(&mut record, 0x35, &encode_varint(*skill_id));
            }
            push_bool_bitset(&mut record, 0x3d, 0x3e, Some(usable_actor_ids));
            push_bool_bitset(&mut record, 0x3f, 0x40, Some(state_ids));
            push_bool_bitset(&mut record, 0x41, 0x42, Some(attribute_ids));
            if *state_chance > 0 {
                push_chunk(&mut record, 0x43, &encode_varint(u32::from(*state_chance)));
            }
            if *reverse_state_effect {
                push_chunk(&mut record, 0x44, &[0x01]);
            }
            push_chunk(&mut record, 0x46, &[0x01, 0x01, 0x00]); // animation_data
            if *use_skill {
                push_chunk(&mut record, 0x47, &[0x01]);
            }
            push_bool_bitset(&mut record, 0x48, 0x49, Some(usable_class_ids));
        }
        NewDatabaseItemKind::Book {
            uses,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => {
            push_chunk(&mut record, 0x03, &[7]);
            if *uses != 1 {
                push_chunk(&mut record, 0x06, &encode_varint(u32::from(*uses)));
            }
            push_chunk(&mut record, 0x0f, &[0x00]);
            push_chunk(&mut record, 0x1f, &[0x00]);
            push_chunk(&mut record, 0x33, &[0x00]);
            push_chunk(&mut record, 0x35, &encode_varint(*skill_id));
            push_bool_bitset(&mut record, 0x3d, 0x3e, Some(usable_actor_ids));
            record.extend_from_slice(&[0x3f, 0x01, 0x00, 0x40, 0x00]);
            record.extend_from_slice(&[0x41, 0x01, 0x00, 0x42, 0x00]);
            record.extend_from_slice(&[0x46, 0x03, 0x01, 0x01, 0x00]);
            push_bool_bitset(&mut record, 0x48, 0x49, Some(usable_class_ids));
        }
        NewDatabaseItemKind::Material {
            uses,
            max_hp_points,
            max_sp_points,
            atk_points2,
            def_points2,
            spi_points2,
            agi_points2,
            usable_actor_ids,
            usable_class_ids,
        } => {
            push_chunk(&mut record, 0x03, &[8]);
            if *uses != 1 {
                push_chunk(&mut record, 0x06, &encode_varint(u32::from(*uses)));
            }
            push_chunk(&mut record, 0x0f, &[0x00]);
            push_chunk(&mut record, 0x1f, &[0x00]);
            for (chunk_id, val) in [
                (0x29, *max_hp_points),
                (0x2a, *max_sp_points),
                (0x2b, *atk_points2),
                (0x2c, *def_points2),
                (0x2d, *spi_points2),
                (0x2e, *agi_points2),
            ] {
                if val != 0 {
                    push_chunk(&mut record, chunk_id, &encode_varint(i32::from(val) as u32));
                }
            }
            push_chunk(&mut record, 0x33, &[0x00]);
            push_bool_bitset(&mut record, 0x3d, 0x3e, Some(usable_actor_ids));
            record.extend_from_slice(&[0x3f, 0x01, 0x00, 0x40, 0x00]);
            record.extend_from_slice(&[0x41, 0x01, 0x00, 0x42, 0x00]);
            record.extend_from_slice(&[0x46, 0x03, 0x01, 0x01, 0x00]);
            push_bool_bitset(&mut record, 0x48, 0x49, Some(usable_class_ids));
        }
        NewDatabaseItemKind::Special {
            uses,
            using_message,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => {
            push_chunk(&mut record, 0x03, &[9]);
            if *uses != 1 {
                push_chunk(&mut record, 0x06, &encode_varint(u32::from(*uses)));
            }
            if *using_message != 0 {
                push_chunk(&mut record, 0x33, &encode_varint(u32::from(*using_message)));
            }
            push_chunk(&mut record, 0x35, &encode_varint(*skill_id));
            push_bool_bitset(&mut record, 0x3d, 0x3e, Some(usable_actor_ids));
            record.extend_from_slice(&[0x46, 0x03, 0x01, 0x01, 0x00]);
            push_bool_bitset(&mut record, 0x48, 0x49, Some(usable_class_ids));
        }
        NewDatabaseItemKind::Switch {
            uses,
            switch_id,
            occasion_field,
            occasion_battle,
        } => {
            push_chunk(&mut record, 0x03, &[10]);
            if *uses != 1 {
                push_chunk(&mut record, 0x06, &encode_varint(u32::from(*uses)));
            }
            push_chunk(&mut record, 0x37, &encode_varint(*switch_id));
            if !*occasion_field {
                push_chunk(&mut record, 0x39, &[0x00]);
            }
            if *occasion_battle {
                push_chunk(&mut record, 0x3a, &[0x01]);
            }
            record.extend_from_slice(&[0x46, 0x03, 0x01, 0x01, 0x00]);
        }
    }
    record.push(0x00);
    record
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcf_audit;

    fn chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut result = encode_varint(id);
        result.extend(encode_varint(payload.len() as u32));
        result.extend_from_slice(payload);
        result
    }

    fn minimal_ldb_with_one_item() -> Vec<u8> {
        let mut item1 = Vec::new();
        item1.extend(chunk(0x01, b"Potion"));
        item1.extend(chunk(0x03, &[0x06]));
        item1.extend(chunk(0x05, &[0x28]));
        item1.extend(chunk(0x21, &[0x32]));
        item1.push(0x00);

        let mut items_array = encode_varint(1);
        items_array.extend(encode_varint(1));
        items_array.extend_from_slice(&item1);

        let mut ldb = encode_varint("LcfDataBase".len() as u32);
        ldb.extend_from_slice(b"LcfDataBase");
        ldb.extend(chunk(0x0d, &items_array));
        ldb.push(0x00);
        ldb
    }

    fn weapon_item_fixture(weapon_animation: Option<u32>) -> Vec<u8> {
        append_database_item(
            &minimal_ldb_with_one_item(),
            &NewDatabaseItem {
                id: 2,
                name: b"Test Weapon",
                description: b"",
                price: 1,
                kind: NewDatabaseItemKind::Weapon {
                    stats: EquipmentStats::default(),
                    two_handed: false,
                    sp_cost: 0,
                    hit: DEFAULT_WEAPON_HIT,
                    critical_hit: 0,
                    animation_id: 1,
                    preemptive: false,
                    dual_attack: false,
                    attack_all: false,
                    ignore_evasion: false,
                    cursed: false,
                    use_skill: false,
                    skill_id: 1,
                    state_chance: 0,
                    state_ids: &[],
                    attribute_ids: &[],
                    usable_actor_ids: &[],
                    usable_class_ids: &[],
                    weapon_animation,
                    ranged_trajectory: 0,
                    ranged_target: 0,
                },
            },
        )
        .unwrap()
    }

    #[test]
    fn weapon_animation_replacement_is_type_bound_lossless_and_compare_and_swap() {
        let original = weapon_item_fixture(Some(13));
        let replaced = replace_item_weapon_animation_id(&original, 2, 13, 14).unwrap();
        let report = lcf_audit::audit_bytes(&replaced);
        assert_eq!(report.status, "ok");
        let selected = report
            .chunks
            .iter()
            .find(|chunk| chunk.logical_path == "Database.items[id=2].Item.weapon_animation")
            .unwrap();
        let mut cursor = selected.payload_offset;
        assert_eq!(
            read_varint(
                &replaced,
                &mut cursor,
                selected.payload_offset + selected.size
            )
            .unwrap(),
            14
        );
        assert_eq!(
            replace_item_weapon_animation_id(&replaced, 2, 14, 13).unwrap(),
            original
        );
        assert_eq!(
            replace_item_weapon_animation_id(&original, 2, 12, 14)
                .unwrap_err()
                .code,
            "item_weapon_animation_expected_value_mismatch"
        );
        assert_eq!(
            replace_item_weapon_animation_id(&original, 1, 1, 2)
                .unwrap_err()
                .code,
            "item_weapon_animation_target_not_weapon"
        );
        assert_eq!(
            replace_item_weapon_animation_id(&original, 2, 13, 33)
                .unwrap_err()
                .code,
            "item_weapon_animation_id_invalid"
        );
        assert_eq!(
            replace_item_weapon_animation_id(&weapon_item_fixture(None), 2, 13, 14)
                .unwrap_err()
                .code,
            "target_record_not_found"
        );
    }

    #[test]
    fn append_common_and_medicine_items_preserves_existing_records_and_audits_cleanly() {
        let base = minimal_ldb_with_one_item();
        assert_eq!(database_item_record_count(&base).unwrap(), 1);

        let with_common = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Rusty Gate Key",
                description: b"Opens the old gate",
                price: 0,
                kind: NewDatabaseItemKind::Common,
            },
        )
        .unwrap();
        assert_eq!(database_item_record_count(&with_common).unwrap(), 2);
        assert_eq!(lcf_audit::audit_bytes(&with_common).status, "ok");

        let with_medicine = append_database_item(
            &with_common,
            &NewDatabaseItem {
                id: 3,
                name: b"Sunleaf Tonic",
                description: b"Restores 80 HP and cures Poison",
                price: 120,
                kind: NewDatabaseItemKind::Medicine {
                    uses: 1,
                    entire_party: false,
                    recover_hp_rate: 0,
                    recover_hp: 80,
                    recover_sp_rate: 0,
                    recover_sp: 0,
                    occasion_field_only: true,
                    ko_only: false,
                    cured_state_ids: &[2],
                    usable_actor_ids: None,
                    usable_class_ids: None,
                },
            },
        )
        .unwrap();
        assert_eq!(database_item_record_count(&with_medicine).unwrap(), 3);
        let audit = lcf_audit::audit_bytes(&with_medicine);
        assert_eq!(audit.status, "ok");
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.items[id=3].Item.state_set" && c.size == 2)
        );
    }

    #[test]
    fn append_item_rejects_invalid_limits_and_missing_medicine_effect() {
        let base = minimal_ldb_with_one_item();
        let wrong_id = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 3,
                name: b"Key",
                description: b"",
                price: 0,
                kind: NewDatabaseItemKind::Common,
            },
        )
        .unwrap_err();
        assert_eq!(wrong_id.code, "item_id_not_next");

        let high_price = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Gold",
                description: b"",
                price: 1_000_000,
                kind: NewDatabaseItemKind::Common,
            },
        )
        .unwrap_err();
        assert_eq!(high_price.code, "item_price_out_of_range");

        let empty_med = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Placebo",
                description: b"",
                price: 10,
                kind: NewDatabaseItemKind::Medicine {
                    uses: 1,
                    entire_party: false,
                    recover_hp_rate: 0,
                    recover_hp: 0,
                    recover_sp_rate: 0,
                    recover_sp: 0,
                    occasion_field_only: false,
                    ko_only: false,
                    cured_state_ids: &[],
                    usable_actor_ids: None,
                    usable_class_ids: None,
                },
            },
        )
        .unwrap_err();
        assert_eq!(empty_med.code, "medicine_effect_missing");
    }

    #[test]
    fn append_weapon_supports_negative_stats_two_handed_and_bitsets() {
        let base = minimal_ldb_with_one_item();
        let with_weapon = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Cursed Greatsword",
                description: b"Heavy 2H blade (-5 DEF)",
                price: 750,
                kind: NewDatabaseItemKind::Weapon {
                    stats: EquipmentStats {
                        atk: 35,
                        def: -5,
                        spi: 0,
                        agi: -10,
                    },
                    two_handed: true,
                    sp_cost: 2,
                    hit: 95,
                    critical_hit: 15,
                    animation_id: 3,
                    preemptive: false,
                    dual_attack: false,
                    attack_all: false,
                    ignore_evasion: true,
                    cursed: false,
                    use_skill: false,
                    skill_id: 1,
                    state_chance: 25,
                    state_ids: &[2],
                    attribute_ids: &[3],
                    usable_actor_ids: &[1],
                    usable_class_ids: &[1],
                    weapon_animation: Some(13),
                    ranged_trajectory: 0,
                    ranged_target: 0,
                },
            },
        )
        .unwrap();
        assert_eq!(database_item_record_count(&with_weapon).unwrap(), 2);
        let audit = lcf_audit::audit_bytes(&with_weapon);
        assert_eq!(audit.status, "ok");
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.items[id=2].Item.atk_points1")
        );
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.items[id=2].Item.def_points1" && c.size == 5)
        );
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.items[id=2].Item.two_handed")
        );

        // Out-of-range stat (-501) must fail
        let bad_stat = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Bad Blade",
                description: b"",
                price: 10,
                kind: NewDatabaseItemKind::Weapon {
                    stats: EquipmentStats {
                        atk: -501,
                        def: 0,
                        spi: 0,
                        agi: 0,
                    },
                    two_handed: false,
                    sp_cost: 0,
                    hit: 90,
                    critical_hit: 0,
                    animation_id: 1,
                    preemptive: false,
                    dual_attack: false,
                    attack_all: false,
                    ignore_evasion: false,
                    cursed: false,
                    use_skill: false,
                    skill_id: 1,
                    state_chance: 0,
                    state_ids: &[],
                    attribute_ids: &[],
                    usable_actor_ids: &[],
                    usable_class_ids: &[],
                    weapon_animation: None,
                    ranged_trajectory: 0,
                    ranged_target: 0,
                },
            },
        )
        .unwrap_err();
        assert_eq!(bad_stat.code, "weapon_atk_out_of_range");
    }

    #[test]
    fn append_protective_equipment_roundtrips_all_slots_and_flags() {
        let base = minimal_ldb_with_one_item();
        let mut ldb = base.clone();
        for (idx, (slot, _expected_type)) in [
            (ProtectiveSlot::Shield, 2u32),
            (ProtectiveSlot::Armor, 3u32),
            (ProtectiveSlot::Helmet, 4u32),
            (ProtectiveSlot::Accessory, 5u32),
        ]
        .into_iter()
        .enumerate()
        {
            let id = (idx + 2) as u32;
            ldb = append_database_item(
                &ldb,
                &NewDatabaseItem {
                    id,
                    name: b"Guard Gear",
                    description: b"Protective slot",
                    price: 500,
                    kind: NewDatabaseItemKind::ProtectiveEquipment {
                        slot,
                        stats: EquipmentStats {
                            atk: -500,
                            def: 500,
                            spi: -1,
                            agi: 1,
                        },
                        prevent_critical: true,
                        raise_evasion: true,
                        half_sp_cost: true,
                        no_terrain_damage: true,
                        cursed: true,
                        use_skill: true,
                        skill_id: 1,
                        state_chance: 50,
                        reverse_state_effect: true,
                        state_ids: &[2],
                        attribute_ids: &[1],
                        usable_actor_ids: &[1],
                        usable_class_ids: &[1],
                    },
                },
            )
            .expect("protective item append should succeed");

            let audit = lcf_audit::audit_bytes(&ldb);
            assert_eq!(audit.status, "ok");
            assert!(audit.chunks.iter().any(|c| {
                c.logical_path == format!("Database.items[id={id}].Item.type") && c.size == 1
            }));
            assert!(audit.chunks.iter().any(|c| {
                c.logical_path == format!("Database.items[id={id}].Item.prevent_critical")
            }));
            assert!(audit.chunks.iter().any(|c| {
                c.logical_path == format!("Database.items[id={id}].Item.reverse_state_effect")
            }));
        }

        for bad_val in [-501i16, 501i16] {
            let err = append_database_item(
                &base,
                &NewDatabaseItem {
                    id: 2,
                    name: b"Bad Shield",
                    description: b"",
                    price: 10,
                    kind: NewDatabaseItemKind::ProtectiveEquipment {
                        slot: ProtectiveSlot::Shield,
                        stats: EquipmentStats {
                            atk: 0,
                            def: bad_val,
                            spi: 0,
                            agi: 0,
                        },
                        prevent_critical: false,
                        raise_evasion: false,
                        half_sp_cost: false,
                        no_terrain_damage: false,
                        cursed: false,
                        use_skill: false,
                        skill_id: 1,
                        state_chance: 0,
                        reverse_state_effect: false,
                        state_ids: &[],
                        attribute_ids: &[],
                        usable_actor_ids: &[],
                        usable_class_ids: &[],
                    },
                },
            )
            .unwrap_err();
            assert_eq!(err.code, "equipment_def_out_of_range");
        }
    }

    #[test]
    fn appends_special_item_and_rejects_invalid_special_fields() {
        let base = minimal_ldb_with_one_item();
        let ldb = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Fire Scroll",
                description: b"Casts skill 1",
                price: 150,
                kind: NewDatabaseItemKind::Special {
                    uses: 2,
                    using_message: 1,
                    skill_id: 1,
                    usable_actor_ids: &[1],
                    usable_class_ids: &[1],
                },
            },
        )
        .expect("special append should succeed");

        let audit = lcf_audit::audit_bytes(&ldb);
        assert_eq!(audit.status, "ok");
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| { c.logical_path == "Database.items[id=2].Item.type" && c.size == 1 })
        );
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| { c.logical_path == "Database.items[id=2].Item.using_message" })
        );
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| { c.logical_path == "Database.items[id=2].Item.skill_id" })
        );

        let err_msg = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Bad Scroll",
                description: b"",
                price: 10,
                kind: NewDatabaseItemKind::Special {
                    uses: 1,
                    using_message: 2,
                    skill_id: 1,
                    usable_actor_ids: &[],
                    usable_class_ids: &[],
                },
            },
        )
        .unwrap_err();
        assert_eq!(err_msg.code, "special_using_message_out_of_range");

        let err_uses = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Bad Scroll",
                description: b"",
                price: 10,
                kind: NewDatabaseItemKind::Special {
                    uses: 6,
                    using_message: 0,
                    skill_id: 1,
                    usable_actor_ids: &[],
                    usable_class_ids: &[],
                },
            },
        )
        .unwrap_err();
        assert_eq!(err_uses.code, "special_uses_out_of_range");
    }

    #[test]
    fn appends_switch_item_and_rejects_invalid_switch_fields() {
        let base = minimal_ldb_with_one_item();
        let ldb = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Signal Flare",
                description: b"Turns switch 1 ON",
                price: 100,
                kind: NewDatabaseItemKind::Switch {
                    uses: 2,
                    switch_id: 1,
                    occasion_field: true,
                    occasion_battle: true,
                },
            },
        )
        .expect("switch append should succeed");

        let audit = lcf_audit::audit_bytes(&ldb);
        assert_eq!(audit.status, "ok");
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| { c.logical_path == "Database.items[id=2].Item.type" && c.size == 1 })
        );
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| { c.logical_path == "Database.items[id=2].Item.switch_id" })
        );

        let err_occ = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"No Occasion",
                description: b"",
                price: 10,
                kind: NewDatabaseItemKind::Switch {
                    uses: 1,
                    switch_id: 1,
                    occasion_field: false,
                    occasion_battle: false,
                },
            },
        )
        .unwrap_err();
        assert_eq!(err_occ.code, "switch_occasion_missing");
    }
}
