//! Staging and journaled application for reviewed ChangeSet previews.
//!
//! Project writes are available only to an MCP process explicitly configured with
//! `--write-root` equal to its single authorized disposable project. Human approval
//! remains the default; the separate QA-automatic contract is available only when
//! the MCP process explicitly enables and validates its disposable QA scope.

use serde::{Deserialize, Serialize};
use sgd_maker_project_core::ProjectSession;
use sgd_maker_project_core::change_set::ChangePreview;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const MANIFEST_VERSION: &str = "1.0";
const MAX_STAGED_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ENCODING_LINEAGE_TRANSACTIONS: usize = 256;
const MAX_STAGING_BUCKET_ENTRIES: usize = 4096;
const BEFORE_FILE: &str = "before.lmu";
const AFTER_FILE: &str = "after.lmu";
const MANIFEST_FILE: &str = "manifest.json";
const APPROVAL_FILE: &str = "approval.json";
const APPROVAL_TEMP_FILE: &str = ".approval.tmp";
const QA_AUTHORIZATION_FILE: &str = "qa_authorization.json";
const QA_AUTHORIZATION_TEMP_FILE: &str = ".qa_authorization.tmp";
const QA_AUTOMATIC_CONNECTION: &str = "sgd-maker-r03-qa";
const JOURNAL_FILE: &str = "journal.json";
const JOURNAL_TEMP_FILE: &str = ".journal.tmp";
const PENDING_FILE: &str = ".pending.json";
const COORDINATION_LOCK_FILE: &str = ".coordination.lock";
static NEXT_TRANSACTION: AtomicU64 = AtomicU64::new(0);
static PROCESS_STAGING_LOCK: Mutex<()> = Mutex::new(());

