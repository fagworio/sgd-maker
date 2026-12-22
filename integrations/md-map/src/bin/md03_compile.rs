use sgd_maker_md_gfx::{MdPalette, rgb_to_md_bgr9};
use sgd_maker_md_map::{
    ChipsetSpec, LOWER_PASSABILITY_COUNT, MapPortalSpec, MapSource, PASS_ABOVE, PASS_DOWN,
    PASS_LEFT, PASS_RIGHT, PASS_UP, PASS_WALL, TilesetInput, UPPER_PASSABILITY_COUNT, compile_maps,
    emit_sgdk_maps_header, evaluate_map_budget,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

fn build_synthetic_palettes() -> (MdPalette, MdPalette) {
    // 0: transparent, 1..15: grass, water, dirt, stone, gold, canopy, wood
    let mut map_colors = [0u16; 16];
    let rgb = [
        (0, 0, 0),       // 0 transparent
        (32, 112, 48),   // 1 dark grass
        (64, 160, 64),   // 2 mid grass
        (112, 208, 96),  // 3 light grass
        (16, 64, 160),   // 4 deep water
        (48, 128, 224),  // 5 mid water
        (160, 224, 255), // 6 water highlight
        (128, 88, 48),   // 7 dark dirt/wood
        (176, 128, 72),  // 8 mid dirt/wood
        (216, 176, 112), // 9 light dirt/wood
        (80, 88, 104),   // 10 dark stone
        (136, 144, 160), // 11 mid stone
        (192, 200, 216), // 12 light stone
        (224, 176, 32),  // 13 gold portal
        (255, 240, 128), // 14 bright gold
        (24, 80, 32),    // 15 deep canopy shadow
    ];
    for (i, &(r, g, b)) in rgb.iter().enumerate() {
        map_colors[i] = rgb_to_md_bgr9(r, g, b);
    }

    let mut spr_colors = [0u16; 16];
    let srgb = [
        (0, 0, 0),       // 0 transparent
        (24, 24, 32),    // 1 outline
        (240, 216, 184), // 2 skin
        (224, 48, 48),   // 3 red tunic
        (160, 24, 24),   // 4 dark tunic
        (240, 208, 64),  // 5 hair/trim
        (64, 96, 224),   // 6 boots/accents
        (255, 255, 255), // 7 eye white
    ];
    for (i, &(r, g, b)) in srgb.iter().enumerate() {
        spr_colors[i] = rgb_to_md_bgr9(r, g, b);
    }

    (
        MdPalette {
            colors: map_colors,
            used_colors: 16,
        },
        MdPalette {
            colors: spr_colors,
            used_colors: 8,
        },
    )
}

fn fill_metatile(
    sheet: &mut [u8],
    sheet_w: usize,
    meta_idx: usize,
    mut f: impl FnMut(usize, usize) -> u8,
) {
    let mx = meta_idx * 16;
    for y in 0..16 {
        for x in 0..16 {
            sheet[y * sheet_w + mx + x] = f(x, y);
        }
    }
}

fn build_synthetic_tilesets() -> (Vec<u8>, Vec<u8>, BTreeMap<u8, Vec<u8>>) {
    // Lower sheet: 5 metatiles = 80x16
    let lw = 80usize;
    let mut lower = vec![1u8; lw * 16];
    // 0 (5000): Grass
    fill_metatile(&mut lower, lw, 0, |x, y| {
        if (x + y) % 5 == 0 {
            3
        } else if (x * 3 + y) % 4 == 0 {
            1
        } else {
            2
        }
    });
    // 1 (5001): Water
    fill_metatile(&mut lower, lw, 1, |x, y| {
        if y % 4 == 1 && (x + y) % 6 < 3 {
            6
        } else if (x + y) % 3 == 0 {
            4
        } else {
            5
        }
    });
    // 2 (5002): Dirt/Stone Floor
    fill_metatile(&mut lower, lw, 2, |x, y| {
        if x == 0 || y == 0 {
            7
        } else if (x + y) % 7 == 0 {
            9
        } else {
            8
        }
    });
    // 3 (5003): Solid Wall
    fill_metatile(&mut lower, lw, 3, |x, y| {
        if y == 0 || y == 15 || x == 0 || x == 15 || y == 8 {
            10
        } else if y < 8 {
            12
        } else {
            11
        }
    });
    // 4 (5004): Gold Portal Pad
    fill_metatile(&mut lower, lw, 4, |x, y| {
        let dx = x.abs_diff(7);
        let dy = y.abs_diff(7);
        if dx <= 2 && dy <= 2 {
            14
        } else if dx <= 5 && dy <= 5 {
            13
        } else {
            10
        }
    });

    // Upper sheet: 4 metatiles = 64x16
    let uw = 64usize;
    let mut upper = vec![0u8; uw * 16];
    // 0 (10000): Transparent
    // 1 (10001): Blocking Pillar
    fill_metatile(&mut upper, uw, 1, |x, y| {
        if !(2..=13).contains(&x) || !(2..=13).contains(&y) {
            0
        } else if x == 2 || x == 13 || y == 2 || y == 13 {
            10
        } else {
            12
        }
    });
    // 2 (10002): Canopy (PASS_ABOVE, renders above player, transparent corners)
    fill_metatile(&mut upper, uw, 2, |x, y| {
        let dx = x.abs_diff(7);
        let dy = y.abs_diff(7);
        if dx + dy > 9 {
            0
        } else if dx + dy > 6 {
            15
        } else if (x + y) % 3 == 0 {
            3
        } else {
            2
        }
    });
    // 3 (10003): Wooden Bridge (allows walking over water)
    fill_metatile(&mut upper, uw, 3, |x, y| {
        if y <= 1 || y >= 14 || x % 4 == 0 {
            7
        } else {
            9
        }
    });

    // Autotile block 0 (48x64): grassy border path
    let mut autotile0 = vec![2u8; 48 * 64];
    for y in 0..64 {
        for x in 0..48 {
            if x % 16 == 0 || y % 16 == 0 {
                autotile0[y * 48 + x] = 1;
            } else if (x + y) % 5 == 0 {
                autotile0[y * 48 + x] = 3;
            }
        }
    }
    let mut autotiles = BTreeMap::new();
    autotiles.insert(0u8, autotile0);

    (lower, upper, autotiles)
}

fn build_hero_sprite() -> [[u8; 32]; 4] {
    let mut px = [0u8; 16 * 16];
    for y in 1..15 {
        for x in 3..13 {
            let color = if y == 1 || y == 14 || x == 3 || x == 12 {
                1 // outline
            } else if y <= 4 {
                5 // gold hair
            } else if y <= 7 {
                if (x == 5 || x == 10) && y == 6 { 1 } else { 2 } // face + eyes
            } else if y <= 11 {
                3 // red tunic
            } else {
                6 // blue boots
            };
            px[y * 16 + x] = color;
        }
    }
    let mut tiles = [[0u8; 32]; 4];
    // Mega Drive VDP 2x2 sprites expect column-major tile order: TL, BL, TR, BR
    for (ti, (ox, oy)) in [(0, 0), (0, 8), (8, 0), (8, 8)].into_iter().enumerate() {
        for py in 0..8 {
            for b in 0..4 {
                let l = px[(oy + py) * 16 + ox + b * 2];
                let r = px[(oy + py) * 16 + ox + b * 2 + 1];
                tiles[ti][py * 4 + b] = (l << 4) | r;
            }
        }
    }
    tiles
}

fn build_demo_chipset() -> ChipsetSpec {
    let mut lower_masks = vec![0x0f; LOWER_PASSABILITY_COUNT];
    lower_masks[18 + 1] = 0x00; // 5001 Water -> blocked
    lower_masks[18 + 3] = 0x00; // 5003 Wall -> blocked
    lower_masks[6] = PASS_WALL; // autotile block 0 -> wall opening on 20..23

    let mut upper_masks = vec![0x1f; UPPER_PASSABILITY_COUNT];
    upper_masks[1] = 0x00; // 10001 Pillar -> blocked
    upper_masks[2] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP; // 10002 Canopy
    upper_masks[3] = PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP; // 10003 Bridge (PASS_ABOVE=0)

    ChipsetSpec {
        id: 1,
        name: "MD03 Demo ChipSet".to_owned(),
        chipset_name: "synthetic_md03".to_owned(),
        lower_masks,
        upper_masks,
    }
}

fn build_demo_maps() -> (MapSource, MapSource) {
    // Map 1: 24x16 metatiles (48x32 physical 8x8 tiles = 384x256 px -> scrolls on 320x224)
    let w1 = 24usize;
    let h1 = 16usize;
    let mut l1 = vec![5000u32; w1 * h1];
    let mut u1 = vec![10000u32; w1 * h1];

    // Border walls
    for x in 0..w1 {
        l1[x] = 5003;
        l1[(h1 - 1) * w1 + x] = 5003;
    }
    for y in 0..h1 {
        l1[y * w1] = 5003;
        l1[y * w1 + (w1 - 1)] = 5003;
    }
    // Dirt road across map and down to portal at (18, 12)
    for x in 2..=18 {
        l1[5 * w1 + x] = 5002;
    }
    for y in 5..=12 {
        l1[y * w1 + 18] = 5002;
    }
    // Lake blocking x=4..6, y=4..8, except bridge at y=4 (5001 + 10003) and water obstacle right next to spawn (4, 5)
    for y in 4..=8 {
        for x in 4..=6 {
            l1[y * w1 + x] = 5001;
        }
    }
    // Wait: keep (4, 5) as water obstacle so moving Right from (3, 5) is blocked,
    // and place bridge on y=4, x=4..6 + path around y=3!
    for x in 3..=7 {
        l1[3 * w1 + x] = 5002;
    }
    for x in 4..=6 {
        u1[4 * w1 + x] = 10003; // bridge over water!
    }
    // High-priority canopy arches over the road at (9,5) and (13,5)
    u1[5 * w1 + 9] = 10002;
    u1[5 * w1 + 13] = 10002;
    // Autotile plaza around (11..14, 9..11)
    l1[9 * w1 + 11] = 4021;
    l1[9 * w1 + 12] = 4021;
    // Portal to Map 2 at (18, 12)
    l1[12 * w1 + 18] = 5004;

    let map1 = MapSource {
        id: 1,
        name: "Meadow Crossing".to_owned(),
        width: w1 as u32,
        height: h1 as u32,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: l1,
        upper_layer: u1,
    };

    // Map 2: 20x15 metatiles (320x240 px -> vertical scroll 240 > 224)
    let w2 = 20usize;
    let h2 = 15usize;
    let mut l2 = vec![5002u32; w2 * h2];
    let mut u2 = vec![10000u32; w2 * h2];
    for x in 0..w2 {
        l2[x] = 5003;
        l2[(h2 - 1) * w2 + x] = 5003;
    }
    for y in 0..h2 {
        l2[y * w2] = 5003;
        l2[y * w2 + (w2 - 1)] = 5003;
    }
    // Pillars in Map 2
    u2[4 * w2 + 7] = 10001;
    u2[4 * w2 + 12] = 10001;
    u2[10 * w2 + 7] = 10001;
    u2[10 * w2 + 12] = 10001;
    // High canopy center
    u2[7 * w2 + 10] = 10002;
    // Return portal at (2, 7)
    l2[7 * w2 + 2] = 5004;

    let map2 = MapSource {
        id: 2,
        name: "Stone Sanctum".to_owned(),
        width: w2 as u32,
        height: h2 as u32,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: l2,
        upper_layer: u2,
    };

    (map1, map2)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        return Err("Usage: md03_compile <out_header.h> <out_report.json>".to_owned());
    }
    let header_path = PathBuf::from(&args[1]);
    let report_path = PathBuf::from(&args[2]);

    let (map_pal, spr_pal) = build_synthetic_palettes();
    let (lower_sheet, upper_sheet, autotiles) = build_synthetic_tilesets();
    let hero_tiles = build_hero_sprite();
    let chipset = build_demo_chipset();
    let mut chipsets = BTreeMap::new();
    chipsets.insert(1, chipset);
    let (map1, map2) = build_demo_maps();

    let compiled = compile_maps(
        &[&map1, &map2],
        &chipsets,
        &TilesetInput {
            lower_sheet_width: 80,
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

    let budget = evaluate_map_budget(&compiled, 4);
    let portals = [
        MapPortalSpec {
            from_map_index: 0,
            trigger_x: 18,
            trigger_y: 12,
            target_map_index: 1,
            spawn_x: 4,
            spawn_y: 7,
        },
        MapPortalSpec {
            from_map_index: 1,
            trigger_x: 2,
            trigger_y: 7,
            target_map_index: 0,
            spawn_x: 17,
            spawn_y: 12,
        },
    ];

    let header = emit_sgdk_maps_header(&compiled, &map_pal, &spr_pal, &hero_tiles, &portals);
    if let Some(p) = header_path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    if let Some(p) = report_path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(&header_path, header).map_err(|e| e.to_string())?;
    let report_json = serde_json::to_string_pretty(&budget).map_err(|e| e.to_string())?;
    fs::write(&report_path, report_json).map_err(|e| e.to_string())?;

    Ok(())
}
