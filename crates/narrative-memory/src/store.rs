use crate::model::{
    MemoryDecision, MemoryDraft, MemoryEntityKind, MemoryOrigin, MemoryRecord, MemoryReference,
    MemoryReferenceKind, MemoryState, ModelError, ProjectId,
};
use crate::project_index::DerivedProjectFacts;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const APPLICATION_ID: i64 = 0x5347_444d;
const SCHEMA_VERSION: i64 = 3;
pub const MAX_PAGE_SIZE: usize = 100;
pub const MAX_SEARCH_TEXT_BYTES: usize = 512;
pub const MAX_SEARCH_CONTEXT_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryError {
    pub code: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for MemoryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for MemoryError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryFilter {
    pub entity_kind: Option<MemoryEntityKind>,
    pub state: Option<MemoryState>,
    pub after_id: Option<i64>,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFactImportSummary {
    pub project_revision: String,
    pub inserted: usize,
    pub unchanged: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFactReconciliationSummary {
    pub previous_revision: Option<String>,
    pub project_revision: String,
    pub invalidated_records: usize,
    pub unchanged_sources: usize,
    pub changed_sources: usize,
    pub added_sources: usize,
    pub removed_sources: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryDecisionEvent {
    pub decision_id: i64,
    pub memory_record_id: i64,
    pub record_sha256: String,
    pub prior_state: MemoryState,
    pub decision: MemoryDecision,
    pub decided_at_unix_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemorySearchQuery<'a> {
    pub text: Option<&'a str>,
    /// Exact project entity ID, memory source reference, or reference target.
    pub exact_id: Option<&'a str>,
    /// Local memory row ID, distinct from an RPG Maker entity ID.
    pub memory_record_id: Option<i64>,
    pub entity_kind: Option<MemoryEntityKind>,
    pub state: Option<MemoryState>,
    pub current_project_revision: &'a str,
    pub after_id: Option<i64>,
    pub limit: usize,
    pub max_context_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryFreshness {
    CurrentProjectRevision,
    OlderProjectRevision,
    ContextRevisionChanged,
    ExplicitlyStale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemorySearchHit {
    pub record: MemoryRecord,
    pub freshness: MemoryFreshness,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemorySearchPage {
    pub hits: Vec<MemorySearchHit>,
    pub next_after_id: Option<i64>,
    pub has_more: bool,
    /// Exact JSON byte length of `hits`, excluding page envelope fields.
    pub context_bytes: usize,
}

impl Default for MemoryFilter {
    fn default() -> Self {
        Self {
            entity_kind: None,
            state: None,
            after_id: None,
            limit: 50,
        }
    }
}

pub struct MemoryStore {
    connection: Connection,
    path: PathBuf,
}

pub struct ProjectMemory<'a> {
    connection: &'a mut Connection,
    project_id: ProjectId,
}

impl MemoryStore {
    /// Opens a local SQLite file. The parent directory must already exist and be
    /// private to the user; applications should create it with mode 0700.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, MemoryError> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() || !path.is_absolute() {
            return Err(error(
                "invalid_store_path",
                "O banco local precisa de um caminho absoluto.",
            ));
        }
        let parent = path.parent().ok_or(error(
            "invalid_store_path",
            "O banco local precisa estar dentro de uma pasta existente.",
        ))?;
        if !parent.is_dir() {
            return Err(error(
                "store_parent_unavailable",
                "A pasta do banco local precisa existir antes de abrir a memória.",
            ));
        }
        validate_private_parent(parent)?;
        if std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
            return Err(error(
                "store_symlink_rejected",
                "O banco de memória não pode ser um link simbólico.",
            ));
        }
        prepare_database_file(path)?;

        let mut connection = Connection::open(path).map_err(|_| {
            error(
                "store_open_failed",
                "Não foi possível abrir o banco local de memória.",
            )
        })?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(sql_error)?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(sql_error)?;
        connection
            .pragma_update(None, "trusted_schema", "OFF")
            .map_err(sql_error)?;
        connection
            .pragma_update(None, "synchronous", "FULL")
            .map_err(sql_error)?;
        initialize_schema(&mut connection)?;
        set_private_file_permissions(path)?;

        Ok(Self {
            connection,
            path: path.to_path_buf(),
        })
    }

    /// Opens an existing local database without creating, migrating, or changing
    /// permissions. Read paths use this so a query remains physically read-only.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self, MemoryError> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() || !path.is_absolute() {
            return Err(error(
                "invalid_store_path",
                "O banco local precisa de um caminho absoluto.",
            ));
        }
        let parent = path.parent().ok_or(error(
            "invalid_store_path",
            "O banco local precisa estar dentro de uma pasta existente.",
        ))?;
        if !parent.is_dir() {
            return Err(error(
                "store_parent_unavailable",
                "A pasta do banco local precisa existir antes de abrir a memória.",
            ));
        }
        validate_private_parent(parent)?;
        let metadata = std::fs::symlink_metadata(path).map_err(|_| {
            error(
                "store_not_initialized",
                "O banco local existente não está acessível.",
            )
        })?;
        if !metadata.file_type().is_file() {
            return Err(error(
                "store_symlink_rejected",
                "O banco de memória precisa ser um arquivo regular, sem links simbólicos.",
            ));
        }
        validate_private_existing_file(&metadata)?;

        let connection = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| {
            error(
                "store_open_failed",
                "Não foi possível abrir o banco local de memória em modo somente leitura.",
            )
        })?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(sql_error)?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(sql_error)?;
        connection
            .pragma_update(None, "trusted_schema", "OFF")
            .map_err(sql_error)?;
        let application_id = connection
            .pragma_query_value(None, "application_id", |row| row.get::<_, i64>(0))
            .map_err(sql_error)?;
        let schema_version = connection
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .map_err(sql_error)?;
        if application_id != APPLICATION_ID || schema_version != SCHEMA_VERSION {
            return Err(error(
                "store_schema_unsupported",
                "A busca exige um banco de memória SGD Maker já inicializado na versão atual.",
            ));
        }

        Ok(Self {
            connection,
            path: path.to_path_buf(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn for_project(
        &mut self,
        project_id: impl Into<String>,
    ) -> Result<ProjectMemory<'_>, MemoryError> {
        let project_id =
            ProjectId::parse(project_id).map_err(|_| model_error(ModelError::InvalidProjectId))?;
        Ok(ProjectMemory {
            connection: &mut self.connection,
            project_id,
        })
    }
}

impl ProjectMemory<'_> {
    pub fn project_id(&self) -> &ProjectId {
        &self.project_id
    }

    /// Stores a new game-derived fact, AI suggestion, or hypothesis.
    /// User-approved, stale, and rejected states require later explicit workflows
    /// and cannot be authored through this storage API.
    pub fn insert(&mut self, draft: &MemoryDraft) -> Result<MemoryRecord, MemoryError> {
        draft.validate().map_err(model_error)?;
        let created_at = now_unix_ms()?;
        let transaction = self.connection.transaction().map_err(sql_error)?;
        validate_memory_references(&transaction, &self.project_id, &draft.references)?;
        transaction
            .execute(
                "INSERT INTO memory_records (
                    project_id, entity_kind, title, content, state, origin_kind,
                    origin_reference, project_revision, evidence_sha256,
                    created_at_unix_ms, updated_at_unix_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                params![
                    self.project_id.as_str(),
                    draft.entity_kind.as_db(),
                    draft.title,
                    draft.content,
                    draft.state.as_db(),
                    draft.origin.as_db(),
                    draft.origin_reference,
                    draft.project_revision,
                    draft.evidence_sha256,
                    created_at,
                ],
            )
            .map_err(sql_error)?;
        let id = transaction.last_insert_rowid();
        for (ordinal, reference) in draft.references.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO memory_references (
                        project_id, record_id, ordinal, reference_kind, target_id
                    ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        self.project_id.as_str(),
                        id,
                        ordinal as i64,
                        reference.kind.as_db(),
                        reference.target_id,
                    ],
                )
                .map_err(sql_error)?;
        }
        let row = load_record_row(&transaction, &self.project_id, id)?.ok_or(error(
            "store_readback_failed",
            "O registro narrativo gravado não pôde ser lido de volta.",
        ))?;
        let record = materialize_record(&transaction, &self.project_id, row)?;
        transaction.commit().map_err(sql_error)?;
        Ok(record)
    }

    /// Persists one complete Project Core derivation for this exact revision.
    /// Repeating an identical import is idempotent; use reconciliation to change revisions.
    pub fn import_project_facts(
        &mut self,
        batch: &DerivedProjectFacts,
    ) -> Result<ProjectFactImportSummary, MemoryError> {
        let (revision, records) = validate_project_fact_batch(&self.project_id, batch)?;

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql_error)?;
        let has_other_revision: bool = transaction
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM memory_records
                    WHERE project_id = ?1 AND origin_kind = 'project_lcf'
                      AND state = 'in_game_fact' AND project_revision <> ?2
                )",
                params![self.project_id.as_str(), revision],
                |row| row.get(0),
            )
            .map_err(sql_error)?;
        if has_other_revision {
            return Err(error(
                "project_fact_revision_conflict",
                "Há fatos derivados ativos de outra revisão; use reconcile_project_facts após refresh verificado.",
            ));
        }
        let summary =
            import_project_fact_records(&transaction, &self.project_id, revision, records)?;
        transaction.commit().map_err(sql_error)?;
        Ok(summary)
    }

    /// Reconciles all derived facts against a refreshed, complete Project Core snapshot.
    /// Historical rows are retained as stale; decisions and other memory origins are untouched.
    pub fn reconcile_project_facts(
        &mut self,
        expected_previous_revision: Option<&str>,
        batch: &DerivedProjectFacts,
    ) -> Result<ProjectFactReconciliationSummary, MemoryError> {
        let (revision, records) = validate_project_fact_batch(&self.project_id, batch)?;
        if let Some(previous) = expected_previous_revision {
            if !crate::model::is_sha256_identifier(previous) {
                return Err(error(
                    "project_revision_invalid",
                    "A revisão anterior precisa ser um SHA-256 canônico.",
                ));
            }
            if previous == revision {
                return Err(error(
                    "project_fact_reconcile_same_revision",
                    "A reconciliação exige uma revisão nova; use a importação idempotente para a revisão atual.",
                ));
            }
        }

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql_error)?;
        let current = load_active_project_facts(&transaction, &self.project_id)?;
        match expected_previous_revision {
            None if !current.is_empty() => {
                return Err(error(
                    "project_fact_previous_revision_mismatch",
                    "Há fatos LCF ativos; informe a revisão anterior que será reconciliada.",
                ));
            }
            Some(expected)
                if current.is_empty()
                    || current
                        .values()
                        .any(|fact| fact.project_revision != expected) =>
            {
                return Err(error(
                    "project_fact_previous_revision_mismatch",
                    "A revisão anterior informada não corresponde a todos os fatos LCF ativos.",
                ));
            }
            _ => {}
        }

        let next_by_source = records
            .iter()
            .map(|record| (record.origin_reference.as_str(), record))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut unchanged_sources = 0;
        let mut changed_sources = 0;
        let mut removed_sources = 0;
        for (source, previous) in &current {
            match next_by_source.get(source.as_str()) {
                Some(next) if same_fact_content(previous, next) => unchanged_sources += 1,
                Some(_) => changed_sources += 1,
                None => removed_sources += 1,
            }
        }
        let added_sources = next_by_source
            .keys()
            .filter(|source| !current.contains_key(**source))
            .count();
        let invalidated_records = current.len();

        if let Some(previous) = expected_previous_revision {
            let now = now_unix_ms()?;
            let changed = transaction
                .execute(
                    "UPDATE memory_records SET state = 'stale', updated_at_unix_ms = ?1
                      WHERE project_id = ?2 AND origin_kind = 'project_lcf'
                        AND state = 'in_game_fact' AND project_revision = ?3",
                    params![now, self.project_id.as_str(), previous],
                )
                .map_err(sql_error)?;
            if changed != invalidated_records {
                return Err(error(
                    "project_fact_previous_revision_mismatch",
                    "A quantidade de fatos alterados mudou durante a reconciliação.",
                ));
            }
        }
        let imported =
            import_project_fact_records(&transaction, &self.project_id, revision, records)?;
        if imported.inserted != records.len() || imported.unchanged != 0 {
            return Err(error(
                "project_fact_reconcile_readback_mismatch",
                "A reconciliação não criou exatamente a visão derivada da nova revisão.",
            ));
        }
        transaction.commit().map_err(sql_error)?;
        Ok(ProjectFactReconciliationSummary {
            previous_revision: expected_previous_revision.map(str::to_owned),
            project_revision: revision.to_owned(),
            invalidated_records,
            unchanged_sources,
            changed_sources,
            added_sources,
            removed_sources,
        })
    }

    pub fn get(&mut self, id: i64) -> Result<Option<MemoryRecord>, MemoryError> {
        if id <= 0 {
            return Ok(None);
        }
        load_record_row(self.connection, &self.project_id, id)?
            .map(|row| materialize_record(self.connection, &self.project_id, row))
            .transpose()
    }

    /// Changes a suggestion or hypothesis only when its exact current record
    /// digest is supplied. The transition is retained in the decision journal.
    pub fn decide(
        &mut self,
        id: i64,
        expected_record_sha256: &str,
        decision: MemoryDecision,
    ) -> Result<MemoryRecord, MemoryError> {
        if id <= 0 || !crate::model::is_sha256_identifier(expected_record_sha256) {
            return Err(error(
                "memory_decision_arguments_invalid",
                "A decisão exige um ID positivo e o hash SHA-256 esperado do registro.",
            ));
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql_error)?;
        let row = load_record_row(&transaction, &self.project_id, id)?.ok_or(error(
            "memory_record_not_found",
            "O registro não existe no projeto autorizado.",
        ))?;
        let current = materialize_record(&transaction, &self.project_id, row)?;
        if memory_record_sha256(&current)? != expected_record_sha256 {
            return Err(error(
                "memory_record_revision_mismatch",
                "O registro mudou desde a revisão apresentada para confirmação.",
            ));
        }
        if !matches!(
            current.state,
            MemoryState::AiSuggestion | MemoryState::Hypothesis
        ) {
            return Err(error(
                "memory_record_not_decidable",
                "Somente sugestões ou hipóteses ainda não decididas podem receber uma decisão.",
            ));
        }
        let next_state = match decision {
            MemoryDecision::Approve => MemoryState::UserApproved,
            MemoryDecision::Reject => MemoryState::Rejected,
        };
        let decided_at = now_unix_ms()?;
        transaction
            .execute(
                "INSERT INTO memory_decisions (
                    project_id, memory_record_id, record_sha256, prior_state,
                    decision, decided_at_unix_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    self.project_id.as_str(),
                    id,
                    expected_record_sha256,
                    current.state.as_db(),
                    match decision {
                        MemoryDecision::Approve => "approve",
                        MemoryDecision::Reject => "reject",
                    },
                    decided_at,
                ],
            )
            .map_err(sql_error)?;
        transaction
            .execute(
                "UPDATE memory_records SET state = ?3, updated_at_unix_ms = ?4
                  WHERE project_id = ?1 AND id = ?2",
                params![self.project_id.as_str(), id, next_state.as_db(), decided_at],
            )
            .map_err(sql_error)?;
        let updated = load_record_row(&transaction, &self.project_id, id)?.ok_or(error(
            "store_readback_failed",
            "O registro decidido não pôde ser lido de volta.",
        ))?;
        let updated = materialize_record(&transaction, &self.project_id, updated)?;
        transaction.commit().map_err(sql_error)?;
        Ok(updated)
    }

    /// Permanently deletes one record from this project when its exact current
    /// content digest matches. Related references are removed by the FK cascade.
    pub fn delete(&mut self, id: i64, expected_record_sha256: &str) -> Result<(), MemoryError> {
        if id <= 0 || !crate::model::is_sha256_identifier(expected_record_sha256) {
            return Err(error(
                "memory_delete_arguments_invalid",
                "A exclusão exige um ID positivo e o hash SHA-256 esperado do registro.",
            ));
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql_error)?;
        let row = load_record_row(&transaction, &self.project_id, id)?.ok_or(error(
            "memory_record_not_found",
            "O registro não existe no projeto autorizado.",
        ))?;
        let current = materialize_record(&transaction, &self.project_id, row)?;
        if memory_record_sha256(&current)? != expected_record_sha256 {
            return Err(error(
                "memory_record_revision_mismatch",
                "O registro mudou desde a revisão apresentada para exclusão.",
            ));
        }
        let referenced_by_another_record: bool = transaction
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM memory_references
                    WHERE project_id = ?1 AND reference_kind = 'memory_record'
                      AND target_id = ?2 AND record_id <> ?3
                )",
                params![self.project_id.as_str(), id.to_string(), id],
                |row| row.get(0),
            )
            .map_err(sql_error)?;
        if referenced_by_another_record {
            return Err(error(
                "memory_record_has_dependents",
                "Outro registro deste projeto referencia o registro solicitado; remova ou atualize essa referência primeiro.",
            ));
        }
        transaction
            .execute(
                "DELETE FROM memory_records WHERE project_id = ?1 AND id = ?2",
                params![self.project_id.as_str(), id],
            )
            .map_err(sql_error)?;
        if load_record_row(&transaction, &self.project_id, id)?.is_some() {
            return Err(error(
                "memory_delete_readback_failed",
                "O registro ainda existe após a exclusão.",
            ));
        }
        transaction.commit().map_err(sql_error)
    }

    pub fn decisions(&self, id: i64) -> Result<Vec<MemoryDecisionEvent>, MemoryError> {
        if id <= 0 {
            return Err(error(
                "memory_record_id_invalid",
                "O ID do registro precisa ser positivo.",
            ));
        }
        let mut statement = self
            .connection
            .prepare(
                "SELECT decision_id, memory_record_id, record_sha256, prior_state,
                        decision, decided_at_unix_ms
                   FROM memory_decisions
                  WHERE project_id = ?1 AND memory_record_id = ?2
                  ORDER BY decision_id ASC LIMIT 100",
            )
            .map_err(sql_error)?;
        let rows = statement
            .query_map(params![self.project_id.as_str(), id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                ))
            })
            .map_err(sql_error)?;
        rows.map(|row| {
            let (
                decision_id,
                memory_record_id,
                record_sha256,
                prior_state,
                decision,
                decided_at_unix_ms,
            ) = row.map_err(sql_error)?;
            Ok(MemoryDecisionEvent {
                decision_id,
                memory_record_id,
                record_sha256,
                prior_state: MemoryState::from_db(&prior_state).ok_or(error(
                    "store_schema_invalid",
                    "O journal contém um estado anterior desconhecido.",
                ))?,
                decision: match decision.as_str() {
                    "approve" => MemoryDecision::Approve,
                    "reject" => MemoryDecision::Reject,
                    _ => {
                        return Err(error(
                            "store_schema_invalid",
                            "O journal contém uma decisão desconhecida.",
                        ));
                    }
                },
                decided_at_unix_ms,
            })
        })
        .collect()
    }

    pub fn list(&mut self, filter: MemoryFilter) -> Result<Vec<MemoryRecord>, MemoryError> {
        if filter.limit == 0
            || filter.limit > MAX_PAGE_SIZE
            || filter.after_id.is_some_and(|id| id < 0)
        {
            return Err(error(
                "invalid_memory_page",
                "A página precisa ter de 1 a 100 itens e um cursor não negativo.",
            ));
        }
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, entity_kind, title, content, state, origin_kind,
                        origin_reference, project_revision, evidence_sha256,
                        created_at_unix_ms, updated_at_unix_ms
                   FROM memory_records
                  WHERE project_id = ?1
                    AND (?2 IS NULL OR entity_kind = ?2)
                    AND (?3 IS NULL OR state = ?3)
                    AND (?4 IS NULL OR id > ?4)
                  ORDER BY id ASC LIMIT ?5",
            )
            .map_err(sql_error)?;
        let rows = statement
            .query_map(
                params![
                    self.project_id.as_str(),
                    filter.entity_kind.map(MemoryEntityKind::as_db),
                    filter.state.map(MemoryState::as_db),
                    filter.after_id,
                    filter.limit as i64,
                ],
                |row| {
                    Ok(RecordRow {
                        id: row.get(0)?,
                        entity_kind: row.get(1)?,
                        title: row.get(2)?,
                        content: row.get(3)?,
                        state: row.get(4)?,
                        origin: row.get(5)?,
                        origin_reference: row.get(6)?,
                        project_revision: row.get(7)?,
                        evidence_sha256: row.get(8)?,
                        created_at: row.get(9)?,
                        updated_at: row.get(10)?,
                    })
                },
            )
            .map_err(sql_error)?;
        let rows = rows.collect::<Result<Vec<_>, _>>().map_err(sql_error)?;
        drop(statement);
        rows.into_iter()
            .map(|row| materialize_record(self.connection, &self.project_id, row))
            .collect()
    }

    /// Searches only this project's records. Revision freshness is derived for
    /// this response and never mutates stored user decisions or facts.
    pub fn search(
        &mut self,
        query: MemorySearchQuery<'_>,
    ) -> Result<MemorySearchPage, MemoryError> {
        validate_search_query(&query)?;
        let pattern = query.text.map(like_pattern);
        let mut statement = self
            .connection
            .prepare(
                r#"SELECT r.id, r.entity_kind, r.title, r.content, r.state, r.origin_kind,
                          r.origin_reference, r.project_revision, r.evidence_sha256,
                          r.created_at_unix_ms, r.updated_at_unix_ms
                     FROM memory_records r
                    WHERE r.project_id = ?1
                      AND (?2 IS NULL OR r.entity_kind = ?2)
                      AND (?3 IS NULL OR r.state = ?3)
                      AND (?4 IS NULL OR r.id > ?4)
                      AND (?5 IS NULL OR r.title LIKE ?5 ESCAPE '\'
                           OR r.content LIKE ?5 ESCAPE '\'
                           OR r.origin_reference LIKE ?5 ESCAPE '\')
                      AND (?6 IS NULL OR r.origin_reference = ?6 OR EXISTS (
                            SELECT 1 FROM memory_references ref
                             WHERE ref.project_id = r.project_id AND ref.record_id = r.id
                               AND ref.target_id = ?6
                      ))
                      AND (?7 IS NULL OR r.id = ?7)
                    ORDER BY r.id ASC LIMIT ?8"#,
            )
            .map_err(sql_error)?;
        let rows = statement
            .query_map(
                params![
                    self.project_id.as_str(),
                    query.entity_kind.map(MemoryEntityKind::as_db),
                    query.state.map(MemoryState::as_db),
                    query.after_id,
                    pattern,
                    query.exact_id,
                    query.memory_record_id,
                    query.limit as i64 + 1,
                ],
                |row| {
                    Ok(RecordRow {
                        id: row.get(0)?,
                        entity_kind: row.get(1)?,
                        title: row.get(2)?,
                        content: row.get(3)?,
                        state: row.get(4)?,
                        origin: row.get(5)?,
                        origin_reference: row.get(6)?,
                        project_revision: row.get(7)?,
                        evidence_sha256: row.get(8)?,
                        created_at: row.get(9)?,
                        updated_at: row.get(10)?,
                    })
                },
            )
            .map_err(sql_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(sql_error)?;
        drop(statement);

        let mut hits = Vec::new();
        let mut context_bytes = 0usize;
        for row in rows.iter().take(query.limit) {
            let record = materialize_record(self.connection, &self.project_id, row.clone())?;
            let freshness = freshness(&record, query.current_project_revision);
            let hit = MemorySearchHit { record, freshness };
            let hit_bytes = serde_json::to_vec(&hit)
                .map_err(|_| {
                    error(
                        "memory_search_serialize_failed",
                        "O resultado da busca não pôde ser serializado.",
                    )
                })?
                .len();
            if context_bytes.saturating_add(hit_bytes) > query.max_context_bytes {
                if hits.is_empty() {
                    return Err(error(
                        "memory_search_record_exceeds_context",
                        "O primeiro resultado excede o limite de contexto; aumente o orçamento ou filtre mais.",
                    ));
                }
                break;
            }
            context_bytes += hit_bytes;
            hits.push(hit);
        }
        let has_more = rows.len() > hits.len();
        let next_after_id = if has_more {
            hits.last().map(|hit| hit.record.id)
        } else {
            None
        };
        Ok(MemorySearchPage {
            hits,
            next_after_id,
            has_more,
            context_bytes,
        })
    }
}

pub fn memory_record_sha256(record: &MemoryRecord) -> Result<String, MemoryError> {
    let bytes = serde_json::to_vec(record).map_err(|_| {
        error(
            "memory_record_serialize_failed",
            "O registro não pôde ser serializado para verificação de revisão.",
        )
    })?;
    let digest = Sha256::digest(bytes);
    let mut value = String::with_capacity(71);
    value.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write as _;
        write!(&mut value, "{byte:02x}").expect("writing to a String cannot fail");
    }
    Ok(value)
}

