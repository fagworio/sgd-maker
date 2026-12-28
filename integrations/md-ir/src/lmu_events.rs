use crate::model::{
    IrChoiceCancelMode, IrCompareOp, IrConditionKind, IrEventCommand, IrEventLayer, IrEventPage,
    IrEventTrigger, IrMapEvent, IrMoveCommand, IrMoveRoute, IrNpcGraphic, IrPageCondition,
    IrSwitchOp, IrVariableOp, IrVariableOperand,
};
use sgd_maker_project_core::lcf_parser::{ParsedEventCommand, parse_move_route_bytes};

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u32, String> {
    let mut val = 0u32;
    loop {
        let b = *buf
            .get(*pos)
            .ok_or_else(|| "unexpected EOF reading LCF varint".to_owned())?;
        *pos += 1;
        val = (val << 7) | u32::from(b & 0x7f);
        if (b & 0x80) == 0 {
            return Ok(val);
        }
    }
}

fn read_chunks<'a>(buf: &'a [u8], pos: &mut usize) -> Result<Vec<(u32, &'a [u8])>, String> {
    let mut chunks = Vec::new();
    while *pos < buf.len() {
        let tag = read_varint(buf, pos)?;
        if tag == 0 {
            break;
        }
        let len = read_varint(buf, pos)? as usize;
        let end = pos
            .checked_add(len)
            .ok_or_else(|| "LCF chunk length overflow".to_owned())?;
        let slice = buf
            .get(*pos..end)
            .ok_or_else(|| format!("LCF chunk {tag:#x} exceeds buffer"))?;
        *pos = end;
        chunks.push((tag, slice));
    }
    Ok(chunks)
}

fn skip_lcf_header(buf: &[u8]) -> Result<usize, String> {
    let mut pos = 0usize;
    let len = read_varint(buf, &mut pos)? as usize;
    let end = pos + len;
    if end > buf.len() {
        return Err("LCF header exceeds buffer".to_owned());
    }
    Ok(end)
}

fn decode_u32_scalar(bytes: &[u8]) -> Result<u32, String> {
    let mut pos = 0usize;
    read_varint(bytes, &mut pos)
}

fn decode_bool_scalar(bytes: &[u8]) -> Result<bool, String> {
    Ok(decode_u32_scalar(bytes)? != 0)
}

fn parse_condition(bytes: &[u8]) -> Result<IrPageCondition, String> {
    let mut pos = 0usize;
    let chunks = read_chunks(bytes, &mut pos)?;
    let mut flags = 0u32;
    let mut switch_a_id = 1u32;
    let mut switch_b_id = 1u32;
    let mut variable_id = 1u32;
    let mut variable_value = 0i32;
    let mut compare_op = 1i32; // RM2K3 default: >=

    for (tag, val) in chunks {
        match tag {
            0x01 => flags = decode_u32_scalar(val)?,
            0x02 => switch_a_id = decode_u32_scalar(val)?,
            0x03 => switch_b_id = decode_u32_scalar(val)?,
            0x04 => variable_id = decode_u32_scalar(val)?,
            0x05 => variable_value = decode_u32_scalar(val)? as i32,
            0x0a => compare_op = decode_u32_scalar(val)? as i32,
            _ => {}
        }
    }

    Ok(IrPageCondition {
        switch_a_id: if (flags & 0x01) != 0 {
            Some(switch_a_id)
        } else {
            None
        },
        switch_b_id: if (flags & 0x02) != 0 {
            Some(switch_b_id)
        } else {
            None
        },
        variable_id: if (flags & 0x04) != 0 {
            Some(variable_id)
        } else {
            None
        },
        variable_value,
        compare_op: if (flags & 0x04) != 0 {
            Some(IrCompareOp::from_rm2k3(compare_op))
        } else {
            None
        },
    })
}

