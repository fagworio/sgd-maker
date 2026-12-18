use super::super::ChangeSetError;
use super::super::preview::{error, validate_project_encoding_with_source};
use crate::ProposalContextIndex;
use crate::lcf_lossless::{
    DEFAULT_WEAPON_HIT, EquipmentStats, MAX_EQUIPMENT_STAT, MAX_ITEM_COUNT,
    MAX_ITEM_DESCRIPTION_BYTES, MAX_ITEM_NAME_BYTES, MAX_ITEM_PRICE, MAX_ITEM_RECOVER_HP,
    MAX_ITEM_RECOVER_HP_RATE, MAX_ITEM_RECOVER_SP, MAX_ITEM_RECOVER_SP_RATE, MAX_ITEM_USES,
    MAX_PERCENT_RATE, MAX_RANGED_TARGET, MAX_RANGED_TRAJECTORY, MAX_WEAPON_SP_COST,
    MIN_EQUIPMENT_STAT, NewDatabaseItem, NewDatabaseItemKind, ProtectiveSlot,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const ITEM_DEFAULT_PROFILE: &str = "rpgmaker2003-steam-1.1.2.1-item-v1";

fn default_item_uses() -> u8 {
    1
}

fn default_occasion_field() -> bool {
    true
}

fn default_weapon_hit() -> u8 {
    DEFAULT_WEAPON_HIT
}

fn default_weapon_animation_id() -> u32 {
    1
}

fn default_weapon_skill_id() -> u32 {
    1
}

/// Shared fields for protective equipment (`Shield`, `Armor`, `Helmet`, `Accessory`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtectiveEquipmentFields {
    #[serde(default)]
    pub atk: i16,
    #[serde(default)]
    pub def: i16,
    #[serde(default)]
    pub spi: i16,
    #[serde(default)]
    pub agi: i16,
    #[serde(default)]
    pub prevent_critical: bool,
    #[serde(default)]
    pub raise_evasion: bool,
    #[serde(default)]
    pub half_sp_cost: bool,
    #[serde(default)]
    pub no_terrain_damage: bool,
    #[serde(default)]
    pub cursed: bool,
    #[serde(default)]
    pub use_skill: bool,
    #[serde(default = "default_weapon_skill_id")]
    pub skill_id: u32,
    #[serde(default)]
    pub state_chance: u8,
    #[serde(default)]
    pub reverse_state_effect: bool,
    #[serde(default)]
    pub state_ids: Vec<u32>,
    #[serde(default)]
    pub attribute_ids: Vec<u32>,
    #[serde(default)]
    pub usable_actor_ids: Vec<u32>,
    #[serde(default)]
    pub usable_class_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "item_type", rename_all = "snake_case")]
