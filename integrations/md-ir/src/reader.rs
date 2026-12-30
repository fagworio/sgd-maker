use crate::compatibility::evaluate_compatibility;
use crate::lmu_events::{lower_event_commands, parse_lmu_events_with_unknowns};
use crate::model::{
    IR_SCHEMA_VERSION, IrActor, IrAnimation, IrAnimationCellData, IrAnimationFrame,
    IrAnimationTiming, IrBattleCommand, IrBattlerAnimation, IrBattlerAnimationPose,
    IrBattlerAnimationWeapon, IrBundle, IrChipset, IrClass, IrCommonEvent, IrDocument, IrEnemy,
    IrEquipmentStats, IrInitialEquipment, IrItem, IrItemKind, IrLearnedSkill, IrMap, IrMapKind,
    IrMusic, IrPlayerStart, IrProjectMetadata, IrSkill, IrSound, IrStatCurves, IrState,
    IrSystemConfig, IrTerms, IrTerrain, IrTroop, IrTroopMember, IrUnknownChunk, IrVehicle,
    IrVehicleKind,
};
use serde_json::Value;
use sgd_maker_project_core::ProjectSession;
use sgd_maker_project_core::inspect::inspect_value;
use sgd_maker_project_core::lcf_parser::{
    ParsedMusic, ParsedSound, parse_ldb_chipsets, parse_ldb_common_events, parse_ldb_system,
    parse_ldb_terms, parse_ldb_terrains, parse_lmt_starts, parse_lmu_map_layers,
};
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
    let mut unknown_chunks: Vec<IrUnknownChunk> = Vec::new();
    for map in &mut maps {
        if map.kind != IrMapKind::Map || map.id == 0 {
            continue;
        }
        let lmu_name = format!("Map{:04}.lmu", map.id);
        let lmu_path = project_dir.join(&lmu_name);
        if lmu_path.exists() {
            let bytes = std::fs::read(&lmu_path).map_err(|e| {
                IrError::InvalidProjectReport(format!("failed to read {}: {e}", lmu_path.display()))
            })?;
            let layers = parse_lmu_map_layers(&bytes, map.id, &map.name).map_err(|e| {
                IrError::InvalidProjectReport(format!(
                    "failed to parse layers in {}: {e}",
                    lmu_path.display()
                ))
            })?;
            for tag in layers.unknown_chunks {
                unknown_chunks.push(IrUnknownChunk {
                    source_file: lmu_name.clone(),
                    scope: "map".to_owned(),
                    record_id: Some(map.id),
                    chunk_tag: tag,
                });
            }
            map.width = Some(layers.width);
            map.height = Some(layers.height);
            map.chipset_id = Some(layers.chipset_id);
            map.scroll_type = Some(layers.scroll_type);
            map.lower_layer = layers.lower_layer;
            map.upper_layer = layers.upper_layer;
            let (events, ev_unknowns) =
                parse_lmu_events_with_unknowns(&bytes, &lmu_name).map_err(|e| {
                    IrError::InvalidProjectReport(format!(
                        "failed to parse events in {}: {e}",
                        lmu_path.display()
                    ))
                })?;
            map.events = events;
            unknown_chunks.extend(ev_unknowns);
        }
    }
    let lmt_path = project_dir.join("RPG_RT.lmt");
    let parsed_starts = if lmt_path.is_file() {
        let lmt_bytes = std::fs::read(&lmt_path).map_err(|e| {
            IrError::InvalidProjectReport(format!("failed to read {}: {e}", lmt_path.display()))
        })?;
        let starts = parse_lmt_starts(&lmt_bytes).map_err(|e| {
            IrError::InvalidProjectReport(format!("failed to parse LMT starts: {e}"))
        })?;
        for tag in &starts.unknown_chunks {
            unknown_chunks.push(IrUnknownChunk {
                source_file: "RPG_RT.lmt".to_owned(),
                scope: "start".to_owned(),
                record_id: None,
                chunk_tag: *tag,
            });
        }
        Some(starts)
    } else {
        None
    };

    let ldb_path = project_dir.join("RPG_RT.ldb");
    let map_music = |m: ParsedMusic| IrMusic {
        name: m.name,
        fadein: m.fadein,
        volume: m.volume,
        tempo: m.tempo,
        balance: m.balance,
    };
    let map_sound = |s: ParsedSound| IrSound {
        name: s.name,
        volume: s.volume,
        tempo: s.tempo,
        balance: s.balance,
    };
    let (mut chipsets, mut common_events, system, mut terrains, vehicles, terms) = if ldb_path
        .is_file()
    {
        let ldb_bytes = std::fs::read(&ldb_path).map_err(|e| {
            IrError::InvalidProjectReport(format!("failed to read {}: {e}", ldb_path.display()))
        })?;
        let parsed_chipsets = parse_ldb_chipsets(&ldb_bytes)
            .map_err(|e| IrError::InvalidProjectReport(format!("failed to parse chipsets: {e}")))?;
        let mut chipsets = Vec::with_capacity(parsed_chipsets.len());
        for c in parsed_chipsets.into_values() {
            for tag in c.unknown_chunks {
                unknown_chunks.push(IrUnknownChunk {
                    source_file: "RPG_RT.ldb".to_owned(),
                    scope: "chipset".to_owned(),
                    record_id: Some(c.id),
                    chunk_tag: tag,
                });
            }
            chipsets.push(IrChipset {
                id: c.id,
                name: c.name,
                chipset_name: c.chipset_name,
                terrain_data: c.terrain_data,
                lower_masks: c.lower_masks,
                upper_masks: c.upper_masks,
                animation_type: c.animation_type,
                animation_speed: c.animation_speed,
            });
        }

        let parsed_common_events = parse_ldb_common_events(&ldb_bytes).map_err(|e| {
            IrError::InvalidProjectReport(format!("failed to parse common events: {e}"))
        })?;
        let mut common_events = Vec::with_capacity(parsed_common_events.len());
        for ce in parsed_common_events {
            for tag in ce.unknown_chunks {
                unknown_chunks.push(IrUnknownChunk {
                    source_file: "RPG_RT.ldb".to_owned(),
                    scope: "common_event".to_owned(),
                    record_id: Some(ce.id),
                    chunk_tag: tag,
                });
            }
            let commands = lower_event_commands(&ce.commands).map_err(|e| {
                IrError::InvalidProjectReport(format!(
                    "failed to lower common event {}: {e}",
                    ce.id
                ))
            })?;
            common_events.push(IrCommonEvent {
                id: ce.id,
                name: ce.name,
                trigger: ce.trigger,
                switch_flag: ce.switch_flag,
                switch_id: ce.switch_id,
                commands,
            });
        }

        let parsed_terrains = parse_ldb_terrains(&ldb_bytes)
            .map_err(|e| IrError::InvalidProjectReport(format!("failed to parse terrains: {e}")))?;
        let mut terrains = Vec::with_capacity(parsed_terrains.len());
        for t in parsed_terrains {
            for tag in t.unknown_chunks {
                unknown_chunks.push(IrUnknownChunk {
                    source_file: "RPG_RT.ldb".to_owned(),
                    scope: "terrain".to_owned(),
                    record_id: Some(t.id),
                    chunk_tag: tag,
                });
            }
            terrains.push(IrTerrain {
                id: t.id,
                name: t.name,
                damage: t.damage,
                encounter_rate: t.encounter_rate,
                background_name: t.background_name,
                boat_pass: t.boat_pass,
                ship_pass: t.ship_pass,
                airship_pass: t.airship_pass,
                airship_land: t.airship_land,
                bush_depth: t.bush_depth,
                footstep: t.footstep.map(map_sound),
                on_damage_se: t.on_damage_se,
                background_type: t.background_type,
            });
        }

        let parsed_terms = parse_ldb_terms(&ldb_bytes)
            .map_err(|e| IrError::InvalidProjectReport(format!("failed to parse terms: {e}")))?;
        for tag in &parsed_terms.unknown_chunks {
            unknown_chunks.push(IrUnknownChunk {
                source_file: "RPG_RT.ldb".to_owned(),
                scope: "terms".to_owned(),
                record_id: None,
                chunk_tag: *tag,
            });
        }
        let terms = Some(IrTerms {
            encounter: parsed_terms.encounter,
            special_combat: parsed_terms.special_combat,
            escape_success: parsed_terms.escape_success,
            escape_failure: parsed_terms.escape_failure,
            victory: parsed_terms.victory,
            defeat: parsed_terms.defeat,
            exp_received: parsed_terms.exp_received,
            gold_received_a: parsed_terms.gold_received_a,
            gold_received_b: parsed_terms.gold_received_b,
            item_received: parsed_terms.item_received,
            attacking: parsed_terms.attacking,
            gold: parsed_terms.gold,
            battle_fight: parsed_terms.battle_fight,
            battle_auto: parsed_terms.battle_auto,
            battle_escape: parsed_terms.battle_escape,
            command_attack: parsed_terms.command_attack,
            command_defend: parsed_terms.command_defend,
            command_item: parsed_terms.command_item,
            command_skill: parsed_terms.command_skill,
            menu_equipment: parsed_terms.menu_equipment,
            menu_save: parsed_terms.menu_save,
            menu_quit: parsed_terms.menu_quit,
            new_game: parsed_terms.new_game,
            load_game: parsed_terms.load_game,
            exit_game: parsed_terms.exit_game,
            status: parsed_terms.status,
            level: parsed_terms.level,
            health_points: parsed_terms.health_points,
            spirit_points: parsed_terms.spirit_points,
            normal_status: parsed_terms.normal_status,
            exp_short: parsed_terms.exp_short,
            lvl_short: parsed_terms.lvl_short,
            hp_short: parsed_terms.hp_short,
            sp_short: parsed_terms.sp_short,
            sp_cost: parsed_terms.sp_cost,
            attack: parsed_terms.attack,
            defense: parsed_terms.defense,
            spirit: parsed_terms.spirit,
            agility: parsed_terms.agility,
            weapon: parsed_terms.weapon,
            shield: parsed_terms.shield,
            armor: parsed_terms.armor,
            helmet: parsed_terms.helmet,
            accessory: parsed_terms.accessory,
            save_game_message: parsed_terms.save_game_message,
            load_game_message: parsed_terms.load_game_message,
            file: parsed_terms.file,
            exit_game_message: parsed_terms.exit_game_message,
            yes: parsed_terms.yes,
            no: parsed_terms.no,
            row: parsed_terms.row,
            order: parsed_terms.order,
            wait_on: parsed_terms.wait_on,
            wait_off: parsed_terms.wait_off,
            shop_greeting: parsed_terms.shop_greeting,
            shop_buy: parsed_terms.shop_buy,
            shop_sell: parsed_terms.shop_sell,
            shop_leave: parsed_terms.shop_leave,
            shop_buy_select: parsed_terms.shop_buy_select,
            shop_sell_select: parsed_terms.shop_sell_select,
            possessed_items: parsed_terms.possessed_items,
            equipped_items: parsed_terms.equipped_items,
            inn_greeting_1: parsed_terms.inn_greeting_1,
            inn_greeting_2: parsed_terms.inn_greeting_2,
            inn_accept: parsed_terms.inn_accept,
            inn_cancel: parsed_terms.inn_cancel,
        });

        let parsed_system = parse_ldb_system(&ldb_bytes)
            .map_err(|e| IrError::InvalidProjectReport(format!("failed to parse system: {e}")))?;
        for tag in &parsed_system.unknown_chunks {
            unknown_chunks.push(IrUnknownChunk {
                source_file: "RPG_RT.ldb".to_owned(),
                scope: "system".to_owned(),
                record_id: None,
                chunk_tag: *tag,
            });
        }
        let starts = parsed_starts.as_ref();
        let vehicles = vec![
            IrVehicle {
                kind: IrVehicleKind::Boat,
                character_name: parsed_system.boat_name.clone(),
                character_index: parsed_system.boat_index,
                bgm: map_music(parsed_system.boat_music.clone()),
                start_map_id: starts.map_or(0, |s| s.boat_map_id),
                start_x: starts.map_or(0, |s| s.boat_x),
                start_y: starts.map_or(0, |s| s.boat_y),
            },
            IrVehicle {
                kind: IrVehicleKind::Ship,
                character_name: parsed_system.ship_name.clone(),
                character_index: parsed_system.ship_index,
                bgm: map_music(parsed_system.ship_music.clone()),
                start_map_id: starts.map_or(0, |s| s.ship_map_id),
                start_x: starts.map_or(0, |s| s.ship_x),
                start_y: starts.map_or(0, |s| s.ship_y),
            },
            IrVehicle {
                kind: IrVehicleKind::Airship,
                character_name: parsed_system.airship_name.clone(),
                character_index: parsed_system.airship_index,
                bgm: map_music(parsed_system.airship_music.clone()),
                start_map_id: starts.map_or(0, |s| s.airship_map_id),
                start_x: starts.map_or(0, |s| s.airship_x),
                start_y: starts.map_or(0, |s| s.airship_y),
            },
        ];
        let mut battle_commands = report
            .get("battle_commands")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                Some(IrBattleCommand {
                    id: as_u32(entry.get("id"))?,
                    name: as_opt_str(entry.get("name")).unwrap_or_default(),
                    command_type: as_i32(entry.get("command_type")).unwrap_or(0),
                })
            })
            .collect::<Vec<_>>();
        battle_commands.sort_by_key(|c| c.id);
        let battle_type = as_i32(report.get("battle_type"));
        let system = Some(IrSystemConfig {
            ldb_id: parsed_system.ldb_id,
            boat_name: parsed_system.boat_name,
            ship_name: parsed_system.ship_name,
            airship_name: parsed_system.airship_name,
            title_name: parsed_system.title_name,
            gameover_name: parsed_system.gameover_name,
            system_name: parsed_system.system_name,
            system2_name: parsed_system.system2_name,
            party: parsed_system.party,
            menu_commands: parsed_system.menu_commands,
            battle_type,
            battle_commands,
            title_music: map_music(parsed_system.title_music),
            battle_music: map_music(parsed_system.battle_music),
            battle_end_music: map_music(parsed_system.battle_end_music),
            inn_music: map_music(parsed_system.inn_music),
            cursor_se: map_sound(parsed_system.cursor_se),
            decision_se: map_sound(parsed_system.decision_se),
            cancel_se: map_sound(parsed_system.cancel_se),
            buzzer_se: map_sound(parsed_system.buzzer_se),
            message_stretch: parsed_system.message_stretch,
            font_id: parsed_system.font_id,
        });
        (chipsets, common_events, system, terrains, vehicles, terms)
    } else {
        (Vec::new(), Vec::new(), None, Vec::new(), Vec::new(), None)
    };
    let mut actors = parse_actors(report.get("actors").and_then(Value::as_array));
    let mut classes = parse_classes(report.get("classes").and_then(Value::as_array));
    let mut skills = parse_skills(report.get("skills").and_then(Value::as_array));
    let mut items = parse_items(report.get("items").and_then(Value::as_array));
    let mut states = parse_states(report.get("states").and_then(Value::as_array));
    let mut animations =
        parse_animations(report.get("animations").and_then(Value::as_array), &session)?;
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
    animations.sort_by_key(|animation| animation.id);
    enemies.sort_by_key(|e| e.id);
    troops.sort_by_key(|t| t.id);
    battler_animations.sort_by_key(|animation| animation.id);
    chipsets.sort_by_key(|c| c.id);
    common_events.sort_by_key(|ce| ce.id);
    terrains.sort_by_key(|t| t.id);
    unknown_chunks.sort_by(|a, b| {
        (&a.source_file, &a.scope, a.record_id, a.chunk_tag).cmp(&(
            &b.source_file,
            &b.scope,
            b.record_id,
            b.chunk_tag,
        ))
    });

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
        animations,
        enemies,
        troops,
        battler_animations,
        chipsets,
        common_events,
        system,
        terrains,
        vehicles,
        terms,
        unknown_chunks,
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

