use crate::compatibility::evaluate_compatibility;
use crate::lmu_events::parse_lmu_events;
use crate::model::{
    IR_SCHEMA_VERSION, IrActor, IrBattlerAnimation, IrBattlerAnimationPose, IrBundle, IrClass,
    IrDocument, IrEnemy, IrEquipmentStats, IrInitialEquipment, IrItem, IrItemKind, IrLearnedSkill,
    IrMap, IrMapKind, IrPlayerStart, IrProjectMetadata, IrSkill, IrState, IrTroop, IrTroopMember,
};
use serde_json::Value;
use sgd_maker_project_core::ProjectSession;
use sgd_maker_project_core::inspect::inspect_value;
use std::fmt;
use std::path::Path;

#[derive(Debug)]
pub enum IrError {
    ProjectCore(String),
    InvalidProjectReport(String),
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProjectCore(msg) => write!(f, "project-core read error: {msg}"),
            Self::InvalidProjectReport(msg) => write!(f, "invalid inspection report: {msg}"),
        }
    }
}

impl std::error::Error for IrError {}

/// Reads an RPG Maker 2003 project strictly in read-only mode via `sgd-maker-project-core`
/// and lowers it into the hardware-independent `IrDocument` plus non-blocking diagnostics.
pub fn load_ir_from_project(project_dir: &Path) -> Result<IrBundle, IrError> {
    let session =
        ProjectSession::open(project_dir).map_err(|err| IrError::ProjectCore(err.to_string()))?;
    let project_id = session.project_id().to_string();
    let project_revision = session.project_revision().to_string();
    let project_name = session
        .project_name()
        .map_err(|err| IrError::ProjectCore(err.to_string()))?
        .map(ToOwned::to_owned);

    let report = inspect_value(project_dir);
    let status = report
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    if status != "ok" {
        return Err(IrError::InvalidProjectReport(format!(
            "expected inspection status 'ok', got '{status}'"
        )));
    }

    let player_start = report.get("player_start").and_then(parse_player_start);
    let starting_party_actor_ids = match report.get("starting_party_actor_ids") {
        None => vec![1],
        Some(Value::Array(actor_ids)) => actor_ids
            .iter()
            .map(|value| {
                as_u32(Some(value))
                    .filter(|actor_id| *actor_id > 0)
                    .ok_or_else(|| {
                        IrError::InvalidProjectReport(
                            "starting_party_actor_ids contains an invalid actor ID".to_owned(),
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => {
            return Err(IrError::InvalidProjectReport(
                "starting_party_actor_ids is not an array".to_owned(),
            ));
        }
    };
    let mut maps = parse_maps(report.get("maps").and_then(Value::as_array));
    for map in &mut maps {
        if map.kind != IrMapKind::Map || map.id == 0 {
            continue;
        }
        let lmu_path = project_dir.join(format!("Map{:04}.lmu", map.id));
        if lmu_path.exists() {
            let bytes = std::fs::read(&lmu_path).map_err(|e| {
                IrError::InvalidProjectReport(format!("failed to read {}: {e}", lmu_path.display()))
            })?;
            map.events = parse_lmu_events(&bytes).map_err(|e| {
                IrError::InvalidProjectReport(format!(
                    "failed to parse events in {}: {e}",
                    lmu_path.display()
                ))
            })?;
        }
    }
    let mut actors = parse_actors(report.get("actors").and_then(Value::as_array));
    let mut classes = parse_classes(report.get("classes").and_then(Value::as_array));
    let mut skills = parse_skills(report.get("skills").and_then(Value::as_array));
    let mut items = parse_items(report.get("items").and_then(Value::as_array));
    let mut states = parse_states(report.get("states").and_then(Value::as_array));
    let mut enemies = parse_enemies(report.get("enemies").and_then(Value::as_array));
    let mut troops = parse_troops(report.get("troops").and_then(Value::as_array), &session)?;
    let mut battler_animations = parse_battler_animations(
        report.get("battler_animations").and_then(Value::as_array),
        &session,
    )?;

    maps.sort_by_key(|m| m.id);
    actors.sort_by_key(|a| a.id);
    classes.sort_by_key(|c| c.id);
    skills.sort_by_key(|s| s.id);
    items.sort_by_key(|i| i.id);
    states.sort_by_key(|s| s.id);
    enemies.sort_by_key(|e| e.id);
    troops.sort_by_key(|t| t.id);
    battler_animations.sort_by_key(|animation| animation.id);

    let document = IrDocument {
        ir_version: IR_SCHEMA_VERSION.to_string(),
        source: IrProjectMetadata {
            project_id,
            project_revision,
            project_name: project_name.or_else(|| {
                report
                    .get("project_name")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            }),
            source_engine: "rpg_maker_2003".to_string(),
            player_start,
            starting_party_actor_ids,
        },
        maps,
        actors,
        classes,
        skills,
        items,
        states,
        attributes: Vec::new(),
        enemies,
        troops,
        battler_animations,
    };

    let compatibility_diagnostics = evaluate_compatibility(&document);
    Ok(IrBundle {
        document,
        compatibility_diagnostics,
    })
}

fn as_u32(value: Option<&Value>) -> Option<u32> {
    value
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
}

fn as_i32(value: Option<&Value>) -> Option<i32> {
    value
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
}

fn as_opt_str(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(ToOwned::to_owned)
}

fn parse_player_start(value: &Value) -> Option<IrPlayerStart> {
    if value.is_null() {
        return None;
    }
    Some(IrPlayerStart {
        map_id: as_u32(value.get("map_id"))?,
        map_name: as_opt_str(value.get("map_name")),
        x: as_u32(value.get("x"))?,
        y: as_u32(value.get("y"))?,
    })
}

fn parse_maps(arr: Option<&Vec<Value>>) -> Vec<IrMap> {
    arr.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = as_u32(entry.get("id"))?;
            let name = as_opt_str(entry.get("name")).unwrap_or_default();
            let kind = match entry.get("node_type").and_then(Value::as_str) {
                Some("root") => IrMapKind::Root,
                Some("map") => IrMapKind::Map,
                Some("area") => IrMapKind::Area,
                _ => IrMapKind::Unknown,
            };
            Some(IrMap {
                id,
                name,
                parent_id: as_u32(entry.get("parent_id")),
                kind,
                width: as_u32(entry.get("width")),
                height: as_u32(entry.get("height")),
                events: Vec::new(),
            })
        })
        .collect()
}

fn parse_actors(arr: Option<&Vec<Value>>) -> Vec<IrActor> {
    arr.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = as_u32(entry.get("id"))?;
            let initial_equipment = entry.get("initial_equipment").and_then(|eq| {
                if eq.is_null() {
                    return None;
                }
                Some(IrInitialEquipment {
                    weapon_id: as_u32(eq.get("weapon_id")),
                    shield_id: as_u32(eq.get("shield_id")),
                    armor_id: as_u32(eq.get("armor_id")),
                    helmet_id: as_u32(eq.get("helmet_id")),
                    accessory_id: as_u32(eq.get("accessory_id")),
                })
            });
            let mut learned_skills: Vec<IrLearnedSkill> = entry
                .get("skills")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|s| {
                    Some(IrLearnedSkill {
                        level: as_i32(s.get("level"))?,
                        skill_id: as_u32(s.get("skill_id"))?,
                    })
                })
                .collect();
            learned_skills.sort_by_key(|s| (s.level, s.skill_id));
            Some(IrActor {
                id,
                name: as_opt_str(entry.get("name")).unwrap_or_default(),
                title: as_opt_str(entry.get("title")),
                class_id: as_u32(entry.get("class_id")),
                initial_level: as_i32(entry.get("initial_level")),
                final_level: as_i32(entry.get("final_level")),
                character: as_opt_str(entry.get("character")),
                face: as_opt_str(entry.get("face")),
                battle_x: as_i32(entry.get("battle_x")),
                battle_y: as_i32(entry.get("battle_y")),
                battler_animation_id: as_u32(entry.get("battler_animation_id")),
                initial_equipment,
                learned_skills,
            })
        })
        .collect()
}

