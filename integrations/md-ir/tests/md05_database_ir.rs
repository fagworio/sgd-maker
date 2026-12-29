use sgd_maker_md_ir::{
    IR_SCHEMA_VERSION, IrActor, IrAttribute, IrAttributeKind, IrClass, IrDocument, IrEnemy,
    IrEquipmentStats, IrInitialEquipment, IrItem, IrItemKind, IrLearnedSkill, IrProjectMetadata,
    IrSkill, IrState, IrTroop, IrTroopMember, evaluate_compatibility, load_ir_from_project,
};
use std::path::PathBuf;

#[test]
fn md05_02_database_ir_deterministic_and_hardware_agnostic() {
    let doc1 = IrDocument {
        ir_version: IR_SCHEMA_VERSION.to_owned(),
        source: IrProjectMetadata {
            project_id: "db-test".to_owned(),
            project_revision: "1".to_owned(),
            project_name: Some("BattleIR".to_owned()),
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
            battle_x: Some(264),
            battle_y: Some(96),
            battler_animation_id: Some(2),
            initial_equipment: Some(IrInitialEquipment {
                weapon_id: Some(1),
                shield_id: None,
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
            name: "Knight".to_owned(),
            two_weapon: true,
            ..Default::default()
        }],
        skills: vec![IrSkill {
            id: 1,
            name: "Flame".to_owned(),
            description: None,
            kind: Some(0),
            scope: Some(0),
            sp_cost: Some(4),
            power: Some(25),
            hit: Some(100),
            animation_id: None,
            switch_id: None,
            occasion_field: None,
            occasion_battle: None,
        }],
        items: vec![IrItem {
            id: 1,
            name: "IronSword".to_owned(),
            description: None,
            kind: IrItemKind::Weapon,
            price: Some(100),
            uses: Some(0),
            equipment_stats: Some(IrEquipmentStats {
                atk: 12,
                def: 0,
                spi: 0,
                agi: 2,
                two_handed: false,
                sp_cost: 0,
                hit: 95,
                critical_hit: 10,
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
        }],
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
                auto_release_prob: 50,
                ..Default::default()
            },
        ],
        attributes: vec![IrAttribute {
            id: 1,
            name: "Fire".to_owned(),
            kind: IrAttributeKind::Magical,
            a_rate: 300,
            b_rate: 200,
            c_rate: 100,
            d_rate: 50,
            e_rate: 0,
        }],
        animations: Vec::new(),
        enemies: vec![IrEnemy {
            id: 1,
            name: "Slime".to_owned(),
            max_hp: 45,
            attack: 14,
            defense: 6,
            spirit: 5,
            agility: 12,
            exp: 20,
            gold: 15,
            ..Default::default()
        }],
        troops: vec![IrTroop {
            id: 1,
            name: "SlimePack".to_owned(),
            member_count: 5,
            page_count: 0,
            auto_alignment: Some(false),
            terrain_set: None,
            appear_randomly: Some(false),
            members: vec![IrTroopMember {
                id: 1,
                enemy_id: 1,
                x: 160,
                y: 120,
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
    };

    let json = doc1.to_deterministic_json().expect("json");
    let lower = json.to_ascii_lowercase();
    for forbidden in [
        "vram", "vdp", "bg_a", "bg_b", "m68k", "z80", "sgdk", "cram", "dma",
    ] {
        assert!(!lower.contains(forbidden), "forbidden term {forbidden}");
    }

    let diags = evaluate_compatibility(&doc1);
    assert!(
        diags
            .iter()
            .any(|d| d.code == "compat_class_two_weapon_unsupported")
    );
    assert!(diags.iter().any(|d| d.code == "compat_troop_size_limit"));
}

#[test]
fn md05_02_loads_minimal_lcf_database_collections_readonly() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ci/minimal-lcf")
        .canonicalize()
        .expect("minimal-lcf");
    let bundle = load_ir_from_project(&fixture).expect("load_ir_from_project");
    assert!(!bundle.document.actors.is_empty());
}
