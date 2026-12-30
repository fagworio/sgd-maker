use sgd_maker_md_battle::{
    UnsupportedBattlePolicy, compile_battle_database, emit_sgdk_battle_header,
};
use sgd_maker_md_ir::{
    IR_SCHEMA_VERSION, IrActor, IrClass, IrDocument, IrEnemy, IrEquipmentStats, IrInitialEquipment,
    IrItem, IrItemKind, IrLearnedSkill, IrProjectMetadata, IrSkill, IrState, IrTroop,
    IrTroopMember,
};

fn sample_battle_doc() -> IrDocument {
    IrDocument {
        ir_version: IR_SCHEMA_VERSION.to_owned(),
        source: IrProjectMetadata {
            project_id: "battle".to_owned(),
            project_revision: "1".to_owned(),
            project_name: Some("BattleDemo".to_owned()),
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
            learned_skills: vec![
                IrLearnedSkill {
                    level: 1,
                    skill_id: 1,
                },
                IrLearnedSkill {
                    level: 1,
                    skill_id: 2,
                },
            ],
            face_index: None,
            ..Default::default()
        }],
        classes: vec![IrClass {
            id: 1,
            name: "Hero".to_owned(),
            super_guard: true,
            ..Default::default()
        }],
        skills: vec![
            IrSkill {
                id: 1,
                name: "PoisonStrike".to_owned(),
                description: None,
                kind: Some(0),
                scope: Some(0),
                sp_cost: Some(4),
                power: Some(18),
                hit: Some(100),
                animation_id: Some(4),
                switch_id: None,
                occasion_field: None,
                occasion_battle: None,
            },
            IrSkill {
                id: 2,
                name: "Heal".to_owned(),
                description: None,
                kind: Some(0),
                scope: Some(3),
                sp_cost: Some(5),
                power: Some(30),
                hit: Some(100),
                animation_id: None,
                switch_id: None,
                occasion_field: None,
                occasion_battle: None,
            },
        ],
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
                auto_release_prob: 40,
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
            max_hp: 55,
            max_sp: 10,
            attack: 22,
            defense: 10,
            spirit: 8,
            agility: 18,
            exp: 25,
            gold: 18,
            ..Default::default()
        }],
        troops: vec![IrTroop {
            id: 1,
            name: "GoblinDuo".to_owned(),
            member_count: 2,
            page_count: 0,
            auto_alignment: Some(false),
            terrain_set: None,
            appear_randomly: Some(false),
            members: vec![
                IrTroopMember {
                    id: 1,
                    enemy_id: 1,
                    x: 200,
                    y: 90,
                    invisible: false,
                },
                IrTroopMember {
                    id: 2,
                    enemy_id: 1,
                    x: 250,
                    y: 120,
                    invisible: false,
                },
            ],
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

#[test]
fn md05_03_compiles_deterministic_battle_tables_and_equipment_stats() {
    let doc = sample_battle_doc();
    let b1 = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("compile 1");
    let b2 = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("compile 2");
    assert_eq!(b1, b2);
    assert_eq!(b1.actors[0].atk, 18 + 14);
    assert_eq!(b1.actors[0].def, 14 + 6);
    assert_eq!(b1.actors[0].agi, 22 + 3);
    assert!(b1.actors[0].super_guard);
    assert_eq!(b1.skills[0].state_id, 2);
    assert_eq!(b1.skills[0].animation_id, Some(4));
    assert_eq!(b1.skills[1].animation_id, None);
    assert!(b1.budget.rom_fits);
    assert!(b1.budget.ram_fits);

    let hdr = emit_sgdk_battle_header(&b1);
    assert!(hdr.contains("MD05_BATTLE_ASSETS_H"));
    assert!(hdr.contains("SteelBlade") || hdr.contains("Alex"));
    assert!(hdr.contains("PoisonStrike"));
    assert!(hdr.contains("u16 animation_id;"));
    assert!(hdr.contains("u8 has_animation_id;"));
    assert!(hdr.contains("{ \"PoisonStrike\", 0, 0, 4, 18, 100, 0, 3, 4, 2, 2, 4, 1 },"));
    assert!(hdr.contains("Goblin"));
    assert!(hdr.contains("u8 auto_alignment;"));
    assert!(hdr.contains("{ 1, \"GoblinDuo\", 0, 2,"));
    assert!(hdr.contains("u8 cmd_count;"));
    assert!(hdr.contains("u8 cmd_kinds[MD05_MAX_ACTOR_COMMANDS];"));
}

#[test]
fn compiles_class_battle_commands_into_actor_spec() {
    let mut doc = sample_battle_doc();
    doc.classes[0].battle_commands = vec![1, 3, 4]; // Attack, Defend, Item
    let compiled = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("compile");
    assert_eq!(compiled.actors[0].cmd_kinds, vec![0, 3, 2]);
    assert_eq!(
        compiled.actors[0].cmd_labels,
        vec!["Attack", "Defend", "Item"]
    );
    let hdr = emit_sgdk_battle_header(&compiled);
    assert!(hdr.contains(
        ", 3, { 1, 3, 4, 0, 0, 0 }, { 0, 3, 2, 0, 0, 0 }, { 0, 0, 0, 0, 0, 0 }, { \"Attack\", \"Defend\", \"Item\", \"\", \"\", \"\" } },"
    ));
}

#[test]
fn compiles_real_ldb_battle_commands_labels_types_and_rejects_overflow_or_missing() {
    let mut doc = sample_battle_doc();
    doc.system = Some(sgd_maker_md_ir::IrSystemConfig {
        battle_commands: vec![
            sgd_maker_md_ir::IrBattleCommand {
                id: 10,
                name: "Slash".to_owned(),
                command_type: 0, // Attack
            },
            sgd_maker_md_ir::IrBattleCommand {
                id: 20,
                name: "WhiteMag".to_owned(),
                command_type: 2, // SubSkill
            },
            sgd_maker_md_ir::IrBattleCommand {
                id: 25,
                name: "BlackMag".to_owned(),
                command_type: 2, // SubSkill
            },
            sgd_maker_md_ir::IrBattleCommand {
                id: 30,
                name: "Guard".to_owned(),
                command_type: 3, // Defend
            },
            sgd_maker_md_ir::IrBattleCommand {
                id: 40,
                name: "Bag".to_owned(),
                command_type: 4, // Item
            },
        ],
        ..Default::default()
    });
    doc.skills[0].kind = Some(4); // First Type_subskill -> WhiteMag (id=20)
    doc.skills[1].kind = Some(5); // Second Type_subskill -> BlackMag (id=25)
    doc.classes[0].battle_commands = vec![10, 20, 25, 30, 40];
    let compiled = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("compile");
    assert_eq!(compiled.actors[0].cmd_ids, vec![10, 20, 25, 30, 40]);
    assert_eq!(compiled.actors[0].cmd_kinds, vec![0, 1, 1, 3, 2]);
    assert_eq!(compiled.actors[0].cmd_is_subskill, vec![0, 1, 1, 0, 0]);
    assert_eq!(
        compiled.actors[0].cmd_labels,
        vec!["Slash", "WhiteMag", "BlackMag", "Guard", "Bag"]
    );
    assert_eq!(compiled.skills[0].command_id, 20);
    assert_eq!(compiled.skills[1].command_id, 25);

    // Explicit empty command list when system.battle_commands exists must stay empty (not synthesize defaults)
    doc.classes[0].battle_commands = vec![];
    doc.actors[0].battle_commands = vec![];
    let compiled_empty =
        compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("explicit empty");
    assert!(compiled_empty.actors[0].cmd_kinds.is_empty());

    // Actor-level battle_commands take precedence over class_id
    doc.classes[0].battle_commands = vec![10, 20, 25, 30, 40];
    doc.actors[0].battle_commands = vec![10, 40];
    let compiled_actor =
        compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).expect("actor override");
    assert_eq!(compiled_actor.actors[0].cmd_ids, vec![10, 40]);
    assert_eq!(compiled_actor.actors[0].cmd_kinds, vec![0, 2]);
    assert_eq!(compiled_actor.actors[0].cmd_labels, vec!["Slash", "Bag"]);

    // Missing BattleCommand ID fails closed
    doc.actors[0].battle_commands = vec![999];
    let missing = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject)
        .expect_err("missing cmd id must fail closed");
    assert!(missing.contains("missing BattleCommand id=999"));

    // Exceeding MAX_ACTOR_COMMANDS (6) fails closed instead of silently truncating
    doc.actors[0].battle_commands = vec![10, 20, 25, 30, 40, 10, 20];
    let overflow = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject)
        .expect_err("overflow must fail closed");
    assert!(overflow.contains("more than 6 executable battle commands"));
}

