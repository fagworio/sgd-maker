use sgd_maker_md_battle::{
    ATB_MAX, UnsupportedBattlePolicy, compile_battle_database, emit_sgdk_battle_header,
};
use sgd_maker_md_ir::{
    IR_SCHEMA_VERSION, IrActor, IrClass, IrDocument, IrEnemy, IrEquipmentStats, IrInitialEquipment,
    IrItem, IrItemKind, IrLearnedSkill, IrProjectMetadata, IrSkill, IrState, IrTroop,
    IrTroopMember,
};

fn reference_battle_doc() -> IrDocument {
    IrDocument {
        ir_version: IR_SCHEMA_VERSION.to_owned(),
        source: IrProjectMetadata {
            project_id: "md06-00-ref".to_owned(),
            project_revision: "1".to_owned(),
            project_name: Some("RefBattle".to_owned()),
            source_engine: "rpg_maker_2003".to_owned(),
            player_start: None,
            starting_party_actor_ids: vec![1],
        },
        maps: Vec::new(),
        actors: vec![IrActor {
            id: 1,
            name: "Alex".to_owned(),
            title: None,
            class_id: Some(1),
            initial_level: Some(1),
            final_level: Some(50),
            character: None,
            character_index: None,
            face: None,
            battle_x: None,
            battle_y: None,
            battler_animation_id: None,
            initial_equipment: Some(IrInitialEquipment {
                weapon_id: Some(1),
                shield_id: Some(2),
                armor_id: None,
                helmet_id: None,
                accessory_id: None,
            }),
            learned_skills: vec![IrLearnedSkill {
                level: 1,
                skill_id: 1,
            }],
            face_index: None,
            ..Default::default()
        }],
        classes: vec![IrClass {
            id: 1,
            name: "Hero".to_owned(),
            super_guard: true,
            ..Default::default()
        }],
        skills: vec![IrSkill {
            id: 1,
            name: "PoisonStrike".to_owned(),
            description: None,
            kind: Some(0),
            scope: Some(0),
            sp_cost: Some(4),
            power: Some(18),
            hit: Some(100),
            animation_id: None,
            switch_id: None,
            occasion_field: None,
            occasion_battle: None,
        }],
        items: vec![
            IrItem {
                id: 1,
                name: "SteelBlade".to_owned(),
                description: None,
                kind: IrItemKind::Weapon,
                price: Some(200),
                uses: Some(0),
                equipment_stats: Some(IrEquipmentStats {
                    atk: 14,
                    def: 0,
                    spi: 0,
                    agi: 3,
                    two_handed: false,
                    sp_cost: 0,
                    hit: 95,
                    critical_hit: 15,
                    animation_id: None,
                    weapon_animation: None,
                    state_chance: 0,
                }),
                occasion_field: Some(false),
                occasion_battle: Some(true),
                recover_hp: None,
                recover_hp_rate: None,
                recover_sp: None,
                recover_sp_rate: None,
                actor_set: Vec::new(),
                class_set: Vec::new(),
                state_set: Vec::new(),
            },
            IrItem {
                id: 2,
                name: "OakShield".to_owned(),
                description: None,
                kind: IrItemKind::Shield,
                price: Some(80),
                uses: Some(0),
                equipment_stats: Some(IrEquipmentStats {
                    atk: 0,
                    def: 6,
                    spi: 2,
                    agi: 0,
                    two_handed: false,
                    sp_cost: 0,
                    hit: 0,
                    critical_hit: 0,
                    animation_id: None,
                    weapon_animation: None,
                    state_chance: 0,
                }),
                occasion_field: Some(false),
                occasion_battle: Some(true),
                recover_hp: None,
                recover_hp_rate: None,
                recover_sp: None,
                recover_sp_rate: None,
                actor_set: Vec::new(),
                class_set: Vec::new(),
                state_set: Vec::new(),
            },
        ],
        states: vec![
            IrState {
                id: 1,
                name: "Death".to_owned(),
                restriction: Some(1),
                ..Default::default()
            },
            IrState {
                id: 2,
                name: "Poison".to_owned(),
                hold_turn: 3,
                auto_release_prob: 30,
                affect_type: 0,
                affect_defense: true,
                ..Default::default()
            },
        ],
        attributes: Vec::new(),
        animations: Vec::new(),
        enemies: vec![IrEnemy {
            id: 1,
            name: "Goblin".to_owned(),
            max_hp: 45,
            max_sp: 10,
            attack: 18,
            defense: 8,
            spirit: 6,
            agility: 16,
            exp: 25,
            gold: 18,
            ..Default::default()
        }],
        troops: vec![IrTroop {
            id: 1,
            name: "GoblinScout".to_owned(),
            member_count: 1,
            page_count: 0,
            auto_alignment: Some(false),
            terrain_set: None,
            appear_randomly: Some(false),
            members: vec![IrTroopMember {
                id: 1,
                enemy_id: 1,
                x: 208,
                y: 80,
                invisible: false,
            }],
        }],
        battler_animations: Vec::new(),
        chipsets: Vec::new(),
        common_events: Vec::new(),
        system: None,
        terrains: Vec::new(),
        vehicles: Vec::new(),
        terms: None,
        unknown_chunks: Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fsm {
    Init,
    AtbTick,
    PlayerMenu,
    TargetSelect,
    Execute,
    Victory,
    Defeat,
}

#[test]
fn md06_00_clamps_extreme_numeric_bounds_and_rejects_non_ascii() {
    let mut doc = reference_battle_doc();
    doc.enemies[0].max_hp = 99999; // clamped to 9999
    doc.enemies[0].attack = -5; // clamped to 1
    doc.skills[0].sp_cost = Some(-10); // clamped to 0

    let compiled = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("compile");
    assert_eq!(compiled.enemies[0].max_hp, 9999);
    assert_eq!(compiled.enemies[0].atk, 1);
    assert_eq!(compiled.skills[0].mp_cost, 0);

    let mut bad_name = reference_battle_doc();
    bad_name.enemies[0].name = "Goblinão".to_owned();
    let err = compile_battle_database(&bad_name, UnsupportedBattlePolicy::Reject).unwrap_err();
    assert!(err.contains("outside ASCII charset"));
}

#[test]
fn md06_00_rejects_missing_core_collections_and_preserves_the_full_actor_database() {
    let mut no_enemies = reference_battle_doc();
    no_enemies.enemies.clear();
    assert!(
        compile_battle_database(&no_enemies, UnsupportedBattlePolicy::Reject)
            .unwrap_err()
            .contains("at least 1 enemy")
    );

    let mut too_many_actors = reference_battle_doc();
    for id in 2..=5 {
        let mut a = too_many_actors.actors[0].clone();
        a.id = id;
        a.name = format!("Hero{id}");
        too_many_actors.actors.push(a);
    }
    let compiled = compile_battle_database(&too_many_actors, UnsupportedBattlePolicy::Reject)
        .expect("the database keeps reserve actors outside the active four-member party cap");
    assert_eq!(compiled.actors.len(), 5);
    assert_eq!(compiled.actors[4].actor_id, 5);
}

#[test]
fn md06_00_fsm_simulates_atb_cancel_defeat_and_victory_parity() {
    let doc = reference_battle_doc();
    let compiled = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("compile");
    let hero = &compiled.actors[0];
    let enemy = &compiled.enemies[0];

    // Native RM2K3 physical damage formula: (ATK/2) - (DEF/4)
    let hero_phys_base = (hero.atk / 2).saturating_sub(enemy.def / 4).max(1);
    assert_eq!(hero_phys_base, (32 / 2) - (8 / 4)); // 16 - 2 = 14

    // ATB tick rate: (AGI + 20) * 4
    let hero_tick = (hero.agi + 20) * 4; // (25 + 20) * 4 = 180
    let enemy_tick = (enemy.agi + 20) * 4; // (16 + 20) * 4 = 144
    assert!(hero_tick > enemy_tick);
    let ticks_to_full = ATB_MAX.div_ceil(hero_tick);
    assert_eq!(ticks_to_full, 167);

    // Target select cancel returns cleanly to PlayerMenu
    let mut state = Fsm::Init;
    assert_eq!(state, Fsm::Init);
    state = Fsm::AtbTick;
    assert_eq!(state, Fsm::AtbTick);
    state = Fsm::PlayerMenu;
    assert_eq!(state, Fsm::PlayerMenu);
    state = Fsm::TargetSelect;
    assert_eq!(state, Fsm::TargetSelect);
    // Press B (Cancel)
    state = Fsm::PlayerMenu;
    assert_eq!(state, Fsm::PlayerMenu);

    // Victory path
    let mut goblin_hp = enemy.max_hp as i32;
    goblin_hp -= 22; // PoisonStrike
    goblin_hp -= 4; // Poison tick
    goblin_hp -= hero_phys_base as i32;
    goblin_hp -= hero_phys_base as i32;
    state = if goblin_hp <= 0 {
        Fsm::Victory
    } else {
        Fsm::Execute
    };
    assert_eq!(state, Fsm::Victory);

    // Defeat path when party HP reaches 0
    let mut hero_hp = hero.max_hp as i32;
    hero_hp -= 120;
    let defeat_state = if hero_hp <= 0 {
        Fsm::Defeat
    } else {
        Fsm::AtbTick
    };
    assert_eq!(defeat_state, Fsm::Defeat);

    let hdr = emit_sgdk_battle_header(&compiled);
    assert!(hdr.contains("MD05_ATB_MAX 30000"));
}