fn validate_project_fact_batch<'a>(
    project_id: &ProjectId,
    batch: &'a DerivedProjectFacts,
) -> Result<(&'a str, &'a [MemoryDraft]), MemoryError> {
    let (batch_project_id, revision, records, diagnostics) = batch.project_records();
    if batch_project_id != project_id {
        return Err(error(
            "memory_project_mismatch",
            "Os fatos derivados pertencem a outro projeto.",
        ));
    }
    if !crate::model::is_sha256_identifier(revision) || records.is_empty() || records.len() > 10_000
    {
        return Err(error(
            "project_fact_batch_invalid",
            "O lote de fatos precisa ter revisão válida e entre 1 e 10.000 registros.",
        ));
    }
    if !diagnostics.is_empty() {
        return Err(error(
            "project_fact_batch_incomplete",
            "Não é seguro persistir um lote com diagnósticos de extração.",
        ));
    }
    let mut source_references = BTreeSet::new();
    for record in records {
        record.validate().map_err(model_error)?;
        if record.project_revision != revision
            || record.origin != MemoryOrigin::ProjectLcf
            || record.state != MemoryState::InGameFact
        {
            return Err(error(
                "project_fact_batch_invalid",
                "Todos os fatos precisam ser fatos LCF da mesma revisão derivada.",
            ));
        }
        if !source_references.insert(record.origin_reference.as_str()) {
            return Err(error(
                "project_fact_batch_invalid",
                "O lote contém mais de um fato para a mesma fonte LCF.",
            ));
        }
    }
    Ok((revision, records))
}