fn optional_i32(value: Option<&Value>, context: &str) -> Result<Option<i32>, IrError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => as_i32(Some(value)).map(Some).ok_or_else(|| {
            IrError::InvalidProjectReport(format!("{context} is not a valid signed 32-bit integer"))
        }),
    }
}

fn optional_u32(value: Option<&Value>, context: &str) -> Result<Option<u32>, IrError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => as_u32(Some(value)).map(Some).ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "{context} is not a valid unsigned 32-bit integer"
            ))
        }),
    }
}

fn optional_string(value: Option<&Value>, context: &str) -> Result<Option<String>, IrError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => as_opt_str(Some(value))
            .ok_or_else(|| IrError::InvalidProjectReport(format!("{context} is not a string")))
            .map(Some),
    }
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
                chipset_id: None,
                scroll_type: None,
                lower_layer: Vec::new(),
                upper_layer: Vec::new(),
                events: Vec::new(),
            })
        })
        .collect()
}

fn parse_stat_curves(value: Option<&Value>) -> Option<IrStatCurves> {
    let obj = value?.as_object()?;
    let read_vec = |k: &str| -> Vec<i32> {
        obj.get(k)
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(as_i32_ref).collect())
            .unwrap_or_default()
    };
    let curves = IrStatCurves {
        max_hp: read_vec("max_hp"),
        max_sp: read_vec("max_sp"),
        attack: read_vec("attack"),
        defense: read_vec("defense"),
        spirit: read_vec("spirit"),
        agility: read_vec("agility"),
    };
    if curves.max_hp.is_empty() && curves.attack.is_empty() {
        None
    } else {
        Some(curves)
    }
}

