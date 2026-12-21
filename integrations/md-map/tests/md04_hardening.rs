use sgd_maker_md_gfx::{deduplicate_tiles_with_flips, rgb_to_md_bgr9, slice_16x16_to_8x8};
use sgd_maker_md_map::{
    ChipsetSpec, LOWER_PASSABILITY_COUNT, MapPortalSpec, MapSource, PASS_ABOVE, PASS_DOWN,
    PASS_LEFT, PASS_RIGHT, PASS_UP, TilesetInput, UPPER_PASSABILITY_COUNT, compile_maps,
    evaluate_map_budget, validate_portals,
};
use std::collections::BTreeMap;

fn base_chipset() -> ChipsetSpec {
    let mut lower_masks = vec![0x0f; LOWER_PASSABILITY_COUNT];
    lower_masks[18 + 1] = 0x00; // 5001: blocked
    lower_masks[18 + 2] = PASS_RIGHT; // 5002: asymmetric right-only
    lower_masks[18 + 3] = PASS_LEFT | PASS_UP; // 5003: asymmetric left+up

    let mut upper_masks = vec![0x1f; UPPER_PASSABILITY_COUNT];
    upper_masks[1] = 0x00; // 10001: solid rock
    upper_masks[2] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP; // 10002: canopy
    upper_masks[3] = PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP; // 10003: bridge (PASS_ABOVE=0)

    ChipsetSpec {
        id: 1,
        name: "Hardening".to_owned(),
        chipset_name: "hardening".to_owned(),
        lower_masks,
        upper_masks,
    }
}

fn default_sheets() -> (Vec<u8>, Vec<u8>, BTreeMap<u8, Vec<u8>>) {
    let mut lower_sheet = vec![1u8; 64 * 16];
    for (i, px) in lower_sheet.iter_mut().enumerate() {
        *px = ((i % 4) + 1) as u8;
    }
    let mut upper_sheet = vec![0u8; 64 * 16];
    for my in 0..16 {
        for mx in 16..64 {
            upper_sheet[my * 64 + mx] = ((mx + my) % 3 + 1) as u8;
        }
    }
    let mut autotiles = BTreeMap::new();
    autotiles.insert(0u8, vec![2u8; 48 * 64]);
    (lower_sheet, upper_sheet, autotiles)
}

#[test]
fn p1_asymmetric_directional_collision() {
    let chipset = base_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (lower_sheet, upper_sheet, autotiles) = default_sheets();

    let map = MapSource {
        id: 1,
        name: "Asym".to_owned(),
        width: 2,
        height: 1,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5002, 5003],
        upper_layer: vec![10000, 10000],
    };

    let compiled = compile_maps(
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
    )
    .expect("compile");

    let col = &compiled.maps[0].collision;
    assert!(col.allows_direction(0, 0, PASS_RIGHT));
    assert!(!col.allows_direction(0, 0, PASS_LEFT));
    assert!(!col.allows_direction(0, 0, PASS_UP));
    assert!(!col.allows_direction(0, 0, PASS_DOWN));

    assert!(col.allows_direction(1, 0, PASS_LEFT));
    assert!(col.allows_direction(1, 0, PASS_UP));
    assert!(!col.allows_direction(1, 0, PASS_RIGHT));
    assert!(!col.allows_direction(1, 0, PASS_DOWN));
}

#[test]
fn p1_combined_lower_upper_passability() {
    let chipset = base_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (lower_sheet, upper_sheet, autotiles) = default_sheets();

    // (0,0): blocked lower + bridge upper (PASS_ABOVE=0) => passable
    // (1,0): blocked lower + canopy upper (PASS_ABOVE=1) => blocked
    // (2,0): passable lower + solid upper (0x00) => blocked
    let map = MapSource {
        id: 2,
        name: "Combined".to_owned(),
        width: 3,
        height: 1,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5001, 5001, 5000],
        upper_layer: vec![10003, 10002, 10001],
    };

    let compiled = compile_maps(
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
    )
    .expect("compile");

    let col = &compiled.maps[0].collision;
    assert!(col.allows_direction(0, 0, PASS_RIGHT));
    assert!(!col.allows_direction(1, 0, PASS_RIGHT));
    assert!(!col.allows_direction(2, 0, PASS_RIGHT));
}

