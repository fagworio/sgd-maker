use serde_json::Value;
use sgd_maker_project_core::ProposalContextIndex;
use sgd_maker_project_core::change_set::database::class::validate_class_creation;

/// Thin adapter delegating class creation validation to `project-core`.
pub fn validate_class_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    validate_class_creation(context, proposal, None, "none")
}