fn as_i32_ref(v: &Value) -> Option<i32> {
    v.as_i64().and_then(|n| i32::try_from(n).ok())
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
                character_index: as_i32(entry.get("character_index")),
                face: as_opt_str(entry.get("face")),
                face_index: as_i32(entry.get("face_index")),
                battle_x: as_i32(entry.get("battle_x")),
                battle_y: as_i32(entry.get("battle_y")),
                battler_animation_id: as_u32(entry.get("battler_animation_id")),
                two_weapon: entry
                    .get("two_weapon")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                exp_base: as_i32(entry.get("exp_base")),
                exp_inflation: as_i32(entry.get("exp_inflation")),
                exp_correction: as_i32(entry.get("exp_correction")),
                parameters: parse_stat_curves(entry.get("parameters")),
                battle_commands: entry
                    .get("battle_commands")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_i64)
                            .filter(|&v| v > 0)
                            .map(|v| v as u32)
                            .collect()
                    })
                    .unwrap_or_default(),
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
                occasion_field: entry.get("occasion_field").and_then(Value::as_bool),
                occasion_battle: entry.get("occasion_battle").and_then(Value::as_bool),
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
                    weapon_animation: as_i32(entry.get("weapon_animation")),
                    state_chance: as_i32(entry.get("state_chance")).unwrap_or(0),
                })
            } else {
                None
            };
            let parse_bool_vec = |key: &str| -> Vec<bool> {
                entry
                    .get(key)
                    .and_then(Value::as_array)
                    .map(|vals| vals.iter().filter_map(Value::as_bool).collect())
                    .unwrap_or_default()
            };
            let occasion_field = match (
                entry.get("occasion_field1").and_then(Value::as_bool),
                entry.get("occasion_field").and_then(Value::as_bool),
            ) {
                (Some(a), Some(b)) => Some(a || b),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            Some(IrItem {
                id,
                name: as_opt_str(entry.get("name")).unwrap_or_default(),
                description: as_opt_str(entry.get("description")),
                kind,
                price: as_i32(entry.get("price")),
                uses: as_i32(entry.get("uses")),
                equipment_stats,
                recover_hp: as_i32(entry.get("recover_hp")),
                recover_hp_rate: as_i32(entry.get("recover_hp_rate")),
                recover_sp: as_i32(entry.get("recover_sp")),
                recover_sp_rate: as_i32(entry.get("recover_sp_rate")),
                occasion_field,
                occasion_battle: entry.get("occasion_battle").and_then(Value::as_bool),
                actor_set: parse_bool_vec("actor_set"),
                class_set: parse_bool_vec("class_set"),
                state_set: parse_bool_vec("state_set"),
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
                exp_base: as_i32(entry.get("exp_base")),
                exp_inflation: as_i32(entry.get("exp_inflation")),
                exp_correction: as_i32(entry.get("exp_correction")),
                parameters: parse_stat_curves(entry.get("parameters")),
                battler_animation_id: as_u32(entry.get("battler_animation_id")),
                battle_commands: entry
                    .get("battle_commands")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_i64)
                            .filter(|&v| v > 0)
                            .map(|v| v as u32)
                            .collect()
                    })
                    .unwrap_or_default(),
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
                battler_animation_id: as_u32(entry.get("battler_animation_id")),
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
                battler_hue: as_i32(entry.get("battler_hue")),
                transparent: entry.get("transparent").and_then(Value::as_bool),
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
    let auto_alignment = entry
        .get("auto_alignment")
        .and_then(Value::as_bool)
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "troop id={id} has no valid auto_alignment flag in Project Core"
            ))
        })?;
    let appear_randomly = entry
        .get("appear_randomly")
        .and_then(Value::as_bool)
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "troop id={id} has no valid appear_randomly flag in Project Core"
            ))
        })?;
    let terrain_set = match entry.get("terrain_set") {
        None | Some(Value::Null) => None,
        Some(Value::Array(values)) => Some(
            values
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    value.as_bool().ok_or_else(|| {
                        IrError::InvalidProjectReport(format!(
                            "troop id={id} terrain_set index={index} is not boolean"
                        ))
                    })
                })
                .collect::<Result<Vec<_>, IrError>>()?,
        ),
        Some(_) => {
            return Err(IrError::InvalidProjectReport(format!(
                "troop id={id} has malformed terrain_set data in Project Core"
            )));
        }
    };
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
        auto_alignment: Some(auto_alignment),
        terrain_set,
        appear_randomly: Some(appear_randomly),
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

