//! Local, project-scoped narrative memory primitives.
//!
//! This crate stores typed records only. It does not infer facts from game data,
//! approve AI suggestions, expose an MCP tool, or write to RPG Maker projects.

mod model;
mod store;

pub use model::{
    MemoryDraft, MemoryEntityKind, MemoryOrigin, MemoryRecord, MemoryReference,
    MemoryReferenceKind, MemoryState, ProjectId, ProjectIdError,
};
pub use store::{MAX_PAGE_SIZE, MemoryError, MemoryFilter, MemoryStore, ProjectMemory};