#[cfg(any(test, feature = "process-test-hooks"))]
fn process_test_checkpoint(name: &str) {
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

struct BucketLock {
    _file: File,
    _process_guard: MutexGuard<'static, ()>,
}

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

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StagingManifest {
    manifest_version: String,
    transaction_id: String,
    project_id: String,
    project_revision: String,
    proposal_sha256: String,
    source_file: String,
    before_sha256: String,
    after_sha256: String,
    state: String,
    operation: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TransactionJournal {
    journal_version: String,
    transaction_id: String,
    project_id: String,
    project_revision: String,
    proposal_sha256: String,
    operation: serde_json::Value,
    source_file: String,
    before_sha256: String,
    after_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval_sha256: Option<String>,
    #[serde(default)]
    authorization_mode: String,
    #[serde(default)]
    authorization_sha256: String,
    state: String,
    planned_applied_revision: Option<String>,
    applied_revision: Option<String>,
    updated_at_unix_ms: u128,
    events: Vec<JournalEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalEvent {
    state: String,
    at_unix_ms: u128,
    project_revision: Option<String>,
    source_sha256: String,
}

/// Stores exact before/after LMU bytes under `staging_root`, without changing the
/// project. The caller must pass a preview created from the authorized Project Core
/// session. The staging directory must already exist and must be outside the project.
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

struct VerifiedAppliedEncodingTransaction {
    receipt: StagingReceipt,
    before_bytes: Vec<u8>,
}

fn verify_applied_encoding_transaction(
    project_root: &Path,
    project_id: &str,
    directory: &Path,
    transaction_id: &str,
    journal: &TransactionJournal,
    evidence_sha256: &str,
    encoding: &str,
) -> Result<VerifiedAppliedEncodingTransaction, StagingError> {
    let manifest = read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
    validate_manifest_identity(&manifest, project_id, transaction_id, "staged")?;
    let receipt = receipt(&manifest);
    validate_receipt(&receipt)?;
    ensure_supported_operation(&receipt.operation)?;
    let proof = receipt
        .operation
        .get("encoding_serialization")
        .filter(|_| {
            receipt
                .operation
                .get("operation")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|operation| {
                    matches!(
                        operation,
                        "event.message_line.replace"
                            | "event.npc.create"
                            | "database.actor_name.replace"
                    )
                })
        })
        .ok_or_else(|| {
            error(
                "encoding_lineage_gap",
                "An applied transaction in the revision chain has no encoding serialization proof.",
            )
        })?;
    let source = proof.get("source").and_then(serde_json::Value::as_str);
    let validation = proof.get("validation").and_then(serde_json::Value::as_str);
    let source_and_validation_match = matches!(
        (source, validation),
        (
            Some("editor_runtime_evidence"),
            Some("editor_runtime_evidence_matched")
        ) | (
            Some("editor_runtime_evidence_continuity"),
            Some("editor_runtime_evidence_continuity_verified")
        )
    );
    if !source_and_validation_match
        || proof
            .get("evidence_sha256")
            .and_then(serde_json::Value::as_str)
            != Some(evidence_sha256)
        || proof
            .get("effective_encoding")
            .and_then(serde_json::Value::as_str)
            != Some(encoding)
        || proof
            .get("requested_encoding")
            .and_then(serde_json::Value::as_str)
            != Some(encoding)
    {
        return Err(error(
            "encoding_lineage_proof_mismatch",
            "An applied transaction does not carry the exact editor/runtime encoding evidence being resolved.",
        ));
    }
    let before_bytes = read_regular_file(&directory.join(BEFORE_FILE), "staging_file_invalid")?;
    let after_bytes = read_regular_file(&directory.join(AFTER_FILE), "staging_file_invalid")?;
    if sha256(&before_bytes) != receipt.before_sha256
        || sha256(&after_bytes) != receipt.after_sha256
    {
        return Err(error(
            "staging_hash_mismatch",
            "A transaction bundle no longer matches its recorded before/after hashes.",
        ));
    }
    let contents = transaction_contents(directory)?;
    let mode = authorization_mode_from_contents(&contents)?.ok_or_else(|| {
        error(
            "transaction_authorization_missing",
            "An applied transaction has no valid approval or QA authorization record.",
        )
    })?;
    let authorization = read_transaction_authorization(directory, mode)?;
    let connection_name = match &authorization {
        TransactionAuthorization::Human(receipt) => receipt.connection_name.as_str(),
        TransactionAuthorization::QaAutomatic(receipt) => receipt.connection_name.as_str(),
    };
    verify_transaction_authorization(
        &receipt,
        &authorization,
        authorization.digest(),
        project_root,
        connection_name,
    )?;
    validate_journal(journal, &receipt, &authorization)?;
    let last_event = journal.events.last().ok_or_else(|| {
        error(
            "transaction_journal_mismatch",
            "An applied transaction journal has no committed applied event.",
        )
    })?;
    if journal.state != "applied"
        || journal.applied_revision != journal.planned_applied_revision
        || last_event.state != "applied"
        || last_event.project_revision.as_deref() != journal.applied_revision.as_deref()
        || last_event.source_sha256 != receipt.after_sha256
    {
        return Err(error(
            "transaction_journal_mismatch",
            "The applied journal event does not match the authorized transaction and output hash.",
        ));
    }
    Ok(VerifiedAppliedEncodingTransaction {
        receipt,
        before_bytes,
    })
}

/// Restricts the opt-in write process to the exact disposable project passed at
/// startup. This prevents any MCP argument from widening its write boundary.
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
pub fn recover_staging(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    connection_name: &str,
) -> Result<RecoveryReport, StagingError> {
    recover_staging_with_cancel(
        project_root,
        staging_root,
        connection_name,
        None,
        None,
        None,
        || false,
    )
}

/// Cooperative variant used by MCP so a timed-out recovery stops between entries.
pub fn recover_staging_cancellable(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    connection_name: &str,
    cancelled: &AtomicBool,
) -> Result<RecoveryReport, StagingError> {
    recover_staging_with_cancel(
        project_root,
        staging_root,
        connection_name,
        None,
        None,
        None,
        || cancelled.load(Ordering::Acquire),
    )
}

/// Reconciles one explicitly reviewed transaction. The supplied review is checked
/// against the staged manifest and approval receipt before any journal or project
/// temporary is touched.
pub fn recover_transaction_cancellable(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    review: &ApprovalReview,
    cancelled: &AtomicBool,
) -> Result<RecoveryReport, StagingError> {
    recover_staging_with_cancel(
        project_root,
        staging_root,
        &review.connection_name,
        Some(&review.transaction_id),
        Some(review),
        Some(TransactionAuthorizationMode::HumanApproval),
        || cancelled.load(Ordering::Acquire),
    )
}

/// Reconciles exactly one QA-automatically authorized transaction without replaying
/// an interrupted apply or undo operation.
pub fn recover_qa_automatic_transaction_cancellable(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    review: &ApprovalReview,
    cancelled: &AtomicBool,
) -> Result<RecoveryReport, StagingError> {
    recover_staging_with_cancel(
        project_root,
        staging_root,
        &review.connection_name,
        Some(&review.transaction_id),
        Some(review),
        Some(TransactionAuthorizationMode::QaAutomatic),
        || cancelled.load(Ordering::Acquire),
    )
}

fn recover_staging_with_cancel(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    connection_name: &str,
    only_transaction: Option<&str>,
    expected_review: Option<&ApprovalReview>,
    expected_authorization_mode: Option<TransactionAuthorizationMode>,
    is_cancelled: impl Fn() -> bool,
) -> Result<RecoveryReport, StagingError> {
    ensure_not_cancelled(&is_cancelled)?;
    validate_connection_name(connection_name)?;
    let project_root = canonical_directory(project_root.as_ref(), "project_unavailable")?;
    let staging_root = canonical_directory(staging_root.as_ref(), "staging_root_invalid")?;
    if paths_overlap(&project_root, &staging_root) {
        return Err(error(
            "staging_root_inside_project",
            "The staging directory must be separate from the authorized project.",
        ));
    }

    let project_id = sha256(project_root.to_string_lossy().as_bytes());
    let project_bucket = staging_root.join(project_id.trim_start_matches("sha256:"));
    let bucket_metadata = match fs::symlink_metadata(&project_bucket) {
        Ok(metadata) => metadata,
        Err(io_error) if io_error.kind() == std::io::ErrorKind::NotFound => {
            if only_transaction.is_some() {
                return Err(error(
                    "transaction_not_found",
                    "The selected transaction does not exist in the authorized staging bucket.",
                ));
            }
            return Ok(RecoveryReport {
                project_id,
                project_root_touched: true,
                project_files_modified: false,
                removed_incomplete: Vec::new(),
                retained_staged: Vec::new(),
                recovered_applications: Vec::new(),
                recovered_undos: Vec::new(),
            });
        }
        Err(_) => {
            return Err(error(
                "staging_path_invalid",
                "The project staging bucket could not be inspected.",
            ));
        }
    };
    if bucket_metadata.file_type().is_symlink() || !bucket_metadata.is_dir() {
        return Err(error(
            "staging_path_invalid",
            "The project staging bucket must be a non-symlink directory.",
        ));
    }
    validate_child_directory(&staging_root, &project_bucket)?;
    let _coordination_lock = acquire_bucket_lock(&project_bucket)?;
    ensure_not_cancelled(&is_cancelled)?;

    let mut report = RecoveryReport {
        project_id: project_id.clone(),
        project_root_touched: true,
        project_files_modified: false,
        removed_incomplete: Vec::new(),
        retained_staged: Vec::new(),
        recovered_applications: Vec::new(),
        recovered_undos: Vec::new(),
    };
    let entries = fs::read_dir(&project_bucket).map_err(|_| {
        error(
            "staging_recovery_failed",
            "The project staging bucket could not be listed.",
        )
    })?;
    let mut requested_transaction_found = false;

    for entry in entries {
        ensure_not_cancelled(&is_cancelled)?;
        let entry = entry.map_err(|_| {
            error(
                "staging_recovery_failed",
                "A project staging entry could not be inspected.",
            )
        })?;
        let Some(transaction_id) = entry.file_name().to_str().map(str::to_owned) else {
            return Err(error(
                "staging_path_invalid",
                "A transaction directory name is not valid UTF-8.",
            ));
        };
        if transaction_id == COORDINATION_LOCK_FILE {
            continue;
        }
        if !transaction_id.starts_with("tx-") {
            return Err(error(
                "staging_path_invalid",
                "The project staging bucket contains an unrecognized entry; it was left untouched.",
            ));
        }
        if !valid_transaction_id(&transaction_id) {
            return Err(error(
                "transaction_id_invalid",
                "A staging transaction directory has an invalid identifier.",
            ));
        }
        if only_transaction.is_some_and(|requested| requested != transaction_id) {
            continue;
        }
        requested_transaction_found = true;

        let transaction_dir = entry.path();
        let metadata = fs::symlink_metadata(&transaction_dir).map_err(|_| {
            error(
                "staging_recovery_failed",
                "A staging transaction could not be inspected.",
            )
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(error(
                "staging_path_invalid",
                "A staging transaction must be a non-symlink directory.",
            ));
        }
        validate_child_directory(&project_bucket, &transaction_dir)?;
        let contents = transaction_contents(&transaction_dir)?;
        if expected_review.is_some() && !contents.contains(&MANIFEST_FILE.to_string()) {
            return Err(error(
                "staging_manifest_invalid",
                "The selected transaction has no manifest to match against the confirmed target.",
            ));
        }

        if contents.contains(&MANIFEST_FILE.to_string()) {
            let manifest = read_manifest(
                &transaction_dir.join(MANIFEST_FILE),
                "staging_manifest_invalid",
            )?;
            let staged = receipt(&manifest);
            if let Some(review) = expected_review {
                if review.transaction_id != transaction_id
                    || review.canonical_project_root != project_root.to_string_lossy()
                {
                    return Err(error(
                        "recovery_target_mismatch",
                        "The recovery review does not match the canonical project and selected transaction.",
                    ));
                }
                validate_review(&staged, review)?;
            }
            let authorization_mode = authorization_mode_from_contents(&contents)?;
            if let Some(expected_mode) = expected_authorization_mode
                && authorization_mode.is_some_and(|actual_mode| actual_mode != expected_mode)
            {
                return Err(error(
                    "authorization_mode_mismatch",
                    "The transaction authorization mode does not match this MCP process.",
                ));
            }
            if let Some(mode) = authorization_mode {
                let authorization = read_transaction_authorization(&transaction_dir, mode)?;
                verify_transaction_authorization(
                    &staged,
                    &authorization,
                    authorization.digest(),
                    &project_root,
                    connection_name,
                )?;
                if expected_review.is_some_and(|review| review != &authorization.review()) {
                    return Err(error(
                        "recovery_target_mismatch",
                        "The recovery review does not match the selected transaction authorization.",
                    ));
                }
            }
        }

        for temp_file in [APPROVAL_TEMP_FILE, QA_AUTHORIZATION_TEMP_FILE] {
            if contents.contains(&temp_file.to_string()) {
                remove_regular_file_if_present(&transaction_dir.join(temp_file))?;
                sync_directory(&transaction_dir)?;
            }
        }

        if contents.contains(&MANIFEST_FILE.to_string()) {
            let staged_manifest = read_manifest(
                &transaction_dir.join(MANIFEST_FILE),
                "staging_manifest_invalid",
            )?;
            let expected_receipt = receipt(&staged_manifest);
            if let Some(review) = expected_review {
                if review.transaction_id != transaction_id
                    || review.canonical_project_root != project_root.to_string_lossy()
                {
                    return Err(error(
                        "recovery_target_mismatch",
                        "The recovery review does not match the canonical project and selected transaction.",
                    ));
                }
                validate_review(&expected_receipt, review)?;
                if contents.contains(&JOURNAL_FILE.to_string())
                    && authorization_mode_from_contents(&contents)?.is_none()
                {
                    return Err(error(
                        "authorization_missing",
                        "The journaled transaction has no committed authorization record to recover.",
                    ));
                }
            }
            if contents.contains(&JOURNAL_FILE.to_string()) {
                let (recovered, project_file_removed) = recover_journaled_transaction(
                    &project_root,
                    &transaction_dir,
                    &staged_manifest,
                    connection_name,
                    expected_review,
                    expected_authorization_mode,
                )?;
                report.project_files_modified |= project_file_removed;
                if recovered == Some("applied") {
                    report.recovered_applications.push(transaction_id.clone());
                }
                if recovered == Some("undone") {
                    report.recovered_undos.push(transaction_id.clone());
                }
                report.retained_staged.push(transaction_id);
                continue;
            }

            let verified = verify_staged_preview(&project_root, &staging_root, &expected_receipt)?;
            if let Some(mode) = authorization_mode_from_contents(&contents)? {
                if expected_authorization_mode.is_some_and(|expected| expected != mode) {
                    return Err(error(
                        "authorization_mode_mismatch",
                        "The transaction authorization mode does not match this MCP process.",
                    ));
                }
                let authorization = read_transaction_authorization(&transaction_dir, mode)?;
                verify_transaction_authorization(
                    &verified,
                    &authorization,
                    authorization.digest(),
                    &project_root,
                    connection_name,
                )?;
                if expected_review.is_some_and(|review| review != &authorization.review()) {
                    return Err(error(
                        "recovery_target_mismatch",
                        "The recovery review does not match the selected transaction authorization.",
                    ));
                }
                let mut journal =
                    journal_from_manifest(&staged_manifest, &authorization, "approved");
                journal.events.push(journal_event(
                    "approved",
                    Some(&verified.project_revision),
                    &verified.before_sha256,
                ));
                write_journal(&transaction_dir, &journal)?;
                report.retained_staged.push(transaction_id);
                continue;
            }
            if contents.contains(&PENDING_FILE.to_string()) {
                let pending = read_manifest(
                    &transaction_dir.join(PENDING_FILE),
                    "staging_recovery_marker_invalid",
                )?;
                validate_manifest_identity(&pending, &project_id, &transaction_id, "preparing")?;
                if !pending_matches_receipt(&pending, &verified) {
                    return Err(error(
                        "staging_recovery_marker_invalid",
                        "The recovery marker does not match the completed staging manifest.",
                    ));
                }
                ensure_not_cancelled(&is_cancelled)?;
                fs::remove_file(transaction_dir.join(PENDING_FILE)).map_err(|_| {
                    error(
                        "staging_recovery_failed",
                        "The completed recovery marker could not be removed.",
                    )
                })?;
                sync_directory(&transaction_dir)?;
            }
            report.retained_staged.push(transaction_id);
            continue;
        }

        if contents.is_empty() {
            ensure_not_cancelled(&is_cancelled)?;
            fs::remove_dir(&transaction_dir).map_err(|_| {
                error(
                    "staging_recovery_failed",
                    "An empty interrupted transaction directory could not be removed.",
                )
            })?;
        } else {
            if !contents.contains(&PENDING_FILE.to_string()) {
                return Err(error(
                    "staging_recovery_marker_missing",
                    "An incomplete transaction has no valid recovery marker; it was left untouched.",
                ));
            }
            let pending = read_manifest(
                &transaction_dir.join(PENDING_FILE),
                "staging_recovery_marker_invalid",
            )?;
            validate_manifest_identity(&pending, &project_id, &transaction_id, "preparing")?;
            for file_name in [BEFORE_FILE, AFTER_FILE] {
                let file_path = transaction_dir.join(file_name);
                if contents.contains(&file_name.to_string()) {
                    read_regular_file(&file_path, "staging_file_invalid")?;
                }
            }
            ensure_not_cancelled(&is_cancelled)?;
            fs::remove_dir_all(&transaction_dir).map_err(|_| {
                error(
                    "staging_recovery_failed",
                    "An incomplete staging transaction could not be removed.",
                )
            })?;
        }
        sync_directory(&project_bucket)?;
        report.removed_incomplete.push(transaction_id);
    }

    if only_transaction.is_some() && !requested_transaction_found {
        return Err(error(
            "transaction_not_found",
            "The selected transaction does not exist in the authorized staging bucket.",
        ));
    }

    Ok(report)
}

fn validate_separate_staging(project_root: &Path, staging_root: &Path) -> Result<(), StagingError> {
    if paths_overlap(project_root, staging_root) {
        return Err(error(
            "staging_root_inside_project",
            "The staging directory must be separate from the authorized project.",
        ));
    }
    Ok(())
}

fn project_bucket(project_root: &Path, staging_root: &Path) -> Result<PathBuf, StagingError> {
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

fn validate_review(receipt: &StagingReceipt, review: &ApprovalReview) -> Result<(), StagingError> {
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

fn ensure_supported_operation(operation: &serde_json::Value) -> Result<(), StagingError> {
    match operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
    {
        Some("event.message_line.replace" | "event.npc.create") => Ok(()),
        Some("database.actor.create") => {
            let actor_id = operation
                .get("new_actor_id")
                .and_then(serde_json::Value::as_u64);
            let name = operation.get("name").and_then(serde_json::Value::as_str);
            let title = operation.get("title").and_then(serde_json::Value::as_str);
            let encoding = operation
                .get("encoding")
                .and_then(serde_json::Value::as_str);
            let existing_actor_count = operation
                .get("existing_actor_count")
                .and_then(serde_json::Value::as_u64);
            let class_id_valid = operation.get("class_id").is_none_or(|value| {
                value
                    .as_u64()
                    .is_some_and(|id| id > 0 && id <= u64::from(u32::MAX))
            });
            let initial_level = operation
                .get("initial_level")
                .and_then(serde_json::Value::as_u64);
            let final_level = operation
                .get("final_level")
                .and_then(serde_json::Value::as_u64);
            let level_bounds_valid =
                match (operation.get("initial_level"), operation.get("final_level")) {
                    (None, None) => true,
                    (Some(_), Some(_)) => {
                        initial_level
                            .zip(final_level)
                            .is_some_and(|(initial, final_level)| {
                                (1..=99).contains(&initial)
                                    && (1..=99).contains(&final_level)
                                    && initial <= final_level
                            })
                    }
                    _ => false,
                };
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "new_actor_id"
                            | "name"
                            | "title"
                            | "class_id"
                            | "initial_level"
                            | "final_level"
                            | "parameter_curves"
                            | "initial_equipment"
                            | "skill_learnings"
                            | "battler_animation_id"
                            | "encoding"
                            | "default_profile"
                            | "created_from_blank_defaults"
                            | "character_graphic"
                            | "face_graphic"
                            | "existing_actor_count"
                            | "preservation_verified"
                    )
                })
            });
            if actor_id.is_none_or(|id| id == 0 || id > u64::from(u32::MAX))
                || name.is_none_or(|value| !valid_actor_creation_text(value, false))
                || title.is_none_or(|value| !valid_actor_creation_text(value, true))
                || encoding != Some("ascii")
                || operation
                    .get("default_profile")
                    .and_then(serde_json::Value::as_str)
                    != Some("rpgmaker2003-steam-1.1.2.1-blank-actor-v1")
                || operation
                    .get("created_from_blank_defaults")
                    .and_then(serde_json::Value::as_bool)
                    != Some(
                        operation.get("parameter_curves").is_none()
                            && operation.get("initial_equipment").is_none()
                            && operation.get("skill_learnings").is_none()
                            && operation.get("battler_animation_id").is_none(),
                    )
                || existing_actor_count.is_none()
                || !class_id_valid
                || !level_bounds_valid
                || !valid_actor_parameter_curves_operation(operation.get("parameter_curves"))
                || !valid_actor_initial_equipment_operation(operation.get("initial_equipment"))
                || !valid_actor_skill_learnings_operation(operation.get("skill_learnings"))
                || !valid_actor_battler_animation_operation(operation.get("battler_animation_id"))
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || !valid_actor_graphic_operation(operation.get("character_graphic"), 7)
                || !valid_actor_graphic_operation(operation.get("face_graphic"), 8)
                || !keys_valid
            {
                return Err(error(
                    "operation_invalid",
                    "The actor creation operation is malformed or outside its typed ASCII actor-creation contract.",
                ));
            }
            Ok(())
        }
        Some("database.skill.create") => {
            let skill_id = operation
                .get("new_skill_id")
                .and_then(serde_json::Value::as_u64);
            let name = operation.get("name").and_then(serde_json::Value::as_str);
            let encoding = operation
                .get("encoding")
                .and_then(serde_json::Value::as_str);
            let existing_skill_count = operation
                .get("existing_skill_count")
                .and_then(serde_json::Value::as_u64);
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "new_skill_id"
                            | "name"
                            | "description"
                            | "using_message1"
                            | "using_message2"
                            | "failure_message"
                            | "skill_type"
                            | "sp_type"
                            | "sp_percent"
                            | "sp_cost"
                            | "scope"
                            | "switch_id"
                            | "animation_id"
                            | "occasion_field"
                            | "occasion_battle"
                            | "physical_rate"
                            | "magical_rate"
                            | "variance"
                            | "power"
                            | "hit"
                            | "affect_hp"
                            | "affect_sp"
                            | "affect_attack"
                            | "affect_defense"
                            | "affect_spirit"
                            | "affect_agility"
                            | "absorb_damage"
                            | "ignore_defense"
                            | "battler_animation_id"
                            | "encoding"
                            | "default_profile"
                            | "existing_skill_count"
                            | "preservation_verified"
                    )
                })
            });
            if skill_id.is_none_or(|id| id == 0 || id > u64::from(u32::MAX))
                || name.is_none_or(|value| {
                    value.trim().is_empty()
                        || value.len() > 20
                        || !value.is_ascii()
                        || value.bytes().any(|byte| byte.is_ascii_control())
                })
                || encoding != Some("ascii")
                || operation
                    .get("default_profile")
                    .and_then(serde_json::Value::as_str)
                    != Some("rpgmaker2003-steam-1.1.2.1-skill-v1")
                || existing_skill_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || !keys_valid
            {
                return Err(error(
                    "operation_invalid",
                    "The skill creation operation is malformed or outside its typed ASCII skill-creation contract.",
                ));
            }
            Ok(())
        }
        Some("database.actor_name.replace") => {
            let actor_id = operation
                .get("actor_id")
                .and_then(serde_json::Value::as_u64);
            let expected_name = operation
                .get("expected_name")
                .and_then(serde_json::Value::as_str);
            let name = operation.get("name").and_then(serde_json::Value::as_str);
            let encoding = operation
                .get("encoding")
                .and_then(serde_json::Value::as_str);
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "actor_id"
                            | "expected_name"
                            | "name"
                            | "encoding"
                            | "encoding_validation"
                            | "encoding_serialization"
                    )
                })
            });
            if actor_id.is_none_or(|id| id == 0)
                || expected_name.is_none_or(|value| !valid_actor_name(value))
                || name.is_none_or(|value| !valid_actor_name(value))
                || encoding != Some("windows-1252")
                || !keys_valid
            {
                return Err(error(
                    "operation_invalid",
                    "The actor name operation is malformed or outside its bounded Windows-1252 contract.",
                ));
            }
            Ok(())
        }
        _ => Err(error(
            "operation_unsupported_for_apply",
            "Only reviewed dialogue replacement, fresh NPC creation, actor name replacement, or blank-default actor creation can be transacted.",
        )),
    }
}

