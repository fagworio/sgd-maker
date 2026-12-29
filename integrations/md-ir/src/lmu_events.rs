use crate::model::{
    IrChoiceCancelMode, IrCompareOp, IrConditionKind, IrEventCommand, IrEventLayer, IrEventPage,
    IrEventTrigger, IrMapEvent, IrMoveCommand, IrMoveRoute, IrNpcGraphic, IrPageCondition,
    IrSwitchOp, IrUnknownChunk, IrVariableOp, IrVariableOperand,
};
use sgd_maker_project_core::lcf_parser::{
    ParsedEventCommand, ParsedPageCondition, parse_lmu_events_raw,
};

fn lower_page_condition(
    raw: &ParsedPageCondition,
    source_file: &str,
    ev_id: u32,
    page_id: u32,
    unknowns: &mut Vec<IrUnknownChunk>,
) -> IrPageCondition {
    let compare_op = if (raw.flags & 0x04) != 0 {
        match IrCompareOp::try_from_rm2k3(raw.compare_operator) {
            Ok(op) => Some(op),
            Err(code) => {
                unknowns.push(IrUnknownChunk {
                    source_file: source_file.to_owned(),
                    scope: format!("map_event_{ev_id}_page_{page_id}_unknown_compare_op"),
                    record_id: Some(page_id),
                    chunk_tag: code as u32,
                });
                None
            }
        }
    } else {
        None
    };
    IrPageCondition {
        switch_a_id: if (raw.flags & 0x01) != 0 {
            Some(raw.switch_a_id)
        } else {
            None
        },
        switch_b_id: if (raw.flags & 0x02) != 0 {
            Some(raw.switch_b_id)
        } else {
            None
        },
        variable_id: if (raw.flags & 0x04) != 0 {
            Some(raw.variable_id)
        } else {
            None
        },
        variable_value: raw.variable_value,
        compare_op,
    }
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
            use_vars: p(1) != 0,
            x: p(2),
            y: p(3),
        },
        11120 => IrEventCommand::MovePicture {
            picture_id: p(0).clamp(1, 255) as u8,
            use_vars: p(1) != 0,
            x: p(2),
            y: p(3),
            frames: (p(14).max(0) as u32).saturating_mul(6),
            wait: p(15) != 0,
        },
        11130 => IrEventCommand::ErasePicture {
            picture_id: p(0).clamp(1, 255) as u8,
        },
        11610 => IrEventCommand::KeyInputProcessing {
            variable_id: p(0).max(1) as u32,
            wait: p(1) != 0,
        },
        11330 => IrEventCommand::MoveEvent {
            target_id: p(0).max(0) as u32,
            step_count: params.len().saturating_sub(4).min(255) as u8,
        },
        10310 => IrEventCommand::ChangeGold {
            decrease: p(0) != 0,
            amount: p(2).max(0) as u32,
        },
        10320 => IrEventCommand::ChangeItems {
            decrease: p(0) != 0,
            item_id: p(2).max(1) as u32,
            amount: p(4).max(1) as u32,
        },
        10490 => IrEventCommand::FullHeal,
        10710 => IrEventCommand::CallBattle {
            troop_id: p(1).max(1) as u32,
        },
        10720 => IrEventCommand::CallShop {
            goods: params
                .iter()
                .skip(4)
                .copied()
                .filter(|&v| v > 0)
                .map(|v| v as u32)
                .collect(),
        },
        10730 => IrEventCommand::ShowInn {
            price: p(1).max(0) as u32,
        },
        11930 => IrEventCommand::ChangeMenuAccess { allow: p(0) != 0 },
        11950 => IrEventCommand::OpenMainMenu,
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

