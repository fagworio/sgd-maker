pub mod attribute;
pub mod class;
pub mod enemy;
pub mod item;
pub mod skill;
pub mod state;
pub mod troop;

use super::{ActorGraphicReference, ChangeSetError, error};
use crate::lcf_lossless::{ActorInitialEquipment, ActorParameterCurves, ActorSkillLearning};
use serde_json::{Value, json};

pub(super) struct ActorCreationLinkage<'a> {
    pub(super) name: &'a str,
    pub(super) title: &'a str,
    pub(super) class_id: Option<u32>,
    pub(super) initial_level: Option<u8>,
    pub(super) final_level: Option<u8>,
    pub(super) parameter_curves: Option<&'a ActorParameterCurves>,
    pub(super) initial_equipment: Option<ActorInitialEquipment>,
    pub(super) skill_learnings: Option<&'a [ActorSkillLearning]>,
    pub(super) battler_animation_id: Option<u32>,
    pub(super) character_graphic: Option<&'a ActorGraphicReference>,
    pub(super) face_graphic: Option<&'a ActorGraphicReference>,
}

pub(super) fn validate_actor_creation_linkage(
    proposal: &Value,
    actor_id: u32,
    linkage: ActorCreationLinkage<'_>,
) -> Result<(), ChangeSetError> {
    let ActorCreationLinkage {
        name,
        title,
        class_id,
        initial_level,
        final_level,
        parameter_curves,
        initial_equipment,
        skill_learnings,
        battler_animation_id,
        character_graphic,
        face_graphic,
    } = linkage;
    let payload = proposal
        .get("proposal")
        .ok_or_else(|| error("proposal_invalid", "The proposal has no character payload."))?;
    let creation = payload.get("creation").ok_or_else(|| {
        error(
            "proposal_invalid",
            "The proposal has no actor creation block.",
        )
    })?;
    let graphic_value = |graphic: Option<&ActorGraphicReference>| {
        graphic.map(|graphic| json!({"name": graphic.name, "index": graphic.index}))
    };
    let class_id_matches = match class_id {
        Some(class_id) => {
            creation.get("class_id").and_then(Value::as_u64) == Some(u64::from(class_id))
        }
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("class_id")),
    };
    let levels_match = match (initial_level, final_level) {
        (Some(initial), Some(final_level)) => {
            creation.get("initial_level").and_then(Value::as_u64) == Some(u64::from(initial))
                && creation.get("final_level").and_then(Value::as_u64)
                    == Some(u64::from(final_level))
        }
        (None, None) => creation.as_object().is_some_and(|fields| {
            !fields.contains_key("initial_level") && !fields.contains_key("final_level")
        }),
        _ => false,
    };
    let parameter_curves_match = match parameter_curves {
        Some(curves) => creation.get("parameter_curves") == Some(&json!(curves)),
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("parameter_curves")),
    };
    let initial_equipment_match = match initial_equipment {
        Some(equipment) => creation.get("initial_equipment") == Some(&json!(equipment)),
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("initial_equipment")),
    };
    let skill_learnings_match = match skill_learnings {
        Some(learnings) => creation.get("skill_learnings") == Some(&json!(learnings)),
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("skill_learnings")),
    };
    let battler_animation_match = match battler_animation_id {
        Some(animation_id) => {
            creation.get("battler_animation_id").and_then(Value::as_u64)
                == Some(u64::from(animation_id))
        }
        None => creation
            .as_object()
            .is_some_and(|fields| !fields.contains_key("battler_animation_id")),
    };
    if proposal.get("kind").and_then(Value::as_str) != Some("character")
        || payload.get("action").and_then(Value::as_str) != Some("create")
        || creation.get("new_actor_id").and_then(Value::as_u64) != Some(u64::from(actor_id))
        || creation.get("name").and_then(Value::as_str) != Some(name)
        || creation.get("title").and_then(Value::as_str) != Some(title)
        || !class_id_matches
        || !levels_match
        || !parameter_curves_match
        || !initial_equipment_match
        || !skill_learnings_match
        || !battler_animation_match
        || creation.get("default_profile").and_then(Value::as_str)
            != Some("rpgmaker2003-steam-1.1.2.1-blank-actor-v1")
        || creation.get("character_graphic") != graphic_value(character_graphic).as_ref()
        || creation.get("face_graphic") != graphic_value(face_graphic).as_ref()
        || payload
            .get("attributes")
            .and_then(Value::as_object)
            .is_some_and(|attributes| !attributes.is_empty())
    {
        return Err(error(
            "actor_creation_proposal_mismatch",
            "Actor creation fields must exactly match the revision-bound Proposal; attributes are not supported.",
        ));
    }
    let database_references = match payload.get("database_references") {
        None => Some(&[][..]),
        Some(value) => value.as_array().map(Vec::as_slice),
    };
    let expected_references = class_id
        .map(|id| ("classes".to_owned(), id))
        .into_iter()
        .chain(initial_equipment.iter().flat_map(|equipment| {
            [
                equipment.weapon_id,
                equipment.shield_id,
                equipment.armor_id,
                equipment.helmet_id,
                equipment.accessory_id,
            ]
            .into_iter()
            .flatten()
            .map(|id| ("equipment".to_owned(), id))
        }))
        .chain(
            skill_learnings
                .into_iter()
                .flatten()
                .map(|learning| ("skills".to_owned(), learning.skill_id)),
        )
        .chain(battler_animation_id.map(|id| ("battler_animations".to_owned(), id)))
        .collect::<std::collections::BTreeSet<_>>();
    let observed_references = database_references.map(|references| {
        references
            .iter()
            .filter_map(|reference| {
                Some((
                    reference.get("category")?.as_str()?.to_owned(),
                    u32::try_from(reference.get("id")?.as_u64()?).ok()?,
                ))
            })
            .collect::<std::collections::BTreeSet<_>>()
    });
    let references_match = if expected_references.is_empty() {
        observed_references
            .as_ref()
            .is_none_or(std::collections::BTreeSet::is_empty)
    } else {
        observed_references.as_ref() == Some(&expected_references)
            && database_references
                .is_some_and(|references| references.len() == expected_references.len())
    };
    if !references_match {
        return Err(error(
            "actor_creation_database_reference_mismatch",
            "Actor creation database references must match the selected class, initial equipment, learned skills and battler animation exactly.",
        ));
    }
    let mut expected_resources = character_graphic
        .map(|graphic| graphic.name.clone())
        .into_iter()
        .chain(face_graphic.map(|graphic| graphic.name.clone()))
        .collect::<Vec<_>>();
    expected_resources.sort();
    expected_resources.dedup();
    let mut proposal_resources = match payload.get("resource_references") {
        None => Vec::new(),
        Some(value) => value
            .as_array()
            .and_then(|resources| {
                resources
                    .iter()
                    .map(Value::as_str)
                    .collect::<Option<Vec<_>>>()
            })
            .map(|resources| resources.into_iter().map(str::to_owned).collect())
            .ok_or_else(|| {
                error(
                    "actor_creation_resource_mismatch",
                    "Actor resource references must be a string array matching the selected graphics.",
                )
            })?,
    };
    proposal_resources.sort();
    if proposal_resources != expected_resources {
        return Err(error(
            "actor_creation_resource_mismatch",
            "Actor graphic references must be explicitly listed and match the typed creation operation exactly.",
        ));
    }
    Ok(())
}

pub(super) fn validate_actor_name_replacement_linkage(
    proposal: &Value,
    actor_id: u32,
    expected_name: &str,
    name: &str,
) -> Result<(), ChangeSetError> {
    let payload = proposal
        .get("proposal")
        .ok_or_else(|| error("proposal_invalid", "The proposal has no character payload."))?;
    if proposal.get("kind").and_then(Value::as_str) != Some("character")
        || payload.get("target_actor_id").and_then(Value::as_u64) != Some(u64::from(actor_id))
        || payload.get("current_name").and_then(Value::as_str) != Some(expected_name)
        || payload.get("name").and_then(Value::as_str) != Some(name)
    {
        return Err(error(
            "actor_name_proposal_mismatch",
            "The executable actor name must exactly match the reviewed actor ID, current name, and proposed name.",
        ));
    }
    Ok(())
}
