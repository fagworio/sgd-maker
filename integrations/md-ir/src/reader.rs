use crate::compatibility::evaluate_compatibility;
use crate::lmu_events::parse_lmu_events;
use crate::model::{
    IR_SCHEMA_VERSION, IrActor, IrBundle, IrDocument, IrEquipmentStats, IrInitialEquipment, IrItem,
    IrItemKind, IrLearnedSkill, IrMap, IrMapKind, IrPlayerStart, IrProjectMetadata, IrSkill,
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
    let mut skills = parse_skills(report.get("skills").and_then(Value::as_array));
    let mut items = parse_items(report.get("items").and_then(Value::as_array));

    maps.sort_by_key(|m| m.id);
    actors.sort_by_key(|a| a.id);
    skills.sort_by_key(|s| s.id);
    items.sort_by_key(|i| i.id);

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
        },
        maps,
        actors,
        skills,
        items,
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
