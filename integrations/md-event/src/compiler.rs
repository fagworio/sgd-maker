use crate::bytecode::{
    MAX_ACTIVE_NPCS, MAX_BYTECODE_PER_PAGE, MAX_CHOICES_PER_PROMPT, MAX_STRING_BYTES, MAX_SWITCHES,
    MAX_VARIABLES, NO_EVENT_GRAPHIC, OP_CALL_BATTLE, OP_CALL_COMMON_EVENT, OP_CALL_SHOP,
    OP_CHANGE_GOLD, OP_CHANGE_ITEMS, OP_CTRL_SWITCH, OP_CTRL_VAR, OP_END, OP_ERASE_EVENT,
    OP_FULL_HEAL, OP_INPUT_NUMBER, OP_JUMP, OP_JUMP_IF_NOT, OP_KEY_INPUT, OP_MOVE_EVENT, OP_NOP,
    OP_OPEN_LOAD_MENU, OP_OPEN_MAIN_MENU, OP_OPEN_SAVE_MENU, OP_PICTURE_OP, OP_SET_FACE,
    OP_SET_MENU_ACCESS, OP_SHOW_CHOICES, OP_SHOW_INN, OP_SHOW_MSG, OP_TINT_SCREEN, OP_TRANSFER,
    OP_WAIT,
};
use serde::de::Error as DeError;
use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::{
    IrChoiceCancelMode, IrCompareOp, IrConditionKind, IrEventCommand, IrEventLayer, IrEventPage,
    IrEventTrigger, IrMap, IrSwitchOp, IrVariableOp, IrVariableOperand,
};
use std::collections::{BTreeMap, BTreeSet};