/// Lowers `Map.events` (`0x51`) from an RM2K3 `.lmu` file via `project-core::lcf_parser`
/// and also returns any unknown chunk diagnostics with provenance.
pub(crate) fn parse_lmu_events_with_unknowns(
    lmu_bytes: &[u8],
    source_file: &str,
) -> Result<(Vec<IrMapEvent>, Vec<IrUnknownChunk>), String> {
    let raw_events = parse_lmu_events_raw(lmu_bytes)?;
    let mut events = Vec::with_capacity(raw_events.len());
    let mut unknowns = Vec::new();

    for raw_ev in raw_events {
        for tag in raw_ev.unknown_chunks {
            unknowns.push(IrUnknownChunk {
                source_file: source_file.to_owned(),
                scope: "map_event".to_owned(),
                record_id: Some(raw_ev.id),
                chunk_tag: tag,
            });
        }
        let mut pages = Vec::with_capacity(raw_ev.pages.len());
        for raw_page in raw_ev.pages {
            for tag in raw_page.unknown_chunks {
                unknowns.push(IrUnknownChunk {
                    source_file: source_file.to_owned(),
                    scope: format!("map_event_{}_page_{}", raw_ev.id, raw_page.id),
                    record_id: Some(raw_page.id),
                    chunk_tag: tag,
                });
            }
            for tag in &raw_page.condition.unknown_chunks {
                unknowns.push(IrUnknownChunk {
                    source_file: source_file.to_owned(),
                    scope: format!("map_event_{}_page_{}_condition", raw_ev.id, raw_page.id),
                    record_id: Some(raw_page.id),
                    chunk_tag: *tag,
                });
            }
            let move_route = raw_page.move_route.map(|mr| {
                for tag in mr.unknown_chunks {
                    unknowns.push(IrUnknownChunk {
                        source_file: source_file.to_owned(),
                        scope: format!("map_event_{}_page_{}_move_route", raw_ev.id, raw_page.id),
                        record_id: Some(raw_page.id),
                        chunk_tag: tag,
                    });
                }
                IrMoveRoute {
                    commands: mr
                        .commands
                        .into_iter()
                        .map(|c| IrMoveCommand {
                            code: c.code,
                            string_param: c.string_param,
                            parameters: c.parameters,
                            known: c.known,
                        })
                        .collect(),
                    repeat: mr.repeat,
                    skippable: mr.skippable,
                }
            });
            let commands = lower_event_commands(&raw_page.commands)?;
            let trigger = match IrEventTrigger::try_from_rm2k3(raw_page.trigger) {
                Ok(t) => t,
                Err(code) => {
                    unknowns.push(IrUnknownChunk {
                        source_file: source_file.to_owned(),
                        scope: format!(
                            "map_event_{}_page_{}_unknown_trigger",
                            raw_ev.id, raw_page.id
                        ),
                        record_id: Some(raw_page.id),
                        chunk_tag: code,
                    });
                    IrEventTrigger::ActionKey
                }
            };
            let layer = match IrEventLayer::try_from_rm2k3(raw_page.layer) {
                Ok(l) => l,
                Err(code) => {
                    unknowns.push(IrUnknownChunk {
                        source_file: source_file.to_owned(),
                        scope: format!(
                            "map_event_{}_page_{}_unknown_layer",
                            raw_ev.id, raw_page.id
                        ),
                        record_id: Some(raw_page.id),
                        chunk_tag: code,
                    });
                    IrEventLayer::SameLevel
                }
            };
            let condition = lower_page_condition(
                &raw_page.condition,
                source_file,
                raw_ev.id,
                raw_page.id,
                &mut unknowns,
            );
            pages.push(IrEventPage {
                id: raw_page.id,
                condition,
                graphic: IrNpcGraphic {
                    character_name: raw_page.graphic.character_name,
                    character_index: raw_page.graphic.character_index,
                    direction: raw_page.graphic.direction,
                    pattern: raw_page.graphic.pattern,
                    translucent: raw_page.graphic.translucent,
                },
                trigger,
                layer,
                overlap_forbidden: raw_page.overlap_forbidden,
                move_route,
                commands,
            });
        }
        pages.sort_by_key(|p| p.id);
        events.push(IrMapEvent {
            id: raw_ev.id,
            name: raw_ev.name,
            x: raw_ev.x,
            y: raw_ev.y,
            pages,
        });
    }

    events.sort_by_key(|e| e.id);
    Ok((events, unknowns))
}

/// Parses `Map.events` (`0x51`) from a raw RM2K3 `.lmu` file via the canonical `project-core` parser.
pub fn parse_lmu_events(lmu_bytes: &[u8]) -> Result<Vec<IrMapEvent>, String> {
    parse_lmu_events_with_unknowns(lmu_bytes, "Map.lmu").map(|(events, _)| events)
}

#[cfg(test)]
mod tests {
    use super::{lower_event_commands, parse_raw_command};
    use serde_json::json;
    use sgd_maker_project_core::lcf_parser::parse_event_commands_bytes;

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

        let raw = parse_event_commands_bytes(&bytes).expect("parsed raw event choices");
        let commands = lower_event_commands(&raw).expect("lowered event choices");

        let super::IrEventCommand::ShowChoices { options, .. } = &commands[0] else {
            panic!("first command should be ShowChoices");
        };
        assert_eq!(options, &["First", "Second"]);
    }
}
