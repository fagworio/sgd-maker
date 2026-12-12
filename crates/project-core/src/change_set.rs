//! Preview-only ChangeSet contract for the first experimental LMU edit.
//!
//! Planning is performed on caller-provided bytes and returns a new buffer in memory.
//! This module has no filesystem, MCP, CLI, staging, approval, or apply operation.

use crate::lcf_lossless::{LosslessEditError, replace_event_message_line};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

const CONTRACT_VERSION: &str = "1.0";
const MAX_CHANGESET_OPERATIONS: usize = 1;
const MAX_CHANGESET_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeSet {
    pub contract_version: String,
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub human_approval_required: bool,
    pub operations: Vec<ExecutableOperation>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "operation", deny_unknown_fields)]
pub enum ExecutableOperation {
    #[serde(rename = "event.message_line.replace")]
    ReplaceEventMessageLine {
        map_id: u32,
        event_id: u32,
        page_id: u32,
        command_index: usize,
        text: String,
        encoding: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSummary {
    pub first_changed_offset: usize,
    pub bytes_removed: usize,
    pub bytes_added: usize,
}

#[derive(Debug)]
pub struct ChangePreview {
    pub project_id: String,
    pub project_revision: String,
    pub proposal_sha256: String,
    pub source_file: String,
    pub before_sha256: String,
    pub after_sha256: String,
    pub diff: DiffSummary,
    pub readback_status: &'static str,
    pub staging_status: &'static str,
    pub write_applied: bool,
    pub human_approval_required: bool,
    /// Planned bytes remain in memory; callers must not publish them to a real project.
    pub planned_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeSetError {
    pub code: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for ChangeSetError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ChangeSetError {}

impl From<LosslessEditError> for ChangeSetError {
    fn from(error: LosslessEditError) -> Self {
        Self {
            code: error.code,
            message: error.message,
        }
    }
}

/// Parses and plans a one-operation ChangeSet against an authorized project snapshot.
///
/// The expected identity/revision must come from the caller's project session. The
/// proposal digest is over compact `serde_json` serialization of the parsed proposal.
/// The source filename is resolved by the caller from the authorized map record.
pub fn plan_change_set(
    change_set_json: &[u8],
    authorized_project_id: &str,
    authorized_project_revision: &str,
    proposal: &Value,
    source_file: &str,
    source_lmu: &[u8],
) -> Result<ChangePreview, ChangeSetError> {
    if change_set_json.len() > MAX_CHANGESET_BYTES {
        return Err(error(
            "changeset_too_large",
            "The ChangeSet exceeds the 64 KiB experimental limit.",
        ));
    }
    let change_set: ChangeSet = serde_json::from_slice(change_set_json).map_err(|_| {
        error(
            "changeset_invalid",
            "The ChangeSet does not match the executable contract.",
        )
    })?;
    if change_set.contract_version != CONTRACT_VERSION {
        return Err(error(
            "changeset_version_unsupported",
            "The ChangeSet contract version is not supported.",
        ));
    }
    if change_set.project_id != authorized_project_id {
        return Err(error(
            "project_identity_mismatch",
            "The ChangeSet belongs to a different authorized project.",
        ));
    }
    if change_set.project_revision != authorized_project_revision {
        return Err(error(
            "project_revision_mismatch",
            "The ChangeSet does not match the current authorized project revision.",
        ));
    }
    if !change_set.human_approval_required {
        return Err(error(
            "human_approval_required",
            "Every executable ChangeSet must require separate human approval.",
        ));
    }
    if change_set.operations.len() != MAX_CHANGESET_OPERATIONS {
        return Err(error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        ));
    }
    let proposal_sha256 = proposal_sha256(proposal)?;
    if change_set.proposal_sha256 != proposal_sha256 {
        return Err(error(
            "proposal_hash_mismatch",
            "The ChangeSet is not bound to the supplied proposal JSON.",
        ));
    }

    let operation = change_set.operations.into_iter().next().ok_or_else(|| {
        error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        )
    })?;
    let (map_id, event_id, page_id, command_index, text, encoding) = match operation {
        ExecutableOperation::ReplaceEventMessageLine {
            map_id,
            event_id,
            page_id,
            command_index,
            text,
            encoding,
        } => (map_id, event_id, page_id, command_index, text, encoding),
    };
    if command_index > u32::MAX as usize {
        return Err(error(
            "command_index_out_of_range",
            "The event command index exceeds the supported u32 range.",
        ));
    }
    let expected_file = format!("Map{map_id:04}.lmu");
    if source_file
        .chars()
        .any(|character| matches!(character, '/' | '\\'))
        || !source_file.eq_ignore_ascii_case(&expected_file)
    {
        return Err(error(
            "map_file_mismatch",
            "The supplied authorized LMU filename does not match the ChangeSet map ID.",
        ));
    }

    let before_sha256 = sha256(source_lmu);
    let planned_bytes = replace_event_message_line(
        source_lmu,
        event_id,
        page_id,
        command_index,
        &text,
        &encoding,
    )?;
    let after_sha256 = sha256(&planned_bytes);
    let diff = binary_diff_summary(source_lmu, &planned_bytes);
    Ok(ChangePreview {
        project_id: change_set.project_id,
        project_revision: change_set.project_revision,
        proposal_sha256,
        source_file: source_file.to_string(),
        before_sha256,
        after_sha256,
        diff,
        readback_status: "structural_pass",
        staging_status: "not_staged",
        write_applied: false,
        human_approval_required: true,
        planned_bytes,
    })
}

pub fn proposal_sha256(proposal: &Value) -> Result<String, ChangeSetError> {
    let bytes = serde_json::to_vec(proposal).map_err(|_| {
        error(
            "proposal_serialization_failed",
            "The proposal could not be serialized for ChangeSet binding.",
        )
    })?;
    Ok(sha256(&bytes))
}

fn binary_diff_summary(before: &[u8], after: &[u8]) -> DiffSummary {
    let prefix = before
        .iter()
        .zip(after)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(after[prefix..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    DiffSummary {
        first_changed_offset: prefix,
        bytes_removed: before.len().saturating_sub(prefix + suffix),
        bytes_added: after.len().saturating_sub(prefix + suffix),
    }
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(71);
    encoded.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

fn error(code: &'static str, message: &'static str) -> ChangeSetError {
    ChangeSetError { code, message }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcf_lossless::tests::fixture_lmu_for_changeset;
    use serde_json::json;

    fn proposal() -> Value {
        json!({
            "contract_version": "1.0",
            "kind": "event",
            "title": "Dialog line change",
        })
    }

    fn change_set(proposal: &Value) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "project_revision": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "proposal_sha256": proposal_sha256(proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "event.message_line.replace",
                "map_id": 1,
                "event_id": 7,
                "page_id": 1,
                "command_index": 1,
                "text": "Bem-vindo.",
                "encoding": "windows-1252",
            }],
        }))
        .unwrap()
    }

