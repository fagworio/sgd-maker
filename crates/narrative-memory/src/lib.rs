//! Local, project-scoped narrative memory primitives.
//!
//! This crate stores typed records, records explicit review decisions, and can
//! derive deterministic facts through Project Core. It does not infer narrative
//! meaning, expose MCP tools, or write to RPG Maker projects.

mod consistency;
mod model;
mod project_index;
mod store;

pub use consistency::{
    ConsistencyDiagnostic, ConsistencySeverity, MemoryConsistencyReport, check_memory_consistency,
};
pub use model::{
    MemoryDecision, MemoryDraft, MemoryEntityKind, MemoryOrigin, MemoryRecord, MemoryReference,
    MemoryReferenceKind, MemoryState, ProjectId, ProjectIdError,
};
pub use project_index::{
    DerivationDiagnostic, DerivationError, DerivedProjectFacts, ProjectFactCoverage,
    derive_project_facts,
};
pub use store::{
    MAX_PAGE_SIZE, MAX_SEARCH_CONTEXT_BYTES, MAX_SEARCH_TEXT_BYTES, MemoryDecisionEvent,
    MemoryError, MemoryFilter, MemoryFreshness, MemorySearchHit, MemorySearchPage,
    MemorySearchQuery, MemoryStore, ProjectFactImportSummary, ProjectFactReconciliationSummary,
    ProjectMemory, memory_record_sha256,
};
