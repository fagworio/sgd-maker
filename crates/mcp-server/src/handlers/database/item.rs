use serde_json::Value;
use sgd_maker_project_core::ProposalContextIndex;
use sgd_maker_project_core::change_set::database::item::validate_item_creation;

/// Thin adapter delegating item creation validation to `project-core`.
pub fn validate_item_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    validate_item_creation(context, proposal, None, "none")
}