fn valid_actor_name(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= 12
        && value.len() <= 12
        && !value.chars().any(char::is_control)
}

fn valid_actor_creation_text(value: &str, allow_empty: bool) -> bool {
    (allow_empty || !value.is_empty())
        && value.len() <= 12
        && value.is_ascii()
        && value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

fn valid_actor_graphic_operation(graphic: Option<&serde_json::Value>, maximum_index: u64) -> bool {
    let Some(graphic) = graphic else {
        return true;
    };
    let valid_keys = graphic.as_object().is_some_and(|fields| {
        fields
            .keys()
            .all(|key| matches!(key.as_str(), "name" | "index"))
            && fields.len() == 2
    });
    let name = graphic.get("name").and_then(serde_json::Value::as_str);
    let index = graphic.get("index").and_then(serde_json::Value::as_u64);
    valid_keys
        && name.is_some_and(valid_actor_graphic_name)
        && index.is_some_and(|value| value <= maximum_index)
}

fn valid_actor_parameter_curves_operation(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    let Ok(curves) = serde_json::from_value::<
        sgd_maker_project_core::lcf_lossless::ActorParameterCurves,
    >(value.clone()) else {
        return false;
    };
    [
        curves.max_hp,
        curves.max_sp,
        curves.attack,
        curves.defense,
        curves.spirit,
        curves.agility,
    ]
    .iter()
    .all(|values| {
        values.len() == sgd_maker_project_core::lcf_lossless::ActorParameterCurves::LEVEL_COUNT
            && values.iter().all(|value| {
                (sgd_maker_project_core::lcf_lossless::ActorParameterCurves::MIN_VALUE
                    ..=sgd_maker_project_core::lcf_lossless::ActorParameterCurves::MAX_VALUE)
                    .contains(value)
            })
    })
}

fn valid_actor_initial_equipment_operation(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    let Ok(equipment) = serde_json::from_value::<
        sgd_maker_project_core::lcf_lossless::ActorInitialEquipment,
    >(value.clone()) else {
        return false;
    };
    let ids = [
        equipment.weapon_id,
        equipment.shield_id,
        equipment.armor_id,
        equipment.helmet_id,
        equipment.accessory_id,
    ];
    ids.into_iter()
        .flatten()
        .all(|id| id > 0 && id <= i16::MAX as u32)
        && ids.into_iter().flatten().count() > 0
}

fn valid_actor_skill_learnings_operation(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    serde_json::from_value::<Vec<sgd_maker_project_core::lcf_lossless::ActorSkillLearning>>(
        value.clone(),
    )
    .is_ok_and(|learnings| {
        sgd_maker_project_core::lcf_lossless::ActorSkillLearning::validate_all(&learnings).is_ok()
    })
}

fn valid_actor_battler_animation_operation(value: Option<&serde_json::Value>) -> bool {
    value.is_none_or(|value| {
        value
            .as_u64()
            .is_some_and(|id| (1..=i32::MAX as u64).contains(&id))
    })
}

fn valid_actor_graphic_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 255
        && value.is_ascii()
        && value
            .bytes()
            .all(|byte| !byte.is_ascii_control() && !matches!(byte, b'/' | b'\\'))
}

fn validate_operation_source_binding(
    source_file: &str,
    operation: &serde_json::Value,
) -> Result<(), StagingError> {
    let expected = match operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
    {
        Some("event.message_line.replace" | "event.npc.create") => operation
            .get("map_id")
            .and_then(serde_json::Value::as_u64)
            .map(|map_id| format!("Map{map_id:04}.lmu")),
        Some("database.actor_name.replace" | "database.actor.create" | "database.skill.create") => {
            Some("RPG_RT.ldb".to_owned())
        }
        _ => None,
    };
    if expected.as_deref() != Some(source_file) {
        return Err(error(
            "source_operation_mismatch",
            "The transaction operation does not target its explicitly permitted source file.",
        ));
    }
    Ok(())
}

