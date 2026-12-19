use serde::Serialize;
use sgd_maker_md_assets::{
    AssetCategory, DecodedAssetImage, ResourceResolver, SpriteRectSpec, VdpSceneBudget,
    adapt_image_nearest, evaluate_scene_budget, extract_battlecharset_pose_32x32,
    extract_charset_frames_16x16, extract_chipset_sheets, quantize_to_md_palette15,
};
use sgd_maker_md_battle::{
    UnsupportedBattlePolicy, compile_battle_database, emit_sgdk_battle_header,
};
use sgd_maker_md_event::{UnsupportedOpcodePolicy, compile_events, emit_sgdk_events_header};
use sgd_maker_md_gfx::{Tile8x8, deduplicate_tiles_with_flips, rgb_to_md_bgr9, slice_16x16_to_8x8};
use sgd_maker_md_ir::{
    IR_SCHEMA_VERSION, IrActor, IrChoiceCancelMode, IrClass, IrDocument, IrEnemy, IrEquipmentStats,
    IrEventCommand, IrEventLayer, IrEventPage, IrEventTrigger, IrInitialEquipment, IrItem,
    IrItemKind, IrLearnedSkill, IrMap, IrMapEvent, IrMapKind, IrNpcGraphic, IrPageCondition,
    IrProjectMetadata, IrSkill, IrState, IrSwitchOp, IrTroop, IrTroopMember, IrVariableOp,
    IrVariableOperand,
};
use sgd_maker_md_map::{
    ChipsetSpec, LOWER_PASSABILITY_COUNT, MapSource, PASS_ABOVE, PASS_DOWN, PASS_LEFT, PASS_RIGHT,
    PASS_UP, TilesetInput, UPPER_PASSABILITY_COUNT, compile_maps, emit_sgdk_maps_header,
    validate_portals,
};
use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
struct Md06FullBudgetReport {
    explore_scene: VdpSceneBudget,
    battle_scene: VdpSceneBudget,
    event_rom_bytes: usize,
    battle_rom_bytes: usize,
}

fn build_synth_chipset_img() -> DecodedAssetImage {
    let pal = vec![
        [0, 0, 0],       // 0: transparent
        [36, 144, 36],   // 1: grass
        [72, 180, 72],   // 2: grass hi
        [36, 108, 216],  // 3: water
        [144, 216, 252], // 4: foam
        [180, 144, 108], // 5: road
        [108, 72, 36],   // 6: border
        [108, 108, 144], // 7: shrine stone
        [36, 108, 36],   // 8: dark canopy
    ];
    let w = 480usize;
    let h = 256usize;
    let mut indices = vec![1u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let mx = x / 16;
            let my = y / 16;
            let px = x % 16;
            let py = y % 16;
            if (12..24).contains(&mx) {
                // Lower static region: compute static index (0..143)
                let idx = if mx < 18 {
                    (mx - 12) * 16 + my
                } else {
                    96 + (mx - 18) * 8 + (my % 8)
                };
                indices[y * w + x] = match idx {
                    0 => {
                        if (px + py) % 4 == 0 {
                            2
                        } else {
                            1
                        }
                    } // grass
                    1 => {
                        if py % 4 == 0 && (px + py) % 3 == 0 {
                            4
                        } else {
                            3
                        }
                    } // water
                    2 => {
                        if px == 0 || py == 0 {
                            6
                        } else {
                            5
                        }
                    } // road
                    _ => {
                        if (px + py) % 5 == 0 {
                            6
                        } else {
                            7
                        }
                    } // stone
                };
            } else if mx >= 24 || (mx >= 18 && my >= 8) {
                // Upper layer region
                let u_idx = if mx < 24 {
                    (mx - 18) * 8 + (my - 8)
                } else {
                    48 + (mx - 24) * 16 + my
                };
                indices[y * w + x] = match u_idx {
                    0 => 0,
                    1 => {
                        if px == 0 || py == 0 {
                            6
                        } else {
                            7
                        }
                    } // rock/wall
                    2 => {
                        let dx = (px as i32 - 8).abs();
                        let dy = (py as i32 - 8).abs();
                        if dx + dy <= 6 {
                            if dx + dy >= 5 { 8 } else { 2 }
                        } else {
                            0
                        }
                    }
                    _ => {
                        if (3..13).contains(&px) {
                            7
                        } else {
                            0
                        }
                    }
                };
            }
        }
    }
    DecodedAssetImage {
        category: AssetCategory::ChipSet,
        name: "RealField".to_owned(),
        width: w,
        height: h,
        palette_rgb: pal,
        indices,
        origin: sgd_maker_md_assets::AssetOrigin::ProjectLocal,
        source_path: PathBuf::from("synthetic/ChipSet/RealField.png"),
    }
}

