use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use crate::lcf_binary::encode_varint;

pub const MAX_TROOP_COUNT: u32 = 5000;
pub const MAX_TROOP_NAME_BYTES: usize = 20;
pub const MAX_TROOP_MEMBERS: usize = 8;
pub const MAX_TROOP_X: u32 = 320;
pub const MAX_TROOP_Y: u32 = 240;
pub const MAX_TROOP_PAGES: usize = 99;
pub const MAX_TROOP_MESSAGE_LINE_BYTES: usize = 50;
pub const TROOP_DEFAULT_PROFILE: &str = "rpgmaker2003-steam-1.1.2.1-troop-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseTroopMember {
    pub enemy_id: u32,
    pub x: u32,
    pub y: u32,
    pub invisible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseTroopPageCondition {
    pub switch_a: bool,
    pub switch_b: bool,
    pub variable: bool,
    pub turn: bool,
    pub fatigue: bool,
    pub enemy_hp: bool,
    pub actor_hp: bool,
    pub turn_enemy: bool,
    pub turn_actor: bool,
    pub command_actor: bool,
    pub switch_a_id: u32,
    pub switch_b_id: u32,
    pub variable_id: u32,
    pub variable_value: i32,
    pub turn_a: u32,
    pub turn_b: u32,
    pub fatigue_min: u8,
    pub fatigue_max: u8,
    pub enemy_id: u32,
    pub enemy_hp_min: u8,
    pub enemy_hp_max: u8,
    pub actor_id: u32,
    pub actor_hp_min: u8,
    pub actor_hp_max: u8,
    pub turn_enemy_id: u32,
    pub turn_enemy_a: u32,
    pub turn_enemy_b: u32,
    pub turn_actor_id: u32,
    pub turn_actor_a: u32,
    pub turn_actor_b: u32,
    pub command_actor_id: u32,
    pub command_id: u32,
}

