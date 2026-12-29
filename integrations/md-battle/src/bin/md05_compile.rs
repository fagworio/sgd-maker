use serde::Serialize;
use sgd_maker_md_battle::{
    BattleBudgetReport, UnsupportedBattlePolicy, compile_battle_database, emit_sgdk_battle_header,
};
use sgd_maker_md_gfx::{MdPalette, rgb_to_md_bgr9, slice_16x16_to_8x8};
use sgd_maker_md_ir::{
    IR_SCHEMA_VERSION, IrActor, IrClass, IrDocument, IrEnemy, IrEquipmentStats, IrInitialEquipment,
    IrItem, IrItemKind, IrLearnedSkill, IrProjectMetadata, IrSkill, IrState, IrTroop,
    IrTroopMember,
};
use sgd_maker_md_map::{
    ChipsetSpec, LOWER_PASSABILITY_COUNT, MapBudgetReport, MapSource, TilesetInput,
    UPPER_PASSABILITY_COUNT, compile_maps, emit_sgdk_maps_header, evaluate_map_budget,
    validate_portals,
};
use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

#[derive(Serialize)]
struct VdpWindowFontBudget {
    window_nametable_vram_bytes: usize,
    sgdk_font_vram_bytes: usize,
    sat_table_vram_bytes: usize,
    hscroll_table_vram_bytes: usize,
    total_vram_bytes: usize,
}

#[derive(Serialize)]
struct Md05CombinedBudgetReport {
    map_budget: MapBudgetReport,
    battle_budget: BattleBudgetReport,
    vdp_full_vram: VdpWindowFontBudget,
}