fn build_synth_charset_img(tunic_idx: u8, hair_idx: u8) -> DecodedAssetImage {
    let pal = vec![
        [0, 0, 0],
        [36, 36, 72],    // 1: outline
        [252, 216, 180], // 2: skin
        [252, 216, 72],  // 3: blonde hair
        [216, 36, 36],   // 4: hero red
        [36, 72, 216],   // 5: pants
        [144, 36, 216],  // 6: npc purple
        [252, 252, 252], // 7: white hair
    ];
    let w = 288usize;
    let h = 256usize;
    let mut indices = vec![0u8; w * h];
    for dir in 0..4 {
        for pat in 0..3 {
            let fx = pat * 24;
            let fy = dir * 32;
            let stride = match pat {
                0 => 1isize,
                2 => -1isize,
                _ => 0,
            };
            for y in 4..28 {
                for x in 5..19 {
                    let border = y == 4 || y == 27 || x == 5 || x == 18;
                    let foot_shift = y > 22 && ((x as isize + stride) % 3 == 0);
                    indices[(fy + y) * w + (fx + x)] = if border {
                        1
                    } else if y < 10 {
                        hair_idx
                    } else if y < 16 {
                        if y == 12 && (x == 9 || x == 14) { 1 } else { 2 }
                    } else if y < 22 {
                        tunic_idx
                    } else if foot_shift {
                        1
                    } else {
                        5
                    };
                }
            }
        }
    }
    DecodedAssetImage {
        category: AssetCategory::CharSet,
        name: "Char".to_owned(),
        width: w,
        height: h,
        palette_rgb: pal,
        indices,
        origin: sgd_maker_md_assets::AssetOrigin::ProjectLocal,
        source_path: PathBuf::from("synthetic/CharSet/Char.png"),
    }
}

fn build_synth_battlecharset_img() -> DecodedAssetImage {
    let pal = vec![
        [0, 0, 0],
        [36, 36, 72],
        [252, 216, 180],
        [252, 216, 72],
        [216, 36, 36],
        [36, 72, 216],
        [216, 216, 252], // 6: sword silver
    ];
    let w = 144usize;
    let h = 384usize;
    let mut indices = vec![0u8; w * h];
    // Pose 0: Idle, Pose 1: Attack (sword extended!), Pose 2: Defend, Pose 3: Cast, Pose 4: Hit, Pose 5: Defeat
    for pose in 0..6 {
        for frame in 0..3 {
            let fx = frame * 48;
            let fy = pose * 48;
            for y in 12..36 {
                for x in 14..30 {
                    let border = y == 12 || y == 35 || x == 14 || x == 29;
                    indices[(fy + y) * w + (fx + x)] = if border {
                        1
                    } else if y < 18 {
                        3
                    } else if y < 24 {
                        2
                    } else if y < 30 {
                        4
                    } else {
                        5
                    };
                }
            }
            if pose == 1 {
                // Extended sword slash
                for y in 18..22 {
                    for x in 30..42 {
                        indices[(fy + y) * w + (fx + x)] = 6;
                    }
                }
            } else if pose == 3 {
                // Magic aura glow
                for y in 10..14 {
                    for x in 18..26 {
                        indices[(fy + y) * w + (fx + x)] = 6;
                    }
                }
            }
        }
    }
    DecodedAssetImage {
        category: AssetCategory::BattleCharSet,
        name: "AlexBattle".to_owned(),
        width: w,
        height: h,
        palette_rgb: pal,
        indices,
        origin: sgd_maker_md_assets::AssetOrigin::ProjectLocal,
        source_path: PathBuf::from("synthetic/BattleCharSet/AlexBattle.png"),
    }
}

