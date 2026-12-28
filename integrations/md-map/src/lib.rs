pub mod audit;
pub mod autotile;
pub mod budget;
pub mod codegen;
pub mod collision;
pub mod compiler;

pub use audit::{
    ChipsetSpec, LOWER_PASSABILITY_COUNT, LowerTileKind, MapSource, PASS_ABOVE, PASS_DOWN,
    PASS_LEFT, PASS_RIGHT, PASS_UP, PASS_WALL, ProjectMapAudit, UPPER_PASSABILITY_COUNT, UpperTile,
    audit_project_maps_readonly, decode_lower_tile, decode_upper_tile, parse_ldb_chipsets,
    parse_lmu_map,
};
pub use autotile::{resolve_autotile_quadrants, resolve_water_quadrants};
pub use budget::{
    MapBudgetReport, RAM_BUDGET_BYTES, VBLANK_DMA_BUDGET_BYTES, VDP_PLANES_NAMETABLE_BYTES,
    evaluate_map_budget,
};
pub use codegen::{MapPortalSpec, emit_sgdk_maps_header, validate_portals};
pub use collision::{CollisionMatrix, build_collision_matrix};
pub use compiler::{
    CompiledMap, CompiledMapSet, MapCellTileTrace, PaletteTileSource, TilesetInput, VdpCell,
    compile_maps, trace_map_cells,
};

#[cfg(test)]
mod tests {
    use super::*;
    use sgd_maker_md_gfx::{MdPalette, rgb_to_md_bgr9};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn sample_chipset() -> ChipsetSpec {
        let mut lower_masks = vec![0x0f; LOWER_PASSABILITY_COUNT];
        // lower static index 1 (tile 5001) -> blocked (0x00, e.g. water/wall)
        lower_masks[18 + 1] = 0x00;
        // autotile block 0 (index 6) -> wall with opening (PASS_WALL)
        lower_masks[6] = PASS_WALL;

        let mut upper_masks = vec![0x1f; UPPER_PASSABILITY_COUNT];
        // upper index 1 (tile 10001) -> opaque blocking rock without PASS_ABOVE (0x00)
        upper_masks[1] = 0x00;
        // upper index 2 (tile 10002) -> canopy with PASS_ABOVE + all directions (0x1f)
        upper_masks[2] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP;
        // upper index 3 (tile 10003) -> bridge/solid upper allowing walk without PASS_ABOVE (0x0f)
        upper_masks[3] = PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP;

        ChipsetSpec {
            id: 1,
            name: "Synthetic".to_owned(),
            chipset_name: "synthetic".to_owned(),
            lower_masks,
            upper_masks,
        }
    }

    #[test]
    fn md03_02_decodes_rm2k3_tile_ids_and_reads_minimal_lcf_readonly() {
        assert_eq!(
            decode_lower_tile(0),
            Some(LowerTileKind::Water {
                water_type: 0,
                deep_mask: 0,
                pattern: 0
            })
        );
        assert_eq!(
            decode_lower_tile(1078),
            Some(LowerTileKind::Water {
                water_type: 1,
                deep_mask: 1,
                pattern: 28
            })
        );
        assert_eq!(
            decode_lower_tile(3052),
            Some(LowerTileKind::Animated { block: 1, frame: 2 })
        );
        assert_eq!(
            decode_lower_tile(4021),
            Some(LowerTileKind::Autotile {
                block: 0,
                autotile_id: 21
            })
        );
        assert_eq!(
            decode_lower_tile(5005),
            Some(LowerTileKind::Static { index: 5 })
        );
        assert_eq!(
            decode_upper_tile(10002),
            Some(UpperTile {
                raw_id: 10002,
                index: 2
            })
        );

        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ci/minimal-lcf")
            .canonicalize()
            .expect("minimal-lcf");
        let audit = audit_project_maps_readonly(&fixture).expect("readonly audit");
        assert!(!audit.maps.is_empty());
        let map1 = audit.maps.get(&1).expect("Map0001");
        assert_eq!(map1.width, 20);
        assert_eq!(map1.height, 15);
    }