pub enum ItemKindPayload {
    Common,
    Medicine {
        #[serde(default = "default_item_uses")]
        uses: u8,
        #[serde(default)]
        entire_party: bool,
        #[serde(default)]
        recover_hp_rate: u8,
        #[serde(default)]
        recover_hp: u16,
        #[serde(default)]
        recover_sp_rate: u8,
        #[serde(default)]
        recover_sp: u16,
        #[serde(default)]
        occasion_field: bool,
        #[serde(default)]
        ko_only: bool,
        #[serde(default)]
        cured_state_ids: Vec<u32>,
        #[serde(default)]
        usable_actor_ids: Option<Vec<u32>>,
        #[serde(default)]
        usable_class_ids: Option<Vec<u32>>,
    },
    Weapon {
        #[serde(default)]
        atk: i16,
        #[serde(default)]
        def: i16,
        #[serde(default)]
        spi: i16,
        #[serde(default)]
        agi: i16,
        #[serde(default)]
        two_handed: bool,
        #[serde(default)]
        sp_cost: u16,
        #[serde(default = "default_weapon_hit")]
        hit: u8,
        #[serde(default)]
        critical_hit: u8,
        #[serde(default = "default_weapon_animation_id")]
        animation_id: u32,
        #[serde(default)]
        preemptive: bool,
        #[serde(default)]
        dual_attack: bool,
        #[serde(default)]
        attack_all: bool,
        #[serde(default)]
        ignore_evasion: bool,
        #[serde(default)]
        cursed: bool,
        #[serde(default)]
        use_skill: bool,
        #[serde(default = "default_weapon_skill_id")]
        skill_id: u32,
        #[serde(default)]
        state_chance: u8,
        #[serde(default)]
        state_ids: Vec<u32>,
        #[serde(default)]
        attribute_ids: Vec<u32>,
        #[serde(default)]
        usable_actor_ids: Vec<u32>,
        #[serde(default)]
        usable_class_ids: Vec<u32>,
        #[serde(default)]
        weapon_animation: Option<u32>,
        #[serde(default)]
        ranged_trajectory: u8,
        #[serde(default)]
        ranged_target: u8,
    },
    Shield(ProtectiveEquipmentFields),
    Armor(ProtectiveEquipmentFields),
    Helmet(ProtectiveEquipmentFields),
    Accessory(ProtectiveEquipmentFields),
    Book {
        #[serde(default = "default_item_uses")]
        uses: u8,
        skill_id: u32,
        #[serde(default)]
        usable_actor_ids: Vec<u32>,
        #[serde(default)]
        usable_class_ids: Vec<u32>,
    },
    Material {
        #[serde(default = "default_item_uses")]
        uses: u8,
        #[serde(default)]
        max_hp_points: i16,
        #[serde(default)]
        max_sp_points: i16,
        #[serde(default)]
        atk_points2: i16,
        #[serde(default)]
        def_points2: i16,
        #[serde(default)]
        spi_points2: i16,
        #[serde(default)]
        agi_points2: i16,
        #[serde(default)]
        usable_actor_ids: Vec<u32>,
        #[serde(default)]
        usable_class_ids: Vec<u32>,
    },
    Special {
        #[serde(default = "default_item_uses")]
        uses: u8,
        #[serde(default)]
        using_message: u8,
        skill_id: u32,
        #[serde(default)]
        usable_actor_ids: Vec<u32>,
        #[serde(default)]
        usable_class_ids: Vec<u32>,
    },
    Switch {
        #[serde(default = "default_item_uses")]
        uses: u8,
        switch_id: u32,
        #[serde(default = "default_occasion_field")]
        occasion_field: bool,
        #[serde(default)]
        occasion_battle: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateItemOperation {
    pub new_item_id: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub price: u32,
    pub encoding: String,
    #[serde(flatten)]
    pub kind: ItemKindPayload,
}

impl ItemKindPayload {
    pub fn item_type_str(&self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Medicine { .. } => "medicine",
            Self::Weapon { .. } => "weapon",
            Self::Shield(_) => "shield",
            Self::Armor(_) => "armor",
            Self::Helmet(_) => "helmet",
            Self::Accessory(_) => "accessory",
            Self::Book { .. } => "book",
            Self::Material { .. } => "material",
            Self::Special { .. } => "special",
            Self::Switch { .. } => "switch",
        }
    }

    pub fn protective_parts(&self) -> Option<(ProtectiveSlot, &ProtectiveEquipmentFields)> {
        match self {
            Self::Shield(fields) => Some((ProtectiveSlot::Shield, fields)),
            Self::Armor(fields) => Some((ProtectiveSlot::Armor, fields)),
            Self::Helmet(fields) => Some((ProtectiveSlot::Helmet, fields)),
            Self::Accessory(fields) => Some((ProtectiveSlot::Accessory, fields)),
            _ => None,
        }
    }
}

pub fn encode_item_text_bytes(
    text: &str,
    requested_encoding: &str,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Result<Vec<u8>, ChangeSetError> {
    if !matches!(requested_encoding, "ascii" | "windows-1252") {
        return Err(error(
            "item_creation_encoding_unsupported",
            "Item creation supports 'ascii' or 'windows-1252' (with verified editor/runtime evidence).",
        ));
    }
    if requested_encoding == "ascii" {
        if !text.is_ascii() || text.bytes().any(|b| b.is_ascii_control()) {
            return Err(error(
                "item_text_encoding_invalid",
                "Item text must be printable ASCII when encoding is 'ascii'.",
            ));
        }
        return Ok(text.as_bytes().to_vec());
    }
    validate_project_encoding_with_source(
        text,
        requested_encoding,
        effective_encoding,
        effective_encoding_source,
    )?;
    let (encoded, _, had_unmappable) = encoding_rs::WINDOWS_1252.encode(text);
    if had_unmappable || encoded.iter().any(|b| *b < 0x20 || *b == 0x7f) {
        return Err(error(
            "item_text_encoding_invalid",
            "Item text contains characters not representable in printable Windows-1252.",
        ));
    }
    Ok(encoded.into_owned())
}

pub fn build_new_database_item<'a>(
    op: &'a CreateItemOperation,
    name_bytes: &'a [u8],
    description_bytes: &'a [u8],
) -> NewDatabaseItem<'a> {
    let kind = match &op.kind {
        ItemKindPayload::Common => NewDatabaseItemKind::Common,
        ItemKindPayload::Medicine {
            uses,
            entire_party,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            occasion_field,
            ko_only,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
        } => NewDatabaseItemKind::Medicine {
            uses: *uses,
            entire_party: *entire_party,
            recover_hp_rate: *recover_hp_rate,
            recover_hp: *recover_hp,
            recover_sp_rate: *recover_sp_rate,
            recover_sp: *recover_sp,
            occasion_field_only: *occasion_field,
            ko_only: *ko_only,
            cured_state_ids: cured_state_ids.as_slice(),
            usable_actor_ids: usable_actor_ids.as_deref(),
            usable_class_ids: usable_class_ids.as_deref(),
        },
        ItemKindPayload::Weapon {
            atk,
            def,
            spi,
            agi,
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
        } => NewDatabaseItemKind::Weapon {
            stats: EquipmentStats {
                atk: *atk,
                def: *def,
                spi: *spi,
                agi: *agi,
            },
            two_handed: *two_handed,
            sp_cost: *sp_cost,
            hit: *hit,
            critical_hit: *critical_hit,
            animation_id: *animation_id,
            preemptive: *preemptive,
            dual_attack: *dual_attack,
            attack_all: *attack_all,
            ignore_evasion: *ignore_evasion,
            cursed: *cursed,
            use_skill: *use_skill,
            skill_id: *skill_id,
            state_chance: *state_chance,
            state_ids: state_ids.as_slice(),
            attribute_ids: attribute_ids.as_slice(),
            usable_actor_ids: usable_actor_ids.as_slice(),
            usable_class_ids: usable_class_ids.as_slice(),
            weapon_animation: *weapon_animation,
            ranged_trajectory: *ranged_trajectory,
            ranged_target: *ranged_target,
        },
        ItemKindPayload::Book {
            uses,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => NewDatabaseItemKind::Book {
            uses: *uses,
            skill_id: *skill_id,
            usable_actor_ids: usable_actor_ids.as_slice(),
            usable_class_ids: usable_class_ids.as_slice(),
        },
        ItemKindPayload::Special {
            uses,
            using_message,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => NewDatabaseItemKind::Special {
            uses: *uses,
            using_message: *using_message,
            skill_id: *skill_id,
            usable_actor_ids: usable_actor_ids.as_slice(),
            usable_class_ids: usable_class_ids.as_slice(),
        },
        ItemKindPayload::Switch {
            uses,
            switch_id,
            occasion_field,
            occasion_battle,
        } => NewDatabaseItemKind::Switch {
            uses: *uses,
            switch_id: *switch_id,
            occasion_field: *occasion_field,
            occasion_battle: *occasion_battle,
        },
        ItemKindPayload::Material {
            uses,
            max_hp_points,
            max_sp_points,
            atk_points2,
            def_points2,
            spi_points2,
            agi_points2,
            usable_actor_ids,
            usable_class_ids,
        } => NewDatabaseItemKind::Material {
            uses: *uses,
            max_hp_points: *max_hp_points,
            max_sp_points: *max_sp_points,
            atk_points2: *atk_points2,
            def_points2: *def_points2,
            spi_points2: *spi_points2,
            agi_points2: *agi_points2,
            usable_actor_ids: usable_actor_ids.as_slice(),
            usable_class_ids: usable_class_ids.as_slice(),
        },
        other => {
            let (slot, fields) = other
                .protective_parts()
                .expect("protective item variant must map to ProtectiveSlot");
            NewDatabaseItemKind::ProtectiveEquipment {
                slot,
                stats: EquipmentStats {
                    atk: fields.atk,
                    def: fields.def,
                    spi: fields.spi,
                    agi: fields.agi,
                },
                prevent_critical: fields.prevent_critical,
                raise_evasion: fields.raise_evasion,
                half_sp_cost: fields.half_sp_cost,
                no_terrain_damage: fields.no_terrain_damage,
                cursed: fields.cursed,
                use_skill: fields.use_skill,
                skill_id: fields.skill_id,
                state_chance: fields.state_chance,
                reverse_state_effect: fields.reverse_state_effect,
                state_ids: fields.state_ids.as_slice(),
                attribute_ids: fields.attribute_ids.as_slice(),
                usable_actor_ids: fields.usable_actor_ids.as_slice(),
                usable_class_ids: fields.usable_class_ids.as_slice(),
            }
        }
    };
    NewDatabaseItem {
        id: op.new_item_id,
        name: name_bytes,
        description: description_bytes,
        price: op.price,
        kind,
    }
}

/// Parses a `database.item.create` JSON operation object (e.g. from staged `manifest.json`).
pub fn parse_item_create_operation_value(
    operation: &Value,
) -> Result<CreateItemOperation, ChangeSetError> {
    let Some(obj) = operation.as_object() else {
        return Err(error(
            "operation_invalid",
            "The item creation operation must be a JSON object.",
        ));
    };
    if obj.get("operation").and_then(Value::as_str) != Some("database.item.create") {
        return Err(error(
            "operation_unsupported",
            "Expected a database.item.create operation.",
        ));
    }
    let mut cleaned = serde_json::Map::new();
    for (k, v) in obj {
        if matches!(
            k.as_str(),
            "operation" | "existing_item_count" | "preservation_verified" | "default_profile"
        ) {
            continue;
        }
        cleaned.insert(k.clone(), v.clone());
    }
    serde_json::from_value::<CreateItemOperation>(Value::Object(cleaned))
        .map_err(|_| error("operation_invalid", "Invalid database.item.create payload."))
}

pub(crate) fn validate_item_creation_linkage(
    proposal: &Value,
    op: &CreateItemOperation,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("item")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'item' and action 'create' for database.item.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The item proposal must contain a typed creation object.",
        ));
    };

    let mut expected_refs = BTreeSet::new();
    match &op.kind {
        ItemKindPayload::Common => {}
        ItemKindPayload::Medicine {
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            for id in cured_state_ids {
                expected_refs.insert(("states", *id));
            }
            if let Some(actors) = usable_actor_ids {
                for id in actors {
                    expected_refs.insert(("actors", *id));
                }
            }
            if let Some(classes) = usable_class_ids {
                for id in classes {
                    expected_refs.insert(("classes", *id));
                }
            }
        }
        ItemKindPayload::Weapon {
            animation_id,
            use_skill,
            skill_id,
            state_ids,
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            expected_refs.insert(("animations", *animation_id));
            if *use_skill {
                expected_refs.insert(("skills", *skill_id));
            }
            for id in state_ids {
                expected_refs.insert(("states", *id));
            }
            for id in usable_actor_ids {
                expected_refs.insert(("actors", *id));
            }
            for id in usable_class_ids {
                expected_refs.insert(("classes", *id));
            }
        }
        ItemKindPayload::Book {
            skill_id,
            usable_actor_ids,
            usable_class_ids,
            ..
        }
        | ItemKindPayload::Special {
            skill_id,
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            expected_refs.insert(("skills", *skill_id));
            for id in usable_actor_ids {
                expected_refs.insert(("actors", *id));
            }
            for id in usable_class_ids {
                expected_refs.insert(("classes", *id));
            }
        }
        ItemKindPayload::Switch { switch_id, .. } => {
            expected_refs.insert(("switches", *switch_id));
        }
        ItemKindPayload::Material {
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            for id in usable_actor_ids {
                expected_refs.insert(("actors", *id));
            }
            for id in usable_class_ids {
                expected_refs.insert(("classes", *id));
            }
        }
        other => {
            if let Some((_, fields)) = other.protective_parts() {
                if fields.use_skill {
                    expected_refs.insert(("skills", fields.skill_id));
                }
                for id in &fields.state_ids {
                    expected_refs.insert(("states", *id));
                }
                for id in &fields.usable_actor_ids {
                    expected_refs.insert(("actors", *id));
                }
                for id in &fields.usable_class_ids {
                    expected_refs.insert(("classes", *id));
                }
            }
        }
    }

    let proposal_refs_array = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array);
    let refs_match = match proposal_refs_array {
        None => expected_refs.is_empty(),
        Some(items) => {
            let parsed = items
                .iter()
                .filter_map(|item| {
                    let cat = item.get("category").and_then(Value::as_str)?;
                    let id = item
                        .get("id")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok())?;
                    Some((cat, id))
                })
                .collect::<BTreeSet<_>>();
            parsed == expected_refs && items.len() == expected_refs.len()
        }
    };

    let creation_matches = creation.get("new_item_id").and_then(Value::as_u64)
        == Some(u64::from(op.new_item_id))
        && creation.get("item_type").and_then(Value::as_str) == Some(op.kind.item_type_str())
        && creation.get("name").and_then(Value::as_str) == Some(op.name.as_str())
        && creation
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            == op.description.as_str()
        && creation.get("price").and_then(Value::as_u64).unwrap_or(0) == u64::from(op.price)
        && creation.get("default_profile").and_then(Value::as_str) == Some(ITEM_DEFAULT_PROFILE);

    let kind_matches = match &op.kind {
        ItemKindPayload::Common => true,
        ItemKindPayload::Medicine {
            uses,
            entire_party,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            occasion_field,
            ko_only,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
        } => {
            let u32_vec_matches = |field: &str, expected: &[u32]| {
                creation
                    .get(field)
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                            == expected
                    })
                    .unwrap_or(expected.is_empty())
            };
            let opt_u32_vec_matches = |field: &str, expected: &Option<Vec<u32>>| match expected {
                None => creation.get(field).is_none_or(Value::is_null),
                Some(exp) => creation
                    .get(field)
                    .and_then(Value::as_array)
                    .is_some_and(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                            == *exp
                    }),
            };
            creation.get("uses").and_then(Value::as_u64).unwrap_or(1) == u64::from(*uses)
                && creation
                    .get("entire_party")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *entire_party
                && creation
                    .get("recover_hp_rate")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_hp_rate)
                && creation
                    .get("recover_hp")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_hp)
                && creation
                    .get("recover_sp_rate")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_sp_rate)
                && creation
                    .get("recover_sp")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_sp)
                && creation
                    .get("occasion_field")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *occasion_field
                && creation
                    .get("ko_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *ko_only
                && u32_vec_matches("cured_state_ids", cured_state_ids)
                && opt_u32_vec_matches("usable_actor_ids", usable_actor_ids)
                && opt_u32_vec_matches("usable_class_ids", usable_class_ids)
        }
        ItemKindPayload::Weapon {
            atk,
            def,
            spi,
            agi,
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
            let u32_vec_matches = |field: &str, expected: &[u32]| {
                creation
                    .get(field)
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                            == expected
                    })
                    .unwrap_or(expected.is_empty())
            };
            let wanim_matches = match weapon_animation {
                None => creation.get("weapon_animation").is_none_or(Value::is_null),
                Some(w) => {
                    creation.get("weapon_animation").and_then(Value::as_u64) == Some(u64::from(*w))
                }
            };
            creation.get("atk").and_then(Value::as_i64).unwrap_or(0) == i64::from(*atk)
                && creation.get("def").and_then(Value::as_i64).unwrap_or(0) == i64::from(*def)
                && creation.get("spi").and_then(Value::as_i64).unwrap_or(0) == i64::from(*spi)
                && creation.get("agi").and_then(Value::as_i64).unwrap_or(0) == i64::from(*agi)
                && creation
                    .get("two_handed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *two_handed
                && creation.get("sp_cost").and_then(Value::as_u64).unwrap_or(0)
                    == u64::from(*sp_cost)
                && creation
                    .get("hit")
                    .and_then(Value::as_u64)
                    .unwrap_or(u64::from(DEFAULT_WEAPON_HIT))
                    == u64::from(*hit)
                && creation
                    .get("critical_hit")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*critical_hit)
                && creation
                    .get("animation_id")
                    .and_then(Value::as_u64)
                    .unwrap_or(1)
                    == u64::from(*animation_id)
                && creation
                    .get("preemptive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *preemptive
                && creation
                    .get("dual_attack")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *dual_attack
                && creation
                    .get("attack_all")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *attack_all
                && creation
                    .get("ignore_evasion")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *ignore_evasion
                && creation
                    .get("cursed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *cursed
                && creation
                    .get("use_skill")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *use_skill
                && creation
                    .get("skill_id")
                    .and_then(Value::as_u64)
                    .unwrap_or(1)
                    == u64::from(*skill_id)
                && creation
                    .get("state_chance")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*state_chance)
                && u32_vec_matches("state_ids", state_ids)
                && u32_vec_matches("attribute_ids", attribute_ids)
                && u32_vec_matches("usable_actor_ids", usable_actor_ids)
                && u32_vec_matches("usable_class_ids", usable_class_ids)
                && wanim_matches
                && creation
                    .get("ranged_trajectory")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*ranged_trajectory)
                && creation
                    .get("ranged_target")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*ranged_target)
        }
        ItemKindPayload::Book {
            uses,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => {
            let u32_vec_matches = |field: &str, expected: &[u32]| {
                creation
                    .get(field)
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
                    == expected
            };
            creation.get("uses").and_then(Value::as_u64).unwrap_or(1) == u64::from(*uses)
                && creation.get("skill_id").and_then(Value::as_u64) == Some(u64::from(*skill_id))
                && u32_vec_matches("usable_actor_ids", usable_actor_ids)
                && u32_vec_matches("usable_class_ids", usable_class_ids)
        }
        ItemKindPayload::Special {
            uses,
            using_message,
            skill_id,
            usable_actor_ids,
            usable_class_ids,
        } => {
            let u32_vec_matches = |field: &str, expected: &[u32]| {
                creation
                    .get(field)
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
                    == expected
            };
            creation.get("uses").and_then(Value::as_u64).unwrap_or(1) == u64::from(*uses)
                && creation
                    .get("using_message")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*using_message)
                && creation.get("skill_id").and_then(Value::as_u64) == Some(u64::from(*skill_id))
                && u32_vec_matches("usable_actor_ids", usable_actor_ids)
                && u32_vec_matches("usable_class_ids", usable_class_ids)
        }
        ItemKindPayload::Switch {
            uses,
            switch_id,
            occasion_field,
            occasion_battle,
        } => {
            creation.get("uses").and_then(Value::as_u64).unwrap_or(1) == u64::from(*uses)
                && creation.get("switch_id").and_then(Value::as_u64) == Some(u64::from(*switch_id))
                && creation
                    .get("occasion_field")
                    .and_then(Value::as_bool)
                    .unwrap_or(true)
                    == *occasion_field
                && creation
                    .get("occasion_battle")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *occasion_battle
        }
        ItemKindPayload::Material {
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
            let u32_vec_matches = |field: &str, expected: &[u32]| {
                creation
                    .get(field)
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
                    == expected
            };
            creation.get("uses").and_then(Value::as_u64).unwrap_or(1) == u64::from(*uses)
                && creation
                    .get("max_hp_points")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    == i64::from(*max_hp_points)
                && creation
                    .get("max_sp_points")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    == i64::from(*max_sp_points)
                && creation
                    .get("atk_points2")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    == i64::from(*atk_points2)
                && creation
                    .get("def_points2")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    == i64::from(*def_points2)
                && creation
                    .get("spi_points2")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    == i64::from(*spi_points2)
                && creation
                    .get("agi_points2")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    == i64::from(*agi_points2)
                && u32_vec_matches("usable_actor_ids", usable_actor_ids)
                && u32_vec_matches("usable_class_ids", usable_class_ids)
        }
        other => {
            if let Some((_, fields)) = other.protective_parts() {
                let u32_vec_matches = |field: &str, expected: &[u32]| {
                    creation
                        .get(field)
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                                .collect::<Vec<_>>()
                                == expected
                        })
                        .unwrap_or(expected.is_empty())
                };
                creation.get("atk").and_then(Value::as_i64).unwrap_or(0) == i64::from(fields.atk)
                    && creation.get("def").and_then(Value::as_i64).unwrap_or(0)
                        == i64::from(fields.def)
                    && creation.get("spi").and_then(Value::as_i64).unwrap_or(0)
                        == i64::from(fields.spi)
                    && creation.get("agi").and_then(Value::as_i64).unwrap_or(0)
                        == i64::from(fields.agi)
                    && creation
                        .get("prevent_critical")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        == fields.prevent_critical
                    && creation
                        .get("raise_evasion")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        == fields.raise_evasion
                    && creation
                        .get("half_sp_cost")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        == fields.half_sp_cost
                    && creation
                        .get("no_terrain_damage")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        == fields.no_terrain_damage
                    && creation
                        .get("cursed")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        == fields.cursed
                    && creation
                        .get("use_skill")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        == fields.use_skill
                    && creation
                        .get("skill_id")
                        .and_then(Value::as_u64)
                        .unwrap_or(1)
                        == u64::from(fields.skill_id)
                    && creation
                        .get("state_chance")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        == u64::from(fields.state_chance)
                    && creation
                        .get("reverse_state_effect")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        == fields.reverse_state_effect
                    && u32_vec_matches("state_ids", &fields.state_ids)
                    && u32_vec_matches("attribute_ids", &fields.attribute_ids)
                    && u32_vec_matches("usable_actor_ids", &fields.usable_actor_ids)
                    && u32_vec_matches("usable_class_ids", &fields.usable_class_ids)
            } else {
                false
            }
        }
    };

    if !creation_matches || !kind_matches || !refs_match {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet item fields and database references must match the reviewed item proposal.",
        ));
    }
    Ok(())
}