fn build_synth_backdrop_img() -> DecodedAssetImage {
    let pal = vec![
        [0, 0, 0],
        [36, 72, 144],  // 1: sky blue
        [72, 108, 180], // 2: sky light
        [36, 108, 36],  // 3: distant hills
        [72, 144, 36],  // 4: field ground
        [108, 72, 36],  // 5: ground detail
    ];
    let w = 320usize;
    let h = 136usize;
    let mut indices = vec![1u8; w * h];
    for y in 0..h {
        for x in 0..w {
            indices[y * w + x] = if y < 56 {
                if (x + y) % 19 == 0 { 2 } else { 1 }
            } else if y < 84 {
                3
            } else if (x + y) % 9 == 0 {
                5
            } else {
                4
            };
        }
    }
    DecodedAssetImage {
        category: AssetCategory::Backdrop,
        name: "Plains".to_owned(),
        width: w,
        height: h,
        palette_rgb: pal,
        indices,
        origin: sgd_maker_md_assets::AssetOrigin::ProjectLocal,
        source_path: PathBuf::from("synthetic/Backdrop/Plains.png"),
    }
}

fn encode_sprite_16x16_col_major(px: &[u8; 16 * 16]) -> [[u8; 32]; 4] {
    let tiles = slice_16x16_to_8x8(16, 16, px).expect("16x16 slice");
    [
        tiles[0].bytes,
        tiles[2].bytes,
        tiles[1].bytes,
        tiles[3].bytes,
    ]
}