#[test]
fn rejects_skill_animation_ids_outside_runtime_range() {
    let mut negative = sample_battle_doc();
    negative.skills[0].animation_id = Some(-1);
    let error = compile_battle_database(&negative, UnsupportedBattlePolicy::Reject)
        .expect_err("negative animation IDs must fail closed");
    assert!(error.contains("invalid animation_id=-1"));

    let mut too_large = sample_battle_doc();
    too_large.skills[0].animation_id = Some(i32::from(u16::MAX) + 1);
    let error = compile_battle_database(&too_large, UnsupportedBattlePolicy::Reject)
        .expect_err("animation IDs wider than the C runtime field must fail closed");
    assert!(error.contains("expected 0..=65535"));
}

#[test]
fn preserves_troop_auto_alignment_in_compiled_runtime_spec() {
    let mut doc = sample_battle_doc();
    doc.troops[0].auto_alignment = Some(true);

    let compiled = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject)
        .expect("valid troop auto-alignment must compile");
    assert!(compiled.troops[0].auto_alignment);

    let header = emit_sgdk_battle_header(&compiled);
    assert!(header.contains("{ 1, \"GoblinDuo\", 1, 2,"));
}

#[test]
fn rejects_troop_when_auto_alignment_is_missing() {
    let mut doc = sample_battle_doc();
    doc.troops[0].auto_alignment = None;

    let error = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject)
        .expect_err("missing formation semantics must fail closed");
    assert!(error.contains("no valid auto_alignment flag"));
}

