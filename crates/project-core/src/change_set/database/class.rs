use super::super::{ChangeSetError, error};
use super::item::encode_item_text_bytes;
use crate::ProposalContextIndex;
use crate::lcf_lossless::{
    ActorParameterCurves, ActorSkillLearning, CLASS_BATTLE_COMMAND_SLOTS,
    CLASS_DEFAULT_BATTLE_COMMANDS, CLASS_DEFAULT_PROFILE, MAX_CLASS_COUNT, MAX_CLASS_EXP_VALUE,
    MAX_CLASS_NAME_BYTES, NewDatabaseClass, validate_class_parameter_curves,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

// Values audited from stock class 18 ("Ninja B") of the RM2K3 database.
fn default_exp_base() -> i32 {
    1
}
fn default_exp_inflation() -> i32 {
    677
}
fn default_battle_commands() -> [i32; CLASS_BATTLE_COMMAND_SLOTS] {
    CLASS_DEFAULT_BATTLE_COMMANDS
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateClassOperation {
    pub new_class_id: u32,
    pub name: String,
    pub encoding: String,
    #[serde(default)]
    pub two_weapon: bool,
    #[serde(default)]
    pub lock_equipment: bool,
    #[serde(default)]
    pub auto_battle: bool,
    #[serde(default)]
    pub super_guard: bool,
    pub parameter_curves: ActorParameterCurves,
    #[serde(default = "default_exp_base")]
    pub exp_base: i32,
    #[serde(default = "default_exp_inflation")]
    pub exp_inflation: i32,
    #[serde(default)]
    pub exp_correction: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battler_animation_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_learnings: Vec<ActorSkillLearning>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state_ranks: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attribute_ranks: Vec<u8>,
    #[serde(default = "default_battle_commands")]
    pub battle_commands: [i32; CLASS_BATTLE_COMMAND_SLOTS],
}

pub fn parse_create_class_operation(val: &Value) -> Result<CreateClassOperation, ChangeSetError> {
    let mut obj = val
        .as_object()
        .ok_or_else(|| error("operation_invalid", "Expected class creation object."))?
        .clone();
    obj.remove("operation");
    obj.remove("default_profile");
    obj.remove("existing_class_count");
    obj.remove("preservation_verified");
    serde_json::from_value(Value::Object(obj)).map_err(|_| {
        error(
            "operation_invalid",
            "The class creation operation is malformed or outside its typed contract.",
        )
    })
}

pub fn build_new_database_class<'a>(
    op: &'a CreateClassOperation,
    name_bytes: &'a [u8],
) -> NewDatabaseClass<'a> {
    NewDatabaseClass {
        id: op.new_class_id,
        name: name_bytes,
        two_weapon: op.two_weapon,
        lock_equipment: op.lock_equipment,
        auto_battle: op.auto_battle,
        super_guard: op.super_guard,
        parameter_curves: &op.parameter_curves,
        exp_base: op.exp_base,
        exp_inflation: op.exp_inflation,
        exp_correction: op.exp_correction,
        battler_animation_id: op.battler_animation_id,
        skill_learnings: &op.skill_learnings,
        state_ranks: &op.state_ranks,
        attribute_ranks: &op.attribute_ranks,
        battle_commands: op.battle_commands,
    }
}

pub(crate) fn validate_class_creation_linkage(
    proposal: &Value,
    op: &CreateClassOperation,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("class")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'class' and action 'create' for database.class.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The class proposal must contain a typed creation object.",
        ));
    };
    let mut proposal_creation = creation.clone();
    let Some(creation_fields) = proposal_creation.as_object_mut() else {
        return Err(error(
            "proposal_operation_mismatch",
            "The class proposal creation block must be an object.",
        ));
    };
    if creation_fields
        .remove("default_profile")
        .as_ref()
        .and_then(Value::as_str)
        .is_some_and(|profile| profile != CLASS_DEFAULT_PROFILE)
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The class proposal default profile does not match the native class contract.",
        ));
    }
    let linked = serde_json::from_value::<CreateClassOperation>(proposal_creation)
        .is_ok_and(|proposal_op| proposal_op == *op);
    if !linked {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet operation does not match the approved Class creation proposal.",
        ));
    }
    Ok(())
}

fn push_error(errors: &mut Vec<Value>, code: &str, field: &str, message: String) {
    errors.push(json!({"code": code, "field": field, "message": message}));
}