fn parse_skills(arr: Option<&Vec<Value>>) -> Vec<IrSkill> {
    arr.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = as_u32(entry.get("id"))?;
            Some(IrSkill {
                id,
                name: as_opt_str(entry.get("name")).unwrap_or_default(),
                description: as_opt_str(entry.get("description")),
                kind: as_i32(entry.get("skill_type")),
                scope: as_i32(entry.get("scope")),
                sp_cost: as_i32(entry.get("sp_cost")),
                power: as_i32(entry.get("power")),
                hit: as_i32(entry.get("hit")),
                animation_id: as_i32(entry.get("animation_id")),
                switch_id: as_u32(entry.get("switch_id")),
            })
        })
        .collect()
}

fn parse_items(arr: Option<&Vec<Value>>) -> Vec<IrItem> {
    arr.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = as_u32(entry.get("id"))?;
            let kind = IrItemKind::from_rm2k3_type(as_i32(entry.get("item_type")));
            let equipment_stats = if matches!(
                kind,
                IrItemKind::Weapon
                    | IrItemKind::Shield
                    | IrItemKind::Armor
                    | IrItemKind::Helmet
                    | IrItemKind::Accessory
            ) {
                Some(IrEquipmentStats {
                    atk: as_i32(entry.get("atk_points1")).unwrap_or(0),
                    def: as_i32(entry.get("def_points1")).unwrap_or(0),
                    spi: as_i32(entry.get("spi_points1")).unwrap_or(0),
                    agi: as_i32(entry.get("agi_points1")).unwrap_or(0),
                    two_handed: entry
                        .get("two_handed")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    sp_cost: as_i32(entry.get("sp_cost")).unwrap_or(0),
                    hit: as_i32(entry.get("hit")).unwrap_or(90),
                    critical_hit: as_i32(entry.get("critical_hit")).unwrap_or(0),
                    animation_id: as_u32(entry.get("animation_id")),
                    state_chance: as_i32(entry.get("state_chance")).unwrap_or(0),
                })
            } else {
                None
            };
            Some(IrItem {
                id,
                name: as_opt_str(entry.get("name")).unwrap_or_default(),
                description: as_opt_str(entry.get("description")),
                kind,
                price: as_i32(entry.get("price")),
                uses: as_i32(entry.get("uses")),
                equipment_stats,
                occasion_field: entry.get("occasion_field").and_then(Value::as_bool),
                occasion_battle: entry.get("occasion_battle").and_then(Value::as_bool),
            })
        })
        .collect()
}

