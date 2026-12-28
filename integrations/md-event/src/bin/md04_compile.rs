use serde::Serialize;
use sgd_maker_md_event::{
    EventBudgetReport, UnsupportedOpcodePolicy, compile_events, emit_sgdk_events_header,
};
use sgd_maker_md_gfx::{MdPalette, rgb_to_md_bgr9, slice_16x16_to_8x8};
use sgd_maker_md_ir::{
    IrChoiceCancelMode, IrCompareOp, IrConditionKind, IrEventCommand, IrEventLayer, IrEventPage,
    IrEventTrigger, IrMap, IrMapEvent, IrMapKind, IrNpcGraphic, IrPageCondition, IrSwitchOp,
    IrVariableOp, IrVariableOperand,
};
use sgd_maker_md_map::{
    ChipsetSpec, LOWER_PASSABILITY_COUNT, MapBudgetReport, MapSource, PASS_ABOVE, PASS_DOWN,
    PASS_LEFT, PASS_RIGHT, PASS_UP, TilesetInput, UPPER_PASSABILITY_COUNT, compile_maps,
    emit_sgdk_maps_header, evaluate_map_budget, validate_portals,
};
use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

#[derive(Serialize)]
struct VdpWindowAndFontBudget {
    window_nametable_vram_bytes: usize,
    sgdk_font_tiles: usize,
    sgdk_font_vram_bytes: usize,
    sat_table_vram_bytes: usize,
    hscroll_table_vram_bytes: usize,
    total_vram_with_window_and_font_bytes: usize,
}

#[derive(Serialize)]
struct Md04CombinedBudgetReport {
    map_budget: MapBudgetReport,
    vdp_window_font: VdpWindowAndFontBudget,
    event_budget: EventBudgetReport,
}

fn build_synthetic_sheets() -> (Vec<u8>, Vec<u8>, BTreeMap<u8, Vec<u8>>) {
    // 64x16 lower sheet: metatile 0=grass, 1=water, 2=road, 3=bridge
    let mut lower = vec![0u8; 64 * 16];
    for my in 0..16 {
        for mx in 0..64 {
            let meta = mx / 16;
            let px = mx % 16;
            let py = my % 16;
            lower[my * 64 + mx] = match meta {
                0 => {
                    if (px + py) % 4 == 0 {
                        2
                    } else {
                        1
                    }
                }
                1 => {
                    if py % 4 == 0 && (px + py) % 3 == 0 {
                        4
                    } else {
                        3
                    }
                }
                2 => {
                    if px == 0 || py == 0 {
                        6
                    } else {
                        5
                    }
                }
                _ => {
                    if px % 3 == 0 {
                        6
                    } else {
                        5
                    }
                }
            };
        }
    }

    // 64x16 upper sheet: 0=transparent, 1=rock, 2=canopy, 3=shrine pillar
    let mut upper = vec![0u8; 64 * 16];
    for my in 0..16 {
        for mx in 16..64 {
            let meta = mx / 16;
            let px = mx % 16;
            let py = my % 16;
            if meta == 1 {
                upper[my * 64 + mx] = if px == 0 || py == 0 { 6 } else { 7 };
            } else if meta == 2 {
                let dx = (px as i32 - 8).abs();
                let dy = (py as i32 - 8).abs();
                if dx + dy <= 6 {
                    upper[my * 64 + mx] = if dx + dy >= 5 { 2 } else { 1 };
                }
            } else if (3..13).contains(&px) {
                upper[my * 64 + mx] = 7;
            }
        }
    }

    let autotiles = BTreeMap::new();
    (lower, upper, autotiles)
}