fn validate_planned_operation_bytes(
    source_file: &str,
    operation: &serde_json::Value,
    before_bytes: &[u8],
    after_bytes: &[u8],
) -> Result<(), StagingError> {
    validate_operation_source_binding(source_file, operation)?;
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.actor_name.replace")
    {
        let actor_id = operation["actor_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(|| error("operation_invalid", "The actor ID is invalid."))?;
        let expected_name = operation["expected_name"]
            .as_str()
            .ok_or_else(|| error("operation_invalid", "The expected actor name is invalid."))?;
        let name = operation["name"].as_str().ok_or_else(|| {
            error(
                "operation_invalid",
                "The replacement actor name is invalid.",
            )
        })?;
        let recomputed = sgd_maker_project_core::lcf_lossless::replace_actor_name_windows_1252(
            before_bytes,
            actor_id,
            expected_name,
            name,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The staged actor name bytes could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed actor name operation recomputed from the original bytes.",
            ));
        }
    }
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.actor.create")
    {
        let actor_id = operation["new_actor_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(|| error("operation_invalid", "The new actor ID is invalid."))?;
        let name = operation["name"]
            .as_str()
            .ok_or_else(|| error("operation_invalid", "The new actor name is invalid."))?;
        let title = operation["title"]
            .as_str()
            .ok_or_else(|| error("operation_invalid", "The new actor title is invalid."))?;
        let parse_graphic = |field: &str, maximum_index: u64| {
            operation
                .get(field)
                .map(|graphic| {
                    let name = graphic
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .ok_or_else(|| {
                            error("operation_invalid", "The actor graphic name is invalid.")
                        })?;
                    let index = graphic
                        .get("index")
                        .and_then(serde_json::Value::as_u64)
                        .filter(|index| *index <= maximum_index && *index <= u64::from(u8::MAX))
                        .ok_or_else(|| {
                            error("operation_invalid", "The actor graphic index is invalid.")
                        })?;
                    Ok::<_, StagingError>(
                        sgd_maker_project_core::lcf_lossless::DatabaseActorGraphic {
                            name,
                            index: u8::try_from(index).map_err(|_| {
                                error("operation_invalid", "The actor graphic index is invalid.")
                            })?,
                        },
                    )
                })
                .transpose()
        };
        let character_graphic = parse_graphic("character_graphic", 7)?;
        let face_graphic = parse_graphic("face_graphic", 8)?;
        let class_id = operation
            .get("class_id")
            .map(|value| {
                value
                    .as_u64()
                    .filter(|id| *id > 0 && *id <= u64::from(u32::MAX))
                    .and_then(|id| u32::try_from(id).ok())
                    .ok_or_else(|| error("operation_invalid", "The actor class ID is invalid."))
            })
            .transpose()?;
        let initial_level = operation
            .get("initial_level")
            .map(|value| {
                value
                    .as_u64()
                    .filter(|level| (1..=99).contains(level))
                    .and_then(|level| u8::try_from(level).ok())
                    .ok_or_else(|| {
                        error("operation_invalid", "The actor initial level is invalid.")
                    })
            })
            .transpose()?;
        let final_level = operation
            .get("final_level")
            .map(|value| {
                value
                    .as_u64()
                    .filter(|level| (1..=99).contains(level))
                    .and_then(|level| u8::try_from(level).ok())
                    .ok_or_else(|| error("operation_invalid", "The actor final level is invalid."))
            })
            .transpose()?;
        let parameter_curves = operation
            .get("parameter_curves")
            .map(|value| {
                serde_json::from_value::<
                    sgd_maker_project_core::lcf_lossless::ActorParameterCurves,
                >(value.clone())
                .map_err(|_| error("operation_invalid", "The actor parameter curves are invalid."))
            })
            .transpose()?;
        let initial_equipment = operation
            .get("initial_equipment")
            .map(|value| {
                serde_json::from_value::<
                    sgd_maker_project_core::lcf_lossless::ActorInitialEquipment,
                >(value.clone())
                .map_err(|_| {
                    error("operation_invalid", "The actor initial equipment is invalid.")
                })
            })
            .transpose()?;
        let skill_learnings = operation
            .get("skill_learnings")
            .map(|value| {
                serde_json::from_value::<
                    Vec<sgd_maker_project_core::lcf_lossless::ActorSkillLearning>,
                >(value.clone())
                .map_err(|_| {
                    error(
                        "operation_invalid",
                        "The actor skill learnings are invalid.",
                    )
                })
            })
            .transpose()?;
        let battler_animation_id = operation
            .get("battler_animation_id")
            .and_then(serde_json::Value::as_u64)
            .and_then(|id| u32::try_from(id).ok());
        let recomputed = sgd_maker_project_core::lcf_lossless::append_database_actor(
            before_bytes,
            &sgd_maker_project_core::lcf_lossless::NewDatabaseActor {
                id: actor_id,
                name,
                title,
                class_id,
                initial_level,
                final_level,
                parameter_curves: parameter_curves.as_ref(),
                initial_equipment: initial_equipment.as_ref(),
                skill_learnings: skill_learnings.as_deref(),
                battler_animation_id,
                character_graphic,
                face_graphic,
            },
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The actor creation bytes could not be independently recomputed from the original LDB.",
            )
        })?;
        let actor_count = sgd_maker_project_core::lcf_lossless::database_actor_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing actor count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_actor_count"].as_u64() != Some(u64::from(actor_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the blank actor operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    }
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.skill.create")
    {
        let skill = parse_skill_create_operation(operation)?;
        let recomputed =
            sgd_maker_project_core::lcf_lossless::append_database_skill(before_bytes, &skill)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The skill creation bytes could not be independently recomputed from the original LDB.",
                    )
                })?;
        let skill_count = sgd_maker_project_core::lcf_lossless::database_skill_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing skill count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_skill_count"].as_u64() != Some(u64::from(skill_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the skill creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    }
    Ok(())
}

fn parse_skill_create_operation<'a>(
    operation: &'a serde_json::Value,
) -> Result<sgd_maker_project_core::lcf_lossless::NewDatabaseSkill<'a>, StagingError> {
    let parse_u8 = |key: &str, default: u8| -> Result<u8, StagingError> {
        match operation.get(key) {
            None => Ok(default),
            Some(value) => value
                .as_u64()
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| error("operation_invalid", "Skill numeric field is invalid.")),
        }
    };
    let parse_u16 = |key: &str, default: u16| -> Result<u16, StagingError> {
        match operation.get(key) {
            None => Ok(default),
            Some(value) => value
                .as_u64()
                .and_then(|v| u16::try_from(v).ok())
                .ok_or_else(|| error("operation_invalid", "Skill numeric field is invalid.")),
        }
    };
    let parse_u32 = |key: &str| -> Result<u32, StagingError> {
        operation
            .get(key)
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| error("operation_invalid", "Skill ID field is invalid."))
    };
    let parse_bool = |key: &str, default: bool| -> Result<bool, StagingError> {
        match operation.get(key) {
            None => Ok(default),
            Some(value) => value
                .as_bool()
                .ok_or_else(|| error("operation_invalid", "Skill boolean field is invalid.")),
        }
    };
    let parse_str = |key: &str, default: &'a str| -> Result<&'a str, StagingError> {
        match operation.get(key) {
            None => Ok(default),
            Some(value) => value
                .as_str()
                .ok_or_else(|| error("operation_invalid", "Skill text field is invalid.")),
        }
    };
    let battler_animation_id = operation
        .get("battler_animation_id")
        .filter(|value| !value.is_null())
        .map(|value| {
            value
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| {
                    error(
                        "operation_invalid",
                        "Skill battler animation ID is invalid.",
                    )
                })
        })
        .transpose()?;
    let switch_id = match operation.get("switch_id") {
        None => 1,
        Some(_) => parse_u32("switch_id")?,
    };
    Ok(sgd_maker_project_core::lcf_lossless::NewDatabaseSkill {
        id: parse_u32("new_skill_id")?,
        name: operation
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| error("operation_invalid", "Skill name is invalid."))?,
        description: parse_str("description", "")?,
        using_message1: parse_str("using_message1", "")?,
        using_message2: parse_str("using_message2", "")?,
        failure_message: parse_u8("failure_message", 0)?,
        skill_type: parse_u32("skill_type")?,
        sp_type: parse_u8("sp_type", 0)?,
        sp_percent: parse_u8("sp_percent", 0)?,
        sp_cost: parse_u16("sp_cost", 0)?,
        scope: parse_u8("scope", 0)?,
        switch_id,
        animation_id: parse_u32("animation_id")?,
        occasion_field: parse_bool("occasion_field", true)?,
        occasion_battle: parse_bool("occasion_battle", false)?,
        physical_rate: parse_u8("physical_rate", 0)?,
        magical_rate: parse_u8("magical_rate", 0)?,
        variance: parse_u8("variance", 4)?,
        power: parse_u16("power", 0)?,
        hit: parse_u8("hit", 100)?,
        affect_hp: parse_bool("affect_hp", false)?,
        affect_sp: parse_bool("affect_sp", false)?,
        affect_attack: parse_bool("affect_attack", false)?,
        affect_defense: parse_bool("affect_defense", false)?,
        affect_spirit: parse_bool("affect_spirit", false)?,
        affect_agility: parse_bool("affect_agility", false)?,
        absorb_damage: parse_bool("absorb_damage", false)?,
        ignore_defense: parse_bool("ignore_defense", false)?,
        battler_animation_id,
    })
}