fn import_project_fact_records(
    transaction: &Transaction<'_>,
    project_id: &ProjectId,
    revision: &str,
    records: &[MemoryDraft],
) -> Result<ProjectFactImportSummary, MemoryError> {
    let mut inserted = 0;
    let mut unchanged = 0;
    for record in records {
        validate_memory_references(transaction, project_id, &record.references)?;
        let existing = {
            let mut statement = transaction
                .prepare(
                    "SELECT id, entity_kind, title, content, state, origin_kind,
                            origin_reference, project_revision, evidence_sha256
                       FROM memory_records
                      WHERE project_id = ?1 AND origin_kind = 'project_lcf'
                        AND state = 'in_game_fact' AND project_revision = ?2
                        AND origin_reference = ?3 ORDER BY id",
                )
                .map_err(sql_error)?;
            let rows = statement
                .query_map(
                    params![project_id.as_str(), revision, record.origin_reference],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, String>(5)?,
                            row.get::<_, String>(6)?,
                            row.get::<_, String>(7)?,
                            row.get::<_, Option<String>>(8)?,
                        ))
                    },
                )
                .map_err(sql_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(sql_error)?;
            if rows.len() > 1 {
                return Err(error(
                    "project_fact_source_ambiguous",
                    "A fonte LCF possui vários fatos ativos na mesma revisão.",
                ));
            }
            rows.into_iter().next()
        };
        if let Some(existing) = existing {
            let existing_references = load_reference_list(transaction, project_id, existing.0)?;
            let matches = existing.1 == record.entity_kind.as_db()
                && existing.2 == record.title
                && existing.3 == record.content
                && existing.4 == record.state.as_db()
                && existing.5 == record.origin.as_db()
                && existing.6 == record.origin_reference
                && existing.7 == record.project_revision
                && existing.8 == record.evidence_sha256
                && existing_references == record.references;
            if !matches {
                return Err(error(
                    "project_fact_source_conflict",
                    "A fonte já possui um fato diferente nesta mesma revisão.",
                ));
            }
            unchanged += 1;
            continue;
        }

        let now = now_unix_ms()?;
        transaction
            .execute(
                "INSERT INTO memory_records (
                    project_id, entity_kind, title, content, state, origin_kind,
                    origin_reference, project_revision, evidence_sha256,
                    created_at_unix_ms, updated_at_unix_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                params![
                    project_id.as_str(),
                    record.entity_kind.as_db(),
                    record.title,
                    record.content,
                    record.state.as_db(),
                    record.origin.as_db(),
                    record.origin_reference,
                    record.project_revision,
                    record.evidence_sha256,
                    now,
                ],
            )
            .map_err(sql_error)?;
        let record_id = transaction.last_insert_rowid();
        for (ordinal, reference) in record.references.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO memory_references (
                        project_id, record_id, ordinal, reference_kind, target_id
                    ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        project_id.as_str(),
                        record_id,
                        ordinal as i64,
                        reference.kind.as_db(),
                        reference.target_id,
                    ],
                )
                .map_err(sql_error)?;
        }
        inserted += 1;
    }
    Ok(ProjectFactImportSummary {
        project_revision: revision.to_owned(),
        inserted,
        unchanged,
    })
}