impl Default for NewDatabaseTroopPageCondition {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewDatabaseTroopCommand {
    ShowMessage {
        lines: Vec<Vec<u8>>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseTroopPage {
    pub condition: NewDatabaseTroopPageCondition,
    pub commands: Vec<NewDatabaseTroopCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseTroop<'a> {
    pub id: u32,
    pub name: &'a [u8],
    pub members: &'a [NewDatabaseTroopMember],
    pub auto_alignment: bool,
    pub terrain_set: &'a [bool],
    pub appear_randomly: bool,
    pub pages: &'a [NewDatabaseTroopPage],
}

pub fn database_troop_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.troops")
}

pub fn append_database_troop(
    input: &[u8],
    troop: &NewDatabaseTroop<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_troop_fields(troop)?;
    let record = encode_database_troop(troop)?;
    let prefix = format!("Database.troops[id={}].Troop.", troop.id);
    let (rewritten, after) = append_database_record(
        input,
        "Database.troops",
        &prefix,
        "troop",
        troop.id,
        &record,
    )?;
    let name_path = format!("{prefix}name");
    if unique_chunk(&after, &name_path)?.size != troop.name.len() {
        return Err(error(
            "troop_creation_postcondition_failed",
            "Re-auditing RPG_RT.ldb did not confirm the appended Troop name.",
        ));
    }
    Ok(rewritten)
}

fn validate_new_troop_fields(troop: &NewDatabaseTroop<'_>) -> Result<(), LosslessEditError> {
    if troop.id == 0 || troop.id > MAX_TROOP_COUNT {
        return Err(error(
            "troop_id_out_of_range",
            "new_troop_id must be within 1..=5000.",
        ));
    }
    if troop.name.is_empty()
        || troop.name.len() > MAX_TROOP_NAME_BYTES
        || troop.name.iter().all(|b| b.is_ascii_whitespace())
        || troop.name.iter().any(|&b| b < 0x20 || b == 0x7f)
    {
        return Err(error(
            "troop_name_invalid",
            "Troop name must be non-empty and 1..=20 bytes without control chars.",
        ));
    }
    if troop.members.is_empty() || troop.members.len() > MAX_TROOP_MEMBERS {
        return Err(error(
            "troop_members_count_invalid",
            "Troop must contain 1..=8 members.",
        ));
    }
    for member in troop.members {
        if member.enemy_id == 0 || member.enemy_id > MAX_TROOP_COUNT {
            return Err(error(
                "troop_member_enemy_id_out_of_range",
                "TroopMember enemy_id must be within 1..=5000.",
            ));
        }
        if member.x > MAX_TROOP_X || member.y > MAX_TROOP_Y {
            return Err(error(
                "troop_member_position_out_of_bounds",
                "TroopMember coordinates must fit within RM2K3 battle viewport (x: 0..=320, y: 0..=240).",
            ));
        }
    }
    if troop.pages.len() > MAX_TROOP_PAGES {
        return Err(error(
            "troop_pages_count_invalid",
            "Troop pages cannot exceed 99.",
        ));
    }
    for page in troop.pages {
        let c = &page.condition;
        if c.fatigue_min > 100
            || c.fatigue_max > 100
            || c.fatigue_min > c.fatigue_max
            || c.enemy_hp_min > 100
            || c.enemy_hp_max > 100
            || c.enemy_hp_min > c.enemy_hp_max
            || c.actor_hp_min > 100
            || c.actor_hp_max > 100
            || c.actor_hp_min > c.actor_hp_max
        {
            return Err(error(
                "troop_page_condition_range_invalid",
                "TroopPageCondition percentage ranges must be within 0..=100 with min <= max.",
            ));
        }
        if c.enemy_id as usize >= troop.members.len()
            || c.turn_enemy_id as usize >= troop.members.len()
        {
            return Err(error(
                "troop_page_condition_member_index_out_of_range",
                "TroopPageCondition enemy_id/turn_enemy_id must reference a valid member index (0..members.len()).",
            ));
        }
        for cmd in &page.commands {
            match cmd {
                NewDatabaseTroopCommand::ShowMessage { lines } => {
                    if lines.is_empty() || lines.len() > 4 {
                        return Err(error(
                            "troop_command_show_message_invalid",
                            "ShowMessage must contain 1..=4 lines.",
                        ));
                    }
                    for line in lines {
                        if line.is_empty()
                            || line.len() > MAX_TROOP_MESSAGE_LINE_BYTES
                            || line.iter().any(|&b| b < 0x20 || b == 0x7f)
                        {
                            return Err(error(
                                "troop_command_message_line_invalid",
                                "Each ShowMessage line must be 1..=50 bytes without control chars.",
                            ));
                        }
                    }
                }
                NewDatabaseTroopCommand::ControlSwitches { switch_id, .. } => {
                    if *switch_id == 0 || *switch_id > MAX_TROOP_COUNT {
                        return Err(error(
                            "troop_command_switch_id_out_of_range",
                            "ControlSwitches switch_id must be within 1..=5000.",
                        ));
                    }
                }
                NewDatabaseTroopCommand::ControlVariables {
                    variable_id,
                    operation,
                    ..
                } => {
                    if *variable_id == 0 || *variable_id > MAX_TROOP_COUNT || *operation > 4 {
                        return Err(error(
                            "troop_command_variable_invalid",
                            "ControlVariables variable_id must be 1..=5000 and operation 0..=4.",
                        ));
                    }
                }
                NewDatabaseTroopCommand::EnemyAppear { member_index } => {
                    if *member_index as usize >= troop.members.len() {
                        return Err(error(
                            "troop_command_member_index_out_of_range",
                            "EnemyAppear member_index must be within 0..members.len().",
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn push_event_command(buf: &mut Vec<u8>, code: u32, indent: u32, text: &[u8], params: &[i32]) {
    buf.extend(encode_varint(code));
    buf.extend(encode_varint(indent));
    buf.extend(encode_varint(text.len() as u32));
    buf.extend_from_slice(text);
    buf.extend(encode_varint(params.len() as u32));
    for &param in params {
        buf.extend(encode_varint(param as u32));
    }
}

fn encode_page_condition(c: &NewDatabaseTroopPageCondition) -> Vec<u8> {
    let mut flags: u16 = 0;
    if c.switch_a {
        flags |= 1 << 0;
    }
    if c.switch_b {
        flags |= 1 << 1;
    }
    if c.variable {
        flags |= 1 << 2;
    }
    if c.turn {
        flags |= 1 << 3;
    }
    if c.fatigue {
        flags |= 1 << 4;
    }
    if c.enemy_hp {
        flags |= 1 << 5;
    }
    if c.actor_hp {
        flags |= 1 << 6;
    }
    if c.turn_enemy {
        flags |= 1 << 7;
    }
    if c.turn_actor {
        flags |= 1 << 8;
    }
    if c.command_actor {
        flags |= 1 << 9;
    }
    let mut buf = Vec::new();
    push_chunk(&mut buf, 0x01, &flags.to_le_bytes());
    if c.switch_a_id != 1 {
        push_chunk(&mut buf, 0x02, &encode_varint(c.switch_a_id));
    }
    if c.switch_b_id != 1 {
        push_chunk(&mut buf, 0x03, &encode_varint(c.switch_b_id));
    }
    if c.variable_id != 1 {
        push_chunk(&mut buf, 0x04, &encode_varint(c.variable_id));
    }
    if c.variable_value != 0 {
        push_chunk(&mut buf, 0x05, &encode_varint(c.variable_value as u32));
    }
    if c.turn_a != 0 {
        push_chunk(&mut buf, 0x06, &encode_varint(c.turn_a));
    }
    if c.turn_b != 0 {
        push_chunk(&mut buf, 0x07, &encode_varint(c.turn_b));
    }
    if c.fatigue_min != 0 {
        push_chunk(&mut buf, 0x08, &encode_varint(u32::from(c.fatigue_min)));
    }
    if c.fatigue_max != 100 {
        push_chunk(&mut buf, 0x09, &encode_varint(u32::from(c.fatigue_max)));
    }
    if c.enemy_id != 0 {
        push_chunk(&mut buf, 0x0a, &encode_varint(c.enemy_id));
    }
    if c.enemy_hp_min != 0 {
        push_chunk(&mut buf, 0x0b, &encode_varint(u32::from(c.enemy_hp_min)));
    }
    if c.enemy_hp_max != 100 {
        push_chunk(&mut buf, 0x0c, &encode_varint(u32::from(c.enemy_hp_max)));
    }
    if c.actor_id != 1 {
        push_chunk(&mut buf, 0x0d, &encode_varint(c.actor_id));
    }
    if c.actor_hp_min != 0 {
        push_chunk(&mut buf, 0x0e, &encode_varint(u32::from(c.actor_hp_min)));
    }
    if c.actor_hp_max != 100 {
        push_chunk(&mut buf, 0x0f, &encode_varint(u32::from(c.actor_hp_max)));
    }
    if c.turn_enemy_id != 0 {
        push_chunk(&mut buf, 0x10, &encode_varint(c.turn_enemy_id));
    }
    if c.turn_enemy_a != 0 {
        push_chunk(&mut buf, 0x11, &encode_varint(c.turn_enemy_a));
    }
    if c.turn_enemy_b != 0 {
        push_chunk(&mut buf, 0x12, &encode_varint(c.turn_enemy_b));
    }
    if c.turn_actor_id != 1 {
        push_chunk(&mut buf, 0x13, &encode_varint(c.turn_actor_id));
    }
    if c.turn_actor_a != 0 {
        push_chunk(&mut buf, 0x14, &encode_varint(c.turn_actor_a));
    }
    if c.turn_actor_b != 0 {
        push_chunk(&mut buf, 0x15, &encode_varint(c.turn_actor_b));
    }
    if c.command_actor_id != 1 {
        push_chunk(&mut buf, 0x16, &encode_varint(c.command_actor_id));
    }
    if c.command_id != 1 {
        push_chunk(&mut buf, 0x17, &encode_varint(c.command_id));
    }
    buf.extend(encode_varint(0));
    buf
}

fn encode_database_troop(troop: &NewDatabaseTroop<'_>) -> Result<Vec<u8>, LosslessEditError> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, troop.name);

    let mut members_buf = encode_varint(troop.members.len() as u32);
    for (idx, member) in troop.members.iter().enumerate() {
        members_buf.extend(encode_varint((idx + 1) as u32));
        if member.enemy_id != 1 {
            push_chunk(&mut members_buf, 0x01, &encode_varint(member.enemy_id));
        }
        push_chunk(&mut members_buf, 0x02, &encode_varint(member.x));
        push_chunk(&mut members_buf, 0x03, &encode_varint(member.y));
        if member.invisible {
            push_chunk(&mut members_buf, 0x04, &encode_varint(1));
        }
        members_buf.extend(encode_varint(0));
    }
    push_chunk(&mut record, 0x02, &members_buf);

    if troop.auto_alignment {
        push_chunk(&mut record, 0x03, &encode_varint(1));
    }
    if troop.terrain_set.is_empty() {
        push_chunk(&mut record, 0x05, &[]);
    } else {
        push_chunk(
            &mut record,
            0x04,
            &encode_varint(troop.terrain_set.len() as u32),
        );
        let bytes: Vec<u8> = troop
            .terrain_set
            .iter()
            .map(|&b| if b { 1 } else { 0 })
            .collect();
        push_chunk(&mut record, 0x05, &bytes);
    }
    if troop.appear_randomly {
        push_chunk(&mut record, 0x06, &encode_varint(1));
    }

    let pages_slice: Vec<NewDatabaseTroopPage> = if troop.pages.is_empty() {
        vec![NewDatabaseTroopPage {
            condition: NewDatabaseTroopPageCondition::default(),
            commands: Vec::new(),
        }]
    } else {
        troop.pages.to_vec()
    };
    let mut pages_buf = encode_varint(pages_slice.len() as u32);
    for (idx, page) in pages_slice.iter().enumerate() {
        pages_buf.extend(encode_varint((idx + 1) as u32));
        let cond_bytes = encode_page_condition(&page.condition);
        push_chunk(&mut pages_buf, 0x02, &cond_bytes);

        let mut cmds_buf = Vec::new();
        for cmd in &page.commands {
            match cmd {
                NewDatabaseTroopCommand::ShowMessage { lines } => {
                    push_event_command(&mut cmds_buf, 10110, 0, &lines[0], &[]);
                    for line in &lines[1..] {
                        push_event_command(&mut cmds_buf, 20110, 0, line, &[]);
                    }
                }
                NewDatabaseTroopCommand::ControlSwitches { switch_id, value } => {
                    let sw = i32::try_from(*switch_id).map_err(|_| {
                        error("troop_command_switch_id_out_of_range", "Invalid switch_id")
                    })?;
                    push_event_command(
                        &mut cmds_buf,
                        10210,
                        0,
                        b"",
                        &[0, sw, sw, if *value { 0 } else { 1 }],
                    );
                }
                NewDatabaseTroopCommand::ControlVariables {
                    variable_id,
                    operation,
                    value,
                } => {
                    let var = i32::try_from(*variable_id).map_err(|_| {
                        error("troop_command_variable_invalid", "Invalid variable_id")
                    })?;
                    push_event_command(
                        &mut cmds_buf,
                        10220,
                        0,
                        b"",
                        &[0, var, var, i32::from(*operation), 0, *value, 0],
                    );
                }
                NewDatabaseTroopCommand::EnemyAppear { member_index } => {
                    let idx_i32 = i32::try_from(*member_index).map_err(|_| {
                        error(
                            "troop_command_member_index_out_of_range",
                            "Invalid member_index",
                        )
                    })?;
                    push_event_command(&mut cmds_buf, 13210, 0, b"", &[idx_i32]);
                }
            }
        }
        push_event_command(&mut cmds_buf, 0, 0, b"", &[]);
        push_chunk(&mut pages_buf, 0x0b, &encode_varint(cmds_buf.len() as u32));
        push_chunk(&mut pages_buf, 0x0c, &cmds_buf);
        pages_buf.extend(encode_varint(0));
    }
    push_chunk(&mut record, 0x0b, &pages_buf);

    record.extend(encode_varint(0));
    Ok(record)
}