fn validate_encoding_serialization_proof(
    operation: &serde_json::Value,
) -> Result<(), StagingError> {
    let is_actor_name_operation = operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.actor_name.replace");
    let validation = operation
        .get("encoding_validation")
        .and_then(serde_json::Value::as_str);
    let Some(proof) = operation.get("encoding_serialization") else {
        if is_actor_name_operation {
            return Err(error(
                "encoding_serialization_proof_missing",
                "An actor name transaction requires revision-bound editor/runtime encoding evidence.",
            ));
        }
        if matches!(
            validation,
            Some("editor_runtime_evidence_matched" | "editor_runtime_evidence_continuity_verified")
        ) {
            return Err(error(
                "encoding_serialization_proof_missing",
                "An editor/runtime encoding validation must be bound to the staged serialization.",
            ));
        }
        return Ok(());
    };
    let requested = proof
        .get("requested_encoding")
        .and_then(serde_json::Value::as_str);
    let contract_version = proof
        .get("contract_version")
        .and_then(serde_json::Value::as_str);
    let effective = proof
        .get("effective_encoding")
        .and_then(serde_json::Value::as_str);
    let source = proof.get("source").and_then(serde_json::Value::as_str);
    let proof_validation = proof.get("validation").and_then(serde_json::Value::as_str);
    let evidence_sha256 = proof
        .get("evidence_sha256")
        .and_then(serde_json::Value::as_str);
    let operation_encoding = operation
        .get("encoding")
        .and_then(serde_json::Value::as_str);
    if contract_version != Some("1.0")
        || requested.is_none()
        || requested != operation_encoding
        || proof_validation != validation
        || source.is_none()
        || (is_actor_name_operation && requested != Some("windows-1252"))
    {
        return Err(error(
            "encoding_serialization_proof_invalid",
            "The encoding proof does not match the reviewed operation and validation result.",
        ));
    }
    let valid = match source {
        Some("editor_runtime_evidence") => {
            evidence_sha256.is_some_and(|value| {
                value.strip_prefix("sha256:").is_some_and(|digest| {
                    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            }) && effective == requested
                && validation == Some("editor_runtime_evidence_matched")
        }
        Some("editor_runtime_evidence_continuity") => {
            evidence_sha256.is_some_and(|value| {
                value.strip_prefix("sha256:").is_some_and(|digest| {
                    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            }) && effective == requested
                && validation == Some("editor_runtime_evidence_continuity_verified")
        }
        Some("rpg_rt_ini") => {
            evidence_sha256.is_none()
                && effective == requested
                && validation == Some("rpg_rt_ini_declared_and_matched")
        }
        Some("unverified") => {
            evidence_sha256.is_none()
                && effective.is_none()
                && validation == Some("ascii_safe_encoding_unverified")
        }
        _ => false,
    };
    let actor_evidence_source_valid = !is_actor_name_operation
        || matches!(
            source,
            Some("editor_runtime_evidence" | "editor_runtime_evidence_continuity")
        );
    if !valid || !actor_evidence_source_valid {
        return Err(error(
            "encoding_serialization_proof_invalid",
            "The encoding source, profile hash, effective encoding and validation marker are inconsistent.",
        ));
    }
    Ok(())
}

fn read_approval(directory: &Path) -> Result<HumanApprovalReceipt, StagingError> {
    let bytes = read_regular_file(&directory.join(APPROVAL_FILE), "approval_missing")?;
    serde_json::from_slice(&bytes).map_err(|_| {
        error(
            "approval_record_invalid",
            "The approval record is malformed or uses an unsupported version.",
        )
    })
}

fn read_qa_authorization(
    directory: &Path,
) -> Result<QaAutomaticAuthorizationReceipt, StagingError> {
    let bytes = read_regular_file(
        &directory.join(QA_AUTHORIZATION_FILE),
        "qa_authorization_missing",
    )?;
    serde_json::from_slice(&bytes).map_err(|_| {
        error(
            "qa_authorization_record_invalid",
            "The QA authorization record is malformed or uses an unsupported version.",
        )
    })
}

fn authorization_mode_from_contents(
    contents: &[String],
) -> Result<Option<TransactionAuthorizationMode>, StagingError> {
    let human = contents.contains(&APPROVAL_FILE.to_owned());
    let qa = contents.contains(&QA_AUTHORIZATION_FILE.to_owned());
    match (human, qa) {
        (true, true) => Err(error(
            "authorization_mode_conflict",
            "A transaction contains both human and QA automatic authorization records; it was left untouched.",
        )),
        (true, false) => Ok(Some(TransactionAuthorizationMode::HumanApproval)),
        (false, true) => Ok(Some(TransactionAuthorizationMode::QaAutomatic)),
        (false, false) => Ok(None),
    }
}

fn read_transaction_authorization(
    directory: &Path,
    mode: TransactionAuthorizationMode,
) -> Result<TransactionAuthorization, StagingError> {
    match mode {
        TransactionAuthorizationMode::HumanApproval => {
            Ok(TransactionAuthorization::Human(read_approval(directory)?))
        }
        TransactionAuthorizationMode::QaAutomatic => Ok(TransactionAuthorization::QaAutomatic(
            read_qa_authorization(directory)?,
        )),
    }
}

fn verify_approval(
    receipt: &StagingReceipt,
    approval: &HumanApprovalReceipt,
    expected_digest: &str,
    canonical_project_root: &Path,
    connection_name: &str,
) -> Result<(), StagingError> {
    validate_digest(expected_digest, "approval_hash_invalid")?;
    validate_connection_name(connection_name)?;
    ensure_supported_operation(&receipt.operation)?;
    if approval.approval_version != "1.1"
        || approval.approval_channel != "mcp.change_set_approve"
        || approval.connection_name != connection_name
        || approval.canonical_project_root != canonical_project_root.to_string_lossy()
        || approval.project_name.trim().is_empty()
        || approval.transaction_id != receipt.transaction_id
        || approval.project_id != receipt.project_id
        || approval.project_revision != receipt.project_revision
        || approval.proposal_sha256 != receipt.proposal_sha256
        || approval.operation != receipt.operation
        || approval.source_file != receipt.source_file
        || approval.before_sha256 != receipt.before_sha256
        || approval.after_sha256 != receipt.after_sha256
        || approval.approval_sha256 != expected_digest
        || approval_digest(approval)? != expected_digest
    {
        return Err(error(
            "approval_mismatch",
            "The stored human approval does not match the staged project, revision, proposal, operation, or file hashes.",
        ));
    }
    Ok(())
}

fn verify_qa_authorization(
    receipt: &StagingReceipt,
    authorization: &QaAutomaticAuthorizationReceipt,
    expected_digest: &str,
    canonical_project_root: &Path,
    connection_name: &str,
) -> Result<(), StagingError> {
    validate_digest(expected_digest, "qa_authorization_hash_invalid")?;
    validate_connection_name(connection_name)?;
    ensure_supported_operation(&receipt.operation)?;
    if connection_name != QA_AUTOMATIC_CONNECTION
        || authorization.authorization_version != "1.0"
        || authorization.authorization_mode != "qa_automatic"
        || authorization.connection_name != connection_name
        || authorization.canonical_project_root != canonical_project_root.to_string_lossy()
        || authorization.project_name.trim().is_empty()
        || authorization.transaction_id != receipt.transaction_id
        || authorization.project_id != receipt.project_id
        || authorization.project_revision != receipt.project_revision
        || authorization.proposal_sha256 != receipt.proposal_sha256
        || authorization.operation != receipt.operation
        || authorization.source_file != receipt.source_file
        || authorization.before_sha256 != receipt.before_sha256
        || authorization.after_sha256 != receipt.after_sha256
        || authorization.authorization_sha256 != expected_digest
        || qa_authorization_digest(authorization)? != expected_digest
    {
        return Err(error(
            "qa_authorization_mismatch",
            "The QA automatic authorization does not match the staged project, revision, proposal, operation, or file hashes.",
        ));
    }
    Ok(())
}

fn verify_transaction_authorization(
    receipt: &StagingReceipt,
    authorization: &TransactionAuthorization,
    expected_digest: &str,
    canonical_project_root: &Path,
    connection_name: &str,
) -> Result<(), StagingError> {
    match authorization {
        TransactionAuthorization::Human(human) => verify_approval(
            receipt,
            human,
            expected_digest,
            canonical_project_root,
            connection_name,
        ),
        TransactionAuthorization::QaAutomatic(authorization) => verify_qa_authorization(
            receipt,
            authorization,
            expected_digest,
            canonical_project_root,
            connection_name,
        ),
    }
}

fn approval_review_for(approval: &HumanApprovalReceipt) -> ApprovalReview {
    ApprovalReview {
        connection_name: approval.connection_name.clone(),
        canonical_project_root: approval.canonical_project_root.clone(),
        project_name: approval.project_name.clone(),
        transaction_id: approval.transaction_id.clone(),
        project_id: approval.project_id.clone(),
        project_revision: approval.project_revision.clone(),
        proposal_sha256: approval.proposal_sha256.clone(),
        operation: approval.operation.clone(),
        source_file: approval.source_file.clone(),
        before_sha256: approval.before_sha256.clone(),
        after_sha256: approval.after_sha256.clone(),
    }
}

fn qa_review_for(authorization: &QaAutomaticAuthorizationReceipt) -> ApprovalReview {
    ApprovalReview {
        connection_name: authorization.connection_name.clone(),
        canonical_project_root: authorization.canonical_project_root.clone(),
        project_name: authorization.project_name.clone(),
        transaction_id: authorization.transaction_id.clone(),
        project_id: authorization.project_id.clone(),
        project_revision: authorization.project_revision.clone(),
        proposal_sha256: authorization.proposal_sha256.clone(),
        operation: authorization.operation.clone(),
        source_file: authorization.source_file.clone(),
        before_sha256: authorization.before_sha256.clone(),
        after_sha256: authorization.after_sha256.clone(),
    }
}

fn authorization_mode_label(mode: TransactionAuthorizationMode) -> &'static str {
    match mode {
        TransactionAuthorizationMode::HumanApproval => "human_approval",
        TransactionAuthorizationMode::QaAutomatic => "qa_automatic",
    }
}

fn authorization_hash_error_code(mode: TransactionAuthorizationMode) -> &'static str {
    match mode {
        TransactionAuthorizationMode::HumanApproval => "approval_hash_invalid",
        TransactionAuthorizationMode::QaAutomatic => "qa_authorization_hash_invalid",
    }
}

fn authorization_review_error_code(mode: TransactionAuthorizationMode) -> &'static str {
    match mode {
        TransactionAuthorizationMode::HumanApproval => "approval_review_mismatch",
        TransactionAuthorizationMode::QaAutomatic => "qa_authorization_review_mismatch",
    }
}

fn validate_connection_name(connection_name: &str) -> Result<(), StagingError> {
    if connection_name.is_empty()
        || connection_name.len() > 64
        || !connection_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(error(
            "connection_name_invalid",
            "The configured MCP connection name must contain 1 to 64 ASCII letters, digits, dots, underscores, or hyphens.",
        ));
    }
    Ok(())
}

fn approval_digest(approval: &HumanApprovalReceipt) -> Result<String, StagingError> {
    let mut payload = approval.clone();
    payload.approval_sha256.clear();
    let encoded = serde_json::to_vec(&payload).map_err(|_| {
        error(
            "approval_encode_failed",
            "The approval record could not be encoded for hashing.",
        )
    })?;
    Ok(sha256(&encoded))
}

fn qa_authorization_digest(
    authorization: &QaAutomaticAuthorizationReceipt,
) -> Result<String, StagingError> {
    let mut payload = authorization.clone();
    payload.authorization_sha256.clear();
    let encoded = serde_json::to_vec(&payload).map_err(|_| {
        error(
            "qa_authorization_encode_failed",
            "The QA authorization record could not be encoded for hashing.",
        )
    })?;
    Ok(sha256(&encoded))
}

