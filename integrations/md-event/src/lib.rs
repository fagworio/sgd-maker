pub mod bytecode;
pub mod codegen;
pub mod compiler;

pub use bytecode::{
    MAX_BYTECODE_PER_PAGE, MAX_CHOICES_PER_PROMPT, MAX_STRING_BYTES, MAX_SWITCHES, MAX_VARIABLES,
    OP_CTRL_SWITCH, OP_CTRL_VAR, OP_END, OP_JUMP, OP_JUMP_IF_NOT, OP_NOP, OP_SHOW_CHOICES,
    OP_SHOW_MSG, OP_TRANSFER, OP_WAIT, SUPPORTED_RM2K3_OPCODES,
};
pub use codegen::emit_sgdk_events_header;
pub use compiler::{
    CompiledEvent, CompiledEventSet, CompiledPage, EventBudgetReport, EventDiagnostic,
    UnsupportedOpcodePolicy, compile_events,
};
