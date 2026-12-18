use serde_json::Value;
use sgd_maker_project_core::ProposalContextIndex;
use sgd_maker_project_core::change_set::database::enemy::validate_enemy_creation;

/// Thin adapter delegating enemy creation validation to `project-core`.
pub fn validate_enemy_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    validate_enemy_creation(context, proposal, None, "none")
}