fn build_char_sprite_16x16(shirt_col: u8, hair_col: u8) -> [[u8; 32]; 4] {
    let mut px = vec![0u8; 16 * 16];
    for y in 1..15 {
        for x in 3..13 {
            let border = y == 1 || y == 14 || x == 3 || x == 12;
            px[y * 16 + x] = if border {
                1
            } else if y < 4 {
                hair_col
            } else if y < 8 {
                if y == 5 && (x == 5 || x == 10) { 1 } else { 2 }
            } else if y < 12 {
                shirt_col
            } else {
                5
            };
        }
    }
    let tiles = slice_16x16_to_8x8(16, 16, &px).expect("slice sprite");
    // SGDK 2x2 sprite VRAM order is column-major: TL(0), BL(2), TR(1), BR(3)
    [
        tiles[0].bytes,
        tiles[2].bytes,
        tiles[1].bytes,
        tiles[3].bytes,
    ]
}

fn quest_ir_maps() -> Vec<IrMap> {
    // Map 1 (Village): Hero starts at (3,5).
    // Elder NPC at (5,5) [ActionKey]:
    //   Page 1 (default): ShowMessage -> ShowChoices("Accept Quest"/"Later")
    //     When Accept: ControlSwitch(1, ON), ControlVar(1, Set, 10), Wait(12f), ShowMessage("Go to Shrine!")
    //     When Later: ShowMessage("Maybe later.")
    //   Page 2 (Switch 1 ON): ShowMessage -> ConditionalBranch(Var 1 >= 10) -> "Hero ready!" Else "Seek!"
    let elder = IrMapEvent {
        id: 1,
        name: "Elder".to_owned(),
        x: 5,
        y: 5,
        pages: vec![
            IrEventPage {
                id: 1,
                condition: IrPageCondition::default(),
                graphic: IrNpcGraphic {
                    character_name: "ElderNpc".to_owned(),
                    character_index: 0,
                    direction: 2,
                    pattern: 1,
                    translucent: false,
                },
                trigger: IrEventTrigger::ActionKey,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                move_route: None,
                commands: vec![
                    IrEventCommand::ShowMessage {
                        lines: vec![
                            "ELDER: Dark winds rise...".to_owned(),
                            "Will you inspect the Shrine?".to_owned(),
                        ],
                    },
                    IrEventCommand::ShowChoices {
                        options: vec!["Accept Quest".to_owned(), "Not now".to_owned()],
                        cancel_mode: IrChoiceCancelMode::Disallow,
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 0,
                        label: "Accept Quest".to_owned(),
                    },
                    IrEventCommand::ControlSwitch {
                        switch_id: 1,
                        op: IrSwitchOp::SetOn,
                    },
                    IrEventCommand::ControlVariable {
                        variable_id: 1,
                        op: IrVariableOp::Set,
                        operand: IrVariableOperand::Constant(10),
                    },
                    IrEventCommand::Wait { frames: 12 },
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: The East Gate is open!".to_owned()],
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 1,
                        label: "Not now".to_owned(),
                    },
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Speak to me anytime.".to_owned()],
                    },
                    IrEventCommand::ChoiceEnd,
                ],
            },
            IrEventPage {
                id: 2,
                condition: IrPageCondition {
                    switch_a_id: Some(1),
                    ..Default::default()
                },
                graphic: IrNpcGraphic {
                    character_name: "ElderNpc".to_owned(),
                    character_index: 1,
                    direction: 2,
                    pattern: 1,
                    translucent: false,
                },
                trigger: IrEventTrigger::ActionKey,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                move_route: None,
                commands: vec![
                    IrEventCommand::ConditionalBranch {
                        condition: IrConditionKind::Variable {
                            variable_id: 1,
                            op: IrCompareOp::GreaterEqual,
                            operand: IrVariableOperand::Constant(10),
                        },
                        has_else: true,
                    },
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Gatekeeper awaits east.".to_owned()],
                    },
                    IrEventCommand::ElseBranch,
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Gather strength.".to_owned()],
                    },
                    IrEventCommand::EndBranch,
                ],
            },
        ],
    };

    // Portal NPC at (12,5) [PlayerTouch]:
    //   Page 1 (default): blocks with message "GATE: Talk to Elder first!"
    //   Page 2 (Switch 1 ON): transfers to Map 2 (Shrine) at (3,7)
    let gate = IrMapEvent {
        id: 2,
        name: "ShrineGate".to_owned(),
        x: 12,
        y: 5,
        pages: vec![
            IrEventPage {
                id: 1,
                condition: IrPageCondition::default(),
                graphic: IrNpcGraphic {
                    character_name: "GateNpc".to_owned(),
                    character_index: 0,
                    direction: 2,
                    pattern: 1,
                    translucent: false,
                },
                trigger: IrEventTrigger::PlayerTouch,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                move_route: None,
                commands: vec![IrEventCommand::ShowMessage {
                    lines: vec!["GUARD: Speak with Elder first!".to_owned()],
                }],
            },
            IrEventPage {
                id: 2,
                condition: IrPageCondition {
                    switch_a_id: Some(1),
                    ..Default::default()
                },
                graphic: IrNpcGraphic::default(),
                trigger: IrEventTrigger::PlayerTouch,
                layer: IrEventLayer::BelowPlayer,
                overlap_forbidden: false,
                move_route: None,
                commands: vec![
                    IrEventCommand::ShowMessage {
                        lines: vec!["Entering the Ancient Shrine...".to_owned()],
                    },
                    IrEventCommand::TransferPlayer {
                        map_id: 2,
                        x: 4,
                        y: 7,
                        direction: 2,
                    },
                ],
            },
        ],
    };

    // Map 2 (Shrine): Oracle NPC at (7,7)
    let oracle = IrMapEvent {
        id: 1,
        name: "Oracle".to_owned(),
        x: 7,
        y: 7,
        pages: vec![IrEventPage {
            id: 1,
            condition: IrPageCondition::default(),
            graphic: IrNpcGraphic {
                character_name: "OracleNpc".to_owned(),
                character_index: 0,
                direction: 2,
                pattern: 1,
                translucent: false,
            },
            trigger: IrEventTrigger::ActionKey,
            layer: IrEventLayer::SameLevel,
            overlap_forbidden: true,
            move_route: None,
            commands: vec![
                IrEventCommand::ControlSwitch {
                    switch_id: 2,
                    op: IrSwitchOp::SetOn,
                },
                IrEventCommand::ControlVariable {
                    variable_id: 1,
                    op: IrVariableOp::Add,
                    operand: IrVariableOperand::Constant(5),
                },
                IrEventCommand::ShowMessage {
                    lines: vec![
                        "ORACLE: Your courage shines!".to_owned(),
                        "Quest MD04 Trial Complete!".to_owned(),
                    ],
                },
            ],
        }],
    };

    vec![
        IrMap {
            id: 1,
            name: "Village".to_owned(),
            parent_id: None,
            kind: IrMapKind::Map,
            width: Some(24),
            height: Some(18),
            chipset_id: None,
            scroll_type: None,
            lower_layer: Vec::new(),
            upper_layer: Vec::new(),
            events: vec![elder, gate],
        },
        IrMap {
            id: 2,
            name: "Shrine".to_owned(),
            parent_id: None,
            kind: IrMapKind::Map,
            width: Some(20),
            height: Some(15),
            chipset_id: None,
            scroll_type: None,
            lower_layer: Vec::new(),
            upper_layer: Vec::new(),
            events: vec![oracle],
        },
    ]
}