fn journal_from_manifest(
    manifest: &StagingManifest,
    authorization: &TransactionAuthorization,
    state: &str,
) -> TransactionJournal {
    TransactionJournal {
        journal_version: "1.1".to_owned(),
        transaction_id: manifest.transaction_id.clone(),
        project_id: manifest.project_id.clone(),
        project_revision: manifest.project_revision.clone(),
        proposal_sha256: manifest.proposal_sha256.clone(),
        operation: manifest.operation.clone(),
        source_file: manifest.source_file.clone(),
        before_sha256: manifest.before_sha256.clone(),
        after_sha256: manifest.after_sha256.clone(),
        approval_sha256: match authorization {
            TransactionAuthorization::Human(approval) => Some(approval.approval_sha256.clone()),
            TransactionAuthorization::QaAutomatic(_) => None,
        },
        authorization_mode: authorization_mode_label(authorization.mode()).to_owned(),
        authorization_sha256: authorization.digest().to_owned(),
        state: state.to_owned(),
        planned_applied_revision: None,
        applied_revision: None,
        updated_at_unix_ms: unix_time_millis(),
        events: Vec::new(),
    }
}

fn journal_event(state: &str, revision: Option<&str>, source_sha256: &str) -> JournalEvent {
    JournalEvent {
        state: state.to_owned(),
        at_unix_ms: unix_time_millis(),
        project_revision: revision.map(str::to_owned),
        source_sha256: source_sha256.to_owned(),
    }
}

fn read_journal(directory: &Path) -> Result<TransactionJournal, StagingError> {
    let bytes = read_regular_file(&directory.join(JOURNAL_FILE), "transaction_journal_invalid")?;
    serde_json::from_slice(&bytes).map_err(|_| {
        error(
            "transaction_journal_invalid",
            "The transaction journal is malformed or unsupported.",
        )
    })
}

fn write_journal(directory: &Path, journal: &TransactionJournal) -> Result<(), StagingError> {
    let encoded = serde_json::to_vec_pretty(journal).map_err(|_| {
        error(
            "transaction_journal_invalid",
            "The transaction journal could not be encoded.",
        )
    })?;
    let temporary = directory.join(JOURNAL_TEMP_FILE);
    match fs::symlink_metadata(&temporary) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(error(
                "staging_path_invalid",
                "The temporary journal path must be a regular file.",
            ));
        }
        Ok(_) => fs::remove_file(&temporary).map_err(|_| {
            error(
                "transaction_journal_write_failed",
                "A stale temporary journal could not be replaced.",
            )
        })?,
        Err(io_error) if io_error.kind() != std::io::ErrorKind::NotFound => {
            return Err(error(
                "transaction_journal_write_failed",
                "The temporary journal path could not be inspected.",
            ));
        }
        Err(_) => {}
    }
    write_new_synced(&temporary, &encoded).map_err(|_| {
        error(
            "transaction_journal_write_failed",
            "The transaction journal could not be written.",
        )
    })?;
    process_test_checkpoint("journal_temp_synced_before_rename");
    fs::rename(&temporary, directory.join(JOURNAL_FILE)).map_err(|_| {
        error(
            "transaction_journal_write_failed",
            "The transaction journal could not be committed atomically.",
        )
    })?;
    sync_directory(directory)
}

fn validate_journal(
    journal: &TransactionJournal,
    receipt: &StagingReceipt,
    authorization: &TransactionAuthorization,
) -> Result<(), StagingError> {
    let legacy_human_journal = journal.journal_version == "1.0"
        && authorization.mode() == TransactionAuthorizationMode::HumanApproval
        && journal.authorization_mode.is_empty()
        && journal.authorization_sha256.is_empty()
        && journal.approval_sha256.as_deref() == Some(authorization.digest());
    let current_authorization_matches = journal.journal_version == "1.1"
        && journal.authorization_mode == authorization_mode_label(authorization.mode())
        && journal.authorization_sha256 == authorization.digest()
        && match authorization {
            TransactionAuthorization::Human(human) => {
                journal.approval_sha256.as_deref() == Some(human.approval_sha256.as_str())
            }
            TransactionAuthorization::QaAutomatic(_) => journal.approval_sha256.is_none(),
        };
    if !(legacy_human_journal || current_authorization_matches)
        || journal.transaction_id != receipt.transaction_id
        || journal.project_id != receipt.project_id
        || journal.project_revision != receipt.project_revision
        || journal.proposal_sha256 != receipt.proposal_sha256
        || journal.operation != receipt.operation
        || journal.source_file != receipt.source_file
        || journal.before_sha256 != receipt.before_sha256
        || journal.after_sha256 != receipt.after_sha256
        || !matches!(
            journal.state.as_str(),
            "approved" | "applying" | "applied" | "undoing" | "undone"
        )
        || journal
            .planned_applied_revision
            .as_deref()
            .is_some_and(|revision| {
                validate_digest(revision, "transaction_journal_mismatch").is_err()
            })
        || journal.applied_revision.as_deref().is_some_and(|revision| {
            validate_digest(revision, "transaction_journal_mismatch").is_err()
        })
        || (journal.state == "approved" && journal.planned_applied_revision.is_some())
        || (journal.state != "approved" && journal.planned_applied_revision.is_none())
        || (matches!(journal.state.as_str(), "applied" | "undoing" | "undone")
            && journal.applied_revision.is_none())
    {
        return Err(error(
            "transaction_journal_mismatch",
            "The transaction journal does not match the staged and approved bundle.",
        ));
    }
    Ok(())
}

fn application_receipt(
    receipt: &StagingReceipt,
    authorization: &TransactionAuthorization,
    applied_revision: &str,
) -> ApplicationReceipt {
    ApplicationReceipt {
        transaction_id: receipt.transaction_id.clone(),
        project_id: receipt.project_id.clone(),
        project_revision: receipt.project_revision.clone(),
        applied_revision: applied_revision.to_owned(),
        proposal_sha256: receipt.proposal_sha256.clone(),
        operation: receipt.operation.clone(),
        source_file: receipt.source_file.clone(),
        before_sha256: receipt.before_sha256.clone(),
        after_sha256: receipt.after_sha256.clone(),
        approval_sha256: match authorization {
            TransactionAuthorization::Human(approval) => Some(approval.approval_sha256.clone()),
            TransactionAuthorization::QaAutomatic(_) => None,
        },
        authorization_mode: authorization_mode_label(authorization.mode()).to_owned(),
        authorization_sha256: authorization.digest().to_owned(),
        state: "applied".to_owned(),
    }
}