fn synthetic_battle_doc() -> IrDocument {
    IrDocument {
        ir_version: IR_SCHEMA_VERSION.to_owned(),
        source: IrProjectMetadata {
            project_id: "md05-synth".to_owned(),
            project_revision: "1".to_owned(),
            project_name: Some("MD05Battle".to_owned()),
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
                animation_id: None,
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

fn build_hero_tiles() -> [[u8; 32]; 4] {
    let mut px = vec![0u8; 16 * 16];
    for y in 1..15 {
        for x in 3..13 {
            let border = y == 1 || y == 14 || x == 3 || x == 12;
            px[y * 16 + x] = if border {
                1
            } else if y < 4 {
                3
            } else if y < 8 {
                if y == 5 && (x == 5 || x == 10) { 1 } else { 2 }
            } else if y < 12 {
                4
            } else {
                5
            };
        }
    }
    let tiles = slice_16x16_to_8x8(16, 16, &px).expect("hero slice");
    [
        tiles[0].bytes,
        tiles[2].bytes,
        tiles[1].bytes,
        tiles[3].bytes,
    ]
}

fn build_goblin_32x32_tiles() -> [[u8; 32]; 16] {
    let mut px = vec![0u8; 32 * 32];
    for y in 4..28 {
        for x in 6..26 {
            let ear = y < 10 && !(9..=22).contains(&x);
            let body = y >= 8 && (8..24).contains(&x);
            if ear || body {
                let border = y == 4 || y == 27 || x == 6 || x == 25 || x == 8 || x == 23;
                px[y * 32 + x] = if border {
                    1
                } else if y == 11 && (x == 12 || x == 19) {
                    4 // red eyes
                } else if y < 16 {
                    6 // green goblin skin
                } else {
                    7 // armor/leather
                };
            }
        }
    }
    // Direct 8x8 slicing in SGDK 4x4 column-major order (col 0..3, row 0..3)
    let mut out = [[0u8; 32]; 16];
    let mut idx = 0usize;
    for col in 0..4 {
        for row in 0..4 {
            let mut tile = [0u8; 32];
            for py in 0..8 {
                for px4 in 0..4 {
                    let sx = col * 8 + px4 * 2;
                    let sy = row * 8 + py;
                    let left = px[sy * 32 + sx] & 0x0F;
                    let right = px[sy * 32 + sx + 1] & 0x0F;
                    tile[py * 4 + px4] = (left << 4) | right;
                }
            }
            out[idx] = tile;
            idx += 1;
        }
    }
    out
}

fn append_enemy_sprites(header: &mut String, enemy_tiles: &[[u8; 32]; 16]) {
    let mut block = String::from("\nstatic const u32 md05_enemy_sprite_tiles[16 * 8] = {\n");
    for (idx, bytes) in enemy_tiles.iter().enumerate() {
        block.push_str("    ");
        for row in 0..8 {
            let word = u32::from_be_bytes([
                bytes[row * 4],
                bytes[row * 4 + 1],
                bytes[row * 4 + 2],
                bytes[row * 4 + 3],
            ]);
            let _ = write!(block, "0x{word:08X}");
            if idx + 1 < 16 || row + 1 < 8 {
                block.push_str(", ");
            }
        }
        block.push('\n');
    }
    block.push_str("};\n\n#endif\n");
    if let Some(pos) = header.rfind("#endif") {
        header.replace_range(pos.., &block);
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let maps_h = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("build/md05_maps_assets.h");
    let battle_h = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("build/md05_battle_assets.h");
    let report_json = args
        .get(3)
        .map(String::as_str)
        .unwrap_or("build/md05_battle_report.json");

    let mut lower_masks = vec![0x0f; LOWER_PASSABILITY_COUNT];
    lower_masks[18 + 1] = 0x00;
    let upper_masks = vec![0x1f; UPPER_PASSABILITY_COUNT];
    let mut chipsets = BTreeMap::new();
    chipsets.insert(
        1,
        ChipsetSpec {
            id: 1,
            name: "Field".to_owned(),
            chipset_name: "field".to_owned(),
            lower_masks,
            upper_masks,
        },
    );

    let mut lower_sheet = vec![1u8; 64 * 16];
    for (i, px) in lower_sheet.iter_mut().enumerate() {
        *px = if i % 7 == 0 { 2 } else { 1 };
    }
    let upper_sheet = vec![0u8; 64 * 16];
    let autotiles = BTreeMap::new();
    let map = MapSource {
        id: 1,
        name: "Field".to_owned(),
        width: 20,
        height: 15,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000; 20 * 15],
        upper_layer: vec![10000; 20 * 15],
    };
    let compiled_maps = compile_maps(
        &[&map],
        &chipsets,
        &TilesetInput {
            lower_sheet_width: 64,
            lower_sheet_height: 16,
            lower_sheet_indices: &lower_sheet,
            upper_sheet_width: 64,
            upper_sheet_height: 16,
            upper_sheet_indices: &upper_sheet,
            autotile_blocks: &autotiles,
            water_sheet_indices: &[],
            palette_id: 0,
            palette_ids_by_tile: None,
        },
    )?;
    validate_portals(&compiled_maps, &[])?;

    let doc = synthetic_battle_doc();
    let compiled_battle = compile_battle_database(&doc, UnsupportedBattlePolicy::Reject)?;

    let map_pal = MdPalette {
        colors: [
            rgb_to_md_bgr9(0, 0, 0),
            rgb_to_md_bgr9(36, 144, 36),
            rgb_to_md_bgr9(72, 180, 72),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            rgb_to_md_bgr9(16, 24, 72),
            rgb_to_md_bgr9(252, 252, 252),
        ],
        used_colors: 5,
    };
    let spr_pal = MdPalette {
        colors: [
            rgb_to_md_bgr9(0, 0, 0),
            rgb_to_md_bgr9(36, 36, 72),
            rgb_to_md_bgr9(252, 216, 180),
            rgb_to_md_bgr9(252, 216, 72),
            rgb_to_md_bgr9(216, 36, 36),
            rgb_to_md_bgr9(36, 72, 216),
            rgb_to_md_bgr9(72, 180, 72),  // goblin skin
            rgb_to_md_bgr9(144, 108, 72), // goblin armor
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ],
        used_colors: 8,
    };

    let mut maps_hdr =
        emit_sgdk_maps_header(&compiled_maps, &map_pal, &spr_pal, &build_hero_tiles(), &[]);
    append_enemy_sprites(&mut maps_hdr, &build_goblin_32x32_tiles());
    let battle_hdr = emit_sgdk_battle_header(&compiled_battle);

    let map_budget = evaluate_map_budget(&compiled_maps, 20);
    let vdp_full_vram = VdpWindowFontBudget {
        window_nametable_vram_bytes: 4096,
        sgdk_font_vram_bytes: 3072,
        sat_table_vram_bytes: 640,
        hscroll_table_vram_bytes: 1024,
        total_vram_bytes: map_budget.total_vram_bytes + 4096 + 3072 + 640 + 1024,
    };
    let report = Md05CombinedBudgetReport {
        map_budget,
        battle_budget: compiled_battle.budget,
        vdp_full_vram,
    };

    for path in [maps_h, battle_h, report_json] {
        if let Some(p) = Path::new(path).parent() {
            fs::create_dir_all(p).map_err(|e| format!("mkdir {}: {e}", p.display()))?;
        }
    }
    fs::write(maps_h, maps_hdr).map_err(|e| format!("write {maps_h}: {e}"))?;
    fs::write(battle_h, battle_hdr).map_err(|e| format!("write {battle_h}: {e}"))?;
    fs::write(
        report_json,
        serde_json::to_string_pretty(&report).map_err(|e| format!("json: {e}"))?,
    )
    .map_err(|e| format!("write {report_json}: {e}"))?;
    Ok(())
}
