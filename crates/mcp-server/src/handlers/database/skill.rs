use serde_json::{Value, json};
use sgd_maker_project_core::ProposalContextIndex;

pub fn validate_skill_creation_candidate(
    context: &ProposalContextIndex,
    proposal: &Value,
) -> Vec<Value> {
    if proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create") {
        return Vec::new();
    }
    let mut errors = Vec::new();
    let skill_ids = context.database_record_ids.get("skills");
    if let Some(skill_id) = proposal
        .pointer("/proposal/creation/new_skill_id")
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok())
    {
        let next_skill_id = skill_ids
            .and_then(|ids| ids.iter().next_back().copied())
            .unwrap_or(0)
            .checked_add(1);
        if skill_ids.is_some_and(|ids| ids.contains(&skill_id)) {
            errors.push(json!({
                "code": "skill_id_unavailable",
                "field": "creation.new_skill_id",
                "id": skill_id,
                "message": "O ID de habilidade proposto já está ocupado no snapshot autorizado.",
            }));
        } else if next_skill_id != Some(skill_id) {
            errors.push(json!({
                "code": "skill_id_not_next",
                "field": "creation.new_skill_id",
                "id": skill_id,
                "next_skill_id": next_skill_id,
                "message": "A criação experimental exige o próximo ID sequencial disponível no snapshot.",
            }));
        }
    }
    let creation = proposal
        .pointer("/proposal/creation")
        .and_then(Value::as_object);
    let animation_id = creation
        .and_then(|value| value.get("animation_id"))
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id > 0);
    let battler_animation_id = creation
        .and_then(|value| value.get("battler_animation_id"))
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id > 0);
    let references = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array);
    let has_ref = |category: &str, id: u32| {
        references.is_some_and(|items| {
            items
                .iter()
                .filter(|item| {
                    item.get("category").and_then(Value::as_str) == Some(category)
                        && item.get("id").and_then(Value::as_u64) == Some(u64::from(id))
                })
                .count()
                == 1
        })
    };
    if let Some(animation_id) = animation_id {
        if !context
            .database_record_ids
            .get("animations")
            .is_some_and(|ids| ids.contains(&animation_id))
        {
            errors.push(json!({
                "code": "skill_animation_not_found",
                "field": "creation.animation_id",
                "id": animation_id,
                "message": "A animação de batalha selecionada não existe no snapshot autorizado.",
            }));
        } else if !has_ref("animations", animation_id) {
            errors.push(json!({
                "code": "skill_animation_reference_mismatch",
                "field": "database_references",
                "id": animation_id,
                "message": "A animação selecionada exige exatamente uma referência correspondente em database_references.",
            }));
        }
    }
    if let Some(battler_animation_id) = battler_animation_id {
        if !context
            .database_record_ids
            .get("battler_animations")
            .is_some_and(|ids| ids.contains(&battler_animation_id))
        {
            errors.push(json!({
                "code": "skill_battler_animation_not_found",
                "field": "creation.battler_animation_id",
                "id": battler_animation_id,
                "message": "A animação de battler selecionada não existe no snapshot autorizado.",
            }));
        } else if !has_ref("battler_animations", battler_animation_id) {
            errors.push(json!({
                "code": "skill_battler_animation_reference_mismatch",
                "field": "database_references",
                "id": battler_animation_id,
                "message": "A animação de battler selecionada exige exatamente uma referência correspondente em database_references.",
            }));
        }
    }
    let expected_ref_count =
        usize::from(animation_id.is_some()) + usize::from(battler_animation_id.is_some());
    if references.is_some_and(|items| items.len() != expected_ref_count) {
        errors.push(json!({
            "code": "skill_database_references_mismatch",
            "field": "database_references",
            "message": "database_references deve listar exatamente as animações selecionadas para a habilidade.",
        }));
    }
    errors
}