fn atomic_replace_project_file(
    project_root: &Path,
    target: &Path,
    bytes: &[u8],
    transaction_id: &str,
) -> Result<(), StagingError> {
    let parent = target.parent().ok_or_else(|| {
        error(
            "source_file_invalid",
            "The project LMU has no authorized parent directory.",
        )
    })?;
    if parent != project_root {
        return Err(error(
            "source_file_invalid",
            "Only a root-level LMU inside the disposable project can be replaced.",
        ));
    }
    let metadata = fs::symlink_metadata(target).map_err(|_| {
        error(
            "source_file_invalid",
            "The source LMU is missing or unavailable.",
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(error(
            "source_file_invalid",
            "The source LMU must be a regular file.",
        ));
    }
    let temporary = project_root.join(format!(".sgd-maker-{transaction_id}.tmp"));
    if fs::symlink_metadata(&temporary).is_ok() {
        return Err(error(
            "transaction_recovery_required",
            "A previous interrupted atomic replacement needs recovery before applying.",
        ));
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(metadata.permissions().mode() & 0o777);
    }
    let mut file = options.open(&temporary).map_err(|_| {
        error(
            "application_write_failed",
            "A same-directory temporary LMU could not be created.",
        )
    })?;
    file.write_all(bytes).map_err(|_| {
        error(
            "application_write_failed",
            "The planned LMU bytes could not be written to the temporary file.",
        )
    })?;
    file.sync_all().map_err(|_| {
        error(
            "application_sync_failed",
            "The temporary LMU could not be synchronized before replacement.",
        )
    })?;
    fs::set_permissions(&temporary, metadata.permissions()).map_err(|_| {
        error(
            "application_write_failed",
            "The source LMU permissions could not be preserved.",
        )
    })?;
    File::open(&temporary)
        .and_then(|temporary_file| temporary_file.sync_all())
        .map_err(|_| {
            error(
                "application_sync_failed",
                "The temporary LMU permissions could not be synchronized.",
            )
        })?;
    process_test_checkpoint("project_temp_synced_before_rename");
    fs::rename(&temporary, target).map_err(|_| {
        error(
            "application_replace_failed",
            "The prepared LMU could not atomically replace the project source.",
        )
    })?;
    sync_directory(project_root)
}

fn ensure_editor_closed() -> Result<(), StagingError> {
    #[cfg(target_os = "linux")]
    {
        let processes = fs::read_dir("/proc").map_err(|_| {
            error(
                "editor_status_unavailable",
                "The Linux process list could not be checked; project writes remain disabled.",
            )
        })?;
        for process in processes.flatten() {
            if !process
                .file_name()
                .to_string_lossy()
                .bytes()
                .all(|byte| byte.is_ascii_digit())
            {
                continue;
            }
            let Ok(name) = fs::read_to_string(process.path().join("comm")) else {
                continue;
            };
            if is_rpgmaker_process_name(name.trim()) {
                return Err(error(
                    "editor_open",
                    "Close RPG Maker 2003 and any running Test Play before applying or undoing project files.",
                ));
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(error(
            "editor_status_unavailable",
            "The editor-closed check is supported only on Linux; project writes remain disabled.",
        ))
    }
}

fn is_rpgmaker_process_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "rpg2003.exe" | "rpg_rt.exe"
    )
}

fn recover_journaled_transaction(
    project_root: &Path,
    directory: &Path,
    manifest: &StagingManifest,
    connection_name: &str,
    expected_review: Option<&ApprovalReview>,
    expected_authorization_mode: Option<TransactionAuthorizationMode>,
) -> Result<(Option<&'static str>, bool), StagingError> {
    let staged = receipt(manifest);
    let contents = transaction_contents(directory)?;
    let mode = authorization_mode_from_contents(&contents)?.ok_or_else(|| {
        error(
            "authorization_missing",
            "The journaled transaction has no committed authorization record.",
        )
    })?;
    if expected_authorization_mode.is_some_and(|expected| expected != mode) {
        return Err(error(
            "authorization_mode_mismatch",
            "The journaled authorization mode does not match this MCP process.",
        ));
    }
    let authorization = read_transaction_authorization(directory, mode)?;
    verify_transaction_authorization(
        &staged,
        &authorization,
        authorization.digest(),
        project_root,
        connection_name,
    )?;
    if expected_review.is_some_and(|review| review != &authorization.review()) {
        return Err(error(
            "recovery_target_mismatch",
            "The recovery review does not match the journaled transaction authorization.",
        ));
    }
    let mut journal = read_journal(directory)?;
    validate_journal(&journal, &staged, &authorization)?;
    let before = read_regular_file(&directory.join(BEFORE_FILE), "staging_file_invalid")?;
    let after = read_regular_file(&directory.join(AFTER_FILE), "staging_file_invalid")?;
    if sha256(&before) != staged.before_sha256 || sha256(&after) != staged.after_sha256 {
        return Err(error(
            "staging_hash_mismatch",
            "The transaction bundle changed and cannot be recovered safely.",
        ));
    }
    ensure_supported_operation(&staged.operation)?;
    let target = authorized_transaction_source_path(project_root, &staged.source_file)?;
    let current = read_regular_file(&target, "source_file_invalid")?;
    let current_hash = sha256(&current);
    let session = open_project_session(project_root)?;
    if session.project_id() != staged.project_id {
        return Err(error(
            "project_identity_mismatch",
            "The interrupted transaction belongs to a different project directory.",
        ));
    }
    remove_regular_file_if_present(&directory.join(JOURNAL_TEMP_FILE))?;
    let project_temp = project_root.join(format!(".sgd-maker-{}.tmp", staged.transaction_id));
    let mut project_file_removed = false;

    let recovered = match journal.state.as_str() {
        "approved" if current_hash == staged.before_sha256 => {
            ensure_project_revision(&session, &staged.project_revision)?;
            None
        }
        "applying" if current_hash == staged.before_sha256 => {
            ensure_project_revision(&session, &staged.project_revision)?;
            project_file_removed |= remove_regular_file_if_present(&project_temp)?;
            journal.state = "approved".to_owned();
            journal.planned_applied_revision = None;
            journal.applied_revision = None;
            journal.updated_at_unix_ms = unix_time_millis();
            journal.events.push(journal_event(
                "approved",
                Some(session.project_revision()),
                &staged.before_sha256,
            ));
            write_journal(directory, &journal)?;
            None
        }
        "applying" if current_hash == staged.after_sha256 => {
            if journal.planned_applied_revision.as_deref() != Some(session.project_revision()) {
                return Err(error(
                    "transaction_recovery_conflict",
                    "The project has edits beyond the approved file replacement; interrupted apply was left untouched.",
                ));
            }
            project_file_removed |= remove_regular_file_if_present(&project_temp)?;
            journal.state = "applied".to_owned();
            journal.applied_revision = journal.planned_applied_revision.clone();
            journal.updated_at_unix_ms = unix_time_millis();
            journal.events.push(journal_event(
                "applied",
                Some(session.project_revision()),
                &staged.after_sha256,
            ));
            write_journal(directory, &journal)?;
            Some("applied")
        }
        "applied" if current_hash == staged.after_sha256 => {
            if journal.applied_revision.as_deref() != Some(session.project_revision()) {
                return Err(error(
                    "transaction_recovery_conflict",
                    "The project changed after application; the transaction remains available for review but cannot be reconciled automatically.",
                ));
            }
            None
        }
        "undoing" if current_hash == staged.after_sha256 => {
            if journal.applied_revision.as_deref() != Some(session.project_revision()) {
                return Err(error(
                    "transaction_recovery_conflict",
                    "The project changed during undo; the transaction was left untouched.",
                ));
            }
            project_file_removed |= remove_regular_file_if_present(&project_temp)?;
            journal.state = "applied".to_owned();
            journal.updated_at_unix_ms = unix_time_millis();
            journal.events.push(journal_event(
                "applied",
                Some(session.project_revision()),
                &staged.after_sha256,
            ));
            write_journal(directory, &journal)?;
            None
        }
        "undoing" if current_hash == staged.before_sha256 => {
            ensure_project_revision(&session, &staged.project_revision)?;
            project_file_removed |= remove_regular_file_if_present(&project_temp)?;
            journal.state = "undone".to_owned();
            journal.updated_at_unix_ms = unix_time_millis();
            journal.events.push(journal_event(
                "undone",
                Some(session.project_revision()),
                &staged.before_sha256,
            ));
            write_journal(directory, &journal)?;
            Some("undone")
        }
        "undone" if current_hash == staged.before_sha256 => {
            ensure_project_revision(&session, &staged.project_revision)?;
            None
        }
        _ => {
            return Err(error(
                "transaction_recovery_conflict",
                "The project file does not match either approved transaction state; no recovery write was attempted.",
            ));
        }
    };
    Ok((recovered, project_file_removed))
}

fn remove_regular_file_if_present(path: &Path) -> Result<bool, StagingError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => Err(error(
            "staging_path_invalid",
            "An interrupted transaction temporary path is not a regular file.",
        )),
        Ok(_) => fs::remove_file(path).map(|()| true).map_err(|_| {
            error(
                "transaction_recovery_failed",
                "An interrupted transaction temporary file could not be removed.",
            )
        }),
        Err(io_error) if io_error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(error(
            "transaction_recovery_failed",
            "An interrupted transaction temporary path could not be inspected.",
        )),
    }
}

fn unix_time_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}

fn manifest_from_preview(
    preview: &ChangePreview,
    transaction_id: &str,
    state: &str,
) -> StagingManifest {
    StagingManifest {
        manifest_version: MANIFEST_VERSION.to_string(),
        transaction_id: transaction_id.to_string(),
        project_id: preview.project_id.clone(),
        project_revision: preview.project_revision.clone(),
        proposal_sha256: preview.proposal_sha256.clone(),
        source_file: preview.source_file.clone(),
        before_sha256: preview.before_sha256.clone(),
        after_sha256: preview.after_sha256.clone(),
        state: state.to_string(),
        operation: preview.operation.clone(),
    }
}

fn read_manifest(path: &Path, code: &'static str) -> Result<StagingManifest, StagingError> {
    let bytes = read_regular_file(path, code)?;
    serde_json::from_slice(&bytes)
        .map_err(|_| error(code, "The staging manifest is malformed or unsupported."))
}

fn validate_manifest_identity(
    manifest: &StagingManifest,
    project_id: &str,
    transaction_id: &str,
    expected_state: &str,
) -> Result<(), StagingError> {
    if manifest.manifest_version != MANIFEST_VERSION
        || manifest.transaction_id != transaction_id
        || manifest.project_id != project_id
        || manifest.state != expected_state
    {
        return Err(error(
            "staging_manifest_mismatch",
            "The staging manifest does not match the requested project, transaction, and state.",
        ));
    }
    validate_digest(&manifest.project_revision, "staging_manifest_invalid")?;
    validate_digest(&manifest.proposal_sha256, "staging_manifest_invalid")?;
    validate_digest(&manifest.before_sha256, "staging_manifest_invalid")?;
    validate_digest(&manifest.after_sha256, "staging_manifest_invalid")?;
    validate_transaction_source_filename(&manifest.source_file)?;
    ensure_supported_operation(&manifest.operation)?;
    validate_operation_source_binding(&manifest.source_file, &manifest.operation)?;
    Ok(())
}

fn validate_receipt(receipt: &StagingReceipt) -> Result<(), StagingError> {
    if receipt.manifest_version != MANIFEST_VERSION || receipt.state != "staged" {
        return Err(error(
            "staging_receipt_invalid",
            "The expected staging receipt has an unsupported version or state.",
        ));
    }
    if !valid_transaction_id(&receipt.transaction_id) {
        return Err(error(
            "transaction_id_invalid",
            "The staging transaction identifier has an invalid format.",
        ));
    }
    validate_digest(&receipt.project_id, "project_identity_invalid")?;
    validate_digest(&receipt.project_revision, "staging_receipt_invalid")?;
    validate_digest(&receipt.proposal_sha256, "staging_receipt_invalid")?;
    validate_digest(&receipt.before_sha256, "staging_receipt_invalid")?;
    validate_digest(&receipt.after_sha256, "staging_receipt_invalid")?;
    validate_transaction_source_filename(&receipt.source_file)?;
    ensure_supported_operation(&receipt.operation)?;
    validate_operation_source_binding(&receipt.source_file, &receipt.operation)?;
    validate_encoding_serialization_proof(&receipt.operation)?;
    Ok(())
}

fn pending_matches_receipt(manifest: &StagingManifest, receipt: &StagingReceipt) -> bool {
    manifest.manifest_version == receipt.manifest_version
        && manifest.transaction_id == receipt.transaction_id
        && manifest.project_id == receipt.project_id
        && manifest.project_revision == receipt.project_revision
        && manifest.proposal_sha256 == receipt.proposal_sha256
        && manifest.source_file == receipt.source_file
        && manifest.before_sha256 == receipt.before_sha256
        && manifest.after_sha256 == receipt.after_sha256
        && manifest.operation == receipt.operation
}

fn transaction_contents(directory: &Path) -> Result<Vec<String>, StagingError> {
    let entries = fs::read_dir(directory).map_err(|_| {
        error(
            "staging_recovery_failed",
            "A staging transaction directory could not be listed.",
        )
    })?;
    let mut contents = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| {
            error(
                "staging_recovery_failed",
                "A staged artifact could not be inspected.",
            )
        })?;
        let name = entry.file_name().into_string().map_err(|_| {
            error(
                "staging_path_invalid",
                "A staged artifact name is not valid UTF-8.",
            )
        })?;
        let metadata = fs::symlink_metadata(entry.path()).map_err(|_| {
            error(
                "staging_recovery_failed",
                "A staged artifact could not be inspected.",
            )
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(error(
                "staging_path_invalid",
                "A staging transaction contains a non-regular artifact.",
            ));
        }
        if ![
            BEFORE_FILE,
            AFTER_FILE,
            MANIFEST_FILE,
            APPROVAL_FILE,
            QA_AUTHORIZATION_FILE,
            JOURNAL_FILE,
            JOURNAL_TEMP_FILE,
            APPROVAL_TEMP_FILE,
            QA_AUTHORIZATION_TEMP_FILE,
            PENDING_FILE,
        ]
        .contains(&name.as_str())
        {
            return Err(error(
                "staging_path_invalid",
                "A staging transaction contains an unrecognized artifact; it was left untouched.",
            ));
        }
        contents.push(name);
    }
    Ok(contents)
}

fn open_project_session(root: &Path) -> Result<ProjectSession, StagingError> {
    ProjectSession::open(root).map_err(|_| {
        error(
            "project_snapshot_invalid",
            "The authorized project snapshot could not be read consistently.",
        )
    })
}

fn ensure_project_revision(
    session: &ProjectSession,
    expected_revision: &str,
) -> Result<(), StagingError> {
    if session.project_revision() != expected_revision {
        return Err(error(
            "project_revision_changed",
            "The project changed after the preview was created; the staged plan is stale.",
        ));
    }
    Ok(())
}

