use serde_json::Value;
use sgd_maker_project_core::ProposalContextIndex;
use sgd_maker_project_core::change_set::database::attribute::validate_attribute_creation;

/// Thin adapter delegating attribute creation validation to `project-core`.
pub fn validate_attribute_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    validate_attribute_creation(context, proposal, None, "none")
}
