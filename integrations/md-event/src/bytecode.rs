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
pub const OP_SET_FACE: u8 = 0x71;
pub const OP_INPUT_NUMBER: u8 = 0x72;
pub const OP_TINT_SCREEN: u8 = 0x73;
pub const OP_PICTURE_OP: u8 = 0x74;
pub const OP_MOVE_EVENT: u8 = 0x75;
pub const OP_SET_MENU_ACCESS: u8 = 0x76;
pub const OP_CALL_COMMON_EVENT: u8 = 0x77;
pub const OP_CHANGE_GOLD: u8 = 0x78;
pub const OP_CHANGE_ITEMS: u8 = 0x79;
pub const OP_FULL_HEAL: u8 = 0x7A;
pub const OP_CALL_SHOP: u8 = 0x7B;
pub const OP_OPEN_MAIN_MENU: u8 = 0x7C;
pub const OP_SHOW_INN: u8 = 0x7D;
pub const OP_KEY_INPUT: u8 = 0x7E;
pub const OP_CALL_BATTLE: u8 = 0x7F;

pub const MAX_SWITCHES: usize = 256;
pub const MAX_VARIABLES: usize = 128;
pub const MAX_CHOICES_PER_PROMPT: usize = 5;
pub const MAX_ACTIVE_NPCS: usize = 32;
pub const NO_EVENT_GRAPHIC: u8 = u8::MAX;
pub const MAX_BYTECODE_PER_PAGE: usize = 4096;
pub const MAX_STRING_BYTES: usize = 16_384;

/// Supported RM2K3 event opcodes in MD04.
pub const SUPPORTED_RM2K3_OPCODES: &[i32] = &[
    0, 10, 10110, 20110, 10130, 10140, 20140, 20141, 10150, 10210, 10220, 10310, 10320, 10490,
    10710, 10720, 10730, 10810, 11030, 11110, 11120, 11130, 11330, 11410, 11610, 11910, 11930,
    11950, 11960, 12010, 22010, 22011, 12110, 12120, 12320, 12330, 12410, 22410, 5001,
];
