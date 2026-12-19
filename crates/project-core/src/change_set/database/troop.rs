use super::super::{ChangeSetError, error};
use super::item::encode_item_text_bytes;
use crate::ProposalContextIndex;
use crate::lcf_lossless::{
    MAX_TROOP_COUNT, MAX_TROOP_MEMBERS, MAX_TROOP_MESSAGE_LINE_BYTES, MAX_TROOP_NAME_BYTES,
    MAX_TROOP_PAGES, MAX_TROOP_X, MAX_TROOP_Y, NewDatabaseTroop, NewDatabaseTroopCommand,
    NewDatabaseTroopMember, NewDatabaseTroopPage, NewDatabaseTroopPageCondition,
    TROOP_DEFAULT_PROFILE,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn default_one_u32() -> u32 {
    1
}
fn default_hundred_u8() -> u8 {
    100
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TroopMemberOperation {
    pub enemy_id: u32,
    pub x: u32,
    pub y: u32,
    #[serde(default)]
    pub invisible: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TroopPageConditionOperation {
    #[serde(default)]
    pub switch_a: bool,
    #[serde(default)]
    pub switch_b: bool,
    #[serde(default)]
    pub variable: bool,
    #[serde(default)]
    pub turn: bool,
    #[serde(default)]
    pub fatigue: bool,
    #[serde(default)]
    pub enemy_hp: bool,
    #[serde(default)]
    pub actor_hp: bool,
    #[serde(default)]
    pub turn_enemy: bool,
    #[serde(default)]
    pub turn_actor: bool,
    #[serde(default)]
    pub command_actor: bool,
    #[serde(default = "default_one_u32")]
    pub switch_a_id: u32,
    #[serde(default = "default_one_u32")]
    pub switch_b_id: u32,
    #[serde(default = "default_one_u32")]
    pub variable_id: u32,
    #[serde(default)]
    pub variable_value: i32,
    #[serde(default)]
    pub turn_a: u32,
    #[serde(default)]
    pub turn_b: u32,
    #[serde(default)]
    pub fatigue_min: u8,
    #[serde(default = "default_hundred_u8")]
    pub fatigue_max: u8,
    #[serde(default)]
    pub enemy_id: u32,
    #[serde(default)]
    pub enemy_hp_min: u8,
    #[serde(default = "default_hundred_u8")]
    pub enemy_hp_max: u8,
    #[serde(default = "default_one_u32")]
    pub actor_id: u32,
    #[serde(default)]
    pub actor_hp_min: u8,
    #[serde(default = "default_hundred_u8")]
    pub actor_hp_max: u8,
    #[serde(default)]
    pub turn_enemy_id: u32,
    #[serde(default)]
    pub turn_enemy_a: u32,
    #[serde(default)]
    pub turn_enemy_b: u32,
    #[serde(default = "default_one_u32")]
    pub turn_actor_id: u32,
    #[serde(default)]
    pub turn_actor_a: u32,
    #[serde(default)]
    pub turn_actor_b: u32,
    #[serde(default = "default_one_u32")]
    pub command_actor_id: u32,
    #[serde(default = "default_one_u32")]
    pub command_id: u32,
}

impl Default for TroopPageConditionOperation {
    fn default() -> Self {
        Self {
            switch_a: false,
            switch_b: false,
            variable: false,
            turn: false,
            fatigue: false,
            enemy_hp: false,
            actor_hp: false,
            turn_enemy: false,
            turn_actor: false,
            command_actor: false,
            switch_a_id: 1,
            switch_b_id: 1,
            variable_id: 1,
            variable_value: 0,
            turn_a: 0,
            turn_b: 0,
            fatigue_min: 0,
            fatigue_max: 100,
            enemy_id: 0,
            enemy_hp_min: 0,
            enemy_hp_max: 100,
            actor_id: 1,
            actor_hp_min: 0,
            actor_hp_max: 100,
            turn_enemy_id: 0,
            turn_enemy_a: 0,
            turn_enemy_b: 0,
            turn_actor_id: 1,
            turn_actor_a: 0,
            turn_actor_b: 0,
            command_actor_id: 1,
            command_id: 1,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TroopCommandOperation {
    ShowMessage {
        lines: Vec<String>,
    },
    ControlSwitches {
        switch_id: u32,
        value: bool,
    },
    ControlVariables {
        variable_id: u32,
        operation: u8,
        value: i32,
    },
    EnemyAppear {
        member_index: u32,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TroopPageOperation {
    #[serde(default)]
    pub condition: TroopPageConditionOperation,
    #[serde(default)]
    pub commands: Vec<TroopCommandOperation>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateTroopOperation {
    pub new_troop_id: u32,
    pub name: String,
    pub encoding: String,
    pub members: Vec<TroopMemberOperation>,
    #[serde(default)]
    pub auto_alignment: bool,
    #[serde(default)]
    pub terrain_set: Vec<bool>,
    #[serde(default)]
    pub appear_randomly: bool,
    #[serde(default)]
    pub pages: Vec<TroopPageOperation>,
}

pub fn parse_create_troop_operation(val: &Value) -> Result<CreateTroopOperation, ChangeSetError> {
    let mut obj = val
        .as_object()
        .ok_or_else(|| error("operation_invalid", "Expected troop creation object."))?
        .clone();
    obj.remove("operation");
    obj.remove("default_profile");
    obj.remove("existing_troop_count");
    obj.remove("preservation_verified");
    serde_json::from_value(Value::Object(obj)).map_err(|_| {
        error(
            "operation_invalid",
            "The troop creation operation is malformed or outside its typed contract.",
        )
    })
}

pub fn build_new_database_troop<'a>(
    op: &'a CreateTroopOperation,
    name_bytes: &'a [u8],
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
    members_buf: &'a mut Vec<NewDatabaseTroopMember>,
    pages_buf: &'a mut Vec<NewDatabaseTroopPage>,
) -> Result<NewDatabaseTroop<'a>, ChangeSetError> {
    members_buf.clear();
    members_buf.extend(op.members.iter().map(|m| NewDatabaseTroopMember {
        enemy_id: m.enemy_id,
        x: m.x,
        y: m.y,
        invisible: m.invisible,
    }));
    pages_buf.clear();
    for page in &op.pages {
        let mut cmds = Vec::with_capacity(page.commands.len());
        for cmd in &page.commands {
            match cmd {
                TroopCommandOperation::ShowMessage { lines } => {
                    let mut encoded_lines = Vec::with_capacity(lines.len());
                    for line in lines {
                        encoded_lines.push(encode_item_text_bytes(
                            line,
                            &op.encoding,
                            effective_encoding,
                            effective_encoding_source,
                        )?);
                    }
                    cmds.push(NewDatabaseTroopCommand::ShowMessage {
                        lines: encoded_lines,
                    });
                }
                TroopCommandOperation::ControlSwitches { switch_id, value } => {
                    cmds.push(NewDatabaseTroopCommand::ControlSwitches {
                        switch_id: *switch_id,
                        value: *value,
                    });
                }
                TroopCommandOperation::ControlVariables {
                    variable_id,
                    operation,
                    value,
                } => {
                    cmds.push(NewDatabaseTroopCommand::ControlVariables {
                        variable_id: *variable_id,
                        operation: *operation,
                        value: *value,
                    });
                }
                TroopCommandOperation::EnemyAppear { member_index } => {
                    cmds.push(NewDatabaseTroopCommand::EnemyAppear {
                        member_index: *member_index,
                    });
                }
            }
        }
        let c = &page.condition;
        pages_buf.push(NewDatabaseTroopPage {
            condition: NewDatabaseTroopPageCondition {
                switch_a: c.switch_a,
                switch_b: c.switch_b,
                variable: c.variable,
                turn: c.turn,
                fatigue: c.fatigue,
                enemy_hp: c.enemy_hp,
                actor_hp: c.actor_hp,
                turn_enemy: c.turn_enemy,
                turn_actor: c.turn_actor,
                command_actor: c.command_actor,
                switch_a_id: c.switch_a_id,
                switch_b_id: c.switch_b_id,
                variable_id: c.variable_id,
                variable_value: c.variable_value,
                turn_a: c.turn_a,
                turn_b: c.turn_b,
                fatigue_min: c.fatigue_min,
                fatigue_max: c.fatigue_max,
                enemy_id: c.enemy_id,
                enemy_hp_min: c.enemy_hp_min,
                enemy_hp_max: c.enemy_hp_max,
                actor_id: c.actor_id,
                actor_hp_min: c.actor_hp_min,
                actor_hp_max: c.actor_hp_max,
                turn_enemy_id: c.turn_enemy_id,
                turn_enemy_a: c.turn_enemy_a,
                turn_enemy_b: c.turn_enemy_b,
                turn_actor_id: c.turn_actor_id,
                turn_actor_a: c.turn_actor_a,
                turn_actor_b: c.turn_actor_b,
                command_actor_id: c.command_actor_id,
                command_id: c.command_id,
            },
            commands: cmds,
        });
    }
    Ok(NewDatabaseTroop {
        id: op.new_troop_id,
        name: name_bytes,
        members: members_buf.as_slice(),
        auto_alignment: op.auto_alignment,
        terrain_set: &op.terrain_set,
        appear_randomly: op.appear_randomly,
        pages: pages_buf.as_slice(),
    })
}

pub(crate) fn validate_troop_creation_linkage(
    proposal: &Value,
    op: &CreateTroopOperation,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("troop")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'troop' and action 'create' for database.troop.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The troop proposal must contain a typed creation object.",
        ));
    };
    let linked = creation.get("new_troop_id").and_then(Value::as_u64)
        == Some(u64::from(op.new_troop_id))
        && creation.get("name").and_then(Value::as_str) == Some(op.name.as_str())
        && creation.get("encoding").and_then(Value::as_str) == Some(op.encoding.as_str())
        && creation
            .get("default_profile")
            .and_then(Value::as_str)
            .is_none_or(|p| p == TROOP_DEFAULT_PROFILE);
    if !linked {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet operation does not match the approved Troop creation proposal.",
        ));
    }
    Ok(())
}

pub fn validate_troop_creation(
    context: &ProposalContextIndex,
    proposal: &Value,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Vec<Value> {
    let mut errors = Vec::new();
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        errors.push(json!({
            "code": "troop_creation_missing",
            "field": "proposal.creation",
            "message": "A criação de tropa exige o objeto proposal.creation.",
        }));
        return errors;
    };

    let troop_ids = context.database_record_ids.get("troops");
    let existing_count = troop_ids.map_or(0, |s| s.len() as u32);
    let next_expected = existing_count.saturating_add(1);

    match creation.get("new_troop_id").and_then(Value::as_u64) {
        Some(id) if id == 0 || id > u64::from(MAX_TROOP_COUNT) => {
            errors.push(json!({
                "code": "troop_id_out_of_range",
                "field": "creation.new_troop_id",
                "message": "new_troop_id deve estar entre 1 e 5000.",
            }));
        }
        Some(id) if troop_ids.is_some_and(|s| s.contains(&(id as u32))) => {
            errors.push(json!({
                "code": "troop_id_collision",
                "field": "creation.new_troop_id",
                "id": id,
                "message": "Já existe uma tropa com esse ID.",
            }));
        }
        Some(id) if id as u32 != next_expected => {
            errors.push(json!({
                "code": "troop_id_not_sequential",
                "field": "creation.new_troop_id",
                "expected": next_expected,
                "actual": id,
                "message": format!("new_troop_id deve ser o próximo ID sequencial ({next_expected})."),
            }));
        }
        Some(_) => {}
        None => {
            errors.push(json!({
                "code": "troop_id_missing",
                "field": "creation.new_troop_id",
                "message": "new_troop_id é obrigatório.",
            }));
        }
    }

    let encoding = creation
        .get("encoding")
        .and_then(Value::as_str)
        .unwrap_or("ascii");
    if encoding != "ascii" && encoding != "windows-1252" {
        errors.push(json!({
            "code": "troop_encoding_invalid",
            "field": "creation.encoding",
            "message": "encoding deve ser 'ascii' ou 'windows-1252'.",
        }));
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
                    || bytes.len() > MAX_TROOP_NAME_BYTES
                    || bytes.iter().all(|b| b.is_ascii_whitespace())
                    || bytes.iter().any(|&b| b < 0x20 || b == 0x7f)
                {
                    errors.push(json!({
                        "code": "troop_name_invalid",
                        "field": "creation.name",
                        "message": "name deve ter entre 1 e 20 bytes válidos sem caracteres de controle.",
                    }));
                }
            }
            Err(_) => {
                errors.push(json!({
                    "code": "troop_name_encoding_mismatch",
                    "field": "creation.name",
                    "message": "name não pode ser codificado no encoding informado.",
                }));
            }
        },
        None => {
            errors.push(json!({
                "code": "troop_name_missing",
                "field": "creation.name",
                "message": "name é obrigatório.",
            }));
        }
    }

    let enemy_ids = context.database_record_ids.get("enemies");
    let members_len = match creation.get("members").and_then(Value::as_array) {
        Some(members) => {
            if members.is_empty() || members.len() > MAX_TROOP_MEMBERS {
                errors.push(json!({
                    "code": "troop_members_count_invalid",
                    "field": "creation.members",
                    "message": "A tropa deve ter entre 1 e 8 membros.",
                }));
            }
            for (idx, m) in members.iter().enumerate() {
                match m.get("enemy_id").and_then(Value::as_u64) {
                    Some(eid)
                        if eid > 0
                            && eid <= u64::from(MAX_TROOP_COUNT)
                            && enemy_ids.is_some_and(|s| s.contains(&(eid as u32))) => {}
                    Some(eid) => {
                        errors.push(json!({
                            "code": "troop_member_enemy_missing",
                            "field": format!("creation.members[{idx}].enemy_id"),
                            "id": eid,
                            "message": format!("enemy_id {eid} não existe em Database.enemies."),
                        }));
                    }
                    None => {
                        errors.push(json!({
                            "code": "troop_member_enemy_missing",
                            "field": format!("creation.members[{idx}].enemy_id"),
                            "message": "enemy_id é obrigatório para cada membro.",
                        }));
                    }
                }
                if m.get("x")
                    .and_then(Value::as_u64)
                    .is_none_or(|x| x > u64::from(MAX_TROOP_X))
                {
                    errors.push(json!({
                        "code": "troop_member_x_out_of_bounds",
                        "field": format!("creation.members[{idx}].x"),
                        "message": "Coordenada x deve estar no viewport 0..=320.",
                    }));
                }
                if m.get("y")
                    .and_then(Value::as_u64)
                    .is_none_or(|y| y > u64::from(MAX_TROOP_Y))
                {
                    errors.push(json!({
                        "code": "troop_member_y_out_of_bounds",
                        "field": format!("creation.members[{idx}].y"),
                        "message": "Coordenada y deve estar no viewport 0..=240.",
                    }));
                }
            }
            members.len()
        }
        None => {
            errors.push(json!({
                "code": "troop_members_missing",
                "field": "creation.members",
                "message": "members é obrigatório e deve conter 1..=8 membros.",
            }));
            0
        }
    };

    if let Some(terrains) = creation.get("terrain_set").and_then(Value::as_array) {
        let max_terrains = context
            .database_record_ids
            .get("terrains")
            .and_then(|s| s.iter().next_back().copied())
            .unwrap_or(0) as usize;
        if terrains.len() > max_terrains {
            errors.push(json!({
                "code": "troop_terrain_set_exceeds_database",
                "field": "creation.terrain_set",
                "message": format!("terrain_set tem {} entradas, acima do máximo de terrenos ({max_terrains}).", terrains.len()),
            }));
        }
    }

    if let Some(pages) = creation.get("pages").and_then(Value::as_array) {
        if pages.len() > MAX_TROOP_PAGES {
            errors.push(json!({
                "code": "troop_pages_count_invalid",
                "field": "creation.pages",
                "message": "pages não pode exceder 99 páginas.",
            }));
        }
        let switch_ids = context.database_record_ids.get("switches");
        let variable_ids = context.database_record_ids.get("variables");
        let actor_ids = context.database_record_ids.get("actors");

        for (p_idx, page) in pages.iter().enumerate() {
            if let Some(cond) = page.get("condition") {
                if cond.get("switch_a").and_then(Value::as_bool) == Some(true) {
                    let sw = cond.get("switch_a_id").and_then(Value::as_u64).unwrap_or(1);
                    if !switch_ids.is_some_and(|s| s.contains(&(sw as u32))) {
                        errors.push(json!({
                            "code": "troop_page_switch_a_missing",
                            "field": format!("creation.pages[{p_idx}].condition.switch_a_id"),
                            "id": sw,
                            "message": format!("switch_a_id {sw} não existe em Database.switches."),
                        }));
                    }
                }
                if cond.get("switch_b").and_then(Value::as_bool) == Some(true) {
                    let sw = cond.get("switch_b_id").and_then(Value::as_u64).unwrap_or(1);
                    if !switch_ids.is_some_and(|s| s.contains(&(sw as u32))) {
                        errors.push(json!({
                            "code": "troop_page_switch_b_missing",
                            "field": format!("creation.pages[{p_idx}].condition.switch_b_id"),
                            "id": sw,
                            "message": format!("switch_b_id {sw} não existe em Database.switches."),
                        }));
                    }
                }
                if cond.get("variable").and_then(Value::as_bool) == Some(true) {
                    let var = cond.get("variable_id").and_then(Value::as_u64).unwrap_or(1);
                    if !variable_ids.is_some_and(|s| s.contains(&(var as u32))) {
                        errors.push(json!({
                            "code": "troop_page_variable_missing",
                            "field": format!("creation.pages[{p_idx}].condition.variable_id"),
                            "id": var,
                            "message": format!("variable_id {var} não existe em Database.variables."),
                        }));
                    }
                }
                for (flag_key, id_key, code) in [
                    ("actor_hp", "actor_id", "troop_page_actor_missing"),
                    (
                        "turn_actor",
                        "turn_actor_id",
                        "troop_page_turn_actor_missing",
                    ),
                    (
                        "command_actor",
                        "command_actor_id",
                        "troop_page_command_actor_missing",
                    ),
                ] {
                    if cond.get(flag_key).and_then(Value::as_bool) == Some(true) {
                        let aid = cond.get(id_key).and_then(Value::as_u64).unwrap_or(1);
                        if !actor_ids.is_some_and(|s| s.contains(&(aid as u32))) {
                            errors.push(json!({
                                "code": code,
                                "field": format!("creation.pages[{p_idx}].condition.{id_key}"),
                                "id": aid,
                                "message": format!("{id_key} {aid} não existe em Database.actors."),
                            }));
                        }
                    }
                }
                for (flag_key, idx_key) in
                    [("enemy_hp", "enemy_id"), ("turn_enemy", "turn_enemy_id")]
                {
                    if cond.get(flag_key).and_then(Value::as_bool) == Some(true) {
                        let m_idx = cond.get(idx_key).and_then(Value::as_u64).unwrap_or(0);
                        if m_idx as usize >= members_len {
                            errors.push(json!({
                                "code": "troop_page_member_index_out_of_range",
                                "field": format!("creation.pages[{p_idx}].condition.{idx_key}"),
                                "message": format!("{idx_key} ({m_idx}) deve referenciar um membro válido (0..{members_len})."),
                            }));
                        }
                    }
                }
                for (min_k, max_k) in [
                    ("fatigue_min", "fatigue_max"),
                    ("enemy_hp_min", "enemy_hp_max"),
                    ("actor_hp_min", "actor_hp_max"),
                ] {
                    let min_v = cond.get(min_k).and_then(Value::as_u64).unwrap_or(0);
                    let max_v = cond.get(max_k).and_then(Value::as_u64).unwrap_or(100);
                    if min_v > 100 || max_v > 100 || min_v > max_v {
                        errors.push(json!({
                            "code": "troop_page_condition_range_invalid",
                            "field": format!("creation.pages[{p_idx}].condition.{min_k}"),
                            "message": format!("{min_k}..={max_k} deve estar entre 0 e 100 com min <= max."),
                        }));
                    }
                }
            }

            if let Some(commands) = page.get("commands").and_then(Value::as_array) {
                for (c_idx, cmd) in commands.iter().enumerate() {
                    let kind = cmd.get("kind").and_then(Value::as_str).unwrap_or("");
                    match kind {
                        "show_message" => {
                            let lines = cmd.get("lines").and_then(Value::as_array);
                            if lines.is_none_or(|l| l.is_empty() || l.len() > 4) {
                                errors.push(json!({
                                    "code": "troop_command_show_message_invalid",
                                    "field": format!("creation.pages[{p_idx}].commands[{c_idx}].lines"),
                                    "message": "show_message exige 1..=4 linhas.",
                                }));
                            } else if let Some(lines) = lines {
                                for (l_idx, line_val) in lines.iter().enumerate() {
                                    if let Some(line) = line_val.as_str() {
                                        match encode_item_text_bytes(
                                            line,
                                            encoding,
                                            effective_encoding,
                                            effective_encoding_source,
                                        ) {
                                            Ok(bytes)
                                                if !bytes.is_empty()
                                                    && bytes.len()
                                                        <= MAX_TROOP_MESSAGE_LINE_BYTES
                                                    && !bytes
                                                        .iter()
                                                        .any(|&b| b < 0x20 || b == 0x7f) => {}
                                            _ => {
                                                errors.push(json!({
                                                    "code": "troop_command_message_line_invalid",
                                                    "field": format!("creation.pages[{p_idx}].commands[{c_idx}].lines[{l_idx}]"),
                                                    "message": "Cada linha de show_message deve ter 1..=50 bytes válidos.",
                                                }));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        "control_switches" => {
                            let sw = cmd.get("switch_id").and_then(Value::as_u64).unwrap_or(0);
                            if sw == 0 || !switch_ids.is_some_and(|s| s.contains(&(sw as u32))) {
                                errors.push(json!({
                                    "code": "troop_command_switch_missing",
                                    "field": format!("creation.pages[{p_idx}].commands[{c_idx}].switch_id"),
                                    "id": sw,
                                    "message": format!("switch_id {sw} não existe em Database.switches."),
                                }));
                            }
                        }
                        "control_variables" => {
                            let var = cmd.get("variable_id").and_then(Value::as_u64).unwrap_or(0);
                            let op_code =
                                cmd.get("operation").and_then(Value::as_u64).unwrap_or(99);
                            if var == 0 || !variable_ids.is_some_and(|s| s.contains(&(var as u32)))
                            {
                                errors.push(json!({
                                    "code": "troop_command_variable_missing",
                                    "field": format!("creation.pages[{p_idx}].commands[{c_idx}].variable_id"),
                                    "id": var,
                                    "message": format!("variable_id {var} não existe em Database.variables."),
                                }));
                            }
                            if op_code > 4 {
                                errors.push(json!({
                                    "code": "troop_command_variable_op_invalid",
                                    "field": format!("creation.pages[{p_idx}].commands[{c_idx}].operation"),
                                    "message": "operation de control_variables deve estar entre 0 e 4.",
                                }));
                            }
                        }
                        "enemy_appear" => {
                            let m_idx = cmd
                                .get("member_index")
                                .and_then(Value::as_u64)
                                .unwrap_or(99);
                            if m_idx as usize >= members_len {
                                errors.push(json!({
                                    "code": "troop_command_member_index_out_of_range",
                                    "field": format!("creation.pages[{p_idx}].commands[{c_idx}].member_index"),
                                    "message": "member_index deve referenciar um membro válido da tropa.",
                                }));
                            }
                        }
                        _ => {
                            errors.push(json!({
                                "code": "troop_command_unsupported",
                                "field": format!("creation.pages[{p_idx}].commands[{c_idx}].kind"),
                                "message": format!("Comando de batalha '{kind}' fora do escopo homologado (show_message, control_switches, control_variables, enemy_appear)."),
                            }));
                        }
                    }
                }
            }
        }
    }

    if let Some(profile) = creation.get("default_profile").and_then(Value::as_str)
        && profile != TROOP_DEFAULT_PROFILE
    {
        errors.push(json!({
            "code": "troop_default_profile_invalid",
            "field": "creation.default_profile",
            "message": format!("default_profile deve ser '{TROOP_DEFAULT_PROFILE}'."),
        }));
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcf_lossless::{append_database_troop, database_troop_record_count};
    use std::collections::{BTreeMap, BTreeSet};

    fn sample_context() -> ProposalContextIndex {
        let mut ids = BTreeMap::new();
        ids.insert("troops".to_owned(), [1].into_iter().collect());
        ids.insert("enemies".to_owned(), [1, 2].into_iter().collect());
        ids.insert("terrains".to_owned(), [1, 2].into_iter().collect());
        ids.insert("switches".to_owned(), [1, 2].into_iter().collect());
        ids.insert("variables".to_owned(), [1].into_iter().collect());
        ids.insert("actors".to_owned(), [1].into_iter().collect());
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
    fn validate_troop_creation_accepts_valid_and_rejects_invalid_coords_refs_and_opcodes() {
        let ctx = sample_context();
        let valid = json!({
            "kind": "troop",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_troop_id": 2,
                    "name": "TroopQA",
                    "encoding": "ascii",
                    "members": [
                        {"enemy_id": 1, "x": 120, "y": 90},
                        {"enemy_id": 2, "x": 200, "y": 130, "invisible": true}
                    ],
                    "terrain_set": [true, false],
                    "pages": [
                        {
                            "condition": {"turn": true, "turn_a": 1, "turn_b": 0},
                            "commands": [
                                {"kind": "show_message", "lines": ["Ambush!"]},
                                {"kind": "enemy_appear", "member_index": 1},
                                {"kind": "control_switches", "switch_id": 1, "value": true}
                            ]
                        }
                    ],
                    "default_profile": TROOP_DEFAULT_PROFILE
                }
            }
        });
        assert!(validate_troop_creation(&ctx, &valid, None, "none").is_empty());

        let bad = json!({
            "kind": "troop",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_troop_id": 1,
                    "name": "TroopNameOverTwenty21",
                    "encoding": "ascii",
                    "members": [
                        {"enemy_id": 999, "x": 321, "y": 241}
                    ],
                    "terrain_set": [true, false, true],
                    "pages": [
                        {
                            "condition": {"switch_a": true, "switch_a_id": 99, "enemy_hp": true, "enemy_id": 2},
                            "commands": [
                                {"kind": "call_common_event"}
                            ]
                        }
                    ],
                    "default_profile": "wrong"
                }
            }
        });
        let errs = validate_troop_creation(&ctx, &bad, None, "none");
        let codes: BTreeSet<&str> = errs
            .iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str))
            .collect();
        assert!(codes.contains("troop_id_collision"));
        assert!(codes.contains("troop_name_invalid"));
        assert!(codes.contains("troop_member_enemy_missing"));
        assert!(codes.contains("troop_member_x_out_of_bounds"));
        assert!(codes.contains("troop_member_y_out_of_bounds"));
        assert!(codes.contains("troop_terrain_set_exceeds_database"));
        assert!(codes.contains("troop_page_switch_a_missing"));
        assert!(codes.contains("troop_page_member_index_out_of_range"));
        assert!(codes.contains("troop_command_unsupported"));
        assert!(codes.contains("troop_default_profile_invalid"));
    }

    #[test]
    fn append_database_troop_roundtrips_binary_chunks_and_count() {
        let mut ldb = b"\x0bLcfDataBase".to_vec();
        let t1 = vec![0x01, 0x05, b'T', b'e', b's', b't', b'1', 0x00];
        let mut troops_payload = vec![0x01, 0x01];
        troops_payload.extend(t1);
        ldb.push(0x0f);
        ldb.push(troops_payload.len() as u8);
        ldb.extend(troops_payload);
        ldb.push(0x00);

        assert_eq!(database_troop_record_count(&ldb).unwrap(), 1);
        let members = [NewDatabaseTroopMember {
            enemy_id: 1,
            x: 120,
            y: 100,
            invisible: false,
        }];
        let pages = [NewDatabaseTroopPage {
            condition: NewDatabaseTroopPageCondition {
                turn: true,
                turn_a: 1,
                ..Default::default()
            },
            commands: vec![NewDatabaseTroopCommand::ShowMessage {
                lines: vec![b"Ambush!".to_vec()],
            }],
        }];
        let new_troop = NewDatabaseTroop {
            id: 2,
            name: b"TroopQA",
            members: &members,
            auto_alignment: false,
            terrain_set: &[true, false],
            appear_randomly: false,
            pages: &pages,
        };
        let rewritten = append_database_troop(&ldb, &new_troop).unwrap();
        assert_eq!(database_troop_record_count(&rewritten).unwrap(), 2);
    }
}