struct ProjectFactSnapshot {
    project_revision: String,
    entity_kind: String,
    title: String,
    content: String,
    evidence_sha256: Option<String>,
    references: Vec<MemoryReference>,
}

fn load_active_project_facts(
    transaction: &Transaction<'_>,
    project_id: &ProjectId,
) -> Result<BTreeMap<String, ProjectFactSnapshot>, MemoryError> {
    let mut statement = transaction
        .prepare(
            "SELECT id, entity_kind, title, content, origin_reference,
                    project_revision, evidence_sha256
               FROM memory_records
              WHERE project_id = ?1 AND origin_kind = 'project_lcf'
                AND state = 'in_game_fact' ORDER BY id",
        )
        .map_err(sql_error)?;
    let rows = statement
        .query_map(params![project_id.as_str()], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        })
        .map_err(sql_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql_error)?;
    drop(statement);

    let mut facts = BTreeMap::new();
    for (id, entity_kind, title, content, origin_reference, project_revision, evidence_sha256) in
        rows
    {
        if facts.contains_key(&origin_reference) {
            return Err(error(
                "project_fact_source_ambiguous",
                "Há vários fatos LCF ativos para a mesma fonte; a reconciliação foi recusada.",
            ));
        }
        let references = load_reference_list(transaction, project_id, id)?;
        facts.insert(
            origin_reference,
            ProjectFactSnapshot {
                project_revision,
                entity_kind,
                title,
                content,
                evidence_sha256,
                references,
            },
        );
    }
    Ok(facts)
}

fn load_reference_list(
    transaction: &Transaction<'_>,
    project_id: &ProjectId,
    record_id: i64,
) -> Result<Vec<MemoryReference>, MemoryError> {
    let mut statement = transaction
        .prepare(
            "SELECT reference_kind, target_id FROM memory_references
              WHERE project_id = ?1 AND record_id = ?2 ORDER BY ordinal ASC",
        )
        .map_err(sql_error)?;
    statement
        .query_map(params![project_id.as_str(), record_id], |row| {
            let kind = MemoryReferenceKind::from_db(&row.get::<_, String>(0)?)
                .ok_or(rusqlite::Error::InvalidQuery)?;
            Ok(MemoryReference {
                kind,
                target_id: row.get(1)?,
            })
        })
        .map_err(sql_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql_error)
}

fn same_fact_content(previous: &ProjectFactSnapshot, next: &MemoryDraft) -> bool {
    previous.entity_kind == next.entity_kind.as_db()
        && previous.title == next.title
        && previous.content == next.content
        && previous.evidence_sha256 == next.evidence_sha256
        && previous.references == next.references
}

fn validate_search_query(query: &MemorySearchQuery<'_>) -> Result<(), MemoryError> {
    if query.text.is_none()
        && query.exact_id.is_none()
        && query.memory_record_id.is_none()
        && query.entity_kind.is_none()
    {
        return Err(error(
            "memory_search_filter_required",
            "Informe texto, ID exato ou tipo de entidade para limitar a busca.",
        ));
    }
    if query.text.is_some_and(|text| {
        text.trim().is_empty() || text.len() > MAX_SEARCH_TEXT_BYTES || text.contains('\0')
    }) || query
        .exact_id
        .is_some_and(|id| id.trim().is_empty() || id.len() > 1024 || id.contains('\0'))
    {
        return Err(error(
            "invalid_memory_search_query",
            "O texto ou ID da busca está vazio ou excede o limite permitido.",
        ));
    }
    if !crate::model::is_sha256_identifier(query.current_project_revision) {
        return Err(error(
            "project_revision_invalid",
            "A busca precisa da revisão SHA-256 observada atualmente no projeto.",
        ));
    }
    if query.limit == 0
        || query.limit > MAX_PAGE_SIZE
        || query.after_id.is_some_and(|id| id < 0)
        || query.max_context_bytes == 0
        || query.max_context_bytes > MAX_SEARCH_CONTEXT_BYTES
    {
        return Err(error(
            "invalid_memory_search_page",
            "Limite, cursor ou orçamento de contexto fora dos valores permitidos.",
        ));
    }
    Ok(())
}

fn like_pattern(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len() + 2);
    pattern.push('%');
    for ch in text.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}

fn freshness(record: &MemoryRecord, current_project_revision: &str) -> MemoryFreshness {
    if record.state == MemoryState::Stale {
        MemoryFreshness::ExplicitlyStale
    } else if record.project_revision == current_project_revision {
        MemoryFreshness::CurrentProjectRevision
    } else if matches!(
        record.origin,
        MemoryOrigin::ProjectLcf | MemoryOrigin::AuthorizedDocument
    ) {
        MemoryFreshness::OlderProjectRevision
    } else {
        MemoryFreshness::ContextRevisionChanged
    }
}