    #[test]
    fn plan_is_bound_to_project_revision_and_proposal_and_has_no_write_effect() {
        let proposal = proposal();
        let planned = plan_change_set(
            &change_set(&proposal),
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            &proposal,
            "MAP0001.lmu",
            &fixture_lmu_for_changeset(),
        )
        .unwrap();

        assert_ne!(planned.before_sha256, planned.after_sha256);
        assert!(planned.diff.bytes_added > 0);
        assert_eq!(planned.readback_status, "structural_pass");
        assert_eq!(planned.staging_status, "not_staged");
        assert!(!planned.write_applied);
        assert!(planned.human_approval_required);
        assert_eq!(planned.source_file, "MAP0001.lmu");
    }

    #[test]
    fn rejects_stale_identity_revision_proposal_hash_and_unapproved_contract() {
        let proposal = proposal();
        let base = change_set(&proposal);
        let source = fixture_lmu_for_changeset();
        let identity_error = plan_change_set(
            &base,
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            &proposal,
            "Map0001.lmu",
            &source,
        )
        .unwrap_err();
        assert_eq!(identity_error.code, "project_identity_mismatch");

        let stale_revision = plan_change_set(
            &base,
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            &proposal,
            "Map0001.lmu",
            &source,
        )
        .unwrap_err();
        assert_eq!(stale_revision.code, "project_revision_mismatch");

        let hash_error = plan_change_set(
            &base,
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            &json!({ "different": true }),
            "Map0001.lmu",
            &source,
        )
        .unwrap_err();
        assert_eq!(hash_error.code, "proposal_hash_mismatch");

        let unapproved = String::from_utf8(base).unwrap().replace(
            "\"human_approval_required\":true",
            "\"human_approval_required\":false",
        );
        let approval_error = plan_change_set(
            unapproved.as_bytes(),
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            &proposal,
            "Map0001.lmu",
            &source,
        )
        .unwrap_err();
        assert_eq!(approval_error.code, "human_approval_required");
    }

    #[test]
    fn rejects_another_map_path_and_multi_operation_batch() {
        let proposal = proposal();
        let base = change_set(&proposal);
        let path_error = plan_change_set(
            &base,
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            &proposal,
            "../Map0001.lmu",
            &fixture_lmu_for_changeset(),
        )
        .unwrap_err();
        assert_eq!(path_error.code, "map_file_mismatch");

        let mut multiple: Value = serde_json::from_slice(&base).unwrap();
        let first = multiple["operations"][0].clone();
        multiple["operations"].as_array_mut().unwrap().push(first);
        let multiple = serde_json::to_vec(&multiple).unwrap();
        let count_error = plan_change_set(
            &multiple,
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            &proposal,
            "Map0001.lmu",
            &fixture_lmu_for_changeset(),
        )
        .unwrap_err();
        assert_eq!(count_error.code, "operation_count_unsupported");
    }
}
