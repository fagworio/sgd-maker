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

pub const MAX_SWITCHES: usize = 256;
pub const MAX_VARIABLES: usize = 64;
pub const MAX_CHOICES_PER_PROMPT: usize = 4;
pub const MAX_BYTECODE_PER_PAGE: usize = 4096;
pub const MAX_STRING_BYTES: usize = 16_384;

/// Supported RM2K3 event opcodes in MD04.
pub const SUPPORTED_RM2K3_OPCODES: &[i32] = &[
    0, 10, 10110, 20110, 10140, 20140, 20141, 10210, 10220, 12010, 22010, 22011, 11410, 10810,
];