fn parse_classes(arr: Option<&Vec<Value>>) -> Vec<IrClass> {
    arr.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = as_u32(entry.get("id"))?;
            Some(IrClass {
                id,
                name: as_opt_str(entry.get("name")).unwrap_or_default(),
                two_weapon: entry
                    .get("two_weapon")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                lock_equipment: entry
                    .get("lock_equipment")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                auto_battle: entry
                    .get("auto_battle")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                super_guard: entry
                    .get("super_guard")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                skill_count: entry
                    .get("skill_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize,
            })
        })
        .collect()
}

fn parse_states(arr: Option<&Vec<Value>>) -> Vec<IrState> {
    arr.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = as_u32(entry.get("id"))?;
            Some(IrState {
                id,
                name: as_opt_str(entry.get("name")).unwrap_or_default(),
                state_type: as_i32(entry.get("state_type")),
                priority: as_i32(entry.get("priority")),
                restriction: as_i32(entry.get("restriction")),
                persistence: as_i32(entry.get("persistence")),
                ..Default::default()
            })
        })
        .collect()
}

fn parse_enemies(arr: Option<&Vec<Value>>) -> Vec<IrEnemy> {
    arr.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = as_u32(entry.get("id"))?;
            Some(IrEnemy {
                id,
                name: as_opt_str(entry.get("name")).unwrap_or_default(),
                battler_name: as_opt_str(entry.get("battler_name")),
                max_hp: as_i32(entry.get("max_hp")).unwrap_or(10),
                max_sp: as_i32(entry.get("max_sp")).unwrap_or(0),
                attack: as_i32(entry.get("attack")).unwrap_or(10),
                defense: as_i32(entry.get("defense")).unwrap_or(10),
                spirit: as_i32(entry.get("spirit")).unwrap_or(10),
                agility: as_i32(entry.get("agility")).unwrap_or(10),
                exp: as_i32(entry.get("exp")).unwrap_or(0),
                gold: as_i32(entry.get("gold")).unwrap_or(0),
                drop_id: as_i32(entry.get("drop_id")),
                action_count: entry
                    .get("action_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize,
            })
        })
        .collect()
}

