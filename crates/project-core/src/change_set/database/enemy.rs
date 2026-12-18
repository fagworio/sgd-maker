use super::super::{ChangeSetError, error};
use super::item::encode_item_text_bytes;
use crate::ProposalContextIndex;
use crate::lcf_lossless::{
    ENEMY_DEFAULT_PROFILE, MAX_ENEMY_BATTLER_HUE, MAX_ENEMY_BATTLER_NAME_BYTES, MAX_ENEMY_COUNT,
    MAX_ENEMY_HP, MAX_ENEMY_NAME_BYTES, MAX_ENEMY_REWARD, MAX_ENEMY_SP, MAX_ENEMY_STAT,
    NewDatabaseEnemy, NewDatabaseEnemyAction,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn default_one_u32() -> u32 {
    1
}
fn default_ten_u32() -> u32 {
    10
}
fn default_drop_prob() -> u8 {
    100
}
fn default_crit_chance() -> u8 {
    30
}
fn default_rating() -> u8 {
    50
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EnemyActionOperation {
    #[serde(default)]
    pub kind: u8,
    #[serde(default)]
    pub basic: u8,
    #[serde(default = "default_one_u32")]
    pub skill_id: u32,
    #[serde(default = "default_one_u32")]
    pub enemy_id: u32,
    #[serde(default)]
    pub condition_type: u8,
    #[serde(default)]
    pub condition_param1: u32,
    #[serde(default)]
    pub condition_param2: u32,
    #[serde(default = "default_one_u32")]
    pub switch_id: u32,
    #[serde(default)]
    pub switch_on: bool,
    #[serde(default = "default_one_u32")]
    pub switch_on_id: u32,
    #[serde(default)]
    pub switch_off: bool,
    #[serde(default = "default_one_u32")]
    pub switch_off_id: u32,
    #[serde(default = "default_rating")]
    pub rating: u8,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateEnemyOperation {
    pub new_enemy_id: u32,
    pub name: String,
    pub encoding: String,
    #[serde(default)]
    pub battler_name: String,
    #[serde(default)]
    pub battler_hue: u16,
    #[serde(default = "default_ten_u32")]
    pub max_hp: u32,
    #[serde(default = "default_ten_u32")]
    pub max_sp: u32,
    #[serde(default = "default_ten_u32")]
    pub attack: u32,
    #[serde(default = "default_ten_u32")]
    pub defense: u32,
    #[serde(default = "default_ten_u32")]
    pub spirit: u32,
    #[serde(default = "default_ten_u32")]
    pub agility: u32,
    #[serde(default)]
    pub transparent: bool,
    #[serde(default)]
    pub exp: u32,
    #[serde(default)]
    pub gold: u32,
    #[serde(default)]
    pub drop_id: u32,
    #[serde(default = "default_drop_prob")]
    pub drop_prob: u8,
    #[serde(default)]
    pub critical_hit: bool,
    #[serde(default = "default_crit_chance")]
    pub critical_hit_chance: u8,
    #[serde(default)]
    pub miss: bool,
    #[serde(default)]
    pub levitate: bool,
    #[serde(default)]
    pub state_ranks: Vec<u8>,
    #[serde(default)]
    pub attribute_ranks: Vec<u8>,
    #[serde(default)]
    pub actions: Vec<EnemyActionOperation>,
}

pub fn parse_create_enemy_operation(val: &Value) -> Result<CreateEnemyOperation, ChangeSetError> {
    let mut obj = val
        .as_object()
        .ok_or_else(|| error("operation_invalid", "Expected enemy creation object."))?
        .clone();
    obj.remove("operation");
    obj.remove("default_profile");
    obj.remove("existing_enemy_count");
    obj.remove("preservation_verified");
    serde_json::from_value(Value::Object(obj)).map_err(|_| {
        error(
            "operation_invalid",
            "The enemy creation operation is malformed or outside its typed contract.",
        )
    })
}

pub fn build_new_database_enemy<'a>(
    op: &'a CreateEnemyOperation,
    name_bytes: &'a [u8],
    battler_name_bytes: &'a [u8],
    actions_buf: &'a mut Vec<NewDatabaseEnemyAction>,
) -> NewDatabaseEnemy<'a> {
    actions_buf.clear();
    actions_buf.extend(op.actions.iter().map(|a| NewDatabaseEnemyAction {
        kind: a.kind,
        basic: a.basic,
        skill_id: a.skill_id,
        enemy_id: a.enemy_id,
        condition_type: a.condition_type,
        condition_param1: a.condition_param1,
        condition_param2: a.condition_param2,
        switch_id: a.switch_id,
        switch_on: a.switch_on,
        switch_on_id: a.switch_on_id,
        switch_off: a.switch_off,
        switch_off_id: a.switch_off_id,
        rating: a.rating,
    }));
    NewDatabaseEnemy {
        id: op.new_enemy_id,
        name: name_bytes,
        battler_name: battler_name_bytes,
        battler_hue: op.battler_hue,
        max_hp: op.max_hp,
        max_sp: op.max_sp,
        attack: op.attack,
        defense: op.defense,
        spirit: op.spirit,
        agility: op.agility,
        transparent: op.transparent,
        exp: op.exp,
        gold: op.gold,
        drop_id: op.drop_id,
        drop_prob: op.drop_prob,
        critical_hit: op.critical_hit,
        critical_hit_chance: op.critical_hit_chance,
        miss: op.miss,
        levitate: op.levitate,
        state_ranks: &op.state_ranks,
        attribute_ranks: &op.attribute_ranks,
        actions: actions_buf.as_slice(),
    }
}

pub(crate) fn validate_enemy_creation_linkage(
    proposal: &Value,
    op: &CreateEnemyOperation,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("enemy")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'enemy' and action 'create' for database.enemy.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The enemy proposal must contain a typed creation object.",
        ));
    };
    let linked = creation.get("new_enemy_id").and_then(Value::as_u64)
        == Some(u64::from(op.new_enemy_id))
        && creation.get("name").and_then(Value::as_str) == Some(op.name.as_str())
        && creation.get("encoding").and_then(Value::as_str) == Some(op.encoding.as_str())
        && creation
            .get("default_profile")
            .and_then(Value::as_str)
            .is_none_or(|p| p == ENEMY_DEFAULT_PROFILE);
    if !linked {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet operation does not match the approved Enemy creation proposal.",
        ));
    }
    Ok(())
}

