use super::{CoreError, EquipmentPermissions};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn database_record_ids(report: &Value) -> BTreeMap<String, BTreeSet<u32>> {
    let mut ids = BTreeMap::new();
    for (category, field) in [
        ("actors", "actors"),
        ("classes", "classes"),
        ("skills", "skills"),
        ("items", "items"),
        ("enemies", "enemies"),
        ("troops", "troops"),
        ("terrains", "terrains"),
        ("attributes", "attributes"),
        ("states", "states"),
        ("switches", "switches"),
        ("variables", "variables"),
        ("animations", "animations"),
        ("battler_animations", "battler_animations"),
    ] {
        let values = report
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| item.get("id").and_then(Value::as_u64))
            .filter_map(|id| u32::try_from(id).ok())
            .collect::<BTreeSet<_>>();
        ids.insert(category.to_owned(), values);
    }
    let equipment = report
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|item| {
            item.get("item_type")
                .and_then(Value::as_i64)
                .is_some_and(|item_type| (1..=5).contains(&item_type))
        })
        .filter_map(|item| item.get("id").and_then(Value::as_u64))
        .filter_map(|id| u32::try_from(id).ok())
        .collect();
    ids.insert("equipment".to_owned(), equipment);
    ids
}

pub(super) fn equipment_types(report: &Value) -> BTreeMap<u32, u32> {
    report
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item
                .get("id")?
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())?;
            let item_type = item
                .get("item_type")?
                .as_u64()
                .and_then(|item_type| u32::try_from(item_type).ok())?;
            (1..=5).contains(&item_type).then_some((id, item_type))
        })
        .collect()
}

pub(super) fn equipment_permissions(report: &Value) -> BTreeMap<u32, EquipmentPermissions> {
    report
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item
                .get("id")?
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())?;
            let item_type = item.get("item_type")?.as_i64()?;
            if !(1..=5).contains(&item_type) {
                return None;
            }
            let parse_bits = |key: &str| {
                item.get(key)
                    .and_then(Value::as_array)
                    .and_then(|bits| bits.iter().map(Value::as_bool).collect::<Option<Vec<_>>>())
            };
            Some((
                id,
                EquipmentPermissions {
                    actors: parse_bits("actor_set"),
                    classes: parse_bits("class_set"),
                    two_handed: item.get("two_handed").and_then(Value::as_bool),
                },
            ))
        })
        .collect()
}

pub(super) fn state_reference_status(mention_count: usize, scan_complete: bool) -> &'static str {
    if mention_count > 0 {
        "possible_reference_found"
    } else if scan_complete {
        "no_references_found_in_complete_scan"
    } else {
        "unknown_incomplete_scan"
    }
}

pub(super) fn actor_summary(actor: &Value) -> Value {
    let mut summary = serde_json::Map::new();
    for field in [
        "id",
        "name",
        "title",
        "class_id",
        "initial_level",
        "final_level",
        "character",
        "character_index",
        "face",
        "face_index",
        "initial_equipment",
        "battle_x",
        "battle_y",
        "battler_animation_id",
    ] {
        if let Some(value) = actor.get(field) {
            summary.insert(field.to_owned(), value.clone());
        }
    }
    if let Some(skills) = actor.get("skills").and_then(Value::as_array) {
        summary.insert("skill_count".to_owned(), json!(skills.len()));
    }
    Value::Object(summary)
}

pub(super) fn database_category_field(category: &str) -> Result<(&'static str, bool), CoreError> {
    match category {
        "classes" => Ok(("classes", false)),
        "skills" => Ok(("skills", false)),
        "equipment" => Ok(("items", true)),
        "items" => Ok(("items", false)),
        "enemies" => Ok(("enemies", false)),
        "troops" => Ok(("troops", false)),
        "attributes" => Ok(("attributes", false)),
        "states" => Ok(("states", false)),
        "animations" => Ok(("animations", false)),
        "battler_animations" => Ok(("battler_animations", false)),
        _ => Err(CoreError::new(
            "unsupported_database_category",
            "A categoria deve ser classes, skills, equipment, items, enemies, troops, states, animations ou battler_animations.",
        )),
    }
}

pub(super) fn record_exists_in(report: &Value, collection: &str, id: u32) -> bool {
    report
        .get(collection)
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items
                .iter()
                .any(|item| item.get("id").and_then(Value::as_u64) == Some(u64::from(id)))
        })
}

pub(super) fn event_occupies_position_in(report: &Value, map_id: u32, x: u32, y: u32) -> bool {
    report
        .get("events")
        .and_then(Value::as_array)
        .is_some_and(|events| {
            events.iter().any(|event| {
                event.get("map_id").and_then(Value::as_u64) == Some(u64::from(map_id))
                    && event.get("x").and_then(Value::as_u64) == Some(u64::from(x))
                    && event.get("y").and_then(Value::as_u64) == Some(u64::from(y))
            })
        })
}

pub(super) fn asset_reference_exists_in(report: &Value, value: &str) -> bool {
    report
        .get("references")
        .and_then(Value::as_array)
        .is_some_and(|references| {
            references
                .iter()
                .any(|reference| reference.get("value").and_then(Value::as_str) == Some(value))
        })
}

pub(super) fn character_asset_reference_exists_in(report: &Value, value: &str) -> bool {
    report
        .get("references")
        .and_then(Value::as_array)
        .is_some_and(|references| {
            references.iter().any(|reference| {
                reference.get("field").and_then(Value::as_str) == Some("character_name")
                    && reference.get("value").and_then(Value::as_str) == Some(value)
            })
        })
}

pub(super) fn find_by_id<'a>(
    report: &'a Value,
    field: &str,
    id: u32,
) -> Result<&'a Value, CoreError> {
    report
        .get(field)
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("id").and_then(Value::as_u64) == Some(u64::from(id)))
        })
        .ok_or_else(|| CoreError::new("item_not_found", "O registro solicitado não existe."))
}