fn parse_troops(
    arr: Option<&Vec<Value>>,
    session: &ProjectSession,
) -> Result<Vec<IrTroop>, IrError> {
    arr.into_iter()
        .flatten()
        .map(|entry| {
            let id = as_u32(entry.get("id")).ok_or_else(|| {
                IrError::InvalidProjectReport("troop record is missing a valid id".to_owned())
            })?;
            let record = read_database_record(session, "troops", id)?;
            parse_troop_record(entry, &record)
        })
        .collect()
}

fn parse_troop_record(entry: &Value, record: &Value) -> Result<IrTroop, IrError> {
    let id = as_u32(entry.get("id")).ok_or_else(|| {
        IrError::InvalidProjectReport("troop record is missing a valid id".to_owned())
    })?;
    let raw_members = record
        .get("members")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "troop id={id} has no decoded member records in Project Core"
            ))
        })?;
    let declared_count = entry
        .get("member_count")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "troop id={id} has no valid member_count in Project Core"
            ))
        })?;
    if raw_members.len() != declared_count {
        return Err(IrError::InvalidProjectReport(format!(
            "troop id={id} declares {declared_count} members but Project Core returned {} decoded member records",
            raw_members.len()
        )));
    }
    let members = raw_members
        .iter()
        .enumerate()
        .map(|(index, member)| {
            let context = format!("troop id={id} member index={index}");
            Ok(IrTroopMember {
                id: as_u32(member.get("id")).ok_or_else(|| {
                    IrError::InvalidProjectReport(format!(
                        "{context} has no valid id in Project Core"
                    ))
                })?,
                enemy_id: as_u32(member.get("enemy_id")).ok_or_else(|| {
                    IrError::InvalidProjectReport(format!(
                        "{context} has no valid enemy_id in Project Core"
                    ))
                })?,
                x: as_i32(member.get("x")).ok_or_else(|| {
                    IrError::InvalidProjectReport(format!(
                        "{context} has no valid x coordinate in Project Core"
                    ))
                })?,
                y: as_i32(member.get("y")).ok_or_else(|| {
                    IrError::InvalidProjectReport(format!(
                        "{context} has no valid y coordinate in Project Core"
                    ))
                })?,
                invisible: member
                    .get("invisible")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| {
                        IrError::InvalidProjectReport(format!(
                            "{context} has no valid invisible flag in Project Core"
                        ))
                    })?,
            })
        })
        .collect::<Result<Vec<_>, IrError>>()?;
    Ok(IrTroop {
        id,
        name: as_opt_str(entry.get("name")).unwrap_or_default(),
        member_count: declared_count,
        page_count: entry.get("page_count").and_then(Value::as_u64).unwrap_or(0) as usize,
        members,
    })
}

fn parse_battler_animations(
    arr: Option<&Vec<Value>>,
    session: &ProjectSession,
) -> Result<Vec<IrBattlerAnimation>, IrError> {
    arr.into_iter()
        .flatten()
        .map(|entry| {
            let id = as_u32(entry.get("id")).ok_or_else(|| {
                IrError::InvalidProjectReport(
                    "battler animation record is missing a valid id".to_owned(),
                )
            })?;
            let record = read_database_record(session, "battler_animations", id)?;
            parse_battler_animation_record(entry, &record)
        })
        .collect()
}

fn parse_battler_animation_record(
    entry: &Value,
    record: &Value,
) -> Result<IrBattlerAnimation, IrError> {
    let id = as_u32(entry.get("id")).ok_or_else(|| {
        IrError::InvalidProjectReport("battler animation record is missing a valid id".to_owned())
    })?;
    let raw_poses = record
        .get("poses")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "battler animation id={id} has no decoded pose records in Project Core"
            ))
        })?;
    let declared_count = entry
        .get("pose_count")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "battler animation id={id} has no valid pose_count in Project Core"
            ))
        })?;
    if raw_poses.len() != declared_count {
        return Err(IrError::InvalidProjectReport(format!(
            "battler animation id={id} declares {declared_count} poses but Project Core returned {} decoded pose records",
            raw_poses.len()
        )));
    }
    let poses = raw_poses
        .iter()
        .enumerate()
        .map(|(index, pose)| {
            let battler_index = match pose.get("battler_index") {
                None | Some(Value::Null) => None,
                Some(value) => Some(as_i32(Some(value)).ok_or_else(|| {
                    IrError::InvalidProjectReport(format!(
                        "battler animation id={id} pose index={index} has invalid battler_index"
                    ))
                })?),
            };
            Ok(IrBattlerAnimationPose {
                id: as_u32(pose.get("id")),
                name: as_opt_str(pose.get("name")),
                battler_name: as_opt_str(pose.get("battler_name")),
                battler_index,
            })
        })
        .collect::<Result<Vec<_>, IrError>>()?;
    Ok(IrBattlerAnimation {
        id,
        name: as_opt_str(entry.get("name")).unwrap_or_default(),
        speed: as_i32(entry.get("speed")),
        poses,
    })
}