fn build_map_sources() -> (BTreeMap<u32, ChipsetSpec>, Vec<MapSource>) {
    let mut lower_masks = vec![0x0f; LOWER_PASSABILITY_COUNT];
    lower_masks[18 + 1] = 0x00; // water blocked
    let mut upper_masks = vec![0x1f; UPPER_PASSABILITY_COUNT];
    upper_masks[1] = 0x00; // rock blocked
    upper_masks[2] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP; // canopy
    upper_masks[3] = 0x00; // shrine pillar blocked

    let mut chipsets = BTreeMap::new();
    chipsets.insert(
        1,
        ChipsetSpec {
            id: 1,
            name: "MD04Synth".to_owned(),
            chipset_name: "md04_synth".to_owned(),
            lower_masks,
            upper_masks,
        },
    );

    // Map 1: 24x18 Village
    let w1 = 24usize;
    let h1 = 18usize;
    let mut l1 = vec![5000u32; w1 * h1];
    let mut u1 = vec![10000u32; w1 * h1];
    for x in 1..15 {
        l1[5 * w1 + x] = 5002; // road at y=5
    }
    // Canopy over (9,5) for PASS_ABOVE check
    u1[5 * w1 + 9] = 10002;
    // Decorative water pond at y=7..9, x=2..5
    for y in 7..10 {
        for x in 2..6 {
            l1[y * w1 + x] = 5001;
        }
    }

    // Map 2: 20x15 Shrine
    let w2 = 20usize;
    let h2 = 15usize;
    let mut l2 = vec![5002u32; w2 * h2];
    let mut u2 = vec![10000u32; w2 * h2];
    for x in 0..w2 {
        u2[x] = 10001;
        u2[(h2 - 1) * w2 + x] = 10001;
    }
    for y in 0..h2 {
        u2[y * w2] = 10001;
        u2[y * w2 + (w2 - 1)] = 10001;
    }
    l2[7 * w2 + 7] = 5003;
    u2[4 * w2 + 4] = 10003;
    u2[4 * w2 + 10] = 10003;

    let maps = vec![
        MapSource {
            id: 1,
            name: "Village".to_owned(),
            width: w1 as u32,
            height: h1 as u32,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: l1,
            upper_layer: u1,
        },
        MapSource {
            id: 2,
            name: "Shrine".to_owned(),
            width: w2 as u32,
            height: h2 as u32,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: l2,
            upper_layer: u2,
        },
    ];
    (chipsets, maps)
}

