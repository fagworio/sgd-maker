use super::{ChangeSetContext, ChangeSetError, DiffSummary};
use crate::lcf_lossless::{NpcMovement, NpcMovementRoute};
use crate::npc_authoring::{NpcCandidatePlan, NpcGraphicReference, NpcLayer};
use crate::passability::Position;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(super) fn encoding_serialization_proof(
    requested_encoding: &str,
    context: &ChangeSetContext<'_>,
    validation: &str,
) -> Value {
    json!({
        "contract_version": "1.0",
        "requested_encoding": requested_encoding,
        "effective_encoding": context.effective_encoding,
        "source": context.effective_encoding_source,
        "evidence_sha256": if matches!(
            context.effective_encoding_source,
            "editor_runtime_evidence" | "editor_runtime_evidence_continuity"
        ) {
            context.encoding_evidence_sha256
        } else {
            None
        },
        "validation": validation,
    })
}

pub(super) fn validate_encoding_evidence_linkage(
    context: &ChangeSetContext<'_>,
) -> Result<(), ChangeSetError> {
    if matches!(
        context.effective_encoding_source,
        "editor_runtime_evidence" | "editor_runtime_evidence_continuity"
    ) && !context
        .encoding_evidence_sha256
        .is_some_and(is_sha256_identifier_for_change_set)
    {
        return Err(error(
            "encoding_evidence_missing",
            "Editor/runtime encoding evidence must be linked to the planned serialization.",
        ));
    }
    Ok(())
}

pub(super) fn is_sha256_identifier_for_change_set(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

pub(super) struct NpcCandidateLinkage<'a> {
    pub(super) project_id: &'a str,
    pub(super) project_revision: &'a str,
    pub(super) map_id: u32,
    pub(super) event_id: u32,
    pub(super) name: &'a str,
    pub(super) position: Position,
    pub(super) layer: NpcLayer,
    pub(super) graphic: &'a NpcGraphicReference,
    pub(super) movement: NpcMovement,
    pub(super) movement_route: Option<&'a NpcMovementRoute>,
}

pub(super) fn validate_npc_candidate_linkage(
    candidate: &NpcCandidatePlan,
    linkage: NpcCandidateLinkage<'_>,
) -> Result<(), ChangeSetError> {
    let page_matches = candidate
        .candidate
        .pages
        .as_slice()
        .first()
        .is_some_and(|page| {
            candidate.candidate.pages.len() == 1
                && page.id == 1
                && page.condition == "unconditional"
                && page.movement
                    == match linkage.movement {
                        NpcMovement::Stationary => "stationary",
                        NpcMovement::CustomRoute => "custom_route",
                    }
                && page.movement_route.as_ref() == linkage.movement_route
                && page.trigger == "action"
                && page.layer == linkage.layer
                && page.graphic.as_ref() == Some(linkage.graphic)
                && matches!(
                    page.interaction,
                    crate::npc_authoring::NpcInteractionPlan::NoCommands
                )
        });
    let linked_to_current_snapshot = candidate.project_id == linkage.project_id
        && candidate.project_revision == linkage.project_revision
        && candidate.candidate.map_id == linkage.map_id
        && candidate.candidate.id == linkage.event_id
        && candidate.candidate.name == linkage.name
        && candidate.candidate.position == linkage.position
        && page_matches
        && candidate.passability.status == "PASSABLE"
        && candidate.passability.occupancy == "PASSABLE"
        && candidate.passability.entry == "PASSABLE"
        && candidate.passability.interaction_access == "PASSABLE"
        && candidate
            .passability
            .reachable_interaction_position
            .is_some()
        && candidate.preservation.preservation_verified
        && candidate.preservation.before_events_sha256
            == candidate.preservation.after_events_sha256
        && candidate.output_scope == "memory_only"
        && !candidate.lcf_bytes_created
        && !candidate.write_applied
        && candidate.human_review_required;
    if !linked_to_current_snapshot {
        return Err(error(
            "npc_candidate_mismatch",
            "The NPC ChangeSet does not exactly match the validated, passable candidate for the current project snapshot.",
        ));
    }
    Ok(())
}

pub(super) fn validate_message_replacement_linkage(
    proposal: &Value,
    map_id: u32,
    event_id: u32,
    page_id: u32,
    command_index: usize,
    text: &str,
) -> Result<(), ChangeSetError> {
    let target = proposal.get("proposal");
    let matches = proposal.get("kind").and_then(Value::as_str) == Some("event")
        && target
            .and_then(|value| value.get("map_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(map_id))
        && target
            .and_then(|value| value.get("target_event_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(event_id))
        && target
            .and_then(|value| value.get("target_page_id"))
            .and_then(Value::as_u64)
            == Some(u64::from(page_id))
        && u64::try_from(command_index).ok()
            == target
                .and_then(|value| value.get("target_command_index"))
                .and_then(Value::as_u64)
        && target
            .and_then(|value| value.get("dialogue_text"))
            .and_then(Value::as_str)
            == Some(text);
    if !matches {
        return Err(error(
            "message_replacement_mismatch",
            "The dialogue replacement target and exact text must match the reviewed event proposal.",
        ));
    }
    Ok(())
}

pub(super) fn npc_layer_code(layer: NpcLayer) -> u8 {
    match layer {
        NpcLayer::Below => 0,
        NpcLayer::Same => 1,
        NpcLayer::Above => 2,
    }
}

pub(super) fn validate_command_index(command_index: usize) -> Result<(), ChangeSetError> {
    if command_index > u32::MAX as usize {
        return Err(error(
            "command_index_out_of_range",
            "The event command index exceeds the supported u32 range.",
        ));
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn validate_project_encoding(
    text: &str,
    requested_encoding: &str,
    effective_encoding: Option<&str>,
) -> Result<&'static str, ChangeSetError> {
    validate_project_encoding_with_source(
        text,
        requested_encoding,
        effective_encoding,
        "rpg_rt_ini",
    )
}

pub(super) fn validate_project_encoding_with_source(
    text: &str,
    requested_encoding: &str,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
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
        Some(value) if value.eq_ignore_ascii_case(requested.name()) => {
            match effective_encoding_source {
                "editor_runtime_evidence" => Ok("editor_runtime_evidence_matched"),
                "editor_runtime_evidence_continuity" => {
                    Ok("editor_runtime_evidence_continuity_verified")
                }
                _ => Ok("rpg_rt_ini_declared_and_matched"),
            }
        }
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

pub(super) fn binary_diff_summary(before: &[u8], after: &[u8]) -> DiffSummary {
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

pub(super) fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(71);
    encoded.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

pub(super) fn error(code: &'static str, message: &'static str) -> ChangeSetError {
    ChangeSetError { code, message }
}
