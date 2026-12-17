use super::recompute::{
    ensure_supported_operation, validate_encoding_serialization_proof,
    validate_operation_source_binding,
};
use super::{
    ApplicationReceipt, ApprovalReview, HumanApprovalReceipt, NEXT_TRANSACTION,
    PROCESS_STAGING_LOCK, QaAutomaticAuthorizationReceipt, StagingError, StagingReceipt,
    TransactionAuthorization, TransactionAuthorizationMode, process_test_checkpoint,
};
use serde::{Deserialize, Serialize};
use sgd_maker_project_core::ProjectSession;
use sgd_maker_project_core::change_set::ChangePreview;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::MutexGuard;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const MANIFEST_VERSION: &str = "1.0";
pub(super) const MAX_STAGED_FILE_BYTES: u64 = 256 * 1024 * 1024;
pub(super) const MAX_ENCODING_LINEAGE_TRANSACTIONS: usize = 256;
pub(super) const MAX_STAGING_BUCKET_ENTRIES: usize = 4096;
pub(super) const BEFORE_FILE: &str = "before.lmu";
pub(super) const AFTER_FILE: &str = "after.lmu";
pub(super) const MANIFEST_FILE: &str = "manifest.json";
pub(super) const APPROVAL_FILE: &str = "approval.json";
pub(super) const APPROVAL_TEMP_FILE: &str = ".approval.tmp";
pub(super) const QA_AUTHORIZATION_FILE: &str = "qa_authorization.json";
pub(super) const QA_AUTHORIZATION_TEMP_FILE: &str = ".qa_authorization.tmp";
pub(super) const QA_AUTOMATIC_CONNECTION: &str = "sgd-maker-r03-qa";
pub(super) const JOURNAL_FILE: &str = "journal.json";
pub(super) const JOURNAL_TEMP_FILE: &str = ".journal.tmp";
pub(super) const PENDING_FILE: &str = ".pending.json";
pub(super) const COORDINATION_LOCK_FILE: &str = ".coordination.lock";