fn parse_raw_command(code: i32, indent: i32, text: String, params: Vec<i32>) -> IrEventCommand {
    let p = |idx: usize| params.get(idx).copied().unwrap_or(0);
    match code {
        0 | 10 => IrEventCommand::End,
        10110 | 20110 => IrEventCommand::ShowMessage { lines: vec![text] },
        10140 => {
            let options = text.split('/').map(ToOwned::to_owned).collect();
            let cancel_mode = match p(0) {
                0 => IrChoiceCancelMode::Disallow,
                5 => IrChoiceCancelMode::Branch,
                n if (1..=4).contains(&n) => IrChoiceCancelMode::Choice((n - 1) as u8),
                _ => IrChoiceCancelMode::Disallow,
            };
            IrEventCommand::ShowChoices {
                options,
                cancel_mode,
            }
        }
        20140 => IrEventCommand::ChoiceOption {
            option_index: p(0).max(0) as u8,
            label: text,
        },
        20141 => IrEventCommand::ChoiceEnd,
        10210 => {
            let switch_id = p(1).max(1) as u32;
            let op = match p(3) {
                0 => IrSwitchOp::SetOn,
                1 => IrSwitchOp::SetOff,
                _ => IrSwitchOp::Toggle,
            };
            IrEventCommand::ControlSwitch { switch_id, op }
        }
        10220 => {
            let variable_id = p(1).max(1) as u32;
            let op = match p(3) {
                0 => IrVariableOp::Set,
                1 => IrVariableOp::Add,
                2 => IrVariableOp::Sub,
                3 => IrVariableOp::Mul,
                4 => IrVariableOp::Div,
                _ => IrVariableOp::Mod,
            };
            let operand = if p(4) == 1 {
                IrVariableOperand::Variable(p(5).max(1) as u32)
            } else {
                IrVariableOperand::Constant(p(5))
            };
            IrEventCommand::ControlVariable {
                variable_id,
                op,
                operand,
            }
        }
        12010 => {
            let has_else = p(5) != 0;
            match p(0) {
                0 => IrEventCommand::ConditionalBranch {
                    condition: IrConditionKind::Switch {
                        switch_id: p(1).max(1) as u32,
                        expected_on: p(2) == 0,
                    },
                    has_else,
                },
                1 => {
                    let operand = if p(2) == 1 {
                        IrVariableOperand::Variable(p(3).max(1) as u32)
                    } else {
                        IrVariableOperand::Constant(p(3))
                    };
                    IrEventCommand::ConditionalBranch {
                        condition: IrConditionKind::Variable {
                            variable_id: p(1).max(1) as u32,
                            op: IrCompareOp::from_rm2k3(p(4)),
                            operand,
                        },
                        has_else,
                    }
                }
                _ => IrEventCommand::Unsupported {
                    opcode: code,
                    indent,
                    text,
                    parameters: params,
                },
            }
        }
        22010 => IrEventCommand::ElseBranch,
        22011 => IrEventCommand::EndBranch,
        11410 => {
            // RM2K3 stores tenths of a second; at 60Hz each tenth is 6 frames.
            let frames = if p(1) != 0 {
                0
            } else {
                (p(0).max(0) as u32).saturating_mul(6)
            };
            IrEventCommand::Wait { frames }
        }
        10810 => IrEventCommand::TransferPlayer {
            map_id: p(0).max(1) as u32,
            x: p(1).max(0) as u32,
            y: p(2).max(0) as u32,
            direction: p(3).max(0) as u8,
        },
        5001 => IrEventCommand::OpenLoadMenu,
        11910 => IrEventCommand::OpenSaveMenu,
        10130 => IrEventCommand::ChangeFaceGraphic {
            face_name: text,
            face_index: p(0).clamp(0, 255) as u8,
            position: p(1).clamp(0, 255) as u8,
            flipped: p(2) != 0,
        },
        10150 => IrEventCommand::InputNumber {
            digits: p(0).clamp(1, 7) as u8,
            variable_id: p(1).max(1) as u32,
        },
        11030 => IrEventCommand::TintScreen {
            red: p(0).clamp(0, 200) as u8,
            green: p(1).clamp(0, 200) as u8,
            blue: p(2).clamp(0, 200) as u8,
            saturation: p(3).clamp(0, 200) as u8,
            frames: (p(4).max(0) as u32).saturating_mul(6),
            wait: p(5) != 0,
        },
        11110 => IrEventCommand::ShowPicture {
            picture_id: p(0).clamp(1, 255) as u8,
            name: text,
            x: p(2),
            y: p(3),
        },
        11120 => IrEventCommand::MovePicture {
            picture_id: p(0).clamp(1, 255) as u8,
            x: p(2),
            y: p(3),
            frames: (p(14).max(0) as u32).saturating_mul(6),
            wait: p(15) != 0,
        },
        11130 => IrEventCommand::ErasePicture {
            picture_id: p(0).clamp(1, 255) as u8,
        },
        11330 => IrEventCommand::MoveEvent {
            target_id: p(0).max(0) as u32,
            step_count: params.len().saturating_sub(4).min(255) as u8,
        },
        11960 => IrEventCommand::ChangeMenuAccess { allow: p(0) != 0 },
        12330 if p(0) == 0 => IrEventCommand::CallCommonEvent {
            common_event_id: p(1).max(1) as u32,
        },
        12110 => IrEventCommand::Label {
            id: p(0).max(0) as u32,
        },
        12120 => IrEventCommand::JumpToLabel {
            id: p(0).max(0) as u32,
        },
        12320 => IrEventCommand::EraseEvent,
        12410 | 22410 => IrEventCommand::Comment,
        _ => IrEventCommand::Unsupported {
            opcode: code,
            indent,
            text,
            parameters: params,
        },
    }
}

