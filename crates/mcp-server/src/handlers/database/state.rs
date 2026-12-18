use serde_json::Value;
use sgd_maker_project_core::ProposalContextIndex;
use sgd_maker_project_core::change_set::database::state::validate_state_creation;

/// Thin adapter delegating state creation validation to `project-core`.
pub fn validate_state_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    validate_state_creation(context, proposal, None, "none")
}
