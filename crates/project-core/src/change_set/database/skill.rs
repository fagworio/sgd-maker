use super::super::{ChangeSetError, ExecutableOperation, error};
use crate::lcf_lossless::NewDatabaseSkill;
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) fn default_skill_switch_id() -> u32 {
    1
}

pub(crate) fn default_true() -> bool {
    true
}

pub(crate) fn default_skill_variance() -> u8 {
    4
}

pub(crate) fn default_skill_hit() -> u8 {
    100
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_skill_creation_linkage(
    proposal: &Value,
    skill_id: u32,
    name: &str,
    skill_type: u32,
    scope: u8,
    sp_cost: u16,
    animation_id: u32,
    battler_animation_id: Option<u32>,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("skill")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'skill' and action 'create' for database.skill.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The skill proposal must contain a typed creation object.",
        ));
    };
    let expected_database_references = [(Some("animations"), Some(animation_id))]
        .into_iter()
        .chain([(Some("battler_animations"), battler_animation_id)])
        .filter_map(|(category, id)| Some((category?, id?)))
        .collect::<BTreeSet<_>>();
    let proposal_database_references = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let category = item.get("category").and_then(Value::as_str)?;
                    let id = item
                        .get("id")
                        .and_then(Value::as_u64)
                        .and_then(|id| u32::try_from(id).ok())?;
                    Some((category, id))
                })
                .collect::<BTreeSet<_>>()
        });
    let database_references_match = proposal_database_references
        .as_ref()
        .is_some_and(|refs| refs == &expected_database_references)
        && proposal
            .pointer("/proposal/database_references")
            .and_then(Value::as_array)
            .is_some_and(|items| items.len() == expected_database_references.len());
    let battler_match = match battler_animation_id {
        Some(id) => {
            creation.get("battler_animation_id").and_then(Value::as_u64) == Some(u64::from(id))
        }
        None => creation
            .get("battler_animation_id")
            .is_none_or(Value::is_null),
    };
    if creation.get("new_skill_id").and_then(Value::as_u64) != Some(u64::from(skill_id))
        || creation.get("name").and_then(Value::as_str) != Some(name)
        || creation.get("skill_type").and_then(Value::as_u64) != Some(u64::from(skill_type))
        || creation.get("scope").and_then(Value::as_u64) != Some(u64::from(scope))
        || creation.get("sp_cost").and_then(Value::as_u64) != Some(u64::from(sp_cost))
        || creation.get("animation_id").and_then(Value::as_u64) != Some(u64::from(animation_id))
        || creation.get("default_profile").and_then(Value::as_str)
            != Some("rpgmaker2003-steam-1.1.2.1-skill-v1")
        || !battler_match
        || !database_references_match
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet skill fields and database references must match the reviewed skill proposal.",
        ));
    }
    Ok(())
}

/// Parses a `database.skill.create` JSON operation into a lossless [`NewDatabaseSkill`].
pub fn parse_skill_create_operation<'a>(
    operation: &'a ExecutableOperation,
) -> Result<NewDatabaseSkill<'a>, ChangeSetError> {
    match operation {
        ExecutableOperation::CreateSkill {
            new_skill_id,
            name,
            description,
            using_message1,
            using_message2,
            failure_message,
            skill_type,
            sp_type,
            sp_percent,
            sp_cost,
            scope,
            switch_id,
            animation_id,
            occasion_field,
            occasion_battle,
            physical_rate,
            magical_rate,
            variance,
            power,
            hit,
            affect_hp,
            affect_sp,
            affect_attack,
            affect_defense,
            affect_spirit,
            affect_agility,
            absorb_damage,
            ignore_defense,
            battler_animation_id,
            ..
        } => Ok(NewDatabaseSkill {
            id: *new_skill_id,
            name,
            description,
            using_message1,
            using_message2,
            failure_message: *failure_message,
            skill_type: *skill_type,
            sp_type: *sp_type,
            sp_percent: *sp_percent,
            sp_cost: *sp_cost,
            scope: *scope,
            switch_id: *switch_id,
            animation_id: *animation_id,
            occasion_field: *occasion_field,
            occasion_battle: *occasion_battle,
            physical_rate: *physical_rate,
            magical_rate: *magical_rate,
            variance: *variance,
            power: *power,
            hit: *hit,
            affect_hp: *affect_hp,
            affect_sp: *affect_sp,
            affect_attack: *affect_attack,
            affect_defense: *affect_defense,
            affect_spirit: *affect_spirit,
            affect_agility: *affect_agility,
            absorb_damage: *absorb_damage,
            ignore_defense: *ignore_defense,
            battler_animation_id: *battler_animation_id,
        }),
        _ => Err(error(
            "operation_unsupported",
            "Expected a database.skill.create operation.",
        )),
    }
}