fn load_record_row(
    connection: &Connection,
    project_id: &ProjectId,
    id: i64,
) -> Result<Option<RecordRow>, MemoryError> {
    connection
        .query_row(
            "SELECT id, entity_kind, title, content, state, origin_kind,
                    origin_reference, project_revision, evidence_sha256,
                    created_at_unix_ms, updated_at_unix_ms
               FROM memory_records
              WHERE project_id = ?1 AND id = ?2",
            params![project_id.as_str(), id],
            |row| {
                Ok(RecordRow {
                    id: row.get(0)?,
                    entity_kind: row.get(1)?,
                    title: row.get(2)?,
                    content: row.get(3)?,
                    state: row.get(4)?,
                    origin: row.get(5)?,
                    origin_reference: row.get(6)?,
                    project_revision: row.get(7)?,
                    evidence_sha256: row.get(8)?,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                })
            },
        )
        .optional()
        .map_err(sql_error)
}

fn materialize_record(
    connection: &Connection,
    project_id: &ProjectId,
    row: RecordRow,
) -> Result<MemoryRecord, MemoryError> {
    let mut statement = connection
        .prepare(
            "SELECT reference_kind, target_id FROM memory_references
                  WHERE project_id = ?1 AND record_id = ?2 ORDER BY ordinal ASC",
        )
        .map_err(sql_error)?;
    let refs = statement
        .query_map(params![project_id.as_str(), row.id], |reference| {
            Ok((
                reference.get::<_, String>(0)?,
                reference.get::<_, String>(1)?,
            ))
        })
        .map_err(sql_error)?;
    let mut references = Vec::new();
    for result in refs {
        let (kind, target_id) = result.map_err(sql_error)?;
        references.push(MemoryReference {
            kind: MemoryReferenceKind::from_db(&kind).ok_or(error(
                "store_schema_invalid",
                "O banco contém um tipo de referência desconhecido.",
            ))?,
            target_id,
        });
    }
    Ok(MemoryRecord {
        id: row.id,
        project_id: project_id.clone(),
        entity_kind: MemoryEntityKind::from_db(&row.entity_kind).ok_or(error(
            "store_schema_invalid",
            "O banco contém um tipo de registro desconhecido.",
        ))?,
        title: row.title,
        content: row.content,
        state: MemoryState::from_db(&row.state).ok_or(error(
            "store_schema_invalid",
            "O banco contém um estado de memória desconhecido.",
        ))?,
        origin: MemoryOrigin::from_db(&row.origin).ok_or(error(
            "store_schema_invalid",
            "O banco contém uma origem de memória desconhecida.",
        ))?,
        origin_reference: row.origin_reference,
        project_revision: row.project_revision,
        evidence_sha256: row.evidence_sha256,
        references,
        created_at_unix_ms: row.created_at,
        updated_at_unix_ms: row.updated_at,
    })
}

#[derive(Clone)]
struct RecordRow {
    id: i64,
    entity_kind: String,
    title: String,
    content: String,
    state: String,
    origin: String,
    origin_reference: String,
    project_revision: String,
    evidence_sha256: Option<String>,
    created_at: i64,
    updated_at: i64,
}

fn initialize_schema(connection: &mut Connection) -> Result<(), MemoryError> {
    let application_id: i64 = connection
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .map_err(sql_error)?;
    let user_version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(sql_error)?;
    if application_id != 0 && application_id != APPLICATION_ID {
        return Err(error(
            "store_application_mismatch",
            "O arquivo SQLite pertence a outro aplicativo.",
        ));
    }
    if user_version > SCHEMA_VERSION {
        return Err(error(
            "store_schema_newer",
            "A versão do banco local é mais nova que esta implementação.",
        ));
    }
    if user_version == SCHEMA_VERSION {
        if application_id != APPLICATION_ID {
            return Err(error(
                "store_application_mismatch",
                "O banco não contém a identidade esperada da memória narrativa.",
            ));
        }
        return Ok(());
    }
    if user_version == 1 {
        if application_id != APPLICATION_ID {
            return Err(error(
                "store_application_mismatch",
                "O banco não contém a identidade esperada da memória narrativa.",
            ));
        }
        migrate_v1_to_v2(connection)?;
        return migrate_v2_to_v3(connection);
    }
    if user_version == 2 {
        if application_id != APPLICATION_ID {
            return Err(error(
                "store_application_mismatch",
                "O banco não contém a identidade esperada da memória narrativa.",
            ));
        }
        return migrate_v2_to_v3(connection);
    }
    let transaction = connection.transaction().map_err(sql_error)?;
    transaction
        .execute_batch(
            "CREATE TABLE memory_records (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id TEXT NOT NULL CHECK(length(project_id) = 71),
                entity_kind TEXT NOT NULL CHECK(entity_kind IN (
                    'character', 'place', 'faction', 'relationship', 'quest',
                    'world_history', 'event', 'narrative_rule', 'user_decision', 'suggestion'
                )),
                title TEXT NOT NULL CHECK(length(title) BETWEEN 1 AND 512),
                content TEXT NOT NULL CHECK(length(content) BETWEEN 1 AND 16384),
                state TEXT NOT NULL CHECK(state IN (
                    'in_game_fact', 'user_approved', 'ai_suggestion',
                    'hypothesis', 'stale', 'rejected'
                )),
                origin_kind TEXT NOT NULL CHECK(origin_kind IN (
                    'project_lcf', 'authorized_document', 'user', 'agent'
                )),
                origin_reference TEXT NOT NULL CHECK(length(origin_reference) BETWEEN 1 AND 1024),
                project_revision TEXT NOT NULL CHECK(length(project_revision) = 71),
                evidence_sha256 TEXT CHECK(evidence_sha256 IS NULL OR length(evidence_sha256) = 71),
                created_at_unix_ms INTEGER NOT NULL,
                updated_at_unix_ms INTEGER NOT NULL,
                UNIQUE(project_id, id)
            );
            CREATE INDEX memory_records_project_id_idx ON memory_records(project_id, id);
            CREATE INDEX memory_records_project_state_idx ON memory_records(project_id, state, id);
            CREATE INDEX memory_records_project_kind_idx ON memory_records(project_id, entity_kind, id);
            CREATE TABLE memory_references (
                project_id TEXT NOT NULL,
                record_id INTEGER NOT NULL,
                ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                reference_kind TEXT NOT NULL CHECK(reference_kind IN (
                    'memory_record', 'project_map', 'project_event', 'project_switch',
                    'project_variable', 'actor', 'quest'
                )),
                target_id TEXT NOT NULL CHECK(length(target_id) BETWEEN 1 AND 256),
                PRIMARY KEY(project_id, record_id, ordinal),
                FOREIGN KEY(project_id, record_id) REFERENCES memory_records(project_id, id) ON DELETE CASCADE
            );
            CREATE INDEX memory_references_target_idx
                ON memory_references(project_id, reference_kind, target_id);
            CREATE TABLE memory_decisions (
                decision_id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id TEXT NOT NULL CHECK(length(project_id) = 71),
                memory_record_id INTEGER NOT NULL,
                record_sha256 TEXT NOT NULL CHECK(length(record_sha256) = 71),
                prior_state TEXT NOT NULL CHECK(prior_state IN ('ai_suggestion', 'hypothesis')),
                decision TEXT NOT NULL CHECK(decision IN ('approve', 'reject')),
                decided_at_unix_ms INTEGER NOT NULL,
                FOREIGN KEY(project_id, memory_record_id) REFERENCES memory_records(project_id, id) ON DELETE CASCADE
            );
            CREATE INDEX memory_decisions_project_record_idx
                ON memory_decisions(project_id, memory_record_id, decision_id);",
        )
        .map_err(sql_error)?;
    transaction
        .pragma_update(None, "application_id", APPLICATION_ID)
        .map_err(sql_error)?;
    transaction
        .pragma_update(None, "user_version", SCHEMA_VERSION)
        .map_err(sql_error)?;
    transaction.commit().map_err(sql_error)
}

fn migrate_v1_to_v2(connection: &mut Connection) -> Result<(), MemoryError> {
    let transaction = connection.transaction().map_err(sql_error)?;
    transaction
        .execute_batch(
            "ALTER TABLE memory_references RENAME TO memory_references_v1;
            DROP INDEX IF EXISTS memory_references_target_idx;
            CREATE TABLE memory_references (
                project_id TEXT NOT NULL,
                record_id INTEGER NOT NULL,
                ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                reference_kind TEXT NOT NULL CHECK(reference_kind IN (
                    'memory_record', 'project_map', 'project_event', 'project_switch',
                    'project_variable', 'actor', 'quest'
                )),
                target_id TEXT NOT NULL CHECK(length(target_id) BETWEEN 1 AND 256),
                PRIMARY KEY(project_id, record_id, ordinal),
                FOREIGN KEY(project_id, record_id) REFERENCES memory_records(project_id, id) ON DELETE CASCADE
            );
            INSERT INTO memory_references(project_id, record_id, ordinal, reference_kind, target_id)
                SELECT project_id, record_id, ordinal, reference_kind, target_id
                FROM memory_references_v1;
            DROP TABLE memory_references_v1;
            CREATE INDEX memory_references_target_idx
                ON memory_references(project_id, reference_kind, target_id);",
        )
        .map_err(sql_error)?;
    transaction
        .pragma_update(None, "user_version", 2)
        .map_err(sql_error)?;
    transaction.commit().map_err(sql_error)
}