fn validate_protective_equipment_creation(
    context: &ProposalContextIndex,
    creation: &serde_json::Map<String, Value>,
    item_type: &str,
    expected_refs: &mut BTreeSet<(&'static str, u32)>,
    errors: &mut Vec<Value>,
) {
    let allowed_keys = [
        "new_item_id",
        "item_type",
        "name",
        "description",
        "price",
        "encoding",
        "default_profile",
        "atk",
        "def",
        "spi",
        "agi",
        "prevent_critical",
        "raise_evasion",
        "half_sp_cost",
        "no_terrain_damage",
        "cursed",
        "use_skill",
        "skill_id",
        "state_chance",
        "reverse_state_effect",
        "state_ids",
        "attribute_ids",
        "usable_actor_ids",
        "usable_class_ids",
    ];
    for key in creation.keys() {
        if !allowed_keys.contains(&key.as_str()) {
            errors.push(json!({
                "code": "item_equipment_unexpected_field",
                "field": format!("creation.{key}"),
                "message": format!("O campo '{key}' não é permitido para item_type '{item_type}'."),
            }));
        }
    }
    for (stat, code) in [
        ("atk", "equipment_atk_out_of_range"),
        ("def", "equipment_def_out_of_range"),
        ("spi", "equipment_spi_out_of_range"),
        ("agi", "equipment_agi_out_of_range"),
    ] {
        if let Some(val) = creation.get(stat) {
            let ok = val.as_i64().is_some_and(|v| {
                v >= i64::from(MIN_EQUIPMENT_STAT) && v <= i64::from(MAX_EQUIPMENT_STAT)
            });
            if !ok {
                errors.push(json!({
                    "code": code,
                    "field": format!("creation.{stat}"),
                    "message": format!("{stat} deve estar entre -500 e 500."),
                }));
            }
        }
    }
    if let Some(val) = creation.get("state_chance")
        && !val
            .as_u64()
            .is_some_and(|v| v <= u64::from(MAX_PERCENT_RATE))
    {
        errors.push(json!({
            "code": "equipment_state_chance_out_of_range",
            "field": "creation.state_chance",
            "message": "state_chance deve estar entre 0 e 100.",
        }));
    }
    if creation
        .get("use_skill")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let skill_id = creation
            .get("skill_id")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(0);
        if skill_id == 0
            || !context
                .database_record_ids
                .get("skills")
                .is_some_and(|ids| ids.contains(&skill_id))
        {
            errors.push(json!({
                "code": "equipment_skill_not_found",
                "field": "creation.skill_id",
                "id": skill_id,
                "message": "A habilidade vinculada ao equipamento não existe no snapshot autorizado.",
            }));
        } else {
            expected_refs.insert(("skills", skill_id));
        }
    }
    for (field, category) in [
        ("state_ids", "states"),
        ("usable_actor_ids", "actors"),
        ("usable_class_ids", "classes"),
    ] {
        let Some(val) = creation.get(field) else {
            continue;
        };
        let Some(arr) = val.as_array() else {
            errors.push(json!({
                "code": "item_reference_list_invalid",
                "field": format!("creation.{field}"),
                "message": format!("{field} deve ser uma lista de IDs positivos."),
            }));
            continue;
        };
        let mut seen = BTreeSet::new();
        for entry in arr {
            let Some(id) = entry.as_u64().and_then(|v| u32::try_from(v).ok()) else {
                errors.push(json!({
                    "code": "item_reference_id_invalid",
                    "field": format!("creation.{field}"),
                    "message": format!("{field} contém um ID inválido."),
                }));
                continue;
            };
            if id == 0 || id > MAX_ITEM_COUNT {
                errors.push(json!({
                    "code": "item_reference_id_invalid",
                    "field": format!("creation.{field}"),
                    "id": id,
                    "message": "IDs referenciados devem estar entre 1 e 5000.",
                }));
                continue;
            }
            if !seen.insert(id) {
                errors.push(json!({
                    "code": "item_reference_duplicate",
                    "field": format!("creation.{field}"),
                    "id": id,
                    "message": format!("ID {id} duplicado em {field}."),
                }));
                continue;
            }
            let exists = if category == "actors" {
                context.actor_ids.contains(&id)
            } else {
                context
                    .database_record_ids
                    .get(category)
                    .is_some_and(|ids| ids.contains(&id))
            };
            if !exists {
                errors.push(json!({
                    "code": "item_reference_not_found",
                    "field": format!("creation.{field}"),
                    "category": category,
                    "id": id,
                    "message": format!("O registro {category}:{id} não existe no snapshot autorizado."),
                }));
            } else {
                expected_refs.insert((category, id));
            }
        }
    }
    if let Some(attr_val) = creation.get("attribute_ids") {
        if let Some(arr) = attr_val.as_array() {
            let mut seen = BTreeSet::new();
            for entry in arr {
                let Some(id) = entry.as_u64().and_then(|v| u32::try_from(v).ok()) else {
                    errors.push(json!({
                        "code": "item_reference_id_invalid",
                        "field": "creation.attribute_ids",
                        "message": "attribute_ids contém um ID inválido.",
                    }));
                    continue;
                };
                if id == 0 || id > MAX_ITEM_COUNT || !seen.insert(id) {
                    errors.push(json!({
                        "code": "item_attribute_id_invalid",
                        "field": "creation.attribute_ids",
                        "id": id,
                        "message": "attribute_ids deve conter IDs únicos entre 1 e 5000.",
                    }));
                }
            }
        } else {
            errors.push(json!({
                "code": "item_reference_list_invalid",
                "field": "creation.attribute_ids",
                "message": "attribute_ids deve ser uma lista de IDs positivos.",
            }));
        }
    }
}

