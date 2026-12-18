use super::super::{ChangeSetError, error};
use super::item::encode_item_text_bytes;
use crate::ProposalContextIndex;
use crate::lcf_lossless::{
    MAX_STATE_COUNT, MAX_STATE_MESSAGE_BYTES, MAX_STATE_NAME_BYTES, NewDatabaseState,
    STATE_DEFAULT_PROFILE,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn default_state_color() -> u8 {
    6
}
fn default_state_priority() -> u8 {
    50
}
fn default_a_rate() -> u8 {
    100
}
fn default_b_rate() -> u8 {
    80
}
fn default_c_rate() -> u8 {
    60
}
fn default_d_rate() -> u8 {
    30
}
fn default_reduce_hit_ratio() -> u8 {
    100
}
fn default_battler_animation_id() -> u32 {
    100
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateStateOperation {
    pub new_state_id: u32,
    pub name: String,
    pub encoding: String,
    #[serde(default)]
    pub state_type: u8,
    #[serde(default = "default_state_color")]
    pub color: u8,
    #[serde(default = "default_state_priority")]
    pub priority: u8,
    #[serde(default)]
    pub restriction: u8,
    #[serde(default = "default_a_rate")]
    pub a_rate: u8,
    #[serde(default = "default_b_rate")]
    pub b_rate: u8,
    #[serde(default = "default_c_rate")]
    pub c_rate: u8,
    #[serde(default = "default_d_rate")]
    pub d_rate: u8,
    #[serde(default)]
    pub e_rate: u8,
    #[serde(default)]
    pub hold_turn: u16,
    #[serde(default)]
    pub auto_release_prob: u8,
    #[serde(default)]
    pub release_by_damage: u8,
    #[serde(default)]
    pub affect_type: u8,
    #[serde(default)]
    pub affect_attack: bool,
    #[serde(default)]
    pub affect_defense: bool,
    #[serde(default)]
    pub affect_spirit: bool,
    #[serde(default)]
    pub affect_agility: bool,
    #[serde(default = "default_reduce_hit_ratio")]
    pub reduce_hit_ratio: u8,
    #[serde(default)]
    pub avoid_attacks: bool,
    #[serde(default)]
    pub reflect_magic: bool,
    #[serde(default)]
    pub cursed: bool,
    #[serde(default = "default_battler_animation_id")]
    pub battler_animation_id: u32,
    #[serde(default)]
    pub restrict_skill: bool,
    #[serde(default)]
    pub restrict_skill_level: u8,
    #[serde(default)]
    pub restrict_magic: bool,
    #[serde(default)]
    pub restrict_magic_level: u8,
    #[serde(default)]
    pub hp_change_type: u8,
    #[serde(default)]
    pub sp_change_type: u8,
    #[serde(default)]
    pub message_actor: String,
    #[serde(default)]
    pub message_enemy: String,
    #[serde(default)]
    pub message_already: String,
    #[serde(default)]
    pub message_affected: String,
    #[serde(default)]
    pub message_recovery: String,
    #[serde(default)]
    pub hp_change_max: u8,
    #[serde(default)]
    pub hp_change_val: u16,
    #[serde(default)]
    pub hp_change_map_steps: u8,
    #[serde(default)]
    pub hp_change_map_val: u16,
    #[serde(default)]
    pub sp_change_max: u8,
    #[serde(default)]
    pub sp_change_val: u16,
    #[serde(default)]
    pub sp_change_map_steps: u8,
    #[serde(default)]
    pub sp_change_map_val: u16,
}

pub fn parse_create_state_operation(val: &Value) -> Result<CreateStateOperation, ChangeSetError> {
    let obj = val.as_object().ok_or_else(|| {
        error(
            "operation_invalid",
            "Expected a JSON object for database.state.create.",
        )
    })?;
    if obj.get("operation").and_then(Value::as_str) != Some("database.state.create") {
        return Err(error(
            "operation_unsupported",
            "Expected a database.state.create operation.",
        ));
    }
    let mut cleaned = serde_json::Map::new();
    for (k, v) in obj {
        if matches!(
            k.as_str(),
            "operation" | "existing_state_count" | "preservation_verified" | "default_profile"
        ) {
            continue;
        }
        cleaned.insert(k.clone(), v.clone());
    }
    serde_json::from_value::<CreateStateOperation>(Value::Object(cleaned)).map_err(|_| {
        error(
            "operation_invalid",
            "Invalid database.state.create payload.",
        )
    })
}

pub fn build_new_database_state<'a>(
    op: &'a CreateStateOperation,
    name_bytes: &'a [u8],
    message_actor: &'a [u8],
    message_enemy: &'a [u8],
    message_already: &'a [u8],
    message_affected: &'a [u8],
    message_recovery: &'a [u8],
) -> NewDatabaseState<'a> {
    NewDatabaseState {
        id: op.new_state_id,
        name: name_bytes,
        state_type: op.state_type,
        color: op.color,
        priority: op.priority,
        restriction: op.restriction,
        a_rate: op.a_rate,
        b_rate: op.b_rate,
        c_rate: op.c_rate,
        d_rate: op.d_rate,
        e_rate: op.e_rate,
        hold_turn: op.hold_turn,
        auto_release_prob: op.auto_release_prob,
        release_by_damage: op.release_by_damage,
        affect_type: op.affect_type,
        affect_attack: op.affect_attack,
        affect_defense: op.affect_defense,
        affect_spirit: op.affect_spirit,
        affect_agility: op.affect_agility,
        reduce_hit_ratio: op.reduce_hit_ratio,
        avoid_attacks: op.avoid_attacks,
        reflect_magic: op.reflect_magic,
        cursed: op.cursed,
        battler_animation_id: op.battler_animation_id,
        restrict_skill: op.restrict_skill,
        restrict_skill_level: op.restrict_skill_level,
        restrict_magic: op.restrict_magic,
        restrict_magic_level: op.restrict_magic_level,
        hp_change_type: op.hp_change_type,
        sp_change_type: op.sp_change_type,
        message_actor,
        message_enemy,
        message_already,
        message_affected,
        message_recovery,
        hp_change_max: op.hp_change_max,
        hp_change_val: op.hp_change_val,
        hp_change_map_steps: op.hp_change_map_steps,
        hp_change_map_val: op.hp_change_map_val,
        sp_change_max: op.sp_change_max,
        sp_change_val: op.sp_change_val,
        sp_change_map_steps: op.sp_change_map_steps,
        sp_change_map_val: op.sp_change_map_val,
    }
}