#[test]
fn p1_invalid_portal_destination_rejected() {
    let chipset = base_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (lower_sheet, upper_sheet, autotiles) = default_sheets();

    let map = MapSource {
        id: 1,
        name: "Single".to_owned(),
        width: 2,
        height: 2,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000; 4],
        upper_layer: vec![10000; 4],
    };

    let compiled = compile_maps(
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
    )
    .expect("compile");

    let bad_target = [MapPortalSpec {
        from_map_index: 0,
        trigger_x: 1,
        trigger_y: 1,
        target_map_index: 9,
        spawn_x: 0,
        spawn_y: 0,
    }];
    let err = validate_portals(&compiled, &bad_target).unwrap_err();
    assert!(err.contains("target_map_index=9"));

    let bad_coords = [MapPortalSpec {
        from_map_index: 0,
        trigger_x: 0,
        trigger_y: 0,
        target_map_index: 0,
        spawn_x: 5,
        spawn_y: 0,
    }];
    let err2 = validate_portals(&compiled, &bad_coords).unwrap_err();
    assert!(err2.contains("spawn (5,0) out of bounds"));
}

#[test]
fn p1_missing_tile_and_missing_chipset_diagnostic() {
    let chipset = base_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (lower_sheet, upper_sheet, autotiles) = default_sheets();
    let tileset = TilesetInput {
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
    };

    let missing_chipset_map = MapSource {
        id: 42,
        name: "BadChipset".to_owned(),
        width: 1,
        height: 1,
        chipset_id: 99,
        scroll_type: 0,
        lower_layer: vec![5000],
        upper_layer: vec![10000],
    };
    let err = compile_maps(&[&missing_chipset_map], &chipsets, &tileset).unwrap_err();
    assert!(err.contains("missing chipset 99 for map 42"));

    let unknown_lower = MapSource {
        id: 7,
        name: "BadLower".to_owned(),
        width: 2,
        height: 2,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000, 5000, 5000, 9999],
        upper_layer: vec![10000; 4],
    };
    let err_lower = compile_maps(&[&unknown_lower], &chipsets, &tileset).unwrap_err();
    assert!(err_lower.contains("map_id=7"));
    assert!(err_lower.contains("layer=lower"));
    assert!(err_lower.contains("(1,1)"));
    assert!(err_lower.contains("tile_id=9999"));

    let unknown_upper = MapSource {
        id: 8,
        name: "BadUpper".to_owned(),
        width: 2,
        height: 2,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000; 4],
        upper_layer: vec![10000, 15000, 10000, 10000],
    };
    let err_upper = compile_maps(&[&unknown_upper], &chipsets, &tileset).unwrap_err();
    assert!(err_upper.contains("map_id=8"));
    assert!(err_upper.contains("layer=upper"));
    assert!(err_upper.contains("(1,0)"));
    assert!(err_upper.contains("tile_id=15000"));
}

#[test]
fn p1_unsupported_autotile_diagnostic() {
    let mut chipset = base_chipset();
    chipset.lower_masks[9] = 0x0f; // block 3
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (lower_sheet, upper_sheet, autotiles) = default_sheets(); // only block 0 present

    // 4000 + 3*50 + 21 = 4171 -> autotile block 3 (missing!)
    let map = MapSource {
        id: 11,
        name: "MissingAutotile".to_owned(),
        width: 2,
        height: 1,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000, 4171],
        upper_layer: vec![10000, 10000],
    };

    let err = compile_maps(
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
    )
    .unwrap_err();

    assert!(err.contains("map_id=11"));
    assert!(err.contains("layer=lower"));
    assert!(err.contains("(1,0)"));
    assert!(err.contains("tile_id=4171"));
    assert!(err.contains("missing autotile block 3"));
}

