pub mod budget;
pub mod codegen;
pub mod inventory;
pub mod palette;
pub mod scene_palette;
pub mod tiles;

pub use budget::{VRAM_BUDGET_BYTES, VramBudgetReport, evaluate_vram_budget};
pub use codegen::emit_sgdk_c_header;
pub use inventory::{
    AssetResolutionStatus, DecodedRgbaImage, GraphicAssetEntry, GraphicCategory, GraphicInventory,
    build_graphic_inventory, load_png_rgba,
};
pub use palette::{
    COLORS_PER_PALETTE, GfxDiagnostic, MAX_PALETTES, MdPalette, PaletteCompileResult,
    QuantizedImage, USABLE_COLORS_PER_PALETTE, compile_palettes, rgb_to_md_bgr9,
};
pub use scene_palette::{
    PlannedTilePaletteV1, SCENE_PALETTE_PLAN_SCHEMA, SCENE_PALETTE_REQUEST_SCHEMA,
    ScenePalettePlanV1, ScenePaletteRequestV1, TilePaletteRequestV1, plan_scene_palettes,
};
pub use tiles::{
    BYTES_PER_TILE_4BPP, DeduplicatedTiles, RM2K3_TILE_SIZE, TILE_SIZE, Tile8x8, TileRef,
    deduplicate_tiles_with_flips, slice_16x16_to_8x8,
};

#[cfg(test)]
mod tests {
    use super::*;
    use sgd_maker_md_ir::load_ir_from_project;
    use std::path::PathBuf;

    #[test]
    fn pal02_scene_planner_assigns_banks_per_tile_deterministically() {
        let request = ScenePaletteRequestV1 {
            schema: SCENE_PALETTE_REQUEST_SCHEMA.to_string(),
            scene_id: "scene-a".to_string(),
            tiles: vec![
                TilePaletteRequestV1 { tile_id: 2, opaque_bgr9: (1..=8).collect(), has_transparency: true, allowed_banks: 0b1111, priority: 1 },
                TilePaletteRequestV1 { tile_id: 1, opaque_bgr9: (9..=15).collect(), has_transparency: false, allowed_banks: 0b1111, priority: 2 },
            ],
        };
        let plan = plan_scene_palettes(&request);
        assert_eq!(plan.schema, SCENE_PALETTE_PLAN_SCHEMA);
        assert_eq!(plan.tiles.len(), 2);
        assert_eq!(plan.tiles[0].bank, plan.tiles[1].bank);
        assert!(plan.tiles.iter().all(|tile| tile.color_indices.iter().all(|(_, index)| *index > 0)));
        assert_eq!(plan, plan_scene_palettes(&request));
    }

    #[test]
    fn pal02_scene_planner_reports_unsatisfied_bank_and_color_constraints() {
        let request = ScenePaletteRequestV1 {
            schema: SCENE_PALETTE_REQUEST_SCHEMA.to_string(),
            scene_id: "scene-overflow".to_string(),
            tiles: vec![
                TilePaletteRequestV1 { tile_id: 7, opaque_bgr9: (1..=16).collect(), has_transparency: false, allowed_banks: 1, priority: 0 },
                TilePaletteRequestV1 { tile_id: 8, opaque_bgr9: (17..=31).collect(), has_transparency: false, allowed_banks: 1, priority: 0 },
                TilePaletteRequestV1 { tile_id: 9, opaque_bgr9: vec![32], has_transparency: false, allowed_banks: 1, priority: 0 },
            ],
        };
        let plan = plan_scene_palettes(&request);
        assert_eq!(plan.tiles.len(), 1);
        assert!(plan.diagnostics.iter().any(|item| item.starts_with("tile_color_overflow:7:")));
        assert!(plan.diagnostics.iter().any(|item| item == "tile_bank_conflict:9"));
    }

    #[test]
    fn pal02_scene_planner_fails_closed_on_unknown_request_schema() {
        let request = ScenePaletteRequestV1 {
            schema: "future.unsupported".to_string(),
            scene_id: "scene-a".to_string(),
            tiles: vec![TilePaletteRequestV1 {
                tile_id: 1,
                opaque_bgr9: vec![0],
                has_transparency: false,
                allowed_banks: 0b1111,
                priority: 0,
            }],
        };
        let plan = plan_scene_palettes(&request);
        assert!(plan.tiles.is_empty());
        assert_eq!(plan.palettes.len(), MAX_PALETTES);
        assert_eq!(plan.diagnostics, vec!["unsupported_request_schema:future.unsupported"]);
    }

