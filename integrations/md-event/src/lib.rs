pub mod bytecode;
pub mod codegen;
pub mod compiler;

pub use bytecode::{
    MAX_ACTIVE_NPCS, MAX_BYTECODE_PER_PAGE, MAX_CHOICES_PER_PROMPT, MAX_STRING_BYTES, MAX_SWITCHES,
    MAX_VARIABLES, NO_EVENT_GRAPHIC, OP_CALL_BATTLE, OP_CALL_COMMON_EVENT, OP_CALL_SHOP,
    OP_CHANGE_GOLD, OP_CHANGE_ITEMS, OP_CTRL_SWITCH, OP_CTRL_VAR, OP_END, OP_ERASE_EVENT,
    OP_FULL_HEAL, OP_INPUT_NUMBER, OP_JUMP, OP_JUMP_IF_NOT, OP_KEY_INPUT, OP_MOVE_EVENT, OP_NOP,
    OP_OPEN_LOAD_MENU, OP_OPEN_MAIN_MENU, OP_OPEN_SAVE_MENU, OP_PICTURE_OP, OP_SET_FACE,
    OP_SET_MENU_ACCESS, OP_SHOW_CHOICES, OP_SHOW_INN, OP_SHOW_MSG, OP_TINT_SCREEN, OP_TRANSFER,
    OP_WAIT, SUPPORTED_RM2K3_OPCODES,
};
pub use codegen::emit_sgdk_events_header;
pub use compiler::{
    CompiledEvent, CompiledEventGraphicAsset, CompiledEventSet, CompiledEventTileGraphicAsset,
    CompiledPage, EventBudgetReport, EventDiagnostic, UnsupportedOpcodePolicy, compile_events,
    compile_events_with_options, compile_events_with_transfer_targets,
};