fn parse_event_commands(bytes: &[u8]) -> Result<Vec<IrEventCommand>, String> {
    let mut pos = 0usize;
    let mut commands = Vec::new();
    while pos < bytes.len() {
        let code = read_varint(bytes, &mut pos)? as i32;
        let indent = read_varint(bytes, &mut pos)? as i32;
        let str_len = read_varint(bytes, &mut pos)? as usize;
        let str_end = pos
            .checked_add(str_len)
            .ok_or_else(|| "event command string overflow".to_owned())?;
        let str_bytes = bytes
            .get(pos..str_end)
            .ok_or_else(|| "event command string exceeds buffer".to_owned())?;
        pos = str_end;
        let text = String::from_utf8_lossy(str_bytes).into_owned();
        let param_count = read_varint(bytes, &mut pos)? as usize;
        let mut params = Vec::with_capacity(param_count);
        for _ in 0..param_count {
            params.push(read_varint(bytes, &mut pos)? as i32);
        }

        let cmd = parse_raw_command(code, indent, text, params);
        // Merge consecutive RM2K3 ShowMessage_2 (20110) lines into preceding ShowMessage.
        if code == 20110
            && let Some(IrEventCommand::ShowMessage { lines }) = commands.last_mut()
            && let IrEventCommand::ShowMessage {
                lines: mut extra_lines,
            } = cmd
        {
            lines.append(&mut extra_lines);
            continue;
        }
        commands.push(cmd);
    }
    normalize_choice_options(&mut commands)?;
    Ok(commands)
}

pub(crate) fn lower_event_commands(
    raw_commands: &[ParsedEventCommand],
) -> Result<Vec<IrEventCommand>, String> {
    let mut commands = Vec::new();
    for raw in raw_commands {
        let cmd = parse_raw_command(
            raw.code,
            raw.indent,
            raw.text.clone(),
            raw.parameters.clone(),
        );
        if raw.code == 20110
            && let Some(IrEventCommand::ShowMessage { lines }) = commands.last_mut()
            && let IrEventCommand::ShowMessage {
                lines: mut extra_lines,
            } = cmd
        {
            lines.append(&mut extra_lines);
            continue;
        }
        commands.push(cmd);
    }
    normalize_choice_options(&mut commands)?;
    Ok(commands)
}

