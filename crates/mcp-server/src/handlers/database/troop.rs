use serde_json::Value;
use sgd_maker_project_core::ProposalContextIndex;
use sgd_maker_project_core::change_set::database::troop::validate_troop_creation;

/// Thin adapter delegating troop creation validation to `project-core`.
pub fn validate_troop_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    validate_troop_creation(context, proposal, None, "none")
}