fn validate_preview(preview: &ChangePreview) -> Result<(), StagingError> {
    validate_digest(&preview.project_id, "project_identity_invalid")?;
    validate_digest(&preview.project_revision, "project_revision_invalid")?;
    validate_digest(&preview.proposal_sha256, "proposal_hash_invalid")?;
    validate_digest(&preview.before_sha256, "source_hash_invalid")?;
    validate_digest(&preview.after_sha256, "planned_hash_invalid")?;
    if preview.write_applied
        || preview.staging_status != "not_staged"
        || !preview.human_approval_required
        || preview.readback_status != "structural_pass"
    {
        return Err(error(
            "preview_status_invalid",
            "Only a verified, unapplied, human-reviewed preview can be staged.",
        ));
    }
    if preview.before_sha256 == preview.after_sha256 {
        return Err(error(
            "no_change_to_stage",
            "The preview does not change its source LCF file.",
        ));
    }
    validate_transaction_source_filename(&preview.source_file)?;
    ensure_supported_operation(&preview.operation)?;
    validate_operation_source_binding(&preview.source_file, &preview.operation)?;
    validate_encoding_serialization_proof(&preview.operation)?;
    if preview.planned_bytes.len() as u64 > MAX_STAGED_FILE_BYTES {
        return Err(error(
            "planned_file_too_large",
            "The planned LCF file exceeds the staging size limit.",
        ));
    }
    Ok(())
}

fn authorized_transaction_source_path(
    root: &Path,
    source_file: &str,
) -> Result<PathBuf, StagingError> {
    validate_transaction_source_filename(source_file)?;
    let target = root.join(source_file);
    let metadata = fs::symlink_metadata(&target).map_err(|_| {
        error(
            "source_file_invalid",
            "The authorized LCF source file is missing or unavailable.",
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(error(
            "source_file_invalid",
            "The authorized LCF source must be a regular file inside the project root.",
        ));
    }
    let canonical = fs::canonicalize(&target).map_err(|_| {
        error(
            "source_file_invalid",
            "The authorized LCF source could not be canonicalized.",
        )
    })?;
    if canonical.parent() != Some(root) || canonical.file_name() != target.file_name() {
        return Err(error(
            "source_file_invalid",
            "The authorized LCF source resolves outside its project root.",
        ));
    }
    Ok(canonical)
}

fn validate_transaction_source_filename(source_file: &str) -> Result<(), StagingError> {
    let bytes = source_file.as_bytes();
    let valid_map = bytes.len() == 11
        && &bytes[..3] == b"Map"
        && bytes[3..7].iter().all(u8::is_ascii_digit)
        && &bytes[7..] == b".lmu";
    if !valid_map && source_file != "RPG_RT.ldb" {
        return Err(error(
            "source_file_invalid",
            "Only root-level MapNNNN.lmu or RPG_RT.ldb source files can be staged.",
        ));
    }
    Ok(())
}

fn canonical_directory(path: &Path, code: &'static str) -> Result<PathBuf, StagingError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| error(code, "The required directory is missing or unavailable."))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(error(code, "The path must be a non-symlink directory."));
    }
    fs::canonicalize(path).map_err(|_| error(code, "The directory could not be canonicalized."))
}

fn ensure_child_directory(parent: &Path, child: &Path) -> Result<(), StagingError> {
    match fs::symlink_metadata(child) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(error(
                    "staging_path_invalid",
                    "The project staging bucket must be a non-symlink directory.",
                ));
            }
        }
        Err(_) => fs::create_dir(child).map_err(|_| {
            error(
                "staging_path_invalid",
                "The project staging bucket could not be created.",
            )
        })?,
    }
    validate_child_directory(parent, child)
}

fn validate_child_directory(parent: &Path, child: &Path) -> Result<(), StagingError> {
    let metadata = fs::symlink_metadata(child).map_err(|_| {
        error(
            "staging_path_invalid",
            "The project staging bucket is missing or unavailable.",
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(error(
            "staging_path_invalid",
            "The project staging bucket must be a non-symlink directory.",
        ));
    }
    let canonical = fs::canonicalize(child).map_err(|_| {
        error(
            "staging_path_invalid",
            "The project staging bucket could not be canonicalized.",
        )
    })?;
    if canonical.parent() != Some(parent) {
        return Err(error(
            "staging_path_invalid",
            "The project staging bucket resolves outside the selected staging directory.",
        ));
    }
    Ok(())
}

fn acquire_bucket_lock(bucket: &Path) -> Result<BucketLock, StagingError> {
    let process_guard = PROCESS_STAGING_LOCK.lock().map_err(|_| {
        error(
            "staging_lock_failed",
            "The in-process staging coordination lock could not be acquired.",
        )
    })?;
    let lock_path = bucket.join(COORDINATION_LOCK_FILE);
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(&lock_path).map_err(|_| {
        error(
            "staging_lock_failed",
            "The staging coordination lock could not be opened.",
        )
    })?;
    let metadata = fs::symlink_metadata(&lock_path).map_err(|_| {
        error(
            "staging_lock_failed",
            "The staging coordination lock could not be inspected.",
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(error(
            "staging_path_invalid",
            "The staging coordination lock must be a non-symlink regular file.",
        ));
    }
    file.lock().map_err(|_| {
        error(
            "staging_lock_failed",
            "The staging coordination lock could not be acquired.",
        )
    })?;
    Ok(BucketLock {
        _file: file,
        _process_guard: process_guard,
    })
}

fn ensure_plain_directory(path: &Path) -> Result<(), StagingError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| {
        error(
            "staging_transaction_missing",
            "The staging transaction directory is missing or unavailable.",
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(error(
            "staging_path_invalid",
            "The transaction path must be a non-symlink directory.",
        ));
    }
    Ok(())
}

fn read_regular_file(path: &Path, code: &'static str) -> Result<Vec<u8>, StagingError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| error(code, "The required file is missing or unavailable."))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(error(code, "The required file must be a regular file."));
    }
    if metadata.len() > MAX_STAGED_FILE_BYTES {
        return Err(error(
            code,
            "The required file exceeds the staging size limit.",
        ));
    }
    fs::read(path).map_err(|_| error(code, "The required file could not be read."))
}

fn write_new_synced(path: &Path, bytes: &[u8]) -> Result<(), StagingError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|_| {
        error(
            "staging_write_failed",
            "A staging file could not be created.",
        )
    })?;
    file.write_all(bytes).map_err(|_| {
        error(
            "staging_write_failed",
            "A staging file could not be written.",
        )
    })?;
    file.sync_all().map_err(|_| {
        error(
            "staging_sync_failed",
            "A staging file could not be synchronized.",
        )
    })
}

fn write_atomic_new_synced(
    target: &Path,
    temporary: &Path,
    bytes: &[u8],
) -> Result<(), StagingError> {
    if let Some(parent) = target.parent() {
        match fs::symlink_metadata(temporary) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                return Err(error(
                    "staging_path_invalid",
                    "The temporary approval path must be a regular file.",
                ));
            }
            Ok(_) => fs::remove_file(temporary).map_err(|_| {
                error(
                    "approval_write_failed",
                    "An interrupted temporary approval could not be removed.",
                )
            })?,
            Err(io_error) if io_error.kind() != std::io::ErrorKind::NotFound => {
                return Err(error(
                    "approval_write_failed",
                    "The temporary approval path could not be inspected.",
                ));
            }
            Err(_) => {}
        }
        if fs::symlink_metadata(target).is_ok() {
            return Err(error(
                "approval_already_recorded",
                "An approval record already exists for this staged transaction.",
            ));
        }
        write_new_synced(temporary, bytes)?;
        process_test_checkpoint("approval_temp_synced_before_link");
        fs::hard_link(temporary, target).map_err(|_| {
            error(
                "approval_write_failed",
                "The approval record could not be committed without replacing an existing file.",
            )
        })?;
        sync_directory(parent)?;
        fs::remove_file(temporary).map_err(|_| {
            error(
                "approval_write_failed",
                "The committed temporary approval link could not be removed.",
            )
        })?;
        sync_directory(parent)
    } else {
        Err(error(
            "approval_write_failed",
            "The approval record has no transaction directory.",
        ))
    }
}

fn sync_directory(path: &Path) -> Result<(), StagingError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| {
            error(
                "staging_sync_failed",
                "A staging directory could not be synchronized.",
            )
        })
}

fn transaction_id(preview: &ChangePreview) -> String {
    let nonce = NEXT_TRANSACTION.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let seed = format!(
        "{}:{}:{}:{}:{}:{}:{}",
        preview.project_id,
        preview.project_revision,
        preview.proposal_sha256,
        preview.source_file,
        preview.before_sha256,
        preview.after_sha256,
        now + u128::from(nonce)
    );
    format!("tx-{}", &hex(&Sha256::digest(seed.as_bytes()))[..24])
}

fn valid_transaction_id(value: &str) -> bool {
    value.len() == 27
        && value.starts_with("tx-")
        && value[3..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_digest(value: &str, code: &'static str) -> Result<(), StagingError> {
    let Some(digest) = value.strip_prefix("sha256:") else {
        return Err(error(code, "A required SHA-256 digest is malformed."));
    };
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(error(code, "A required SHA-256 digest is malformed."));
    }
    Ok(())
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    left.starts_with(right) || right.starts_with(left)
}

fn receipt(manifest: &StagingManifest) -> StagingReceipt {
    StagingReceipt {
        manifest_version: manifest.manifest_version.clone(),
        transaction_id: manifest.transaction_id.clone(),
        project_id: manifest.project_id.clone(),
        project_revision: manifest.project_revision.clone(),
        proposal_sha256: manifest.proposal_sha256.clone(),
        source_file: manifest.source_file.clone(),
        before_sha256: manifest.before_sha256.clone(),
        after_sha256: manifest.after_sha256.clone(),
        operation: manifest.operation.clone(),
        state: manifest.state.clone(),
    }
}

fn sha256(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(&Sha256::digest(bytes)))
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn error(code: &'static str, message: &'static str) -> StagingError {
    StagingError { code, message }
}

fn ensure_not_cancelled(is_cancelled: &impl Fn() -> bool) -> Result<(), StagingError> {
    if is_cancelled() {
        Err(error(
            "operation_cancelled",
            "The staging operation was cancelled before it could continue.",
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgd_maker_project_core::change_set::DiffSummary;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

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
            battler_animation_id: None,
        };
        let planned_bytes =
            sgd_maker_project_core::lcf_lossless::append_database_skill(&ldb, &skill).unwrap();
        let mut preview = actor_create_preview(&project);
        preview.source_file = "RPG_RT.ldb".to_owned();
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
}