pub(crate) fn validate_state_creation_linkage(
    proposal: &Value,
    op: &CreateStateOperation,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("state")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'state' and action 'create' for database.state.create.",
        ));
    }
    let Some(creation) = proposal
        .pointer("/proposal/creation")
        .and_then(Value::as_object)
    else {
        return Err(error(
            "proposal_operation_mismatch",
            "The state proposal must contain a typed creation object.",
        ));
    };

    let matches_u64 = |field: &str, default_val: u64, actual: u64| {
        creation
            .get(field)
            .and_then(Value::as_u64)
            .unwrap_or(default_val)
            == actual
    };
    let matches_bool = |field: &str, actual: bool| {
        creation
            .get(field)
            .and_then(Value::as_bool)
            .unwrap_or(false)
            == actual
    };
    let matches_str = |field: &str, actual: &str| {
        creation.get(field).and_then(Value::as_str).unwrap_or("") == actual
    };

    let fields_ok = creation.get("new_state_id").and_then(Value::as_u64)
        == Some(u64::from(op.new_state_id))
        && creation.get("name").and_then(Value::as_str) == Some(op.name.as_str())
        && creation.get("encoding").and_then(Value::as_str) == Some(op.encoding.as_str())
        && creation.get("default_profile").and_then(Value::as_str) == Some(STATE_DEFAULT_PROFILE)
        && matches_u64("state_type", 0, u64::from(op.state_type))
        && matches_u64("color", 6, u64::from(op.color))
        && matches_u64("priority", 50, u64::from(op.priority))
        && matches_u64("restriction", 0, u64::from(op.restriction))
        && matches_u64("a_rate", 100, u64::from(op.a_rate))
        && matches_u64("b_rate", 80, u64::from(op.b_rate))
        && matches_u64("c_rate", 60, u64::from(op.c_rate))
        && matches_u64("d_rate", 30, u64::from(op.d_rate))
        && matches_u64("e_rate", 0, u64::from(op.e_rate))
        && matches_u64("hold_turn", 0, u64::from(op.hold_turn))
        && matches_u64("auto_release_prob", 0, u64::from(op.auto_release_prob))
        && matches_u64("release_by_damage", 0, u64::from(op.release_by_damage))
        && matches_u64("affect_type", 0, u64::from(op.affect_type))
        && matches_bool("affect_attack", op.affect_attack)
        && matches_bool("affect_defense", op.affect_defense)
        && matches_bool("affect_spirit", op.affect_spirit)
        && matches_bool("affect_agility", op.affect_agility)
        && matches_u64("reduce_hit_ratio", 100, u64::from(op.reduce_hit_ratio))
        && matches_bool("avoid_attacks", op.avoid_attacks)
        && matches_bool("reflect_magic", op.reflect_magic)
        && matches_bool("cursed", op.cursed)
        && matches_u64(
            "battler_animation_id",
            100,
            u64::from(op.battler_animation_id),
        )
        && matches_bool("restrict_skill", op.restrict_skill)
        && matches_u64(
            "restrict_skill_level",
            0,
            u64::from(op.restrict_skill_level),
        )
        && matches_bool("restrict_magic", op.restrict_magic)
        && matches_u64(
            "restrict_magic_level",
            0,
            u64::from(op.restrict_magic_level),
        )
        && matches_u64("hp_change_type", 0, u64::from(op.hp_change_type))
        && matches_u64("sp_change_type", 0, u64::from(op.sp_change_type))
        && matches_str("message_actor", &op.message_actor)
        && matches_str("message_enemy", &op.message_enemy)
        && matches_str("message_already", &op.message_already)
        && matches_str("message_affected", &op.message_affected)
        && matches_str("message_recovery", &op.message_recovery)
        && matches_u64("hp_change_max", 0, u64::from(op.hp_change_max))
        && matches_u64("hp_change_val", 0, u64::from(op.hp_change_val))
        && matches_u64("hp_change_map_steps", 0, u64::from(op.hp_change_map_steps))
        && matches_u64("hp_change_map_val", 0, u64::from(op.hp_change_map_val))
        && matches_u64("sp_change_max", 0, u64::from(op.sp_change_max))
        && matches_u64("sp_change_val", 0, u64::from(op.sp_change_val))
        && matches_u64("sp_change_map_steps", 0, u64::from(op.sp_change_map_steps))
        && matches_u64("sp_change_map_val", 0, u64::from(op.sp_change_map_val));

    if !fields_ok {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet state fields must match the reviewed state proposal.",
        ));
    }

    let mut expected_refs = BTreeSet::new();
    if op.battler_animation_id != 100 {
        expected_refs.insert(("battler_animations", op.battler_animation_id));
    }
    let refs = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array);
    let actual_refs: BTreeSet<(&str, u32)> = refs
        .map(|items| {
            items
                .iter()
                .filter_map(|r| {
                    let cat = r.get("category").and_then(Value::as_str)?;
                    let id = r
                        .get("id")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok())?;
                    Some((cat, id))
                })
                .collect()
        })
        .unwrap_or_default();
    if actual_refs != expected_refs || refs.map_or(0, Vec::len) != expected_refs.len() {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet state database_references must match the reviewed state proposal.",
        ));
    }
    Ok(())
}

