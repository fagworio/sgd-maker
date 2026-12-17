use super::journal::*;
use super::recompute::ensure_supported_operation;
use super::{
    ApprovalReview, RecoveryReport, StagingError, TransactionAuthorizationMode, validate_review,
    verify_staged_preview,
};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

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