fn encode_sprite_32x32_col_major(px: &[u8; 32 * 32]) -> [[u8; 32]; 16] {
    let mut out = [[0u8; 32]; 16];
    let mut idx = 0usize;
    for col in 0..4 {
        for row in 0..4 {
            let mut tile = [0u8; 32];
            for py in 0..8 {
                for px4 in 0..4 {
                    let sx = col * 8 + px4 * 2;
                    let sy = row * 8 + py;
                    tile[py * 4 + px4] =
                        ((px[sy * 32 + sx] & 0x0F) << 4) | (px[sy * 32 + sx + 1] & 0x0F);
                }
            }
            out[idx] = tile;
            idx += 1;
        }
    }
    out
}

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let assets_h = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("build/md06_assets.h");
    let report_json = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("build/md06_budget_report.json");

    // Optional external project dir via env var (zero RTP committed to repo)
    let resolver = env::var("MD06_PROJECT_DIR")
        .ok()
        .map(|d| ResourceResolver::new(d, vec![]));

    let chipset_img = match &resolver {
        Some(r) => r
            .load_indexed_image(AssetCategory::ChipSet, "ChipSet")
            .unwrap_or_else(|_| build_synth_chipset_img()),
        None => build_synth_chipset_img(),
    };
    let (map_pal, chipset_remapped) =
        quantize_to_md_palette15(&chipset_img.palette_rgb, &chipset_img.indices);
    let chipset_q = DecodedAssetImage {
        indices: chipset_remapped,
        ..chipset_img
    };
    let sheets = extract_chipset_sheets(&chipset_q)?;

    let hero_char = build_synth_charset_img(4, 3);
    let npc_char = build_synth_charset_img(6, 7);
    let (spr_pal, hero_remapped) =
        quantize_to_md_palette15(&hero_char.palette_rgb, &hero_char.indices);
    let hero_frames = extract_charset_frames_16x16(
        &DecodedAssetImage {
            indices: hero_remapped,
            ..hero_char
        },
        0,
    )?;
    let npc_frames = extract_charset_frames_16x16(&npc_char, 0)?;

    let battle_char = build_synth_battlecharset_img();
    let (_, bchar_remapped) =
        quantize_to_md_palette15(&battle_char.palette_rgb, &battle_char.indices);
    let bchar_q = DecodedAssetImage {
        indices: bchar_remapped,
        ..battle_char
    };
    let b_idle = extract_battlecharset_pose_32x32(&bchar_q, 0, 1)?;
    let b_atk = extract_battlecharset_pose_32x32(&bchar_q, 1, 1)?;
    let b_cast = extract_battlecharset_pose_32x32(&bchar_q, 3, 1)?;

    let backdrop_img = build_synth_backdrop_img();
    let (bg_pal, bg_remapped) =
        quantize_to_md_palette15(&backdrop_img.palette_rgb, &backdrop_img.indices);
    let bg_adapted = adapt_image_nearest(
        &DecodedAssetImage {
            indices: bg_remapped,
            ..backdrop_img
        },
        320,
        136,
    );

    // Slice 320x136 backdrop (40x17 tiles) and deduplicate with H/V flips
    let mut bg_raw_tiles = vec![(Tile8x8 { bytes: [0u8; 32] }, 2u8)];
    let mut bg_tile_indices = Vec::with_capacity(40 * 17);
    for ty in 0..17 {
        for tx in 0..40 {
            let mut tile = [0u8; 32];
            for py in 0..8 {
                for px4 in 0..4 {
                    let sx = tx * 8 + px4 * 2;
                    let sy = ty * 8 + py;
                    tile[py * 4 + px4] = ((bg_adapted[sy * 320 + sx] & 0x0F) << 4)
                        | (bg_adapted[sy * 320 + sx + 1] & 0x0F);
                }
            }
            bg_tile_indices.push(bg_raw_tiles.len());
            bg_raw_tiles.push((Tile8x8 { bytes: tile }, 2u8));
        }
    }
    let bg_dedup = deduplicate_tiles_with_flips(&bg_raw_tiles);

    // Compile Map (Village 24x18 + Shrine 20x15)
    let mut lower_masks = vec![0x0f; LOWER_PASSABILITY_COUNT];
    lower_masks[18 + 1] = 0x00;
    let mut upper_masks = vec![0x1f; UPPER_PASSABILITY_COUNT];
    upper_masks[1] = 0x00;
    upper_masks[2] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP;

    let mut chipsets = BTreeMap::new();
    chipsets.insert(
        1,
        ChipsetSpec {
            id: 1,
            name: "RealField".to_owned(),
            chipset_name: "RealField".to_owned(),
            lower_masks,
            upper_masks,
        },
    );
    let mut l1 = vec![5000u32; 24 * 18];
    let mut u1 = vec![10000u32; 24 * 18];
    for x in 1..15 {
        l1[5 * 24 + x] = 5002;
    }
    u1[5 * 24 + 9] = 10002; // Canopy PASS_ABOVE
    for y in 7..10 {
        for x in 2..6 {
            l1[y * 24 + x] = 5001; // Water
        }
    }
    let map1 = MapSource {
        id: 1,
        name: "Village".to_owned(),
        width: 24,
        height: 18,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: l1,
        upper_layer: u1,
    };
    let compiled_maps = compile_maps(
        &[&map1],
        &chipsets,
        &TilesetInput {
            lower_sheet_width: sheets.lower_sheet_width,
            lower_sheet_height: sheets.lower_sheet_height,
            lower_sheet_indices: &sheets.lower_sheet_indices,
            upper_sheet_width: sheets.upper_sheet_width,
            upper_sheet_height: sheets.upper_sheet_height,
            upper_sheet_indices: &sheets.upper_sheet_indices,
            autotile_blocks: &sheets.autotile_blocks,
            palette_id: 0,
        },
    )?;
    validate_portals(&compiled_maps, &[])?;

    // Compile Events (Elder on Map 1)
    let ir_map = IrMap {
        id: 1,
        name: "Village".to_owned(),
        parent_id: None,
        kind: IrMapKind::Map,
        width: Some(24),
        height: Some(18),
        events: vec![IrMapEvent {
            id: 1,
            name: "Elder".to_owned(),
            x: 5,
            y: 5,
            pages: vec![IrEventPage {
                id: 1,
                condition: IrPageCondition::default(),
                graphic: IrNpcGraphic {
                    character_name: "Char".to_owned(),
                    character_index: 0,
                    direction: 2,
                    pattern: 1,
                    translucent: false,
                },
                trigger: IrEventTrigger::ActionKey,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                commands: vec![
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Real graphics active!".to_owned()],
                    },
                    IrEventCommand::ShowChoices {
                        options: vec!["Enter Battle".to_owned(), "Keep Exploring".to_owned()],
                        cancel_mode: IrChoiceCancelMode::Disallow,
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 0,
                        label: "Enter Battle".to_owned(),
                    },
                    IrEventCommand::ControlSwitch {
                        switch_id: 1,
                        op: IrSwitchOp::SetOn,
                    },
                    IrEventCommand::ControlVariable {
                        variable_id: 1,
                        op: IrVariableOp::Add,
                        operand: IrVariableOperand::Constant(1),
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 1,
                        label: "Keep Exploring".to_owned(),
                    },
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Enjoy the village.".to_owned()],
                    },
                    IrEventCommand::ChoiceEnd,
                ],
            }],
        }],
    };
    let compiled_events = compile_events(&[&ir_map], UnsupportedOpcodePolicy::Reject)?;

    // Compile Battle DB
    let battle_doc = IrDocument {
        ir_version: IR_SCHEMA_VERSION.to_owned(),
        source: IrProjectMetadata {
            project_id: "md06-adv".to_owned(),
            project_revision: "1".to_owned(),
            project_name: Some("MD06Adventure".to_owned()),
            source_engine: "rpg_maker_2003".to_owned(),
            player_start: None,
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
            face: None,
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
        }],
        classes: vec![IrClass {
            id: 1,
            name: "Knight".to_owned(),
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
        }],
        items: vec![IrItem {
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
                state_chance: 0,
            }),
            occasion_field: Some(false),
            occasion_battle: Some(true),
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
                auto_release_prob: 30,
                affect_type: 0,
                affect_defense: true,
                ..Default::default()
            },
        ],
        attributes: Vec::new(),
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
            members: vec![IrTroopMember {
                id: 1,
                enemy_id: 1,
                x: 216,
                y: 84,
                invisible: false,
            }],
        }],
    };
    let compiled_battle = compile_battle_database(&battle_doc, UnsupportedBattlePolicy::Reject)?;

    // VDP Budgets per scene (Explore vs Battle)
    let explore_scene = evaluate_scene_budget(
        "explore",
        compiled_maps.unique_tiles.len(),
        12 * 4 * 2, // 12 frames * 4 tiles for hero + NPC
        96,
        256,
        &[
            SpriteRectSpec {
                x: 48,
                y: 80,
                width_px: 16,
                height_px: 16,
            },
            SpriteRectSpec {
                x: 80,
                y: 80,
                width_px: 16,
                height_px: 16,
            },
        ],
    )?;
    let battle_scene = evaluate_scene_budget(
        "battle",
        bg_dedup.unique_tiles.len(),
        16 * 4, // battle hero poses + goblin 32x32
        96,
        1280,
        &[
            SpriteRectSpec {
                x: 48,
                y: 88,
                width_px: 32,
                height_px: 32,
            },
            SpriteRectSpec {
                x: 216,
                y: 84,
                width_px: 32,
                height_px: 32,
            },
        ],
    )?;

    // Emit unified C header combining maps, events, battle, animated charset frames, battle poses, and backdrop!
    let mut out = String::new();
    out.push_str("#ifndef MD06_ASSETS_H\n#define MD06_ASSETS_H\n\n");
    out.push_str("#include <genesis.h>\n\n");
    out.push_str(&emit_sgdk_maps_header(
        &compiled_maps,
        &map_pal,
        &spr_pal,
        &encode_sprite_16x16_col_major(&hero_frames[6]),
        &[],
    ));
    out.push_str(&emit_sgdk_events_header(&compiled_events));
    out.push_str(&emit_sgdk_battle_header(&compiled_battle));

    // PAL2 (Backdrop) & PAL3 (RM2K3 System blue + white text)
    out.push_str("static const u16 md06_backdrop_palette[16] = {\n    ");
    for (i, c) in bg_pal.colors.iter().enumerate() {
        let _ = write!(out, "0x{c:04X}{}", if i + 1 < 16 { ", " } else { "" });
    }
    out.push_str("\n};\n\nstatic const u16 md06_system_palette[16] = {\n    ");
    let sys_pal = [
        rgb_to_md_bgr9(0, 0, 0),
        rgb_to_md_bgr9(16, 36, 108),
        rgb_to_md_bgr9(36, 72, 144),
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
        rgb_to_md_bgr9(72, 144, 216),
        rgb_to_md_bgr9(252, 252, 252),
    ];
    for (i, c) in sys_pal.iter().enumerate() {
        let _ = write!(out, "0x{c:04X}{}", if i + 1 < 16 { ", " } else { "" });
    }
    out.push_str("\n};\n\n");

    // 12 animated hero frames + 12 NPC frames (each 4x 8x8 tiles)
    out.push_str("static const u32 md06_hero_anim_tiles[12][4 * 8] = {\n");
    for fr in &hero_frames {
        let enc = encode_sprite_16x16_col_major(fr);
        out.push_str("    { ");
        for t in &enc {
            for r in 0..8 {
                let w = u32::from_be_bytes([t[r * 4], t[r * 4 + 1], t[r * 4 + 2], t[r * 4 + 3]]);
                let _ = write!(out, "0x{w:08X}, ");
            }
        }
        out.push_str("},\n");
    }
    out.push_str("};\n\nstatic const u32 md06_npc_anim_tiles[12][4 * 8] = {\n");
    for fr in &npc_frames {
        let enc = encode_sprite_16x16_col_major(fr);
        out.push_str("    { ");
        for t in &enc {
            for r in 0..8 {
                let w = u32::from_be_bytes([t[r * 4], t[r * 4 + 1], t[r * 4 + 2], t[r * 4 + 3]]);
                let _ = write!(out, "0x{w:08X}, ");
            }
        }
        out.push_str("},\n");
    }
    out.push_str("};\n\n");

    // BattleCharSet poses (0=Idle, 1=Attack, 2=Cast) 32x32
    out.push_str("static const u32 md06_hero_battle_poses[3][16 * 8] = {\n");
    for pose in [&b_idle, &b_atk, &b_cast] {
        let enc = encode_sprite_32x32_col_major(pose);
        out.push_str("    { ");
        for t in &enc {
            for r in 0..8 {
                let w = u32::from_be_bytes([t[r * 4], t[r * 4 + 1], t[r * 4 + 2], t[r * 4 + 3]]);
                let _ = write!(out, "0x{w:08X}, ");
            }
        }
        out.push_str("},\n");
    }
    out.push_str("};\n\n");

    // Goblin 32x32 sprite
    let mut gob = [0u8; 32 * 32];
    for y in 4..28 {
        for x in 6..26 {
            let ear = y < 10 && !(9..=22).contains(&x);
            let body = y >= 8 && (8..24).contains(&x);
            if ear || body {
                let border = y == 4 || y == 27 || x == 6 || x == 25 || x == 8 || x == 23;
                gob[y * 32 + x] = if border {
                    1
                } else if y == 11 && (x == 12 || x == 19) {
                    4
                } else if y < 16 {
                    6
                } else {
                    7
                };
            }
        }
    }
    let gob_enc = encode_sprite_32x32_col_major(&gob);
    out.push_str("static const u32 md06_enemy_tiles[16 * 8] = {\n    ");
    for t in &gob_enc {
        for r in 0..8 {
            let w = u32::from_be_bytes([t[r * 4], t[r * 4 + 1], t[r * 4 + 2], t[r * 4 + 3]]);
            let _ = write!(out, "0x{w:08X}, ");
        }
    }
    out.push_str("\n};\n\n");

    // Backdrop deduplicated tiles & 40x17 map
    let _ = writeln!(
        out,
        "#define MD06_BG_TILE_COUNT {}",
        bg_dedup.unique_tiles.len()
    );
    let _ = writeln!(
        out,
        "static const u32 md06_bg_tiles[MD06_BG_TILE_COUNT * 8] = {{"
    );
    for t in &bg_dedup.unique_tiles {
        out.push_str("    ");
        for r in 0..8 {
            let w = u32::from_be_bytes([
                t.bytes[r * 4],
                t.bytes[r * 4 + 1],
                t.bytes[r * 4 + 2],
                t.bytes[r * 4 + 3],
            ]);
            let _ = write!(out, "0x{w:08X}, ");
        }
        out.push('\n');
    }
    out.push_str("};\n\nstatic const u16 md06_bg_map[40 * 17] = {\n    ");
    for raw_idx in &bg_tile_indices {
        let tref = &bg_dedup.tile_refs[*raw_idx];
        let word = ((tref.palette_index & 3) as u16) << 13
            | (u16::from(tref.v_flip) << 12)
            | (u16::from(tref.h_flip) << 11)
            | (tref.tile_index as u16 & 0x07FF);
        let _ = write!(out, "0x{word:04X}, ");
    }
    out.push_str("\n};\n\n#endif\n");

    let report = Md06FullBudgetReport {
        explore_scene,
        battle_scene,
        event_rom_bytes: compiled_events.budget.total_rom_bytes,
        battle_rom_bytes: compiled_battle.budget.rom_battle_tables_bytes,
    };

    for path in [assets_h, report_json] {
        if let Some(p) = Path::new(path).parent() {
            fs::create_dir_all(p).map_err(|e| format!("mkdir {}: {e}", p.display()))?;
        }
    }
    fs::write(assets_h, out).map_err(|e| format!("write {assets_h}: {e}"))?;
    fs::write(report_json, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|e| format!("write {report_json}: {e}"))?;
    Ok(())
}
