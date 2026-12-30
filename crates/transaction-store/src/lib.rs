//! Staging and journaled application for reviewed ChangeSet previews.
//!
//! Project writes are available only to an MCP process explicitly configured with
//! `--write-root` equal to its single authorized disposable project. Human approval
//! remains the default; the separate QA-automatic contract is available only when
//! the MCP process explicitly enables and validates its disposable QA scope.

pub mod journal;
pub mod recompute;
pub mod recovery;

pub use recovery::{
    recover_qa_automatic_transaction_cancellable, recover_staging, recover_staging_cancellable,
    recover_transaction_cancellable,
};

use serde::{Deserialize, Serialize};
use sgd_maker_project_core::ProjectSession;
use sgd_maker_project_core::change_set::ChangePreview;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use journal::*;
use recompute::{
    ensure_supported_operation, validate_planned_operation_bytes,
    verify_applied_encoding_transaction,
};
pub(crate) static NEXT_TRANSACTION: AtomicU64 = AtomicU64::new(0);
pub(crate) static PROCESS_STAGING_LOCK: Mutex<()> = Mutex::new(());

#[cfg(any(test, feature = "process-test-hooks"))]
pub(crate) fn process_test_checkpoint(name: &str) {
    if std::env::var("SGD_MAKER_TRANSACTION_TEST_FAILPOINT").as_deref() != Ok(name) {
        return;
    }
    let Some(marker) = std::env::var_os("SGD_MAKER_TRANSACTION_TEST_MARKER") else {
        return;
    };
    fs::write(marker, name.as_bytes()).expect("write transaction process failpoint marker");
    loop {
        std::thread::park_timeout(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(any(test, feature = "process-test-hooks")))]
#[inline]
fn process_test_checkpoint(_: &str) {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagingError {
    pub code: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for StagingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for StagingError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StagingReceipt {
    pub manifest_version: String,
    pub transaction_id: String,
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub source_file: String,
    pub before_sha256: String,
    pub after_sha256: String,
    pub operation: serde_json::Value,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub project_id: String,
    pub project_root_touched: bool,
    pub project_files_modified: bool,
    pub removed_incomplete: Vec<String>,
    pub retained_staged: Vec<String>,
    pub recovered_applications: Vec<String>,
    pub recovered_undos: Vec<String>,
}

/// Read-only proof that a project revision descends from a specific editor/runtime
/// encoding profile through applied, authorized and byte-verifiable transactions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodingEvidenceLineage {
    pub project_id: String,
    pub base_revision: String,
    pub current_revision: String,
    pub encoding: String,
    pub evidence_sha256: String,
    /// Transactions are ordered oldest to newest.
    pub transaction_ids: Vec<String>,
}

/// All fields a client must show and bind before the separate approval action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalReview {
    pub connection_name: String,
    pub canonical_project_root: String,
    pub project_name: String,
    pub transaction_id: String,
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub operation: serde_json::Value,
    pub source_file: String,
    pub before_sha256: String,
    pub after_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HumanApprovalReceipt {
    pub approval_version: String,
    pub connection_name: String,
    pub canonical_project_root: String,
    pub project_name: String,
    pub transaction_id: String,
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub operation: serde_json::Value,
    pub source_file: String,
    pub before_sha256: String,
    pub after_sha256: String,
    pub approval_channel: String,
    pub approved_at_unix_ms: u128,
    pub approval_sha256: String,
}

/// A machine authorization bound to one staged transaction in an explicitly
/// enabled disposable QA process. It is deliberately distinct from a human receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QaAutomaticAuthorizationReceipt {
    pub authorization_version: String,
    pub authorization_mode: String,
    pub connection_name: String,
    pub canonical_project_root: String,
    pub project_name: String,
    pub transaction_id: String,
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub operation: serde_json::Value,
    pub source_file: String,
    pub before_sha256: String,
    pub after_sha256: String,
    pub authorized_at_unix_ms: u128,
    pub authorization_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionAuthorizationMode {
    HumanApproval,
    QaAutomatic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TransactionAuthorization {
    Human(HumanApprovalReceipt),
    QaAutomatic(QaAutomaticAuthorizationReceipt),
}

impl TransactionAuthorization {
    fn mode(&self) -> TransactionAuthorizationMode {
        match self {
            Self::Human(_) => TransactionAuthorizationMode::HumanApproval,
            Self::QaAutomatic(_) => TransactionAuthorizationMode::QaAutomatic,
        }
    }

    fn digest(&self) -> &str {
        match self {
            Self::Human(receipt) => &receipt.approval_sha256,
            Self::QaAutomatic(receipt) => &receipt.authorization_sha256,
        }
    }

    fn review(&self) -> ApprovalReview {
        match self {
            Self::Human(receipt) => approval_review_for(receipt),
            Self::QaAutomatic(receipt) => qa_review_for(receipt),
        }
    }
}

struct ApplyAuthorization<'a> {
    expected_receipt: Option<&'a StagingReceipt>,
    expected_review: Option<&'a ApprovalReview>,
    transaction_id: &'a str,
    authorization_sha256: &'a str,
    mode: TransactionAuthorizationMode,
    connection_name: &'a str,
}

struct UndoAuthorization<'a> {
    transaction_id: &'a str,
    authorization_sha256: &'a str,
    mode: TransactionAuthorizationMode,
    connection_name: &'a str,
    expected_review: Option<&'a ApprovalReview>,
    expected_current_revision: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationReceipt {
    pub transaction_id: String,
    pub project_id: String,
    pub project_revision: String,
    pub applied_revision: String,
    pub proposal_sha256: String,
    pub operation: serde_json::Value,
    pub source_file: String,
    pub before_sha256: String,
    pub after_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_sha256: Option<String>,
    pub authorization_mode: String,
    pub authorization_sha256: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UndoReceipt {
    pub transaction_id: String,
    pub project_id: String,
    pub project_revision: String,
    pub restored_sha256: String,
    pub authorization_mode: String,
    pub authorization_sha256: String,
    pub state: String,
}

pub fn stage_preview(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    preview: &ChangePreview,
) -> Result<StagingReceipt, StagingError> {
    stage_preview_with_cancel(project_root, staging_root, preview, || false)
}

/// Cooperative variant used by the MCP timeout path. Cancellation is checked before
/// and between staging writes; an interrupted bundle is removed before returning.
pub fn stage_preview_cancellable(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    preview: &ChangePreview,
    cancelled: &AtomicBool,
) -> Result<StagingReceipt, StagingError> {
    stage_preview_with_cancel(project_root, staging_root, preview, || {
        cancelled.load(Ordering::Acquire)
    })
}

fn stage_preview_with_cancel(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    preview: &ChangePreview,
    is_cancelled: impl Fn() -> bool,
) -> Result<StagingReceipt, StagingError> {
    ensure_not_cancelled(&is_cancelled)?;
    validate_preview(preview)?;
    let project_root = canonical_directory(project_root.as_ref(), "project_unavailable")?;
    let staging_root = canonical_directory(staging_root.as_ref(), "staging_root_invalid")?;
    if paths_overlap(&project_root, &staging_root) {
        return Err(error(
            "staging_root_inside_project",
            "The staging directory must be separate from the authorized project.",
        ));
    }

    let project_id = sha256(project_root.to_string_lossy().as_bytes());
    if preview.project_id != project_id {
        return Err(error(
            "project_identity_mismatch",
            "The preview does not belong to the supplied canonical project directory.",
        ));
    }

    let target = authorized_transaction_source_path(&project_root, &preview.source_file)?;
    let before_bytes = read_regular_file(&target, "source_file_invalid")?;
    if sha256(&before_bytes) != preview.before_sha256 {
        return Err(error(
            "source_revision_changed",
            "The source LMU no longer matches the preview before hash.",
        ));
    }
    let session = open_project_session(&project_root)?;
    if session.project_id() != project_id {
        return Err(error(
            "project_identity_mismatch",
            "The preview does not belong to the supplied canonical project directory.",
        ));
    }
    ensure_project_revision(&session, &preview.project_revision)?;
    if sha256(&preview.planned_bytes) != preview.after_sha256 {
        return Err(error(
            "planned_bytes_hash_mismatch",
            "The planned LMU bytes do not match the preview after hash.",
        ));
    }
    validate_planned_operation_bytes(
        &preview.source_file,
        &preview.operation,
        &before_bytes,
        &preview.planned_bytes,
    )?;

    let project_bucket = staging_root.join(project_id.trim_start_matches("sha256:"));
    ensure_child_directory(&staging_root, &project_bucket)?;
    let _coordination_lock = acquire_bucket_lock(&project_bucket)?;
    ensure_not_cancelled(&is_cancelled)?;
    let transaction_id = transaction_id(preview);
    let transaction_dir = project_bucket.join(&transaction_id);
    fs::create_dir(&transaction_dir).map_err(|_| {
        error(
            "transaction_collision",
            "A staging transaction with this identifier already exists or cannot be created.",
        )
    })?;

    let manifest = manifest_from_preview(preview, &transaction_id, "staged");
    let pending_manifest = manifest_from_preview(preview, &transaction_id, "preparing");

    let write_result = (|| {
        ensure_not_cancelled(&is_cancelled)?;
        let pending_bytes = serde_json::to_vec_pretty(&pending_manifest).map_err(|_| {
            error(
                "manifest_encode_failed",
                "The recovery marker could not be encoded.",
            )
        })?;
        write_new_synced(&transaction_dir.join(PENDING_FILE), &pending_bytes)?;
        sync_directory(&transaction_dir)?;
        ensure_not_cancelled(&is_cancelled)?;
        write_new_synced(&transaction_dir.join(BEFORE_FILE), &before_bytes)?;
        ensure_not_cancelled(&is_cancelled)?;
        write_new_synced(&transaction_dir.join(AFTER_FILE), &preview.planned_bytes)?;
        ensure_not_cancelled(&is_cancelled)?;
        let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|_| {
            error(
                "manifest_encode_failed",
                "The staging manifest could not be encoded.",
            )
        })?;
        write_new_synced(&transaction_dir.join(MANIFEST_FILE), &manifest_bytes)?;
        sync_directory(&transaction_dir)?;
        sync_directory(&project_bucket)?;
        Ok::<(), StagingError>(())
    })();

    if let Err(staging_error) = write_result {
        let _ = fs::remove_dir_all(&transaction_dir);
        return Err(staging_error);
    }

    if let Err(staging_error) = ensure_not_cancelled(&is_cancelled) {
        let _ = fs::remove_dir_all(&transaction_dir);
        return Err(staging_error);
    }

    let after_session = match open_project_session(&project_root) {
        Ok(session) => session,
        Err(staging_error) => {
            let _ = fs::remove_dir_all(&transaction_dir);
            return Err(staging_error);
        }
    };
    let after_bytes = read_regular_file(&target, "source_file_invalid")?;
    if sha256(&after_bytes) != preview.before_sha256 {
        let _ = fs::remove_dir_all(&transaction_dir);
        return Err(error(
            "source_revision_changed",
            "The source LMU changed while the preview was being staged.",
        ));
    }
    if let Err(staging_error) = ensure_project_revision(&after_session, &preview.project_revision) {
        let _ = fs::remove_dir_all(&transaction_dir);
        return Err(staging_error);
    }

    fs::remove_file(transaction_dir.join(PENDING_FILE)).map_err(|_| {
        error(
            "staging_cleanup_failed",
            "The completed staging recovery marker could not be removed.",
        )
    })?;
    sync_directory(&transaction_dir)?;

    Ok(receipt(&manifest))
}

/// Reads and verifies a staged bundle against the receipt returned by `stage_preview`
/// and confirms that the source project still has the exact before bytes. The caller
/// must retain that receipt separately rather than reconstructing it from the bundle.
/// No project file or staging artifact is modified.
pub fn verify_staged_preview(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    expected_receipt: &StagingReceipt,
) -> Result<StagingReceipt, StagingError> {
    validate_receipt(expected_receipt)?;
    let project_root = canonical_directory(project_root.as_ref(), "project_unavailable")?;
    let staging_root = canonical_directory(staging_root.as_ref(), "staging_root_invalid")?;
    if paths_overlap(&project_root, &staging_root) {
        return Err(error(
            "staging_root_inside_project",
            "The staging directory must be separate from the authorized project.",
        ));
    }
    let session = open_project_session(&project_root)?;
    if session.project_id() != expected_receipt.project_id {
        return Err(error(
            "project_identity_mismatch",
            "The staging transaction belongs to a different canonical project directory.",
        ));
    }

    let project_bucket =
        staging_root.join(expected_receipt.project_id.trim_start_matches("sha256:"));
    validate_child_directory(&staging_root, &project_bucket)?;
    let transaction_dir = project_bucket.join(&expected_receipt.transaction_id);
    ensure_plain_directory(&transaction_dir)?;
    let manifest_path = transaction_dir.join(MANIFEST_FILE);
    let manifest_bytes = read_regular_file(&manifest_path, "staging_manifest_invalid")?;
    let manifest: StagingManifest = serde_json::from_slice(&manifest_bytes).map_err(|_| {
        error(
            "staging_manifest_invalid",
            "The staging manifest is malformed or unsupported.",
        )
    })?;

    validate_manifest_identity(
        &manifest,
        &expected_receipt.project_id,
        &expected_receipt.transaction_id,
        "staged",
    )?;
    if receipt(&manifest) != *expected_receipt {
        return Err(error(
            "staging_manifest_mismatch",
            "The staged manifest no longer matches the receipt returned when it was created.",
        ));
    }

    let before_bytes =
        read_regular_file(&transaction_dir.join(BEFORE_FILE), "staging_file_invalid")?;
    let after_bytes = read_regular_file(&transaction_dir.join(AFTER_FILE), "staging_file_invalid")?;
    if sha256(&before_bytes) != manifest.before_sha256
        || sha256(&after_bytes) != manifest.after_sha256
    {
        return Err(error(
            "staging_hash_mismatch",
            "A staged before/after file does not match its manifest hash.",
        ));
    }
    validate_planned_operation_bytes(
        &manifest.source_file,
        &manifest.operation,
        &before_bytes,
        &after_bytes,
    )?;

    let target = authorized_transaction_source_path(&project_root, &manifest.source_file)?;
    let current_bytes = read_regular_file(&target, "source_file_invalid")?;
    if sha256(&current_bytes) != manifest.before_sha256 {
        return Err(error(
            "source_revision_changed",
            "The project source changed after staging; the staged plan is stale.",
        ));
    }
    ensure_project_revision(&session, &manifest.project_revision)?;
    let confirmed_session = open_project_session(&project_root)?;
    ensure_project_revision(&confirmed_session, &manifest.project_revision)?;
    Ok(receipt(&manifest))
}

/// Resolves an editor/runtime encoding profile through the exact applied
/// transaction chain that produced the current project revision. This verifier
/// is strictly read-only: it inspects staging bundles and reconstructs previous
/// revisions from their before-bytes without replaying or modifying anything.
pub fn verify_encoding_evidence_lineage(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    expected_project_id: &str,
    base_revision: &str,
    evidence_sha256: &str,
    encoding: &str,
) -> Result<EncodingEvidenceLineage, StagingError> {
    validate_digest(expected_project_id, "project_identity_invalid")?;
    validate_digest(base_revision, "encoding_lineage_invalid")?;
    validate_digest(evidence_sha256, "encoding_lineage_invalid")?;
    if encoding.trim().is_empty() || encoding.len() > 64 {
        return Err(error(
            "encoding_lineage_invalid",
            "The encoding evidence does not name a supported encoding label.",
        ));
    }

    let project_root = canonical_directory(project_root.as_ref(), "project_unavailable")?;
    let staging_root = canonical_directory(staging_root.as_ref(), "staging_root_invalid")?;
    if paths_overlap(&project_root, &staging_root) {
        return Err(error(
            "staging_root_inside_project",
            "The staging directory must be separate from the authorized project.",
        ));
    }
    let project = open_project_session(&project_root)?;
    if project.project_id() != expected_project_id {
        return Err(error(
            "project_identity_mismatch",
            "The encoding lineage belongs to a different canonical project.",
        ));
    }
    let current_revision = project.project_revision().to_owned();
    if current_revision == base_revision {
        return Ok(EncodingEvidenceLineage {
            project_id: expected_project_id.to_owned(),
            base_revision: base_revision.to_owned(),
            current_revision,
            encoding: encoding.to_owned(),
            evidence_sha256: evidence_sha256.to_owned(),
            transaction_ids: Vec::new(),
        });
    }

    let bucket = project_bucket(&project_root, &staging_root)?;
    let bucket_entries = fs::read_dir(&bucket).map_err(|_| {
        error(
            "encoding_lineage_gap",
            "The project transaction bucket is unavailable; encoding continuity cannot be proven.",
        )
    })?;
    let mut applied = Vec::new();
    let mut entry_count = 0usize;
    for entry in bucket_entries {
        entry_count += 1;
        if entry_count > MAX_STAGING_BUCKET_ENTRIES {
            return Err(error(
                "encoding_lineage_limit_exceeded",
                "The transaction bucket exceeds the bounded lineage scan limit.",
            ));
        }
        let entry = entry.map_err(|_| {
            error(
                "encoding_lineage_invalid",
                "A transaction bucket entry could not be inspected.",
            )
        })?;
        let file_type = entry.file_type().map_err(|_| {
            error(
                "encoding_lineage_invalid",
                "A transaction bucket entry could not be inspected.",
            )
        })?;
        if file_type.is_symlink() {
            return Err(error(
                "staging_path_invalid",
                "The transaction bucket must not contain symlink entries.",
            ));
        }
        if !file_type.is_dir() {
            continue;
        }
        let transaction_id = entry.file_name().to_string_lossy().into_owned();
        if !valid_transaction_id(&transaction_id) {
            return Err(error(
                "transaction_id_invalid",
                "A transaction directory has an invalid identifier.",
            ));
        }
        ensure_plain_directory(&entry.path())?;
        let journal_path = entry.path().join(JOURNAL_FILE);
        let journal_metadata = match fs::symlink_metadata(&journal_path) {
            Ok(metadata) => metadata,
            Err(io_error) if io_error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                return Err(error(
                    "transaction_journal_invalid",
                    "A transaction journal could not be inspected.",
                ));
            }
        };
        if journal_metadata.file_type().is_symlink() || !journal_metadata.is_file() {
            return Err(error(
                "transaction_journal_invalid",
                "A transaction journal must be a regular file.",
            ));
        }
        let journal = read_journal(&entry.path())?;
        if journal.transaction_id != transaction_id {
            return Err(error(
                "transaction_journal_mismatch",
                "A transaction journal does not match its directory identifier.",
            ));
        }
        match journal.state.as_str() {
            "applied" => applied.push((transaction_id, entry.path(), journal)),
            "applying" | "undoing" => {
                return Err(error(
                    "encoding_lineage_indeterminate",
                    "An interrupted apply or undo prevents proof of encoding continuity.",
                ));
            }
            "approved" | "undone" => {}
            _ => {
                return Err(error(
                    "transaction_journal_mismatch",
                    "A transaction journal has an unsupported state.",
                ));
            }
        }
    }

    let mut cursor = current_revision.clone();
    let mut overrides = BTreeMap::<String, Vec<u8>>::new();
    let mut transaction_ids_newest_first = Vec::new();
    let mut visited = std::collections::BTreeSet::new();
    while cursor != base_revision {
        if transaction_ids_newest_first.len() >= MAX_ENCODING_LINEAGE_TRANSACTIONS
            || !visited.insert(cursor.clone())
        {
            return Err(error(
                "encoding_lineage_limit_exceeded",
                "The encoding evidence chain exceeds its bounded length or contains a cycle.",
            ));
        }
        let matching: Vec<usize> = applied
            .iter()
            .enumerate()
            .filter_map(|(index, (_, _, journal))| {
                (journal.applied_revision.as_deref() == Some(cursor.as_str())).then_some(index)
            })
            .collect();
        if matching.len() != 1 {
            return Err(error(
                if matching.is_empty() {
                    "encoding_lineage_gap"
                } else {
                    "encoding_lineage_ambiguous"
                },
                "No unique verified applied transaction links the current revision to the encoding evidence base.",
            ));
        }
        let (transaction_id, directory, journal) = applied.swap_remove(matching[0]);
        let verified = verify_applied_encoding_transaction(
            &project_root,
            expected_project_id,
            &directory,
            &transaction_id,
            &journal,
            evidence_sha256,
            encoding,
        )?;
        let current_map_bytes = match overrides.get(&verified.receipt.source_file) {
            Some(bytes) => bytes.clone(),
            None => {
                let target = authorized_transaction_source_path(
                    &project_root,
                    &verified.receipt.source_file,
                )?;
                read_regular_file(&target, "source_file_invalid")?
            }
        };
        if sha256(&current_map_bytes) != verified.receipt.after_sha256 {
            return Err(error(
                "encoding_lineage_hash_mismatch",
                "The applied transaction after-bytes do not match the reconstructed project snapshot.",
            ));
        }
        overrides.insert(verified.receipt.source_file.clone(), verified.before_bytes);
        let previous_revision = project
            .revision_with_authorized_lcf_file_overrides(&overrides)
            .map_err(|_| {
                error(
                    "encoding_lineage_revision_mismatch",
                    "A prior project revision could not be reconstructed from staged before-bytes.",
                )
            })?;
        if previous_revision != verified.receipt.project_revision
            || journal.applied_revision.as_deref() != Some(cursor.as_str())
            || journal.planned_applied_revision.as_deref() != Some(cursor.as_str())
        {
            return Err(error(
                "encoding_lineage_revision_mismatch",
                "The staged bytes and journal do not reconstruct the linked project revisions.",
            ));
        }
        transaction_ids_newest_first.push(transaction_id);
        cursor = previous_revision;
    }
    transaction_ids_newest_first.reverse();

    Ok(EncodingEvidenceLineage {
        project_id: expected_project_id.to_owned(),
        base_revision: base_revision.to_owned(),
        current_revision,
        encoding: encoding.to_owned(),
        evidence_sha256: evidence_sha256.to_owned(),
        transaction_ids: transaction_ids_newest_first,
    })
}

pub fn validate_write_scope(
    project_root: impl AsRef<Path>,
    write_root: impl AsRef<Path>,
) -> Result<(), StagingError> {
    let project_root = canonical_directory(project_root.as_ref(), "project_unavailable")?;
    let write_root = canonical_directory(write_root.as_ref(), "write_root_invalid")?;
    if project_root != write_root {
        return Err(error(
            "write_scope_mismatch",
            "The write scope must be exactly the single authorized disposable project.",
        ));
    }
    Ok(())
}

/// Records the exact bundle approved by a separately confirmed MCP tool call.
/// The MCP host must require a fresh user prompt for this tool on every invocation.
pub fn record_human_approval(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    expected_receipt: &StagingReceipt,
    review: &ApprovalReview,
) -> Result<HumanApprovalReceipt, StagingError> {
    let project_root = canonical_directory(project_root.as_ref(), "project_unavailable")?;
    let staging_root = canonical_directory(staging_root.as_ref(), "staging_root_invalid")?;
    validate_separate_staging(&project_root, &staging_root)?;
    validate_connection_name(&review.connection_name)?;
    if review.canonical_project_root != project_root.to_string_lossy() {
        return Err(error(
            "approval_target_mismatch",
            "The approval review does not name the canonical project root authorized by this process.",
        ));
    }
    let project = ProjectSession::open(&project_root).map_err(|_| {
        error(
            "project_identity_unavailable",
            "The project name could not be verified for this approval target.",
        )
    })?;
    let project_name = project.project_name().map_err(|_| {
        error(
            "project_identity_unavailable",
            "The project name could not be verified for this approval target.",
        )
    })?;
    if project_name != Some(review.project_name.as_str()) {
        return Err(error(
            "approval_target_mismatch",
            "The approval review does not name the current project title for this revision.",
        ));
    }
    validate_review(expected_receipt, review)?;
    let bucket = project_bucket(&project_root, &staging_root)?;
    let _lock = acquire_bucket_lock(&bucket)?;
    let verified = verify_staged_preview(&project_root, &staging_root, expected_receipt)?;
    let directory = transaction_directory(&bucket, &verified.transaction_id);
    ensure_plain_directory(&directory)?;
    if fs::symlink_metadata(directory.join(QA_AUTHORIZATION_FILE)).is_ok() {
        return Err(error(
            "authorization_mode_conflict",
            "This transaction already has a QA automatic authorization; a human approval cannot relabel or coexist with it.",
        ));
    }
    let approval_path = directory.join(APPROVAL_FILE);
    if fs::symlink_metadata(&approval_path).is_ok() {
        let existing = read_approval(&directory)?;
        verify_approval(
            &verified,
            &existing,
            &existing.approval_sha256,
            &project_root,
            &review.connection_name,
        )?;
        if existing.canonical_project_root != review.canonical_project_root
            || existing.connection_name != review.connection_name
            || approval_review_for(&existing) != *review
        {
            return Err(error(
                "approval_target_mismatch",
                "The existing approval belongs to a different MCP connection or canonical project root.",
            ));
        }
        let journal_path = directory.join(JOURNAL_FILE);
        if fs::symlink_metadata(&journal_path).is_ok() {
            let journal = read_journal(&directory)?;
            validate_journal(
                &journal,
                &verified,
                &TransactionAuthorization::Human(existing.clone()),
            )?;
            if journal.state != "approved" {
                return Err(error(
                    "transaction_already_started",
                    "The transaction has already advanced beyond approval.",
                ));
            }
        } else {
            let manifest =
                read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
            let mut journal = journal_from_manifest(
                &manifest,
                &TransactionAuthorization::Human(existing.clone()),
                "approved",
            );
            journal.events.push(journal_event(
                "approved",
                Some(&verified.project_revision),
                &verified.before_sha256,
            ));
            write_journal(&directory, &journal).map_err(|_| {
                error(
                    "approval_commit_indeterminate",
                    "The approval receipt is committed, but its journal could not be reconciled; repeat only with a fresh human confirmation or use targeted recovery.",
                )
            })?;
        }
        return Ok(existing);
    }
    if fs::symlink_metadata(directory.join(JOURNAL_FILE)).is_ok() {
        return Err(error(
            "transaction_already_started",
            "The transaction already has a journal and cannot be approved again.",
        ));
    }

    let mut approval = HumanApprovalReceipt {
        approval_version: "1.1".to_owned(),
        connection_name: review.connection_name.clone(),
        canonical_project_root: review.canonical_project_root.clone(),
        project_name: review.project_name.clone(),
        transaction_id: verified.transaction_id.clone(),
        project_id: verified.project_id.clone(),
        project_revision: verified.project_revision.clone(),
        proposal_sha256: verified.proposal_sha256.clone(),
        operation: verified.operation.clone(),
        source_file: verified.source_file.clone(),
        before_sha256: verified.before_sha256.clone(),
        after_sha256: verified.after_sha256.clone(),
        approval_channel: "mcp.change_set_approve".to_owned(),
        approved_at_unix_ms: unix_time_millis(),
        approval_sha256: String::new(),
    };
    approval.approval_sha256 = approval_digest(&approval)?;
    let encoded = serde_json::to_vec_pretty(&approval).map_err(|_| {
        error(
            "approval_encode_failed",
            "The approval record could not be encoded.",
        )
    })?;
    write_atomic_new_synced(&approval_path, &directory.join(APPROVAL_TEMP_FILE), &encoded).map_err(|_| {
        error(
            "approval_commit_indeterminate",
            "The approval receipt may have been committed; inspect/reconcile this exact transaction before continuing.",
        )
    })?;
    process_test_checkpoint("approval_receipt_committed_before_journal");

    let manifest = read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
    let mut journal = journal_from_manifest(
        &manifest,
        &TransactionAuthorization::Human(approval.clone()),
        "approved",
    );
    journal.events.push(journal_event(
        "approved",
        Some(&verified.project_revision),
        &verified.before_sha256,
    ));
    write_journal(&directory, &journal).map_err(|_| {
        error(
            "approval_commit_indeterminate",
            "The approval receipt is committed, but its journal could not be reconciled; repeat only with a fresh human confirmation or use targeted recovery.",
        )
    })?;
    process_test_checkpoint("approval_complete_before_response");
    Ok(approval)
}

/// Records a distinct, non-human authorization for a staged transaction. The
/// caller must be an explicitly enabled QA-only MCP scope; this function repeats
/// the project, revision, operation, bundle, and hash checks before persisting it.
pub fn record_qa_automatic_authorization(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    expected_receipt: &StagingReceipt,
    review: &ApprovalReview,
) -> Result<QaAutomaticAuthorizationReceipt, StagingError> {
    let project_root = canonical_directory(project_root.as_ref(), "project_unavailable")?;
    let staging_root = canonical_directory(staging_root.as_ref(), "staging_root_invalid")?;
    validate_separate_staging(&project_root, &staging_root)?;
    validate_connection_name(&review.connection_name)?;
    if review.connection_name != QA_AUTOMATIC_CONNECTION {
        return Err(error(
            "qa_automatic_scope_invalid",
            "QA automatic authorization is limited to the dedicated sgd-maker-r03-qa connection.",
        ));
    }
    if review.canonical_project_root != project_root.to_string_lossy() {
        return Err(error(
            "authorization_target_mismatch",
            "The QA authorization does not name the canonical project root authorized by this process.",
        ));
    }
    let project = ProjectSession::open(&project_root).map_err(|_| {
        error(
            "project_identity_unavailable",
            "The project name could not be verified for this QA authorization target.",
        )
    })?;
    if project.project_name().map_err(|_| {
        error(
            "project_identity_unavailable",
            "The project name could not be verified for this QA authorization target.",
        )
    })? != Some(review.project_name.as_str())
    {
        return Err(error(
            "authorization_target_mismatch",
            "The QA authorization does not name the current project title for this revision.",
        ));
    }
    validate_review(expected_receipt, review)?;
    let bucket = project_bucket(&project_root, &staging_root)?;
    let _lock = acquire_bucket_lock(&bucket)?;
    let verified = verify_staged_preview(&project_root, &staging_root, expected_receipt)?;
    ensure_supported_operation(&verified.operation)?;
    let directory = transaction_directory(&bucket, &verified.transaction_id);
    ensure_plain_directory(&directory)?;
    if fs::symlink_metadata(directory.join(APPROVAL_FILE)).is_ok() {
        return Err(error(
            "authorization_mode_conflict",
            "This transaction already has a human approval receipt; QA automatic authorization cannot replace or relabel it.",
        ));
    }

    let authorization_path = directory.join(QA_AUTHORIZATION_FILE);
    if fs::symlink_metadata(&authorization_path).is_ok() {
        let existing = read_qa_authorization(&directory)?;
        verify_qa_authorization(
            &verified,
            &existing,
            &existing.authorization_sha256,
            &project_root,
            &review.connection_name,
        )?;
        if qa_review_for(&existing) != *review {
            return Err(error(
                "authorization_target_mismatch",
                "The existing QA authorization is bound to a different connection, root, project, revision, or transaction.",
            ));
        }
        if fs::symlink_metadata(directory.join(JOURNAL_FILE)).is_ok() {
            let journal = read_journal(&directory)?;
            validate_journal(
                &journal,
                &verified,
                &TransactionAuthorization::QaAutomatic(existing.clone()),
            )?;
            if journal.state != "approved" {
                return Err(error(
                    "transaction_already_started",
                    "The transaction has already advanced beyond its QA authorization state.",
                ));
            }
        } else {
            let manifest =
                read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
            let mut journal = journal_from_manifest(
                &manifest,
                &TransactionAuthorization::QaAutomatic(existing.clone()),
                "approved",
            );
            journal.events.push(journal_event(
                "approved",
                Some(&verified.project_revision),
                &verified.before_sha256,
            ));
            write_journal(&directory, &journal).map_err(|_| {
                error(
                    "qa_authorization_commit_indeterminate",
                    "The QA authorization exists, but its journal could not be reconciled; inspect this exact transaction before continuing.",
                )
            })?;
        }
        return Ok(existing);
    }
    if fs::symlink_metadata(directory.join(JOURNAL_FILE)).is_ok() {
        return Err(error(
            "transaction_already_started",
            "The transaction already has a journal and cannot receive a new QA authorization.",
        ));
    }

    let mut authorization = QaAutomaticAuthorizationReceipt {
        authorization_version: "1.0".to_owned(),
        authorization_mode: "qa_automatic".to_owned(),
        connection_name: review.connection_name.clone(),
        canonical_project_root: review.canonical_project_root.clone(),
        project_name: review.project_name.clone(),
        transaction_id: verified.transaction_id.clone(),
        project_id: verified.project_id.clone(),
        project_revision: verified.project_revision.clone(),
        proposal_sha256: verified.proposal_sha256.clone(),
        operation: verified.operation.clone(),
        source_file: verified.source_file.clone(),
        before_sha256: verified.before_sha256.clone(),
        after_sha256: verified.after_sha256.clone(),
        authorized_at_unix_ms: unix_time_millis(),
        authorization_sha256: String::new(),
    };
    authorization.authorization_sha256 = qa_authorization_digest(&authorization)?;
    let encoded = serde_json::to_vec_pretty(&authorization).map_err(|_| {
        error(
            "qa_authorization_encode_failed",
            "The QA authorization record could not be encoded.",
        )
    })?;
    write_atomic_new_synced(
        &authorization_path,
        &directory.join(QA_AUTHORIZATION_TEMP_FILE),
        &encoded,
    )
    .map_err(|_| {
        error(
            "qa_authorization_commit_indeterminate",
            "The QA authorization may have been committed; inspect/reconcile this exact transaction before continuing.",
        )
    })?;
    process_test_checkpoint("qa_authorization_committed_before_journal");

    let manifest = read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
    let mut journal = journal_from_manifest(
        &manifest,
        &TransactionAuthorization::QaAutomatic(authorization.clone()),
        "approved",
    );
    journal.events.push(journal_event(
        "approved",
        Some(&verified.project_revision),
        &verified.before_sha256,
    ));
    write_journal(&directory, &journal).map_err(|_| {
        error(
            "qa_authorization_commit_indeterminate",
            "The QA authorization is committed, but its journal could not be reconciled; use targeted QA recovery before any apply.",
        )
    })?;
    process_test_checkpoint("qa_authorization_complete_before_response");
    Ok(authorization)
}

/// Atomically applies one staged, allowlisted ChangeSet after a matching approval
/// record exists. The MCP startup scope must equal the project path exactly.
pub fn apply_staged_preview(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    write_root: impl AsRef<Path>,
    expected_receipt: &StagingReceipt,
    expected_review: &ApprovalReview,
    approval_sha256: &str,
) -> Result<ApplicationReceipt, StagingError> {
    apply_staged_preview_inner(
        project_root.as_ref(),
        staging_root.as_ref(),
        write_root.as_ref(),
        ApplyAuthorization {
            expected_receipt: Some(expected_receipt),
            expected_review: Some(expected_review),
            transaction_id: &expected_review.transaction_id,
            authorization_sha256: approval_sha256,
            mode: TransactionAuthorizationMode::HumanApproval,
            connection_name: &expected_review.connection_name,
        },
        ensure_editor_closed,
    )
}

/// Applies a staged transaction authorized by the explicit QA-automatic contract.
/// It never reads or writes a human approval receipt.
pub fn apply_qa_automatic_preview(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    write_root: impl AsRef<Path>,
    expected_receipt: &StagingReceipt,
    expected_review: &ApprovalReview,
    authorization_sha256: &str,
) -> Result<ApplicationReceipt, StagingError> {
    apply_staged_preview_inner(
        project_root.as_ref(),
        staging_root.as_ref(),
        write_root.as_ref(),
        ApplyAuthorization {
            expected_receipt: Some(expected_receipt),
            expected_review: Some(expected_review),
            transaction_id: &expected_review.transaction_id,
            authorization_sha256,
            mode: TransactionAuthorizationMode::QaAutomatic,
            connection_name: &expected_review.connection_name,
        },
        ensure_editor_closed,
    )
}

#[cfg(test)]
fn apply_staged_preview_with_editor_check(
    project_root: &Path,
    staging_root: &Path,
    write_root: &Path,
    transaction_id: &str,
    approval_sha256: &str,
    connection_name: &str,
    editor_check: impl Fn() -> Result<(), StagingError>,
) -> Result<ApplicationReceipt, StagingError> {
    apply_staged_preview_inner(
        project_root,
        staging_root,
        write_root,
        ApplyAuthorization {
            expected_receipt: None,
            expected_review: None,
            transaction_id,
            authorization_sha256: approval_sha256,
            mode: TransactionAuthorizationMode::HumanApproval,
            connection_name,
        },
        editor_check,
    )
}

fn apply_staged_preview_inner(
    project_root: &Path,
    staging_root: &Path,
    write_root: &Path,
    authorization: ApplyAuthorization<'_>,
    editor_check: impl Fn() -> Result<(), StagingError>,
) -> Result<ApplicationReceipt, StagingError> {
    validate_write_scope(project_root, write_root)?;
    validate_transaction_id_arg(authorization.transaction_id)?;
    validate_digest(
        authorization.authorization_sha256,
        authorization_hash_error_code(authorization.mode),
    )?;
    editor_check()?;

    let project_root = canonical_directory(project_root, "project_unavailable")?;
    let staging_root = canonical_directory(staging_root, "staging_root_invalid")?;
    validate_separate_staging(&project_root, &staging_root)?;
    let bucket = project_bucket(&project_root, &staging_root)?;
    let _lock = acquire_bucket_lock(&bucket)?;
    editor_check()?;

    let directory = transaction_directory(&bucket, authorization.transaction_id);
    ensure_plain_directory(&directory)?;
    let manifest = read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
    let staged = authorization
        .expected_receipt
        .cloned()
        .unwrap_or_else(|| receipt(&manifest));
    if staged.transaction_id != authorization.transaction_id {
        return Err(error(
            "staging_receipt_invalid",
            "The trusted staged receipt does not name the requested transaction.",
        ));
    }
    let verified = verify_staged_preview(&project_root, &staging_root, &staged)?;
    ensure_supported_operation(&verified.operation)?;
    if let Some(review) = authorization.expected_review {
        if review.canonical_project_root != project_root.to_string_lossy()
            || review.connection_name != authorization.connection_name
        {
            return Err(error(
                "approval_target_mismatch",
                "The apply confirmation does not match this MCP connection and canonical project root.",
            ));
        }
        validate_review(&verified, review)?;
    }
    let stored_authorization = read_transaction_authorization(&directory, authorization.mode)?;
    verify_transaction_authorization(
        &verified,
        &stored_authorization,
        authorization.authorization_sha256,
        &project_root,
        authorization.connection_name,
    )?;
    if authorization
        .expected_review
        .is_some_and(|review| stored_authorization.review() != *review)
    {
        return Err(error(
            authorization_review_error_code(authorization.mode),
            "The stored transaction authorization does not match every field in the target context.",
        ));
    }
    let before_bytes = read_regular_file(&directory.join(BEFORE_FILE), "staging_file_invalid")?;
    let after_bytes = read_regular_file(&directory.join(AFTER_FILE), "staging_file_invalid")?;
    if sha256(&before_bytes) != verified.before_sha256
        || sha256(&after_bytes) != verified.after_sha256
    {
        return Err(error(
            "staging_hash_mismatch",
            "The staged before/after bytes no longer match the approved bundle.",
        ));
    }

    let journal_path = directory.join(JOURNAL_FILE);
    let mut journal = if fs::symlink_metadata(&journal_path).is_ok() {
        let journal = read_journal(&directory)?;
        validate_journal(&journal, &verified, &stored_authorization)?;
        if journal.state != "approved" {
            return Err(error(
                "transaction_state_conflict",
                "Only an approved transaction that has not been applied can be applied.",
            ));
        }
        journal
    } else {
        journal_from_manifest(&manifest, &stored_authorization, "approved")
    };

    let target = authorized_transaction_source_path(&project_root, &verified.source_file)?;
    let current = read_regular_file(&target, "source_file_invalid")?;
    if sha256(&current) != verified.before_sha256 {
        return Err(error(
            "source_revision_changed",
            "The LMU changed after approval; the staged operation is stale.",
        ));
    }
    let current_session = open_project_session(&project_root)?;
    ensure_project_revision(&current_session, &verified.project_revision)?;
    let planned_applied_revision = current_session
        .revision_after_authorized_lcf_file_replacement(&verified.source_file, &after_bytes)
        .map_err(|_| {
            error(
                "planned_revision_failed",
                "The post-application project revision could not be computed safely.",
            )
        })?;
    editor_check()?;

    journal.state = "applying".to_owned();
    journal.planned_applied_revision = Some(planned_applied_revision.clone());
    journal.applied_revision = None;
    journal.updated_at_unix_ms = unix_time_millis();
    journal.events.push(journal_event(
        "applying",
        Some(&verified.project_revision),
        &verified.before_sha256,
    ));
    write_journal(&directory, &journal).map_err(|_| {
        error(
            "transaction_state_indeterminate",
            "The apply journal may have changed, but the project LMU has not been replaced; targeted recovery is required.",
        )
    })?;
    atomic_replace_project_file(
        &project_root,
        &target,
        &after_bytes,
        authorization.transaction_id,
    )
    .map_err(|_| {
        error(
            "application_indeterminate",
            "The apply may have replaced the project LMU; targeted recovery is required and apply must not be replayed.",
        )
    })?;
    process_test_checkpoint("apply_after_rename_before_readback");

    let readback = read_regular_file(&target, "application_indeterminate").map_err(|_| {
        error(
            "application_indeterminate",
            "The apply may have replaced the project LMU, but it could not be read back; targeted recovery is required.",
        )
    })?;
    if sha256(&readback) != verified.after_sha256 {
        return Err(error(
            "application_indeterminate",
            "The apply may have replaced the project LMU, but readback did not match; targeted recovery is required and apply must not be replayed.",
        ));
    }
    let applied_session = open_project_session(&project_root).map_err(|_| {
        error(
            "application_indeterminate",
            "The apply may have replaced the project LMU, but its project readback failed; targeted recovery is required and apply must not be replayed.",
        )
    })?;
    if applied_session.project_id() != verified.project_id
        || applied_session.project_revision() != planned_applied_revision
    {
        return Err(error(
            "application_indeterminate",
            "The apply may have replaced the project LMU, but the observed project identity or revision differed; targeted recovery is required and apply must not be replayed.",
        ));
    }

    journal.state = "applied".to_owned();
    journal.applied_revision = Some(planned_applied_revision.clone());
    journal.updated_at_unix_ms = unix_time_millis();
    journal.events.push(journal_event(
        "applied",
        Some(&planned_applied_revision),
        &verified.after_sha256,
    ));
    write_journal(&directory, &journal).map_err(|_| {
        error(
            "application_indeterminate",
            "The apply replaced and verified the project LMU, but the final journal state could not be committed; targeted recovery is required.",
        )
    })?;
    Ok(application_receipt(
        &verified,
        &stored_authorization,
        &planned_applied_revision,
    ))
}

/// Restores the exact staged backup only when the complete project revision still
/// equals the revision produced by this transaction.
pub fn undo_applied_preview(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    write_root: impl AsRef<Path>,
    expected_review: &ApprovalReview,
    approval_sha256: &str,
    current_project_revision: &str,
    connection_name: &str,
) -> Result<UndoReceipt, StagingError> {
    undo_applied_preview_inner(
        project_root.as_ref(),
        staging_root.as_ref(),
        write_root.as_ref(),
        UndoAuthorization {
            transaction_id: expected_review.transaction_id.as_str(),
            authorization_sha256: approval_sha256,
            mode: TransactionAuthorizationMode::HumanApproval,
            connection_name,
            expected_review: Some(expected_review),
            expected_current_revision: Some(current_project_revision),
        },
        ensure_editor_closed,
    )
}

/// Undoes only the matching QA-automatically authorized transaction.
pub fn undo_qa_automatic_preview(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    write_root: impl AsRef<Path>,
    expected_review: &ApprovalReview,
    authorization_sha256: &str,
    current_project_revision: &str,
    connection_name: &str,
) -> Result<UndoReceipt, StagingError> {
    undo_applied_preview_inner(
        project_root.as_ref(),
        staging_root.as_ref(),
        write_root.as_ref(),
        UndoAuthorization {
            transaction_id: expected_review.transaction_id.as_str(),
            authorization_sha256,
            mode: TransactionAuthorizationMode::QaAutomatic,
            connection_name,
            expected_review: Some(expected_review),
            expected_current_revision: Some(current_project_revision),
        },
        ensure_editor_closed,
    )
}

#[cfg(test)]
fn undo_applied_preview_with_editor_check(
    project_root: &Path,
    staging_root: &Path,
    write_root: &Path,
    transaction_id: &str,
    approval_sha256: &str,
    connection_name: &str,
    editor_check: impl Fn() -> Result<(), StagingError>,
) -> Result<UndoReceipt, StagingError> {
    undo_applied_preview_inner(
        project_root,
        staging_root,
        write_root,
        UndoAuthorization {
            transaction_id,
            authorization_sha256: approval_sha256,
            mode: TransactionAuthorizationMode::HumanApproval,
            connection_name,
            expected_review: None,
            expected_current_revision: None,
        },
        editor_check,
    )
}

fn undo_applied_preview_inner(
    project_root: &Path,
    staging_root: &Path,
    write_root: &Path,
    authorization: UndoAuthorization<'_>,
    editor_check: impl Fn() -> Result<(), StagingError>,
) -> Result<UndoReceipt, StagingError> {
    validate_write_scope(project_root, write_root)?;
    validate_transaction_id_arg(authorization.transaction_id)?;
    validate_digest(
        authorization.authorization_sha256,
        authorization_hash_error_code(authorization.mode),
    )?;
    validate_connection_name(authorization.connection_name)?;
    editor_check()?;

    let project_root = canonical_directory(project_root, "project_unavailable")?;
    let staging_root = canonical_directory(staging_root, "staging_root_invalid")?;
    validate_separate_staging(&project_root, &staging_root)?;
    let bucket = project_bucket(&project_root, &staging_root)?;
    let _lock = acquire_bucket_lock(&bucket)?;
    editor_check()?;

    let directory = transaction_directory(&bucket, authorization.transaction_id);
    ensure_plain_directory(&directory)?;
    let manifest = read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
    let staged = receipt(&manifest);
    if let Some(review) = authorization.expected_review {
        if review.canonical_project_root != project_root.to_string_lossy()
            || review.connection_name != authorization.connection_name
        {
            return Err(error(
                "approval_target_mismatch",
                "The undo confirmation does not match this MCP connection and canonical project root.",
            ));
        }
        validate_review(&staged, review)?;
    }
    let stored_authorization = read_transaction_authorization(&directory, authorization.mode)?;
    if authorization
        .expected_review
        .is_some_and(|review| stored_authorization.review() != *review)
    {
        return Err(error(
            authorization_review_error_code(authorization.mode),
            "The stored transaction authorization does not match every field in the undo target context.",
        ));
    }
    verify_transaction_authorization(
        &staged,
        &stored_authorization,
        authorization.authorization_sha256,
        &project_root,
        authorization.connection_name,
    )?;
    let mut journal = read_journal(&directory)?;
    validate_journal(&journal, &staged, &stored_authorization)?;
    if journal.state != "applied" {
        return Err(error(
            "transaction_state_conflict",
            "Only an applied transaction can be undone.",
        ));
    }

    let target = authorized_transaction_source_path(&project_root, &staged.source_file)?;
    let session = open_project_session(&project_root)?;
    if authorization
        .expected_current_revision
        .is_some_and(|revision| revision != session.project_revision())
    {
        return Err(error(
            "confirmation_revision_mismatch",
            "The project revision no longer matches the revision shown in the undo confirmation.",
        ));
    }
    if journal.applied_revision.as_deref() != Some(session.project_revision()) {
        return Err(error(
            "project_revision_changed",
            "The project changed after application; undo was refused to preserve external edits.",
        ));
    }
    let current = read_regular_file(&target, "source_file_invalid")?;
    if sha256(&current) != staged.after_sha256 {
        return Err(error(
            "source_revision_changed",
            "The target LMU changed after application; undo was refused.",
        ));
    }
    let before_bytes = read_regular_file(&directory.join(BEFORE_FILE), "staging_file_invalid")?;
    if sha256(&before_bytes) != staged.before_sha256 {
        return Err(error(
            "staging_hash_mismatch",
            "The saved backup no longer matches the original-file hash.",
        ));
    }
    editor_check()?;

    journal.state = "undoing".to_owned();
    journal.updated_at_unix_ms = unix_time_millis();
    journal.events.push(journal_event(
        "undoing",
        Some(session.project_revision()),
        &staged.after_sha256,
    ));
    write_journal(&directory, &journal).map_err(|_| {
        error(
            "transaction_state_indeterminate",
            "The undo journal may have changed, but the backup has not been restored; targeted recovery is required.",
        )
    })?;
    process_test_checkpoint("undo_journal_committed_before_replace");
    atomic_replace_project_file(
        &project_root,
        &target,
        &before_bytes,
        authorization.transaction_id,
    )
    .map_err(|_| {
        error(
            "undo_indeterminate",
            "The undo may have restored the project LMU; targeted recovery is required and undo must not be replayed.",
        )
    })?;
    process_test_checkpoint("undo_after_rename_before_readback");

    let readback = read_regular_file(&target, "undo_indeterminate").map_err(|_| {
        error(
            "undo_indeterminate",
            "The undo may have restored the project LMU, but it could not be read back; targeted recovery is required.",
        )
    })?;
    if sha256(&readback) != staged.before_sha256 {
        return Err(error(
            "undo_indeterminate",
            "The undo may have restored the project LMU, but readback did not match; targeted recovery is required and undo must not be replayed.",
        ));
    }
    let restored_session = open_project_session(&project_root).map_err(|_| {
        error(
            "undo_indeterminate",
            "The undo may have restored the project LMU, but project readback failed; targeted recovery is required and undo must not be replayed.",
        )
    })?;
    if restored_session.project_id() != staged.project_id
        || restored_session.project_revision() != staged.project_revision
    {
        return Err(error(
            "undo_indeterminate",
            "The undo may have restored the project LMU, but the observed project revision differed; targeted recovery is required and undo must not be replayed.",
        ));
    }

    journal.state = "undone".to_owned();
    journal.updated_at_unix_ms = unix_time_millis();
    journal.events.push(journal_event(
        "undone",
        Some(restored_session.project_revision()),
        &staged.before_sha256,
    ));
    write_journal(&directory, &journal).map_err(|_| {
        error(
            "undo_indeterminate",
            "The undo restored and verified the original LMU, but the final journal state could not be committed; targeted recovery is required.",
        )
    })?;
    Ok(UndoReceipt {
        transaction_id: staged.transaction_id,
        project_id: staged.project_id,
        project_revision: restored_session.project_revision().to_owned(),
        restored_sha256: staged.before_sha256,
        authorization_mode: authorization_mode_label(authorization.mode).to_owned(),
        authorization_sha256: authorization.authorization_sha256.to_owned(),
        state: "undone".to_owned(),
    })
}

/// Removes only incomplete bundles in the selected project's staging bucket and
/// leaves complete `staged` bundles available for review after checking their stored
/// manifest, file hashes, and source revision. This cleanup is not an approval check;
/// `verify_staged_preview` additionally requires the receipt retained by its caller.
/// It never writes the project directory. Unknown files, symlinks, malformed markers,
/// and unverifiable completed bundles cause a fail-closed error and remain untouched.
///
pub(crate) fn validate_separate_staging(
    project_root: &Path,
    staging_root: &Path,
) -> Result<(), StagingError> {
    if paths_overlap(project_root, staging_root) {
        return Err(error(
            "staging_root_inside_project",
            "The staging directory must be separate from the authorized project.",
        ));
    }
    Ok(())
}

pub(crate) fn project_bucket(
    project_root: &Path,
    staging_root: &Path,
) -> Result<PathBuf, StagingError> {
    let project_id = sha256(project_root.to_string_lossy().as_bytes());
    let bucket = staging_root.join(project_id.trim_start_matches("sha256:"));
    validate_child_directory(staging_root, &bucket)?;
    Ok(bucket)
}

fn transaction_directory(bucket: &Path, transaction_id: &str) -> PathBuf {
    bucket.join(transaction_id)
}

fn validate_transaction_id_arg(transaction_id: &str) -> Result<(), StagingError> {
    if !valid_transaction_id(transaction_id) {
        return Err(error(
            "transaction_id_invalid",
            "The transaction identifier has an invalid format.",
        ));
    }
    Ok(())
}

pub(crate) fn validate_review(
    receipt: &StagingReceipt,
    review: &ApprovalReview,
) -> Result<(), StagingError> {
    validate_receipt(receipt)?;
    validate_connection_name(&review.connection_name)?;
    if review.transaction_id != receipt.transaction_id
        || review.project_id != receipt.project_id
        || review.project_revision != receipt.project_revision
        || review.proposal_sha256 != receipt.proposal_sha256
        || review.operation != receipt.operation
        || review.source_file != receipt.source_file
        || review.before_sha256 != receipt.before_sha256
        || review.after_sha256 != receipt.after_sha256
        || review.connection_name.is_empty()
        || review.canonical_project_root.is_empty()
        || review.project_name.trim().is_empty()
    {
        return Err(error(
            "approval_review_mismatch",
            "The approval request does not bind every field of the staged transaction.",
        ));
    }
    ensure_supported_operation(&receipt.operation)
}

#[cfg(test)]
mod tests {
    use super::recompute::*;
    use super::*;
    use sgd_maker_project_core::change_set::DiffSummary;
    use std::fs::OpenOptions;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    fn animation_lcf_varint(mut value: u32) -> Vec<u8> {
        let mut bytes = vec![(value & 0x7f) as u8];
        value >>= 7;
        while value > 0 {
            bytes.insert(0, ((value & 0x7f) as u8) | 0x80);
            value >>= 7;
        }
        bytes
    }

    fn animation_lcf_chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = animation_lcf_varint(id);
        bytes.extend(animation_lcf_varint(payload.len() as u32));
        bytes.extend_from_slice(payload);
        bytes
    }

    fn animation_lcf_object(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = chunks.concat();
        bytes.push(0);
        bytes
    }

    fn animation_lcf_fixture() -> Vec<u8> {
        let cell = animation_lcf_object(&[
            animation_lcf_chunk(0x01, &[1]),
            animation_lcf_chunk(0x02, &[1]),
            animation_lcf_chunk(0x03, &animation_lcf_varint(10)),
            animation_lcf_chunk(0x04, &[0]),
            animation_lcf_chunk(0x05, &animation_lcf_varint(100)),
        ]);
        let mut cells = animation_lcf_varint(1);
        cells.extend(animation_lcf_varint(1));
        cells.extend(cell);
        let frame = animation_lcf_object(&[animation_lcf_chunk(0x01, &cells)]);
        let frame2 = animation_lcf_object(&[animation_lcf_chunk(0x7d, b"second-frame-extension")]);
        let mut frames = animation_lcf_varint(2);
        frames.extend(animation_lcf_varint(1));
        frames.extend(frame);
        frames.extend(animation_lcf_varint(2));
        frames.extend(frame2);
        let sound = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"QA SE"),
            animation_lcf_chunk(0x03, &animation_lcf_varint(80)),
            animation_lcf_chunk(0x04, &animation_lcf_varint(100)),
            animation_lcf_chunk(0x05, &animation_lcf_varint(50)),
        ]);
        let timing = animation_lcf_object(&[
            animation_lcf_chunk(0x01, &animation_lcf_varint(1)),
            animation_lcf_chunk(0x02, &sound),
            animation_lcf_chunk(0x03, &animation_lcf_varint(2)),
            animation_lcf_chunk(0x07, &animation_lcf_varint(4)),
        ]);
        let mut timings = animation_lcf_varint(1);
        timings.extend(animation_lcf_varint(1));
        timings.extend(timing);
        let animation = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"Animation"),
            animation_lcf_chunk(0x06, &timings),
            animation_lcf_chunk(0x0c, &frames),
        ]);
        let mut animations = animation_lcf_varint(1);
        animations.extend(animation_lcf_varint(1));
        animations.extend(animation);
        let database = animation_lcf_object(&[animation_lcf_chunk(0x13, &animations)]);
        let header = b"LcfDataBase";
        let mut bytes = animation_lcf_varint(header.len() as u32);
        bytes.extend_from_slice(header);
        bytes.extend(database);
        bytes
    }

    fn enemy_lcf_fixture(enemy_id: u32, hue: u32) -> Vec<u8> {
        let enemy = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"QA enemy"),
            animation_lcf_chunk(0x02, b"Monster1"),
            animation_lcf_chunk(0x03, &animation_lcf_varint(hue)),
            animation_lcf_chunk(0x7e, b"enemy-extension"),
        ]);
        let mut enemies = animation_lcf_varint(1);
        enemies.extend(animation_lcf_varint(enemy_id));
        enemies.extend(enemy);
        let database = animation_lcf_object(&[animation_lcf_chunk(0x0e, &enemies)]);
        let header = b"LcfDataBase";
        let mut bytes = animation_lcf_varint(header.len() as u32);
        bytes.extend_from_slice(header);
        bytes.extend(database);
        bytes
    }

    fn battler_animation_lcf_fixture(battler_animation_id: u32, speed: u32) -> Vec<u8> {
        let battler_animation = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"QA battler animation"),
            animation_lcf_chunk(0x02, &animation_lcf_varint(speed)),
            animation_lcf_chunk(0x0a, &[0]),
            animation_lcf_chunk(0x0b, &[0]),
            animation_lcf_chunk(0x7e, b"battler-animation-extension"),
        ]);
        let mut battler_animations = animation_lcf_varint(1);
        battler_animations.extend(animation_lcf_varint(battler_animation_id));
        battler_animations.extend(battler_animation);
        let database = animation_lcf_object(&[
            animation_lcf_chunk(0x20, &battler_animations),
            animation_lcf_chunk(0x7f, b"database-extension"),
        ]);
        let header = b"LcfDataBase";
        let mut bytes = animation_lcf_varint(header.len() as u32);
        bytes.extend_from_slice(header);
        bytes.extend(database);
        bytes
    }

    fn actor_battler_graphic_lcf_fixture() -> Vec<u8> {
        let actor = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"QA actor"),
            animation_lcf_chunk(0x03, b"People2"),
            animation_lcf_chunk(0x04, &animation_lcf_varint(3)),
            animation_lcf_chunk(0x7e, b"actor-extension"),
        ]);
        let mut actors = animation_lcf_varint(1);
        actors.extend(animation_lcf_varint(1));
        actors.extend(actor);
        let database = animation_lcf_object(&[
            animation_lcf_chunk(0x0b, &actors),
            animation_lcf_chunk(0x7f, b"database-extension"),
        ]);
        let header = b"LcfDataBase";
        let mut bytes = animation_lcf_varint(header.len() as u32);
        bytes.extend_from_slice(header);
        bytes.extend(database);
        bytes
    }

    fn battler_pose_graphic_lcf_fixture() -> Vec<u8> {
        let pose = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"Idle"),
            animation_lcf_chunk(0x02, b"People2"),
            animation_lcf_chunk(0x03, &animation_lcf_varint(3)),
            animation_lcf_chunk(0x04, &animation_lcf_varint(1)),
            animation_lcf_chunk(0x05, &animation_lcf_varint(6)),
            animation_lcf_chunk(0x7d, b"pose-extension-preserve-me"),
        ]);
        let mut poses = animation_lcf_varint(1);
        poses.extend(animation_lcf_varint(1));
        poses.extend(pose);
        let animation = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"QA battler animation"),
            animation_lcf_chunk(0x02, &animation_lcf_varint(20)),
            animation_lcf_chunk(0x0a, &poses),
            animation_lcf_chunk(0x0b, &[0]),
            animation_lcf_chunk(0x7e, b"battler-animation-extension-preserve-me"),
        ]);
        let mut animations = animation_lcf_varint(1);
        animations.extend(animation_lcf_varint(1));
        animations.extend(animation);
        let database = animation_lcf_object(&[
            animation_lcf_chunk(0x20, &animations),
            animation_lcf_chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let header = b"LcfDataBase";
        let mut bytes = animation_lcf_varint(header.len() as u32);
        bytes.extend_from_slice(header);
        bytes.extend(database);
        bytes
    }

    fn actor_battler_animation_lcf_fixture() -> Vec<u8> {
        let actor = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"QA actor"),
            animation_lcf_chunk(0x3e, &animation_lcf_varint(2)),
            animation_lcf_chunk(0x7e, b"actor-extension-preserve-me"),
        ]);
        let mut actors = animation_lcf_varint(1);
        actors.extend(animation_lcf_varint(1));
        actors.extend(actor);
        let database = animation_lcf_object(&[
            animation_lcf_chunk(0x0b, &actors),
            animation_lcf_chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let header = b"LcfDataBase";
        let mut bytes = animation_lcf_varint(header.len() as u32);
        bytes.extend_from_slice(header);
        bytes.extend(database);
        bytes
    }

    fn item_weapon_animation_lcf_fixture() -> Vec<u8> {
        let item = animation_lcf_object(&[
            animation_lcf_chunk(0x01, b"QA weapon"),
            animation_lcf_chunk(0x03, &animation_lcf_varint(1)),
            animation_lcf_chunk(0x45, &animation_lcf_varint(13)),
            animation_lcf_chunk(0x7e, b"weapon-item-extension-preserve-me"),
        ]);
        let mut items = animation_lcf_varint(1);
        items.extend(animation_lcf_varint(2));
        items.extend(item);
        let database = animation_lcf_object(&[
            animation_lcf_chunk(0x0d, &items),
            animation_lcf_chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let header = b"LcfDataBase";
        let mut bytes = animation_lcf_varint(header.len() as u32);
        bytes.extend_from_slice(header);
        bytes.extend(database);
        bytes
    }

    #[test]
    fn animation_cell_scalar_operation_requires_exact_typed_fields_and_readback() {
        let valid = serde_json::json!({
            "operation": "database.animation.cell.scalar.replace",
            "animation_id": 1,
            "frame_id": 2,
            "cell_id": 3,
            "field": "transparency",
            "expected_value": 0,
            "replacement_value": 30,
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&valid).is_ok());

        let mut unknown_field = valid.clone();
        unknown_field["field"] = serde_json::json!("raw_lcf_bytes");
        assert_eq!(
            ensure_supported_operation(&unknown_field).unwrap_err().code,
            "operation_invalid"
        );
        let mut missing_readback = valid;
        missing_readback["readback_verified"] = serde_json::json!(false);
        assert_eq!(
            ensure_supported_operation(&missing_readback)
                .unwrap_err()
                .code,
            "operation_invalid"
        );
    }

    #[test]
    fn animation_cell_transaction_recomputes_exact_planned_ldb_from_typed_operation() {
        let before = animation_lcf_fixture();
        let after = sgd_maker_project_core::lcf_lossless::replace_animation_cell_scalar(
            &before,
            1,
            1,
            1,
            sgd_maker_project_core::lcf_lossless::AnimationCellScalar::X,
            10,
            300,
        )
        .unwrap();
        let operation = serde_json::json!({
            "operation": "database.animation.cell.scalar.replace",
            "animation_id": 1,
            "frame_id": 1,
            "cell_id": 1,
            "field": "x",
            "expected_value": 10,
            "replacement_value": 300,
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );

        let mut tampered = after.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &tampered)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );
    }

    #[test]
    fn animation_timing_transaction_recomputes_nested_sound_from_typed_operation() {
        let before = animation_lcf_fixture();
        let after = sgd_maker_project_core::lcf_lossless::replace_animation_timing_scalar(
            &before,
            1,
            1,
            sgd_maker_project_core::lcf_lossless::AnimationTimingScalar::SoundVolume,
            80,
            200,
        )
        .unwrap();
        let operation = serde_json::json!({
            "operation": "database.animation.timing.scalar.replace",
            "animation_id": 1,
            "timing_id": 1,
            "field": "sound_volume",
            "expected_value": 80,
            "replacement_value": 200,
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );
    }

    #[test]
    fn animation_frame_sequence_transaction_recomputes_exact_planned_ldb() {
        let before = animation_lcf_fixture();
        let after = sgd_maker_project_core::lcf_lossless::replace_animation_frame_sequence(
            &before,
            1,
            &[1, 2],
            &[2, 1],
        )
        .unwrap();
        let operation = serde_json::json!({
            "operation": "database.animation.frame.sequence.replace",
            "animation_id": 1,
            "expected_frame_ids": [1, 2],
            "replacement_frame_ids": [2, 1],
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );

        let mut tampered = operation.clone();
        tampered["replacement_frame_ids"] = serde_json::json!([1, 1]);
        assert_eq!(
            ensure_supported_operation(&tampered).unwrap_err().code,
            "operation_invalid"
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );
        let mut modified_after = after.clone();
        *modified_after.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &modified_after)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );
    }

    #[test]
    fn enemy_battler_hue_transaction_recomputes_exact_planned_ldb() {
        let before = enemy_lcf_fixture(1, 17);
        let after =
            sgd_maker_project_core::lcf_lossless::replace_enemy_battler_hue(&before, 1, 17, 240)
                .unwrap();
        let operation = serde_json::json!({
            "operation": "database.enemy.battler_hue.replace",
            "enemy_id": 1,
            "expected_hue": 17,
            "replacement_hue": 240,
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );
        let mut tampered = after.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &tampered)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );
        let mut oversized = operation.clone();
        oversized["replacement_hue"] = serde_json::json!(361);
        assert_eq!(
            ensure_supported_operation(&oversized).unwrap_err().code,
            "operation_invalid"
        );
    }

    #[test]
    fn battler_animation_speed_transaction_recomputes_exact_planned_ldb() {
        let before = battler_animation_lcf_fixture(1, 20);
        let after = sgd_maker_project_core::lcf_lossless::replace_battler_animation_speed(
            &before, 1, 20, 8,
        )
        .unwrap();
        let operation = serde_json::json!({
            "operation": "database.battler_animation.speed.replace",
            "battler_animation_id": 1,
            "expected_speed": 20,
            "replacement_speed": 8,
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );
        let mut tampered = after.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &tampered)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );
        let mut invalid = operation.clone();
        invalid["replacement_speed"] = serde_json::json!(10);
        assert_eq!(
            ensure_supported_operation(&invalid).unwrap_err().code,
            "operation_invalid"
        );
    }

    #[test]
    fn actor_battler_graphic_transaction_recomputes_exact_planned_ldb() {
        let before = actor_battler_graphic_lcf_fixture();
        let after = sgd_maker_project_core::lcf_lossless::replace_actor_battler_graphic(
            &before, 1, "People2", 3, "Actor4", 6,
        )
        .unwrap();
        let operation = serde_json::json!({
            "operation": "database.actor.battler_graphic.replace",
            "actor_id": 1,
            "expected_character_graphic": {"name": "People2", "index": 3},
            "replacement_character_graphic": {"name": "Actor4", "index": 6},
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );
        let mut tampered = after.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &tampered)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );
        let mut invalid = operation;
        invalid["replacement_character_graphic"]["index"] = serde_json::json!(8);
        assert_eq!(
            ensure_supported_operation(&invalid).unwrap_err().code,
            "operation_invalid"
        );
    }

    #[test]
    fn battler_pose_graphic_transaction_recomputes_exact_planned_ldb() {
        let before = battler_pose_graphic_lcf_fixture();
        let after = sgd_maker_project_core::lcf_lossless::replace_battler_animation_pose_graphic(
            &before, 1, 1, "People2", 3, "Actor4", 6,
        )
        .unwrap();
        let operation = serde_json::json!({
            "operation": "database.battler_animation.pose.graphic.replace",
            "battler_animation_id": 1,
            "pose_id": 1,
            "expected_battler_graphic": {"name": "People2", "index": 3},
            "replacement_battler_graphic": {"name": "Actor4", "index": 6},
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );

        let mut tampered = after.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &tampered)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );

        for invalid in [
            {
                let mut value = operation.clone();
                value["pose_id"] = serde_json::json!(0);
                value
            },
            {
                let mut value = operation.clone();
                value["replacement_battler_graphic"]["index"] = serde_json::json!(8);
                value
            },
            {
                let mut value = operation.clone();
                value["extra"] = serde_json::json!(true);
                value
            },
            {
                let mut value = operation.clone();
                value["readback_verified"] = serde_json::json!(false);
                value
            },
        ] {
            assert_eq!(
                ensure_supported_operation(&invalid).unwrap_err().code,
                "operation_invalid"
            );
        }
    }

    #[test]
    fn actor_battler_animation_transaction_recomputes_exact_planned_ldb() {
        let before = actor_battler_animation_lcf_fixture();
        let after =
            sgd_maker_project_core::lcf_lossless::replace_actor_battler_animation(&before, 1, 2, 3)
                .unwrap();
        let operation = serde_json::json!({
            "operation": "database.actor.battler_animation.replace",
            "actor_id": 1,
            "expected_battler_animation_id": 2,
            "replacement_battler_animation_id": 3,
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );
        let mut tampered = after.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &tampered)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );
        for invalid in [
            {
                let mut value = operation.clone();
                value["actor_id"] = serde_json::json!(0);
                value
            },
            {
                let mut value = operation.clone();
                value["replacement_battler_animation_id"] = serde_json::json!(5001);
                value
            },
            {
                let mut value = operation.clone();
                value["extra"] = serde_json::json!(true);
                value
            },
            {
                let mut value = operation.clone();
                value["readback_verified"] = serde_json::json!(false);
                value
            },
        ] {
            assert_eq!(
                ensure_supported_operation(&invalid).unwrap_err().code,
                "operation_invalid"
            );
        }
    }

    #[test]
    fn item_weapon_animation_transaction_recomputes_exact_planned_ldb() {
        let before = item_weapon_animation_lcf_fixture();
        let after = sgd_maker_project_core::lcf_lossless::replace_item_weapon_animation_id(
            &before, 2, 13, 14,
        )
        .unwrap();
        let operation = serde_json::json!({
            "operation": "database.item.weapon_animation.replace",
            "item_id": 2,
            "expected_weapon_animation_id": 13,
            "replacement_weapon_animation_id": 14,
            "preservation_verified": true,
            "readback_verified": true
        });
        assert!(ensure_supported_operation(&operation).is_ok());
        assert!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &after).is_ok()
        );
        assert_eq!(
            validate_planned_operation_bytes("Map0001.lmu", &operation, &before, &after)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );
        let mut tampered = after.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(
            validate_planned_operation_bytes("RPG_RT.ldb", &operation, &before, &tampered)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );
        for invalid in [
            {
                let mut value = operation.clone();
                value["item_id"] = serde_json::json!(0);
                value
            },
            {
                let mut value = operation.clone();
                value["replacement_weapon_animation_id"] = serde_json::json!(33);
                value
            },
            {
                let mut value = operation.clone();
                value["extra"] = serde_json::json!(true);
                value
            },
            {
                let mut value = operation.clone();
                value["readback_verified"] = serde_json::json!(false);
                value
            },
        ] {
            assert_eq!(
                ensure_supported_operation(&invalid).unwrap_err().code,
                "operation_invalid"
            );
        }
    }

    #[test]
    fn actor_parameter_curve_operation_enforces_editor_documented_range() {
        let curves = |value| {
            serde_json::json!({
                "max_hp": vec![value; 99],
                "max_sp": vec![value; 99],
                "attack": vec![value; 99],
                "defense": vec![value; 99],
                "spirit": vec![value; 99],
                "agility": vec![value; 99]
            })
        };

        assert!(valid_actor_parameter_curves_operation(None));
        assert!(valid_actor_parameter_curves_operation(Some(&curves(1))));
        assert!(valid_actor_parameter_curves_operation(Some(&curves(9999))));
        assert!(!valid_actor_parameter_curves_operation(Some(&curves(0))));
        assert!(!valid_actor_parameter_curves_operation(Some(&curves(
            10000
        ))));
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "sgd-maker-transaction-{label}-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn lcf_varint(mut value: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        loop {
            let mut byte = (value & 0x7f) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            bytes.push(byte);
            if value == 0 {
                return bytes;
            }
        }
    }

    fn lcf_chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = lcf_varint(id);
        bytes.extend(lcf_varint(payload.len() as u32));
        bytes.extend_from_slice(payload);
        bytes
    }

    fn lcf_object(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = chunks.concat();
        bytes.push(0);
        bytes
    }

    fn ldb_fixture(actor_id: u32, actor_name: &[u8]) -> Vec<u8> {
        let actor = lcf_object(&[lcf_chunk(0x01, actor_name), lcf_chunk(0x7e, b"opaque")]);
        let mut actors = lcf_varint(1);
        actors.extend(lcf_varint(actor_id));
        actors.extend(actor);
        let database = lcf_object(&[lcf_chunk(0x0b, &actors), lcf_chunk(0x7f, b"opaque-db")]);
        let signature = b"LcfDataBase";
        let mut bytes = lcf_varint(signature.len() as u32);
        bytes.extend_from_slice(signature);
        bytes.extend(database);
        bytes
    }

    fn actor_name_preview(project: &TempDir, replacement: &str) -> ChangePreview {
        let source = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let planned = sgd_maker_project_core::lcf_lossless::replace_actor_name_windows_1252(
            &source,
            1,
            "Brian",
            replacement,
        )
        .unwrap();
        let session = ProjectSession::open(&project.0).unwrap();
        let proof = serde_json::json!({
            "contract_version": "1.0",
            "requested_encoding": "windows-1252",
            "effective_encoding": "windows-1252",
            "source": "editor_runtime_evidence",
            "evidence_sha256": format!("sha256:{}", "a".repeat(64)),
            "validation": "editor_runtime_evidence_matched"
        });
        ChangePreview {
            project_id: session.project_id().to_owned(),
            project_revision: session.project_revision().to_owned(),
            proposal_sha256: format!("sha256:{}", "d".repeat(64)),
            source_file: "RPG_RT.ldb".to_owned(),
            operation: serde_json::json!({
                "operation": "database.actor_name.replace",
                "actor_id": 1,
                "expected_name": "Brian",
                "name": replacement,
                "encoding": "windows-1252",
                "encoding_validation": "editor_runtime_evidence_matched",
                "encoding_serialization": proof
            }),
            before_sha256: sha256(&source),
            after_sha256: sha256(&planned),
            diff: DiffSummary {
                first_changed_offset: 0,
                bytes_removed: source.len(),
                bytes_added: planned.len(),
            },
            readback_status: "structural_pass",
            staging_status: "not_staged",
            write_applied: false,
            human_approval_required: true,
            planned_bytes: planned,
        }
    }

    fn actor_create_preview(project: &TempDir) -> ChangePreview {
        let source = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let existing_actor_count =
            sgd_maker_project_core::lcf_lossless::database_actor_record_count(&source).unwrap();
        let new_actor_id = existing_actor_count + 1;
        let character_graphic = sgd_maker_project_core::lcf_lossless::DatabaseActorGraphic {
            name: "Actor4",
            index: 0,
        };
        let face_graphic = sgd_maker_project_core::lcf_lossless::DatabaseActorGraphic {
            name: "Actor2",
            index: 8,
        };
        let parameter_curves = sgd_maker_project_core::lcf_lossless::ActorParameterCurves {
            max_hp: vec![101; 99],
            max_sp: vec![202; 99],
            attack: vec![303; 99],
            defense: vec![404; 99],
            spirit: vec![505; 99],
            agility: vec![606; 99],
        };
        let initial_equipment = sgd_maker_project_core::lcf_lossless::ActorInitialEquipment {
            weapon_id: Some(17),
            shield_id: Some(44),
            armor_id: Some(55),
            helmet_id: Some(67),
            accessory_id: Some(76),
        };
        let skill_learnings = [sgd_maker_project_core::lcf_lossless::ActorSkillLearning {
            level: 1,
            skill_id: 36,
        }];
        let planned = sgd_maker_project_core::lcf_lossless::append_database_actor(
            &source,
            &sgd_maker_project_core::lcf_lossless::NewDatabaseActor {
                id: new_actor_id,
                name: "Exploradora",
                title: "Ruinas",
                class_id: None,
                initial_level: Some(3),
                final_level: Some(45),
                parameter_curves: Some(&parameter_curves),
                initial_equipment: Some(&initial_equipment),
                skill_learnings: Some(&skill_learnings),
                battler_animation_id: Some(2),
                character_graphic: Some(character_graphic),
                face_graphic: Some(face_graphic),
            },
        )
        .unwrap();
        let session = ProjectSession::open(&project.0).unwrap();
        ChangePreview {
            project_id: session.project_id().to_owned(),
            project_revision: session.project_revision().to_owned(),
            proposal_sha256: format!("sha256:{}", "e".repeat(64)),
            source_file: "RPG_RT.ldb".to_owned(),
            operation: serde_json::json!({
                "operation": "database.actor.create",
                "new_actor_id": new_actor_id,
                "name": "Exploradora",
                "title": "Ruinas",
                "initial_level": 3,
                "final_level": 45,
                "parameter_curves": parameter_curves,
                "initial_equipment": initial_equipment,
                "skill_learnings": skill_learnings,
                "battler_animation_id": 2,
                "character_graphic": {"name": "Actor4", "index": 0},
                "face_graphic": {"name": "Actor2", "index": 8},
                "encoding": "ascii",
                "default_profile": "rpgmaker2003-steam-1.1.2.1-blank-actor-v1",
                "created_from_blank_defaults": false,
                "existing_actor_count": existing_actor_count,
                "preservation_verified": true
            }),
            before_sha256: sha256(&source),
            after_sha256: sha256(&planned),
            diff: DiffSummary {
                first_changed_offset: 0,
                bytes_removed: source.len(),
                bytes_added: planned.len(),
            },
            readback_status: "structural_pass",
            staging_status: "not_staged",
            write_applied: false,
            human_approval_required: true,
            planned_bytes: planned,
        }
    }

    fn ldb_create_project() -> (TempDir, TempDir, ChangePreview) {
        let project = TempDir::new("actor-create-project");
        let staging = TempDir::new("actor-create-staging");
        fs::write(project.0.join("RPG_RT.ldb"), ldb_fixture(1, b"Brian")).unwrap();
        fs::write(project.0.join("RPG_RT.lmt"), b"disposable map tree").unwrap();
        fs::write(project.0.join("Map0001.lmu"), b"disposable map").unwrap();
        let preview = actor_create_preview(&project);
        (project, staging, preview)
    }

    fn ldb_project() -> (TempDir, TempDir, ChangePreview) {
        let project = TempDir::new("ldb-project");
        let staging = TempDir::new("ldb-staging");
        fs::write(project.0.join("RPG_RT.ldb"), ldb_fixture(1, b"Brian")).unwrap();
        fs::write(project.0.join("RPG_RT.lmt"), b"disposable map tree").unwrap();
        fs::write(project.0.join("Map0001.lmu"), b"disposable map").unwrap();
        let preview = actor_name_preview(&project, "João–Ç");
        (project, staging, preview)
    }

    fn fixture(preview_after: &[u8]) -> (TempDir, TempDir, ChangePreview) {
        let project = TempDir::new("project");
        let staging = TempDir::new("staging");
        let source = b"original disposable LMU";
        fs::write(project.0.join("RPG_RT.ldb"), b"disposable database").unwrap();
        fs::write(project.0.join("RPG_RT.lmt"), b"disposable map tree").unwrap();
        fs::write(project.0.join("Map0001.lmu"), source).unwrap();
        let session = ProjectSession::open(&project.0).unwrap();
        let project_id = format!(
            "sha256:{}",
            sha256(
                fs::canonicalize(&project.0)
                    .unwrap()
                    .to_string_lossy()
                    .as_bytes()
            )
            .trim_start_matches("sha256:")
        );
        let preview = ChangePreview {
            project_id,
            project_revision: session.project_revision().to_string(),
            proposal_sha256: format!("sha256:{}", "c".repeat(64)),
            source_file: "Map0001.lmu".to_string(),
            operation: serde_json::json!({"operation":"event.message_line.replace","map_id":1}),
            before_sha256: sha256(source),
            after_sha256: sha256(preview_after),
            diff: DiffSummary {
                first_changed_offset: 0,
                bytes_removed: source.len(),
                bytes_added: preview_after.len(),
            },
            readback_status: "structural_pass",
            staging_status: "not_staged",
            write_applied: false,
            human_approval_required: true,
            planned_bytes: preview_after.to_vec(),
        };
        (project, staging, preview)
    }

    fn approval_review(project: &TempDir, receipt: &StagingReceipt) -> ApprovalReview {
        let project_name = ProjectSession::open(&project.0)
            .unwrap()
            .project_name()
            .unwrap()
            .unwrap()
            .to_owned();
        ApprovalReview {
            connection_name: "unit-test".to_owned(),
            canonical_project_root: fs::canonicalize(&project.0)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            project_name,
            transaction_id: receipt.transaction_id.clone(),
            project_id: receipt.project_id.clone(),
            project_revision: receipt.project_revision.clone(),
            proposal_sha256: receipt.proposal_sha256.clone(),
            operation: receipt.operation.clone(),
            source_file: receipt.source_file.clone(),
            before_sha256: receipt.before_sha256.clone(),
            after_sha256: receipt.after_sha256.clone(),
        }
    }

    fn approve(
        project: &TempDir,
        staging: &TempDir,
        preview: &ChangePreview,
    ) -> HumanApprovalReceipt {
        let receipt = stage_preview(&project.0, &staging.0, preview).unwrap();
        record_human_approval(
            &project.0,
            &staging.0,
            &receipt,
            &approval_review(project, &receipt),
        )
        .unwrap()
    }

    fn bundle_directory(staging: &TempDir, receipt: &StagingReceipt) -> PathBuf {
        staging
            .0
            .join(receipt.project_id.trim_start_matches("sha256:"))
            .join(&receipt.transaction_id)
    }

    fn encoding_preview(
        project: &TempDir,
        planned_bytes: &[u8],
        evidence_sha256: &str,
        continuity_verified: bool,
    ) -> ChangePreview {
        let session = ProjectSession::open(&project.0).unwrap();
        let before_bytes = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let (source, validation) = if continuity_verified {
            (
                "editor_runtime_evidence_continuity",
                "editor_runtime_evidence_continuity_verified",
            )
        } else {
            ("editor_runtime_evidence", "editor_runtime_evidence_matched")
        };
        ChangePreview {
            project_id: session.project_id().to_owned(),
            project_revision: session.project_revision().to_owned(),
            proposal_sha256: format!("sha256:{}", "c".repeat(64)),
            source_file: "Map0001.lmu".to_owned(),
            operation: serde_json::json!({
                "operation": "event.message_line.replace",
                "map_id": 1,
                "encoding": "windows-1252",
                "encoding_validation": validation,
                "encoding_serialization": {
                    "contract_version": "1.0",
                    "requested_encoding": "windows-1252",
                    "effective_encoding": "windows-1252",
                    "source": source,
                    "evidence_sha256": evidence_sha256,
                    "validation": validation
                }
            }),
            before_sha256: sha256(&before_bytes),
            after_sha256: sha256(planned_bytes),
            diff: DiffSummary {
                first_changed_offset: 0,
                bytes_removed: before_bytes.len(),
                bytes_added: planned_bytes.len(),
            },
            readback_status: "structural_pass",
            staging_status: "not_staged",
            write_applied: false,
            human_approval_required: true,
            planned_bytes: planned_bytes.to_vec(),
        }
    }

    fn apply_encoding_preview(
        project: &TempDir,
        staging: &TempDir,
        preview: &ChangePreview,
    ) -> ApplicationReceipt {
        let staged = stage_preview(&project.0, &staging.0, preview).unwrap();
        let approval = record_human_approval(
            &project.0,
            &staging.0,
            &staged,
            &approval_review(project, &staged),
        )
        .unwrap();
        apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap()
    }

    #[test]
    fn encoding_lineage_reconstructs_multiple_applied_revisions_without_writing() {
        let (project, staging, _) = fixture(b"unrelated preview");
        let initial = ProjectSession::open(&project.0).unwrap();
        let project_id = initial.project_id().to_owned();
        let base_revision = initial.project_revision().to_owned();
        let evidence_sha256 = format!("sha256:{}", "a".repeat(64));
        let first = apply_encoding_preview(
            &project,
            &staging,
            &encoding_preview(&project, b"first encoded dialogue", &evidence_sha256, false),
        );
        let second = apply_encoding_preview(
            &project,
            &staging,
            &encoding_preview(&project, b"second encoded dialogue", &evidence_sha256, true),
        );
        let bytes_after_apply = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let actual_revision = ProjectSession::open(&project.0)
            .unwrap()
            .project_revision()
            .to_owned();

        let lineage = verify_encoding_evidence_lineage(
            &project.0,
            &staging.0,
            &project_id,
            &base_revision,
            &evidence_sha256,
            "windows-1252",
        )
        .unwrap();

        assert_eq!(lineage.base_revision, base_revision);
        assert_eq!(lineage.current_revision, actual_revision);
        assert_eq!(
            lineage.transaction_ids,
            [first.transaction_id, second.transaction_id]
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            bytes_after_apply
        );
    }

    #[test]
    fn encoding_lineage_rejects_a_gap_or_external_project_edit() {
        let (project, staging, _) = fixture(b"unrelated preview");
        let initial = ProjectSession::open(&project.0).unwrap();
        let project_id = initial.project_id().to_owned();
        let base_revision = initial.project_revision().to_owned();
        let evidence_sha256 = format!("sha256:{}", "b".repeat(64));
        apply_encoding_preview(
            &project,
            &staging,
            &encoding_preview(
                &project,
                b"applied encoded dialogue",
                &evidence_sha256,
                false,
            ),
        );
        fs::write(project.0.join("Map0001.lmu"), b"external edit").unwrap();

        let error = verify_encoding_evidence_lineage(
            &project.0,
            &staging.0,
            &project_id,
            &base_revision,
            &evidence_sha256,
            "windows-1252",
        )
        .unwrap_err();

        assert_eq!(error.code, "encoding_lineage_gap");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"external edit"
        );
    }

    #[test]
    fn encoding_lineage_rejects_approval_or_staging_tampering() {
        let (project, staging, _) = fixture(b"unrelated preview");
        let initial = ProjectSession::open(&project.0).unwrap();
        let project_id = initial.project_id().to_owned();
        let base_revision = initial.project_revision().to_owned();
        let evidence_sha256 = format!("sha256:{}", "d".repeat(64));
        let applied = apply_encoding_preview(
            &project,
            &staging,
            &encoding_preview(
                &project,
                b"applied encoded dialogue",
                &evidence_sha256,
                false,
            ),
        );
        let directory = staging
            .0
            .join(project_id.trim_start_matches("sha256:"))
            .join(applied.transaction_id);
        fs::write(directory.join(AFTER_FILE), b"tampered staged bytes").unwrap();

        let error = verify_encoding_evidence_lineage(
            &project.0,
            &staging.0,
            &project_id,
            &base_revision,
            &evidence_sha256,
            "windows-1252",
        )
        .unwrap_err();

        assert_eq!(error.code, "staging_hash_mismatch");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"applied encoded dialogue"
        );
    }

    #[test]
    fn encoding_lineage_rejects_tampered_approval_receipts() {
        let (project, staging, _) = fixture(b"unrelated preview");
        let initial = ProjectSession::open(&project.0).unwrap();
        let project_id = initial.project_id().to_owned();
        let base_revision = initial.project_revision().to_owned();
        let evidence_sha256 = format!("sha256:{}", "1".repeat(64));
        let applied = apply_encoding_preview(
            &project,
            &staging,
            &encoding_preview(
                &project,
                b"applied encoded dialogue",
                &evidence_sha256,
                false,
            ),
        );
        let directory = staging
            .0
            .join(project_id.trim_start_matches("sha256:"))
            .join(applied.transaction_id);
        let approval_path = directory.join(APPROVAL_FILE);
        let mut approval: serde_json::Value =
            serde_json::from_slice(&fs::read(&approval_path).unwrap()).unwrap();
        approval["project_name"] = serde_json::json!("tampered project");
        fs::write(&approval_path, serde_json::to_vec(&approval).unwrap()).unwrap();

        let error = verify_encoding_evidence_lineage(
            &project.0,
            &staging.0,
            &project_id,
            &base_revision,
            &evidence_sha256,
            "windows-1252",
        )
        .unwrap_err();

        assert_eq!(error.code, "approval_mismatch");
    }

    #[test]
    fn encoding_lineage_rejects_a_different_profile_base() {
        let (project, staging, _) = fixture(b"unrelated preview");
        let initial = ProjectSession::open(&project.0).unwrap();
        let project_id = initial.project_id().to_owned();
        let base_revision = initial.project_revision().to_owned();
        let evidence_sha256 = format!("sha256:{}", "e".repeat(64));
        apply_encoding_preview(
            &project,
            &staging,
            &encoding_preview(
                &project,
                b"applied encoded dialogue",
                &evidence_sha256,
                false,
            ),
        );

        let error = verify_encoding_evidence_lineage(
            &project.0,
            &staging.0,
            &project_id,
            &format!("sha256:{}", "f".repeat(64)),
            &evidence_sha256,
            "windows-1252",
        )
        .unwrap_err();

        assert_eq!(error.code, "encoding_lineage_gap");
        assert_ne!(
            ProjectSession::open(&project.0).unwrap().project_revision(),
            base_revision
        );
    }

    #[test]
    fn encoding_lineage_rejects_applied_transactions_without_encoding_proof() {
        let (project, staging, mut preview) = fixture(b"unrelated preview");
        let initial = ProjectSession::open(&project.0).unwrap();
        let project_id = initial.project_id().to_owned();
        let base_revision = initial.project_revision().to_owned();
        preview.operation =
            serde_json::json!({"operation":"event.message_line.replace","map_id":1});
        apply_encoding_preview(&project, &staging, &preview);

        let error = verify_encoding_evidence_lineage(
            &project.0,
            &staging.0,
            &project_id,
            &base_revision,
            &format!("sha256:{}", "9".repeat(64)),
            "windows-1252",
        )
        .unwrap_err();

        assert_eq!(error.code, "encoding_lineage_gap");
    }

    #[test]
    fn encoding_lineage_rejects_interrupted_or_tampered_journals() {
        for state in ["applying", "tampered"] {
            let (project, staging, _) = fixture(b"unrelated preview");
            let initial = ProjectSession::open(&project.0).unwrap();
            let project_id = initial.project_id().to_owned();
            let base_revision = initial.project_revision().to_owned();
            let evidence_sha256 = format!("sha256:{}", "7".repeat(64));
            let applied = apply_encoding_preview(
                &project,
                &staging,
                &encoding_preview(
                    &project,
                    b"applied encoded dialogue",
                    &evidence_sha256,
                    false,
                ),
            );
            let directory = staging
                .0
                .join(project_id.trim_start_matches("sha256:"))
                .join(applied.transaction_id);
            let mut journal = read_journal(&directory).unwrap();
            if state == "applying" {
                journal.state = "applying".to_owned();
            } else {
                journal.events.last_mut().unwrap().source_sha256 =
                    format!("sha256:{}", "8".repeat(64));
            }
            write_journal(&directory, &journal).unwrap();

            let error = verify_encoding_evidence_lineage(
                &project.0,
                &staging.0,
                &project_id,
                &base_revision,
                &evidence_sha256,
                "windows-1252",
            )
            .unwrap_err();
            assert_eq!(
                error.code,
                if state == "applying" {
                    "encoding_lineage_indeterminate"
                } else {
                    "transaction_journal_mismatch"
                }
            );
        }
    }

    #[test]
    fn encoding_lineage_accepts_official_undo_only_at_the_restored_revision() {
        let (project, staging, _) = fixture(b"unrelated preview");
        let original_bytes = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let initial = ProjectSession::open(&project.0).unwrap();
        let project_id = initial.project_id().to_owned();
        let base_revision = initial.project_revision().to_owned();
        let evidence_sha256 = format!("sha256:{}", "6".repeat(64));
        let preview = encoding_preview(
            &project,
            b"applied encoded dialogue",
            &evidence_sha256,
            false,
        );
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let approval = record_human_approval(
            &project.0,
            &staging.0,
            &staged,
            &approval_review(&project, &staged),
        )
        .unwrap();
        let application = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        let undone = undo_applied_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(application.state, "applied");
        assert_eq!(undone.state, "undone");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            original_bytes
        );

        let lineage = verify_encoding_evidence_lineage(
            &project.0,
            &staging.0,
            &project_id,
            &base_revision,
            &evidence_sha256,
            "windows-1252",
        )
        .unwrap();
        assert!(lineage.transaction_ids.is_empty());
        assert_eq!(lineage.current_revision, base_revision);
    }

    #[test]
    fn stages_exact_bytes_outside_project_and_verifies_them() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let original = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();

        assert_eq!(receipt.state, "staged");
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);
        let verified = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap();
        assert_eq!(verified, receipt);

        let transaction_dir = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"))
            .join(&receipt.transaction_id);
        assert_eq!(
            fs::read(transaction_dir.join(BEFORE_FILE)).unwrap(),
            original
        );
        assert_eq!(
            fs::read(transaction_dir.join(AFTER_FILE)).unwrap(),
            preview.planned_bytes
        );
        assert!(!transaction_dir.join(PENDING_FILE).exists());
    }

    #[test]
    fn staging_preserves_the_editor_runtime_encoding_proof_in_receipt_and_manifest() {
        let (project, staging, mut preview) = fixture(b"encoded dialogue LMU");
        let proof = serde_json::json!({
            "contract_version": "1.0",
            "requested_encoding": "windows-1252",
            "effective_encoding": "windows-1252",
            "source": "editor_runtime_evidence",
            "evidence_sha256": format!("sha256:{}", "a".repeat(64)),
            "validation": "editor_runtime_evidence_matched"
        });
        preview.operation = serde_json::json!({
            "operation": "event.message_line.replace",
            "map_id": 1,
            "encoding": "windows-1252",
            "encoding_validation": "editor_runtime_evidence_matched",
            "encoding_serialization": proof
        });

        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let directory = bundle_directory(&staging, &receipt);
        let manifest = read_manifest(&directory.join(MANIFEST_FILE), "test").unwrap();

        assert_eq!(receipt.operation["encoding_serialization"], proof);
        assert_eq!(manifest.operation, preview.operation);
        assert_eq!(
            verify_staged_preview(&project.0, &staging.0, &receipt).unwrap(),
            receipt
        );
    }

    #[test]
    fn staging_rejects_editor_runtime_validation_without_its_evidence_link() {
        let (project, staging, mut preview) = fixture(b"encoded dialogue LMU");
        preview.operation = serde_json::json!({
            "operation": "event.message_line.replace",
            "map_id": 1,
            "encoding": "windows-1252",
            "encoding_validation": "editor_runtime_evidence_matched"
        });
        let error = stage_preview(&project.0, &staging.0, &preview).unwrap_err();

        assert_eq!(error.code, "encoding_serialization_proof_missing");
        assert!(!staging.0.join(&preview.project_id[7..]).exists());
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn encoding_serialization_proof_rejects_mismatched_source_or_effective_encoding() {
        let mut operation = serde_json::json!({
            "operation": "event.message_line.replace",
            "map_id": 1,
            "encoding": "windows-1252",
            "encoding_validation": "editor_runtime_evidence_matched",
            "encoding_serialization": {
                "contract_version": "1.0",
                "requested_encoding": "windows-1252",
                "effective_encoding": "windows-1252",
                "source": "editor_runtime_evidence",
                "evidence_sha256": format!("sha256:{}", "a".repeat(64)),
                "validation": "editor_runtime_evidence_matched"
            }
        });
        assert!(validate_encoding_serialization_proof(&operation).is_ok());

        operation["encoding_validation"] =
            serde_json::json!("editor_runtime_evidence_continuity_verified");
        operation["encoding_serialization"]["source"] =
            serde_json::json!("editor_runtime_evidence_continuity");
        operation["encoding_serialization"]["validation"] =
            serde_json::json!("editor_runtime_evidence_continuity_verified");
        assert!(validate_encoding_serialization_proof(&operation).is_ok());
        operation["encoding_validation"] = serde_json::json!("editor_runtime_evidence_matched");
        operation["encoding_serialization"]["source"] =
            serde_json::json!("editor_runtime_evidence");
        operation["encoding_serialization"]["validation"] =
            serde_json::json!("editor_runtime_evidence_matched");

        operation["encoding_serialization"]["contract_version"] = serde_json::json!("2.0");
        assert_eq!(
            validate_encoding_serialization_proof(&operation)
                .unwrap_err()
                .code,
            "encoding_serialization_proof_invalid"
        );
        operation["encoding_serialization"]["contract_version"] = serde_json::json!("1.0");
        operation["encoding_serialization"]["effective_encoding"] = serde_json::json!("shift_jis");
        assert_eq!(
            validate_encoding_serialization_proof(&operation)
                .unwrap_err()
                .code,
            "encoding_serialization_proof_invalid"
        );
    }

    #[test]
    fn fresh_npc_operation_stages_approves_applies_and_undoes_with_exact_hashes() {
        let (project, staging, mut preview) = fixture(b"planned fresh NPC LMU");
        preview.operation = serde_json::json!({
            "operation": "event.npc.create",
            "map_id": 1,
            "new_event_id": 12,
            "name": "Mercador",
            "position": { "x": 12, "y": 4 },
            "layer": "same",
            "origin": { "x": 11, "y": 4 },
            "runtime_state": { "switches": {}, "variables": {}, "items": {}, "actors": {} },
            "graphic": { "filename": "People2", "index": 7 },
            "dialogue_text": "Ola, viajante!"
        });
        let original = fs::read(project.0.join("Map0001.lmu")).unwrap();

        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap();
        let approval = record_human_approval(
            &project.0,
            &staging.0,
            &verified,
            &approval_review(&project, &verified),
        )
        .unwrap();

        assert_eq!(receipt.operation["operation"], "event.npc.create");
        assert_eq!(approval.operation, receipt.operation);
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);

        let applied = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            preview.planned_bytes
        );

        let undone = undo_applied_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(undone.restored_sha256, preview.before_sha256);
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);
    }

    #[test]
    fn rejects_unknown_operations_before_creating_a_staging_bundle() {
        let (project, staging, mut preview) = fixture(b"planned mutation");
        preview.operation = serde_json::json!({ "operation": "project.delete" });

        let error = stage_preview(&project.0, &staging.0, &preview).unwrap_err();

        assert_eq!(error.code, "operation_unsupported_for_apply");
        assert_eq!(
            fs::read_dir(&staging.0).unwrap().count(),
            0,
            "unsupported operations must be rejected before writing staging artifacts"
        );

        let (project, staging, mut preview) = fixture(b"planned LDB mutation");
        preview.source_file = "RPG_RT.ldb".to_owned();
        preview.operation = serde_json::json!({ "operation": "database.actor.delete" });

        let error = stage_preview(&project.0, &staging.0, &preview).unwrap_err();

        assert_eq!(error.code, "operation_unsupported_for_apply");
        assert_eq!(
            fs::read_dir(&staging.0).unwrap().count(),
            0,
            "unsupported database operations must be rejected before writing staging artifacts"
        );
    }

    #[test]
    fn approval_binds_every_reviewed_field_and_rejects_mismatches() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let mut incorrect = approval_review(&project, &receipt);
        incorrect.after_sha256 = sha256(b"different plan");
        let mismatch =
            record_human_approval(&project.0, &staging.0, &receipt, &incorrect).unwrap_err();
        assert_eq!(mismatch.code, "approval_review_mismatch");

        let mut wrong_project_name = approval_review(&project, &receipt);
        wrong_project_name.project_name.push_str(" (outro projeto)");
        let mismatch = record_human_approval(&project.0, &staging.0, &receipt, &wrong_project_name)
            .unwrap_err();
        assert_eq!(mismatch.code, "approval_target_mismatch");

        let approval = record_human_approval(
            &project.0,
            &staging.0,
            &receipt,
            &approval_review(&project, &receipt),
        )
        .unwrap();
        assert_eq!(approval.transaction_id, receipt.transaction_id);
        assert_eq!(approval.approval_version, "1.1");
        assert_eq!(approval.project_id, receipt.project_id);
        assert_eq!(approval.project_revision, receipt.project_revision);
        assert_eq!(approval.proposal_sha256, receipt.proposal_sha256);
        assert_eq!(approval.operation, receipt.operation);
        assert_eq!(approval.source_file, receipt.source_file);
        assert_eq!(approval.before_sha256, receipt.before_sha256);
        assert_eq!(approval.after_sha256, receipt.after_sha256);
        assert_eq!(
            approval.approval_sha256,
            approval_digest(&approval).unwrap()
        );
        assert!(
            bundle_directory(&staging, &receipt)
                .join(APPROVAL_FILE)
                .is_file()
        );
        assert_eq!(
            read_journal(&bundle_directory(&staging, &receipt))
                .unwrap()
                .state,
            "approved"
        );
    }

    #[test]
    fn approval_retries_reconcile_receipt_and_journal_after_interruption() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let review = approval_review(&project, &receipt);
        let bundle = bundle_directory(&staging, &receipt);
        fs::create_dir(bundle.join(JOURNAL_TEMP_FILE)).unwrap();

        let interrupted =
            record_human_approval(&project.0, &staging.0, &receipt, &review).unwrap_err();
        assert_eq!(interrupted.code, "approval_commit_indeterminate");
        let committed: HumanApprovalReceipt =
            serde_json::from_slice(&fs::read(bundle.join(APPROVAL_FILE)).unwrap()).unwrap();
        assert!(!bundle.join(JOURNAL_FILE).exists());

        fs::remove_dir(bundle.join(JOURNAL_TEMP_FILE)).unwrap();
        let resumed = record_human_approval(&project.0, &staging.0, &receipt, &review).unwrap();
        assert_eq!(resumed.approval_sha256, committed.approval_sha256);
        assert_eq!(read_journal(&bundle).unwrap().state, "approved");

        let lost_response_retry =
            record_human_approval(&project.0, &staging.0, &receipt, &review).unwrap();
        assert_eq!(lost_response_retry, resumed);
    }

    #[test]
    fn interrupted_partial_approval_file_is_discarded_before_atomic_commit() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let review = approval_review(&project, &receipt);
        let bundle = bundle_directory(&staging, &receipt);
        fs::write(bundle.join(APPROVAL_TEMP_FILE), b"partial receipt").unwrap();

        let approval = record_human_approval(&project.0, &staging.0, &receipt, &review).unwrap();

        assert_eq!(read_approval(&bundle).unwrap(), approval);
        assert!(!bundle.join(APPROVAL_TEMP_FILE).exists());
        assert_eq!(read_journal(&bundle).unwrap().state, "approved");
    }

    #[test]
    fn approval_is_bound_to_connection_and_canonical_clone_root() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let review = approval_review(&project, &receipt);
        let approval = record_human_approval(&project.0, &staging.0, &receipt, &review).unwrap();
        assert_eq!(approval.connection_name, "unit-test");
        assert_eq!(
            approval.canonical_project_root,
            fs::canonicalize(&project.0).unwrap().display().to_string()
        );

        let wrong_connection = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "another-mcp-connection",
            || Ok(()),
        )
        .unwrap_err();
        assert_eq!(wrong_connection.code, "approval_mismatch");

        let clone = TempDir::new("same-content-clone");
        for entry in fs::read_dir(&project.0).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                fs::copy(entry.path(), clone.0.join(entry.file_name())).unwrap();
            }
        }
        let clone_root = fs::canonicalize(&clone.0).unwrap();
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            fs::read(clone.0.join("RPG_RT.ldb")).unwrap()
        );
        assert_ne!(
            review.canonical_project_root,
            clone_root.display().to_string()
        );
        let mut clone_review = review.clone();
        clone_review.canonical_project_root = clone_root.display().to_string();
        let wrong_root =
            record_human_approval(&project.0, &staging.0, &receipt, &clone_review).unwrap_err();
        assert_eq!(wrong_root.code, "approval_target_mismatch");
    }

    #[test]
    fn application_requires_exact_disposable_scope_and_matching_approval() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        let other = TempDir::new("other-write-scope");

        let scope_error = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &other.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap_err();
        assert_eq!(scope_error.code, "write_scope_mismatch");

        let incorrect_approval = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &sha256(b"wrong approval"),
            "unit-test",
            || Ok(()),
        )
        .unwrap_err();
        assert_eq!(incorrect_approval.code, "approval_mismatch");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn apply_and_undo_atomically_round_trip_hashes_and_keep_journal() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let original_ini = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);

        let applied = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert_eq!(applied.before_sha256, sha256(b"original disposable LMU"));
        assert_eq!(applied.after_sha256, sha256(b"changed disposable LMU"));
        assert_eq!(
            applied.applied_revision,
            ProjectSession::open(&project.0).unwrap().project_revision()
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"changed disposable LMU"
        );
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            original_ini
        );

        let bundle = bundle_directory(&staging, &receipt);
        assert_eq!(
            fs::read(bundle.join(BEFORE_FILE)).unwrap(),
            b"original disposable LMU"
        );
        assert_eq!(read_journal(&bundle).unwrap().state, "applied");

        let undone = undo_applied_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(undone.restored_sha256, preview.before_sha256);
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
        let journal = read_journal(&bundle).unwrap();
        assert_eq!(journal.state, "undone");
        assert_eq!(
            journal
                .events
                .iter()
                .map(|event| event.state.as_str())
                .collect::<Vec<_>>(),
            ["approved", "applying", "applied", "undoing", "undone"]
        );
    }

    #[test]
    fn apply_fails_closed_when_the_editor_check_reports_running() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        let error = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Err(error("editor_open", "test editor is running")),
        )
        .unwrap_err();
        assert_eq!(error.code, "editor_open");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn approval_and_application_reject_tampered_staging_bundle() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        fs::write(
            bundle_directory(&staging, &receipt).join(AFTER_FILE),
            b"tampered after",
        )
        .unwrap();
        let error = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap_err();
        assert_eq!(error.code, "staging_hash_mismatch");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn human_approval_rejects_a_coordinated_staging_bundle_tamper() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let bundle = bundle_directory(&staging, &receipt);
        let changed_bytes = b"tampered planned LMU";
        fs::write(bundle.join(AFTER_FILE), changed_bytes).unwrap();
        let mut manifest =
            read_manifest(&bundle.join(MANIFEST_FILE), "staging_manifest_invalid").unwrap();
        manifest.after_sha256 = sha256(changed_bytes);
        fs::write(
            bundle.join(MANIFEST_FILE),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();

        let error = record_human_approval(
            &project.0,
            &staging.0,
            &receipt,
            &approval_review(&project, &receipt),
        )
        .unwrap_err();

        assert_eq!(error.code, "staging_manifest_mismatch");
        assert!(!bundle.join(APPROVAL_FILE).exists());
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn application_rejects_a_receipt_that_does_not_match_the_current_plan() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        let mut altered_receipt = receipt.clone();
        altered_receipt.after_sha256 = sha256(b"different planned bytes");

        let error = apply_staged_preview_inner(
            &project.0,
            &staging.0,
            &project.0,
            ApplyAuthorization {
                expected_receipt: Some(&altered_receipt),
                expected_review: None,
                transaction_id: &receipt.transaction_id,
                authorization_sha256: &approval.approval_sha256,
                mode: TransactionAuthorizationMode::HumanApproval,
                connection_name: "unit-test",
            },
            || Ok(()),
        )
        .unwrap_err();

        assert_eq!(error.code, "staging_manifest_mismatch");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn qa_automatic_authorization_apply_and_undo_never_create_a_human_receipt() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let mut review = approval_review(&project, &receipt);
        review.connection_name = "sgd-maker-r03-qa".to_owned();

        let authorization =
            record_qa_automatic_authorization(&project.0, &staging.0, &receipt, &review).unwrap();
        let bundle = bundle_directory(&staging, &receipt);
        assert_eq!(authorization.authorization_mode, "qa_automatic");
        assert_eq!(authorization.transaction_id, receipt.transaction_id);
        assert!(bundle.join(QA_AUTHORIZATION_FILE).is_file());
        assert!(!bundle.join(APPROVAL_FILE).exists());
        let human_conflict =
            record_human_approval(&project.0, &staging.0, &receipt, &review).unwrap_err();
        assert_eq!(human_conflict.code, "authorization_mode_conflict");
        assert!(!bundle.join(APPROVAL_FILE).exists());

        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &receipt,
            &review,
            &authorization.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.authorization_mode, "qa_automatic");
        assert_eq!(applied.approval_sha256, None);
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"changed disposable LMU"
        );
        assert!(!bundle.join(APPROVAL_FILE).exists());

        let journal = read_journal(&bundle).unwrap();
        assert_eq!(journal.authorization_mode, "qa_automatic");
        assert_eq!(
            journal.authorization_sha256,
            authorization.authorization_sha256
        );
        assert_eq!(journal.approval_sha256, None);

        let stale_digest = format!("sha256:{}", "0".repeat(64));
        let error = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &stale_digest,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap_err();
        assert_eq!(error.code, "qa_authorization_mismatch");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"changed disposable LMU"
        );

        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &authorization.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.authorization_mode, "qa_automatic");
        assert_eq!(undone.restored_sha256, receipt.before_sha256);
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
        assert!(!bundle.join(APPROVAL_FILE).exists());
    }

    #[test]
    fn qa_automatic_authorization_rejects_non_dedicated_connection() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let mut review = approval_review(&project, &receipt);
        review.connection_name = "sgd-maker-other".to_owned();

        let error = record_qa_automatic_authorization(&project.0, &staging.0, &receipt, &review)
            .unwrap_err();
        assert_eq!(error.code, "qa_automatic_scope_invalid");
        let bundle = bundle_directory(&staging, &receipt);
        assert!(!bundle.join(QA_AUTHORIZATION_FILE).exists());
        assert!(!bundle.join(APPROVAL_FILE).exists());
    }

    #[test]
    fn qa_automatic_authorization_rejects_a_stale_project_revision() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let mut review = approval_review(&project, &receipt);
        review.connection_name = QA_AUTOMATIC_CONNECTION.to_owned();
        fs::write(project.0.join("RPG_RT.lmt"), b"changed after staging").unwrap();

        let error = record_qa_automatic_authorization(&project.0, &staging.0, &receipt, &review)
            .unwrap_err();
        assert_eq!(error.code, "project_revision_changed");
        let bundle = bundle_directory(&staging, &receipt);
        assert!(!bundle.join(QA_AUTHORIZATION_FILE).exists());
        assert!(!bundle.join(APPROVAL_FILE).exists());
    }

    #[test]
    fn qa_automatic_authorization_rejects_tampered_staged_hashes() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let mut review = approval_review(&project, &receipt);
        review.connection_name = QA_AUTOMATIC_CONNECTION.to_owned();
        let bundle = bundle_directory(&staging, &receipt);
        fs::write(bundle.join(AFTER_FILE), b"tampered LMU").unwrap();

        let error = record_qa_automatic_authorization(&project.0, &staging.0, &receipt, &review)
            .unwrap_err();
        assert_eq!(error.code, "staging_hash_mismatch");
        assert!(!bundle.join(QA_AUTHORIZATION_FILE).exists());
        assert!(!bundle.join(APPROVAL_FILE).exists());
    }

    #[test]
    fn qa_automatic_authorization_rejects_unknown_operations_even_if_receipt_and_manifest_match() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let mut receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let bundle = bundle_directory(&staging, &receipt);
        let operation = serde_json::json!({"operation":"event.unknown"});
        let manifest_path = bundle.join(MANIFEST_FILE);
        let mut manifest = read_manifest(&manifest_path, "staging_manifest_invalid").unwrap();
        manifest.operation = operation.clone();
        fs::write(
            &manifest_path,
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        receipt.operation = operation;
        let mut review = approval_review(&project, &receipt);
        review.connection_name = QA_AUTOMATIC_CONNECTION.to_owned();

        let error = record_qa_automatic_authorization(&project.0, &staging.0, &receipt, &review)
            .unwrap_err();
        assert_eq!(error.code, "operation_unsupported_for_apply");
        assert!(!bundle.join(QA_AUTHORIZATION_FILE).exists());
        assert!(!bundle.join(APPROVAL_FILE).exists());
    }

    #[test]
    fn qa_automatic_recovery_reconciles_interrupted_apply_without_replay() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let mut review = approval_review(&project, &receipt);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let authorization =
            record_qa_automatic_authorization(&project.0, &staging.0, &receipt, &review).unwrap();
        let bundle = bundle_directory(&staging, &receipt);
        let session = ProjectSession::open(&project.0).unwrap();
        let applied_revision = session
            .revision_after_authorized_lcf_file_replacement(
                "Map0001.lmu",
                b"changed disposable LMU",
            )
            .unwrap();

        fs::write(project.0.join("Map0001.lmu"), b"changed disposable LMU").unwrap();
        fs::write(
            project
                .0
                .join(format!(".sgd-maker-{}.tmp", receipt.transaction_id)),
            b"interrupted temporary",
        )
        .unwrap();
        let mut journal = read_journal(&bundle).unwrap();
        journal.state = "applying".to_owned();
        journal.planned_applied_revision = Some(applied_revision.clone());
        journal.events.push(journal_event(
            "applying",
            Some(&receipt.project_revision),
            &receipt.before_sha256,
        ));
        write_journal(&bundle, &journal).unwrap();

        let report = recover_qa_automatic_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(
            report.recovered_applications,
            vec![receipt.transaction_id.clone()]
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"changed disposable LMU"
        );
        assert!(
            !project
                .0
                .join(format!(".sgd-maker-{}.tmp", receipt.transaction_id))
                .exists()
        );
        let recovered = read_journal(&bundle).unwrap();
        assert_eq!(recovered.state, "applied");
        assert_eq!(
            recovered.applied_revision.as_deref(),
            Some(applied_revision.as_str())
        );
        assert_eq!(
            recovered.authorization_sha256,
            authorization.authorization_sha256
        );
        assert_eq!(recovered.approval_sha256, None);
        assert!(!bundle.join(APPROVAL_FILE).exists());
    }

    #[test]
    fn application_rejects_a_confirmation_context_for_another_project_name() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        let mut review = approval_review(&project, &receipt);
        review.project_name.push_str(" (outro projeto)");

        let error = apply_staged_preview_inner(
            &project.0,
            &staging.0,
            &project.0,
            ApplyAuthorization {
                expected_receipt: Some(&receipt),
                expected_review: Some(&review),
                transaction_id: &receipt.transaction_id,
                authorization_sha256: &approval.approval_sha256,
                mode: TransactionAuthorizationMode::HumanApproval,
                connection_name: &review.connection_name,
            },
            || Ok(()),
        )
        .unwrap_err();

        assert_eq!(error.code, "approval_review_mismatch");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn undo_refuses_external_project_changes_without_overwriting_them() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        fs::write(project.0.join("RPG_RT.ldb"), b"external edit").unwrap();

        let error = undo_applied_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap_err();
        assert_eq!(error.code, "project_revision_changed");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"changed disposable LMU"
        );
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            b"external edit"
        );
    }

    #[test]
    fn interrupted_apply_is_reconciled_before_rename_and_after_rename() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let _approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        let bundle = bundle_directory(&staging, &receipt);
        let mut journal = read_journal(&bundle).unwrap();
        journal.state = "applying".to_owned();
        journal.planned_applied_revision = Some(
            ProjectSession::open(&project.0)
                .unwrap()
                .revision_after_authorized_lcf_file_replacement(
                    "Map0001.lmu",
                    b"changed disposable LMU",
                )
                .unwrap(),
        );
        write_journal(&bundle, &journal).unwrap();
        let interrupted_temp = project
            .0
            .join(format!(".sgd-maker-{}.tmp", receipt.transaction_id));
        fs::write(&interrupted_temp, b"partial temporary file").unwrap();

        let recovered = recover_staging(&project.0, &staging.0, "unit-test").unwrap();
        assert!(recovered.recovered_applications.is_empty());
        assert_eq!(read_journal(&bundle).unwrap().state, "approved");
        assert!(!interrupted_temp.exists());
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );

        let mut journal = read_journal(&bundle).unwrap();
        journal.state = "applying".to_owned();
        journal.applied_revision = None;
        journal.planned_applied_revision = Some(
            ProjectSession::open(&project.0)
                .unwrap()
                .revision_after_authorized_lcf_file_replacement(
                    "Map0001.lmu",
                    b"changed disposable LMU",
                )
                .unwrap(),
        );
        write_journal(&bundle, &journal).unwrap();
        fs::write(project.0.join("Map0001.lmu"), b"changed disposable LMU").unwrap();
        let recovered = recover_staging(&project.0, &staging.0, "unit-test").unwrap();
        assert_eq!(recovered.recovered_applications, [receipt.transaction_id]);
        assert_eq!(read_journal(&bundle).unwrap().state, "applied");
        assert_eq!(
            read_journal(&bundle).unwrap().applied_revision,
            Some(
                ProjectSession::open(&project.0)
                    .unwrap()
                    .project_revision()
                    .to_owned()
            )
        );
    }

    #[test]
    fn interrupted_undo_is_reconciled_after_backup_readback() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &receipt.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        let bundle = bundle_directory(&staging, &receipt);
        let mut journal = read_journal(&bundle).unwrap();
        journal.state = "undoing".to_owned();
        write_journal(&bundle, &journal).unwrap();
        fs::write(project.0.join("Map0001.lmu"), b"original disposable LMU").unwrap();

        let recovered = recover_staging(&project.0, &staging.0, "unit-test").unwrap();
        assert_eq!(recovered.recovered_undos, [receipt.transaction_id]);
        assert_eq!(read_journal(&bundle).unwrap().state, "undone");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn interrupted_apply_recovery_rejects_unrelated_project_edits() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let _approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        let bundle = bundle_directory(&staging, &receipt);
        let planned_revision = ProjectSession::open(&project.0)
            .unwrap()
            .revision_after_authorized_lcf_file_replacement(
                "Map0001.lmu",
                b"changed disposable LMU",
            )
            .unwrap();
        let mut journal = read_journal(&bundle).unwrap();
        journal.state = "applying".to_owned();
        journal.planned_applied_revision = Some(planned_revision);
        write_journal(&bundle, &journal).unwrap();
        fs::write(project.0.join("Map0001.lmu"), b"changed disposable LMU").unwrap();
        fs::write(project.0.join("RPG_RT.ldb"), b"external edit").unwrap();

        let error = recover_staging(&project.0, &staging.0, "unit-test").unwrap_err();

        assert_eq!(error.code, "transaction_recovery_conflict");
        assert_eq!(read_journal(&bundle).unwrap().state, "applying");
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"changed disposable LMU"
        );
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            b"external edit"
        );
    }

    #[test]
    fn simultaneous_apply_calls_cannot_apply_the_same_transaction_twice() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let approval = approve(&project, &staging, &preview);
        let receipt = stage_receipt_for_test(&project, &staging, &preview);
        let project_a = project.0.clone();
        let staging_a = staging.0.clone();
        let project_b = project.0.clone();
        let staging_b = staging.0.clone();
        let transaction_a = receipt.transaction_id.clone();
        let transaction_b = receipt.transaction_id.clone();
        let approval_a = approval.approval_sha256.clone();
        let approval_b = approval.approval_sha256.clone();
        let first = thread::spawn(move || {
            apply_staged_preview_with_editor_check(
                &project_a,
                &staging_a,
                &project_a,
                &transaction_a,
                &approval_a,
                "unit-test",
                || Ok(()),
            )
        });
        let second = thread::spawn(move || {
            apply_staged_preview_with_editor_check(
                &project_b,
                &staging_b,
                &project_b,
                &transaction_b,
                &approval_b,
                "unit-test",
                || Ok(()),
            )
        });
        let results = [first.join().unwrap(), second.join().unwrap()];
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"changed disposable LMU"
        );
    }

    #[test]
    fn editor_check_matches_editor_and_test_play_process_names_only() {
        assert!(is_rpgmaker_process_name("rpg2003.exe"));
        assert!(is_rpgmaker_process_name("RPG_RT.EXE"));
        assert!(!is_rpgmaker_process_name("steam.exe"));
        assert!(!is_rpgmaker_process_name("python3"));
    }

    fn stage_receipt_for_test(
        project: &TempDir,
        staging: &TempDir,
        preview: &ChangePreview,
    ) -> StagingReceipt {
        let bucket = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"));
        let entries = fs::read_dir(bucket).unwrap();
        let transaction = entries
            .filter_map(Result::ok)
            .find(|entry| entry.file_name().to_string_lossy().starts_with("tx-"))
            .unwrap();
        let manifest = read_manifest(
            &transaction.path().join(MANIFEST_FILE),
            "staging_manifest_invalid",
        )
        .unwrap();
        let expected = receipt(&manifest);
        verify_staged_preview(&project.0, &staging.0, &expected).unwrap()
    }

    #[test]
    fn concurrent_stage_and_recovery_are_serialized_by_the_bucket_lock() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let bucket = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"));
        fs::create_dir(&bucket).unwrap();
        let lock_path = bucket.join(COORDINATION_LOCK_FILE);
        let held_lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)
            .unwrap();
        held_lock.lock().unwrap();
        let held_process_lock = PROCESS_STAGING_LOCK.lock().unwrap();

        let project_for_stage = project.0.clone();
        let staging_for_stage = staging.0.clone();
        let (stage_started_tx, stage_started_rx) = mpsc::channel();
        let (stage_result_tx, stage_result_rx) = mpsc::channel();
        let stage_thread = thread::spawn(move || {
            stage_started_tx.send(()).unwrap();
            stage_result_tx
                .send(stage_preview(
                    &project_for_stage,
                    &staging_for_stage,
                    &preview,
                ))
                .unwrap();
        });

        let project_for_recovery = project.0.clone();
        let staging_for_recovery = staging.0.clone();
        let (recovery_started_tx, recovery_started_rx) = mpsc::channel();
        let (recovery_result_tx, recovery_result_rx) = mpsc::channel();
        let recovery_thread = thread::spawn(move || {
            recovery_started_tx.send(()).unwrap();
            recovery_result_tx
                .send(recover_staging(
                    &project_for_recovery,
                    &staging_for_recovery,
                    "unit-test",
                ))
                .unwrap();
        });

        stage_started_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        recovery_started_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        assert!(
            stage_result_rx
                .recv_timeout(Duration::from_millis(50))
                .is_err()
        );
        assert!(
            recovery_result_rx
                .recv_timeout(Duration::from_millis(50))
                .is_err()
        );

        drop(held_process_lock);
        held_lock.unlock().unwrap();
        let staged = stage_result_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        recovery_result_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        stage_thread.join().unwrap();
        recovery_thread.join().unwrap();

        assert_eq!(
            verify_staged_preview(&project.0, &staging.0, &staged).unwrap(),
            staged
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            b"original disposable LMU"
        );
    }

    #[test]
    fn cancelled_stage_and_recovery_leave_the_project_and_bundle_untouched() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let original = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let cancelled = AtomicBool::new(true);

        let stage_error =
            stage_preview_cancellable(&project.0, &staging.0, &preview, &cancelled).unwrap_err();
        assert_eq!(stage_error.code, "operation_cancelled");
        assert!(fs::read_dir(&staging.0).unwrap().next().is_none());
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);

        let project_id = preview.project_id.trim_start_matches("sha256:");
        let bucket = staging.0.join(project_id);
        fs::create_dir(&bucket).unwrap();
        let transaction_id = "tx-000000000000000000000003";
        let transaction_dir = bucket.join(transaction_id);
        fs::create_dir(&transaction_dir).unwrap();
        let pending = manifest_from_preview(&preview, transaction_id, "preparing");
        fs::write(
            transaction_dir.join(PENDING_FILE),
            serde_json::to_vec(&pending).unwrap(),
        )
        .unwrap();

        let recovery_error =
            recover_staging_cancellable(&project.0, &staging.0, "unit-test", &cancelled)
                .unwrap_err();
        assert_eq!(recovery_error.code, "operation_cancelled");
        assert!(transaction_dir.exists());
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);
    }

    #[test]
    fn recovery_removes_only_marked_incomplete_staging_and_preserves_project() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let original = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let bucket = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"));
        fs::create_dir(&bucket).unwrap();
        let transaction_id = "tx-000000000000000000000001";
        let transaction_dir = bucket.join(transaction_id);
        fs::create_dir(&transaction_dir).unwrap();
        let pending = manifest_from_preview(&preview, transaction_id, "preparing");
        fs::write(
            transaction_dir.join(PENDING_FILE),
            serde_json::to_vec(&pending).unwrap(),
        )
        .unwrap();
        fs::write(transaction_dir.join(BEFORE_FILE), b"partial before copy").unwrap();

        let report = recover_staging(&project.0, &staging.0, "unit-test").unwrap();
        assert_eq!(report.removed_incomplete, [transaction_id]);
        assert!(report.retained_staged.is_empty());
        assert!(!transaction_dir.exists());
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);
    }

    #[test]
    fn recovery_retains_verified_bundle_and_clears_crash_marker() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let transaction_dir = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"))
            .join(&receipt.transaction_id);
        let pending = manifest_from_preview(&preview, &receipt.transaction_id, "preparing");
        fs::write(
            transaction_dir.join(PENDING_FILE),
            serde_json::to_vec(&pending).unwrap(),
        )
        .unwrap();

        let report = recover_staging(&project.0, &staging.0, "unit-test").unwrap();
        assert!(report.removed_incomplete.is_empty());
        assert_eq!(
            report.retained_staged.as_slice(),
            std::slice::from_ref(&receipt.transaction_id)
        );
        assert!(!transaction_dir.join(PENDING_FILE).exists());
        assert_eq!(
            verify_staged_preview(&project.0, &staging.0, &receipt,).unwrap(),
            receipt
        );
    }

    #[test]
    fn targeted_recovery_validates_context_before_removing_partial_approval_and_retains_stage() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let original = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let review = approval_review(&project, &receipt);
        let transaction_dir = bundle_directory(&staging, &receipt);
        let approval_temp = transaction_dir.join(APPROVAL_TEMP_FILE);
        fs::write(&approval_temp, b"interrupted partial approval").unwrap();

        let mut wrong_review = review.clone();
        wrong_review.after_sha256 = sha256(b"different reviewed output");
        let mismatch = recover_transaction_cancellable(
            &project.0,
            &staging.0,
            &wrong_review,
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert_eq!(mismatch.code, "approval_review_mismatch");
        assert!(approval_temp.exists());

        let recovered = recover_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(
            recovered.retained_staged.as_slice(),
            std::slice::from_ref(&receipt.transaction_id)
        );
        assert!(!approval_temp.exists());
        assert_eq!(
            verify_staged_preview(&project.0, &staging.0, &receipt).unwrap(),
            receipt
        );
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);
    }

    #[test]
    fn recovery_fails_closed_on_unknown_artifacts_and_invalid_markers() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let bucket = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"));
        fs::create_dir(&bucket).unwrap();
        let transaction_id = "tx-000000000000000000000002";
        let transaction_dir = bucket.join(transaction_id);
        fs::create_dir(&transaction_dir).unwrap();
        let pending = manifest_from_preview(&preview, transaction_id, "preparing");
        fs::write(
            transaction_dir.join(PENDING_FILE),
            serde_json::to_vec(&pending).unwrap(),
        )
        .unwrap();
        fs::write(transaction_dir.join("unrecognized.bin"), b"keep me").unwrap();

        let unknown = recover_staging(&project.0, &staging.0, "unit-test").unwrap_err();
        assert_eq!(unknown.code, "staging_path_invalid");
        assert!(transaction_dir.exists());

        fs::remove_file(transaction_dir.join("unrecognized.bin")).unwrap();
        let mut invalid_pending = pending;
        invalid_pending.project_id = format!("sha256:{}", "d".repeat(64));
        fs::write(
            transaction_dir.join(PENDING_FILE),
            serde_json::to_vec(&invalid_pending).unwrap(),
        )
        .unwrap();
        let invalid = recover_staging(&project.0, &staging.0, "unit-test").unwrap_err();
        assert_eq!(invalid.code, "staging_manifest_mismatch");
        assert!(transaction_dir.exists());
    }

    #[test]
    fn recovery_fails_closed_on_unknown_project_bucket_entries() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let original = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let bucket = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"));
        fs::create_dir(&bucket).unwrap();
        let unexpected = bucket.join("manual-notes.txt");
        fs::write(&unexpected, b"leave this alone").unwrap();

        let error = recover_staging(&project.0, &staging.0, "unit-test").unwrap_err();
        assert_eq!(error.code, "staging_path_invalid");
        assert_eq!(fs::read(&unexpected).unwrap(), b"leave this alone");
        assert_eq!(fs::read(project.0.join("Map0001.lmu")).unwrap(), original);
    }

    #[test]
    fn refuses_project_overlap_stale_source_and_tampered_artifacts() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let overlap = stage_preview(&project.0, &project.0, &preview).unwrap_err();
        assert_eq!(overlap.code, "staging_root_inside_project");

        fs::write(project.0.join("Map0001.lmu"), b"externally changed").unwrap();
        let stale = stage_preview(&project.0, &staging.0, &preview).unwrap_err();
        assert_eq!(stale.code, "source_revision_changed");
    }

    #[test]
    fn rejects_changes_to_other_project_files_since_preview() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        fs::write(project.0.join("RPG_RT.ldb"), b"changed database").unwrap();
        let stale = stage_preview(&project.0, &staging.0, &preview).unwrap_err();
        assert_eq!(stale.code, "project_revision_changed");
    }

    #[test]
    fn verification_rejects_changed_source_and_tampered_staging_bytes() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let transaction_dir = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"))
            .join(&receipt.transaction_id);
        fs::write(transaction_dir.join(AFTER_FILE), b"tampered").unwrap();
        let tampered = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap_err();
        assert_eq!(tampered.code, "staging_hash_mismatch");

        fs::write(transaction_dir.join(AFTER_FILE), &preview.planned_bytes).unwrap();
        fs::write(project.0.join("Map0001.lmu"), b"external edit").unwrap();
        let changed = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap_err();
        assert_eq!(changed.code, "source_revision_changed");
    }

    #[test]
    fn verification_rejects_coordinated_manifest_and_payload_tampering() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let transaction_dir = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"))
            .join(&receipt.transaction_id);
        let manifest_path = transaction_dir.join(MANIFEST_FILE);
        let mut manifest = read_manifest(&manifest_path, "staging_manifest_invalid").unwrap();
        let tampered_bytes = b"tampered planned LMU";
        manifest.after_sha256 = sha256(tampered_bytes);
        fs::write(transaction_dir.join(AFTER_FILE), tampered_bytes).unwrap();
        fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();

        let error = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap_err();
        assert_eq!(error.code, "staging_manifest_mismatch");
    }

    #[test]
    fn verification_rejects_manifest_operation_tampering() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let transaction_dir = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"))
            .join(&receipt.transaction_id);
        let manifest_path = transaction_dir.join(MANIFEST_FILE);
        let mut manifest = read_manifest(&manifest_path, "staging_manifest_invalid").unwrap();
        manifest.operation = serde_json::json!({"operation":"unauthorized"});
        fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();

        let error = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap_err();
        assert_eq!(error.code, "operation_unsupported_for_apply");
    }

    #[test]
    fn verification_rejects_changes_to_other_project_files() {
        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        fs::write(project.0.join("RPG_RT.lmt"), b"changed map tree").unwrap();
        let changed = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap_err();
        assert_eq!(changed.code, "project_revision_changed");
    }

    #[test]
    fn refuses_malformed_preview_paths_and_unbound_output_bytes() {
        let (project, staging, mut preview) = fixture(b"changed disposable LMU");
        preview.source_file = "../Map0001.lmu".to_string();
        let invalid_path = stage_preview(&project.0, &staging.0, &preview).unwrap_err();
        assert_eq!(invalid_path.code, "source_file_invalid");

        let (project, staging, mut preview) = fixture(b"changed disposable LMU");
        preview.planned_bytes = b"forged plan".to_vec();
        let forged = stage_preview(&project.0, &staging.0, &preview).unwrap_err();
        assert_eq!(forged.code, "planned_bytes_hash_mismatch");
    }

    #[test]
    fn typed_actor_name_transaction_stages_and_reads_back_exact_ldb_bytes() {
        let (project, staging, preview) = ldb_project();
        let original = fs::read(project.0.join("RPG_RT.ldb")).unwrap();

        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        assert_eq!(receipt.source_file, "RPG_RT.ldb");
        assert_eq!(
            receipt.operation["operation"],
            "database.actor_name.replace"
        );
        assert_eq!(receipt.before_sha256, sha256(&original));
        assert_eq!(receipt.after_sha256, sha256(&preview.planned_bytes));
        assert_eq!(fs::read(project.0.join("RPG_RT.ldb")).unwrap(), original);
        assert_eq!(
            verify_staged_preview(&project.0, &staging.0, &receipt).unwrap(),
            receipt
        );

        let tampered = preview
            .planned_bytes
            .iter()
            .map(|byte| byte ^ 1)
            .collect::<Vec<_>>();
        let error = validate_planned_operation_bytes(
            "RPG_RT.ldb",
            &preview.operation,
            &original,
            &tampered,
        )
        .unwrap_err();
        assert_eq!(error.code, "planned_operation_mismatch");
    }

    #[test]
    fn blank_actor_transaction_stages_only_recomputed_preserving_ldb_bytes() {
        let (project, staging, preview) = ldb_create_project();
        let original = fs::read(project.0.join("RPG_RT.ldb")).unwrap();

        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        assert_eq!(receipt.source_file, "RPG_RT.ldb");
        assert_eq!(receipt.operation["operation"], "database.actor.create");
        assert_eq!(receipt.operation["existing_actor_count"], 1);
        assert_eq!(receipt.operation["preservation_verified"], true);
        assert_eq!(receipt.operation["initial_level"], 3);
        assert_eq!(receipt.operation["final_level"], 45);
        assert_eq!(receipt.operation["character_graphic"]["name"], "Actor4");
        assert_eq!(receipt.operation["face_graphic"]["name"], "Actor2");
        assert_eq!(receipt.before_sha256, sha256(&original));
        assert_eq!(receipt.after_sha256, sha256(&preview.planned_bytes));
        assert_eq!(fs::read(project.0.join("RPG_RT.ldb")).unwrap(), original);
        assert_eq!(
            verify_staged_preview(&project.0, &staging.0, &receipt).unwrap(),
            receipt
        );

        let tampered = preview
            .planned_bytes
            .iter()
            .map(|byte| byte ^ 1)
            .collect::<Vec<_>>();
        let error = validate_planned_operation_bytes(
            "RPG_RT.ldb",
            &preview.operation,
            &original,
            &tampered,
        )
        .unwrap_err();
        assert_eq!(error.code, "planned_operation_mismatch");

        let (invalid_learning_project, invalid_learning_staging, mut invalid_learning) =
            ldb_create_project();
        invalid_learning.operation["skill_learnings"] = serde_json::json!([]);
        assert_eq!(
            stage_preview(
                &invalid_learning_project.0,
                &invalid_learning_staging.0,
                &invalid_learning
            )
            .unwrap_err()
            .code,
            "operation_invalid"
        );

        let (unordered_learning_project, unordered_learning_staging, mut unordered_learning) =
            ldb_create_project();
        unordered_learning.operation["skill_learnings"] = serde_json::json!([
            {"level": 5, "skill_id": 36},
            {"level": 1, "skill_id": 7}
        ]);
        assert_eq!(
            stage_preview(
                &unordered_learning_project.0,
                &unordered_learning_staging.0,
                &unordered_learning
            )
            .unwrap_err()
            .code,
            "operation_invalid"
        );

        for invalid_animation_id in [0, i32::MAX as u64 + 1] {
            let (invalid_animation_project, invalid_animation_staging, mut invalid_animation) =
                ldb_create_project();
            invalid_animation.operation["battler_animation_id"] =
                serde_json::json!(invalid_animation_id);
            assert_eq!(
                stage_preview(
                    &invalid_animation_project.0,
                    &invalid_animation_staging.0,
                    &invalid_animation
                )
                .unwrap_err()
                .code,
                "operation_invalid"
            );
        }

        let (invalid_levels_project, invalid_levels_staging, mut invalid_levels) =
            ldb_create_project();
        invalid_levels.operation["initial_level"] = serde_json::json!(50);
        invalid_levels.operation["final_level"] = serde_json::json!(49);
        assert_eq!(
            stage_preview(
                &invalid_levels_project.0,
                &invalid_levels_staging.0,
                &invalid_levels
            )
            .unwrap_err()
            .code,
            "operation_invalid"
        );

        let (invalid_count_project, invalid_count_staging, mut invalid_count) =
            ldb_create_project();
        invalid_count.operation["existing_actor_count"] = serde_json::json!(2);
        assert_eq!(
            stage_preview(
                &invalid_count_project.0,
                &invalid_count_staging.0,
                &invalid_count
            )
            .unwrap_err()
            .code,
            "planned_operation_mismatch"
        );

        let (invalid_proof_project, invalid_proof_staging, mut invalid_proof) =
            ldb_create_project();
        invalid_proof.operation["preservation_verified"] = serde_json::json!(false);
        assert_eq!(
            stage_preview(
                &invalid_proof_project.0,
                &invalid_proof_staging.0,
                &invalid_proof
            )
            .unwrap_err()
            .code,
            "operation_invalid"
        );

        for invalid_curve_value in [0, 10_000] {
            let (invalid_curve_project, invalid_curve_staging, mut invalid_curve) =
                ldb_create_project();
            let original = fs::read(invalid_curve_project.0.join("RPG_RT.ldb")).unwrap();
            invalid_curve.operation["parameter_curves"]["max_hp"][0] =
                serde_json::json!(invalid_curve_value);
            assert_eq!(
                stage_preview(
                    &invalid_curve_project.0,
                    &invalid_curve_staging.0,
                    &invalid_curve
                )
                .unwrap_err()
                .code,
                "operation_invalid"
            );
            assert_eq!(
                fs::read(invalid_curve_project.0.join("RPG_RT.ldb")).unwrap(),
                original
            );
            assert!(
                fs::read_dir(&invalid_curve_staging.0)
                    .unwrap()
                    .next()
                    .is_none()
            );
        }

        let (invalid_graphic_project, invalid_graphic_staging, mut invalid_graphic) =
            ldb_create_project();
        invalid_graphic.operation["character_graphic"]["name"] = serde_json::json!("../Actor4");
        assert_eq!(
            stage_preview(
                &invalid_graphic_project.0,
                &invalid_graphic_staging.0,
                &invalid_graphic
            )
            .unwrap_err()
            .code,
            "operation_invalid"
        );

        let (invalid_index_project, invalid_index_staging, mut invalid_index) =
            ldb_create_project();
        invalid_index.operation["face_graphic"]["index"] = serde_json::json!(9);
        assert_eq!(
            stage_preview(
                &invalid_index_project.0,
                &invalid_index_staging.0,
                &invalid_index
            )
            .unwrap_err()
            .code,
            "operation_invalid"
        );
    }

    #[test]
    fn blank_actor_transaction_applies_and_undoes_with_exact_ldb_bytes() {
        let (project, staging, preview) = ldb_create_project();
        let original_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let original_lmt = fs::read(project.0.join("RPG_RT.lmt")).unwrap();
        let original_map = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let review = approval_review(&project, &verified);
        let approval = record_human_approval(&project.0, &staging.0, &verified, &review).unwrap();

        let applied = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert_eq!(applied.before_sha256, sha256(&original_ldb));
        assert_eq!(applied.after_sha256, sha256(&preview.planned_bytes));
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            preview.planned_bytes
        );
        assert_eq!(
            fs::read(project.0.join("RPG_RT.lmt")).unwrap(),
            original_lmt
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            original_map
        );

        let undone = undo_applied_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(undone.restored_sha256, sha256(&original_ldb));
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            original_ldb
        );
        assert_eq!(
            fs::read(project.0.join("RPG_RT.lmt")).unwrap(),
            original_lmt
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            original_map
        );
    }

    #[test]
    #[cfg(unix)]
    fn blank_actor_interrupted_apply_reconciles_ldb_without_replay() {
        use std::os::unix::fs::MetadataExt;

        let (project, staging, preview) = ldb_create_project();
        let original_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let review = approval_review(&project, &verified);
        record_human_approval(&project.0, &staging.0, &verified, &review).unwrap();
        let bundle = bundle_directory(&staging, &staged);
        let target = project.0.join("RPG_RT.ldb");
        let temp = project
            .0
            .join(format!(".sgd-maker-{}.tmp", staged.transaction_id));

        let planned_revision = ProjectSession::open(&project.0)
            .unwrap()
            .revision_after_authorized_lcf_file_replacement("RPG_RT.ldb", &preview.planned_bytes)
            .unwrap();

        // Simulate a process interruption after journal update, before the atomic rename.
        let mut journal = read_journal(&bundle).unwrap();
        journal.state = "applying".to_owned();
        journal.planned_applied_revision = Some(planned_revision.clone());
        write_journal(&bundle, &journal).unwrap();
        fs::write(&temp, b"partial LDB temporary file").unwrap();

        let recovered = recover_staging(&project.0, &staging.0, "unit-test").unwrap();
        assert!(recovered.recovered_applications.is_empty());
        assert_eq!(read_journal(&bundle).unwrap().state, "approved");
        assert!(!temp.exists());
        assert_eq!(fs::read(&target).unwrap(), original_ldb);

        // Leave the journal at the crash state after the real atomic replacement.
        let mut journal = read_journal(&bundle).unwrap();
        journal.state = "applying".to_owned();
        journal.applied_revision = None;
        journal.planned_applied_revision = Some(planned_revision);
        write_journal(&bundle, &journal).unwrap();
        atomic_replace_project_file(
            &project.0,
            &target,
            &preview.planned_bytes,
            &staged.transaction_id,
        )
        .unwrap();
        let replaced_inode = fs::metadata(&target).unwrap().ino();

        let recovered = recover_staging(&project.0, &staging.0, "unit-test").unwrap();
        assert_eq!(recovered.recovered_applications, [staged.transaction_id]);
        assert_eq!(read_journal(&bundle).unwrap().state, "applied");
        assert_eq!(fs::read(&target).unwrap(), preview.planned_bytes);
        assert_eq!(fs::metadata(&target).unwrap().ino(), replaced_inode);
        assert_eq!(
            read_journal(&bundle).unwrap().applied_revision,
            Some(
                ProjectSession::open(&project.0)
                    .unwrap()
                    .project_revision()
                    .to_owned()
            )
        );
    }

    #[test]
    fn blank_actor_undo_rejects_tampered_backup_without_mutating_applied_project() {
        let (project, staging, preview) = ldb_create_project();
        let original_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let review = approval_review(&project, &verified);
        let approval = record_human_approval(&project.0, &staging.0, &verified, &review).unwrap();
        let applied = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(applied.state, "applied");

        let bundle = bundle_directory(&staging, &staged);
        fs::write(bundle.join(BEFORE_FILE), b"tampered backup").unwrap();

        let error = undo_applied_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap_err();

        assert_eq!(error.code, "staging_hash_mismatch");
        assert_eq!(
            sha256(&fs::read(project.0.join("RPG_RT.ldb")).unwrap()),
            staged.after_sha256
        );
        assert_ne!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            original_ldb
        );
        assert_eq!(read_journal(&bundle).unwrap().state, "applied");
    }

    #[test]
    fn concurrent_blank_actor_transactions_cannot_apply_the_same_next_actor_id() {
        let (project, staging, preview) = ldb_create_project();
        let competing_preview = actor_create_preview(&project);
        let first_stage = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let competing_stage = stage_preview(&project.0, &staging.0, &competing_preview).unwrap();
        assert_ne!(first_stage.transaction_id, competing_stage.transaction_id);

        let first_verified = verify_staged_preview(&project.0, &staging.0, &first_stage).unwrap();
        let first_review = approval_review(&project, &first_verified);
        let first_approval =
            record_human_approval(&project.0, &staging.0, &first_verified, &first_review).unwrap();
        let competing_verified =
            verify_staged_preview(&project.0, &staging.0, &competing_stage).unwrap();
        let competing_review = approval_review(&project, &competing_verified);
        let competing_approval = record_human_approval(
            &project.0,
            &staging.0,
            &competing_verified,
            &competing_review,
        )
        .unwrap();

        let project_root = project.0.clone();
        let staging_root = staging.0.clone();
        let first_transaction_id = first_stage.transaction_id.clone();
        let first_approval_sha256 = first_approval.approval_sha256.clone();
        let first = std::thread::spawn(move || {
            apply_staged_preview_with_editor_check(
                &project_root,
                &staging_root,
                &project_root,
                &first_transaction_id,
                &first_approval_sha256,
                "unit-test",
                || Ok(()),
            )
        });

        let project_root = project.0.clone();
        let staging_root = staging.0.clone();
        let competing_transaction_id = competing_stage.transaction_id.clone();
        let competing_approval_sha256 = competing_approval.approval_sha256.clone();
        let competing = std::thread::spawn(move || {
            apply_staged_preview_with_editor_check(
                &project_root,
                &staging_root,
                &project_root,
                &competing_transaction_id,
                &competing_approval_sha256,
                "unit-test",
                || Ok(()),
            )
        });

        let results = [first.join().unwrap(), competing.join().unwrap()];
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        let rejected = results
            .iter()
            .find_map(|result| result.as_ref().err())
            .expect("one competing transaction must be rejected");
        assert_eq!(rejected.code, "source_revision_changed");

        let current_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        assert_eq!(current_ldb, preview.planned_bytes);
        let first_journal = read_journal(&bundle_directory(&staging, &first_stage)).unwrap();
        let competing_journal =
            read_journal(&bundle_directory(&staging, &competing_stage)).unwrap();
        assert_ne!(first_journal.state, competing_journal.state);
        assert!(matches!(
            (
                first_journal.state.as_str(),
                competing_journal.state.as_str()
            ),
            ("applied", "approved") | ("approved", "applied")
        ));
    }

    #[test]
    fn typed_actor_name_transaction_applies_and_undoes_with_exact_project_revision() {
        let (project, staging, preview) = ldb_project();
        let original_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let original_lmt = fs::read(project.0.join("RPG_RT.lmt")).unwrap();
        let original_map = fs::read(project.0.join("Map0001.lmu")).unwrap();
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let review = approval_review(&project, &verified);
        let approval = record_human_approval(&project.0, &staging.0, &verified, &review).unwrap();

        let applied = apply_staged_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert_eq!(applied.before_sha256, sha256(&original_ldb));
        assert_eq!(applied.after_sha256, sha256(&preview.planned_bytes));
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            preview.planned_bytes
        );
        assert_eq!(
            fs::read(project.0.join("RPG_RT.lmt")).unwrap(),
            original_lmt
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            original_map
        );

        let undone = undo_applied_preview_with_editor_check(
            &project.0,
            &staging.0,
            &project.0,
            &staged.transaction_id,
            &approval.approval_sha256,
            "unit-test",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(undone.restored_sha256, sha256(&original_ldb));
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            original_ldb
        );
        assert_eq!(
            fs::read(project.0.join("RPG_RT.lmt")).unwrap(),
            original_lmt
        );
        assert_eq!(
            fs::read(project.0.join("Map0001.lmu")).unwrap(),
            original_map
        );
    }

    #[test]
    fn actor_name_transaction_rejects_unbound_paths_encoding_and_missing_evidence() {
        let (project, staging, mut preview) = ldb_project();
        preview.source_file = "Map0001.lmu".to_owned();
        assert_eq!(
            stage_preview(&project.0, &staging.0, &preview)
                .unwrap_err()
                .code,
            "source_operation_mismatch"
        );

        let (_, _, mut preview) = ldb_project();
        preview.operation["encoding"] = serde_json::json!("shift_jis");
        assert_eq!(
            stage_preview(&project.0, &staging.0, &preview)
                .unwrap_err()
                .code,
            "operation_invalid"
        );

        let (_, _, mut preview) = ldb_project();
        preview
            .operation
            .as_object_mut()
            .unwrap()
            .remove("encoding_serialization");
        assert_eq!(
            stage_preview(&project.0, &staging.0, &preview)
                .unwrap_err()
                .code,
            "encoding_serialization_proof_missing"
        );
        assert!(!staging.0.join(&preview.project_id[7..]).exists());

        let (project, staging, mut preview) = ldb_project();
        preview.operation["encoding_serialization"]["source"] = serde_json::json!("rpg_rt_ini");
        preview.operation["encoding_serialization"]["evidence_sha256"] = serde_json::Value::Null;
        preview.operation["encoding_serialization"]["validation"] =
            serde_json::json!("rpg_rt_ini_declared_and_matched");
        preview.operation["encoding_validation"] =
            serde_json::json!("rpg_rt_ini_declared_and_matched");
        assert_eq!(
            stage_preview(&project.0, &staging.0, &preview)
                .unwrap_err()
                .code,
            "encoding_serialization_proof_invalid"
        );
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinked_project_staging_and_transaction_paths() {
        use std::os::unix::fs::symlink;

        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let outside = TempDir::new("outside");

        let source = project.0.join("Map0001.lmu");
        fs::remove_file(&source).unwrap();
        fs::write(outside.0.join("Map0001.lmu"), b"outside source").unwrap();
        symlink(outside.0.join("Map0001.lmu"), &source).unwrap();
        let symlinked_source = stage_preview(&project.0, &staging.0, &preview).unwrap_err();
        assert_eq!(symlinked_source.code, "source_file_invalid");

        let (project, staging, preview) = fixture(b"changed disposable LMU");
        let staging_link = staging.0.with_extension("link");
        symlink(&staging.0, &staging_link).unwrap();
        let symlinked_root = stage_preview(&project.0, &staging_link, &preview).unwrap_err();
        assert_eq!(symlinked_root.code, "staging_root_invalid");

        let receipt = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let bucket = staging
            .0
            .join(preview.project_id.trim_start_matches("sha256:"));
        let parked_bucket = staging.0.join("parked-bucket");
        fs::rename(&bucket, &parked_bucket).unwrap();
        symlink(&parked_bucket, &bucket).unwrap();
        let symlinked_bucket = verify_staged_preview(&project.0, &staging.0, &receipt).unwrap_err();
        assert_eq!(symlinked_bucket.code, "staging_path_invalid");
    }

    fn skill_create_project() -> (TempDir, TempDir, ChangePreview) {
        let project = TempDir::new("skill-create-project");
        let staging = TempDir::new("skill-create-staging");
        let mut ldb = ldb_fixture(1, b"Brian");
        ldb.pop();
        let mut skill_1 = Vec::new();
        skill_1.extend([0x01, 0x05]);
        skill_1.extend_from_slice(b"Slash");
        skill_1.extend([0x08, 0x01, 0x00]);
        skill_1.extend([0x0c, 0x01, 0x00]);
        skill_1.extend([0x0e, 0x01, 0x01]);
        skill_1.extend([0x1f, 0x01, 0x01]);
        skill_1.push(0x00);
        let mut skills = vec![0x01, 0x01];
        skills.extend(skill_1);
        ldb.push(0x0c);
        ldb.push(skills.len() as u8);
        ldb.extend(skills);
        ldb.push(0x00);

        fs::write(project.0.join("RPG_RT.ldb"), &ldb).unwrap();
        fs::write(project.0.join("RPG_RT.lmt"), b"disposable map tree").unwrap();
        fs::write(project.0.join("Map0001.lmu"), b"disposable map").unwrap();

        let skill = sgd_maker_project_core::lcf_lossless::NewDatabaseSkill {
            id: 2,
            name: "Flame Strike",
            description: "Fire damage",
            using_message1: "casts Flame Strike!",
            using_message2: "",
            failure_message: 0,
            skill_type: 0,
            sp_type: 0,
            sp_percent: 0,
            sp_cost: 4,
            scope: 0,
            switch_id: 1,
            animation_id: 1,
            occasion_field: false,
            occasion_battle: true,
            physical_rate: 0,
            magical_rate: 4,
            variance: 4,
            power: 40,
            hit: 100,
            affect_hp: true,
            affect_sp: false,
            affect_attack: false,
            affect_defense: false,
            affect_spirit: false,
            affect_agility: false,
            absorb_damage: false,
            ignore_defense: false,
            state_effects: Vec::new(),
            attribute_effects: Vec::new(),
            battler_animation_id: None,
        };
        let planned_bytes =
            sgd_maker_project_core::lcf_lossless::append_database_skill(&ldb, &skill).unwrap();
        let mut preview = actor_create_preview(&project);
        preview.source_file = "RPG_RT.ldb".to_owned();
        preview.project_revision = sgd_maker_project_core::ProjectSession::open(&project.0)
            .unwrap()
            .project_revision()
            .to_owned();
        preview.before_sha256 = sha256(&ldb);
        preview.after_sha256 = sha256(&planned_bytes);
        preview.planned_bytes = planned_bytes;
        preview.operation = serde_json::json!({
            "operation": "database.skill.create",
            "new_skill_id": 2,
            "name": "Flame Strike",
            "description": "Fire damage",
            "using_message1": "casts Flame Strike!",
            "using_message2": "",
            "failure_message": 0,
            "skill_type": 0,
            "sp_type": 0,
            "sp_percent": 0,
            "sp_cost": 4,
            "scope": 0,
            "switch_id": 1,
            "animation_id": 1,
            "occasion_field": false,
            "occasion_battle": true,
            "physical_rate": 0,
            "magical_rate": 4,
            "variance": 4,
            "power": 40,
            "hit": 100,
            "affect_hp": true,
            "affect_sp": false,
            "affect_attack": false,
            "affect_defense": false,
            "affect_spirit": false,
            "affect_agility": false,
            "absorb_damage": false,
            "ignore_defense": false,
            "encoding": "ascii",
            "default_profile": "rpgmaker2003-steam-1.1.2.1-skill-v1",
            "existing_skill_count": 1,
            "preservation_verified": true,
        });
        (project, staging, preview)
    }

    #[test]
    fn skill_create_qa_automatic_applies_recovers_and_undoes_and_rejects_tampering() {
        let (project, staging, preview) = skill_create_project();
        let original_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();

        let (project2, staging2, mut tampered_preview) = skill_create_project();
        tampered_preview.planned_bytes.push(0x99);
        tampered_preview.after_sha256 = sha256(&tampered_preview.planned_bytes);
        assert_eq!(
            stage_preview(&project2.0, &staging2.0, &tampered_preview)
                .unwrap_err()
                .code,
            "planned_operation_mismatch"
        );

        let mut review = approval_review(&project, &verified);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let auth =
            record_qa_automatic_authorization(&project.0, &staging.0, &verified, &review).unwrap();
        assert_eq!(auth.authorization_mode, "qa_automatic");

        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &verified,
            &review,
            &auth.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            preview.planned_bytes
        );

        let mut dirty = preview.planned_bytes.clone();
        dirty.push(0x00);
        fs::write(project.0.join("RPG_RT.ldb"), &dirty).unwrap();
        assert!(
            undo_qa_automatic_preview(
                &project.0,
                &staging.0,
                &project.0,
                &review,
                &auth.authorization_sha256,
                &applied.applied_revision,
                &review.connection_name,
            )
            .is_err()
        );
        fs::write(project.0.join("RPG_RT.ldb"), &preview.planned_bytes).unwrap();

        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &auth.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            original_ldb
        );
    }

    #[test]
    fn r10_07_5a_backward_compatible_journal_5ec3792_recovers_and_undoes() {
        let (project, staging, preview) = skill_create_project();
        let original_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let mut review = approval_review(&project, &verified);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let auth =
            record_qa_automatic_authorization(&project.0, &staging.0, &verified, &review).unwrap();
        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &verified,
            &review,
            &auth.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.state, "applied");

        let recovery = recover_qa_automatic_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert!(recovery.retained_staged.contains(&staged.transaction_id));
        assert!(!recovery.project_files_modified);

        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &auth.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            original_ldb
        );
    }

    #[test]
    fn state_create_recompute_collision_stale_staging_and_recovery() {
        let (project, staging, mut preview) = skill_create_project();
        let mut ldb = b"\x0bLcfDataBase".to_vec();
        let mut s1 = vec![0x01, 0x01, 0x05];
        s1.extend(b"Death");
        s1.push(0x00);
        let mut states_payload = vec![0x01];
        states_payload.extend(s1);
        ldb.push(0x12);
        ldb.push(states_payload.len() as u8);
        ldb.extend(states_payload);
        ldb.push(0x00);
        fs::write(project.0.join("RPG_RT.ldb"), &ldb).unwrap();

        let state = sgd_maker_project_core::lcf_lossless::NewDatabaseState {
            id: 2,
            name: b"Bleed",
            state_type: 0,
            color: 5,
            priority: 65,
            restriction: 0,
            a_rate: 100,
            b_rate: 80,
            c_rate: 60,
            d_rate: 30,
            e_rate: 0,
            hold_turn: 3,
            auto_release_prob: 0,
            release_by_damage: 0,
            affect_type: 0,
            affect_attack: false,
            affect_defense: true,
            affect_spirit: false,
            affect_agility: false,
            reduce_hit_ratio: 100,
            avoid_attacks: false,
            reflect_magic: false,
            cursed: false,
            battler_animation_id: 100,
            restrict_skill: false,
            restrict_skill_level: 0,
            restrict_magic: false,
            restrict_magic_level: 0,
            hp_change_type: 0,
            sp_change_type: 2,
            message_actor: b" is bleeding!",
            message_enemy: b"",
            message_already: b"",
            message_affected: b"",
            message_recovery: b"",
            hp_change_max: 0,
            hp_change_val: 15,
            hp_change_map_steps: 0,
            hp_change_map_val: 0,
            sp_change_max: 0,
            sp_change_val: 0,
            sp_change_map_steps: 0,
            sp_change_map_val: 0,
        };
        let planned =
            sgd_maker_project_core::lcf_lossless::append_database_state(&ldb, &state).unwrap();
        preview.source_file = "RPG_RT.ldb".to_owned();
        preview.project_revision = sgd_maker_project_core::ProjectSession::open(&project.0)
            .unwrap()
            .project_revision()
            .to_owned();
        preview.before_sha256 = sha256(&ldb);
        preview.after_sha256 = sha256(&planned);
        preview.planned_bytes = planned;
        preview.operation = serde_json::json!({
            "operation": "database.state.create",
            "new_state_id": 2,
            "name": "Bleed",
            "encoding": "ascii",
            "default_profile": "rpgmaker2003-steam-1.1.2.1-state-v1",
            "existing_state_count": 1,
            "preservation_verified": true,
            "state_type": 0,
            "color": 5,
            "priority": 65,
            "hold_turn": 3,
            "affect_defense": true,
            "hp_change_type": 0,
            "hp_change_val": 15,
            "sp_change_type": 2,
            "message_actor": " is bleeding!"
        });
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let mut review = approval_review(&project, &verified);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let auth =
            record_qa_automatic_authorization(&project.0, &staging.0, &verified, &review).unwrap();
        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &verified,
            &review,
            &auth.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        // Stale staging / revision mismatch must be rejected
        assert!(
            apply_qa_automatic_preview(
                &project.0,
                &staging.0,
                &project.0,
                &verified,
                &review,
                &auth.authorization_sha256,
            )
            .is_err()
        );
        let rec = recover_qa_automatic_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert!(!rec.project_files_modified);
        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &auth.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(fs::read(project.0.join("RPG_RT.ldb")).unwrap(), ldb);
    }

    #[test]
    fn attribute_create_recompute_stale_staging_and_recovery() {
        let (project, staging, mut preview) = skill_create_project();
        let mut ldb = b"\x0bLcfDataBase".to_vec();
        let mut a1 = vec![0x01, 0x01, 0x05];
        a1.extend(b"Sword");
        a1.push(0x00);
        let mut attrs_payload = vec![0x01];
        attrs_payload.extend(a1);
        ldb.push(0x11);
        ldb.push(attrs_payload.len() as u8);
        ldb.extend(attrs_payload);
        ldb.push(0x00);
        fs::write(project.0.join("RPG_RT.ldb"), &ldb).unwrap();

        let new_attr = sgd_maker_project_core::lcf_lossless::NewDatabaseAttribute {
            id: 2,
            name: b"Arcane",
            attribute_type: 1,
            a_rate: 250,
            b_rate: 175,
            c_rate: 120,
            d_rate: 60,
            e_rate: 10,
        };
        let planned =
            sgd_maker_project_core::lcf_lossless::append_database_attribute(&ldb, &new_attr)
                .unwrap();
        preview.source_file = "RPG_RT.ldb".to_owned();
        preview.project_revision = sgd_maker_project_core::ProjectSession::open(&project.0)
            .unwrap()
            .project_revision()
            .to_owned();
        preview.before_sha256 = sha256(&ldb);
        preview.after_sha256 = sha256(&planned);
        preview.planned_bytes = planned;
        preview.operation = serde_json::json!({
            "operation": "database.attribute.create",
            "new_attribute_id": 2,
            "name": "Arcane",
            "encoding": "ascii",
            "attribute_type": "magical",
            "a_rate": 250,
            "b_rate": 175,
            "c_rate": 120,
            "d_rate": 60,
            "e_rate": 10,
            "default_profile": "rpgmaker2003-steam-1.1.2.1-attribute-v1",
            "existing_attribute_count": 1,
            "preservation_verified": true
        });
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let mut review = approval_review(&project, &verified);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let auth =
            record_qa_automatic_authorization(&project.0, &staging.0, &verified, &review).unwrap();
        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &verified,
            &review,
            &auth.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert!(
            apply_qa_automatic_preview(
                &project.0,
                &staging.0,
                &project.0,
                &verified,
                &review,
                &auth.authorization_sha256,
            )
            .is_err()
        );
        let rec = recover_qa_automatic_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert!(!rec.project_files_modified);
        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &auth.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(fs::read(project.0.join("RPG_RT.ldb")).unwrap(), ldb);
    }

    #[test]
    fn class_create_qa_transaction_stages_applies_recovers_and_undoes_exact_ldb() {
        let (project, staging, mut preview) = skill_create_project();
        let mut original_ldb = fs::read(project.0.join("RPG_RT.ldb")).unwrap();
        // Add an empty native classes array to this tiny database fixture.
        let terminator = original_ldb.pop().unwrap();
        original_ldb.extend([0x1e, 0x01, 0x00, terminator]);
        fs::write(project.0.join("RPG_RT.ldb"), &original_ldb).unwrap();
        let curves = sgd_maker_project_core::lcf_lossless::ActorParameterCurves {
            max_hp: vec![100; 99],
            max_sp: vec![0; 99],
            attack: vec![20; 99],
            defense: vec![20; 99],
            spirit: vec![30; 99],
            agility: vec![40; 99],
        };
        let learnings = [sgd_maker_project_core::lcf_lossless::ActorSkillLearning {
            level: 5,
            skill_id: 1,
        }];
        let class = sgd_maker_project_core::lcf_lossless::NewDatabaseClass {
            id: 1,
            name: b"ScoutQA",
            two_weapon: false,
            lock_equipment: false,
            auto_battle: false,
            super_guard: true,
            parameter_curves: &curves,
            exp_base: 1,
            exp_inflation: 677,
            exp_correction: -5,
            battler_animation_id: None,
            skill_learnings: &learnings,
            state_ranks: &[2],
            attribute_ranks: &[1],
            battle_commands: sgd_maker_project_core::lcf_lossless::CLASS_DEFAULT_BATTLE_COMMANDS,
        };
        let planned =
            sgd_maker_project_core::lcf_lossless::append_database_class(&original_ldb, &class)
                .unwrap();
        preview.source_file = "RPG_RT.ldb".to_owned();
        preview.project_revision = ProjectSession::open(&project.0)
            .unwrap()
            .project_revision()
            .to_owned();
        preview.before_sha256 = sha256(&original_ldb);
        preview.after_sha256 = sha256(&planned);
        preview.planned_bytes = planned;
        preview.operation = serde_json::json!({
            "operation": "database.class.create",
            "new_class_id": 1,
            "name": "ScoutQA",
            "encoding": "ascii",
            "two_weapon": false,
            "lock_equipment": false,
            "auto_battle": false,
            "super_guard": true,
            "parameter_curves": {
                "max_hp": vec![100; 99], "max_sp": vec![0; 99], "attack": vec![20; 99],
                "defense": vec![20; 99], "spirit": vec![30; 99], "agility": vec![40; 99]
            },
            "exp_base": 1,
            "exp_inflation": 677,
            "exp_correction": -5,
            "skill_learnings": [{"level": 5, "skill_id": 1}],
            "state_ranks": [2],
            "attribute_ranks": [1],
            "battle_commands": [1, 3, 4, 5, 0, -1, 0],
            "default_profile": "rpgmaker2003-steam-1.1.2.1-class-v1",
            "existing_class_count": 0,
            "preservation_verified": true
        });
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let mut review = approval_review(&project, &verified);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let auth =
            record_qa_automatic_authorization(&project.0, &staging.0, &verified, &review).unwrap();
        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &verified,
            &review,
            &auth.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert_eq!(
            sgd_maker_project_core::lcf_lossless::database_class_record_count(
                &fs::read(project.0.join("RPG_RT.ldb")).unwrap()
            )
            .unwrap(),
            1
        );
        let recovery = recover_qa_automatic_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert!(!recovery.project_files_modified);
        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &auth.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(
            fs::read(project.0.join("RPG_RT.ldb")).unwrap(),
            original_ldb
        );
    }

    #[test]
    fn enemy_create_recompute_stale_staging_and_recovery() {
        let (project, staging, mut preview) = skill_create_project();
        let mut ldb = b"\x0bLcfDataBase".to_vec();
        let mut e1 = vec![0x01, 0x05];
        e1.extend(b"Slime");
        e1.push(0x00);
        let mut enemies_payload = vec![0x01, 0x01];
        enemies_payload.extend(e1);
        ldb.push(0x0e);
        ldb.push(enemies_payload.len() as u8);
        ldb.extend(enemies_payload);
        ldb.push(0x00);
        fs::write(project.0.join("RPG_RT.ldb"), &ldb).unwrap();

        let actions = [
            sgd_maker_project_core::lcf_lossless::NewDatabaseEnemyAction {
                kind: 1,
                basic: 0,
                skill_id: 1,
                enemy_id: 1,
                condition_type: 0,
                condition_param1: 0,
                condition_param2: 0,
                switch_id: 1,
                switch_on: false,
                switch_on_id: 1,
                switch_off: false,
                switch_off_id: 1,
                rating: 60,
            },
        ];
        let new_enemy = sgd_maker_project_core::lcf_lossless::NewDatabaseEnemy {
            id: 2,
            name: b"DrakeQA",
            battler_name: b"Dragon1",
            battler_hue: 30,
            max_hp: 240,
            max_sp: 40,
            attack: 35,
            defense: 22,
            spirit: 30,
            agility: 25,
            transparent: false,
            exp: 90,
            gold: 60,
            drop_id: 0,
            drop_prob: 100,
            critical_hit: true,
            critical_hit_chance: 20,
            miss: false,
            levitate: true,
            state_ranks: &[1, 2],
            attribute_ranks: &[0, 2],
            actions: &actions,
        };
        let planned =
            sgd_maker_project_core::lcf_lossless::append_database_enemy(&ldb, &new_enemy).unwrap();
        preview.source_file = "RPG_RT.ldb".to_owned();
        preview.project_revision = sgd_maker_project_core::ProjectSession::open(&project.0)
            .unwrap()
            .project_revision()
            .to_owned();
        preview.before_sha256 = sha256(&ldb);
        preview.after_sha256 = sha256(&planned);
        preview.planned_bytes = planned;
        preview.operation = serde_json::json!({
            "operation": "database.enemy.create",
            "new_enemy_id": 2,
            "name": "DrakeQA",
            "encoding": "ascii",
            "battler_name": "Dragon1",
            "battler_hue": 30,
            "max_hp": 240,
            "max_sp": 40,
            "attack": 35,
            "defense": 22,
            "spirit": 30,
            "agility": 25,
            "transparent": false,
            "exp": 90,
            "gold": 60,
            "drop_id": 0,
            "drop_prob": 100,
            "critical_hit": true,
            "critical_hit_chance": 20,
            "miss": false,
            "levitate": true,
            "state_ranks": [1, 2],
            "attribute_ranks": [0, 2],
            "actions": [
                {
                    "kind": 1,
                    "basic": 0,
                    "skill_id": 1,
                    "enemy_id": 1,
                    "condition_type": 0,
                    "condition_param1": 0,
                    "condition_param2": 0,
                    "switch_id": 1,
                    "switch_on": false,
                    "switch_on_id": 1,
                    "switch_off": false,
                    "switch_off_id": 1,
                    "rating": 60
                }
            ],
            "default_profile": "rpgmaker2003-steam-1.1.2.1-enemy-v1",
            "existing_enemy_count": 1,
            "preservation_verified": true
        });
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let mut review = approval_review(&project, &verified);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let auth =
            record_qa_automatic_authorization(&project.0, &staging.0, &verified, &review).unwrap();
        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &verified,
            &review,
            &auth.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert!(
            apply_qa_automatic_preview(
                &project.0,
                &staging.0,
                &project.0,
                &verified,
                &review,
                &auth.authorization_sha256,
            )
            .is_err()
        );
        let rec = recover_qa_automatic_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert!(!rec.project_files_modified);
        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &auth.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(fs::read(project.0.join("RPG_RT.ldb")).unwrap(), ldb);
    }

    #[test]
    fn troop_create_recompute_stale_staging_and_recovery() {
        let (project, staging, mut preview) = skill_create_project();
        let mut ldb = b"\x0bLcfDataBase".to_vec();
        let mut t1 = vec![0x01, 0x05];
        t1.extend(b"Test1");
        t1.push(0x00);
        let mut troops_payload = vec![0x01, 0x01];
        troops_payload.extend(t1);
        ldb.push(0x0f);
        ldb.push(troops_payload.len() as u8);
        ldb.extend(troops_payload);
        ldb.push(0x00);
        fs::write(project.0.join("RPG_RT.ldb"), &ldb).unwrap();

        let members = [
            sgd_maker_project_core::lcf_lossless::NewDatabaseTroopMember {
                enemy_id: 1,
                x: 120,
                y: 100,
                invisible: false,
            },
        ];
        let pages = [sgd_maker_project_core::lcf_lossless::NewDatabaseTroopPage {
            condition: sgd_maker_project_core::lcf_lossless::NewDatabaseTroopPageCondition {
                turn: true,
                turn_a: 1,
                ..Default::default()
            },
            commands: vec![
                sgd_maker_project_core::lcf_lossless::NewDatabaseTroopCommand::ShowMessage {
                    lines: vec![b"Ambush!".to_vec()],
                },
            ],
        }];
        let new_troop = sgd_maker_project_core::lcf_lossless::NewDatabaseTroop {
            id: 2,
            name: b"TroopQA",
            members: &members,
            auto_alignment: false,
            terrain_set: &[true, false],
            appear_randomly: false,
            pages: &pages,
        };
        let planned =
            sgd_maker_project_core::lcf_lossless::append_database_troop(&ldb, &new_troop).unwrap();
        preview.source_file = "RPG_RT.ldb".to_owned();
        preview.project_revision = sgd_maker_project_core::ProjectSession::open(&project.0)
            .unwrap()
            .project_revision()
            .to_owned();
        preview.before_sha256 = sha256(&ldb);
        preview.after_sha256 = sha256(&planned);
        preview.planned_bytes = planned;
        preview.operation = serde_json::json!({
            "operation": "database.troop.create",
            "new_troop_id": 2,
            "name": "TroopQA",
            "encoding": "ascii",
            "members": [{"enemy_id": 1, "x": 120, "y": 100, "invisible": false}],
            "auto_alignment": false,
            "terrain_set": [true, false],
            "appear_randomly": false,
            "pages": [
                {
                    "condition": {"turn": true, "turn_a": 1},
                    "commands": [{"kind": "show_message", "lines": ["Ambush!"]}]
                }
            ],
            "default_profile": "rpgmaker2003-steam-1.1.2.1-troop-v1",
            "existing_troop_count": 1,
            "preservation_verified": true
        });
        let staged = stage_preview(&project.0, &staging.0, &preview).unwrap();
        let verified = verify_staged_preview(&project.0, &staging.0, &staged).unwrap();
        let mut review = approval_review(&project, &verified);
        review.connection_name = "sgd-maker-r03-qa".to_owned();
        let auth =
            record_qa_automatic_authorization(&project.0, &staging.0, &verified, &review).unwrap();
        let applied = apply_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &verified,
            &review,
            &auth.authorization_sha256,
        )
        .unwrap();
        assert_eq!(applied.state, "applied");
        assert!(
            apply_qa_automatic_preview(
                &project.0,
                &staging.0,
                &project.0,
                &verified,
                &review,
                &auth.authorization_sha256,
            )
            .is_err()
        );
        let rec = recover_qa_automatic_transaction_cancellable(
            &project.0,
            &staging.0,
            &review,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert!(!rec.project_files_modified);
        let undone = undo_qa_automatic_preview(
            &project.0,
            &staging.0,
            &project.0,
            &review,
            &auth.authorization_sha256,
            &applied.applied_revision,
            &review.connection_name,
        )
        .unwrap();
        assert_eq!(undone.state, "undone");
        assert_eq!(fs::read(project.0.join("RPG_RT.ldb")).unwrap(), ldb);
    }
}