fn check_ranks(
    errors: &mut Vec<Value>,
    creation: &Value,
    key: &str,
    context: &ProposalContextIndex,
    category: &str,
    label: &str,
) {
    let Some(ranks) = creation.get(key).and_then(Value::as_array) else {
        return;
    };
    let max_id = context
        .database_record_ids
        .get(category)
        .and_then(|ids| ids.iter().next_back().copied())
        .unwrap_or(0) as usize;
    if ranks.len() > max_id {
        push_error(
            errors,
            &format!("class_{key}_len_exceeds_database"),
            &format!("creation.{key}"),
            format!(
                "{key} tem {} entradas, acima do máximo de {label} ({max_id}).",
                ranks.len()
            ),
        );
    }
    for (idx, rank) in ranks.iter().enumerate() {
        if !rank.as_u64().is_some_and(|v| v <= 4) {
            push_error(
                errors,
                &format!("class_{}_rank_out_of_range", key.trim_end_matches("_ranks")),
                &format!("creation.{key}[{idx}]"),
                "Cada rank deve estar entre 0 (A) e 4 (E).".to_owned(),
            );
        }
    }
}

/// Validates a class creation proposal, collecting every error in one pass.
pub fn validate_class_creation(
    context: &ProposalContextIndex,
    proposal: &Value,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Vec<Value> {
    let mut errors = Vec::new();
    if proposal.get("kind").and_then(Value::as_str) != Some("class")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        push_error(
            &mut errors,
            "class_proposal_action_invalid",
            "proposal.action",
            "A proposta precisa ser kind='class' e action='create'.".to_owned(),
        );
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        push_error(
            &mut errors,
            "class_creation_missing",
            "proposal.creation",
            "A criação de classe exige o objeto proposal.creation.".to_owned(),
        );
        return errors;
    };

    let class_ids = context.database_record_ids.get("classes");
    let next_expected = class_ids.map_or(0, |s| s.len() as u32).saturating_add(1);
    match creation.get("new_class_id").and_then(Value::as_u64) {
        Some(id) if id == 0 || id > u64::from(MAX_CLASS_COUNT) => push_error(
            &mut errors,
            "class_id_out_of_range",
            "creation.new_class_id",
            "new_class_id deve estar entre 1 e 5000.".to_owned(),
        ),
        Some(id) if class_ids.is_some_and(|s| s.contains(&(id as u32))) => push_error(
            &mut errors,
            "class_id_collision",
            "creation.new_class_id",
            "Já existe uma classe com esse ID.".to_owned(),
        ),
        Some(id) if id as u32 != next_expected => push_error(
            &mut errors,
            "class_id_not_sequential",
            "creation.new_class_id",
            format!("new_class_id deve ser o próximo ID sequencial ({next_expected})."),
        ),
        Some(_) => {}
        None => push_error(
            &mut errors,
            "class_id_missing",
            "creation.new_class_id",
            "new_class_id é obrigatório.".to_owned(),
        ),
    }

    let encoding = creation
        .get("encoding")
        .and_then(Value::as_str)
        .unwrap_or("ascii");
    if encoding != "ascii" && encoding != "windows-1252" {
        push_error(
            &mut errors,
            "class_encoding_invalid",
            "creation.encoding",
            "encoding deve ser 'ascii' ou 'windows-1252'.".to_owned(),
        );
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
                    || bytes.len() > MAX_CLASS_NAME_BYTES
                    || bytes.iter().all(|b| b.is_ascii_whitespace())
                    || bytes.iter().any(|&b| b < 0x20 || b == 0x7f)
                {
                    push_error(
                        &mut errors,
                        "class_name_invalid",
                        "creation.name",
                        "name deve ter entre 1 e 20 bytes válidos sem caracteres de controle."
                            .to_owned(),
                    );
                }
            }
            Err(_) => push_error(
                &mut errors,
                "class_name_encoding_mismatch",
                "creation.name",
                "name não pode ser codificado no encoding informado.".to_owned(),
            ),
        },
        None => push_error(
            &mut errors,
            "class_name_missing",
            "creation.name",
            "name é obrigatório.".to_owned(),
        ),
    }

    match creation
        .get("parameter_curves")
        .map(|v| serde_json::from_value::<ActorParameterCurves>(v.clone()))
    {
        None => push_error(
            &mut errors,
            "class_parameter_curves_missing",
            "creation.parameter_curves",
            "parameter_curves é obrigatório (6 curvas de 99 níveis).".to_owned(),
        ),
        Some(Err(_)) => push_error(
            &mut errors,
            "class_parameter_curve_invalid",
            "creation.parameter_curves",
            "parameter_curves deve conter max_hp, max_sp, attack, defense, spirit e agility."
                .to_owned(),
        ),
        Some(Ok(curves)) => {
            if validate_class_parameter_curves(&curves).is_err() {
                push_error(
                    &mut errors,
                    "class_parameter_curve_invalid",
                    "creation.parameter_curves",
                    "Cada curva deve ter 99 valores; max_sp 0..=9999 e as demais 1..=9999."
                        .to_owned(),
                );
            }
        }
    }

    let exp =
        |key: &str, default: i64| creation.get(key).and_then(Value::as_i64).unwrap_or(default);
    let max = i64::from(MAX_CLASS_EXP_VALUE);
    let (base, inflation, correction) = (
        exp("exp_base", 1),
        exp("exp_inflation", 677),
        exp("exp_correction", 0),
    );
    if !(1..=max).contains(&base)
        || !(1..=max).contains(&inflation)
        || !(-max..=max).contains(&correction)
    {
        push_error(
            &mut errors,
            "class_exp_curve_out_of_range",
            "creation",
            "exp_base e exp_inflation devem estar entre 1 e 999 e exp_correction entre -999 e 999."
                .to_owned(),
        );
    }

    if let Some(animation) = creation.get("battler_animation_id").and_then(Value::as_u64) {
        let exists = context
            .database_record_ids
            .get("battler_animations")
            .is_some_and(|ids| ids.contains(&(animation as u32)));
        if animation == 0 || !exists {
            push_error(
                &mut errors,
                "class_battler_animation_missing",
                "creation.battler_animation_id",
                format!(
                    "battler_animation_id {animation} não existe em Database.battler_animations."
                ),
            );
        }
    }

    if let Some(learnings) = creation.get("skill_learnings") {
        match serde_json::from_value::<Vec<ActorSkillLearning>>(learnings.clone()) {
            Err(_) => push_error(
                &mut errors,
                "class_skill_learnings_invalid",
                "creation.skill_learnings",
                "skill_learnings deve ser uma lista de {level, skill_id}.".to_owned(),
            ),
            Ok(list) => {
                if ActorSkillLearning::validate_all(&list).is_err() {
                    push_error(
                        &mut errors,
                        "class_skill_learnings_invalid",
                        "creation.skill_learnings",
                        "skill_learnings deve ter 1–256 entradas únicas, ordenadas por nível e skill_id, níveis 1–99."
                            .to_owned(),
                    );
                }
                let skills = context.database_record_ids.get("skills");
                for (idx, learning) in list.iter().enumerate() {
                    if !skills.is_some_and(|s| s.contains(&learning.skill_id)) {
                        push_error(
                            &mut errors,
                            "class_skill_missing",
                            &format!("creation.skill_learnings[{idx}].skill_id"),
                            format!(
                                "skill_id {} não existe em Database.skills.",
                                learning.skill_id
                            ),
                        );
                    }
                }
            }
        }
    }

    check_ranks(
        &mut errors,
        creation,
        "state_ranks",
        context,
        "states",
        "estados",
    );
    check_ranks(
        &mut errors,
        creation,
        "attribute_ranks",
        context,
        "attributes",
        "atributos",
    );

    if let Some(commands) = creation.get("battle_commands") {
        let valid = commands.as_array().is_some_and(|items| {
            items.len() == CLASS_BATTLE_COMMAND_SLOTS
                && items.iter().all(|item| {
                    item.as_i64()
                        .is_some_and(|v| (-1..=i64::from(MAX_CLASS_COUNT)).contains(&v))
                })
        });
        if !valid {
            push_error(
                &mut errors,
                "class_battle_command_out_of_range",
                "creation.battle_commands",
                format!(
                    "battle_commands deve ter {CLASS_BATTLE_COMMAND_SLOTS} entradas entre -1 e 5000."
                ),
            );
        }
    }

    if let Some(profile) = creation.get("default_profile").and_then(Value::as_str)
        && profile != CLASS_DEFAULT_PROFILE
    {
        push_error(
            &mut errors,
            "class_default_profile_invalid",
            "creation.default_profile",
            format!("default_profile deve ser '{CLASS_DEFAULT_PROFILE}'."),
        );
    }

    let mut expected_references = std::collections::BTreeSet::new();
    if let Some(learnings) = creation.get("skill_learnings").and_then(Value::as_array) {
        expected_references.extend(learnings.iter().filter_map(|learning| {
            Some((
                "skills".to_owned(),
                u32::try_from(learning.get("skill_id")?.as_u64()?).ok()?,
            ))
        }));
    }
    for (field, category) in [("state_ranks", "states"), ("attribute_ranks", "attributes")] {
        if let Some(ranks) = creation.get(field).and_then(Value::as_array) {
            for (index, _) in ranks.iter().enumerate() {
                expected_references.insert((category.to_owned(), index as u32 + 1));
            }
        }
    }
    if let Some(animation) = creation
        .get("battler_animation_id")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
    {
        expected_references.insert(("battler_animations".to_owned(), animation));
    }
    let reference_value = proposal.pointer("/proposal/database_references");
    let observed_references = reference_value.and_then(Value::as_array).map(|references| {
        references
            .iter()
            .filter_map(|reference| {
                Some((
                    reference.get("category")?.as_str()?.to_owned(),
                    u32::try_from(reference.get("id")?.as_u64()?).ok()?,
                ))
            })
            .collect::<std::collections::BTreeSet<_>>()
    });
    if (expected_references.is_empty()
        && observed_references.as_ref().is_some_and(|v| !v.is_empty()))
        || (!expected_references.is_empty()
            && (observed_references.as_ref() != Some(&expected_references)
                || reference_value
                    .and_then(Value::as_array)
                    .is_none_or(|values| values.len() != expected_references.len())))
    {
        push_error(
            &mut errors,
            "class_database_references_mismatch",
            "proposal.database_references",
            "database_references precisa listar exatamente habilidades, estados, atributos e animação selecionados.".to_owned(),
        );
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn context() -> ProposalContextIndex {
        let mut ids = BTreeMap::new();
        ids.insert("classes".to_owned(), [1, 2].into_iter().collect());
        ids.insert("skills".to_owned(), [1, 2].into_iter().collect());
        ids.insert("states".to_owned(), [1, 2].into_iter().collect());
        ids.insert("attributes".to_owned(), [1, 2, 3].into_iter().collect());
        ids.insert("battler_animations".to_owned(), [1].into_iter().collect());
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

    fn curves() -> Value {
        let curve = |v: i64| vec![v; 99];
        json!({"max_hp": curve(100), "max_sp": curve(0), "attack": curve(10),
               "defense": curve(10), "spirit": curve(10), "agility": curve(10)})
    }

    #[test]
    fn accepts_valid_and_reports_all_errors_at_once() {
        let ctx = context();
        let valid = json!({"kind": "class", "proposal": {"action": "create", "creation": {
        "new_class_id": 3, "name": "Guardian", "encoding": "ascii",
        "parameter_curves": curves(), "super_guard": true,
        "skill_learnings": [{"level": 1, "skill_id": 1}],
        "state_ranks": [2, 0], "attribute_ranks": [2, 2, 4],
        "battler_animation_id": 1, "default_profile": CLASS_DEFAULT_PROFILE},
        "database_references": [
            {"category":"skills","id":1,"purpose":"learned skill"},
            {"category":"states","id":1,"purpose":"state rank"},
            {"category":"states","id":2,"purpose":"state rank"},
            {"category":"attributes","id":1,"purpose":"attribute rank"},
            {"category":"attributes","id":2,"purpose":"attribute rank"},
            {"category":"attributes","id":3,"purpose":"attribute rank"},
            {"category":"battler_animations","id":1,"purpose":"class animation"}
        ]}});
        assert!(validate_class_creation(&ctx, &valid, None, "none").is_empty());

        let mut bad_curves = curves();
        bad_curves["attack"] = json!(vec![0; 98]);
        let bad = json!({"kind": "class", "proposal": {"action": "create", "creation": {
            "new_class_id": 2, "name": "ThisClassNameIsWayTooLong", "encoding": "ascii",
            "parameter_curves": bad_curves, "exp_base": 0,
            "skill_learnings": [{"level": 1, "skill_id": 99}],
            "state_ranks": [5], "attribute_ranks": [0, 1, 2, 3],
            "battler_animation_id": 9, "battle_commands": [1, 2],
            "default_profile": "wrong"}}});
        let codes: BTreeSet<String> = validate_class_creation(&ctx, &bad, None, "none")
            .iter()
            .filter_map(|e| e["code"].as_str().map(str::to_owned))
            .collect();
        for expected in [
            "class_id_collision",
            "class_name_invalid",
            "class_parameter_curve_invalid",
            "class_exp_curve_out_of_range",
            "class_battler_animation_missing",
            "class_skill_missing",
            "class_state_rank_out_of_range",
            "class_attribute_ranks_len_exceeds_database",
            "class_battle_command_out_of_range",
            "class_default_profile_invalid",
        ] {
            assert!(codes.contains(expected), "missing {expected}: {codes:?}");
        }
    }
}