fn parse_animations(
    arr: Option<&Vec<Value>>,
    session: &ProjectSession,
) -> Result<Vec<IrAnimation>, IrError> {
    arr.into_iter()
        .flatten()
        .map(|entry| {
            let id = as_u32(entry.get("id")).ok_or_else(|| {
                IrError::InvalidProjectReport("animation record is missing a valid id".to_owned())
            })?;
            let record = read_database_record(session, "animations", id)?;
            parse_animation_record(entry, &record)
        })
        .collect()
}

fn parse_animation_record(entry: &Value, record: &Value) -> Result<IrAnimation, IrError> {
    let id = as_u32(entry.get("id")).ok_or_else(|| {
        IrError::InvalidProjectReport("animation record is missing a valid id".to_owned())
    })?;
    let declared_frame_count = entry
        .get("frame_count")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "animation id={id} has no valid frame_count in Project Core"
            ))
        })?;
    let raw_frames = record
        .get("frames")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "animation id={id} has no decoded frame records in Project Core"
            ))
        })?;
    if raw_frames.len() != declared_frame_count {
        return Err(IrError::InvalidProjectReport(format!(
            "animation id={id} declares {declared_frame_count} frames but Project Core returned {} decoded frame records",
            raw_frames.len()
        )));
    }
    let frames = raw_frames
        .iter()
        .enumerate()
        .map(|(frame_index, frame)| {
            let context = format!("animation id={id} frame index={frame_index}");
            let raw_cells = frame
                .get("cells")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    IrError::InvalidProjectReport(format!(
                        "{context} has no decoded cell records in Project Core"
                    ))
                })?;
            let cells = raw_cells
                .iter()
                .enumerate()
                .map(|(cell_index, cell)| {
                    let cell_context = format!("{context} cell index={cell_index}");
                    Ok(IrAnimationCellData {
                        id: optional_u32(cell.get("id"), &format!("{cell_context} id"))?,
                        valid: optional_i32(cell.get("valid"), &format!("{cell_context} valid"))?,
                        cell_id: optional_i32(
                            cell.get("cell_id"),
                            &format!("{cell_context} cell_id"),
                        )?,
                        x: optional_i32(cell.get("x"), &format!("{cell_context} x"))?,
                        y: optional_i32(cell.get("y"), &format!("{cell_context} y"))?,
                        zoom: optional_i32(cell.get("zoom"), &format!("{cell_context} zoom"))?,
                        tone_red: optional_i32(
                            cell.get("tone_red"),
                            &format!("{cell_context} tone_red"),
                        )?,
                        tone_green: optional_i32(
                            cell.get("tone_green"),
                            &format!("{cell_context} tone_green"),
                        )?,
                        tone_blue: optional_i32(
                            cell.get("tone_blue"),
                            &format!("{cell_context} tone_blue"),
                        )?,
                        tone_gray: optional_i32(
                            cell.get("tone_gray"),
                            &format!("{cell_context} tone_gray"),
                        )?,
                        transparency: optional_i32(
                            cell.get("transparency"),
                            &format!("{cell_context} transparency"),
                        )?,
                    })
                })
                .collect::<Result<Vec<_>, IrError>>()?;
            Ok(IrAnimationFrame {
                id: optional_u32(frame.get("id"), &format!("{context} id"))?,
                cells,
            })
        })
        .collect::<Result<Vec<_>, IrError>>()?;
    let raw_timings = record
        .get("timings")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let declared_timing_count = entry
        .get("timing_count")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(0);
    if raw_timings.len() != declared_timing_count {
        return Err(IrError::InvalidProjectReport(format!(
            "animation id={id} declares {declared_timing_count} timings but Project Core returned {} decoded timing records",
            raw_timings.len()
        )));
    }
    let timings = raw_timings
        .iter()
        .enumerate()
        .map(|(index, timing)| {
            let context = format!("animation id={id} timing index={index}");
            Ok(IrAnimationTiming {
                id: optional_u32(timing.get("id"), &format!("{context} id"))?,
                frame: optional_i32(timing.get("frame"), &format!("{context} frame"))?,
                se_name: optional_string(timing.get("se_name"), &format!("{context} se_name"))?,
                se_volume: optional_i32(timing.get("se_volume"), &format!("{context} se_volume"))?,
                se_tempo: optional_i32(timing.get("se_tempo"), &format!("{context} se_tempo"))?,
                se_balance: optional_i32(
                    timing.get("se_balance"),
                    &format!("{context} se_balance"),
                )?,
                flash_scope: optional_i32(
                    timing.get("flash_scope"),
                    &format!("{context} flash_scope"),
                )?,
                flash_red: optional_i32(timing.get("flash_red"), &format!("{context} flash_red"))?,
                flash_green: optional_i32(
                    timing.get("flash_green"),
                    &format!("{context} flash_green"),
                )?,
                flash_blue: optional_i32(
                    timing.get("flash_blue"),
                    &format!("{context} flash_blue"),
                )?,
                flash_power: optional_i32(
                    timing.get("flash_power"),
                    &format!("{context} flash_power"),
                )?,
                screen_shake: optional_i32(
                    timing.get("screen_shake"),
                    &format!("{context} screen_shake"),
                )?,
            })
        })
        .collect::<Result<Vec<_>, IrError>>()?;
    Ok(IrAnimation {
        id,
        name: as_opt_str(entry.get("name")).unwrap_or_default(),
        animation_name: optional_string(
            entry.get("animation_name"),
            &format!("animation id={id} animation_name"),
        )?,
        large: match entry.get("large") {
            None | Some(Value::Null) => None,
            Some(value) => Some(value.as_bool().ok_or_else(|| {
                IrError::InvalidProjectReport(format!(
                    "animation id={id} has invalid large flag in Project Core"
                ))
            })?),
        },
        scope: optional_i32(entry.get("scope"), &format!("animation id={id} scope"))?,
        position: optional_i32(
            entry.get("position"),
            &format!("animation id={id} position"),
        )?,
        frames,
        timings,
    })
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
                animation_type: optional_i32(
                    pose.get("animation_type"),
                    &format!("battler animation id={id} pose index={index} animation_type"),
                )?,
                battle_animation_id: optional_i32(
                    pose.get("battle_animation_id"),
                    &format!("battler animation id={id} pose index={index} battle_animation_id"),
                )?,
            })
        })
        .collect::<Result<Vec<_>, IrError>>()?;
    let raw_weapons = record
        .get("weapons")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "battler animation id={id} has no decoded weapon records in Project Core"
            ))
        })?;
    let declared_weapon_count = entry
        .get("weapon_count")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(|| {
            IrError::InvalidProjectReport(format!(
                "battler animation id={id} has no valid weapon_count in Project Core"
            ))
        })?;
    if raw_weapons.len() != declared_weapon_count {
        return Err(IrError::InvalidProjectReport(format!(
            "battler animation id={id} declares {declared_weapon_count} weapons but Project Core returned {} decoded weapon records",
            raw_weapons.len()
        )));
    }
    let weapons = raw_weapons
        .iter()
        .enumerate()
        .map(|(index, weapon)| {
            let context = format!("battler animation id={id} weapon index={index}");
            Ok(IrBattlerAnimationWeapon {
                id: optional_u32(weapon.get("id"), &format!("{context} id"))?,
                name: optional_string(weapon.get("name"), &format!("{context} name"))?,
                weapon_name: optional_string(
                    weapon.get("weapon_name"),
                    &format!("{context} weapon_name"),
                )?,
                weapon_index: optional_i32(
                    weapon.get("weapon_index"),
                    &format!("{context} weapon_index"),
                )?,
            })
        })
        .collect::<Result<Vec<_>, IrError>>()?;
    Ok(IrBattlerAnimation {
        id,
        name: as_opt_str(entry.get("name")).unwrap_or_default(),
        speed: as_i32(entry.get("speed")),
        poses,
        weapons,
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
    use super::{
        parse_actors, parse_animation_record, parse_battler_animation_record, parse_items,
        parse_troop_record,
    };
    use serde_json::json;

    #[test]
    fn actor_record_preserves_map_charset_index() {
        let records = vec![json!({
            "id": 7,
            "name": "Mage",
            "character": "Actor2",
            "character_index": 6
        })];
        let actor = parse_actors(Some(&records)).pop().expect("actor record");
        let serialized = serde_json::to_value(actor).expect("serialized IR actor");

        assert_eq!(serialized["character"], "Actor2");
        assert_eq!(serialized["character_index"], 6);

        let legacy_records = vec![json!({"id": 8, "name": "Old Mage", "character": "Actor1"})];
        let legacy = parse_actors(Some(&legacy_records))
            .pop()
            .expect("legacy actor record");
        let legacy_json = serde_json::to_value(legacy).expect("serialized legacy IR actor");
        assert!(legacy_json["character_index"].is_null());
    }

    #[test]
    fn troop_record_preserves_member_order_coordinates_and_visibility() {
        let summary = json!({"id": 7, "name": "Mantis group", "member_count": 2, "page_count": 0, "auto_alignment": true, "terrain_set": [true, false], "appear_randomly": false});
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
        assert_eq!(troop.auto_alignment, Some(true));
        assert_eq!(troop.terrain_set, Some(vec![true, false]));
        assert_eq!(troop.appear_randomly, Some(false));
    }

    #[test]
    fn troop_record_fails_closed_on_incomplete_member_data() {
        let summary = json!({"id": 7, "name": "Mantis group", "member_count": 1, "page_count": 0, "auto_alignment": false, "appear_randomly": false});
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
            &json!({"id": 7, "name": "Mantis group", "member_count": 2, "page_count": 0, "auto_alignment": false, "appear_randomly": false}),
            &json!({"members": [{"id": 1, "enemy_id": 3, "x": 132, "y": 108, "invisible": false}]}),
        )
        .expect_err("declared and decoded member counts must match");
        assert!(count_mismatch.to_string().contains("declares 2 members"));
    }

    #[test]
    fn troop_record_fails_closed_on_missing_alignment_and_malformed_terrain() {
        let member = json!({"id": 1, "enemy_id": 3, "x": 132, "y": 108, "invisible": false});
        let summary_without_alignment = json!({"id": 7, "name": "Mantis group", "member_count": 1, "page_count": 0, "appear_randomly": false});
        let missing_alignment = parse_troop_record(
            &summary_without_alignment,
            &json!({"members": [member.clone()]}),
        )
        .expect_err("formation mode must be explicit in the typed project contract");
        assert!(missing_alignment.to_string().contains("auto_alignment"));

        let malformed_terrain = parse_troop_record(
            &json!({"id": 7, "name": "Mantis group", "member_count": 1, "page_count": 0, "auto_alignment": false, "appear_randomly": false, "terrain_set": [true, "bad"]}),
            &json!({"members": [member]}),
        )
        .expect_err("terrain bitsets must not be silently coerced");
        assert!(
            malformed_terrain
                .to_string()
                .contains("terrain_set index=1")
        );
    }

    #[test]
    fn battler_animation_record_preserves_battler_index() {
        let summary =
            json!({"id": 25, "name": "Hero", "speed": 5, "pose_count": 2, "weapon_count": 1});
        let record = json!({
            "poses": [
                {"id": 1, "name": "Idle", "battler_name": "HeroIdle", "battler_index": 2, "animation_type": 1, "battle_animation_id": 7},
                {"id": 2, "name": "Left Attack", "battler_name": "HeroAttack", "battler_index": 0, "animation_type": 2, "battle_animation_id": 9}
            ],
            "weapons": [
                {"id": 3, "name": "Sword", "weapon_name": "BattleWeapon", "weapon_index": 4}
            ]
        });

        let animation =
            parse_battler_animation_record(&summary, &record).expect("decoded battler animation");

        assert_eq!(animation.poses[0].battler_index, Some(2));
        assert_eq!(animation.poses[1].battler_index, Some(0));
        assert_eq!(animation.poses[0].animation_type, Some(1));
        assert_eq!(animation.poses[0].battle_animation_id, Some(7));
        assert_eq!(animation.poses[1].animation_type, Some(2));
        assert_eq!(animation.poses[1].battle_animation_id, Some(9));
        assert_eq!(animation.weapons[0].id, Some(3));
        assert_eq!(
            animation.weapons[0].weapon_name.as_deref(),
            Some("BattleWeapon")
        );
        assert_eq!(animation.weapons[0].weapon_index, Some(4));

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

    #[test]
    fn battler_animation_record_fails_closed_on_incomplete_or_malformed_weapon_data() {
        let summary =
            json!({"id": 25, "name": "Hero", "speed": 5, "pose_count": 1, "weapon_count": 1});
        let missing_weapon = parse_battler_animation_record(
            &summary,
            &json!({"poses": [{"id": 1, "name": "Idle", "battler_name": "Hero", "battler_index": 2}], "weapons": []}),
        )
        .expect_err("declared and decoded weapon counts must match");
        assert!(missing_weapon.to_string().contains("declares 1 weapons"));

        let malformed_pose = parse_battler_animation_record(
            &summary,
            &json!({"poses": [{"id": 1, "name": "Idle", "battler_name": "Hero", "battler_index": 2, "animation_type": "bad"}], "weapons": [{"id": 1}]}),
        )
        .expect_err("malformed animation type must not be silently dropped");
        assert!(malformed_pose.to_string().contains("animation_type"));

        let malformed_weapon = parse_battler_animation_record(
            &summary,
            &json!({"poses": [{"id": 1, "name": "Idle", "battler_name": "Hero", "battler_index": 2}], "weapons": [{"id": 1, "weapon_index": "bad"}]}),
        )
        .expect_err("malformed weapon index must not be silently dropped");
        assert!(malformed_weapon.to_string().contains("weapon_index"));
    }

    #[test]
    fn equipment_ir_preserves_rpgmaker_weapon_animation_reference() {
        let items = parse_items(Some(&vec![json!({
            "id": 17,
            "name": "Club",
            "item_type": 1,
            "animation_id": 3,
            "weapon_animation": 12
        })]));

        assert_eq!(
            items[0]
                .equipment_stats
                .as_ref()
                .expect("weapon stats")
                .weapon_animation,
            Some(12)
        );
    }

    #[test]
    fn animation_ir_preserves_frame_cell_transforms_and_fails_closed_on_bad_counts() {
        let summary = json!({
            "id": 9,
            "name": "Impact",
            "animation_name": "Battle2/Impact",
            "large": true,
            "scope": 0,
            "position": 2,
            "frame_count": 2
        });
        let record = json!({
            "frames": [
                {"id": 1, "cells": [{
                    "id": 1, "valid": 1, "cell_id": 7, "x": -12, "y": 8,
                    "zoom": 120, "tone_red": 100, "tone_green": 90,
                    "tone_blue": 80, "tone_gray": 0, "transparency": 25
                }]},
                {"id": 2, "cells": []}
            ]
        });

        let animation = parse_animation_record(&summary, &record).expect("decoded animation");

        assert_eq!(animation.id, 9);
        assert_eq!(animation.animation_name.as_deref(), Some("Battle2/Impact"));
        assert_eq!(animation.large, Some(true));
        assert_eq!(animation.frames.len(), 2);
        assert_eq!(animation.frames[0].cells[0].cell_id, Some(7));
        assert_eq!(animation.frames[0].cells[0].x, Some(-12));
        assert_eq!(animation.frames[0].cells[0].y, Some(8));
        assert_eq!(animation.frames[0].cells[0].zoom, Some(120));
        assert_eq!(animation.frames[0].cells[0].tone_gray, Some(0));
        assert_eq!(animation.frames[0].cells[0].transparency, Some(25));

        let count_error = parse_animation_record(&summary, &json!({"frames": []}))
            .expect_err("frame count mismatch must not silently discard animation frames");
        assert!(count_error.to_string().contains("declares 2 frames"));

        let malformed_cell = parse_animation_record(
            &json!({"id": 9, "name": "Impact", "frame_count": 1}),
            &json!({"frames": [{"id": 1, "cells": [{"cell_id": "bad"}]}]}),
        )
        .expect_err("malformed cell indices must remain an explicit IR diagnostic");
        assert!(malformed_cell.to_string().contains("cell_id"));
    }

    #[test]
    fn animation_ir_preserves_timings_sfx_flash_shake_and_fails_closed() {
        let summary = json!({
            "id": 12,
            "name": "Fire Slash",
            "animation_name": "Slash",
            "large": false,
            "scope": 0,
            "position": 1,
            "frame_count": 1,
            "timing_count": 1
        });
        let record = json!({
            "frames": [{"id": 1, "cells": []}],
            "timings": [{
                "id": 1,
                "frame": 3,
                "se_name": "Slash1",
                "se_volume": 90,
                "se_tempo": 110,
                "se_balance": 50,
                "flash_scope": 1,
                "flash_red": 31,
                "flash_green": 12,
                "flash_blue": 0,
                "flash_power": 24,
                "screen_shake": 2
            }]
        });

        let anim =
            parse_animation_record(&summary, &record).expect("decoded animation with timings");
        assert_eq!(anim.timings.len(), 1);
        assert_eq!(anim.timings[0].frame, Some(3));
        assert_eq!(anim.timings[0].se_name.as_deref(), Some("Slash1"));
        assert_eq!(anim.timings[0].se_volume, Some(90));
        assert_eq!(anim.timings[0].flash_scope, Some(1));
        assert_eq!(anim.timings[0].flash_power, Some(24));
        assert_eq!(anim.timings[0].screen_shake, Some(2));

        let timing_mismatch = parse_animation_record(
            &summary,
            &json!({"frames": [{"id": 1, "cells": []}], "timings": []}),
        )
        .expect_err("timing count mismatch must fail closed");
        assert!(timing_mismatch.to_string().contains("declares 1 timings"));

        let bad_timing = parse_animation_record(
            &summary,
            &json!({"frames": [{"id": 1, "cells": []}], "timings": [{"id": 1, "frame": "oops"}]}),
        )
        .expect_err("malformed timing frame must fail closed");
        assert!(bad_timing.to_string().contains("frame"));
    }
}