fn migrate_v2_to_v3(connection: &mut Connection) -> Result<(), MemoryError> {
    let transaction = connection.transaction().map_err(sql_error)?;
    transaction
        .execute_batch(
            "CREATE TABLE memory_decisions (
                decision_id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id TEXT NOT NULL CHECK(length(project_id) = 71),
                memory_record_id INTEGER NOT NULL,
                record_sha256 TEXT NOT NULL CHECK(length(record_sha256) = 71),
                prior_state TEXT NOT NULL CHECK(prior_state IN ('ai_suggestion', 'hypothesis')),
                decision TEXT NOT NULL CHECK(decision IN ('approve', 'reject')),
                decided_at_unix_ms INTEGER NOT NULL,
                FOREIGN KEY(project_id, memory_record_id) REFERENCES memory_records(project_id, id) ON DELETE CASCADE
            );
            CREATE INDEX memory_decisions_project_record_idx
                ON memory_decisions(project_id, memory_record_id, decision_id);",
        )
        .map_err(sql_error)?;
    transaction
        .pragma_update(None, "user_version", 3)
        .map_err(sql_error)?;
    transaction.commit().map_err(sql_error)
}

fn validate_memory_references(
    transaction: &Transaction<'_>,
    project_id: &ProjectId,
    references: &[MemoryReference],
) -> Result<(), MemoryError> {
    for reference in references {
        if reference.kind != MemoryReferenceKind::MemoryRecord {
            continue;
        }
        let target_id = reference.target_id.parse::<i64>().map_err(|_| {
            error(
                "memory_reference_invalid",
                "A referência a outro registro precisa conter um ID local válido.",
            )
        })?;
        let exists = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM memory_records WHERE project_id = ?1 AND id = ?2)",
                params![project_id.as_str(), target_id],
                |row| row.get::<_, bool>(0),
            )
            .map_err(sql_error)?;
        if !exists {
            return Err(error(
                "memory_reference_cross_project_or_missing",
                "A memória referenciada não existe no projeto autorizado.",
            ));
        }
    }
    Ok(())
}

fn now_unix_ms() -> Result<i64, MemoryError> {
    let duration = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| {
        error(
            "clock_invalid",
            "O relógio do sistema está antes do Unix epoch.",
        )
    })?;
    i64::try_from(duration.as_millis()).map_err(|_| {
        error(
            "clock_invalid",
            "O horário excede o limite de armazenamento.",
        )
    })
}

#[cfg(unix)]
fn set_private_file_permissions(path: &Path) -> Result<(), MemoryError> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(path)
        .map_err(|_| {
            error(
                "store_permissions_failed",
                "Não foi possível verificar o banco local.",
            )
        })?
        .permissions();
    permissions.set_mode(0o600);
    std::fs::set_permissions(path, permissions).map_err(|_| {
        error(
            "store_permissions_failed",
            "Não foi possível restringir as permissões do banco local.",
        )
    })
}

