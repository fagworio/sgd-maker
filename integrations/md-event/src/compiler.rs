use crate::bytecode::{
    MAX_BYTECODE_PER_PAGE, MAX_CHOICES_PER_PROMPT, MAX_STRING_BYTES, MAX_SWITCHES, MAX_VARIABLES,
    OP_CTRL_SWITCH, OP_CTRL_VAR, OP_END, OP_JUMP, OP_JUMP_IF_NOT, OP_NOP, OP_SHOW_CHOICES,
    OP_SHOW_MSG, OP_TRANSFER, OP_WAIT,
};
use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::{
    IrChoiceCancelMode, IrCompareOp, IrConditionKind, IrEventCommand, IrEventLayer, IrEventPage,
    IrEventTrigger, IrMap, IrSwitchOp, IrVariableOp, IrVariableOperand,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnsupportedOpcodePolicy {
    /// Reject export immediately with exact source location (default).
    Reject,
    /// Emit `OP_NOP` and record an explicit diagnostic (never silent).
    SkipWithDiagnostic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventDiagnostic {
    pub map_id: u32,
    pub event_id: u32,
    pub x: u32,
    pub y: u32,
    pub page_id: u32,
    pub command_index: usize,
    pub opcode: i32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledPage {
    pub page_id: u32,
    pub switch_a_id: u16, // 0 = none, 1..=MAX_SWITCHES
    pub switch_b_id: u16,
    pub variable_id: u16,
    pub variable_value: i32,
    pub variable_compare_op: u8,
    pub trigger: u8,
    pub layer: u8,
    pub overlap_forbidden: bool,
    pub has_graphic: bool,
    pub graphic_name: String,
    pub graphic_index: u8,
    pub direction: u8,
    pub bytecode_offset: u32,
    pub bytecode_len: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledEvent {
    pub map_index: u8,
    pub map_id: u32,
    pub event_id: u32,
    pub name: String,
    pub x: u16,
    pub y: u16,
    pub first_page_index: u16,
    pub page_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventBudgetReport {
    pub event_count: usize,
    pub page_count: usize,
    pub string_count: usize,
    pub string_blob_bytes: usize,
    pub bytecode_bytes: usize,
    pub metadata_rom_bytes: usize,
    pub total_rom_bytes: usize,
    pub switch_ram_bytes: usize,
    pub variable_ram_bytes: usize,
    pub vm_state_ram_bytes: usize,
    pub npc_runtime_ram_bytes: usize,
    pub total_ram_bytes: usize,
    pub rom_fits: bool,
    pub ram_fits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledEventSet {
    pub events: Vec<CompiledEvent>,
    pub pages: Vec<CompiledPage>,
    pub bytecode: Vec<u8>,
    pub string_blob: Vec<u8>,
    pub string_offsets: Vec<u16>,
    pub diagnostics: Vec<EventDiagnostic>,
    pub budget: EventBudgetReport,
}

#[derive(Default)]
struct StringInterner {
    map: BTreeMap<String, u16>,
    offsets: Vec<u16>,
    blob: Vec<u8>,
}

impl StringInterner {
    fn intern(&mut self, s: &str) -> Result<u16, String> {
        if let Some(&id) = self.map.get(s) {
            return Ok(id);
        }
        for (idx, ch) in s.chars().enumerate() {
            if ch != '\n' && !(0x20..=0x7E).contains(&(ch as u32)) {
                return Err(format!(
                    "character '{ch}' (U+{:04X}) at index {idx} outside supported ASCII font charset",
                    ch as u32
                ));
            }
        }
        let clean = s;
        let off = self.blob.len();
        if off + clean.len() + 1 > MAX_STRING_BYTES {
            return Err(format!(
                "string table exceeds {MAX_STRING_BYTES} bytes limit"
            ));
        }
        let id = u16::try_from(self.offsets.len())
            .map_err(|_| "string count exceeds u16::MAX".to_owned())?;
        self.offsets.push(off as u16);
        self.blob.extend_from_slice(clean.as_bytes());
        self.blob.push(0);
        self.map.insert(s.to_owned(), id);
        Ok(id)
    }
}

enum ControlFrame {
    If {
        jump_if_not_patch: usize,
        has_else: bool,
        end_jump_patch: Option<usize>,
    },
    Choices {
        option_jump_patches: Vec<usize>,
        after_patches: Vec<usize>,
    },
}

fn push_u16_be(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_be_bytes());
}

fn push_i32_be(buf: &mut Vec<u8>, v: i32) {
    buf.extend_from_slice(&v.to_be_bytes());
}

fn patch_u16_be(buf: &mut [u8], pos: usize, target: usize) -> Result<(), String> {
    let val = u16::try_from(target).map_err(|_| format!("jump target {target} overflows u16"))?;
    if pos + 2 > buf.len() {
        return Err(format!("patch position {pos} out of bytecode bounds"));
    }
    let bytes = val.to_be_bytes();
    buf[pos] = bytes[0];
    buf[pos + 1] = bytes[1];
    Ok(())
}

fn encode_compare_op(op: IrCompareOp) -> u8 {
    match op {
        IrCompareOp::Equal => 0,
        IrCompareOp::GreaterEqual => 1,
        IrCompareOp::LessEqual => 2,
        IrCompareOp::Greater => 3,
        IrCompareOp::Less => 4,
        IrCompareOp::NotEqual => 5,
    }
}

fn validate_switch_id(id: u32) -> Result<u16, String> {
    if id == 0 || (id as usize) > MAX_SWITCHES {
        return Err(format!(
            "switch_id {id} out of supported range 1..={MAX_SWITCHES}"
        ));
    }
    Ok((id - 1) as u16)
}

fn validate_variable_id(id: u32) -> Result<u16, String> {
    if id == 0 || (id as usize) > MAX_VARIABLES {
        return Err(format!(
            "variable_id {id} out of supported range 1..={MAX_VARIABLES}"
        ));
    }
    Ok((id - 1) as u16)
}

#[allow(clippy::too_many_arguments)]
fn compile_page_bytecode(
    map_id: u32,
    event_id: u32,
    x: u32,
    y: u32,
    page: &IrEventPage,
    map_index_by_id: &BTreeMap<u32, (u8, u32, u32)>,
    strings: &mut StringInterner,
    policy: UnsupportedOpcodePolicy,
    diagnostics: &mut Vec<EventDiagnostic>,
) -> Result<Vec<u8>, String> {
    let mut bc = Vec::new();
    let mut frames: Vec<ControlFrame> = Vec::new();

    let loc = |cmd_idx: usize| -> String {
        format!(
            "map_id={map_id} event_id={event_id} ({x},{y}) page_id={} command_index={cmd_idx}",
            page.id
        )
    };

    for (cmd_idx, cmd) in page.commands.iter().enumerate() {
        match cmd {
            IrEventCommand::End => {
                bc.push(OP_END);
            }
            IrEventCommand::ShowMessage { lines } => {
                let joined = lines.join("\n");
                let str_id = strings
                    .intern(&joined)
                    .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                bc.push(OP_SHOW_MSG);
                push_u16_be(&mut bc, str_id);
            }
            IrEventCommand::ShowChoices {
                options,
                cancel_mode,
            } => {
                if options.is_empty() || options.len() > MAX_CHOICES_PER_PROMPT {
                    return Err(format!(
                        "{}: ShowChoices option count {} out of range 1..={MAX_CHOICES_PER_PROMPT}",
                        loc(cmd_idx),
                        options.len()
                    ));
                }
                let cancel_byte = match cancel_mode {
                    IrChoiceCancelMode::Disallow => 0xFF,
                    IrChoiceCancelMode::Choice(i) => *i,
                    IrChoiceCancelMode::Branch => 0xFE,
                };
                bc.push(OP_SHOW_CHOICES);
                bc.push(options.len() as u8);
                bc.push(cancel_byte);
                let mut option_jump_patches = Vec::with_capacity(options.len());
                for opt in options {
                    let str_id = strings
                        .intern(opt)
                        .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                    push_u16_be(&mut bc, str_id);
                    option_jump_patches.push(bc.len());
                    push_u16_be(&mut bc, 0); // patched at ChoiceOption
                }
                frames.push(ControlFrame::Choices {
                    option_jump_patches,
                    after_patches: Vec::new(),
                });
            }
            IrEventCommand::ChoiceOption { option_index, .. } => {
                let Some(ControlFrame::Choices {
                    option_jump_patches,
                    after_patches,
                }) = frames.last_mut()
                else {
                    return Err(format!(
                        "{}: ChoiceOption without matching ShowChoices",
                        loc(cmd_idx)
                    ));
                };
                let idx = *option_index as usize;
                let Some(&patch_pos) = option_jump_patches.get(idx) else {
                    return Err(format!(
                        "{}: ChoiceOption index {} out of range ({} options)",
                        loc(cmd_idx),
                        idx,
                        option_jump_patches.len()
                    ));
                };
                if idx > 0 {
                    // End of previous choice branch jumps to after ChoiceEnd.
                    bc.push(OP_JUMP);
                    after_patches.push(bc.len());
                    push_u16_be(&mut bc, 0);
                }
                let target = bc.len();
                patch_u16_be(&mut bc, patch_pos, target)?;
            }
            IrEventCommand::ChoiceEnd => {
                let Some(ControlFrame::Choices {
                    option_jump_patches,
                    after_patches,
                }) = frames.pop()
                else {
                    return Err(format!(
                        "{}: ChoiceEnd without matching ShowChoices",
                        loc(cmd_idx)
                    ));
                };
                let end_target = bc.len();
                for pos in after_patches {
                    patch_u16_be(&mut bc, pos, end_target)?;
                }
                // Any unvisited option jumps to end_target
                for pos in option_jump_patches {
                    if bc[pos] == 0 && bc[pos + 1] == 0 {
                        patch_u16_be(&mut bc, pos, end_target)?;
                    }
                }
            }
            IrEventCommand::ControlSwitch { switch_id, op } => {
                let sid =
                    validate_switch_id(*switch_id).map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                let op_byte = match op {
                    IrSwitchOp::SetOn => 0,
                    IrSwitchOp::SetOff => 1,
                    IrSwitchOp::Toggle => 2,
                };
                bc.push(OP_CTRL_SWITCH);
                push_u16_be(&mut bc, sid);
                bc.push(op_byte);
            }
            IrEventCommand::ControlVariable {
                variable_id,
                op,
                operand,
            } => {
                let vid = validate_variable_id(*variable_id)
                    .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                let op_byte = match op {
                    IrVariableOp::Set => 0,
                    IrVariableOp::Add => 1,
                    IrVariableOp::Sub => 2,
                    IrVariableOp::Mul => 3,
                    IrVariableOp::Div => 4,
                    IrVariableOp::Mod => 5,
                };
                let (is_var, val) = match operand {
                    IrVariableOperand::Constant(c) => (0u8, *c),
                    IrVariableOperand::Variable(v) => {
                        let rhs = validate_variable_id(*v)
                            .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                        (1u8, i32::from(rhs))
                    }
                };
                bc.push(OP_CTRL_VAR);
                push_u16_be(&mut bc, vid);
                bc.push(op_byte);
                bc.push(is_var);
                push_i32_be(&mut bc, val);
            }
            IrEventCommand::ConditionalBranch {
                condition,
                has_else,
            } => {
                bc.push(OP_JUMP_IF_NOT);
                match condition {
                    IrConditionKind::Switch {
                        switch_id,
                        expected_on,
                    } => {
                        let sid = validate_switch_id(*switch_id)
                            .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                        bc.push(0); // switch condition
                        push_u16_be(&mut bc, sid);
                        bc.push(if *expected_on { 0 } else { 1 });
                        bc.push(0);
                        push_i32_be(&mut bc, 0);
                    }
                    IrConditionKind::Variable {
                        variable_id,
                        op,
                        operand,
                    } => {
                        let vid = validate_variable_id(*variable_id)
                            .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                        let (is_var, val) = match operand {
                            IrVariableOperand::Constant(c) => (0u8, *c),
                            IrVariableOperand::Variable(v) => {
                                let rhs = validate_variable_id(*v)
                                    .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                                (1u8, i32::from(rhs))
                            }
                        };
                        bc.push(1); // variable condition
                        push_u16_be(&mut bc, vid);
                        bc.push(encode_compare_op(*op));
                        bc.push(is_var);
                        push_i32_be(&mut bc, val);
                    }
                }
                let patch_pos = bc.len();
                push_u16_be(&mut bc, 0);
                frames.push(ControlFrame::If {
                    jump_if_not_patch: patch_pos,
                    has_else: *has_else,
                    end_jump_patch: None,
                });
            }
            IrEventCommand::ElseBranch => {
                let Some(ControlFrame::If {
                    jump_if_not_patch,
                    has_else,
                    end_jump_patch,
                }) = frames.last_mut()
                else {
                    return Err(format!(
                        "{}: ElseBranch without matching ConditionalBranch",
                        loc(cmd_idx)
                    ));
                };
                if !*has_else {
                    return Err(format!(
                        "{}: ElseBranch encountered but ConditionalBranch has_else=false",
                        loc(cmd_idx)
                    ));
                }
                bc.push(OP_JUMP);
                *end_jump_patch = Some(bc.len());
                push_u16_be(&mut bc, 0);
                let else_target = bc.len();
                patch_u16_be(&mut bc, *jump_if_not_patch, else_target)?;
            }
            IrEventCommand::EndBranch => {
                let Some(ControlFrame::If {
                    jump_if_not_patch,
                    end_jump_patch,
                    ..
                }) = frames.pop()
                else {
                    return Err(format!(
                        "{}: EndBranch without matching ConditionalBranch",
                        loc(cmd_idx)
                    ));
                };
                let end_target = bc.len();
                if let Some(end_pos) = end_jump_patch {
                    patch_u16_be(&mut bc, end_pos, end_target)?;
                } else {
                    patch_u16_be(&mut bc, jump_if_not_patch, end_target)?;
                }
            }
            IrEventCommand::Wait {
                frames: wait_frames,
            } => {
                let f = u16::try_from(*wait_frames).unwrap_or(u16::MAX);
                bc.push(OP_WAIT);
                push_u16_be(&mut bc, f);
            }
            IrEventCommand::TransferPlayer {
                map_id: target_id,
                x: tx,
                y: ty,
                direction,
            } => {
                let Some(&(target_idx, mw, mh)) = map_index_by_id.get(target_id) else {
                    return Err(format!(
                        "{}: TransferPlayer references unknown target map_id={target_id}",
                        loc(cmd_idx)
                    ));
                };
                if *tx >= mw || *ty >= mh {
                    return Err(format!(
                        "{}: TransferPlayer target ({tx},{ty}) out of bounds for map_id={target_id} ({mw}x{mh})",
                        loc(cmd_idx)
                    ));
                }
                bc.push(OP_TRANSFER);
                bc.push(target_idx);
                push_u16_be(&mut bc, *tx as u16);
                push_u16_be(&mut bc, *ty as u16);
                bc.push(*direction);
            }
            IrEventCommand::Unsupported { opcode, .. } => {
                let msg = format!("{}: unsupported RM2K3 event opcode {opcode}", loc(cmd_idx));
                match policy {
                    UnsupportedOpcodePolicy::Reject => return Err(msg),
                    UnsupportedOpcodePolicy::SkipWithDiagnostic => {
                        diagnostics.push(EventDiagnostic {
                            map_id,
                            event_id,
                            x,
                            y,
                            page_id: page.id,
                            command_index: cmd_idx,
                            opcode: *opcode,
                            message: msg,
                        });
                        bc.push(OP_NOP);
                    }
                }
            }
        }
    }

    if !frames.is_empty() {
        return Err(format!(
            "map_id={map_id} event_id={event_id} ({x},{y}) page_id={}: {} unclosed control block(s) at end of page",
            page.id,
            frames.len()
        ));
    }

    if bc.last().copied() != Some(OP_END) {
        bc.push(OP_END);
    }

    if bc.len() > MAX_BYTECODE_PER_PAGE {
        return Err(format!(
            "map_id={map_id} event_id={event_id} page_id={}: bytecode size {} exceeds {MAX_BYTECODE_PER_PAGE} bytes",
            page.id,
            bc.len()
        ));
    }

    Ok(bc)
}

/// Compiles all map events from `maps` into deterministic M68K-ready bytecode and metadata.
pub fn compile_events(
    maps: &[&IrMap],
    policy: UnsupportedOpcodePolicy,
) -> Result<CompiledEventSet, String> {
    let mut map_index_by_id = BTreeMap::new();
    for (idx, m) in maps.iter().enumerate() {
        let map_idx = u8::try_from(idx).map_err(|_| "map count exceeds u8::MAX".to_owned())?;
        map_index_by_id.insert(
            m.id,
            (map_idx, m.width.unwrap_or(20), m.height.unwrap_or(15)),
        );
    }

    let mut compiled_events = Vec::new();
    let mut compiled_pages = Vec::new();
    let mut bytecode = Vec::new();
    let mut strings = StringInterner::default();
    let mut diagnostics = Vec::new();

    for (map_idx, map) in maps.iter().enumerate() {
        let mut sorted_events = map.events.clone();
        sorted_events.sort_by_key(|e| e.id);

        for ev in sorted_events {
            let mut sorted_pages = ev.pages.clone();
            sorted_pages.sort_by_key(|p| p.id);

            let first_page_index = u16::try_from(compiled_pages.len())
                .map_err(|_| "total page count exceeds u16::MAX".to_owned())?;
            let page_count = u8::try_from(sorted_pages.len())
                .map_err(|_| format!("event {} page count exceeds u8::MAX", ev.id))?;

            for page in sorted_pages {
                let sw_a = match page.condition.switch_a_id {
                    Some(id) => validate_switch_id(id)? + 1,
                    None => 0,
                };
                let sw_b = match page.condition.switch_b_id {
                    Some(id) => validate_switch_id(id)? + 1,
                    None => 0,
                };
                let var_id = match page.condition.variable_id {
                    Some(id) => validate_variable_id(id)? + 1,
                    None => 0,
                };

                let page_bc = compile_page_bytecode(
                    map.id,
                    ev.id,
                    ev.x,
                    ev.y,
                    &page,
                    &map_index_by_id,
                    &mut strings,
                    policy,
                    &mut diagnostics,
                )?;
                let bc_offset = u32::try_from(bytecode.len())
                    .map_err(|_| "total bytecode exceeds u32::MAX".to_owned())?;
                let bc_len = page_bc.len() as u16;
                bytecode.extend_from_slice(&page_bc);

                compiled_pages.push(CompiledPage {
                    page_id: page.id,
                    switch_a_id: sw_a,
                    switch_b_id: sw_b,
                    variable_id: var_id,
                    variable_value: page.condition.variable_value,
                    variable_compare_op: page
                        .condition
                        .compare_op
                        .map(encode_compare_op)
                        .unwrap_or(1),
                    trigger: match page.trigger {
                        IrEventTrigger::ActionKey => 0,
                        IrEventTrigger::PlayerTouch => 1,
                        IrEventTrigger::EventTouch => 2,
                        IrEventTrigger::Autorun => 3,
                        IrEventTrigger::Parallel => 4,
                    },
                    layer: match page.layer {
                        IrEventLayer::BelowPlayer => 0,
                        IrEventLayer::SameLevel => 1,
                        IrEventLayer::AbovePlayer => 2,
                    },
                    overlap_forbidden: page.overlap_forbidden,
                    has_graphic: !page.graphic.character_name.is_empty(),
                    graphic_name: page.graphic.character_name,
                    graphic_index: page.graphic.character_index as u8,
                    direction: page.graphic.direction,
                    bytecode_offset: bc_offset,
                    bytecode_len: bc_len,
                });
            }

            compiled_events.push(CompiledEvent {
                map_index: map_idx as u8,
                map_id: map.id,
                event_id: ev.id,
                name: ev.name,
                x: ev.x as u16,
                y: ev.y as u16,
                first_page_index,
                page_count,
            });
        }
    }

    let metadata_rom_bytes =
        compiled_events.len() * 12 + compiled_pages.len() * 24 + strings.offsets.len() * 2;
    let total_rom_bytes = bytecode.len() + strings.blob.len() + metadata_rom_bytes;
    let switch_ram_bytes = MAX_SWITCHES / 8; // 32 bytes bitset
    let variable_ram_bytes = MAX_VARIABLES * 4; // 256 bytes (s32[64])
    let vm_state_ram_bytes = 64;
    let npc_runtime_ram_bytes = 32 * 8; // up to 32 active NPC slots per map
    let total_ram_bytes =
        switch_ram_bytes + variable_ram_bytes + vm_state_ram_bytes + npc_runtime_ram_bytes;

    let budget = EventBudgetReport {
        event_count: compiled_events.len(),
        page_count: compiled_pages.len(),
        string_count: strings.offsets.len(),
        string_blob_bytes: strings.blob.len(),
        bytecode_bytes: bytecode.len(),
        metadata_rom_bytes,
        total_rom_bytes,
        switch_ram_bytes,
        variable_ram_bytes,
        vm_state_ram_bytes,
        npc_runtime_ram_bytes,
        total_ram_bytes,
        rom_fits: total_rom_bytes <= 262_144,
        ram_fits: total_ram_bytes <= 8_192,
    };

    Ok(CompiledEventSet {
        events: compiled_events,
        pages: compiled_pages,
        bytecode,
        string_blob: strings.blob,
        string_offsets: strings.offsets,
        diagnostics,
        budget,
    })
}
