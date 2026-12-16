//! Local, project-scoped narrative memory primitives.
//!
//! This crate stores typed records only. It does not infer facts from game data,
//! approve AI suggestions, expose an MCP tool, or write to RPG Maker projects.

mod model;
mod project_index;
mod store;

pub use model::{
    MemoryDraft, MemoryEntityKind, MemoryOrigin, MemoryRecord, MemoryReference,
    MemoryReferenceKind, MemoryState, ProjectId, ProjectIdError,
};
pub use project_index::{
    DerivationDiagnostic, DerivedProjectFacts, ProjectFactCoverage, derive_project_facts,
};
pub use store::{
    MAX_PAGE_SIZE, MAX_SEARCH_CONTEXT_BYTES, MAX_SEARCH_TEXT_BYTES, MemoryError, MemoryFilter,
    MemoryFreshness, MemorySearchHit, MemorySearchPage, MemorySearchQuery, MemoryStore,
    ProjectFactImportSummary, ProjectMemory,
};