#[cfg(unix)]
fn validate_private_parent(path: &Path) -> Result<(), MemoryError> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = std::fs::metadata(path).map_err(|_| {
        error(
            "store_parent_unavailable",
            "A pasta do banco local não está acessível.",
        )
    })?;
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(error(
            "store_parent_not_private",
            "A pasta do banco local precisa impedir acesso de grupo e outros usuários.",
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn validate_private_existing_file(metadata: &std::fs::Metadata) -> Result<(), MemoryError> {
    use std::os::unix::fs::PermissionsExt;
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(error(
            "store_file_not_private",
            "O banco local precisa impedir leitura e escrita por grupo e outros usuários.",
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn validate_private_existing_file(_: &std::fs::Metadata) -> Result<(), MemoryError> {
    Ok(())
}

#[cfg(not(unix))]
fn validate_private_parent(_: &Path) -> Result<(), MemoryError> {
    Ok(())
}

#[cfg(unix)]
fn prepare_database_file(path: &Path) -> Result<(), MemoryError> {
    use std::os::unix::fs::OpenOptionsExt;
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
    {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => {
            return Err(error(
                "store_open_failed",
                "Não foi possível criar o banco local de memória.",
            ));
        }
    }
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| error("store_open_failed", "O banco local não está acessível."))?;
    if !metadata.file_type().is_file() {
        return Err(error(
            "store_file_invalid",
            "O caminho do banco local precisa apontar para um arquivo regular.",
        ));
    }
    set_private_file_permissions(path)
}

#[cfg(not(unix))]
fn prepare_database_file(path: &Path) -> Result<(), MemoryError> {
    if std::fs::symlink_metadata(path).is_ok_and(|metadata| !metadata.file_type().is_file()) {
        return Err(error(
            "store_file_invalid",
            "O caminho do banco local precisa apontar para um arquivo regular.",
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn set_private_file_permissions(_: &Path) -> Result<(), MemoryError> {
    Ok(())
}

fn model_error(model_error: ModelError) -> MemoryError {
    match model_error {
        ModelError::InvalidProjectId => error(
            "project_id_invalid",
            "O ID do projeto não é um SHA-256 canônico.",
        ),
        ModelError::InvalidProjectRevision => error(
            "project_revision_invalid",
            "A revisão de origem precisa ser um SHA-256 canônico.",
        ),
        ModelError::InvalidEvidenceDigest => error(
            "evidence_sha256_invalid",
            "O hash da evidência precisa ser um SHA-256 canônico.",
        ),
        ModelError::InvalidOriginReference => error(
            "origin_reference_invalid",
            "A origem precisa identificar um registro ou fonte autorizada.",
        ),
        ModelError::InvalidStateOrigin => error(
            "memory_state_origin_mismatch",
            "O estado da memória não corresponde à origem declarada.",
        ),
        ModelError::UserDecisionRequired => error(
            "user_decision_required",
            "Aprovar, rejeitar ou marcar conteúdo obsoleto exige o fluxo humano/de sincronização próprio.",
        ),
        ModelError::InvalidText => error(
            "memory_text_invalid",
            "Título e conteúdo precisam ser não vazios, sem NUL e respeitar os limites.",
        ),
        ModelError::TooManyReferences => error(
            "memory_references_too_many",
            "Um registro pode conter no máximo 64 referências.",
        ),
        ModelError::InvalidReference => error(
            "memory_reference_invalid",
            "Cada referência precisa de identificador válido e limitado.",
        ),
    }
}

fn sql_error(_: rusqlite::Error) -> MemoryError {
    error(
        "store_operation_failed",
        "A operação no banco de memória local falhou.",
    )
}

fn error(code: &'static str, message: &'static str) -> MemoryError {
    MemoryError { code, message }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    const PROJECT_A: &str =
        "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const PROJECT_B: &str =
        "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const REVISION: &str =
        "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(1);

    struct TestDatabase(PathBuf);

    impl TestDatabase {
        fn open() -> (Self, MemoryStore) {
            let id = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "sgd-maker-narrative-memory-{}-{id}",
                std::process::id()
            ));
            std::fs::create_dir(&dir).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            }
            let path = dir.join("memory.sqlite3");
            let store = MemoryStore::open(&path).unwrap();
            (Self(dir), store)
        }
    }

    impl Drop for TestDatabase {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn draft(state: MemoryState, origin: MemoryOrigin) -> MemoryDraft {
        MemoryDraft {
            entity_kind: MemoryEntityKind::Character,
            title: "Mara".into(),
            content: "A guardiã protege o portão norte.".into(),
            state,
            origin,
            origin_reference: "map:2/event:11".into(),
            project_revision: REVISION.into(),
            evidence_sha256: None,
            references: vec![MemoryReference {
                kind: MemoryReferenceKind::ProjectEvent,
                target_id: "2:11".into(),
            }],
        }
    }

    #[test]
    fn persists_typed_records_and_references_across_reopen() {
        let (directory, mut store) = TestDatabase::open();
        let expected = {
            let mut project = store.for_project(PROJECT_A).unwrap();
            project
                .insert(&draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf))
                .unwrap()
        };
        drop(store);

        let mut store = MemoryStore::open(directory.0.join("memory.sqlite3")).unwrap();
        let actual = store
            .for_project(PROJECT_A)
            .unwrap()
            .get(expected.id)
            .unwrap()
            .unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.project_revision, REVISION);
        assert_eq!(actual.references[0].target_id, "2:11");
    }

    #[test]
    fn read_only_open_searches_existing_database_without_changing_bytes() {
        let (directory, mut store) = TestDatabase::open();
        store
            .for_project(PROJECT_A)
            .unwrap()
            .insert(&draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf))
            .unwrap();
        drop(store);

        let path = directory.0.join("memory.sqlite3");
        let before = std::fs::read(&path).unwrap();
        let mut store = MemoryStore::open_read_only(&path).unwrap();
        let page = store
            .for_project(PROJECT_A)
            .unwrap()
            .search(MemorySearchQuery {
                text: Some("guardiã"),
                exact_id: None,
                memory_record_id: None,
                entity_kind: None,
                state: None,
                current_project_revision: REVISION,
                after_id: None,
                limit: 10,
                max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
            })
            .unwrap();
        assert_eq!(page.hits.len(), 1);
        drop(store);
        assert_eq!(std::fs::read(&path).unwrap(), before);

        let missing = directory.0.join("missing.sqlite3");
        assert_eq!(
            MemoryStore::open_read_only(&missing).err().unwrap().code,
            "store_not_initialized"
        );
        assert!(!missing.exists());
    }

    #[test]
    fn explicit_decisions_are_hash_bound_and_audited() {
        let (_directory, mut store) = TestDatabase::open();
        let mut memory = store.for_project(PROJECT_A).unwrap();
        let record = memory
            .insert(&draft(MemoryState::AiSuggestion, MemoryOrigin::Agent))
            .unwrap();
        let digest = memory_record_sha256(&record).unwrap();
        let stale_digest = format!("sha256:{}", "0".repeat(64));

        assert_eq!(
            memory
                .decide(record.id, &stale_digest, MemoryDecision::Approve)
                .unwrap_err()
                .code,
            "memory_record_revision_mismatch"
        );
        assert_eq!(
            memory.get(record.id).unwrap().unwrap().state,
            MemoryState::AiSuggestion
        );

        let approved = memory
            .decide(record.id, &digest, MemoryDecision::Approve)
            .unwrap();
        assert_eq!(approved.state, MemoryState::UserApproved);
        let history = memory.decisions(record.id).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].decision, MemoryDecision::Approve);
        assert_eq!(history[0].prior_state, MemoryState::AiSuggestion);
        assert_eq!(history[0].record_sha256, digest);

        assert_eq!(
            memory
                .decide(
                    record.id,
                    &memory_record_sha256(&approved).unwrap(),
                    MemoryDecision::Reject
                )
                .unwrap_err()
                .code,
            "memory_record_not_decidable"
        );
        assert_eq!(memory.decisions(record.id).unwrap().len(), 1);
    }

    #[test]
    fn delete_is_project_scoped_revision_checked_and_rejects_referenced_facts() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project_a = store.for_project(PROJECT_A).unwrap();
        let parent = project_a
            .insert(&draft(MemoryState::Hypothesis, MemoryOrigin::User))
            .unwrap();
        let child_draft = MemoryDraft {
            references: vec![MemoryReference {
                kind: MemoryReferenceKind::MemoryRecord,
                target_id: parent.id.to_string(),
            }],
            ..draft(MemoryState::AiSuggestion, MemoryOrigin::Agent)
        };
        let child = project_a.insert(&child_draft).unwrap();
        drop(project_a);
        let mut other_project = store.for_project(PROJECT_B).unwrap();
        let other = other_project.get(parent.id).unwrap();
        assert!(other.is_none());
        drop(other_project);
        let mut project_a = store.for_project(PROJECT_A).unwrap();

        assert_eq!(
            project_a
                .delete(parent.id, &memory_record_sha256(&parent).unwrap())
                .unwrap_err()
                .code,
            "memory_record_has_dependents"
        );
        assert!(project_a.get(parent.id).unwrap().is_some());

        project_a
            .delete(child.id, &memory_record_sha256(&child).unwrap())
            .unwrap();
        assert!(project_a.get(child.id).unwrap().is_none());
        project_a
            .delete(parent.id, &memory_record_sha256(&parent).unwrap())
            .unwrap();
        assert!(project_a.get(parent.id).unwrap().is_none());
        drop(project_a);

        let other_record = store
            .for_project(PROJECT_B)
            .unwrap()
            .insert(&draft(MemoryState::AiSuggestion, MemoryOrigin::Agent))
            .unwrap();
        assert!(
            store
                .for_project(PROJECT_A)
                .unwrap()
                .delete(
                    other_record.id,
                    &memory_record_sha256(&other_record).unwrap()
                )
                .is_err()
        );
        assert!(
            store
                .for_project(PROJECT_B)
                .unwrap()
                .get(other_record.id)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn migrates_v1_references_and_preserves_rows() {
        let (directory, mut store) = TestDatabase::open();
        let original = store
            .for_project(PROJECT_A)
            .unwrap()
            .insert(&draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf))
            .unwrap();
        drop(store);

        let connection = Connection::open(directory.0.join("memory.sqlite3")).unwrap();
        connection
            .execute_batch(
                "DROP TABLE memory_decisions;
                DROP TABLE memory_references;
                CREATE TABLE memory_references (
                    project_id TEXT NOT NULL,
                    record_id INTEGER NOT NULL,
                    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                    reference_kind TEXT NOT NULL CHECK(reference_kind IN (
                        'memory_record', 'project_map', 'project_event', 'actor', 'quest'
                    )),
                    target_id TEXT NOT NULL CHECK(length(target_id) BETWEEN 1 AND 256),
                    PRIMARY KEY(project_id, record_id, ordinal),
                    FOREIGN KEY(project_id, record_id) REFERENCES memory_records(project_id, id) ON DELETE CASCADE
                );
                INSERT INTO memory_references(project_id, record_id, ordinal, reference_kind, target_id)
                    VALUES ('sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 1, 0, 'project_event', '2:11');
                CREATE INDEX memory_references_target_idx
                    ON memory_references(project_id, reference_kind, target_id);
                PRAGMA user_version = 1;",
            )
            .unwrap();
        drop(connection);

        let mut store = MemoryStore::open(directory.0.join("memory.sqlite3")).unwrap();
        let mut project = store.for_project(PROJECT_A).unwrap();
        let restored = project.get(original.id).unwrap().unwrap();
        assert_eq!(restored.references[0].target_id, "2:11");
        let mut new_draft = draft(MemoryState::AiSuggestion, MemoryOrigin::Agent);
        new_draft.references = vec![MemoryReference {
            kind: MemoryReferenceKind::ProjectSwitch,
            target_id: "7".into(),
        }];
        let inserted = project.insert(&new_draft).unwrap();
        assert_eq!(
            inserted.references[0].kind,
            MemoryReferenceKind::ProjectSwitch
        );
    }

    #[test]
    fn migrates_v2_decision_journal_without_losing_records() {
        let (directory, mut store) = TestDatabase::open();
        let record = store
            .for_project(PROJECT_A)
            .unwrap()
            .insert(&draft(MemoryState::Hypothesis, MemoryOrigin::User))
            .unwrap();
        drop(store);

        let path = directory.0.join("memory.sqlite3");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch("DROP TABLE memory_decisions; PRAGMA user_version = 2;")
            .unwrap();
        drop(connection);

        let mut store = MemoryStore::open(&path).unwrap();
        let restored = store
            .for_project(PROJECT_A)
            .unwrap()
            .get(record.id)
            .unwrap()
            .unwrap();
        assert_eq!(restored, record);
        let connection = Connection::open(&path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 3);
    }

    #[test]
    fn project_scope_prevents_cross_project_reads_and_reference_links() {
        let (_directory, mut store) = TestDatabase::open();
        let record = store
            .for_project(PROJECT_A)
            .unwrap()
            .insert(&draft(MemoryState::AiSuggestion, MemoryOrigin::Agent))
            .unwrap();
        assert!(
            store
                .for_project(PROJECT_B)
                .unwrap()
                .get(record.id)
                .unwrap()
                .is_none()
        );

        let mut cross_project_reference = draft(MemoryState::AiSuggestion, MemoryOrigin::Agent);
        cross_project_reference.references = vec![MemoryReference {
            kind: MemoryReferenceKind::MemoryRecord,
            target_id: record.id.to_string(),
        }];
        let error = store
            .for_project(PROJECT_B)
            .unwrap()
            .insert(&cross_project_reference)
            .unwrap_err();
        assert_eq!(error.code, "memory_reference_cross_project_or_missing");
    }

    #[test]
    fn refuses_unconfirmed_states_and_mismatched_origins() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project = store.for_project(PROJECT_A).unwrap();
        let error = project
            .insert(&draft(MemoryState::UserApproved, MemoryOrigin::User))
            .unwrap_err();
        assert_eq!(error.code, "user_decision_required");
        let error = project
            .insert(&draft(MemoryState::InGameFact, MemoryOrigin::Agent))
            .unwrap_err();
        assert_eq!(error.code, "memory_state_origin_mismatch");
        assert!(project.list(MemoryFilter::default()).unwrap().is_empty());
    }

    #[test]
    fn listing_is_project_scoped_filtered_and_cursor_paginated() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project = store.for_project(PROJECT_A).unwrap();
        let first = project
            .insert(&draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf))
            .unwrap();
        let mut second_draft = draft(MemoryState::AiSuggestion, MemoryOrigin::Agent);
        second_draft.entity_kind = MemoryEntityKind::Place;
        let second = project.insert(&second_draft).unwrap();

        let items = project
            .list(MemoryFilter {
                entity_kind: None,
                state: Some(MemoryState::AiSuggestion),
                after_id: Some(first.id),
                limit: 10,
            })
            .unwrap();
        assert_eq!(
            items.iter().map(|item| item.id).collect::<Vec<_>>(),
            [second.id]
        );
        assert_eq!(items[0].entity_kind, MemoryEntityKind::Place);
    }

    #[test]
    fn search_matches_text_or_exact_reference_and_marks_revision_freshness() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project = store.for_project(PROJECT_A).unwrap();
        let mut current = draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf);
        current.title = "Mercador da cidade".into();
        current.content = "Oferece conhecer a cidade.".into();
        current.references = vec![MemoryReference {
            kind: MemoryReferenceKind::ProjectMap,
            target_id: "2".into(),
        }];
        let first = project.insert(&current).unwrap();

        let mut older = current.clone();
        older.title = "Mercador antigo".into();
        older.origin_reference = "map:2/event:12".into();
        older.references = vec![MemoryReference {
            kind: MemoryReferenceKind::ProjectMap,
            target_id: "3".into(),
        }];
        older.project_revision =
            "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".into();
        let second = project.insert(&older).unwrap();

        let first_page = project
            .search(MemorySearchQuery {
                text: Some("Mercador"),
                exact_id: None,
                memory_record_id: None,
                entity_kind: Some(MemoryEntityKind::Character),
                state: None,
                current_project_revision: REVISION,
                after_id: None,
                limit: 1,
                max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
            })
            .unwrap();
        assert_eq!(first_page.hits[0].record.id, first.id);
        assert_eq!(
            first_page.hits[0].freshness,
            MemoryFreshness::CurrentProjectRevision
        );
        assert_eq!(first_page.next_after_id, Some(first.id));
        assert!(first_page.has_more);

        let second_page = project
            .search(MemorySearchQuery {
                text: Some("Mercador"),
                exact_id: None,
                memory_record_id: None,
                entity_kind: Some(MemoryEntityKind::Character),
                state: None,
                current_project_revision: REVISION,
                after_id: first_page.next_after_id,
                limit: 1,
                max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
            })
            .unwrap();
        assert_eq!(second_page.hits[0].record.id, second.id);
        assert_eq!(
            second_page.hits[0].freshness,
            MemoryFreshness::OlderProjectRevision
        );
        assert!(!second_page.has_more);

        let by_id = project
            .search(MemorySearchQuery {
                text: None,
                exact_id: Some("2"),
                memory_record_id: None,
                entity_kind: None,
                state: None,
                current_project_revision: REVISION,
                after_id: None,
                limit: 10,
                max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
            })
            .unwrap();
        assert_eq!(by_id.hits.len(), 1);
        assert_eq!(by_id.hits[0].record.id, first.id);

        let by_memory_id = project
            .search(MemorySearchQuery {
                text: None,
                exact_id: None,
                memory_record_id: Some(second.id),
                entity_kind: None,
                state: None,
                current_project_revision: REVISION,
                after_id: None,
                limit: 10,
                max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
            })
            .unwrap();
        assert_eq!(by_memory_id.hits.len(), 1);
        assert_eq!(by_memory_id.hits[0].record.id, second.id);
    }

    #[test]
    fn search_escapes_like_wildcards_and_enforces_context_budget() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project = store.for_project(PROJECT_A).unwrap();
        project
            .insert(&draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf))
            .unwrap();

        let wildcard = project
            .search(MemorySearchQuery {
                text: Some("%"),
                exact_id: None,
                memory_record_id: None,
                entity_kind: None,
                state: None,
                current_project_revision: REVISION,
                after_id: None,
                limit: 10,
                max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
            })
            .unwrap();
        assert!(wildcard.hits.is_empty());

        let error = project
            .search(MemorySearchQuery {
                text: Some("Mara"),
                exact_id: None,
                memory_record_id: None,
                entity_kind: None,
                state: None,
                current_project_revision: REVISION,
                after_id: None,
                limit: 10,
                max_context_bytes: 1,
            })
            .unwrap_err();
        assert_eq!(error.code, "memory_search_record_exceeds_context");
    }

    #[test]
    fn search_rejects_unbounded_or_unanchored_queries() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project = store.for_project(PROJECT_A).unwrap();
        let base = MemorySearchQuery {
            text: None,
            exact_id: None,
            memory_record_id: None,
            entity_kind: None,
            state: None,
            current_project_revision: REVISION,
            after_id: None,
            limit: 10,
            max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
        };
        assert_eq!(
            project.search(base).unwrap_err().code,
            "memory_search_filter_required"
        );
        assert_eq!(
            project
                .search(MemorySearchQuery {
                    current_project_revision: "unknown",
                    entity_kind: Some(MemoryEntityKind::Place),
                    ..base
                })
                .unwrap_err()
                .code,
            "project_revision_invalid"
        );
    }

    #[test]
    fn search_does_not_cross_project_boundaries() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project_a = store.for_project(PROJECT_A).unwrap();
        project_a
            .insert(&draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf))
            .unwrap();
        drop(project_a);
        let mut project_b = store.for_project(PROJECT_B).unwrap();
        project_b
            .insert(&draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf))
            .unwrap();
        drop(project_b);

        let result = store
            .for_project(PROJECT_A)
            .unwrap()
            .search(MemorySearchQuery {
                text: Some("Mara"),
                exact_id: None,
                memory_record_id: None,
                entity_kind: None,
                state: None,
                current_project_revision: REVISION,
                after_id: None,
                limit: 10,
                max_context_bytes: MAX_SEARCH_CONTEXT_BYTES,
            })
            .unwrap();
        assert_eq!(result.hits.len(), 1);
        assert_eq!(result.hits[0].record.project_id.as_str(), PROJECT_A);
    }

    #[test]
    fn insert_rolls_back_record_when_reference_is_missing() {
        let (_directory, mut store) = TestDatabase::open();
        let mut project = store.for_project(PROJECT_A).unwrap();
        let mut invalid = draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf);
        invalid.references = vec![MemoryReference {
            kind: MemoryReferenceKind::MemoryRecord,
            target_id: "999".into(),
        }];
        assert!(project.insert(&invalid).is_err());
        assert!(project.list(MemoryFilter::default()).unwrap().is_empty());
    }

    #[test]
    fn rejects_symlinked_database_and_invalid_pagination() {
        let (directory, store) = TestDatabase::open();
        let mut store = store;
        let bad_path = directory.0.join("linked.sqlite3");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(directory.0.join("memory.sqlite3"), &bad_path).unwrap();
            assert_eq!(
                MemoryStore::open(&bad_path).err().unwrap().code,
                "store_symlink_rejected"
            );
        }
        let error = store
            .for_project(PROJECT_A)
            .unwrap()
            .list(MemoryFilter {
                limit: MAX_PAGE_SIZE + 1,
                ..MemoryFilter::default()
            })
            .unwrap_err();
        assert_eq!(error.code, "invalid_memory_page");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(directory.0.join("memory.sqlite3"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_public_parent_directory() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "sgd-maker-narrative-memory-public-{}",
            std::process::id()
        ));
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = MemoryStore::open(dir.join("memory.sqlite3")).err().unwrap();
        assert_eq!(error.code, "store_parent_not_private");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn validates_revision_and_digest_before_persistence() {
        let (_directory, mut store) = TestDatabase::open();
        let mut invalid = draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf);
        invalid.project_revision = "unknown".into();
        assert_eq!(
            store
                .for_project(PROJECT_A)
                .unwrap()
                .insert(&invalid)
                .unwrap_err()
                .code,
            "project_revision_invalid"
        );
        let mut invalid = draft(MemoryState::InGameFact, MemoryOrigin::ProjectLcf);
        invalid.evidence_sha256 = Some("sha256:bad".into());
        assert_eq!(
            store
                .for_project(PROJECT_A)
                .unwrap()
                .insert(&invalid)
                .unwrap_err()
                .code,
            "evidence_sha256_invalid"
        );
    }
}