pub fn validate_enemy_creation(
    context: &ProposalContextIndex,
    proposal: &Value,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Vec<Value> {
    let mut errors = Vec::new();
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        errors.push(json!({
            "code": "enemy_creation_missing",
            "field": "proposal.creation",
            "message": "A criação de inimigo exige o objeto proposal.creation.",
        }));
        return errors;
    };

    let enemy_ids = context.database_record_ids.get("enemies");
    let existing_count = enemy_ids.map_or(0, |s| s.len() as u32);
    let next_expected = existing_count.saturating_add(1);
    let new_enemy_id_u32 = creation
        .get("new_enemy_id")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());

    match creation.get("new_enemy_id").and_then(Value::as_u64) {
        Some(id) if id == 0 || id > u64::from(MAX_ENEMY_COUNT) => {
            errors.push(json!({
                "code": "enemy_id_out_of_range",
                "field": "creation.new_enemy_id",
                "message": "new_enemy_id deve estar entre 1 e 5000.",
            }));
        }
        Some(id) if enemy_ids.is_some_and(|s| s.contains(&(id as u32))) => {
            errors.push(json!({
                "code": "enemy_id_collision",
                "field": "creation.new_enemy_id",
                "id": id,
                "message": "Já existe um inimigo com esse ID.",
            }));
        }
        Some(id) if id as u32 != next_expected => {
            errors.push(json!({
                "code": "enemy_id_not_sequential",
                "field": "creation.new_enemy_id",
                "expected": next_expected,
                "actual": id,
                "message": format!("new_enemy_id deve ser o próximo ID sequencial ({next_expected})."),
            }));
        }
        Some(_) => {}
        None => {
            errors.push(json!({
                "code": "enemy_id_missing",
                "field": "creation.new_enemy_id",
                "message": "new_enemy_id é obrigatório.",
            }));
        }
    }

    let encoding = creation
        .get("encoding")
        .and_then(Value::as_str)
        .unwrap_or("ascii");
    if encoding != "ascii" && encoding != "windows-1252" {
        errors.push(json!({
            "code": "enemy_encoding_invalid",
            "field": "creation.encoding",
            "message": "encoding deve ser 'ascii' ou 'windows-1252'.",
        }));
    } else if encoding == "windows-1252" && effective_encoding != Some("windows-1252") {
        let _ = effective_encoding_source;
    }

    match creation.get("name").and_then(Value::as_str) {
        Some(name) => match encode_item_text_bytes(
            name,
            encoding,
            effective_encoding,
            effective_encoding_source,
        ) {
            Ok(bytes) => {
                if bytes.is_empty()
                    || bytes.len() > MAX_ENEMY_NAME_BYTES
                    || bytes.iter().all(|b| b.is_ascii_whitespace())
                    || bytes.iter().any(|&b| b < 0x20 || b == 0x7f)
                {
                    errors.push(json!({
                        "code": "enemy_name_invalid",
                        "field": "creation.name",
                        "message": "name deve ter entre 1 e 20 bytes válidos sem caracteres de controle.",
                    }));
                }
            }
            Err(_) => {
                errors.push(json!({
                    "code": "enemy_name_encoding_mismatch",
                    "field": "creation.name",
                    "message": "name não pode ser codificado no encoding informado.",
                }));
            }
        },
        None => {
            errors.push(json!({
                "code": "enemy_name_missing",
                "field": "creation.name",
                "message": "name é obrigatório.",
            }));
        }
    }

    if let Some(battler) = creation.get("battler_name").and_then(Value::as_str) {
        match encode_item_text_bytes(
            battler,
            encoding,
            effective_encoding,
            effective_encoding_source,
        ) {
            Ok(bytes) => {
                if bytes.len() > MAX_ENEMY_BATTLER_NAME_BYTES
                    || bytes.iter().any(|&b| b < 0x20 || b == 0x7f)
                    || bytes.iter().any(|&b| b == b'/' || b == b'\\')
                    || bytes.windows(2).any(|w| w == b"..")
                {
                    errors.push(json!({
                        "code": "enemy_battler_name_invalid",
                        "field": "creation.battler_name",
                        "message": "battler_name deve ter 0..=64 bytes válidos sem separadores de caminho ou '..'.",
                    }));
                }
            }
            Err(_) => {
                errors.push(json!({
                    "code": "enemy_battler_name_encoding_mismatch",
                    "field": "creation.battler_name",
                    "message": "battler_name não pode ser codificado no encoding informado.",
                }));
            }
        }
    }

    if let Some(hue) = creation.get("battler_hue").and_then(Value::as_u64)
        && hue > u64::from(MAX_ENEMY_BATTLER_HUE)
    {
        errors.push(json!({
            "code": "enemy_battler_hue_out_of_range",
            "field": "creation.battler_hue",
            "message": "battler_hue deve estar entre 0 e 360.",
        }));
    }

    if let Some(hp) = creation.get("max_hp").and_then(Value::as_u64)
        && (hp == 0 || hp > u64::from(MAX_ENEMY_HP))
    {
        errors.push(json!({
            "code": "enemy_max_hp_out_of_range",
            "field": "creation.max_hp",
            "message": "max_hp deve estar entre 1 e 999999.",
        }));
    }
    if let Some(sp) = creation.get("max_sp").and_then(Value::as_u64)
        && sp > u64::from(MAX_ENEMY_SP)
    {
        errors.push(json!({
            "code": "enemy_max_sp_out_of_range",
            "field": "creation.max_sp",
            "message": "max_sp deve estar entre 0 e 9999.",
        }));
    }
    for stat in ["attack", "defense", "spirit", "agility"] {
        if let Some(v) = creation.get(stat).and_then(Value::as_u64)
            && (v == 0 || v > u64::from(MAX_ENEMY_STAT))
        {
            errors.push(json!({
                "code": "enemy_stat_out_of_range",
                "field": format!("creation.{stat}"),
                "message": format!("{stat} deve estar entre 1 e 9999."),
            }));
        }
    }
    for reward in ["exp", "gold"] {
        if let Some(v) = creation.get(reward).and_then(Value::as_u64)
            && v > u64::from(MAX_ENEMY_REWARD)
        {
            errors.push(json!({
                "code": "enemy_reward_out_of_range",
                "field": format!("creation.{reward}"),
                "message": format!("{reward} deve estar entre 0 e 999999."),
            }));
        }
    }

    if let Some(drop_id) = creation.get("drop_id").and_then(Value::as_u64) {
        if drop_id > u64::from(MAX_ENEMY_COUNT) {
            errors.push(json!({
                "code": "enemy_drop_id_out_of_range",
                "field": "creation.drop_id",
                "message": "drop_id deve estar entre 0 e 5000.",
            }));
        } else if drop_id > 0
            && !context
                .database_record_ids
                .get("items")
                .is_some_and(|items| items.contains(&(drop_id as u32)))
        {
            errors.push(json!({
                "code": "enemy_drop_item_missing",
                "field": "creation.drop_id",
                "id": drop_id,
                "message": format!("drop_id {drop_id} não existe em Database.items."),
            }));
        }
    }
    if let Some(drop_prob) = creation.get("drop_prob").and_then(Value::as_u64)
        && drop_prob > 100
    {
        errors.push(json!({
            "code": "enemy_drop_prob_out_of_range",
            "field": "creation.drop_prob",
            "message": "drop_prob deve estar entre 0 e 100.",
        }));
    }
    if let Some(crit_chance) = creation.get("critical_hit_chance").and_then(Value::as_u64)
        && (crit_chance == 0 || crit_chance > 100)
    {
        errors.push(json!({
            "code": "enemy_critical_chance_out_of_range",
            "field": "creation.critical_hit_chance",
            "message": "critical_hit_chance deve estar entre 1 e 100.",
        }));
    }

    if let Some(ranks) = creation.get("state_ranks").and_then(Value::as_array) {
        let max_states = context
            .database_record_ids
            .get("states")
            .and_then(|s| s.iter().next_back().copied())
            .unwrap_or(0) as usize;
        if ranks.len() > max_states {
            errors.push(json!({
                "code": "enemy_state_ranks_len_exceeds_database",
                "field": "creation.state_ranks",
                "message": format!("state_ranks tem {} entradas, acima do máximo de estados ({max_states}).", ranks.len()),
            }));
        }
        for (idx, r) in ranks.iter().enumerate() {
            if !r.as_u64().is_some_and(|v| v <= 4) {
                errors.push(json!({
                    "code": "enemy_state_rank_out_of_range",
                    "field": format!("creation.state_ranks[{idx}]"),
                    "message": "Cada state_rank deve estar entre 0 (A) e 4 (E).",
                }));
            }
        }
    }

    if let Some(ranks) = creation.get("attribute_ranks").and_then(Value::as_array) {
        let max_attrs = context
            .database_record_ids
            .get("attributes")
            .and_then(|s| s.iter().next_back().copied())
            .unwrap_or(0) as usize;
        if ranks.len() > max_attrs {
            errors.push(json!({
                "code": "enemy_attribute_ranks_len_exceeds_database",
                "field": "creation.attribute_ranks",
                "message": format!("attribute_ranks tem {} entradas, acima do máximo de atributos ({max_attrs}).", ranks.len()),
            }));
        }
        for (idx, r) in ranks.iter().enumerate() {
            if !r.as_u64().is_some_and(|v| v <= 4) {
                errors.push(json!({
                    "code": "enemy_attribute_rank_out_of_range",
                    "field": format!("creation.attribute_ranks[{idx}]"),
                    "message": "Cada attribute_rank deve estar entre 0 (A) e 4 (E).",
                }));
            }
        }
    }

    if let Some(actions) = creation.get("actions").and_then(Value::as_array) {
        let skill_ids = context.database_record_ids.get("skills");
        let switch_ids = context.database_record_ids.get("switches");
        for (idx, action) in actions.iter().enumerate() {
            let kind = action.get("kind").and_then(Value::as_u64).unwrap_or(0);
            if kind > 2 {
                errors.push(json!({
                    "code": "enemy_action_kind_invalid",
                    "field": format!("creation.actions[{idx}].kind"),
                    "message": "kind deve ser 0 (basic), 1 (skill) ou 2 (transform).",
                }));
            }
            if let Some(basic) = action.get("basic").and_then(Value::as_u64)
                && basic > 7
            {
                errors.push(json!({
                    "code": "enemy_action_basic_invalid",
                    "field": format!("creation.actions[{idx}].basic"),
                    "message": "basic deve estar entre 0 e 7.",
                }));
            }
            if kind == 1 {
                let skill_id = action.get("skill_id").and_then(Value::as_u64).unwrap_or(1);
                if skill_id == 0
                    || skill_id > u64::from(MAX_ENEMY_COUNT)
                    || !skill_ids.is_some_and(|s| s.contains(&(skill_id as u32)))
                {
                    errors.push(json!({
                        "code": "enemy_action_skill_missing",
                        "field": format!("creation.actions[{idx}].skill_id"),
                        "id": skill_id,
                        "message": format!("skill_id {skill_id} não existe em Database.skills."),
                    }));
                }
            }
            if kind == 2 {
                let target_enemy = action.get("enemy_id").and_then(Value::as_u64).unwrap_or(1);
                let exists = enemy_ids.is_some_and(|s| s.contains(&(target_enemy as u32)))
                    || new_enemy_id_u32.is_some_and(|id| u64::from(id) == target_enemy);
                if target_enemy == 0 || target_enemy > u64::from(MAX_ENEMY_COUNT) || !exists {
                    errors.push(json!({
                        "code": "enemy_action_enemy_missing",
                        "field": format!("creation.actions[{idx}].enemy_id"),
                        "id": target_enemy,
                        "message": format!("enemy_id {target_enemy} não existe em Database.enemies."),
                    }));
                }
            }
            let cond = action
                .get("condition_type")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            if cond > 7 {
                errors.push(json!({
                    "code": "enemy_action_condition_type_invalid",
                    "field": format!("creation.actions[{idx}].condition_type"),
                    "message": "condition_type deve estar entre 0 e 7.",
                }));
            }
            if cond == 1 {
                let sw = action.get("switch_id").and_then(Value::as_u64).unwrap_or(1);
                if !switch_ids.is_some_and(|s| s.contains(&(sw as u32))) {
                    errors.push(json!({
                        "code": "enemy_action_switch_missing",
                        "field": format!("creation.actions[{idx}].switch_id"),
                        "id": sw,
                        "message": format!("switch_id {sw} não existe em Database.switches."),
                    }));
                }
            }
            if action.get("switch_on").and_then(Value::as_bool) == Some(true) {
                let sw = action
                    .get("switch_on_id")
                    .and_then(Value::as_u64)
                    .unwrap_or(1);
                if !switch_ids.is_some_and(|s| s.contains(&(sw as u32))) {
                    errors.push(json!({
                        "code": "enemy_action_switch_on_missing",
                        "field": format!("creation.actions[{idx}].switch_on_id"),
                        "id": sw,
                        "message": format!("switch_on_id {sw} não existe em Database.switches."),
                    }));
                }
            }
            if action.get("switch_off").and_then(Value::as_bool) == Some(true) {
                let sw = action
                    .get("switch_off_id")
                    .and_then(Value::as_u64)
                    .unwrap_or(1);
                if !switch_ids.is_some_and(|s| s.contains(&(sw as u32))) {
                    errors.push(json!({
                        "code": "enemy_action_switch_off_missing",
                        "field": format!("creation.actions[{idx}].switch_off_id"),
                        "id": sw,
                        "message": format!("switch_off_id {sw} não existe em Database.switches."),
                    }));
                }
            }
            if let Some(rating) = action.get("rating").and_then(Value::as_u64)
                && (rating == 0 || rating > 100)
            {
                errors.push(json!({
                    "code": "enemy_action_rating_out_of_range",
                    "field": format!("creation.actions[{idx}].rating"),
                    "message": "rating deve estar entre 1 e 100.",
                }));
            }
        }
    }

    if let Some(profile) = creation.get("default_profile").and_then(Value::as_str)
        && profile != ENEMY_DEFAULT_PROFILE
    {
        errors.push(json!({
            "code": "enemy_default_profile_invalid",
            "field": "creation.default_profile",
            "message": format!("default_profile deve ser '{ENEMY_DEFAULT_PROFILE}'."),
        }));
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcf_lossless::{append_database_enemy, database_enemy_record_count};
    use std::collections::{BTreeMap, BTreeSet};

    fn sample_context() -> ProposalContextIndex {
        let mut ids = BTreeMap::new();
        ids.insert("enemies".to_owned(), [1, 2].into_iter().collect());
        ids.insert("items".to_owned(), [1, 2].into_iter().collect());
        ids.insert("skills".to_owned(), [1, 15].into_iter().collect());
        ids.insert("states".to_owned(), [1, 2].into_iter().collect());
        ids.insert("attributes".to_owned(), [1, 2, 3].into_iter().collect());
        ids.insert("switches".to_owned(), [1].into_iter().collect());
        ProposalContextIndex {
            status: "ok".to_owned(),
            diagnostics: Vec::new(),
            maps: BTreeMap::new(),
            switch_ids: BTreeSet::new(),
            variable_ids: BTreeSet::new(),
            actor_ids: BTreeSet::new(),
            database_record_ids: ids,
            equipment_types: BTreeMap::new(),
            equipment_permissions: BTreeMap::new(),
            events: Vec::new(),
            asset_values: BTreeSet::new(),
            lcf_files: BTreeSet::new(),
        }
    }

    #[test]
    fn validate_enemy_creation_accepts_valid_and_collects_multiple_errors() {
        let ctx = sample_context();
        let valid = json!({
            "kind": "enemy",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_enemy_id": 3,
                    "name": "IronSlimeQA",
                    "encoding": "ascii",
                    "battler_name": "Slime",
                    "max_hp": 120,
                    "max_sp": 10,
                    "attack": 30,
                    "defense": 18,
                    "spirit": 10,
                    "agility": 22,
                    "drop_id": 1,
                    "drop_prob": 50,
                    "state_ranks": [2, 1],
                    "attribute_ranks": [0, 2, 4],
                    "actions": [
                        {"kind": 1, "basic": 0, "skill_id": 15, "condition_type": 0, "rating": 70}
                    ],
                    "default_profile": ENEMY_DEFAULT_PROFILE
                }
            }
        });
        assert!(validate_enemy_creation(&ctx, &valid, None, "none").is_empty());

        let bad = json!({
            "kind": "enemy",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_enemy_id": 2,
                    "name": "TooLongEnemyNameValue21",
                    "encoding": "ascii",
                    "battler_name": "../hack",
                    "max_hp": 0,
                    "attack": 10000,
                    "drop_id": 999,
                    "state_ranks": [5],
                    "attribute_ranks": [0, 1, 2, 3],
                    "actions": [
                        {"kind": 1, "skill_id": 999, "condition_type": 1, "switch_id": 999, "rating": 0}
                    ],
                    "default_profile": "wrong"
                }
            }
        });
        let errs = validate_enemy_creation(&ctx, &bad, None, "none");
        let codes: BTreeSet<&str> = errs
            .iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str))
            .collect();
        assert!(codes.contains("enemy_id_collision"));
        assert!(codes.contains("enemy_name_invalid"));
        assert!(codes.contains("enemy_battler_name_invalid"));
        assert!(codes.contains("enemy_max_hp_out_of_range"));
        assert!(codes.contains("enemy_stat_out_of_range"));
        assert!(codes.contains("enemy_drop_item_missing"));
        assert!(codes.contains("enemy_state_rank_out_of_range"));
        assert!(codes.contains("enemy_attribute_ranks_len_exceeds_database"));
        assert!(codes.contains("enemy_action_skill_missing"));
        assert!(codes.contains("enemy_action_switch_missing"));
        assert!(codes.contains("enemy_action_rating_out_of_range"));
        assert!(codes.contains("enemy_default_profile_invalid"));
    }

    #[test]
    fn append_database_enemy_roundtrips_binary_chunks_and_count() {
        let mut ldb = b"\x0bLcfDataBase".to_vec();
        let e1 = vec![0x01, 0x05, b'S', b'l', b'i', b'm', b'e', 0x00];
        let mut enemies_payload = vec![0x01, 0x01];
        enemies_payload.extend(e1);
        ldb.push(0x0e);
        ldb.push(enemies_payload.len() as u8);
        ldb.extend(enemies_payload);
        ldb.push(0x00);

        assert_eq!(database_enemy_record_count(&ldb).unwrap(), 1);
        let actions = [NewDatabaseEnemyAction {
            kind: 1,
            basic: 0,
            skill_id: 15,
            enemy_id: 1,
            condition_type: 0,
            condition_param1: 0,
            condition_param2: 0,
            switch_id: 1,
            switch_on: false,
            switch_on_id: 1,
            switch_off: false,
            switch_off_id: 1,
            rating: 75,
        }];
        let new_enemy = NewDatabaseEnemy {
            id: 2,
            name: b"Drake",
            battler_name: b"Dragon1",
            battler_hue: 30,
            max_hp: 300,
            max_sp: 50,
            attack: 40,
            defense: 25,
            spirit: 35,
            agility: 20,
            transparent: false,
            exp: 100,
            gold: 80,
            drop_id: 1,
            drop_prob: 50,
            critical_hit: true,
            critical_hit_chance: 15,
            miss: false,
            levitate: true,
            state_ranks: &[1, 2],
            attribute_ranks: &[0, 2, 4],
            actions: &actions,
        };
        let rewritten = append_database_enemy(&ldb, &new_enemy).unwrap();
        assert_eq!(database_enemy_record_count(&rewritten).unwrap(), 2);
    }
}