pub(super) struct BucketLock {
    _file: File,
    _process_guard: MutexGuard<'static, ()>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StagingManifest {
    pub(super) manifest_version: String,
    pub(super) transaction_id: String,
    pub(super) project_id: String,
    pub(super) project_revision: String,
    pub(super) proposal_sha256: String,
    pub(super) source_file: String,
    pub(super) before_sha256: String,
    pub(super) after_sha256: String,
    pub(super) state: String,
    pub(super) operation: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TransactionJournal {
    pub(super) journal_version: String,
    pub(super) transaction_id: String,
    pub(super) project_id: String,
    pub(super) project_revision: String,
    pub(super) proposal_sha256: String,
    pub(super) operation: serde_json::Value,
    pub(super) source_file: String,
    pub(super) before_sha256: String,
    pub(super) after_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) approval_sha256: Option<String>,
    #[serde(default)]
    pub(super) authorization_mode: String,
    #[serde(default)]
    pub(super) authorization_sha256: String,
    pub(super) state: String,
    pub(super) planned_applied_revision: Option<String>,
    pub(super) applied_revision: Option<String>,
    pub(super) updated_at_unix_ms: u128,
    pub(super) events: Vec<JournalEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct JournalEvent {
    pub(super) state: String,
    pub(super) at_unix_ms: u128,
    pub(super) project_revision: Option<String>,
    pub(super) source_sha256: String,
}

/// Stores exact before/after LMU bytes under `staging_root`, without changing the
/// project. The caller must pass a preview created from the authorized Project Core
/// session. The staging directory must already exist and must be outside the project.
///
pub(super) fn read_approval(directory: &Path) -> Result<HumanApprovalReceipt, StagingError> {
    let bytes = read_regular_file(&directory.join(APPROVAL_FILE), "approval_missing")?;
    serde_json::from_slice(&bytes).map_err(|_| {
        error(
            "approval_record_invalid",
            "The approval record is malformed or uses an unsupported version.",
        )
    })
}

pub(super) fn read_qa_authorization(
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

pub(super) fn authorization_mode_from_contents(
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

pub(super) fn read_transaction_authorization(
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

pub(super) fn verify_approval(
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

pub(super) fn verify_qa_authorization(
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

pub(super) fn verify_transaction_authorization(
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

pub(super) fn approval_review_for(approval: &HumanApprovalReceipt) -> ApprovalReview {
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

pub(super) fn qa_review_for(authorization: &QaAutomaticAuthorizationReceipt) -> ApprovalReview {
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

pub(super) fn authorization_mode_label(mode: TransactionAuthorizationMode) -> &'static str {
    match mode {
        TransactionAuthorizationMode::HumanApproval => "human_approval",
        TransactionAuthorizationMode::QaAutomatic => "qa_automatic",
    }
}

pub(super) fn authorization_hash_error_code(mode: TransactionAuthorizationMode) -> &'static str {
    match mode {
        TransactionAuthorizationMode::HumanApproval => "approval_hash_invalid",
        TransactionAuthorizationMode::QaAutomatic => "qa_authorization_hash_invalid",
    }
}

pub(super) fn authorization_review_error_code(mode: TransactionAuthorizationMode) -> &'static str {
    match mode {
        TransactionAuthorizationMode::HumanApproval => "approval_review_mismatch",
        TransactionAuthorizationMode::QaAutomatic => "qa_authorization_review_mismatch",
    }
}

pub(super) fn validate_connection_name(connection_name: &str) -> Result<(), StagingError> {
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

pub(super) fn approval_digest(approval: &HumanApprovalReceipt) -> Result<String, StagingError> {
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

pub(super) fn qa_authorization_digest(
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

pub(super) fn journal_from_manifest(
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

pub(super) fn journal_event(
    state: &str,
    revision: Option<&str>,
    source_sha256: &str,
) -> JournalEvent {
    JournalEvent {
        state: state.to_owned(),
        at_unix_ms: unix_time_millis(),
        project_revision: revision.map(str::to_owned),
        source_sha256: source_sha256.to_owned(),
    }
}

pub(super) fn read_journal(directory: &Path) -> Result<TransactionJournal, StagingError> {
    let bytes = read_regular_file(&directory.join(JOURNAL_FILE), "transaction_journal_invalid")?;
    serde_json::from_slice(&bytes).map_err(|_| {
        error(
            "transaction_journal_invalid",
            "The transaction journal is malformed or unsupported.",
        )
    })
}

pub(super) fn write_journal(
    directory: &Path,
    journal: &TransactionJournal,
) -> Result<(), StagingError> {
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

pub(super) fn validate_journal(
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

pub(super) fn application_receipt(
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

pub(super) fn atomic_replace_project_file(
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

pub(super) fn ensure_editor_closed() -> Result<(), StagingError> {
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

pub(super) fn is_rpgmaker_process_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "rpg2003.exe" | "rpg_rt.exe"
    )
}

pub(super) fn remove_regular_file_if_present(path: &Path) -> Result<bool, StagingError> {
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

pub(super) fn unix_time_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}

pub(super) fn manifest_from_preview(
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

pub(super) fn read_manifest(
    path: &Path,
    code: &'static str,
) -> Result<StagingManifest, StagingError> {
    let bytes = read_regular_file(path, code)?;
    serde_json::from_slice(&bytes)
        .map_err(|_| error(code, "The staging manifest is malformed or unsupported."))
}

pub(super) fn validate_manifest_identity(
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

pub(super) fn validate_receipt(receipt: &StagingReceipt) -> Result<(), StagingError> {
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

pub(super) fn pending_matches_receipt(
    manifest: &StagingManifest,
    receipt: &StagingReceipt,
) -> bool {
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

pub(super) fn transaction_contents(directory: &Path) -> Result<Vec<String>, StagingError> {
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

pub(super) fn open_project_session(root: &Path) -> Result<ProjectSession, StagingError> {
    ProjectSession::open(root).map_err(|_| {
        error(
            "project_snapshot_invalid",
            "The authorized project snapshot could not be read consistently.",
        )
    })
}

pub(super) fn ensure_project_revision(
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

pub(super) fn validate_preview(preview: &ChangePreview) -> Result<(), StagingError> {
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

pub(super) fn authorized_transaction_source_path(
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

pub(super) fn validate_transaction_source_filename(source_file: &str) -> Result<(), StagingError> {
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

pub(super) fn canonical_directory(
    path: &Path,
    code: &'static str,
) -> Result<PathBuf, StagingError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| error(code, "The required directory is missing or unavailable."))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(error(code, "The path must be a non-symlink directory."));
    }
    fs::canonicalize(path).map_err(|_| error(code, "The directory could not be canonicalized."))
}

pub(super) fn ensure_child_directory(parent: &Path, child: &Path) -> Result<(), StagingError> {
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

pub(super) fn validate_child_directory(parent: &Path, child: &Path) -> Result<(), StagingError> {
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

pub(super) fn acquire_bucket_lock(bucket: &Path) -> Result<BucketLock, StagingError> {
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

pub(super) fn ensure_plain_directory(path: &Path) -> Result<(), StagingError> {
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

pub(super) fn read_regular_file(path: &Path, code: &'static str) -> Result<Vec<u8>, StagingError> {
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

pub(super) fn write_new_synced(path: &Path, bytes: &[u8]) -> Result<(), StagingError> {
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

pub(super) fn write_atomic_new_synced(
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

pub(super) fn sync_directory(path: &Path) -> Result<(), StagingError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| {
            error(
                "staging_sync_failed",
                "A staging directory could not be synchronized.",
            )
        })
}

pub(super) fn transaction_id(preview: &ChangePreview) -> String {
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

pub(super) fn valid_transaction_id(value: &str) -> bool {
    value.len() == 27
        && value.starts_with("tx-")
        && value[3..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn validate_digest(value: &str, code: &'static str) -> Result<(), StagingError> {
    let Some(digest) = value.strip_prefix("sha256:") else {
        return Err(error(code, "A required SHA-256 digest is malformed."));
    };
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(error(code, "A required SHA-256 digest is malformed."));
    }
    Ok(())
}

pub(super) fn paths_overlap(left: &Path, right: &Path) -> bool {
    left.starts_with(right) || right.starts_with(left)
}

pub(super) fn receipt(manifest: &StagingManifest) -> StagingReceipt {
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

pub(super) fn sha256(bytes: &[u8]) -> String {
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

pub(super) fn error(code: &'static str, message: &'static str) -> StagingError {
    StagingError { code, message }
}

pub(super) fn ensure_not_cancelled(is_cancelled: &impl Fn() -> bool) -> Result<(), StagingError> {
    if is_cancelled() {
        Err(error(
            "operation_cancelled",
            "The staging operation was cancelled before it could continue.",
        ))
    } else {
        Ok(())
    }
}