    #[test]
    fn md02_04_graphic_inventory_resolves_synthetic_and_reports_missing() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ci/minimal-lcf")
            .canonicalize()
            .expect("minimal-lcf fixture");
        let ir = load_ir_from_project(&fixture).expect("load IR");
        let inv = build_graphic_inventory(&fixture, &ir.document).expect("inventory");
        assert!(inv.entries.iter().any(|e| e.name == "Actor1"));
        assert_eq!(inv.entries.len(), inv.resolved_count + inv.missing_count);
    }

    #[test]
    fn md02_05_palette_conversion_is_deterministic_and_reports_overflow() {
        // 16 distinct opaque colors -> 15 usable + 1 overflow diagnostic
        let mut rgba = Vec::new();
        for i in 0..16u8 {
            let r = (i % 8) * 32;
            let g = (i / 8) * 32;
            rgba.extend_from_slice(&[r, g, 0, 255]);
        }
        let res_a = compile_palettes(&[("test_16_colors", 4, 4, &rgba)]);
        let res_b = compile_palettes(&[("test_16_colors", 4, 4, &rgba)]);
        assert_eq!(res_a.palettes, res_b.palettes);
        assert_eq!(res_a.images[0].indices, res_b.images[0].indices);
        assert_eq!(res_a.palettes[0].colors[0], 0x0000);
        assert!(
            res_a
                .diagnostics
                .iter()
                .any(|d| d.code == "gfx_palette_color_overflow")
        );

        // 5 assets -> triggers gfx_palette_slot_overflow
        let small = [255u8, 0, 0, 255];
        let res5 = compile_palettes(&[
            ("a", 1, 1, &small),
            ("b", 1, 1, &small),
            ("c", 1, 1, &small),
            ("d", 1, 1, &small),
            ("e", 1, 1, &small),
        ]);
        assert_eq!(res5.palettes.len(), 4);
        assert!(
            res5.diagnostics
                .iter()
                .any(|d| d.code == "gfx_palette_slot_overflow")
        );
    }

    #[test]
    fn md02_06_and_07_slice_16x16_and_dedup_with_flips() {
        // 32x16 image (two 16x16 metatiles -> 8 sub-tiles of 8x8):
        // Metatile 1 is a mirrored pattern so its right 8x8 sub-tiles are H-flips of its left 8x8 sub-tiles,
        // and Metatile 2 is an exact copy of Metatile 1.
        let mut indices = vec![0u8; 32 * 16];
        for y in 0..16 {
            for x in 0..8 {
                let val = ((x + y + (y / 8) * 5) % 7 + 1) as u8;
                // Metatile 0: left half (0..8), right half mirrored (15 - x)
                indices[y * 32 + x] = val;
                indices[y * 32 + (15 - x)] = val;
                // Metatile 1: exact copy shifted by +16
                indices[y * 32 + 16 + x] = val;
                indices[y * 32 + 16 + (15 - x)] = val;
            }
        }
        let subtiles = slice_16x16_to_8x8(32, 16, &indices).expect("slice 32x16");
        assert_eq!(subtiles.len(), 8);
        for t in &subtiles {
            assert_eq!(t.bytes.len(), BYTES_PER_TILE_4BPP);
        }
        let tagged: Vec<(Tile8x8, u8)> = subtiles.into_iter().map(|t| (t, 0)).collect();
        let dedup = deduplicate_tiles_with_flips(&tagged);
        assert_eq!(dedup.total_input_tiles, 8);
        assert_eq!(dedup.unique_tiles_count, 2);
        assert!(dedup.reused_h_flip >= 2);
        assert!(dedup.reused_exact >= 2);
    }

    #[test]
    fn md02_08_vram_budget_diagnostics_are_separate_and_exact() {
        let ok = evaluate_vram_budget(100, 2, 400);
        assert!(ok.within_budget);
        assert_eq!(ok.tile_vram_bytes, 3200);
        assert_eq!(ok.saved_vram_bytes, 9600);
        assert!(ok.diagnostics.is_empty());

        let over = evaluate_vram_budget(2049, 5, 2049);
        assert!(!over.within_budget);
        assert!(
            over.diagnostics
                .iter()
                .any(|d| d.code == "gfx_vram_budget_exceeded")
        );
        assert!(
            over.diagnostics
                .iter()
                .any(|d| d.code == "gfx_palette_budget_exceeded")
        );
    }

    #[test]
    fn md02_09_codegen_emits_deterministic_sgdk_header() {
        let pal = MdPalette {
            colors: [
                0x0000, 0x0EEE, 0x0600, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            used_colors: 3,
        };
        let tile = Tile8x8 {
            bytes: [0x12; BYTES_PER_TILE_4BPP],
        };
        let dedup = deduplicate_tiles_with_flips(&[(tile, 0)]);
        let header = emit_sgdk_c_header(&[pal], &dedup, 1, 1);
        assert!(header.contains("#define MD02_TILE_COUNT 1u"));
        assert!(header.contains("0x12121212UL"));
        assert!(header.contains("0x0EEE"));
    }

    #[test]
    fn md02_palette_bank_is_preserved_per_tile_across_deduplication() {
        let tile = Tile8x8 {
            bytes: [0x12; BYTES_PER_TILE_4BPP],
        };
        let tagged = vec![(tile.clone(), 0), (tile.clone(), 1), (tile.clone(), 2), (tile, 3)];
        let dedup = deduplicate_tiles_with_flips(&tagged);

        assert_eq!(dedup.unique_tiles_count, 1);
        assert_eq!(
            dedup.tile_refs.iter().map(|tile| tile.palette_index).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert!(dedup.tile_refs.iter().all(|tile| tile.tile_index == 0));
    }
}
