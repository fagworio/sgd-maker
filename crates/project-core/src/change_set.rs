//! Preview-only ChangeSet contract for the first experimental LMU edit.
//!
//! Planning is performed on caller-provided bytes and returns a new buffer in memory.
//! This module has no filesystem, MCP, CLI, staging, approval, or apply operation.

use crate::lcf_lossless::{LosslessEditError, replace_event_message_line};
use serde::Deserialize;
use serde_json::{Value, json};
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
    #[serde(rename = "event.npc.create_from_template")]
    CreateNpcFromTemplate {
        map_id: u32,
        source_event_id: u32,
        new_event_id: u32,
        name: String,
        x: u32,
        y: u32,
        page_id: u32,
        command_index: usize,
        dialogue_line: String,
        encoding: String,
    },
}

pub struct ChangeSetContext<'a> {
    pub project_id: &'a str,
    pub project_revision: &'a str,
    pub proposal: &'a Value,
    pub map_id: u32,
    pub source_file: &'a str,
    pub effective_encoding: Option<&'a str>,
    pub source_lmu: &'a [u8],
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
    pub operation: Value,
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
    context: &ChangeSetContext<'_>,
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
    if change_set.project_id != context.project_id {
        return Err(error(
            "project_identity_mismatch",
            "The ChangeSet belongs to a different authorized project.",
        ));
    }
    if change_set.project_revision != context.project_revision {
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
    let proposal_sha256 = proposal_sha256(context.proposal)?;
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
    let operation_map_id = match &operation {
        ExecutableOperation::ReplaceEventMessageLine { map_id, .. }
        | ExecutableOperation::CreateNpcFromTemplate { map_id, .. } => *map_id,
    };
    if context.map_id != operation_map_id {
        return Err(error(
            "map_identity_mismatch",
            "The ChangeSet map ID does not match the authorized map snapshot.",
        ));
    }
    let expected_file = format!("Map{operation_map_id:04}.lmu");
    if context
        .source_file
        .chars()
        .any(|character| matches!(character, '/' | '\\'))
        || !context.source_file.eq_ignore_ascii_case(&expected_file)
    {
        return Err(error(
            "map_file_mismatch",
            "The supplied authorized LMU filename does not match the ChangeSet map ID.",
        ));
    }
    let (planned_bytes, operation_summary) = match operation {
        ExecutableOperation::ReplaceEventMessageLine {
            event_id,
            page_id,
            command_index,
            text,
            encoding,
            ..
        } => {
            validate_command_index(command_index)?;
            let encoding_validation =
                validate_project_encoding(&text, &encoding, context.effective_encoding)?;
            let planned = replace_event_message_line(
                context.source_lmu,
                event_id,
                page_id,
                command_index,
                &text,
                &encoding,
            )?;
            (
                planned,
                json!({
                    "operation": "event.message_line.replace",
                    "event_id": event_id,
                    "page_id": page_id,
                    "command_index": command_index,
                    "text": text,
                    "encoding": encoding,
                    "encoding_validation": encoding_validation,
                }),
            )
        }
        ExecutableOperation::CreateNpcFromTemplate { .. } => {
            return Err(error(
                "npc_template_behavior_inheritance_unsupported",
                "Creating an NPC by cloning an existing event is disabled because the source pages and commands would carry unrequested behavior.",
            ));
        }
    };
    let before_sha256 = sha256(context.source_lmu);
    let after_sha256 = sha256(&planned_bytes);
    let diff = binary_diff_summary(context.source_lmu, &planned_bytes);
    Ok(ChangePreview {
        project_id: change_set.project_id,
        project_revision: change_set.project_revision,
        proposal_sha256,
        source_file: context.source_file.to_string(),
        operation: operation_summary,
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

pub fn target_map_id(change_set_json: &[u8]) -> Result<u32, ChangeSetError> {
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
    if change_set.operations.len() != MAX_CHANGESET_OPERATIONS {
        return Err(error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        ));
    }
    match change_set.operations.into_iter().next() {
        Some(ExecutableOperation::ReplaceEventMessageLine { map_id, .. })
        | Some(ExecutableOperation::CreateNpcFromTemplate { map_id, .. }) => Ok(map_id),
        None => Err(error(
            "operation_count_unsupported",
            "The experimental planner accepts exactly one operation.",
        )),
    }
}

fn validate_command_index(command_index: usize) -> Result<(), ChangeSetError> {
    if command_index > u32::MAX as usize {
        return Err(error(
            "command_index_out_of_range",
            "The event command index exceeds the supported u32 range.",
        ));
    }
    Ok(())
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

fn validate_project_encoding(
    text: &str,
    requested_encoding: &str,
    effective_encoding: Option<&str>,
) -> Result<&'static str, ChangeSetError> {
    let requested = encoding_rs::Encoding::for_label(requested_encoding.trim().as_bytes())
        .ok_or_else(|| {
            error(
                "encoding_unsupported",
                "The requested text encoding is unsupported.",
            )
        })?;
    match effective_encoding {
        Some("ambiguous") => Err(error(
            "project_encoding_ambiguous",
            "RPG_RT.ini declares conflicting project encodings.",
        )),
        Some(value) if value.starts_with("unsupported:") => Err(error(
            "project_encoding_unsupported",
            "RPG_RT.ini declares an encoding unsupported by this build.",
        )),
        Some(value) if value.eq_ignore_ascii_case(requested.name()) => Ok("declared_and_matched"),
        Some(_) => Err(error(
            "project_encoding_mismatch",
            "The ChangeSet encoding does not match the project encoding declared in RPG_RT.ini.",
        )),
        None if text.is_ascii() => Ok("ascii_safe_encoding_unverified"),
        None => Err(error(
            "project_encoding_unverified",
            "Non-ASCII dialogue is blocked because RPG_RT.ini does not declare the effective project encoding.",
        )),
    }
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

    fn planning_context<'a>(proposal: &'a Value, source_lmu: &'a [u8]) -> ChangeSetContext<'a> {
        ChangeSetContext {
            project_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            project_revision: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            proposal,
            map_id: 1,
            source_file: "Map0001.lmu",
            effective_encoding: None,
            source_lmu,
        }
    }

    #[test]
    fn project_encoding_requires_a_declared_match_for_non_ascii_text() {
        assert_eq!(
            validate_project_encoding("Hello", "windows-1252", None).unwrap(),
            "ascii_safe_encoding_unverified"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", None)
                .unwrap_err()
                .code,
            "project_encoding_unverified"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("windows-1252")).unwrap(),
            "declared_and_matched"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("Shift_JIS"))
                .unwrap_err()
                .code,
            "project_encoding_mismatch"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("unsupported:cp9999"))
                .unwrap_err()
                .code,
            "project_encoding_unsupported"
        );
        assert_eq!(
            validate_project_encoding("Olá", "windows-1252", Some("ambiguous"))
                .unwrap_err()
                .code,
            "project_encoding_ambiguous"
        );
    }

    #[test]
    fn plan_is_bound_to_project_revision_and_proposal_and_has_no_write_effect() {
        let proposal = proposal();
        let source = fixture_lmu_for_changeset();
        let context = planning_context(&proposal, &source);
        let planned = plan_change_set(&change_set(&proposal), &context).unwrap();

        assert_ne!(planned.before_sha256, planned.after_sha256);
        assert!(planned.diff.bytes_added > 0);
        assert_eq!(planned.readback_status, "structural_pass");
        assert_eq!(planned.staging_status, "not_staged");
        assert!(!planned.write_applied);
        assert!(planned.human_approval_required);
        assert_eq!(planned.source_file, "Map0001.lmu");
        assert_eq!(planned.operation["operation"], "event.message_line.replace");
    }

    #[test]
    fn rejects_stale_identity_revision_proposal_hash_and_unapproved_contract() {
        let proposal = proposal();
        let base = change_set(&proposal);
        let source = fixture_lmu_for_changeset();
        let mut context = planning_context(&proposal, &source);
        context.project_id =
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
        let identity_error = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(identity_error.code, "project_identity_mismatch");

        context.project_id =
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        context.project_revision =
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
        let stale_revision = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(stale_revision.code, "project_revision_mismatch");

        context.project_revision =
            "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let different_proposal = json!({ "different": true });
        context.proposal = &different_proposal;
        let hash_error = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(hash_error.code, "proposal_hash_mismatch");

        context.proposal = &proposal;
        let unapproved = String::from_utf8(base).unwrap().replace(
            "\"human_approval_required\":true",
            "\"human_approval_required\":false",
        );
        let approval_error = plan_change_set(unapproved.as_bytes(), &context).unwrap_err();
        assert_eq!(approval_error.code, "human_approval_required");
    }

    #[test]
    fn rejects_another_map_path_and_multi_operation_batch() {
        let proposal = proposal();
        let base = change_set(&proposal);
        let source = fixture_lmu_for_changeset();
        let mut context = planning_context(&proposal, &source);
        context.source_file = "../Map0001.lmu";
        let path_error = plan_change_set(&base, &context).unwrap_err();
        assert_eq!(path_error.code, "map_file_mismatch");

        let mut multiple: Value = serde_json::from_slice(&base).unwrap();
        let first = multiple["operations"][0].clone();
        multiple["operations"].as_array_mut().unwrap().push(first);
        let multiple = serde_json::to_vec(&multiple).unwrap();
        let count_error =
            plan_change_set(&multiple, &planning_context(&proposal, &source)).unwrap_err();
        assert_eq!(count_error.code, "operation_count_unsupported");
    }

    #[test]
    fn npc_template_clone_is_rejected_until_unrequested_behavior_can_be_removed() {
        let proposal = json!({
            "contract_version": "1.0",
            "kind": "npc",
            "title": "Create QA NPC",
            "proposal": { "name": "Guardiao QA", "map_id": 1, "x": 4, "y": 5 }
        });
        let mut changeset: Value = serde_json::from_slice(&change_set(&proposal)).unwrap();
        changeset["operations"][0] = json!({
            "operation": "event.npc.create_from_template",
            "map_id": 1,
            "source_event_id": 7,
            "new_event_id": 8,
            "name": "Guardiao QA",
            "x": 4,
            "y": 5,
            "page_id": 1,
            "command_index": 1,
            "dialogue_line": "Bem-vindo, viajante!",
            "encoding": "windows-1252"
        });
        let changeset = serde_json::to_vec(&changeset).unwrap();
        let source = fixture_lmu_for_changeset();
        let context = planning_context(&proposal, &source);
        assert_eq!(
            plan_change_set(&changeset, &context).unwrap_err().code,
            "npc_template_behavior_inheritance_unsupported"
        );
    }
}
