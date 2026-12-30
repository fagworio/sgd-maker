use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::{IrAttributeKind, IrDocument, IrEnemy, IrItem, IrSkill, IrState, IrTroop};
use std::collections::BTreeMap;

pub const MAX_PARTY_MEMBERS: usize = 4;
pub const MAX_TROOP_ENEMIES: usize = 4;
pub const MAX_ACTOR_SKILLS: usize = 8;
pub const MAX_ACTOR_COMMANDS: usize = 6;
pub const ATB_MAX: u16 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnsupportedBattlePolicy {
    Reject,
    DiagnosticOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleDiagnostic {
    pub scope: String,
    pub target_id: u32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledBattlerActor {
    pub actor_id: u32,
    pub name: String,
    pub max_hp: u16,
    pub max_mp: u16,
    pub atk: u16,
    pub def: u16,
    pub spi: u16,
    pub agi: u16,
    pub hit_rate: u8,
    pub crit_rate: u8,
    pub super_guard: bool,
    pub skill_indices: Vec<u16>,
    pub cmd_ids: Vec<u16>,
    pub cmd_kinds: Vec<u8>,
    pub cmd_is_subskill: Vec<u8>,
    pub cmd_labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledSkill {
    pub skill_id: u32,
    pub name: String,
    pub command_id: u16, // 0 = Normal (Type_skill), >0 = BattleCommand.id for Type_subskill
    pub animation_id: Option<u16>,
    pub scope: u8, // 0=enemy, 1=enemies, 2=self, 3=ally, 4=party
    pub mp_cost: u16,
    pub power: i16,
    pub hit: u8,
    pub is_heal: bool,
    pub physical_rate: u8,
    pub magical_rate: u8,
    pub variance: u8,
    pub state_id: u16, // 0 = none
    pub attr_id: u16,  // 0 = none
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledState {
    pub state_id: u32,
    pub name: String,
    pub restriction: u8,
    pub hold_turn: u8,
    pub auto_release_prob: u8,
    pub affect_type: u8,
    pub affect_attack: bool,
    pub affect_defense: bool,
    pub affect_spirit: bool,
    pub affect_agility: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledEnemy {
    pub enemy_id: u32,
    pub name: String,
    pub max_hp: u16,
    pub max_mp: u16,
    pub atk: u16,
    pub def: u16,
    pub spi: u16,
    pub agi: u16,
    pub exp: u16,
    pub gold: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledTroopMember {
    pub enemy_index: u16,
    pub x: u16,
    pub y: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledTroop {
    pub troop_id: u32,
    pub name: String,
    pub auto_alignment: bool,
    pub members: Vec<CompiledTroopMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleBudgetReport {
    pub actor_count: usize,
    pub skill_count: usize,
    pub state_count: usize,
    pub enemy_count: usize,
    pub troop_count: usize,
    pub rom_battle_tables_bytes: usize,
    pub ram_combatants_bytes: usize,
    pub ram_fsm_and_rng_bytes: usize,
    pub total_ram_bytes: usize,
    pub vram_battle_sprites_bytes: usize,
    pub rom_fits: bool,
    pub ram_fits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledBattleSet {
    pub actors: Vec<CompiledBattlerActor>,
    pub skills: Vec<CompiledSkill>,
    pub states: Vec<CompiledState>,
    pub enemies: Vec<CompiledEnemy>,
    pub troops: Vec<CompiledTroop>,
    pub diagnostics: Vec<BattleDiagnostic>,
    pub budget: BattleBudgetReport,
}

fn validate_ascii_name(scope: &str, id: u32, name: &str) -> Result<String, String> {
    for (idx, ch) in name.chars().enumerate() {
        if !(0x20..=0x7E).contains(&(ch as u32)) {
            return Err(format!(
                "{scope} id={id}: character '{ch}' (U+{:04X}) at index {idx} outside ASCII charset",
                ch as u32
            ));
        }
    }
    let mut s = name.to_owned();
    s.truncate(16);
    Ok(s)
}

pub fn compile_battle_database(
    doc: &IrDocument,
    policy: UnsupportedBattlePolicy,
) -> Result<CompiledBattleSet, String> {
    let mut diagnostics = Vec::new();

    if doc.actors.is_empty() {
        return Err("battle database requires at least 1 actor".to_owned());
    }
    if doc.enemies.is_empty() {
        return Err("battle database requires at least 1 enemy".to_owned());
    }
    if doc.troops.is_empty() {
        return Err("battle database requires at least 1 troop".to_owned());
    }

    let items_by_id: BTreeMap<u32, &IrItem> = doc.items.iter().map(|i| (i.id, i)).collect();
    let classes_by_id: BTreeMap<u32, _> = doc.classes.iter().map(|c| (c.id, c)).collect();
    let battle_cmds_by_id: BTreeMap<u32, &sgd_maker_md_ir::IrBattleCommand> = doc
        .system
        .as_ref()
        .map(|s| s.battle_commands.iter().map(|c| (c.id, c)).collect())
        .unwrap_or_default();
    let subskill_cmd_ids: Vec<u32> = battle_cmds_by_id
        .values()
        .filter(|c| c.command_type == 2)
        .map(|c| c.id)
        .collect();
    let states_by_id: BTreeMap<u32, &IrState> = doc.states.iter().map(|s| (s.id, s)).collect();
    let _attrs_by_id: BTreeMap<u32, (&str, IrAttributeKind)> = doc
        .attributes
        .iter()
        .map(|a| (a.id, (a.name.as_str(), a.kind)))
        .collect();

    // Compile Skills
    let mut skill_idx_by_id = BTreeMap::new();
    let mut compiled_skills = Vec::new();
    let mut sorted_skills: Vec<&IrSkill> = doc.skills.iter().collect();
    sorted_skills.sort_by_key(|s| s.id);
    for sk in sorted_skills {
        let kind = sk.kind.unwrap_or(0);
        let command_id: u16 = if kind == 0 {
            0
        } else if kind >= 4 {
            let ordinal = (kind - 4) as usize;
            if let Some(&bc_id) = subskill_cmd_ids.get(ordinal) {
                u16::try_from(bc_id).map_err(|_| {
                    format!(
                        "skill id={} ({}) references BattleCommand id={bc_id} outside u16 range",
                        sk.id, sk.name
                    )
                })?
            } else {
                let msg = format!(
                    "skill id={} ({}) has subskill type={kind} without matching Type_subskill BattleCommand",
                    sk.id, sk.name
                );
                match policy {
                    UnsupportedBattlePolicy::Reject => return Err(msg),
                    UnsupportedBattlePolicy::DiagnosticOnly => {
                        diagnostics.push(BattleDiagnostic {
                            scope: "skill".to_owned(),
                            target_id: sk.id,
                            message: msg,
                        });
                        continue;
                    }
                }
            }
        } else {
            let msg = format!(
                "skill id={} ({}) has unsupported type={kind} in MD05 profile (only Type_normal=0 and Type_subskill>=4 supported)",
                sk.id, sk.name
            );
            match policy {
                UnsupportedBattlePolicy::Reject => return Err(msg),
                UnsupportedBattlePolicy::DiagnosticOnly => {
                    diagnostics.push(BattleDiagnostic {
                        scope: "skill".to_owned(),
                        target_id: sk.id,
                        message: msg,
                    });
                    continue;
                }
            }
        };
        let scope = sk.scope.unwrap_or(0).clamp(0, 4) as u8;
        let is_heal = matches!(scope, 2..=4);
        let name = validate_ascii_name("skill", sk.id, &sk.name)?;
        let animation_id = sk
            .animation_id
            .map(|id| {
                u16::try_from(id).map_err(|_| {
                    format!(
                        "skill id={} ({}) has invalid animation_id={id}; expected 0..={}",
                        sk.id,
                        sk.name,
                        u16::MAX
                    )
                })
            })
            .transpose()?;
        let idx = compiled_skills.len() as u16;
        skill_idx_by_id.insert(sk.id, idx);
        compiled_skills.push(CompiledSkill {
            skill_id: sk.id,
            name,
            command_id,
            animation_id,
            scope,
            mp_cost: sk.sp_cost.unwrap_or(0).clamp(0, 999) as u16,
            power: sk.power.unwrap_or(0).clamp(-9999, 9999) as i16,
            hit: sk.hit.unwrap_or(100).clamp(0, 100) as u8,
            is_heal,
            physical_rate: if is_heal { 0 } else { 3 },
            magical_rate: 4,
            variance: 2, // 10% standard RM2K3 skill variance
            state_id: if sk.name.to_ascii_lowercase().contains("poison")
                && states_by_id.contains_key(&2)
            {
                2
            } else {
                0
            },
            attr_id: 0,
        });
    }

    // Compile States
    let mut compiled_states = Vec::new();
    let mut sorted_states: Vec<&IrState> = doc.states.iter().collect();
    sorted_states.sort_by_key(|s| s.id);
    for st in sorted_states {
        let name = validate_ascii_name("state", st.id, &st.name)?;
        compiled_states.push(CompiledState {
            state_id: st.id,
            name,
            restriction: st.restriction.unwrap_or(0).clamp(0, 3) as u8,
            hold_turn: st.hold_turn.clamp(0, 255) as u8,
            auto_release_prob: st.auto_release_prob.clamp(0, 100) as u8,
            affect_type: st.affect_type.clamp(0, 2) as u8,
            affect_attack: st.affect_attack,
            affect_defense: st.affect_defense,
            affect_spirit: st.affect_spirit,
            affect_agility: st.affect_agility,
        });
    }

    // Keep the full actor database for events and battle calculations. The active
    // battle roster is selected separately from RM2K3 System.party.
    let mut sorted_actors = doc.actors.clone();
    sorted_actors.sort_by_key(|a| a.id);
    if sorted_actors.len() > u16::MAX as usize {
        return Err(format!(
            "actor database contains {} records; the MD05 actor table supports at most {}",
            sorted_actors.len(),
            u16::MAX
        ));
    }

    let mut compiled_actors = Vec::new();
    for actor in sorted_actors {
        let name = validate_ascii_name("actor", actor.id, &actor.name)?;
        let actor_class = actor
            .class_id
            .and_then(|cid| classes_by_id.get(&cid).copied());
        let super_guard = actor_class.is_some_and(|c| c.super_guard);
        let two_weapon = actor.two_weapon || actor_class.is_some_and(|c| c.two_weapon);
        let init_lv = actor.initial_level.unwrap_or(1).max(1);

        // Real RM2K3 stat curves from LDB (Actor.parameters, fallback Class.parameters).
        let base_stats = actor
            .parameters
            .as_ref()
            .and_then(|p| p.stats_at_level(init_lv))
            .or_else(|| {
                actor_class
                    .and_then(|c| c.parameters.as_ref())
                    .and_then(|p| p.stats_at_level(init_lv))
            })
            .unwrap_or([120, 30, 18, 14, 16, 22]);

        let max_hp: i32 = base_stats[0];
        let max_mp: i32 = base_stats[1];
        let mut atk: i32 = base_stats[2];
        let mut def: i32 = base_stats[3];
        let mut spi: i32 = base_stats[4];
        let mut agi: i32 = base_stats[5];
        let mut hit_rate: i32 = 90;
        let mut crit_rate: i32 = 5;

        let can_equip_initial = |item: &IrItem, slot_pos: usize| -> bool {
            let expected_kind = match slot_pos {
                0 => sgd_maker_md_ir::IrItemKind::Weapon,
                1 => {
                    if two_weapon {
                        sgd_maker_md_ir::IrItemKind::Weapon
                    } else {
                        sgd_maker_md_ir::IrItemKind::Shield
                    }
                }
                2 => sgd_maker_md_ir::IrItemKind::Armor,
                3 => sgd_maker_md_ir::IrItemKind::Helmet,
                4 => sgd_maker_md_ir::IrItemKind::Accessory,
                _ => return false,
            };
            if item.kind != expected_kind {
                return false;
            }
            let actor_idx = actor.id.saturating_sub(1) as usize;
            if !item.actor_set.is_empty()
                && !item.actor_set.get(actor_idx).copied().unwrap_or(false)
            {
                return false;
            }
            if let Some(cid) = actor.class_id
                && cid > 0
                && !item.class_set.is_empty()
                && !item
                    .class_set
                    .get(cid.saturating_sub(1) as usize)
                    .copied()
                    .unwrap_or(false)
            {
                return false;
            }
            true
        };

        if let Some(eq) = &actor.initial_equipment {
            for (slot_pos, slot_id_opt) in [
                eq.weapon_id,
                eq.shield_id,
                eq.armor_id,
                eq.helmet_id,
                eq.accessory_id,
            ]
            .into_iter()
            .enumerate()
            {
                let Some(slot_id) = slot_id_opt else {
                    continue;
                };
                if slot_id == 0 {
                    continue;
                }
                let item = items_by_id.get(&slot_id).ok_or_else(|| {
                    format!(
                        "actor id={} references missing equipment item_id={slot_id}",
                        actor.id
                    )
                })?;
                if !can_equip_initial(item, slot_pos) {
                    continue;
                }
                if let Some(stats) = &item.equipment_stats {
                    atk += stats.atk;
                    def += stats.def;
                    spi += stats.spi;
                    agi += stats.agi;
                    if slot_pos == 0 {
                        hit_rate = stats.hit;
                        crit_rate = stats.critical_hit;
                    }
                }
            }
        }

        let mut skill_indices = Vec::new();
        for ls in actor.learned_skills.iter().take(MAX_ACTOR_SKILLS) {
            let sidx = *skill_idx_by_id.get(&ls.skill_id).ok_or_else(|| {
                format!(
                    "actor id={} learned_skills references missing skill_id={}",
                    actor.id, ls.skill_id
                )
            })?;
            skill_indices.push(sidx);
        }

        let raw_cmds: &[u32] = if !actor.battle_commands.is_empty() {
            &actor.battle_commands
        } else if let Some(class_rec) = actor_class {
            &class_rec.battle_commands
        } else {
            &[]
        };
        let mut cmd_ids = Vec::new();
        let mut cmd_kinds = Vec::new();
        let mut cmd_is_subskill = Vec::new();
        let mut cmd_labels = Vec::new();
        for &cmd_id in raw_cmds {
            let resolved: Option<(u16, u8, u8, String)> = if !battle_cmds_by_id.is_empty() {
                let Some(bc) = battle_cmds_by_id.get(&cmd_id) else {
                    let msg = format!(
                        "actor id={} references missing BattleCommand id={cmd_id}",
                        actor.id
                    );
                    match policy {
                        UnsupportedBattlePolicy::Reject => return Err(msg),
                        UnsupportedBattlePolicy::DiagnosticOnly => {
                            diagnostics.push(BattleDiagnostic {
                                scope: "battle_command".to_owned(),
                                target_id: cmd_id,
                                message: msg,
                            });
                            continue;
                        }
                    }
                };
                let label = validate_ascii_name("battle_command", bc.id, &bc.name)?;
                let id_u16 = u16::try_from(bc.id).map_err(|_| {
                    format!("battle_command id={} exceeds u16 runtime range", bc.id)
                })?;
                match bc.command_type {
                    0 => Some((id_u16, 0u8, 0u8, label)), // Attack
                    1 => Some((id_u16, 1u8, 0u8, label)), // Skill (Normal)
                    2 => Some((id_u16, 1u8, 1u8, label)), // SubSkill (filtered by bc.id)
                    3 => Some((id_u16, 3u8, 0u8, label)), // Defend
                    4 => Some((id_u16, 2u8, 0u8, label)), // Item
                    5 => None,                            // Escape/Row handled at global battle menu
                    other => {
                        let msg = format!(
                            "battle_command id={} ({}) has unsupported type={other}",
                            bc.id, bc.name
                        );
                        match policy {
                            UnsupportedBattlePolicy::Reject => return Err(msg),
                            UnsupportedBattlePolicy::DiagnosticOnly => {
                                diagnostics.push(BattleDiagnostic {
                                    scope: "battle_command".to_owned(),
                                    target_id: bc.id,
                                    message: msg,
                                });
                                None
                            }
                        }
                    }
                }
            } else {
                match cmd_id {
                    1 => Some((1u16, 0u8, 0u8, "Attack".to_owned())),
                    2 => Some((2u16, 1u8, 0u8, "Skill".to_owned())),
                    3 => Some((3u16, 3u8, 0u8, "Defend".to_owned())),
                    4 => Some((4u16, 2u8, 0u8, "Item".to_owned())),
                    other => {
                        let msg = format!(
                            "actor id={} references BattleCommand id={other} without system.battle_commands catalog",
                            actor.id
                        );
                        match policy {
                            UnsupportedBattlePolicy::Reject => return Err(msg),
                            UnsupportedBattlePolicy::DiagnosticOnly => {
                                diagnostics.push(BattleDiagnostic {
                                    scope: "battle_command".to_owned(),
                                    target_id: other,
                                    message: msg,
                                });
                                None
                            }
                        }
                    }
                }
            };
            if let Some((cid, k, is_sub, lbl)) = resolved {
                if cmd_kinds.len() >= MAX_ACTOR_COMMANDS {
                    let msg = format!(
                        "actor id={} has more than {MAX_ACTOR_COMMANDS} executable battle commands (cmd_id={cmd_id})",
                        actor.id
                    );
                    match policy {
                        UnsupportedBattlePolicy::Reject => return Err(msg),
                        UnsupportedBattlePolicy::DiagnosticOnly => {
                            diagnostics.push(BattleDiagnostic {
                                scope: "battle_command".to_owned(),
                                target_id: actor.id,
                                message: msg,
                            });
                            break;
                        }
                    }
                }
                cmd_ids.push(cid);
                cmd_kinds.push(k);
                cmd_is_subskill.push(is_sub);
                cmd_labels.push(lbl);
            }
        }
        // Only synthesize the default 4-command list when neither system.battle_commands
        // nor actor/class battle_commands are configured (legacy synthetic IR fixtures).
        if cmd_kinds.is_empty() && raw_cmds.is_empty() && battle_cmds_by_id.is_empty() {
            cmd_ids = vec![1u16, 2u16, 4u16, 3u16];
            cmd_kinds = vec![0u8, 1u8, 2u8, 3u8];
            cmd_is_subskill = vec![0u8, 0u8, 0u8, 0u8];
            cmd_labels = vec![
                "Attack".to_owned(),
                "Skill".to_owned(),
                "Item".to_owned(),
                "Defend".to_owned(),
            ];
        }

        compiled_actors.push(CompiledBattlerActor {
            actor_id: actor.id,
            name,
            max_hp: max_hp.clamp(1, 9999) as u16,
            max_mp: max_mp.clamp(0, 9999) as u16,
            atk: atk.clamp(1, 999) as u16,
            def: def.clamp(1, 999) as u16,
            spi: spi.clamp(1, 999) as u16,
            agi: agi.clamp(1, 999) as u16,
            hit_rate: hit_rate.clamp(1, 100) as u8,
            crit_rate: crit_rate.clamp(0, 100) as u8,
            super_guard,
            skill_indices,
            cmd_ids,
            cmd_kinds,
            cmd_is_subskill,
            cmd_labels,
        });
    }

    // Compile Enemies
    let mut enemy_idx_by_id = BTreeMap::new();
    let mut compiled_enemies = Vec::new();
    let mut sorted_enemies: Vec<&IrEnemy> = doc.enemies.iter().collect();
    sorted_enemies.sort_by_key(|e| e.id);
    for en in sorted_enemies {
        let name = validate_ascii_name("enemy", en.id, &en.name)?;
        let idx = compiled_enemies.len() as u16;
        enemy_idx_by_id.insert(en.id, idx);
        compiled_enemies.push(CompiledEnemy {
            enemy_id: en.id,
            name,
            max_hp: en.max_hp.clamp(1, 9999) as u16,
            max_mp: en.max_sp.clamp(0, 999) as u16,
            atk: en.attack.clamp(1, 999) as u16,
            def: en.defense.clamp(1, 999) as u16,
            spi: en.spirit.clamp(1, 999) as u16,
            agi: en.agility.clamp(1, 999) as u16,
            exp: en.exp.clamp(0, 9999) as u16,
            gold: en.gold.clamp(0, 9999) as u16,
        });
    }

    // Compile Troops
    let mut compiled_troops = Vec::new();
    let mut sorted_troops: Vec<&IrTroop> = doc.troops.iter().collect();
    sorted_troops.sort_by_key(|t| t.id);
    for tr in sorted_troops {
        let name = validate_ascii_name("troop", tr.id, &tr.name)?;
        let auto_alignment = tr.auto_alignment.ok_or_else(|| {
            format!(
                "troop id={} has no valid auto_alignment flag in Project Core IR",
                tr.id
            )
        })?;
        if tr.members.len() > MAX_TROOP_ENEMIES {
            return Err(format!(
                "troop id={} has {} members (> max {MAX_TROOP_ENEMIES})",
                tr.id,
                tr.members.len()
            ));
        }
        if tr.members.len() != tr.member_count {
            return Err(format!(
                "troop id={} declares {} members but IR contains {} decoded member records",
                tr.id,
                tr.member_count,
                tr.members.len()
            ));
        }
        if tr.page_count != 0 {
            let message = format!(
                "troop id={} has {} battle event pages; this battle profile does not compile troop events",
                tr.id, tr.page_count
            );
            match policy {
                UnsupportedBattlePolicy::Reject => return Err(message),
                UnsupportedBattlePolicy::DiagnosticOnly => {
                    diagnostics.push(BattleDiagnostic {
                        scope: "troop_event_pages".to_owned(),
                        target_id: tr.id,
                        message,
                    });
                }
            }
        }
        if tr.members.iter().any(|member| member.invisible) {
            return Err(format!(
                "troop id={} contains initially invisible enemies; troop event appearance is not supported",
                tr.id
            ));
        }
        let mut members = Vec::new();
        for m in &tr.members {
            let eidx = *enemy_idx_by_id.get(&m.enemy_id).ok_or_else(|| {
                format!(
                    "troop id={} member id={} references missing enemy_id={}",
                    tr.id, m.id, m.enemy_id
                )
            })?;
            members.push(CompiledTroopMember {
                enemy_index: eidx,
                x: m.x.clamp(0, 320) as u16,
                y: m.y.clamp(0, 224) as u16,
            });
        }
        compiled_troops.push(CompiledTroop {
            troop_id: tr.id,
            name,
            auto_alignment,
            members,
        });
    }

    let rom_battle_tables_bytes = compiled_actors.len() * 40
        + compiled_skills.len() * 36
        + compiled_states.len() * 28
        + compiled_enemies.len() * 36
        + compiled_troops.len() * 36;
    let ram_combatants_bytes = (MAX_PARTY_MEMBERS + MAX_TROOP_ENEMIES) * 32;
    let ram_fsm_and_rng_bytes = 128;
    let total_ram_bytes = ram_combatants_bytes + ram_fsm_and_rng_bytes;
    // Battle sprites: up to 4 enemy 32x32 sprites (16 tiles * 32B = 512B each -> 2048B)
    let vram_battle_sprites_bytes = MAX_TROOP_ENEMIES * 16 * 32;

    let budget = BattleBudgetReport {
        actor_count: compiled_actors.len(),
        skill_count: compiled_skills.len(),
        state_count: compiled_states.len(),
        enemy_count: compiled_enemies.len(),
        troop_count: compiled_troops.len(),
        rom_battle_tables_bytes,
        ram_combatants_bytes,
        ram_fsm_and_rng_bytes,
        total_ram_bytes,
        vram_battle_sprites_bytes,
        rom_fits: rom_battle_tables_bytes <= 131_072,
        ram_fits: total_ram_bytes <= 4_096,
    };

    Ok(CompiledBattleSet {
        actors: compiled_actors,
        skills: compiled_skills,
        states: compiled_states,
        enemies: compiled_enemies,
        troops: compiled_troops,
        diagnostics,
        budget,
    })
}
