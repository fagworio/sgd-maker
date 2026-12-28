pub const OP_END: u8 = 0x00;
pub const OP_NOP: u8 = 0x01;
pub const OP_SHOW_MSG: u8 = 0x10;
pub const OP_SHOW_CHOICES: u8 = 0x11;
pub const OP_JUMP: u8 = 0x12;
pub const OP_CTRL_SWITCH: u8 = 0x20;
pub const OP_CTRL_VAR: u8 = 0x21;
pub const OP_JUMP_IF_NOT: u8 = 0x30;
pub const OP_WAIT: u8 = 0x40;
pub const OP_TRANSFER: u8 = 0x50;
pub const OP_OPEN_SAVE_MENU: u8 = 0x60;
pub const OP_OPEN_LOAD_MENU: u8 = 0x61;
pub const OP_ERASE_EVENT: u8 = 0x70;

pub const MAX_SWITCHES: usize = 256;
pub const MAX_VARIABLES: usize = 128;
pub const MAX_CHOICES_PER_PROMPT: usize = 5;
pub const MAX_ACTIVE_NPCS: usize = 32;
pub const NO_EVENT_GRAPHIC: u8 = u8::MAX;
pub const MAX_BYTECODE_PER_PAGE: usize = 4096;
pub const MAX_STRING_BYTES: usize = 16_384;

/// Supported RM2K3 event opcodes in MD04.
pub const SUPPORTED_RM2K3_OPCODES: &[i32] = &[
    0, 10, 10110, 20110, 10140, 20140, 20141, 10210, 10220, 12010, 22010, 22011, 11410, 10810,
    5001, 11910, 12110, 12120, 12320, 12410, 22410,
];
