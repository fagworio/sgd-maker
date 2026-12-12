//! Disk staging for reviewed ChangeSet previews.
//!
//! This crate is intentionally not linked by the CLI, MCP server, or bridge. It can
//! write only to a caller-provided staging directory outside the authorized project;
//! it never applies bytes to the project. Recovery only removes incomplete bundles
//! from the staging directory; application, approval, and undo remain separate gates.

use serde::{Deserialize, Serialize};
use sgd_maker_project_core::ProjectSession;
use sgd_maker_project_core::change_set::ChangePreview;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const MANIFEST_VERSION: &str = "1.0";
const MAX_STAGED_FILE_BYTES: u64 = 256 * 1024 * 1024;
const BEFORE_FILE: &str = "before.lmu";
const AFTER_FILE: &str = "after.lmu";
const MANIFEST_FILE: &str = "manifest.json";
const PENDING_FILE: &str = ".pending.json";
const COORDINATION_LOCK_FILE: &str = ".coordination.lock";
static NEXT_TRANSACTION: AtomicU64 = AtomicU64::new(0);
static PROCESS_STAGING_LOCK: Mutex<()> = Mutex::new(());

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
    pub removed_incomplete: Vec<String>,
    pub retained_staged: Vec<String>,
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

    let target = authorized_map_path(&project_root, &preview.source_file)?;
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

    let target = authorized_map_path(&project_root, &manifest.source_file)?;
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

/// Removes only incomplete bundles in the selected project's staging bucket and
/// leaves complete `staged` bundles available for review after checking their stored
/// manifest, file hashes, and source revision. This cleanup is not an approval check;
/// `verify_staged_preview` additionally requires the receipt retained by its caller.
/// It never writes the project directory. Unknown files, symlinks, malformed markers,
/// and unverifiable completed bundles cause a fail-closed error and remain untouched.
pub fn recover_staging(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
) -> Result<RecoveryReport, StagingError> {
    recover_staging_with_cancel(project_root, staging_root, || false)
}

/// Cooperative variant used by MCP so a timed-out recovery stops between entries.
pub fn recover_staging_cancellable(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    cancelled: &AtomicBool,
) -> Result<RecoveryReport, StagingError> {
    recover_staging_with_cancel(project_root, staging_root, || {
        cancelled.load(Ordering::Acquire)
    })
}

fn recover_staging_with_cancel(
    project_root: impl AsRef<Path>,
    staging_root: impl AsRef<Path>,
    is_cancelled: impl Fn() -> bool,
) -> Result<RecoveryReport, StagingError> {
    ensure_not_cancelled(&is_cancelled)?;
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
            return Ok(RecoveryReport {
                project_id,
                removed_incomplete: Vec::new(),
                retained_staged: Vec::new(),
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
        removed_incomplete: Vec::new(),
        retained_staged: Vec::new(),
    };
    let entries = fs::read_dir(&project_bucket).map_err(|_| {
        error(
            "staging_recovery_failed",
            "The project staging bucket could not be listed.",
        )
    })?;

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

        if contents.contains(&MANIFEST_FILE.to_string()) {
            let staged_manifest = read_manifest(
                &transaction_dir.join(MANIFEST_FILE),
                "staging_manifest_invalid",
            )?;
            let expected_receipt = receipt(&staged_manifest);
            let verified = verify_staged_preview(&project_root, &staging_root, &expected_receipt)?;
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

    Ok(report)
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
    validate_map_filename(&manifest.source_file)?;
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
    validate_map_filename(&receipt.source_file)?;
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
        if ![BEFORE_FILE, AFTER_FILE, MANIFEST_FILE, PENDING_FILE].contains(&name.as_str()) {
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
            "The preview does not change the source LMU.",
        ));
    }
    if preview.planned_bytes.len() as u64 > MAX_STAGED_FILE_BYTES {
        return Err(error(
            "planned_file_too_large",
            "The planned LMU exceeds the staging size limit.",
        ));
    }
    validate_map_filename(&preview.source_file)?;
    Ok(())
}

fn authorized_map_path(root: &Path, source_file: &str) -> Result<PathBuf, StagingError> {
    validate_map_filename(source_file)?;
    let target = root.join(source_file);
    let metadata = fs::symlink_metadata(&target).map_err(|_| {
        error(
            "source_file_invalid",
            "The source LMU is missing or unavailable.",
        )
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(error(
            "source_file_invalid",
            "The source LMU must be a regular file inside the authorized project root.",
        ));
    }
    let canonical = fs::canonicalize(&target).map_err(|_| {
        error(
            "source_file_invalid",
            "The source LMU could not be canonicalized.",
        )
    })?;
    if canonical.parent() != Some(root) || canonical.file_name() != target.file_name() {
        return Err(error(
            "source_file_invalid",
            "The source LMU resolves outside its authorized project root.",
        ));
    }
    Ok(canonical)
}

fn validate_map_filename(source_file: &str) -> Result<(), StagingError> {
    let bytes = source_file.as_bytes();
    if bytes.len() != 11
        || &bytes[..3] != b"Map"
        || !bytes[3..7].iter().all(u8::is_ascii_digit)
        || &bytes[7..] != b".lmu"
    {
        return Err(error(
            "source_file_invalid",
            "Only a root-level MapNNNN.lmu source file can be staged.",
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
            operation: serde_json::json!({"operation":"event.message_line.replace"}),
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
            recover_staging_cancellable(&project.0, &staging.0, &cancelled).unwrap_err();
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

        let report = recover_staging(&project.0, &staging.0).unwrap();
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

        let report = recover_staging(&project.0, &staging.0).unwrap();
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

        let unknown = recover_staging(&project.0, &staging.0).unwrap_err();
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
        let invalid = recover_staging(&project.0, &staging.0).unwrap_err();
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

        let error = recover_staging(&project.0, &staging.0).unwrap_err();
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
        assert_eq!(error.code, "staging_manifest_mismatch");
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
}