fn read_database_record(
    session: &ProjectSession,
    category: &str,
    id: u32,
) -> Result<Value, IrError> {
    let response = session
        .database_record_read(category, id)
        .map_err(|error| IrError::ProjectCore(error.to_string()))?;
    response
        .get("data")
        .and_then(|data| data.get("record"))
        .cloned()
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "Project Core returned no typed {category} record for id={id}"
            ))
        })
}

#[cfg(test)]
mod battle_database_tests {
    use super::{parse_battler_animation_record, parse_troop_record};
    use serde_json::json;

    #[test]
    fn troop_record_preserves_member_order_coordinates_and_visibility() {
        let summary = json!({"id": 7, "name": "Mantis group", "member_count": 2, "page_count": 0});
        let record = json!({
            "members": [
                {"id": 1, "enemy_id": 3, "x": 132, "y": 108, "invisible": false},
                {"id": 2, "enemy_id": 4, "x": 44, "y": 120, "invisible": true}
            ]
        });

        let troop = parse_troop_record(&summary, &record).expect("decoded troop");

        assert_eq!(troop.members[0].enemy_id, 3);
        assert_eq!((troop.members[0].x, troop.members[0].y), (132, 108));
        assert!(!troop.members[0].invisible);
        assert_eq!(troop.members[1].enemy_id, 4);
        assert_eq!((troop.members[1].x, troop.members[1].y), (44, 120));
        assert!(troop.members[1].invisible);
    }

    #[test]
    fn troop_record_fails_closed_on_incomplete_member_data() {
        let summary = json!({"id": 7, "name": "Mantis group", "member_count": 1, "page_count": 0});
        let missing_member = parse_troop_record(&summary, &json!({"members": []}))
            .expect_err("member count mismatch must fail");
        assert!(missing_member.to_string().contains("declares 1 members"));

        let missing_position = parse_troop_record(
            &summary,
            &json!({"members": [{"id": 1, "enemy_id": 3, "y": 108, "invisible": false}]}),
        )
        .expect_err("missing x must fail");
        assert!(
            missing_position
                .to_string()
                .contains("no valid x coordinate")
        );

        let count_mismatch = parse_troop_record(
            &json!({"id": 7, "name": "Mantis group", "member_count": 2, "page_count": 0}),
            &json!({"members": [{"id": 1, "enemy_id": 3, "x": 132, "y": 108, "invisible": false}]}),
        )
        .expect_err("declared and decoded member counts must match");
        assert!(count_mismatch.to_string().contains("declares 2 members"));
    }

    #[test]
    fn battler_animation_record_preserves_battler_index() {
        let summary = json!({"id": 25, "name": "Hero", "speed": 5, "pose_count": 2});
        let record = json!({
            "poses": [
                {"id": 1, "name": "Idle", "battler_name": "HeroIdle", "battler_index": 2},
                {"id": 2, "name": "Left Attack", "battler_name": "HeroAttack", "battler_index": 0}
            ]
        });

        let animation =
            parse_battler_animation_record(&summary, &record).expect("decoded battler animation");

        assert_eq!(animation.poses[0].battler_index, Some(2));
        assert_eq!(animation.poses[1].battler_index, Some(0));

        let invalid_index = parse_battler_animation_record(
            &summary,
            &json!({"poses": [
                {"id": 1, "name": "Idle", "battler_name": "HeroIdle", "battler_index": "unknown"},
                {"id": 2, "name": "Attack", "battler_name": "HeroAttack", "battler_index": 0}
            ]}),
        )
        .expect_err("non-integer battler index must be rejected");
        assert!(invalid_index.to_string().contains("battler_index"));
    }
}