#[test]
fn rejects_troop_when_member_records_are_not_decoded() {
    let mut doc = sample_battle_doc();
    doc.troops[0].members.clear();

    let error = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject)
        .expect_err("missing troop members must not compile as an empty formation");

    assert!(error.contains("troop id=1 declares 2 members"));
    assert!(error.contains("IR contains 0 decoded member records"));
}

#[test]
fn rejects_unmodeled_troop_visibility_and_event_pages() {
    let mut invisible = sample_battle_doc();
    invisible.troops[0].members[0].invisible = true;
    let invisible_error = compile_battle_database(&invisible, UnsupportedBattlePolicy::Reject)
        .expect_err("initially invisible enemies require troop event support");
    assert!(invisible_error.contains("initially invisible enemies"));

    let mut event_pages = sample_battle_doc();
    event_pages.troops[0].page_count = 1;
    let page_error = compile_battle_database(&event_pages, UnsupportedBattlePolicy::Reject)
        .expect_err("unmodeled troop pages must not be silently dropped");
    assert!(page_error.contains("does not compile troop events"));

    let compiled = compile_battle_database(&event_pages, UnsupportedBattlePolicy::DiagnosticOnly)
        .expect("diagnostic-only policy must retain the troop while reporting event pages");
    assert_eq!(compiled.diagnostics[0].scope, "troop_event_pages");
    assert_eq!(compiled.diagnostics[0].target_id, 1);
}

#[test]
fn md05_03_rejects_orphan_references_and_profile_limits() {
    let mut bad_eq = sample_battle_doc();
    bad_eq.actors[0]
        .initial_equipment
        .as_mut()
        .unwrap()
        .weapon_id = Some(999);
    let err = compile_battle_database(&bad_eq, UnsupportedBattlePolicy::Reject).unwrap_err();
    assert!(err.contains("missing equipment item_id=999"));

    let mut bad_skill = sample_battle_doc();
    bad_skill.actors[0].learned_skills[0].skill_id = 888;
    let err2 = compile_battle_database(&bad_skill, UnsupportedBattlePolicy::Reject).unwrap_err();
    assert!(err2.contains("missing skill_id=888"));

    let mut bad_troop = sample_battle_doc();
    bad_troop.troops[0].members[0].enemy_id = 777;
    let err3 = compile_battle_database(&bad_troop, UnsupportedBattlePolicy::Reject).unwrap_err();
    assert!(err3.contains("missing enemy_id=777"));

    let mut big_troop = sample_battle_doc();
    for i in 3..=7 {
        big_troop.troops[0].members.push(IrTroopMember {
            id: i,
            enemy_id: 1,
            x: 200,
            y: 100,
            invisible: false,
        });
    }
    let err4 = compile_battle_database(&big_troop, UnsupportedBattlePolicy::Reject).unwrap_err();
    assert!(err4.contains("> max 4"));
}

#[test]
fn md05_03_rejects_unsupported_skill_type_or_emits_diagnostic() {
    let mut doc = sample_battle_doc();
    doc.skills.push(IrSkill {
        id: 3,
        name: "Teleport".to_owned(),
        description: None,
        kind: Some(1), // Type_teleport unsupported
        scope: Some(0),
        sp_cost: Some(2),
        power: Some(0),
        hit: Some(100),
        animation_id: None,
        switch_id: None,
        occasion_field: None,
        occasion_battle: None,
    });
    let err = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject).unwrap_err();
    assert!(err.contains("unsupported type=1"));

    let diag =
        compile_battle_database(&doc, UnsupportedBattlePolicy::DiagnosticOnly).expect("diag");
    assert_eq!(diag.diagnostics.len(), 1);
    assert_eq!(diag.diagnostics[0].target_id, 3);
}