    #[test]
    fn md03_04_05_autotiles_collision_and_vdp_priorities_follow_chipset() {
        let chipset = sample_chipset();
        let mut chipsets = BTreeMap::new();
        chipsets.insert(1, chipset.clone());

        // 4x1 map:
        // (0,0): lower=5000 (passable), upper=10000 (empty/transparent) -> passable
        // (1,0): lower=5001 (water blocked), upper=10000 -> blocked
        // (2,0): lower=5001 (water blocked), upper=10003 (bridge, PASS_ABOVE=0) -> passable!
        // (3,0): lower=4021 (wall autotile opening 21), upper=10002 (canopy PASS_ABOVE=1) -> passable + high_priority=true!
        let map = MapSource {
            id: 1,
            name: "Test".to_owned(),
            width: 4,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000, 5001, 5001, 4021],
            upper_layer: vec![10000, 10000, 10003, 10002],
        };

        // 64x16 lower sheet (4 metatiles), 64x16 upper sheet (4 metatiles)
        let mut lower_sheet = vec![1u8; 64 * 16];
        for (i, px) in lower_sheet.iter_mut().enumerate() {
            *px = ((i % 4) + 1) as u8;
        }
        let mut upper_sheet = vec![0u8; 64 * 16];
        // Metatile 2 & 3 non-zero pixels
        for my in 0..16 {
            for mx in 32..64 {
                upper_sheet[my * 64 + mx] = 2;
            }
        }
        let mut autotiles = BTreeMap::new();
        autotiles.insert(0u8, vec![3u8; 48 * 64]);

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
        .expect("compile_maps");

        let cm = &compiled.maps[0];
        assert_eq!(cm.physical_width, 8);
        assert_eq!(cm.physical_height, 2);
        assert!(cm.collision.allows_direction(0, 0, PASS_RIGHT));
        assert!(!cm.collision.allows_direction(1, 0, PASS_RIGHT));
        assert!(cm.collision.allows_direction(2, 0, PASS_RIGHT));
        assert!(cm.collision.allows_direction(3, 0, PASS_UP));

        // Cell (3,0) upper tile (10002) marks all four 8x8 BG_A quadrants
        // high priority, matching its single 16x16 RM2K3 upper tile.
        let high_priority_quadrants = [6, 7, 14, 15];
        assert!(
            high_priority_quadrants
                .iter()
                .all(|&index| cm.bg_a_cells[index].high_priority)
        );
        assert_eq!(
            cm.bg_a_cells
                .iter()
                .filter(|cell| cell.high_priority)
                .count(),
            4
        );
        // Cell (2,0) upper tile (10003) has high_priority=false in BG_A
        assert!(!cm.bg_a_cells[2 * 2].high_priority);
        // Cell (0,0) upper tile (10000) is transparent empty
        assert_eq!(cm.bg_a_cells[0], VdpCell::EMPTY);

        // Pattern 46 is fully surrounded by other terrain and selects all four
        // outer corners; the plain center is pattern 0 (also used by 47–48).
        assert_eq!(resolve_autotile_quadrants(46), [12, 17, 42, 47]);
        assert_ne!(
            resolve_autotile_quadrants(0),
            resolve_autotile_quadrants(46)
        );

        let budget = evaluate_map_budget(&compiled, 4);
        assert!(budget.vram_fits);
        assert!(budget.ram_fits);
        assert!(budget.vblank_dma_fits);

        let pal = MdPalette {
            colors: [rgb_to_md_bgr9(0, 0, 0); 16],
            used_colors: 1,
        };
        let header = emit_sgdk_maps_header(&compiled, &pal, &pal, &[[0u8; 32]; 4], &[]);
        assert!(header.contains("MD03_MAPS_ASSETS_H"));
    }
}