fn append_npc_sprites_to_maps_header(header: &mut String, npc_tiles: &[[u8; 32]; 4]) {
    let inject = "\nstatic const u32 md04_npc_sprite_tiles[4 * 8] = {\n";
    let mut block = String::from(inject);
    for (idx, bytes) in npc_tiles.iter().enumerate() {
        block.push_str("    ");
        for row in 0..8 {
            let word = u32::from_be_bytes([
                bytes[row * 4],
                bytes[row * 4 + 1],
                bytes[row * 4 + 2],
                bytes[row * 4 + 3],
            ]);
            let _ = write!(block, "0x{word:08X}");
            if idx + 1 < 4 || row + 1 < 8 {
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
        .unwrap_or("build/md04_maps_assets.h");
    let events_h = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("build/md04_events_assets.h");
    let report_json = args
        .get(3)
        .map(String::as_str)
        .unwrap_or("build/md04_budget_report.json");

    let (chipsets, map_sources) = build_map_sources();
    let map_refs: Vec<&MapSource> = map_sources.iter().collect();
    let (lower, upper, autotiles) = build_synthetic_sheets();
    let compiled_maps = compile_maps(
        &map_refs,
        &chipsets,
        &TilesetInput {
            lower_sheet_width: 64,
            lower_sheet_height: 16,
            lower_sheet_indices: &lower,
            upper_sheet_width: 64,
            upper_sheet_height: 16,
            upper_sheet_indices: &upper,
            autotile_blocks: &autotiles,
            water_sheet_indices: &[],
            palette_id: 0,
            palette_ids_by_tile: None,
        },
    )?;
    validate_portals(&compiled_maps, &[])?;

    let ir_maps = quest_ir_maps();
    let ir_refs: Vec<&IrMap> = ir_maps.iter().collect();
    let compiled_events = compile_events(&ir_refs, UnsupportedOpcodePolicy::Reject)?;

    let map_palette = MdPalette {
        colors: [
            rgb_to_md_bgr9(0, 0, 0),       // 0: transparent / black
            rgb_to_md_bgr9(36, 144, 36),   // 1: grass base
            rgb_to_md_bgr9(72, 180, 72),   // 2: grass highlight
            rgb_to_md_bgr9(36, 108, 216),  // 3: water
            rgb_to_md_bgr9(144, 216, 252), // 4: water foam
            rgb_to_md_bgr9(180, 144, 108), // 5: road
            rgb_to_md_bgr9(108, 72, 36),   // 6: border
            rgb_to_md_bgr9(108, 108, 144), // 7: stone/pillar
            0,
            0,
            0,
            0,
            0,
            0,
            rgb_to_md_bgr9(16, 24, 72),    // 14: dialog bg accent
            rgb_to_md_bgr9(252, 252, 252), // 15: SGDK font white
        ],
        used_colors: 8,
    };

    let sprite_palette = MdPalette {
        colors: [
            rgb_to_md_bgr9(0, 0, 0),       // 0: transparent
            rgb_to_md_bgr9(36, 36, 72),    // 1: outline
            rgb_to_md_bgr9(252, 216, 180), // 2: skin
            rgb_to_md_bgr9(252, 216, 72),  // 3: gold/hair
            rgb_to_md_bgr9(216, 36, 36),   // 4: hero tunic (red)
            rgb_to_md_bgr9(36, 72, 216),   // 5: pants (blue)
            rgb_to_md_bgr9(144, 36, 216),  // 6: npc robe (purple)
            rgb_to_md_bgr9(252, 252, 252), // 7: npc white beard/trim
            0,
            0,
            0,
            0,
            0,
            0,
            rgb_to_md_bgr9(16, 24, 72),    // 14: dialog bg accent
            rgb_to_md_bgr9(252, 252, 252), // 15: SGDK font white
        ],
        used_colors: 8,
    };

    let hero_tiles = build_char_sprite_16x16(4, 3);
    let npc_tiles = build_char_sprite_16x16(6, 7);

    let mut maps_header_str = emit_sgdk_maps_header(
        &compiled_maps,
        &map_palette,
        &sprite_palette,
        &hero_tiles,
        &[],
    );
    append_npc_sprites_to_maps_header(&mut maps_header_str, &npc_tiles);
    let events_header_str = emit_sgdk_events_header(&compiled_events);

    let map_budget = evaluate_map_budget(&compiled_maps, 8);
    // SGDK default: WINDOW plane 64x32x2 = 4096 B, 96 ASCII font tiles * 32 B = 3072 B,
    // SAT 80*8 = 640 B, HScroll 1024 B.
    let window_nametable_vram_bytes = 4096;
    let sgdk_font_tiles = 96;
    let sgdk_font_vram_bytes = sgdk_font_tiles * 32;
    let sat_table_vram_bytes = 640;
    let hscroll_table_vram_bytes = 1024;
    let total_vram_with_window_and_font_bytes = map_budget.total_vram_bytes
        + window_nametable_vram_bytes
        + sgdk_font_vram_bytes
        + sat_table_vram_bytes
        + hscroll_table_vram_bytes;
    let vdp_window_font = VdpWindowAndFontBudget {
        window_nametable_vram_bytes,
        sgdk_font_tiles,
        sgdk_font_vram_bytes,
        sat_table_vram_bytes,
        hscroll_table_vram_bytes,
        total_vram_with_window_and_font_bytes,
    };
    let combined = Md04CombinedBudgetReport {
        map_budget,
        vdp_window_font,
        event_budget: compiled_events.budget,
    };

    for path in [maps_h, events_h, report_json] {
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
    }
    fs::write(maps_h, maps_header_str).map_err(|e| format!("write {maps_h}: {e}"))?;
    fs::write(events_h, events_header_str).map_err(|e| format!("write {events_h}: {e}"))?;
    let report_str =
        serde_json::to_string_pretty(&combined).map_err(|e| format!("serialize report: {e}"))?;
    fs::write(report_json, report_str).map_err(|e| format!("write {report_json}: {e}"))?;
    Ok(())
}