fn default_no_event_graphic() -> u8 {
    NO_EVENT_GRAPHIC
}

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
    #[serde(default = "default_no_event_graphic")]
    pub graphic_asset_id: u8,
    pub graphic_name: String,
    pub graphic_index: u8,
    #[serde(default = "default_no_event_graphic")]
    pub tile_graphic_asset_id: u8,
    #[serde(default)]
    pub tile_graphic_index: u8,
    pub direction: u8,
    #[serde(default)]
    pub pattern: u8,
    #[serde(default)]
    pub translucent: bool,
    pub bytecode_offset: u32,
    pub bytecode_len: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledEventGraphicAsset {
    pub asset_id: u8,
    pub name: String,
    pub character_index: u8,
    pub translucent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledEventTileGraphicAsset {
    pub tile_asset_id: u8,
    pub upper_tile_index: u8,
    pub translucent: bool,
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
    #[serde(default = "default_no_event_graphic")]
    pub sprite_vram_slot: u8,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CompiledEventSet {
    pub events: Vec<CompiledEvent>,
    pub pages: Vec<CompiledPage>,
    #[serde(default)]
    pub graphic_assets: Vec<CompiledEventGraphicAsset>,
    #[serde(default)]
    pub tile_graphic_assets: Vec<CompiledEventTileGraphicAsset>,
    pub bytecode: Vec<u8>,
    pub string_blob: Vec<u8>,
    pub string_offsets: Vec<u16>,
    pub diagnostics: Vec<EventDiagnostic>,
    pub budget: EventBudgetReport,
}

#[derive(Deserialize)]
struct CompiledEventSetSerde {
    events: Vec<CompiledEvent>,
    pages: Vec<CompiledPage>,
    #[serde(default)]
    graphic_assets: Vec<CompiledEventGraphicAsset>,
    #[serde(default)]
    tile_graphic_assets: Vec<CompiledEventTileGraphicAsset>,
    bytecode: Vec<u8>,
    string_blob: Vec<u8>,
    string_offsets: Vec<u16>,
    diagnostics: Vec<EventDiagnostic>,
    budget: EventBudgetReport,
}

impl<'de> Deserialize<'de> for CompiledEventSet {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = CompiledEventSetSerde::deserialize(deserializer)?;
        let compiled = Self {
            events: wire.events,
            pages: wire.pages,
            graphic_assets: wire.graphic_assets,
            tile_graphic_assets: wire.tile_graphic_assets,
            bytecode: wire.bytecode,
            string_blob: wire.string_blob,
            string_offsets: wire.string_offsets,
            diagnostics: wire.diagnostics,
            budget: wire.budget,
        };
        compiled
            .validate_graphic_metadata()
            .map_err(D::Error::custom)?;
        Ok(compiled)
    }
}

impl CompiledEventSet {
    fn validate_graphic_metadata(&self) -> Result<(), String> {
        for (index, asset) in self.graphic_assets.iter().enumerate() {
            if usize::from(asset.asset_id) != index {
                return Err(format!(
                    "event graphic asset id {} does not match table index {index}",
                    asset.asset_id
                ));
            }
        }
        for (index, tile_asset) in self.tile_graphic_assets.iter().enumerate() {
            if usize::from(tile_asset.tile_asset_id) != index {
                return Err(format!(
                    "event tile graphic asset id {} does not match table index {index}",
                    tile_asset.tile_asset_id
                ));
            }
        }

        for (page_index, page) in self.pages.iter().enumerate() {
            if page.has_graphic && page.tile_graphic_asset_id != NO_EVENT_GRAPHIC {
                return Err(format!(
                    "compiled page {page_index} cannot have both CharSet and tile graphic assets"
                ));
            }
            if page.tile_graphic_asset_id != NO_EVENT_GRAPHIC {
                let tile_asset = self
                    .tile_graphic_assets
                    .get(usize::from(page.tile_graphic_asset_id))
                    .ok_or_else(|| {
                        format!(
                            "compiled page {page_index} references missing tile graphic asset {}",
                            page.tile_graphic_asset_id
                        )
                    })?;
                if tile_asset.upper_tile_index != page.tile_graphic_index
                    || tile_asset.translucent != page.translucent
                {
                    return Err(format!(
                        "compiled page {page_index} tile graphic metadata disagrees with asset {}",
                        page.tile_graphic_asset_id
                    ));
                }
            }
            if !page.has_graphic {
                if page.graphic_asset_id != NO_EVENT_GRAPHIC {
                    return Err(format!(
                        "compiled page {page_index} has an asset id but no graphic"
                    ));
                }
                continue;
            }
            if page.graphic_asset_id == NO_EVENT_GRAPHIC {
                return Err(format!(
                    "compiled page {page_index} has a graphic but is missing graphic asset metadata; recompile this event set"
                ));
            }
            let asset = self
                .graphic_assets
                .get(usize::from(page.graphic_asset_id))
                .ok_or_else(|| {
                    format!(
                        "compiled page {page_index} references missing graphic asset {}",
                        page.graphic_asset_id
                    )
                })?;
            if asset.name != page.graphic_name
                || asset.character_index != page.graphic_index
                || asset.translucent != page.translucent
            {
                return Err(format!(
                    "compiled page {page_index} graphic metadata disagrees with asset {}",
                    page.graphic_asset_id
                ));
            }
        }

        for event in &self.events {
            let first = usize::from(event.first_page_index);
            let end = first
                .checked_add(usize::from(event.page_count))
                .ok_or_else(|| format!("event {} page range overflows", event.event_id))?;
            let pages = self.pages.get(first..end).ok_or_else(|| {
                format!(
                    "event {} page range is outside the compiled page table",
                    event.event_id
                )
            })?;
            let has_graphic = pages.iter().any(|page| page.has_graphic);
            if has_graphic
                && (event.sprite_vram_slot == NO_EVENT_GRAPHIC
                    || usize::from(event.sprite_vram_slot) >= MAX_ACTIVE_NPCS)
            {
                return Err(format!(
                    "event {} has a graphic but no valid runtime sprite slot",
                    event.event_id
                ));
            }
            if !has_graphic && event.sprite_vram_slot != NO_EVENT_GRAPHIC {
                return Err(format!(
                    "event {} has a sprite slot without any graphic page",
                    event.event_id
                ));
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct StringInterner {
    map: BTreeMap<String, u16>,
    offsets: Vec<u16>,
    blob: Vec<u8>,
}

fn encode_md_font_byte(ch: char) -> Option<u8> {
    if ch == '\n' || (0x20..=0x7E).contains(&(ch as u32)) {
        return Some(ch as u8);
    }
    match ch {
        'á' => Some(0x80),
        'à' => Some(0x81),
        'â' => Some(0x82),
        'ã' => Some(0x83),
        'é' => Some(0x84),
        'ê' => Some(0x85),
        'í' => Some(0x86),
        'ó' => Some(0x87),
        'ô' => Some(0x88),
        'õ' => Some(0x89),
        'ú' => Some(0x8A),
        'ç' => Some(0x8B),
        'Á' => Some(0x8C),
        'À' => Some(0x8D),
        'Â' => Some(0x8E),
        'Ã' => Some(0x8F),
        'É' => Some(0x90),
        'Ê' => Some(0x91),
        'Í' => Some(0x92),
        'Ó' => Some(0x93),
        'Ô' => Some(0x94),
        'Õ' => Some(0x95),
        'Ú' => Some(0x96),
        'Ç' => Some(0x97),
        _ => None,
    }
}

impl StringInterner {
    fn intern(&mut self, s: &str) -> Result<u16, String> {
        if let Some(&id) = self.map.get(s) {
            return Ok(id);
        }
        let mut encoded = Vec::with_capacity(s.len());
        for (idx, ch) in s.chars().enumerate() {
            let Some(byte) = encode_md_font_byte(ch) else {
                return Err(format!(
                    "character '{ch}' (U+{:04X}) at index {idx} outside supported ASCII/PT-BR font charset",
                    ch as u32
                ));
            };
            encoded.push(byte);
        }
        let off = self.blob.len();
        if off + encoded.len() + 1 > MAX_STRING_BYTES {
            return Err(format!(
                "string table exceeds {MAX_STRING_BYTES} bytes limit"
            ));
        }
        let id = u16::try_from(self.offsets.len())
            .map_err(|_| "string count exceeds u16::MAX".to_owned())?;
        self.offsets.push(off as u16);
        self.blob.extend_from_slice(&encoded);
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

fn push_i16_be(buf: &mut Vec<u8>, v: i16) {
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

fn validate_graphic_name(
    name: &str,
    map_id: u32,
    event_id: u32,
    page_id: u32,
) -> Result<(), String> {
    if name.trim().is_empty()
        || name.trim() != name
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name.chars().any(char::is_control)
        || name == "."
        || name == ".."
    {
        return Err(format!(
            "map_id={map_id} event_id={event_id} page_id={page_id}: invalid path-like event graphic name"
        ));
    }
    Ok(())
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
    let mut labels: BTreeMap<u32, usize> = BTreeMap::new();
    let mut pending_label_jumps: Vec<(usize, u32, usize)> = Vec::new();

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
                    let msg = format!(
                        "{}: TransferPlayer references unknown target map_id={target_id}",
                        loc(cmd_idx)
                    );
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
                                opcode: 10810,
                                message: msg,
                            });
                            bc.push(OP_NOP);
                        }
                    }
                    continue;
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
            IrEventCommand::OpenSaveMenu => {
                bc.push(OP_OPEN_SAVE_MENU);
            }
            IrEventCommand::OpenLoadMenu => {
                bc.push(OP_OPEN_LOAD_MENU);
            }
            IrEventCommand::ChangeFaceGraphic {
                face_name,
                face_index,
                position,
                flipped,
            } => {
                let str_id = strings
                    .intern(face_name)
                    .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                bc.push(OP_SET_FACE);
                push_u16_be(&mut bc, str_id);
                bc.push(*face_index);
                bc.push(*position);
                bc.push(u8::from(*flipped));
            }
            IrEventCommand::InputNumber {
                digits,
                variable_id,
            } => {
                let vid = validate_variable_id(*variable_id)
                    .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                bc.push(OP_INPUT_NUMBER);
                bc.push((*digits).clamp(1, 6));
                push_u16_be(&mut bc, vid);
            }
            IrEventCommand::TintScreen {
                red,
                green,
                blue,
                saturation,
                frames,
                wait,
            } => {
                let f = u16::try_from(*frames).unwrap_or(u16::MAX);
                bc.push(OP_TINT_SCREEN);
                bc.push(*red);
                bc.push(*green);
                bc.push(*blue);
                bc.push(*saturation);
                push_u16_be(&mut bc, f);
                bc.push(u8::from(*wait));
            }
            IrEventCommand::ShowPicture {
                picture_id,
                name,
                use_vars,
                x: px,
                y: py,
            } => {
                let str_id = strings
                    .intern(name)
                    .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                bc.push(OP_PICTURE_OP);
                bc.push(if *use_vars { 0x10 } else { 0x00 }); // Show (bit 0x10 = variable coords)
                bc.push(*picture_id);
                push_u16_be(&mut bc, str_id);
                push_i16_be(
                    &mut bc,
                    (*px).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                );
                push_i16_be(
                    &mut bc,
                    (*py).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                );
            }
            IrEventCommand::MovePicture {
                picture_id,
                use_vars,
                x: px,
                y: py,
                frames,
                wait,
            } => {
                let f = u16::try_from(*frames).unwrap_or(u16::MAX);
                bc.push(OP_PICTURE_OP);
                bc.push(if *use_vars { 0x11 } else { 0x01 }); // Move (bit 0x10 = variable coords)
                bc.push(*picture_id);
                push_i16_be(
                    &mut bc,
                    (*px).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                );
                push_i16_be(
                    &mut bc,
                    (*py).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                );
                push_u16_be(&mut bc, f);
                bc.push(u8::from(*wait));
            }
            IrEventCommand::ErasePicture { picture_id } => {
                bc.push(OP_PICTURE_OP);
                bc.push(2); // Erase
                bc.push(*picture_id);
            }
            IrEventCommand::KeyInputProcessing { variable_id, wait } => {
                let vid = validate_variable_id(*variable_id)
                    .map_err(|e| format!("{}: {e}", loc(cmd_idx)))?;
                bc.push(OP_KEY_INPUT);
                push_u16_be(&mut bc, vid);
                bc.push(u8::from(*wait));
            }
            IrEventCommand::MoveEvent {
                target_id,
                step_count,
            } => {
                bc.push(OP_MOVE_EVENT);
                push_u16_be(&mut bc, u16::try_from(*target_id).unwrap_or(u16::MAX));
                bc.push(*step_count);
            }
            IrEventCommand::ChangeMenuAccess { allow } => {
                bc.push(OP_SET_MENU_ACCESS);
                bc.push(u8::from(*allow));
            }
            IrEventCommand::ChangeGold { decrease, amount } => {
                bc.push(OP_CHANGE_GOLD);
                bc.push(u8::from(*decrease));
                push_u16_be(&mut bc, u16::try_from(*amount).unwrap_or(u16::MAX));
            }
            IrEventCommand::ChangeItems {
                decrease,
                item_id,
                amount,
            } => {
                bc.push(OP_CHANGE_ITEMS);
                bc.push(u8::from(*decrease));
                push_u16_be(&mut bc, u16::try_from(*item_id).unwrap_or(u16::MAX));
                push_u16_be(&mut bc, u16::try_from(*amount).unwrap_or(u16::MAX));
            }
            IrEventCommand::FullHeal => {
                bc.push(OP_FULL_HEAL);
            }
            IrEventCommand::CallShop { goods } => {
                let capped = goods.len().min(16);
                bc.push(OP_CALL_SHOP);
                bc.push(capped as u8);
                for &gid in goods.iter().take(capped) {
                    push_u16_be(&mut bc, u16::try_from(gid).unwrap_or(u16::MAX));
                }
            }
            IrEventCommand::ShowInn { price } => {
                bc.push(OP_SHOW_INN);
                push_u16_be(&mut bc, u16::try_from(*price).unwrap_or(u16::MAX));
            }
            IrEventCommand::CallBattle { troop_id } => {
                bc.push(OP_CALL_BATTLE);
                push_u16_be(&mut bc, u16::try_from(*troop_id).unwrap_or(1));
            }
            IrEventCommand::OpenMainMenu => {
                bc.push(OP_OPEN_MAIN_MENU);
            }
            IrEventCommand::CallCommonEvent { common_event_id } => {
                bc.push(OP_CALL_COMMON_EVENT);
                push_u16_be(&mut bc, u16::try_from(*common_event_id).unwrap_or(u16::MAX));
            }
            IrEventCommand::Label { id } => {
                labels.entry(*id).or_insert(bc.len());
            }
            IrEventCommand::JumpToLabel { id } => {
                bc.push(OP_JUMP);
                let patch_pos = bc.len();
                push_u16_be(&mut bc, 0);
                pending_label_jumps.push((patch_pos, *id, cmd_idx));
            }
            IrEventCommand::EraseEvent => {
                bc.push(OP_ERASE_EVENT);
            }
            IrEventCommand::Comment => {}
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
    for (patch_pos, label_id, cmd_idx) in pending_label_jumps {
        let Some(&target) = labels.get(&label_id) else {
            return Err(format!(
                "{}: JumpToLabel references missing label_id={label_id}",
                loc(cmd_idx)
            ));
        };
        patch_u16_be(&mut bc, patch_pos, target)?;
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
    compile_events_with_options(maps, policy, None)
}

/// Compiles all map events from `maps`, optionally indexing opaque ChipSet upper-tile event graphics.
pub fn compile_events_with_options(
    maps: &[&IrMap],
    policy: UnsupportedOpcodePolicy,
    opaque_upper_tiles: Option<&BTreeSet<u8>>,
) -> Result<CompiledEventSet, String> {
    compile_events_with_transfer_targets(maps, policy, opaque_upper_tiles, &[])
}

/// Compiles all map events from `maps`, with optional opaque ChipSet upper-tile event graphics
/// and additional project map dimensions `(map_id, width, height)` for `TransferPlayer` validation.
pub fn compile_events_with_transfer_targets(
    maps: &[&IrMap],
    policy: UnsupportedOpcodePolicy,
    opaque_upper_tiles: Option<&BTreeSet<u8>>,
    extra_transfer_targets: &[(u32, u32, u32)],
) -> Result<CompiledEventSet, String> {
    let mut graphic_keys = BTreeSet::new();
    let mut tile_graphic_keys = BTreeSet::new();
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                let graphic = &page.graphic;
                if graphic.character_name.is_empty() {
                    if let Some(opaque_tiles) = opaque_upper_tiles
                        && graphic.character_index > 0
                        && let Ok(tile_idx) = u8::try_from(graphic.character_index)
                        && opaque_tiles.contains(&tile_idx)
                    {
                        tile_graphic_keys.insert((tile_idx, graphic.translucent));
                    }
                    continue;
                }
                validate_graphic_name(&graphic.character_name, map.id, event.id, page.id)?;
                if graphic.character_index >= 8 {
                    return Err(format!(
                        "map_id={} event_id={} page_id={}: CharSet character_index {} out of range 0..7",
                        map.id, event.id, page.id, graphic.character_index
                    ));
                }
                if graphic.direction > 3 || graphic.pattern > 2 {
                    return Err(format!(
                        "map_id={} event_id={} page_id={}: graphic direction/pattern out of range (direction 0..3, pattern 0..2)",
                        map.id, event.id, page.id
                    ));
                }
                graphic_keys.insert((
                    graphic.character_name.clone(),
                    graphic.character_index as u8,
                    graphic.translucent,
                ));
            }
        }
    }
    if graphic_keys.len() > usize::from(NO_EVENT_GRAPHIC) {
        return Err(format!(
            "event graphic asset count {} exceeds supported maximum {}",
            graphic_keys.len(),
            NO_EVENT_GRAPHIC
        ));
    }
    let graphic_assets = graphic_keys
        .into_iter()
        .enumerate()
        .map(
            |(index, (name, character_index, translucent))| CompiledEventGraphicAsset {
                asset_id: index as u8,
                name,
                character_index,
                translucent,
            },
        )
        .collect::<Vec<_>>();
    let graphic_asset_id_by_key = graphic_assets
        .iter()
        .map(|asset| {
            (
                (asset.name.clone(), asset.character_index, asset.translucent),
                asset.asset_id,
            )
        })
        .collect::<BTreeMap<_, _>>();

    if tile_graphic_keys.len() > usize::from(NO_EVENT_GRAPHIC) {
        return Err(format!(
            "event tile graphic asset count {} exceeds supported maximum {}",
            tile_graphic_keys.len(),
            NO_EVENT_GRAPHIC
        ));
    }
    let tile_graphic_assets = tile_graphic_keys
        .into_iter()
        .enumerate()
        .map(
            |(index, (upper_tile_index, translucent))| CompiledEventTileGraphicAsset {
                tile_asset_id: index as u8,
                upper_tile_index,
                translucent,
            },
        )
        .collect::<Vec<_>>();
    let tile_graphic_asset_id_by_key = tile_graphic_assets
        .iter()
        .map(|asset| {
            (
                (asset.upper_tile_index, asset.translucent),
                asset.tile_asset_id,
            )
        })
        .collect::<BTreeMap<_, _>>();

    let mut map_index_by_id = BTreeMap::new();
    for (idx, m) in maps.iter().enumerate() {
        let map_idx = u8::try_from(idx).map_err(|_| "map count exceeds u8::MAX".to_owned())?;
        map_index_by_id.insert(
            m.id,
            (map_idx, m.width.unwrap_or(20), m.height.unwrap_or(15)),
        );
    }
    let mut next_extra_idx = maps.len();
    for &(target_id, width, height) in extra_transfer_targets {
        if map_index_by_id.contains_key(&target_id) {
            continue;
        }
        let map_idx =
            u8::try_from(next_extra_idx).map_err(|_| "map count exceeds u8::MAX".to_owned())?;
        map_index_by_id.insert(target_id, (map_idx, width, height));
        next_extra_idx += 1;
    }

    let mut compiled_events = Vec::new();
    let mut compiled_pages = Vec::new();
    let mut bytecode = Vec::new();
    let mut strings = StringInterner::default();
    let mut diagnostics = Vec::new();

    for (map_idx, map) in maps.iter().enumerate() {
        let mut sorted_events = map.events.clone();
        sorted_events.sort_by_key(|e| e.id);
        if sorted_events.len() > MAX_ACTIVE_NPCS {
            return Err(format!(
                "map_id={} has {} events; runtime active-event capacity is {}",
                map.id,
                sorted_events.len(),
                MAX_ACTIVE_NPCS
            ));
        }
        let mut next_sprite_vram_slot = 0usize;

        for ev in sorted_events {
            let mut sorted_pages = ev.pages.clone();
            sorted_pages.sort_by_key(|p| p.id);
            let has_graphic_page = sorted_pages
                .iter()
                .any(|page| !page.graphic.character_name.is_empty());
            let sprite_vram_slot = if has_graphic_page {
                if next_sprite_vram_slot >= MAX_ACTIVE_NPCS {
                    return Err(format!(
                        "map_id={} event graphic sprite slots exceed runtime capacity {}",
                        map.id, MAX_ACTIVE_NPCS
                    ));
                }
                let slot = next_sprite_vram_slot as u8;
                next_sprite_vram_slot += 1;
                slot
            } else {
                NO_EVENT_GRAPHIC
            };

            let first_page_index = u16::try_from(compiled_pages.len())
                .map_err(|_| "total page count exceeds u16::MAX".to_owned())?;
            let page_count = u8::try_from(sorted_pages.len())
                .map_err(|_| format!("event {} page count exceeds u8::MAX", ev.id))?;

            for page in sorted_pages {
                let has_graphic = !page.graphic.character_name.is_empty();
                let graphic_index = if has_graphic {
                    page.graphic.character_index as u8
                } else {
                    0
                };
                let graphic_asset_id = if has_graphic {
                    *graphic_asset_id_by_key
                        .get(&(
                            page.graphic.character_name.clone(),
                            graphic_index,
                            page.graphic.translucent,
                        ))
                        .ok_or_else(|| {
                            format!(
                                "map_id={} event_id={} page_id={}: event graphic asset was not indexed",
                                map.id, ev.id, page.id
                            )
                        })?
                } else {
                    NO_EVENT_GRAPHIC
                };
                let tile_graphic_index = if !has_graphic
                    && let Some(opaque_tiles) = opaque_upper_tiles
                    && page.graphic.character_index > 0
                    && let Ok(tile_idx) = u8::try_from(page.graphic.character_index)
                    && opaque_tiles.contains(&tile_idx)
                {
                    tile_idx
                } else {
                    0
                };
                let tile_graphic_asset_id = if tile_graphic_index > 0 {
                    *tile_graphic_asset_id_by_key
                        .get(&(tile_graphic_index, page.graphic.translucent))
                        .ok_or_else(|| {
                            format!(
                                "map_id={} event_id={} page_id={}: event tile graphic asset was not indexed",
                                map.id, ev.id, page.id
                            )
                        })?
                } else {
                    NO_EVENT_GRAPHIC
                };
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
                    has_graphic,
                    graphic_asset_id,
                    graphic_name: page.graphic.character_name,
                    graphic_index,
                    tile_graphic_asset_id,
                    tile_graphic_index,
                    direction: page.graphic.direction,
                    pattern: page.graphic.pattern,
                    translucent: page.graphic.translucent,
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
                sprite_vram_slot,
            });
        }
    }

    let metadata_rom_bytes = compiled_events.len() * 12
        + compiled_pages.len() * 34
        + graphic_assets.len() * 3
        + tile_graphic_assets.len() * 3
        + strings.offsets.len() * 2;
    let total_rom_bytes = bytecode.len() + strings.blob.len() + metadata_rom_bytes;
    let switch_ram_bytes = MAX_SWITCHES / 8; // 32 bytes bitset
    let variable_ram_bytes = MAX_VARIABLES * 4; // 512 bytes (s32[128])
    let vm_state_ram_bytes = 64;
    let npc_runtime_ram_bytes = 1 + MAX_ACTIVE_NPCS * 4; // count + (u16 event, s16 page) slots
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
        graphic_assets,
        tile_graphic_assets,
        bytecode,
        string_blob: strings.blob,
        string_offsets: strings.offsets,
        diagnostics,
        budget,
    })
}
