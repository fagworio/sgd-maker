use sgd_maker_md_battle::{MAX_PARTY_MEMBERS, MAX_TROOP_ENEMIES};
use sgd_maker_md_ir::{IrBattlerAnimation, IrDocument, IrTroop};

/// Physical ROM budget cap for distinct Monster graphics compiled into the multi-troop catalog.
/// Unlike a fixed troop-position cap, this allows arbitrary valid troops (including CallBattle targets
/// beyond the 4th troop) as long as distinct Monster assets fit within the ROM profile.
pub const MAX_CATALOG_ENEMY_ASSETS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattlePoseAsset {
    pub asset_name: String,
    pub row: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorBattleAssets {
    pub actor_id: u32,
    /// Index of this actor in the full, ID-sorted MD05 actor database table.
    pub actor_spec_index: u16,
    pub battle_x: u16,
    pub battle_y: u16,
    pub idle: BattlePoseAsset,
    pub attack: BattlePoseAsset,
    pub skill: BattlePoseAsset,
    pub victory: BattlePoseAsset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectBattleData {
    pub document: IrDocument,
    pub selected_troop_id: u32,
    pub actor_assets: Vec<ActorBattleAssets>,
    /// One entry per visible TroopMember of the primary troop, in the exact order authored by RPG Maker.
    pub enemy_asset_names: Vec<Option<String>>,
    /// Deduplicated Monster asset names across ALL compiled troops in the multi-troop ROM catalog.
    pub catalog_enemy_asset_names: Vec<String>,
}

/// Selects real battle assets from the semantic Project Core IR.
///
/// This function does not read LCF or convert it to another format. Missing semantic
/// fields are errors, so strict asset mode cannot silently fall back to placeholder data.
pub fn select_project_battle_data(
    source: &IrDocument,
    requested_troop_id: Option<u32>,
) -> Result<ProjectBattleData, String> {
    if source.source.starting_party_actor_ids.is_empty() {
        return Err(
            "project starting party is empty; real battle mode refuses to invent a hero".to_owned(),
        );
    }
    if source.source.starting_party_actor_ids.len() > MAX_PARTY_MEMBERS {
        return Err(format!(
            "project starting party contains {} actors; the MD08 party profile supports at most {MAX_PARTY_MEMBERS}",
            source.source.starting_party_actor_ids.len(),
        ));
    }

    let mut actors = source.actors.iter().collect::<Vec<_>>();
    actors.sort_by_key(|actor| actor.id);
    let mut seen_party_ids = std::collections::BTreeSet::new();
    let party_actors = source
        .source
        .starting_party_actor_ids
        .iter()
        .map(|actor_id| {
            if !seen_party_ids.insert(*actor_id) {
                return Err(format!(
                    "project starting party repeats actor id={actor_id}"
                ));
            }
            let actor_spec_index = actors
                .iter()
                .position(|actor| actor.id == *actor_id)
                .ok_or_else(|| {
                    format!("project starting party references missing actor id={actor_id}")
                })?;
            Ok((actors[actor_spec_index], actor_spec_index))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let mut actor_assets = Vec::with_capacity(party_actors.len());
    for (actor, actor_spec_index) in party_actors {
        let animation_id = actor.battler_animation_id.ok_or_else(|| {
            format!(
                "actor id={} has no battler animation reference in Project Core IR",
                actor.id
            )
        })?;
        let animation = source
            .battler_animations
            .iter()
            .find(|animation| animation.id == animation_id)
            .ok_or_else(|| {
                format!(
                    "actor id={} references missing battler animation id={animation_id}",
                    actor.id
                )
            })?;
        let battle_x = actor
            .battle_x
            .ok_or_else(|| format!("actor id={} has no battle_x in Project Core IR", actor.id))?;
        let battle_y = actor
            .battle_y
            .ok_or_else(|| format!("actor id={} has no battle_y in Project Core IR", actor.id))?;
        actor_assets.push(ActorBattleAssets {
            actor_id: actor.id,
            actor_spec_index: u16::try_from(actor_spec_index)
                .map_err(|_| format!("actor id={} exceeds the 16-bit actor table", actor.id))?,
            battle_x: u16::try_from(battle_x)
                .map_err(|_| format!("actor id={} has invalid battle_x={battle_x}", actor.id))?,
            battle_y: u16::try_from(battle_y)
                .map_err(|_| format!("actor id={} has invalid battle_y={battle_y}", actor.id))?,
            idle: pose_asset(animation, &["idle", "basic"], actor.id, "idle")?,
            attack: pose_asset(animation, &["left attack", "attack"], actor.id, "attack")?,
            skill: pose_asset(animation, &["skill", "magic"], actor.id, "skill")?,
            victory: pose_asset(animation, &["victory", "win"], actor.id, "victory")?,
        });
    }

    let selected_troop_id = match requested_troop_id {
        Some(id) => id,
        None => source
            .troops
            .iter()
            .filter(|troop| {
                !troop.members.is_empty()
                    && troop.members.len() <= MAX_TROOP_ENEMIES
                    && troop.members.iter().all(|member| !member.invisible)
            })
            .map(|troop| troop.id)
            .min()
            .ok_or_else(|| {
                format!(
                    "Project Core IR has no visible troop with at most {MAX_TROOP_ENEMIES} members"
                )
            })?,
    };
    let selected_troop = source
        .troops
        .iter()
        .find(|troop| troop.id == selected_troop_id)
        .ok_or_else(|| format!("troop id={selected_troop_id} is not present in Project Core IR"))?;
    validate_troop(selected_troop)?;

    let enemy_asset_names = selected_troop
        .members
        .iter()
        .map(|member| {
            let enemy = source
                .enemies
                .iter()
                .find(|enemy| enemy.id == member.enemy_id)
                .ok_or_else(|| {
                    format!(
                        "troop id={} member id={} references missing enemy id={}",
                        selected_troop.id, member.id, member.enemy_id
                    )
                })?;
            let name = enemy
                .battler_name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .ok_or_else(|| {
                    format!(
                        "enemy id={} ({}) has no battler_name in Project Core IR; placeholder fallback is disabled",
                        enemy.id, enemy.name
                    )
                })?;
            Ok(Some(name.to_owned()))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let mut selected_troop_ids = vec![selected_troop_id];
    let mut selected_enemy_ids = selected_troop
        .members
        .iter()
        .map(|member| member.enemy_id)
        .collect::<std::collections::BTreeSet<_>>();
    let mut catalog_enemy_asset_set = enemy_asset_names
        .iter()
        .flatten()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();

    /* Collect troop IDs explicitly targeted by CallBattle event commands across all project maps. */
    let mut reachable_event_troops = std::collections::BTreeSet::new();
    for map in &source.maps {
        for ev in &map.events {
            for page in &ev.pages {
                for cmd in &page.commands {
                    if let sgd_maker_md_ir::IrEventCommand::CallBattle { troop_id, .. } = cmd
                        && *troop_id > 0
                    {
                        reachable_event_troops.insert(*troop_id);
                    }
                }
            }
        }
    }

    /* Multi-troop ROM catalog: prioritize primary + CallBattle targets, then include additional valid
     * project troops (even beyond position 4) while distinct Monster assets fit MAX_CATALOG_ENEMY_ASSETS.
     * Reachable CallBattle targets are mandatory: omitting one silently is forbidden (fail-closed). */
    let mut candidate_troops = source.troops.iter().collect::<Vec<_>>();
    candidate_troops.sort_by_key(|t| (!reachable_event_troops.contains(&t.id), t.id));
    for troop in candidate_troops {
        let is_reachable = reachable_event_troops.contains(&troop.id);
        if troop.id == selected_troop_id {
            continue;
        }
        if let Err(err) = validate_troop(troop) {
            if is_reachable {
                return Err(format!(
                    "CallBattle target troop id={} failed validation and cannot be omitted: {err}",
                    troop.id
                ));
            }
            continue;
        }
        let mut troop_assets = Vec::new();
        let mut new_distinct_assets = std::collections::BTreeSet::new();
        let mut invalid_reason: Option<String> = None;
        for member in &troop.members {
            let Some(enemy) = source.enemies.iter().find(|e| e.id == member.enemy_id) else {
                invalid_reason = Some(format!(
                    "CallBattle target troop id={} member id={} references missing enemy id={}",
                    troop.id, member.id, member.enemy_id
                ));
                break;
            };
            let Some(name) = enemy
                .battler_name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
            else {
                invalid_reason = Some(format!(
                    "CallBattle target troop id={} enemy id={} ({}) has no battler_name",
                    troop.id, enemy.id, enemy.name
                ));
                break;
            };
            if !catalog_enemy_asset_set.contains(name) {
                new_distinct_assets.insert(name.to_owned());
            }
            troop_assets.push((enemy.id, name.to_owned()));
        }
        if let Some(reason) = invalid_reason {
            if is_reachable {
                return Err(reason);
            }
            continue;
        }
        if catalog_enemy_asset_set.len() + new_distinct_assets.len() <= MAX_CATALOG_ENEMY_ASSETS {
            selected_troop_ids.push(troop.id);
            for (eid, name) in troop_assets {
                selected_enemy_ids.insert(eid);
                catalog_enemy_asset_set.insert(name);
            }
        } else if is_reachable {
            return Err(format!(
                "CallBattle target troop id={} ({}) exceeds MAX_CATALOG_ENEMY_ASSETS={} ({} existing + {} new distinct monster assets)",
                troop.id,
                troop.name,
                MAX_CATALOG_ENEMY_ASSETS,
                catalog_enemy_asset_set.len(),
                new_distinct_assets.len()
            ));
        }
    }
    for req_tid in &reachable_event_troops {
        if !selected_troop_ids.contains(req_tid) {
            return Err(format!(
                "CallBattle target troop id={req_tid} is missing from Project Core IR troops"
            ));
        }
    }

    let mut document = source.clone();
    document
        .troops
        .retain(|troop| selected_troop_ids.contains(&troop.id));
    if let Some(pos) = document
        .troops
        .iter()
        .position(|t| t.id == selected_troop_id)
        && pos > 0
    {
        let primary = document.troops.remove(pos);
        document.troops.insert(0, primary);
    }
    document
        .enemies
        .retain(|enemy| selected_enemy_ids.contains(&enemy.id));

    Ok(ProjectBattleData {
        document,
        selected_troop_id,
        actor_assets,
        enemy_asset_names,
        catalog_enemy_asset_names: catalog_enemy_asset_set.into_iter().collect(),
    })
}

fn validate_troop(troop: &IrTroop) -> Result<(), String> {
    if troop.members.len() != troop.member_count {
        return Err(format!(
            "troop id={} declares {} members but Project Core IR contains {} decoded member records",
            troop.id,
            troop.member_count,
            troop.members.len()
        ));
    }
    if troop.members.is_empty() || troop.members.len() > MAX_TROOP_ENEMIES {
        return Err(format!(
            "troop id={} has {} members; this battle profile supports 1..={MAX_TROOP_ENEMIES}",
            troop.id,
            troop.members.len()
        ));
    }
    if troop.members.iter().any(|member| member.invisible) {
        return Err(format!(
            "troop id={} contains initially invisible enemies; troop event appearance is not supported by this battle profile",
            troop.id
        ));
    }
    Ok(())
}

fn pose_asset(
    animation: &IrBattlerAnimation,
    name_needles: &[&str],
    actor_id: u32,
    role: &str,
) -> Result<BattlePoseAsset, String> {
    let pose = name_needles
        .iter()
        .find_map(|needle| {
            animation.poses.iter().find(|pose| {
                pose.name
                    .as_deref()
                    .is_some_and(|name| name.to_ascii_lowercase().contains(needle))
            })
        })
        .ok_or_else(|| {
            format!(
                "actor id={actor_id} battler animation id={} has no {role} pose matching {}",
                animation.id,
                name_needles.join("/")
            )
        })?;
    match pose.animation_type {
        Some(0) => {}
        Some(1) => {
            return Err(format!(
                "actor id={actor_id} pose '{}' uses RM2K3 battle-animation type with battle_animation_id={}; this profile does not render common Battle/Battle2 animation cells and will not substitute a BattleCharSet row",
                pose.name.as_deref().unwrap_or("<unnamed>"),
                pose.battle_animation_id.unwrap_or(1)
            ));
        }
        Some(animation_type) => {
            return Err(format!(
                "actor id={actor_id} pose '{}' has unsupported RM2K3 animation_type={animation_type}",
                pose.name.as_deref().unwrap_or("<unnamed>")
            ));
        }
        None => {
            return Err(format!(
                "actor id={actor_id} pose '{}' has no valid animation_type in Project Core IR",
                pose.name.as_deref().unwrap_or("<unnamed>")
            ));
        }
    }
    let name = pose
        .battler_name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "actor id={actor_id} pose '{}' has no battler_name; placeholder fallback is disabled",
                pose.name.as_deref().unwrap_or("<unnamed>")
            )
        })?;
    let row = pose.battler_index.ok_or_else(|| {
        format!(
            "actor id={actor_id} pose '{}' has no battler_index in Project Core IR",
            pose.name.as_deref().unwrap_or("<unnamed>")
        )
    })?;
    if !(0..8).contains(&row) {
        return Err(format!(
            "actor id={actor_id} pose '{}' has battler_index={row}; BattleCharSet supports rows 0..7",
            pose.name.as_deref().unwrap_or("<unnamed>")
        ));
    }
    Ok(BattlePoseAsset {
        asset_name: name.to_owned(),
        row: row as usize,
    })
}

#[cfg(test)]
mod tests {
    use super::select_project_battle_data;
    use sgd_maker_md_ir::{
        IR_SCHEMA_VERSION, IrActor, IrBattlerAnimation, IrBattlerAnimationPose, IrDocument,
        IrEnemy, IrProjectMetadata, IrTroop, IrTroopMember,
    };

    fn document() -> IrDocument {
        IrDocument {
            ir_version: IR_SCHEMA_VERSION.to_owned(),
            source: IrProjectMetadata {
                project_id: "test".to_owned(),
                project_revision: "r1".to_owned(),
                project_name: None,
                source_engine: "rpg_maker_2003".to_owned(),
                player_start: None,
                starting_party_actor_ids: vec![1],
            },
            maps: vec![],
            actors: vec![IrActor {
                id: 1,
                name: "Hero".to_owned(),
                title: None,
                class_id: None,
                initial_level: Some(1),
                final_level: Some(99),
                character: None,
                character_index: None,
                face: None,
                battle_x: Some(264),
                battle_y: Some(96),
                battler_animation_id: Some(25),
                initial_equipment: None,
                learned_skills: vec![],
                face_index: None,
                ..Default::default()
            }],
            classes: vec![],
            skills: vec![],
            items: vec![],
            states: vec![],
            attributes: vec![],
            animations: vec![],
            enemies: vec![IrEnemy {
                id: 3,
                name: "Mantis".to_owned(),
                battler_name: Some("Mantis".to_owned()),
                ..Default::default()
            }],
            troops: vec![IrTroop {
                id: 2,
                name: "Encounter".to_owned(),
                member_count: 2,
                page_count: 0,
                auto_alignment: Some(false),
                terrain_set: None,
                appear_randomly: Some(false),
                members: vec![
                    IrTroopMember {
                        id: 1,
                        enemy_id: 3,
                        x: 132,
                        y: 108,
                        invisible: false,
                    },
                    IrTroopMember {
                        id: 2,
                        enemy_id: 3,
                        x: 44,
                        y: 120,
                        invisible: false,
                    },
                ],
            }],
            battler_animations: vec![IrBattlerAnimation {
                id: 25,
                name: "Hero Battler".to_owned(),
                speed: Some(5),
                poses: vec![
                    IrBattlerAnimationPose {
                        id: Some(1),
                        name: Some("Basic (Idle)".to_owned()),
                        battler_name: Some("Man2 B".to_owned()),
                        battler_index: Some(2),
                        animation_type: Some(0),
                        ..Default::default()
                    },
                    IrBattlerAnimationPose {
                        id: Some(2),
                        name: Some("Left Attack".to_owned()),
                        battler_name: Some("Man2 B".to_owned()),
                        battler_index: Some(0),
                        animation_type: Some(0),
                        ..Default::default()
                    },
                    IrBattlerAnimationPose {
                        id: Some(4),
                        name: Some("Skill".to_owned()),
                        battler_name: Some("Man2 B".to_owned()),
                        battler_index: Some(0),
                        animation_type: Some(0),
                        ..Default::default()
                    },
                    IrBattlerAnimationPose {
                        id: Some(11),
                        name: Some("Victory".to_owned()),
                        battler_name: Some("Man2 B".to_owned()),
                        battler_index: Some(5),
                        animation_type: Some(0),
                        ..Default::default()
                    },
                ],
                weapons: Vec::new(),
            }],
            chipsets: Vec::new(),
            common_events: Vec::new(),
            system: None,
            terrains: Vec::new(),
            vehicles: Vec::new(),
            terms: None,
            unknown_chunks: Vec::new(),
        }
    }

    #[test]
    fn selects_project_authored_actor_pose_rows_and_troop_member_order() {
        let battle = select_project_battle_data(&document(), Some(2)).expect("battle data");

        assert_eq!(battle.actor_assets[0].battle_x, 264);
        assert_eq!(battle.actor_assets[0].battle_y, 96);
        assert_eq!(battle.actor_assets[0].idle.row, 2);
        assert_eq!(battle.actor_assets[0].attack.row, 0);
        assert_eq!(battle.actor_assets[0].skill.row, 0);
        assert_eq!(battle.actor_assets[0].victory.row, 5);
        assert_eq!(
            battle.enemy_asset_names,
            vec![Some("Mantis".to_owned()), Some("Mantis".to_owned())]
        );
        assert_eq!(battle.document.troops[0].members[1].x, 44);
    }

    #[test]
    fn refuses_invisible_enemy_without_troop_event_support() {
        let mut source = document();
        source.troops[0].members[0].invisible = true;

        let error = select_project_battle_data(&source, Some(2)).expect_err("unsupported profile");

        assert!(error.contains("initially invisible enemies"));
    }

    #[test]
    fn refuses_pose_without_battler_index_instead_of_guessing_a_row() {
        let mut source = document();
        source.battler_animations[0].poses[0].battler_index = None;

        let error = select_project_battle_data(&source, Some(2)).expect_err("missing pose row");

        assert!(error.contains("no battler_index"));
    }

    #[test]
    fn refuses_battle_animation_pose_until_common_animation_cells_are_supported() {
        let mut source = document();
        source.battler_animations[0].poses[1].animation_type = Some(1);
        source.battler_animations[0].poses[1].battle_animation_id = Some(9);

        let error =
            select_project_battle_data(&source, Some(2)).expect_err("unsupported pose type");

        assert!(error.contains("battle-animation type"));
        assert!(error.contains("battle_animation_id=9"));
        assert!(error.contains("will not substitute a BattleCharSet row"));
    }

    #[test]
    fn selects_only_the_ordered_project_party_and_keeps_database_indices() {
        let mut source = document();
        for actor_id in 2..=4 {
            let mut actor = source.actors[0].clone();
            actor.id = actor_id;
            actor.name = format!("Hero {actor_id}");
            source.actors.push(actor);
        }
        source.source.starting_party_actor_ids = vec![4, 2, 1, 3];

        let battle = select_project_battle_data(&source, Some(2)).expect("battle data");

        assert_eq!(
            battle
                .actor_assets
                .iter()
                .map(|actor| actor.actor_id)
                .collect::<Vec<_>>(),
            vec![4, 2, 1, 3]
        );
        assert_eq!(
            battle
                .actor_assets
                .iter()
                .map(|actor| actor.actor_spec_index)
                .collect::<Vec<_>>(),
            vec![3, 1, 0, 2]
        );
        assert_eq!(battle.document.actors.len(), 4);
    }

    #[test]
    fn refuses_invalid_starting_party_members_without_placeholder_assets() {
        let mut source = document();
        source.source.starting_party_actor_ids = vec![2];
        let missing = select_project_battle_data(&source, Some(2)).expect_err("missing actor");
        assert!(missing.contains("missing actor id=2"));

        source.source.starting_party_actor_ids = vec![1, 1];
        let repeated = select_project_battle_data(&source, Some(2)).expect_err("duplicate actor");
        assert!(repeated.contains("repeats actor id=1"));

        source.source.starting_party_actor_ids.clear();
        let empty = select_project_battle_data(&source, Some(2)).expect_err("empty party");
        assert!(empty.contains("starting party is empty"));

        source.source.starting_party_actor_ids = vec![1, 2, 3, 4, 5];
        let oversized = select_project_battle_data(&source, Some(2)).expect_err("oversized party");
        assert!(oversized.contains("supports at most 4"));
    }

    #[test]
    fn selects_multiple_troops_with_distinct_enemies_into_catalog() {
        let mut source = document();
        source.enemies.push(IrEnemy {
            id: 10,
            name: "Goblin".to_owned(),
            battler_name: Some("Goblin".to_owned()),
            ..Default::default()
        });
        source.enemies.push(IrEnemy {
            id: 25,
            name: "Dragon".to_owned(),
            battler_name: Some("Dragon".to_owned()),
            ..Default::default()
        });
        source.troops.push(IrTroop {
            id: 12,
            name: "GoblinPack".to_owned(),
            member_count: 1,
            page_count: 0,
            auto_alignment: Some(false),
            terrain_set: None,
            appear_randomly: Some(false),
            members: vec![IrTroopMember {
                id: 1,
                enemy_id: 10,
                x: 80,
                y: 96,
                invisible: false,
            }],
        });
        source.troops.push(IrTroop {
            id: 25,
            name: "DragonLair".to_owned(),
            member_count: 1,
            page_count: 0,
            auto_alignment: Some(false),
            terrain_set: None,
            appear_randomly: Some(false),
            members: vec![IrTroopMember {
                id: 1,
                enemy_id: 25,
                x: 100,
                y: 100,
                invisible: false,
            }],
        });

        let battle = select_project_battle_data(&source, Some(2)).expect("multi-troop catalog");
        assert_eq!(battle.document.troops.len(), 3);
        assert_eq!(battle.document.enemies.len(), 3);
        assert_eq!(
            battle.catalog_enemy_asset_names,
            vec![
                "Dragon".to_owned(),
                "Goblin".to_owned(),
                "Mantis".to_owned()
            ]
        );
    }

    #[test]
    fn includes_valid_troops_beyond_fourth_position() {
        let mut source = document();
        for tid in [5u32, 9, 12, 18, 25] {
            source.troops.push(IrTroop {
                id: tid,
                name: format!("Troop{tid}"),
                member_count: 1,
                page_count: 0,
                auto_alignment: Some(false),
                terrain_set: None,
                appear_randomly: Some(false),
                members: vec![IrTroopMember {
                    id: 1,
                    enemy_id: 3,
                    x: 96,
                    y: 96,
                    invisible: false,
                }],
            });
        }
        let battle = select_project_battle_data(&source, Some(2)).expect("6 troops");
        assert_eq!(battle.document.troops.len(), 6);
        assert!(battle.document.troops.iter().any(|t| t.id == 25));
    }

    #[test]
    fn rejects_reachable_call_battle_troop_when_asset_budget_exceeded() {
        let mut source = document();
        let mut call_cmds = Vec::new();
        for idx in 1..=(super::MAX_CATALOG_ENEMY_ASSETS as u32 + 1) {
            let eid = 100 + idx;
            let tid = 100 + idx;
            source.enemies.push(IrEnemy {
                id: eid,
                name: format!("Monster{idx}"),
                battler_name: Some(format!("MonsterAsset{idx}")),
                battler_hue: Some(0),
                max_hp: 20,
                max_sp: 0,
                attack: 5,
                defense: 5,
                spirit: 5,
                agility: 5,
                exp: 1,
                gold: 1,
                drop_id: None,
                transparent: Some(false),
                action_count: 1,
            });
            source.troops.push(IrTroop {
                id: tid,
                name: format!("ReachableTroop{idx}"),
                member_count: 1,
                page_count: 0,
                auto_alignment: Some(false),
                terrain_set: None,
                appear_randomly: Some(false),
                members: vec![IrTroopMember {
                    id: 1,
                    enemy_id: eid,
                    x: 96,
                    y: 96,
                    invisible: false,
                }],
            });
            call_cmds.push(sgd_maker_md_ir::IrEventCommand::CallBattle { troop_id: tid });
        }
        source.maps.push(sgd_maker_md_ir::IrMap {
            id: 1,
            name: "Field".to_owned(),
            parent_id: Some(0),
            kind: sgd_maker_md_ir::IrMapKind::Map,
            chipset_id: Some(1),
            width: Some(20),
            height: Some(15),
            scroll_type: None,
            lower_layer: vec![],
            upper_layer: vec![],
            events: vec![sgd_maker_md_ir::IrMapEvent {
                id: 1,
                name: "BossTrigger".to_owned(),
                x: 1,
                y: 1,
                pages: vec![sgd_maker_md_ir::IrEventPage {
                    id: 1,
                    condition: Default::default(),
                    graphic: sgd_maker_md_ir::IrNpcGraphic {
                        character_name: String::new(),
                        character_index: 0,
                        direction: 2,
                        pattern: 1,
                        translucent: false,
                    },
                    trigger: sgd_maker_md_ir::IrEventTrigger::ActionKey,
                    layer: sgd_maker_md_ir::IrEventLayer::SameLevel,
                    overlap_forbidden: false,
                    move_route: None,
                    commands: call_cmds,
                }],
            }],
        });

        let err = select_project_battle_data(&source, Some(2))
            .expect_err("reachable CallBattle troop exceeding asset budget must fail closed");
        assert!(err.contains("exceeds MAX_CATALOG_ENEMY_ASSETS"));
    }
}