fn validate_reference_id_lists(
    context: &ProposalContextIndex,
    creation: &serde_json::Map<String, Value>,
    fields: &[(&str, &str)],
    expected_refs: &mut BTreeSet<(&'static str, u32)>,
    errors: &mut Vec<Value>,
) {
    for &(field, category) in fields {
        let Some(val) = creation.get(field) else {
            continue;
        };
        let Some(arr) = val.as_array() else {
            errors.push(json!({
                "code": "item_reference_list_invalid",
                "field": format!("creation.{field}"),
                "message": format!("{field} deve ser uma lista de IDs positivos."),
            }));
            continue;
        };
        let mut seen = BTreeSet::new();
        for entry in arr {
            let Some(id) = entry.as_u64().and_then(|v| u32::try_from(v).ok()) else {
                errors.push(json!({
                    "code": "item_reference_id_invalid",
                    "field": format!("creation.{field}"),
                    "message": format!("{field} contém um ID inválido."),
                }));
                continue;
            };
            if id == 0 || id > MAX_ITEM_COUNT {
                errors.push(json!({
                    "code": "item_reference_id_invalid",
                    "field": format!("creation.{field}"),
                    "id": id,
                    "message": "IDs referenciados devem estar entre 1 e 5000.",
                }));
                continue;
            }
            if !seen.insert(id) {
                errors.push(json!({
                    "code": "item_reference_duplicate",
                    "field": format!("creation.{field}"),
                    "id": id,
                    "message": format!("ID {id} duplicado em {field}."),
                }));
                continue;
            }
            let exists = if category == "actors" {
                context.actor_ids.contains(&id)
            } else {
                context
                    .database_record_ids
                    .get(category)
                    .is_some_and(|ids| ids.contains(&id))
            };
            if !exists {
                errors.push(json!({
                    "code": "item_reference_not_found",
                    "field": format!("creation.{field}"),
                    "category": category,
                    "id": id,
                    "message": format!("O registro {category}:{id} não existe no snapshot autorizado."),
                }));
            } else {
                let static_cat = match category {
                    "states" => "states",
                    "actors" => "actors",
                    "classes" => "classes",
                    "skills" => "skills",
                    _ => unreachable!("unsupported reference category"),
                };
                expected_refs.insert((static_cat, id));
            }
        }
    }
}

fn validate_book_or_special_creation(
    item_type: &str,
    context: &ProposalContextIndex,
    creation: &serde_json::Map<String, Value>,
    expected_refs: &mut BTreeSet<(&'static str, u32)>,
    errors: &mut Vec<Value>,
) {
    let mut allowed_keys = vec![
        "new_item_id",
        "item_type",
        "name",
        "description",
        "price",
        "encoding",
        "default_profile",
        "uses",
        "skill_id",
        "usable_actor_ids",
        "usable_class_ids",
    ];
    if item_type == "special" {
        allowed_keys.push("using_message");
    }
    for key in creation.keys() {
        if !allowed_keys.contains(&key.as_str()) {
            errors.push(json!({
                "code": format!("item_{item_type}_unexpected_field"),
                "field": format!("creation.{key}"),
                "message": format!("O campo '{key}' não é permitido para item_type '{item_type}'."),
            }));
        }
    }
    if let Some(uses_val) = creation.get("uses")
        && !uses_val.as_u64().is_some_and(|u| u <= 5)
    {
        errors.push(json!({
            "code": format!("{item_type}_uses_out_of_range"),
            "field": "creation.uses",
            "message": format!("uses de {item_type} deve estar entre 0 e 5 (0 = infinito)."),
        }));
    }
    if item_type == "special"
        && let Some(msg_val) = creation.get("using_message")
        && !msg_val.as_u64().is_some_and(|m| m <= 1)
    {
        errors.push(json!({
            "code": "special_using_message_out_of_range",
            "field": "creation.using_message",
            "message": "using_message de special deve ser 0 ou 1.",
        }));
    }
    match creation.get("skill_id") {
        Some(val) => {
            let skill_id = val
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0);
            if skill_id == 0
                || !context
                    .database_record_ids
                    .get("skills")
                    .is_some_and(|ids| ids.contains(&skill_id))
            {
                errors.push(json!({
                    "code": format!("{item_type}_skill_not_found"),
                    "field": "creation.skill_id",
                    "id": skill_id,
                    "message": format!("skill_id de {item_type} deve referenciar uma habilidade existente no snapshot autorizado."),
                }));
            } else {
                expected_refs.insert(("skills", skill_id));
            }
        }
        None => {
            errors.push(json!({
                "code": format!("{item_type}_skill_missing"),
                "field": "creation.skill_id",
                "message": format!("skill_id é obrigatório para item_type '{item_type}'."),
            }));
        }
    }
    validate_reference_id_lists(
        context,
        creation,
        &[
            ("usable_actor_ids", "actors"),
            ("usable_class_ids", "classes"),
        ],
        expected_refs,
        errors,
    );
}

fn validate_switch_creation(
    context: &ProposalContextIndex,
    creation: &serde_json::Map<String, Value>,
    expected_refs: &mut BTreeSet<(&'static str, u32)>,
    errors: &mut Vec<Value>,
) {
    let allowed_keys = [
        "new_item_id",
        "item_type",
        "name",
        "description",
        "price",
        "encoding",
        "default_profile",
        "uses",
        "switch_id",
        "occasion_field",
        "occasion_battle",
    ];
    for key in creation.keys() {
        if !allowed_keys.contains(&key.as_str()) {
            errors.push(json!({
                "code": "item_switch_unexpected_field",
                "field": format!("creation.{key}"),
                "message": format!("O campo '{key}' não é permitido para item_type 'switch'."),
            }));
        }
    }
    if let Some(uses_val) = creation.get("uses")
        && !uses_val.as_u64().is_some_and(|u| u <= 5)
    {
        errors.push(json!({
            "code": "switch_uses_out_of_range",
            "field": "creation.uses",
            "message": "uses de switch deve estar entre 0 e 5 (0 = infinito).",
        }));
    }
    match creation.get("switch_id") {
        Some(val) => {
            let switch_id = val
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0);
            if switch_id == 0
                || !context
                    .database_record_ids
                    .get("switches")
                    .is_some_and(|ids| ids.contains(&switch_id))
            {
                errors.push(json!({
                    "code": "switch_not_found",
                    "field": "creation.switch_id",
                    "id": switch_id,
                    "message": "switch_id deve referenciar uma switch existente no snapshot autorizado.",
                }));
            } else {
                expected_refs.insert(("switches", switch_id));
            }
        }
        None => {
            errors.push(json!({
                "code": "switch_id_missing",
                "field": "creation.switch_id",
                "message": "switch_id é obrigatório para item_type 'switch'.",
            }));
        }
    }
    let occ_field = creation
        .get("occasion_field")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let occ_battle = creation
        .get("occasion_battle")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !occ_field && !occ_battle {
        errors.push(json!({
            "code": "switch_occasion_missing",
            "field": "creation.occasion_field",
            "message": "Item de switch exige ao menos occasion_field=true ou occasion_battle=true.",
        }));
    }
}

fn validate_material_creation(
    context: &ProposalContextIndex,
    creation: &serde_json::Map<String, Value>,
    expected_refs: &mut BTreeSet<(&'static str, u32)>,
    errors: &mut Vec<Value>,
) {
    let allowed_keys = [
        "new_item_id",
        "item_type",
        "name",
        "description",
        "price",
        "encoding",
        "default_profile",
        "uses",
        "max_hp_points",
        "max_sp_points",
        "atk_points2",
        "def_points2",
        "spi_points2",
        "agi_points2",
        "usable_actor_ids",
        "usable_class_ids",
    ];
    for key in creation.keys() {
        if !allowed_keys.contains(&key.as_str()) {
            errors.push(json!({
                "code": "item_material_unexpected_field",
                "field": format!("creation.{key}"),
                "message": format!("O campo '{key}' não é permitido para item_type 'material'."),
            }));
        }
    }
    if let Some(uses_val) = creation.get("uses")
        && !uses_val.as_u64().is_some_and(|u| u <= 5)
    {
        errors.push(json!({
            "code": "material_uses_out_of_range",
            "field": "creation.uses",
            "message": "uses de material deve estar entre 0 e 5 (0 = infinito).",
        }));
    }
    let mut non_zero_count = 0usize;
    for (field, code, min_v, max_v) in [
        (
            "max_hp_points",
            "material_max_hp_out_of_range",
            -500_i64,
            500_i64,
        ),
        (
            "max_sp_points",
            "material_max_sp_out_of_range",
            -500_i64,
            500_i64,
        ),
        ("atk_points2", "material_atk_out_of_range", -50_i64, 50_i64),
        ("def_points2", "material_def_out_of_range", -50_i64, 50_i64),
        ("spi_points2", "material_spi_out_of_range", -50_i64, 50_i64),
        ("agi_points2", "material_agi_out_of_range", -50_i64, 50_i64),
    ] {
        if let Some(val) = creation.get(field) {
            match val.as_i64() {
                Some(n) if (min_v..=max_v).contains(&n) => {
                    if n != 0 {
                        non_zero_count += 1;
                    }
                }
                _ => {
                    errors.push(json!({
                        "code": code,
                        "field": format!("creation.{field}"),
                        "message": format!("{field} deve estar entre {min_v} e {max_v}."),
                    }));
                }
            }
        }
    }
    if non_zero_count == 0 {
        errors.push(json!({
            "code": "material_effect_missing",
            "field": "creation",
            "message": "Material deve alterar ao menos um atributo permanente (max_hp_points, max_sp_points, atk_points2, def_points2, spi_points2 ou agi_points2).",
        }));
    }
    validate_reference_id_lists(
        context,
        creation,
        &[
            ("usable_actor_ids", "actors"),
            ("usable_class_ids", "classes"),
        ],
        expected_refs,
        errors,
    );
}

/// Canonical single-source multi-error validator for `kind: "item"` (`R10.08-A`).
///
/// Both `proposal_validate` (via `mcp-server` thin adapter) and `project-core`
/// preview use this function as the sole source of truth.
pub fn validate_item_creation(
    context: &ProposalContextIndex,
    proposal: &Value,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Vec<Value> {
    if proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create") {
        return Vec::new();
    }
    let mut errors = Vec::new();
    let Some(creation) = proposal
        .pointer("/proposal/creation")
        .and_then(Value::as_object)
    else {
        errors.push(json!({
            "code": "item_creation_missing",
            "field": "proposal.creation",
            "message": "A proposta de item deve conter o objeto tipado creation.",
        }));
        return errors;
    };

    // 1. default_profile
    if creation.get("default_profile").and_then(Value::as_str) != Some(ITEM_DEFAULT_PROFILE) {
        errors.push(json!({
            "code": "item_default_profile_invalid",
            "field": "creation.default_profile",
            "message": format!("default_profile deve ser '{ITEM_DEFAULT_PROFILE}'."),
        }));
    }

    // 2. new_item_id allocation
    let item_ids = context.database_record_ids.get("items");
    let next_item_id = item_ids
        .and_then(|ids| ids.iter().next_back().copied())
        .unwrap_or(0)
        .checked_add(1);
    match creation.get("new_item_id").and_then(Value::as_u64) {
        Some(raw_id) if raw_id > 0 && raw_id <= u64::from(MAX_ITEM_COUNT) => {
            let item_id = raw_id as u32;
            if item_ids.is_some_and(|ids| ids.contains(&item_id)) {
                errors.push(json!({
                    "code": "item_id_unavailable",
                    "field": "creation.new_item_id",
                    "id": item_id,
                    "message": "O ID de item proposto já está ocupado no snapshot autorizado.",
                }));
            } else if next_item_id != Some(item_id) {
                errors.push(json!({
                    "code": "item_id_not_next",
                    "field": "creation.new_item_id",
                    "id": item_id,
                    "next_item_id": next_item_id,
                    "message": "A criação experimental exige o próximo ID sequencial disponível no snapshot.",
                }));
            }
        }
        _ => {
            errors.push(json!({
                "code": "item_id_invalid",
                "field": "creation.new_item_id",
                "message": "new_item_id deve ser um inteiro entre 1 e 5000.",
            }));
        }
    }

    // 3. Encoding & text fields
    let encoding_req = creation
        .get("encoding")
        .and_then(Value::as_str)
        .unwrap_or("ascii");
    if let Some(name) = creation.get("name").and_then(Value::as_str) {
        if name.trim().is_empty() {
            errors.push(json!({
                "code": "item_name_empty",
                "field": "creation.name",
                "message": "O nome do item não pode ser vazio.",
            }));
        } else {
            match encode_item_text_bytes(
                name,
                encoding_req,
                effective_encoding,
                effective_encoding_source,
            ) {
                Ok(bytes) if bytes.len() > MAX_ITEM_NAME_BYTES => {
                    errors.push(json!({
                        "code": "item_name_too_long",
                        "field": "creation.name",
                        "max_bytes": MAX_ITEM_NAME_BYTES,
                        "message": "O nome do item excede o limite de 20 bytes.",
                    }));
                }
                Err(err) => {
                    errors.push(json!({
                        "code": err.code,
                        "field": "creation.name",
                        "message": err.message,
                    }));
                }
                Ok(_) => {}
            }
        }
    } else {
        errors.push(json!({
            "code": "item_name_missing",
            "field": "creation.name",
            "message": "O nome do item é obrigatório.",
        }));
    }

    if let Some(desc) = creation.get("description").and_then(Value::as_str) {
        match encode_item_text_bytes(
            desc,
            encoding_req,
            effective_encoding,
            effective_encoding_source,
        ) {
            Ok(bytes) if bytes.len() > MAX_ITEM_DESCRIPTION_BYTES => {
                errors.push(json!({
                    "code": "item_description_too_long",
                    "field": "creation.description",
                    "max_bytes": MAX_ITEM_DESCRIPTION_BYTES,
                    "message": "A descrição do item excede o limite de 50 bytes.",
                }));
            }
            Err(err) => {
                errors.push(json!({
                    "code": err.code,
                    "field": "creation.description",
                    "message": err.message,
                }));
            }
            Ok(_) => {}
        }
    }

    // 4. Price
    if let Some(price_val) = creation.get("price") {
        let valid_price = price_val
            .as_u64()
            .is_some_and(|p| p <= u64::from(MAX_ITEM_PRICE));
        if !valid_price {
            errors.push(json!({
                "code": "item_price_out_of_range",
                "field": "creation.price",
                "message": "price deve estar entre 0 e 999999.",
            }));
        }
    }

    // 5. Discriminated item_type validation
    let item_type = creation.get("item_type").and_then(Value::as_str);
    let references = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array);
    let mut expected_refs = BTreeSet::<(&str, u32)>::new();

    match item_type {
        Some("common") => {
            let allowed_keys = [
                "new_item_id",
                "item_type",
                "name",
                "description",
                "price",
                "encoding",
                "default_profile",
            ];
            for key in creation.keys() {
                if !allowed_keys.contains(&key.as_str()) {
                    errors.push(json!({
                        "code": "item_common_unexpected_field",
                        "field": format!("creation.{key}"),
                        "message": format!("O campo '{key}' não é permitido para item_type 'common'."),
                    }));
                }
            }
        }
        Some("medicine") => {
            let allowed_keys = [
                "new_item_id",
                "item_type",
                "name",
                "description",
                "price",
                "encoding",
                "default_profile",
                "uses",
                "entire_party",
                "recover_hp_rate",
                "recover_hp",
                "recover_sp_rate",
                "recover_sp",
                "occasion_field",
                "ko_only",
                "cured_state_ids",
                "usable_actor_ids",
                "usable_class_ids",
            ];
            for key in creation.keys() {
                if !allowed_keys.contains(&key.as_str()) {
                    errors.push(json!({
                        "code": "item_medicine_unexpected_field",
                        "field": format!("creation.{key}"),
                        "message": format!("O campo '{key}' não é permitido para item_type 'medicine'."),
                    }));
                }
            }

            if let Some(uses_val) = creation.get("uses")
                && !uses_val
                    .as_u64()
                    .is_some_and(|u| u <= u64::from(MAX_ITEM_USES))
            {
                errors.push(json!({
                    "code": "item_uses_out_of_range",
                    "field": "creation.uses",
                    "message": "uses deve estar entre 0 (infinito) e 5.",
                }));
            }

            let check_u64_range =
                |field: &str, max: u64, code: &str, errors: &mut Vec<Value>| -> u64 {
                    match creation.get(field) {
                        None => 0,
                        Some(v) => match v.as_u64() {
                            Some(n) if n <= max => n,
                            _ => {
                                errors.push(json!({
                                    "code": code,
                                    "field": format!("creation.{field}"),
                                    "message": format!("{field} deve estar entre 0 e {max}."),
                                }));
                                0
                            }
                        },
                    }
                };

            let hp = check_u64_range(
                "recover_hp",
                u64::from(MAX_ITEM_RECOVER_HP),
                "item_recover_hp_out_of_range",
                &mut errors,
            );
            let hp_rate = check_u64_range(
                "recover_hp_rate",
                u64::from(MAX_ITEM_RECOVER_HP_RATE),
                "item_recover_hp_rate_out_of_range",
                &mut errors,
            );
            let sp = check_u64_range(
                "recover_sp",
                u64::from(MAX_ITEM_RECOVER_SP),
                "item_recover_sp_out_of_range",
                &mut errors,
            );
            let sp_rate = check_u64_range(
                "recover_sp_rate",
                u64::from(MAX_ITEM_RECOVER_SP_RATE),
                "item_recover_sp_rate_out_of_range",
                &mut errors,
            );

            let mut validate_ref_array = |field: &str, category: &'static str| -> usize {
                let Some(val) = creation.get(field) else {
                    return 0;
                };
                if val.is_null() {
                    return 0;
                }
                let Some(arr) = val.as_array() else {
                    errors.push(json!({
                        "code": "item_reference_list_invalid",
                        "field": format!("creation.{field}"),
                        "message": format!("{field} deve ser uma lista de IDs positivos."),
                    }));
                    return 0;
                };
                let mut seen = BTreeSet::new();
                for entry in arr {
                    let Some(id) = entry.as_u64().and_then(|v| u32::try_from(v).ok()) else {
                        errors.push(json!({
                            "code": "item_reference_id_invalid",
                            "field": format!("creation.{field}"),
                            "message": format!("{field} contém um ID inválido."),
                        }));
                        continue;
                    };
                    if id == 0 || id > MAX_ITEM_COUNT {
                        errors.push(json!({
                            "code": "item_reference_id_invalid",
                            "field": format!("creation.{field}"),
                            "id": id,
                            "message": "IDs referenciados devem estar entre 1 e 5000.",
                        }));
                        continue;
                    }
                    if !seen.insert(id) {
                        errors.push(json!({
                            "code": "item_reference_duplicate",
                            "field": format!("creation.{field}"),
                            "id": id,
                            "message": format!("ID {id} duplicado em {field}."),
                        }));
                        continue;
                    }
                    let exists = if category == "actors" {
                        context.actor_ids.contains(&id)
                            || context
                                .database_record_ids
                                .get("actors")
                                .is_some_and(|ids| ids.contains(&id))
                    } else {
                        context
                            .database_record_ids
                            .get(category)
                            .is_some_and(|ids| ids.contains(&id))
                    };
                    if !exists {
                        errors.push(json!({
                            "code": "item_reference_not_found",
                            "field": format!("creation.{field}"),
                            "category": category,
                            "id": id,
                            "message": format!("O registro {category}:{id} não existe no snapshot autorizado."),
                        }));
                    } else {
                        expected_refs.insert((category, id));
                    }
                }
                arr.len()
            };

            let cured_count = validate_ref_array("cured_state_ids", "states");
            validate_ref_array("usable_actor_ids", "actors");
            validate_ref_array("usable_class_ids", "classes");

            if hp == 0 && hp_rate == 0 && sp == 0 && sp_rate == 0 && cured_count == 0 {
                errors.push(json!({
                    "code": "medicine_effect_missing",
                    "field": "creation",
                    "message": "Um item Medicine exige ao menos um efeito ativo (cura de HP, SP ou remoção de estado).",
                }));
            }
        }
        Some("weapon") => {
            let allowed_keys = [
                "new_item_id",
                "item_type",
                "name",
                "description",
                "price",
                "encoding",
                "default_profile",
                "atk",
                "def",
                "spi",
                "agi",
                "two_handed",
                "sp_cost",
                "hit",
                "critical_hit",
                "animation_id",
                "preemptive",
                "dual_attack",
                "attack_all",
                "ignore_evasion",
                "cursed",
                "use_skill",
                "skill_id",
                "state_chance",
                "state_ids",
                "attribute_ids",
                "usable_actor_ids",
                "usable_class_ids",
                "weapon_animation",
                "ranged_trajectory",
                "ranged_target",
            ];
            for key in creation.keys() {
                if !allowed_keys.contains(&key.as_str()) {
                    errors.push(json!({
                        "code": "item_weapon_unexpected_field",
                        "field": format!("creation.{key}"),
                        "message": format!("O campo '{key}' não é permitido para item_type 'weapon'."),
                    }));
                }
            }
            for stat_field in ["atk", "def", "spi", "agi"] {
                if let Some(val) = creation.get(stat_field)
                    && !val.as_i64().is_some_and(|v| {
                        (i64::from(MIN_EQUIPMENT_STAT)..=i64::from(MAX_EQUIPMENT_STAT)).contains(&v)
                    })
                {
                    errors.push(json!({
                        "code": format!("weapon_{stat_field}_out_of_range"),
                        "field": format!("creation.{stat_field}"),
                        "message": format!("{stat_field} deve estar entre -500 e 500."),
                    }));
                }
            }
            if let Some(sp_val) = creation.get("sp_cost")
                && !sp_val
                    .as_u64()
                    .is_some_and(|v| v <= u64::from(MAX_WEAPON_SP_COST))
            {
                errors.push(json!({
                    "code": "weapon_sp_cost_out_of_range",
                    "field": "creation.sp_cost",
                    "message": "sp_cost deve estar entre 0 e 999.",
                }));
            }
            for (field, code) in [
                ("hit", "weapon_hit_out_of_range"),
                ("critical_hit", "weapon_critical_hit_out_of_range"),
                ("state_chance", "weapon_state_chance_out_of_range"),
            ] {
                if let Some(val) = creation.get(field)
                    && !val
                        .as_u64()
                        .is_some_and(|v| v <= u64::from(MAX_PERCENT_RATE))
                {
                    errors.push(json!({
                        "code": code,
                        "field": format!("creation.{field}"),
                        "message": format!("{field} deve estar entre 0 e 100."),
                    }));
                }
            }
            if let Some(traj) = creation.get("ranged_trajectory")
                && !traj
                    .as_u64()
                    .is_some_and(|v| v <= u64::from(MAX_RANGED_TRAJECTORY))
            {
                errors.push(json!({
                    "code": "weapon_ranged_trajectory_invalid",
                    "field": "creation.ranged_trajectory",
                    "message": "ranged_trajectory deve ser 0 ou 1.",
                }));
            }
            if let Some(tgt) = creation.get("ranged_target")
                && !tgt
                    .as_u64()
                    .is_some_and(|v| v <= u64::from(MAX_RANGED_TARGET))
            {
                errors.push(json!({
                    "code": "weapon_ranged_target_invalid",
                    "field": "creation.ranged_target",
                    "message": "ranged_target deve estar entre 0 e 3.",
                }));
            }

            let anim_id = creation
                .get("animation_id")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(1);
            if anim_id == 0
                || !context
                    .database_record_ids
                    .get("animations")
                    .is_some_and(|ids| ids.contains(&anim_id))
            {
                errors.push(json!({
                    "code": "weapon_animation_not_found",
                    "field": "creation.animation_id",
                    "id": anim_id,
                    "message": "A animação selecionada não existe no snapshot autorizado.",
                }));
            } else {
                expected_refs.insert(("animations", anim_id));
            }

            if creation
                .get("use_skill")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                let skill_id = creation
                    .get("skill_id")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(0);
                if skill_id == 0
                    || !context
                        .database_record_ids
                        .get("skills")
                        .is_some_and(|ids| ids.contains(&skill_id))
                {
                    errors.push(json!({
                        "code": "weapon_skill_not_found",
                        "field": "creation.skill_id",
                        "id": skill_id,
                        "message": "A habilidade vinculada à arma não existe no snapshot autorizado.",
                    }));
                } else {
                    expected_refs.insert(("skills", skill_id));
                }
            }

            let mut validate_weapon_ref = |field: &str, category: &'static str| {
                let Some(val) = creation.get(field) else {
                    return;
                };
                let Some(arr) = val.as_array() else {
                    errors.push(json!({
                        "code": "item_reference_list_invalid",
                        "field": format!("creation.{field}"),
                        "message": format!("{field} deve ser uma lista de IDs positivos."),
                    }));
                    return;
                };
                let mut seen = BTreeSet::new();
                for entry in arr {
                    let Some(id) = entry.as_u64().and_then(|v| u32::try_from(v).ok()) else {
                        errors.push(json!({
                            "code": "item_reference_id_invalid",
                            "field": format!("creation.{field}"),
                            "message": format!("{field} contém um ID inválido."),
                        }));
                        continue;
                    };
                    if id == 0 || id > MAX_ITEM_COUNT {
                        errors.push(json!({
                            "code": "item_reference_id_invalid",
                            "field": format!("creation.{field}"),
                            "id": id,
                            "message": "IDs referenciados devem estar entre 1 e 5000.",
                        }));
                        continue;
                    }
                    if !seen.insert(id) {
                        errors.push(json!({
                            "code": "item_reference_duplicate",
                            "field": format!("creation.{field}"),
                            "id": id,
                            "message": format!("ID {id} duplicado em {field}."),
                        }));
                        continue;
                    }
                    let exists = if category == "actors" {
                        context.actor_ids.contains(&id)
                    } else {
                        context
                            .database_record_ids
                            .get(category)
                            .is_some_and(|ids| ids.contains(&id))
                    };
                    if !exists {
                        errors.push(json!({
                            "code": "item_reference_not_found",
                            "field": format!("creation.{field}"),
                            "category": category,
                            "id": id,
                            "message": format!("O registro {category}:{id} não existe no snapshot autorizado."),
                        }));
                    } else {
                        expected_refs.insert((category, id));
                    }
                }
            };

            validate_weapon_ref("state_ids", "states");
            validate_weapon_ref("usable_actor_ids", "actors");
            validate_weapon_ref("usable_class_ids", "classes");

            if let Some(attr_val) = creation.get("attribute_ids") {
                if let Some(arr) = attr_val.as_array() {
                    let mut seen = BTreeSet::new();
                    for entry in arr {
                        let Some(id) = entry.as_u64().and_then(|v| u32::try_from(v).ok()) else {
                            errors.push(json!({
                                "code": "item_reference_id_invalid",
                                "field": "creation.attribute_ids",
                                "message": "attribute_ids contém um ID inválido.",
                            }));
                            continue;
                        };
                        if id == 0 || id > MAX_ITEM_COUNT || !seen.insert(id) {
                            errors.push(json!({
                                "code": "item_attribute_id_invalid",
                                "field": "creation.attribute_ids",
                                "id": id,
                                "message": "attribute_ids deve conter IDs únicos entre 1 e 5000.",
                            }));
                        }
                    }
                } else {
                    errors.push(json!({
                        "code": "item_reference_list_invalid",
                        "field": "creation.attribute_ids",
                        "message": "attribute_ids deve ser uma lista de IDs positivos.",
                    }));
                }
            }
        }
        Some(slot @ ("shield" | "armor" | "helmet" | "accessory")) => {
            validate_protective_equipment_creation(
                context,
                creation,
                slot,
                &mut expected_refs,
                &mut errors,
            );
        }
        Some("book") => {
            validate_book_or_special_creation(
                "book",
                context,
                creation,
                &mut expected_refs,
                &mut errors,
            );
        }
        Some("special") => {
            validate_book_or_special_creation(
                "special",
                context,
                creation,
                &mut expected_refs,
                &mut errors,
            );
        }
        Some("switch") => {
            validate_switch_creation(context, creation, &mut expected_refs, &mut errors);
        }
        Some("material") => {
            validate_material_creation(context, creation, &mut expected_refs, &mut errors);
        }
        Some(other) => {
            errors.push(json!({
                "code": "item_type_unsupported",
                "field": "creation.item_type",
                "item_type": other,
                "message": format!("item_type '{other}' não é suportado na subfase R10.08-D (permitidos: 'common', 'medicine', 'weapon', 'shield', 'armor', 'helmet', 'accessory', 'book', 'material', 'special', 'switch')."),
            }));
        }
        None => {
            errors.push(json!({
                "code": "item_type_missing",
                "field": "creation.item_type",
                "message": "creation.item_type é obrigatório.",
            }));
        }
    }

    // 6. Cross-check database_references against expected_refs
    if let Some(items) = references {
        let mut observed = BTreeSet::new();
        for item in items {
            let cat = item.get("category").and_then(Value::as_str);
            let id = item
                .get("id")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok());
            match (cat, id) {
                (Some(c), Some(i)) => {
                    if !observed.insert((c, i)) {
                        errors.push(json!({
                            "code": "item_database_reference_duplicate",
                            "field": "database_references",
                            "category": c,
                            "id": i,
                            "message": "Referência duplicada em database_references.",
                        }));
                    }
                }
                _ => {
                    errors.push(json!({
                        "code": "item_database_reference_invalid",
                        "field": "database_references",
                        "message": "Entrada inválida em database_references.",
                    }));
                }
            }
        }
        if observed != expected_refs {
            errors.push(json!({
                "code": "item_database_references_mismatch",
                "field": "database_references",
                "message": "database_references deve corresponder exatamente aos IDs de states, actors e classes selecionados no item.",
            }));
        }
    } else if !expected_refs.is_empty() {
        errors.push(json!({
            "code": "item_database_references_missing",
            "field": "database_references",
            "message": "database_references deve listar todos os estados, atores e classes referenciados.",
        }));
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_context() -> ProposalContextIndex {
        let mut db_ids = BTreeMap::new();
        db_ids.insert("items".to_owned(), [1, 2].into_iter().collect());
        db_ids.insert("states".to_owned(), [1, 2].into_iter().collect());
        db_ids.insert("actors".to_owned(), [1].into_iter().collect());
        db_ids.insert("classes".to_owned(), [1].into_iter().collect());
        ProposalContextIndex {
            status: "ok".to_owned(),
            diagnostics: Vec::new(),
            maps: BTreeMap::new(),
            switch_ids: BTreeSet::new(),
            variable_ids: BTreeSet::new(),
            actor_ids: [1].into_iter().collect(),
            database_record_ids: db_ids,
            equipment_types: BTreeMap::new(),
            equipment_permissions: BTreeMap::new(),
            events: Vec::new(),
            asset_values: BTreeSet::new(),
            lcf_files: BTreeSet::new(),
        }
    }

    #[test]
    fn validate_item_creation_accepts_valid_common_and_medicine() {
        let ctx = sample_context();
        let common = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "common",
                    "name": "Rusty Gate Key",
                    "description": "Opens the gate",
                    "price": 0,
                    "encoding": "ascii",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        assert!(validate_item_creation(&ctx, &common, None, "none").is_empty());

        let medicine = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "medicine",
                    "name": "Sunleaf Tonic",
                    "description": "Heals 80 HP and cures Poison",
                    "price": 120,
                    "encoding": "ascii",
                    "uses": 1,
                    "recover_hp": 80,
                    "occasion_field": true,
                    "cured_state_ids": [2],
                    "default_profile": ITEM_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "states", "id": 2}
                ]
            }
        });
        assert!(validate_item_creation(&ctx, &medicine, None, "none").is_empty());
    }

    #[test]
    fn validate_item_creation_collects_multiple_errors_and_checks_encoding() {
        let ctx = sample_context();
        let invalid = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 2,
                    "item_type": "medicine",
                    "name": "",
                    "price": 1_000_000,
                    "uses": 9,
                    "cured_state_ids": [99],
                    "default_profile": "wrong"
                }
            }
        });
        let errors = validate_item_creation(&ctx, &invalid, None, "none");
        let codes: BTreeSet<&str> = errors
            .iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str))
            .collect();
        assert!(codes.contains("item_default_profile_invalid"));
        assert!(codes.contains("item_id_unavailable"));
        assert!(codes.contains("item_name_empty"));
        assert!(codes.contains("item_price_out_of_range"));
        assert!(codes.contains("item_uses_out_of_range"));
        assert!(codes.contains("item_reference_not_found"));

        let non_ascii = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "common",
                    "name": "Chave Dourada",
                    "description": "Abre o portão",
                    "encoding": "windows-1252",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let enc_err = validate_item_creation(&ctx, &non_ascii, None, "none");
        assert_eq!(
            enc_err[0].get("code").and_then(Value::as_str),
            Some("project_encoding_unverified")
        );
        assert!(
            validate_item_creation(
                &ctx,
                &non_ascii,
                Some("windows-1252"),
                "editor_runtime_evidence"
            )
            .is_empty()
        );
    }

    #[test]
    fn validate_item_creation_rejects_unsupported_item_type_and_medicine_without_effect() {
        let ctx = sample_context();
        let unknown_item = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "relic",
                    "name": "Magic Beacon",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let err = validate_item_creation(&ctx, &unknown_item, None, "none");
        assert!(
            err.iter()
                .any(|e| e.get("code").and_then(Value::as_str) == Some("item_type_unsupported"))
        );

        let no_effect = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "medicine",
                    "name": "Water",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let err2 = validate_item_creation(&ctx, &no_effect, None, "none");
        assert!(
            err2.iter()
                .any(|e| e.get("code").and_then(Value::as_str) == Some("medicine_effect_missing"))
        );
    }

    #[test]
    fn validate_item_creation_accepts_valid_weapon_and_rejects_multi_errors() {
        let mut ctx = sample_context();
        ctx.database_record_ids
            .insert("animations".to_owned(), [1, 3].into_iter().collect());
        ctx.database_record_ids
            .insert("skills".to_owned(), [1].into_iter().collect());

        let valid_weapon = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "weapon",
                    "name": "Steel Saber",
                    "description": "Balanced blade (-3 DEF)",
                    "price": 320,
                    "encoding": "ascii",
                    "atk": 18,
                    "def": -3,
                    "agi": 4,
                    "two_handed": false,
                    "hit": 95,
                    "critical_hit": 10,
                    "animation_id": 3,
                    "usable_actor_ids": [1],
                    "usable_class_ids": [1],
                    "state_chance": 20,
                    "state_ids": [2],
                    "default_profile": ITEM_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "animations", "id": 3},
                    {"category": "actors", "id": 1},
                    {"category": "classes", "id": 1},
                    {"category": "states", "id": 2}
                ]
            }
        });
        assert!(validate_item_creation(&ctx, &valid_weapon, None, "none").is_empty());

        let bad_weapon = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "weapon",
                    "name": "Broken Blade",
                    "atk": 501,
                    "def": -501,
                    "sp_cost": 1000,
                    "hit": 101,
                    "animation_id": 999,
                    "use_skill": true,
                    "skill_id": 999,
                    "usable_actor_ids": [99],
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let errs = validate_item_creation(&ctx, &bad_weapon, None, "none");
        let codes: BTreeSet<&str> = errs
            .iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str))
            .collect();
        assert!(codes.contains("weapon_atk_out_of_range"));
        assert!(codes.contains("weapon_def_out_of_range"));
        assert!(codes.contains("weapon_sp_cost_out_of_range"));
        assert!(codes.contains("weapon_hit_out_of_range"));
        assert!(codes.contains("weapon_animation_not_found"));
        assert!(codes.contains("weapon_skill_not_found"));
        assert!(codes.contains("item_reference_not_found"));
    }

    #[test]
    fn validate_item_creation_protective_boundaries_and_invalid_references() {
        let mut ctx = sample_context();
        ctx.database_record_ids
            .insert("skills".to_owned(), BTreeSet::from([1]));

        // Valid boundaries: -500, -1, 0, 1, 500 across all 4 protective slots
        for (item_type, atk, def, spi, agi) in [
            ("shield", -500, 500, -1, 1),
            ("armor", 0, 500, -500, 0),
            ("helmet", 1, -1, 500, -500),
            ("accessory", 500, -500, 0, 1),
        ] {
            let valid = json!({
                "kind": "item",
                "proposal": {
                    "action": "create",
                    "creation": {
                        "new_item_id": 3,
                        "item_type": item_type,
                        "name": "Boundary Gear",
                        "description": "Valid boundaries",
                        "price": 100,
                        "encoding": "ascii",
                        "atk": atk,
                        "def": def,
                        "spi": spi,
                        "agi": agi,
                        "prevent_critical": true,
                        "raise_evasion": true,
                        "half_sp_cost": true,
                        "no_terrain_damage": true,
                        "cursed": true,
                        "use_skill": true,
                        "skill_id": 1,
                        "state_chance": 100,
                        "reverse_state_effect": true,
                        "state_ids": [2],
                        "attribute_ids": [1, 2],
                        "usable_actor_ids": [1],
                        "usable_class_ids": [1],
                        "default_profile": ITEM_DEFAULT_PROFILE
                    },
                    "database_references": [
                        {"category": "skills", "id": 1},
                        {"category": "states", "id": 2},
                        {"category": "actors", "id": 1},
                        {"category": "classes", "id": 1}
                    ]
                }
            });
            let errs = validate_item_creation(&ctx, &valid, None, "none");
            assert!(
                errs.is_empty(),
                "expected no errors for {item_type}: {errs:?}"
            );
        }

        // Out-of-range boundaries (-501, 501) and invalid IDs across all reference lists
        for bad_stat in [-501, 501] {
            let bad = json!({
                "kind": "item",
                "proposal": {
                    "action": "create",
                    "creation": {
                        "new_item_id": 3,
                        "item_type": "accessory",
                        "name": "Invalid Gear",
                        "atk": bad_stat,
                        "def": bad_stat,
                        "spi": bad_stat,
                        "agi": bad_stat,
                        "state_chance": 101,
                        "use_skill": true,
                        "skill_id": 999,
                        "usable_actor_ids": [999],
                        "usable_class_ids": [999],
                        "state_ids": [999],
                        "attribute_ids": [0, 5001],
                        "default_profile": ITEM_DEFAULT_PROFILE
                    }
                }
            });
            let errs = validate_item_creation(&ctx, &bad, None, "none");
            let codes: BTreeSet<&str> = errs
                .iter()
                .filter_map(|e| e.get("code").and_then(Value::as_str))
                .collect();
            assert!(codes.contains("equipment_atk_out_of_range"));
            assert!(codes.contains("equipment_def_out_of_range"));
            assert!(codes.contains("equipment_spi_out_of_range"));
            assert!(codes.contains("equipment_agi_out_of_range"));
            assert!(codes.contains("equipment_state_chance_out_of_range"));
            assert!(codes.contains("equipment_skill_not_found"));
            assert!(codes.contains("item_reference_not_found"));
            assert!(codes.contains("item_attribute_id_invalid"));
        }
    }

    #[test]
    fn validate_item_creation_book_and_material_positive_negative_and_boundaries() {
        let mut ctx = sample_context();
        ctx.database_record_ids
            .insert("skills".to_owned(), BTreeSet::from([1, 7]));

        let valid_book = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "book",
                    "name": "Tome of Shock",
                    "description": "Teaches Shock",
                    "price": 250,
                    "encoding": "ascii",
                    "uses": 0,
                    "skill_id": 7,
                    "usable_actor_ids": [1],
                    "usable_class_ids": [1],
                    "default_profile": ITEM_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "skills", "id": 7},
                    {"category": "actors", "id": 1},
                    {"category": "classes", "id": 1}
                ]
            }
        });
        assert!(validate_item_creation(&ctx, &valid_book, None, "none").is_empty());

        let bad_book = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "book",
                    "name": "Broken Book",
                    "uses": 6,
                    "skill_id": 999,
                    "usable_actor_ids": [999],
                    "usable_class_ids": [999],
                    "atk": 10,
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let book_codes: BTreeSet<String> = validate_item_creation(&ctx, &bad_book, None, "none")
            .into_iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str).map(str::to_owned))
            .collect();
        assert!(book_codes.contains("book_uses_out_of_range"));
        assert!(book_codes.contains("book_skill_not_found"));
        assert!(book_codes.contains("item_book_unexpected_field"));
        assert!(book_codes.contains("item_reference_not_found"));

        let valid_material = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "material",
                    "name": "Boundary Tonic",
                    "description": "Permanent boosts",
                    "price": 500,
                    "encoding": "ascii",
                    "uses": 5,
                    "max_hp_points": 500,
                    "max_sp_points": -500,
                    "atk_points2": 50,
                    "def_points2": -50,
                    "spi_points2": 1,
                    "agi_points2": -1,
                    "usable_actor_ids": [1],
                    "default_profile": ITEM_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "actors", "id": 1}
                ]
            }
        });
        assert!(validate_item_creation(&ctx, &valid_material, None, "none").is_empty());

        let zero_material = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "material",
                    "name": "Empty Tonic",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let zero_codes: BTreeSet<String> =
            validate_item_creation(&ctx, &zero_material, None, "none")
                .into_iter()
                .filter_map(|e| e.get("code").and_then(Value::as_str).map(str::to_owned))
                .collect();
        assert!(zero_codes.contains("material_effect_missing"));

        for (hp_sp, stat2) in [(-501, -51), (501, 51)] {
            let bad_material = json!({
                "kind": "item",
                "proposal": {
                    "action": "create",
                    "creation": {
                        "new_item_id": 3,
                        "item_type": "material",
                        "name": "OutOfRange",
                        "uses": 6,
                        "max_hp_points": hp_sp,
                        "max_sp_points": hp_sp,
                        "atk_points2": stat2,
                        "def_points2": stat2,
                        "spi_points2": stat2,
                        "agi_points2": stat2,
                        "usable_actor_ids": [999],
                        "default_profile": ITEM_DEFAULT_PROFILE
                    }
                }
            });
            let mat_codes: BTreeSet<String> =
                validate_item_creation(&ctx, &bad_material, None, "none")
                    .into_iter()
                    .filter_map(|e| e.get("code").and_then(Value::as_str).map(str::to_owned))
                    .collect();
            assert!(mat_codes.contains("material_uses_out_of_range"));
            assert!(mat_codes.contains("material_max_hp_out_of_range"));
            assert!(mat_codes.contains("material_max_sp_out_of_range"));
            assert!(mat_codes.contains("material_atk_out_of_range"));
            assert!(mat_codes.contains("material_def_out_of_range"));
            assert!(mat_codes.contains("material_spi_out_of_range"));
            assert!(mat_codes.contains("material_agi_out_of_range"));
            assert!(mat_codes.contains("item_reference_not_found"));
        }
    }

    #[test]
    fn validates_special_item_positive_and_negative_rules() {
        let mut ctx = sample_context();
        ctx.database_record_ids
            .insert("skills".into(), BTreeSet::from([1]));
        ctx.database_record_ids
            .insert("actors".into(), BTreeSet::from([1]));
        ctx.database_record_ids
            .insert("classes".into(), BTreeSet::from([1]));

        let valid_special = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "special",
                    "name": "Fire Scroll",
                    "description": "Casts skill",
                    "price": 120,
                    "encoding": "ascii",
                    "uses": 1,
                    "using_message": 1,
                    "skill_id": 1,
                    "usable_actor_ids": [1],
                    "usable_class_ids": [1],
                    "default_profile": ITEM_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "skills", "id": 1},
                    {"category": "actors", "id": 1},
                    {"category": "classes", "id": 1}
                ]
            }
        });
        assert!(validate_item_creation(&ctx, &valid_special, None, "none").is_empty());

        let bad_special = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "special",
                    "name": "Broken Scroll",
                    "uses": 6,
                    "using_message": 2,
                    "skill_id": 999,
                    "usable_actor_ids": [999],
                    "atk": 5,
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let special_codes: BTreeSet<String> =
            validate_item_creation(&ctx, &bad_special, None, "none")
                .into_iter()
                .filter_map(|e| e.get("code").and_then(Value::as_str).map(str::to_owned))
                .collect();
        assert!(special_codes.contains("special_uses_out_of_range"));
        assert!(special_codes.contains("special_using_message_out_of_range"));
        assert!(special_codes.contains("special_skill_not_found"));
        assert!(special_codes.contains("item_special_unexpected_field"));
        assert!(special_codes.contains("item_reference_not_found"));
    }

    #[test]
    fn validates_switch_item_positive_and_negative_rules() {
        let mut ctx = sample_context();
        ctx.database_record_ids
            .insert("switches".into(), BTreeSet::from([1, 2]));

        let valid_switch = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "switch",
                    "name": "Signal Flare",
                    "description": "Toggles switch 1",
                    "price": 100,
                    "encoding": "ascii",
                    "uses": 1,
                    "switch_id": 1,
                    "occasion_field": true,
                    "occasion_battle": false,
                    "default_profile": ITEM_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "switches", "id": 1}
                ]
            }
        });
        assert!(validate_item_creation(&ctx, &valid_switch, None, "none").is_empty());

        let bad_switch = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "switch",
                    "name": "Broken Switch",
                    "uses": 6,
                    "switch_id": 999,
                    "occasion_field": false,
                    "occasion_battle": false,
                    "atk": 5,
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let sw_codes: BTreeSet<String> = validate_item_creation(&ctx, &bad_switch, None, "none")
            .into_iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str).map(str::to_owned))
            .collect();
        assert!(sw_codes.contains("switch_uses_out_of_range"));
        assert!(sw_codes.contains("switch_not_found"));
        assert!(sw_codes.contains("switch_occasion_missing"));
        assert!(sw_codes.contains("item_switch_unexpected_field"));

        let missing_ref_switch = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "switch",
                    "name": "Missing Ref",
                    "switch_id": 1,
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let missing_codes: BTreeSet<String> =
            validate_item_creation(&ctx, &missing_ref_switch, None, "none")
                .into_iter()
                .filter_map(|e| e.get("code").and_then(Value::as_str).map(str::to_owned))
                .collect();
        assert!(missing_codes.contains("item_database_references_missing"));
    }
}