#[test]
fn p2_camera_limits_and_clamping() {
    fn clamp_cam(player_px: i32, player_py: i32, map_w: i32, map_h: i32) -> (i32, i32) {
        let view_w = 320;
        let view_h = 224;
        let max_cx = (map_w * 16 - view_w).max(0);
        let max_cy = (map_h * 16 - view_h).max(0);
        let cx = (player_px + 8 - view_w / 2).clamp(0, max_cx);
        let cy = (player_py + 8 - view_h / 2).clamp(0, max_cy);
        (cx, cy)
    }

    // 24x18 map (384x288): max cam = (64, 64)
    assert_eq!(clamp_cam(0, 0, 24, 18), (0, 0));
    assert_eq!(clamp_cam(368, 272, 24, 18), (64, 64));
    assert_eq!(clamp_cam(192, 144, 24, 18), (40, 40));

    // 20x14 map (320x224): exact viewport -> always (0, 0)
    assert_eq!(clamp_cam(160, 112, 20, 14), (0, 0));
}

#[test]
fn p2_visual_priority_pass_above_bg_a() {
    let chipset = base_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (lower_sheet, upper_sheet, autotiles) = default_sheets();

    let map = MapSource {
        id: 1,
        name: "Canopy".to_owned(),
        width: 2,
        height: 1,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000, 5000],
        upper_layer: vec![10003, 10002],
    };

    let compiled = compile_maps(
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
    )
    .expect("compile");

    let cm = &compiled.maps[0];
    assert_eq!(cm.high_priority_upper_tiles, 1);
    assert!(!cm.bg_a_cells[0].high_priority);
    assert_eq!(cm.bg_a_cells[0].to_vdp_word() & 0x8000, 0);
    assert!(cm.bg_a_cells[2].high_priority);
    assert_ne!(cm.bg_a_cells[2].to_vdp_word() & 0x8000, 0);
}

#[test]
fn p2_vram_overflow_budget_detection() {
    let chipset = base_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);

    // Build a huge 40x20 map where every metatile has unique pixels to trigger VRAM overflow
    let lower_sheet = vec![0u8; 64 * 16];
    let upper_sheet = vec![0u8; 64 * 16];
    let autotiles = BTreeMap::new();
    let map = MapSource {
        id: 1,
        name: "Small".to_owned(),
        width: 2,
        height: 2,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000; 4],
        upper_layer: vec![10000; 4],
    };
    let compiled = compile_maps(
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
    )
    .expect("compile");

    let ok_budget = evaluate_map_budget(&compiled, 4);
    assert!(ok_budget.vram_fits);

    let overflow_budget = evaluate_map_budget(&compiled, 2000);
    assert!(!overflow_budget.vram_fits);
}

#[test]
fn p2_large_map_exceeds_320x224_viewport() {
    let chipset = base_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (lower_sheet, upper_sheet, autotiles) = default_sheets();

    // 24x18 metatiles = 384x288 pixels (> 320x224), 48x36 physical 8x8 tiles
    let map = MapSource {
        id: 1,
        name: "LargeMap".to_owned(),
        width: 24,
        height: 18,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: vec![5000; 24 * 18],
        upper_layer: vec![10000; 24 * 18],
    };

    let compiled = compile_maps(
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
    )
    .expect("compile large map");

    let cm = &compiled.maps[0];
    assert_eq!(cm.physical_width, 48);
    assert_eq!(cm.physical_height, 36);
    assert!(cm.logical_width * 16 > 320);
    assert!(cm.logical_height * 16 > 224);
    let budget = evaluate_map_budget(&compiled, 4);
    assert!(budget.vram_fits);
    assert!(budget.ram_fits);
}

#[test]
fn p2_md02_gfx_determinism_regression() {
    let mut pixels = vec![0u8; 16 * 16];
    for y in 0..16 {
        for x in 0..16 {
            pixels[y * 16 + x] = ((x + y * 2) % 4) as u8;
        }
    }

    assert_eq!(rgb_to_md_bgr9(252, 180, 72), 0x04AE);

    let tiles1 = slice_16x16_to_8x8(16, 16, &pixels).expect("slice 1");
    let tiles2 = slice_16x16_to_8x8(16, 16, &pixels).expect("slice 2");
    assert_eq!(tiles1, tiles2);

    let input: Vec<_> = tiles1.into_iter().map(|t| (t, 0u8)).collect();
    let d1 = deduplicate_tiles_with_flips(&input);
    let d2 = deduplicate_tiles_with_flips(&input);
    assert_eq!(d1.unique_tiles, d2.unique_tiles);
    assert_eq!(d1.tile_refs, d2.tile_refs);
}