/// Canonical single-source multi-error validator for `kind: "state"` (`R10.09`).
pub fn validate_state_creation(
    context: &ProposalContextIndex,
    proposal: &Value,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Vec<Value> {
    let mut errors = Vec::new();
    let Some(inner) = proposal.get("proposal").and_then(Value::as_object) else {
        errors.push(json!({
            "code": "state_proposal_missing",
            "field": "proposal",
            "message": "A proposta de estado deve conter o objeto 'proposal'.",
        }));
        return errors;
    };
    if inner.get("action").and_then(Value::as_str) != Some("create") {
        errors.push(json!({
            "code": "state_action_unsupported",
            "field": "proposal.action",
            "message": "A ação da proposta de estado deve ser 'create'.",
        }));
    }
    let Some(creation) = inner.get("creation").and_then(Value::as_object) else {
        errors.push(json!({
            "code": "state_creation_missing",
            "field": "proposal.creation",
            "message": "O objeto 'proposal.creation' é obrigatório para criação de estado.",
        }));
        return errors;
    };

    if creation.get("default_profile").and_then(Value::as_str) != Some(STATE_DEFAULT_PROFILE) {
        errors.push(json!({
            "code": "state_default_profile_invalid",
            "field": "creation.default_profile",
            "message": format!("default_profile deve ser '{STATE_DEFAULT_PROFILE}'."),
        }));
    }

    let existing_states = context.database_record_ids.get("states");
    let max_existing = existing_states
        .and_then(|ids| ids.iter().copied().max())
        .unwrap_or(0);
    let expected_next_id = max_existing + 1;
    match creation.get("new_state_id").and_then(Value::as_u64) {
        Some(id) if id > 1 && id <= u64::from(MAX_STATE_COUNT) => {
            let id_u32 = id as u32;
            if existing_states.is_some_and(|ids| ids.contains(&id_u32)) {
                errors.push(json!({
                    "code": "state_id_collision",
                    "field": "creation.new_state_id",
                    "id": id_u32,
                    "message": format!("O estado ID {id_u32} já existe no snapshot autorizado."),
                }));
            } else if max_existing > 0 && id_u32 != expected_next_id {
                errors.push(json!({
                    "code": "state_id_not_sequential",
                    "field": "creation.new_state_id",
                    "expected": expected_next_id,
                    "actual": id_u32,
                    "message": format!("new_state_id deve ser o próximo ID sequencial ({expected_next_id})."),
                }));
            }
        }
        _ => {
            errors.push(json!({
                "code": "state_id_out_of_range",
                "field": "creation.new_state_id",
                "message": "new_state_id deve estar entre 2 e 5000.",
            }));
        }
    }

    let encoding_req = creation
        .get("encoding")
        .and_then(Value::as_str)
        .unwrap_or("ascii");

    match creation.get("name").and_then(Value::as_str) {
        Some(name) if !name.trim().is_empty() => {
            match encode_item_text_bytes(
                name,
                encoding_req,
                effective_encoding,
                effective_encoding_source,
            ) {
                Ok(bytes) if bytes.len() > MAX_STATE_NAME_BYTES => {
                    errors.push(json!({
                        "code": "state_name_too_long",
                        "field": "creation.name",
                        "max_bytes": MAX_STATE_NAME_BYTES,
                        "message": "O nome do estado excede 20 bytes.",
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
        _ => {
            errors.push(json!({
                "code": "state_name_missing",
                "field": "creation.name",
                "message": "O nome do estado é obrigatório e não pode ser vazio.",
            }));
        }
    }

    for msg_field in [
        "message_actor",
        "message_enemy",
        "message_already",
        "message_affected",
        "message_recovery",
    ] {
        if let Some(msg) = creation.get(msg_field).and_then(Value::as_str) {
            match encode_item_text_bytes(
                msg,
                encoding_req,
                effective_encoding,
                effective_encoding_source,
            ) {
                Ok(bytes) if bytes.len() > MAX_STATE_MESSAGE_BYTES => {
                    errors.push(json!({
                        "code": "state_message_too_long",
                        "field": format!("creation.{msg_field}"),
                        "max_bytes": MAX_STATE_MESSAGE_BYTES,
                        "message": format!("{msg_field} excede 50 bytes."),
                    }));
                }
                Err(err) => {
                    errors.push(json!({
                        "code": err.code,
                        "field": format!("creation.{msg_field}"),
                        "message": err.message,
                    }));
                }
                Ok(_) => {}
            }
        }
    }

    for (field, code, min_v, max_v) in [
        ("state_type", "state_type_invalid", 0_u64, 1_u64),
        ("color", "state_color_out_of_range", 0, 19),
        ("priority", "state_priority_out_of_range", 1, 100),
        ("restriction", "state_restriction_invalid", 0, 3),
        ("a_rate", "state_rate_out_of_range", 0, 100),
        ("b_rate", "state_rate_out_of_range", 0, 100),
        ("c_rate", "state_rate_out_of_range", 0, 100),
        ("d_rate", "state_rate_out_of_range", 0, 100),
        ("e_rate", "state_rate_out_of_range", 0, 100),
        ("hold_turn", "state_hold_turn_out_of_range", 0, 999),
        ("auto_release_prob", "state_rate_out_of_range", 0, 100),
        ("release_by_damage", "state_rate_out_of_range", 0, 100),
        ("affect_type", "state_affect_type_invalid", 0, 2),
        ("reduce_hit_ratio", "state_rate_out_of_range", 0, 100),
        (
            "restrict_skill_level",
            "state_restrict_level_out_of_range",
            0,
            10,
        ),
        (
            "restrict_magic_level",
            "state_restrict_level_out_of_range",
            0,
            10,
        ),
        ("hp_change_type", "state_change_type_invalid", 0, 2),
        ("sp_change_type", "state_change_type_invalid", 0, 2),
        ("hp_change_max", "state_rate_out_of_range", 0, 100),
        ("hp_change_val", "state_change_val_out_of_range", 0, 999),
        ("hp_change_map_steps", "state_rate_out_of_range", 0, 100),
        ("hp_change_map_val", "state_change_val_out_of_range", 0, 999),
        ("sp_change_max", "state_rate_out_of_range", 0, 100),
        ("sp_change_val", "state_change_val_out_of_range", 0, 999),
        ("sp_change_map_steps", "state_rate_out_of_range", 0, 100),
        ("sp_change_map_val", "state_change_val_out_of_range", 0, 999),
    ] {
        if let Some(val) = creation.get(field)
            && !val.as_u64().is_some_and(|n| (min_v..=max_v).contains(&n))
        {
            errors.push(json!({
                "code": code,
                "field": format!("creation.{field}"),
                "message": format!("{field} deve estar entre {min_v} e {max_v}."),
            }));
        }
    }

    let mut expected_refs = BTreeSet::<(&str, u32)>::new();
    if let Some(anim_val) = creation.get("battler_animation_id") {
        let anim_id = anim_val
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(u32::MAX);
        if anim_id != 100 {
            if anim_id == 0
                || !context
                    .database_record_ids
                    .get("battler_animations")
                    .is_some_and(|ids| ids.contains(&anim_id))
            {
                errors.push(json!({
                    "code": "state_battler_animation_not_found",
                    "field": "creation.battler_animation_id",
                    "id": anim_id,
                    "message": "battler_animation_id deve ser 100 (padrão Status) ou existir em battler_animations.",
                }));
            } else {
                expected_refs.insert(("battler_animations", anim_id));
            }
        }
    }

    let refs = inner.get("database_references").and_then(Value::as_array);
    let actual_refs: BTreeSet<(&str, u32)> = refs
        .map(|items| {
            items
                .iter()
                .filter_map(|r| {
                    let cat = r.get("category").and_then(Value::as_str)?;
                    let id = r
                        .get("id")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok())?;
                    Some((cat, id))
                })
                .collect()
        })
        .unwrap_or_default();
    if actual_refs != expected_refs || refs.map_or(0, Vec::len) != expected_refs.len() {
        errors.push(json!({
            "code": "state_database_references_mismatch",
            "field": "database_references",
            "message": "database_references deve corresponder exatamente às referências externas selecionadas no estado.",
        }));
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_context() -> ProposalContextIndex {
        let mut db = BTreeMap::new();
        db.insert("states".to_owned(), BTreeSet::from([1, 2]));
        db.insert("battler_animations".to_owned(), BTreeSet::from([1, 4]));
        ProposalContextIndex {
            status: "ok".to_owned(),
            diagnostics: Vec::new(),
            maps: BTreeMap::new(),
            switch_ids: BTreeSet::new(),
            variable_ids: BTreeSet::new(),
            actor_ids: BTreeSet::new(),
            database_record_ids: db,
            equipment_types: BTreeMap::new(),
            equipment_permissions: BTreeMap::new(),
            events: Vec::new(),
            asset_values: BTreeSet::new(),
            lcf_files: BTreeSet::new(),
        }
    }

    #[test]
    fn validate_state_creation_accepts_valid_harmful_and_beneficial_states() {
        let ctx = sample_context();
        let harmful = json!({
            "kind": "state",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_state_id": 3,
                    "name": "Bleed",
                    "encoding": "ascii",
                    "state_type": 0,
                    "color": 5,
                    "priority": 60,
                    "restriction": 0,
                    "hold_turn": 3,
                    "auto_release_prob": 20,
                    "hp_change_type": 0,
                    "hp_change_val": 12,
                    "sp_change_type": 2,
                    "message_actor": " is bleeding!",
                    "message_enemy": " is bleeding!",
                    "message_recovery": " stopped bleeding.",
                    "default_profile": STATE_DEFAULT_PROFILE
                }
            }
        });
        assert!(validate_state_creation(&ctx, &harmful, None, "none").is_empty());

        let beneficial = json!({
            "kind": "state",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_state_id": 3,
                    "name": "Focus",
                    "encoding": "ascii",
                    "state_type": 0,
                    "priority": 55,
                    "affect_type": 1,
                    "affect_attack": true,
                    "hp_change_type": 1,
                    "hp_change_val": 10,
                    "sp_change_type": 2,
                    "battler_animation_id": 4,
                    "default_profile": STATE_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "battler_animations", "id": 4}
                ]
            }
        });
        assert!(validate_state_creation(&ctx, &beneficial, None, "none").is_empty());
    }

    #[test]
    fn validate_state_creation_collects_multiple_errors_and_boundaries() {
        let ctx = sample_context();
        let bad = json!({
            "kind": "state",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_state_id": 2,
                    "name": "TooLongStateNameBeyond20Bytes",
                    "encoding": "ascii",
                    "color": 20,
                    "priority": 0,
                    "restriction": 4,
                    "hold_turn": 1000,
                    "a_rate": 101,
                    "affect_type": 3,
                    "restrict_skill_level": 11,
                    "hp_change_val": 1000,
                    "battler_animation_id": 999,
                    "message_actor": "123456789012345678901234567890123456789012345678901",
                    "default_profile": "wrong"
                }
            }
        });
        let errs = validate_state_creation(&ctx, &bad, None, "none");
        let codes: BTreeSet<&str> = errs
            .iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str))
            .collect();
        assert!(codes.contains("state_id_collision"));
        assert!(codes.contains("state_name_too_long"));
        assert!(codes.contains("state_color_out_of_range"));
        assert!(codes.contains("state_priority_out_of_range"));
        assert!(codes.contains("state_restriction_invalid"));
        assert!(codes.contains("state_hold_turn_out_of_range"));
        assert!(codes.contains("state_rate_out_of_range"));
        assert!(codes.contains("state_affect_type_invalid"));
        assert!(codes.contains("state_restrict_level_out_of_range"));
        assert!(codes.contains("state_change_val_out_of_range"));
        assert!(codes.contains("state_battler_animation_not_found"));
        assert!(codes.contains("state_message_too_long"));
        assert!(codes.contains("state_default_profile_invalid"));
    }

    #[test]
    fn validate_state_creation_enforces_strict_ascii_on_name_and_all_five_messages() {
        let ctx = sample_context();
        let bad = json!({
            "kind": "state",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_state_id": 3,
                    "name": "Fúria",
                    "encoding": "ascii",
                    "message_actor": " caíu!",
                    "message_enemy": " caíu!",
                    "message_already": " já está!",
                    "message_affected": " afêto!",
                    "message_recovery": " rëcuperou!",
                    "default_profile": "rpgmaker2003-steam-1.1.2.1-state-v1"
                }
            }
        });
        let errs = validate_state_creation(&ctx, &bad, None, "none");
        let fields: BTreeSet<&str> = errs
            .iter()
            .filter_map(|e| e.get("field").and_then(Value::as_str))
            .collect();
        for f in [
            "creation.name",
            "creation.message_actor",
            "creation.message_enemy",
            "creation.message_already",
            "creation.message_affected",
            "creation.message_recovery",
        ] {
            assert!(
                fields.contains(f),
                "missing encoding error for {f}: {errs:?}"
            );
        }
    }
}