fn normalize_choice_options(commands: &mut [IrEventCommand]) -> Result<(), String> {
    let mut stack: Vec<(usize, Vec<(u8, String)>)> = Vec::new();
    for command_index in 0..commands.len() {
        match commands[command_index].clone() {
            IrEventCommand::ShowChoices { .. } => stack.push((command_index, Vec::new())),
            IrEventCommand::ChoiceOption {
                option_index,
                label,
            } => {
                if let Some((_, branch_options)) = stack.last_mut() {
                    branch_options.push((option_index, label));
                }
            }
            IrEventCommand::ChoiceEnd => {
                let Some((show_choices_index, branch_options)) = stack.pop() else {
                    continue;
                };
                if branch_options.is_empty() {
                    continue;
                }
                let option_count = branch_options
                    .iter()
                    .map(|(index, _)| usize::from(*index) + 1)
                    .max()
                    .expect("non-empty branch options");
                let mut options = vec![None; option_count];
                for (option_index, label) in branch_options {
                    let slot = &mut options[usize::from(option_index)];
                    if slot.replace(label).is_some() {
                        return Err(format!(
                            "duplicate RM2K3 choice option index {option_index} at command {command_index}"
                        ));
                    }
                }
                if options.iter().any(Option::is_none) {
                    return Err(format!(
                        "non-contiguous RM2K3 choice option indexes at command {command_index}"
                    ));
                }
                if let IrEventCommand::ShowChoices {
                    options: source_options,
                    ..
                } = &mut commands[show_choices_index]
                {
                    *source_options = options.into_iter().flatten().collect();
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn parse_event_page(id: u32, bytes: &[u8]) -> Result<IrEventPage, String> {
    let mut pos = 0usize;
    let chunks = read_chunks(bytes, &mut pos)?;
    let mut condition = IrPageCondition::default();
    let mut graphic = IrNpcGraphic::default();
    let mut trigger = IrEventTrigger::ActionKey;
    let mut layer = IrEventLayer::SameLevel;
    let mut overlap_forbidden = false;
    let mut move_route = None;
    let mut commands = Vec::new();

    for (tag, val) in chunks {
        match tag {
            0x02 => condition = parse_condition(val)?,
            0x15 => graphic.character_name = String::from_utf8_lossy(val).into_owned(),
            0x16 => graphic.character_index = decode_u32_scalar(val)?,
            0x17 => graphic.direction = decode_u32_scalar(val)? as u8,
            0x18 => graphic.pattern = decode_u32_scalar(val)? as u8,
            0x19 => graphic.translucent = decode_bool_scalar(val)?,
            0x21 => trigger = IrEventTrigger::from_rm2k3(decode_u32_scalar(val)?),
            0x22 => layer = IrEventLayer::from_rm2k3(decode_u32_scalar(val)?),
            0x23 => overlap_forbidden = decode_bool_scalar(val)?,
            0x29 => {
                let parsed = parse_move_route_bytes(val)?;
                move_route = Some(IrMoveRoute {
                    commands: parsed
                        .commands
                        .into_iter()
                        .map(|c| IrMoveCommand {
                            code: c.code,
                            string_param: c.string_param,
                            parameters: c.parameters,
                            known: c.known,
                        })
                        .collect(),
                    repeat: parsed.repeat,
                    skippable: parsed.skippable,
                });
            }
            0x34 => commands = parse_event_commands(val)?,
            _ => {}
        }
    }

    Ok(IrEventPage {
        id,
        condition,
        graphic,
        trigger,
        layer,
        overlap_forbidden,
        move_route,
        commands,
    })
}

/// Parses `Map.events` (`0x51`) from a raw RM2K3 `.lmu` file strictly in read-only mode.
pub fn parse_lmu_events(lmu_bytes: &[u8]) -> Result<Vec<IrMapEvent>, String> {
    let mut pos = skip_lcf_header(lmu_bytes)?;
    let root_chunks = read_chunks(lmu_bytes, &mut pos)?;
    let mut events = Vec::new();

    for (tag, val) in root_chunks {
        if tag != 0x51 {
            continue;
        }
        let mut epos = 0usize;
        let count = read_varint(val, &mut epos)?;
        for _ in 0..count {
            let ev_id = read_varint(val, &mut epos)?;
            let ev_chunks = read_chunks(val, &mut epos)?;
            let mut name = String::new();
            let mut x = 0u32;
            let mut y = 0u32;
            let mut pages = Vec::new();

            for (etag, eval) in ev_chunks {
                match etag {
                    0x01 => name = String::from_utf8_lossy(eval).into_owned(),
                    0x02 => x = decode_u32_scalar(eval)?,
                    0x03 => y = decode_u32_scalar(eval)?,
                    0x05 => {
                        let mut ppos = 0usize;
                        let pcount = read_varint(eval, &mut ppos)?;
                        for _ in 0..pcount {
                            let pid = read_varint(eval, &mut ppos)?;
                            let start = ppos;
                            // Advance past page chunks to slice the exact page payload.
                            let _ = read_chunks(eval, &mut ppos)?;
                            pages.push(parse_event_page(pid, &eval[start..ppos])?);
                        }
                    }
                    _ => {}
                }
            }
            pages.sort_by_key(|p| p.id);
            events.push(IrMapEvent {
                id: ev_id,
                name,
                x,
                y,
                pages,
            });
        }
    }

    events.sort_by_key(|e| e.id);
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::{parse_event_commands, parse_raw_command};
    use serde_json::json;

    fn encode_varint(value: u32, bytes: &mut Vec<u8>) {
        let mut groups = vec![(value & 0x7f) as u8];
        let mut remaining = value >> 7;
        while remaining != 0 {
            groups.push((remaining & 0x7f) as u8);
            remaining >>= 7;
        }
        for index in (0..groups.len()).rev() {
            let continuation = if index > 0 { 0x80 } else { 0 };
            bytes.push(groups[index] | continuation);
        }
    }

    fn append_command(code: u32, indent: u32, text: &str, params: &[u32], bytes: &mut Vec<u8>) {
        encode_varint(code, bytes);
        encode_varint(indent, bytes);
        encode_varint(text.len() as u32, bytes);
        bytes.extend_from_slice(text.as_bytes());
        encode_varint(params.len() as u32, bytes);
        for param in params {
            encode_varint(*param, bytes);
        }
    }

    #[test]
    fn opcode_11910_imports_as_open_save_menu_not_unsupported() {
        let command = parse_raw_command(11910, 0, String::new(), Vec::new());
        let serialized = serde_json::to_value(command).expect("serialized command");

        assert_eq!(serialized["kind"], json!("open_save_menu"));
    }

    #[test]
    fn opcode_5001_imports_as_open_load_menu_not_unsupported() {
        let command = parse_raw_command(5001, 0, String::new(), Vec::new());
        let serialized = serde_json::to_value(command).expect("serialized command");

        assert_eq!(serialized["kind"], json!("open_load_menu"));
    }

    #[test]
    fn show_choices_uses_following_branch_labels_and_count() {
        let mut bytes = Vec::new();
        append_command(10140, 0, "Choice prompt", &[0], &mut bytes);
        append_command(20140, 1, "First", &[0], &mut bytes);
        append_command(20140, 1, "Second", &[1], &mut bytes);
        append_command(20141, 0, "", &[], &mut bytes);
        append_command(0, 0, "", &[], &mut bytes);

        let commands = parse_event_commands(&bytes).expect("parsed event choices");

        let super::IrEventCommand::ShowChoices { options, .. } = &commands[0] else {
            panic!("first command should be ShowChoices");
        };
        assert_eq!(options, &["First", "Second"]);
    }
}
