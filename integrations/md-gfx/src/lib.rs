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
    PaletteAssignmentPlanV3, PaletteAssetCategoryV1, PaletteAssetIdentityV1,
    PaletteAssetOriginV1, PaletteCandidateReportV3, PaletteCandidateSelectionV3,
    PaletteConstraintsV1, PaletteDiagnosticCodeV1, PaletteDiagnosticV1, PaletteTileIdentityV1,
    PaletteTileRegionV1, PlannedTilePaletteV1, PlannedTilePaletteV2, PlannedTilePaletteV3,
    SCENE_PALETTE_PLAN_SCHEMA, SCENE_PALETTE_PLAN_V2_SCHEMA, SCENE_PALETTE_PLAN_V3_SCHEMA,
    SCENE_PALETTE_REQUEST_SCHEMA, SCENE_PALETTE_REQUEST_V2_SCHEMA,
    SCENE_PALETTE_REQUEST_V3_SCHEMA, SceneGraphicGroupId, SceneGroupContinuityReport,
    SceneOklabMetrics, ScenePalettePlanV1, ScenePalettePlanV2, ScenePaletteRequestV1,
    ScenePaletteRequestV2, ScenePaletteRequestV3, SharedColorEntry, SharedColorRegistry,
    TilePaletteRequestV1, TilePaletteRequestV2, TilePaletteRequestV3, bgr9_to_oklab,
    build_shared_color_registry, evaluate_group_continuity, evaluate_oklab_error,
    graphic_group_for_identity, oklab_distance_sq, plan_scene_palettes,
    plan_scene_palettes_quantized, plan_scene_palettes_quantized_with_baseline,
    plan_scene_palettes_v3, plan_scene_palettes_v3_candidates, plan_scene_palettes_v3_with_baseline,
};
pub use palette::bgr9_weighted_distance_sq;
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
    fn pal02_quantized_scene_plan_assigns_each_tile_and_is_deterministic() {
        let request = ScenePaletteRequestV2 {
            schema: SCENE_PALETTE_REQUEST_V2_SCHEMA.to_string(),
            scene_id: "quantized-scene".to_string(),
            tiles: vec![
                TilePaletteRequestV2 {
                    tile_id: 2,
                    color_histogram: (1..=20).map(|color| (color, 3)).collect(),
                    has_transparency: true,
                    allowed_banks: 0b0011,
                    priority: 1,
                },
                TilePaletteRequestV2 {
                    tile_id: 1,
                    color_histogram: (40..=60).map(|color| (color, 2)).collect(),
                    has_transparency: false,
                    allowed_banks: 0b0011,
                    priority: 2,
                },
            ],
        };
        let plan = plan_scene_palettes_quantized(&request);
        assert_eq!(plan.schema, SCENE_PALETTE_PLAN_V2_SCHEMA);
        assert_eq!(plan.tiles.len(), 2);
        assert!(plan.tiles.iter().all(|tile| tile.bank < 2));
        assert!(plan.tiles.iter().all(|tile| tile.color_indices.iter().all(|(_, index)| *index > 0)));
        assert!(plan.tiles.iter().all(|tile| tile.output_colors <= USABLE_COLORS_PER_PALETTE));
        assert_eq!(plan, plan_scene_palettes_quantized(&request));
    }

    #[test]
    fn pal02_quantized_scene_plan_splits_distinct_tile_color_families_across_banks() {
        let red_family = (0..8u16).flat_map(|r| [
            ((r << 1), 8),
            ((1 << 5) | (r << 1), 8),
        ]).collect::<Vec<_>>();
        let blue_family = (0..8u16).flat_map(|b| [
            ((b << 9) | (5 << 5), 8),
            ((b << 9) | (6 << 5), 8),
        ]).collect::<Vec<_>>();
        let request = ScenePaletteRequestV2 {
            schema: SCENE_PALETTE_REQUEST_V2_SCHEMA.to_string(),
            scene_id: "two-families".to_string(),
            tiles: vec![
                TilePaletteRequestV2 { tile_id: 10, color_histogram: red_family.clone(), has_transparency: false, allowed_banks: 3, priority: 1 },
                TilePaletteRequestV2 { tile_id: 11, color_histogram: red_family, has_transparency: false, allowed_banks: 3, priority: 1 },
                TilePaletteRequestV2 { tile_id: 20, color_histogram: blue_family.clone(), has_transparency: false, allowed_banks: 3, priority: 1 },
                TilePaletteRequestV2 { tile_id: 21, color_histogram: blue_family, has_transparency: false, allowed_banks: 3, priority: 1 },
            ],
        };
        let plan = plan_scene_palettes_quantized(&request);
        assert_eq!(plan.tiles.len(), 4);
        assert_eq!(plan.tiles.iter().map(|tile| tile.bank).collect::<std::collections::BTreeSet<_>>().len(), 2);
        assert!(plan.tiles.iter().all(|tile| tile.weighted_distance > 0));
    }

    #[test]
    fn pal02_preserved_baseline_never_worsens_tiles_that_can_use_its_bank() {
        let colors = (0..8u16)
            .flat_map(|r| [(r << 1, 8), ((1 << 5) | (r << 1), 8)])
            .collect::<Vec<_>>();
        let mut baseline_colors = [0; COLORS_PER_PALETTE];
        for (index, (color, _)) in colors.iter().take(USABLE_COLORS_PER_PALETTE).enumerate() {
            baseline_colors[index + 1] = *color;
        }
        let baseline = MdPalette { colors: baseline_colors, used_colors: COLORS_PER_PALETTE };
        let request = ScenePaletteRequestV2 {
            schema: SCENE_PALETTE_REQUEST_V2_SCHEMA.to_string(),
            scene_id: "baseline-guard".to_string(),
            tiles: vec![TilePaletteRequestV2 {
                tile_id: 1,
                color_histogram: colors.clone(),
                has_transparency: true,
                allowed_banks: 0b0011,
                priority: 4,
            }],
        };
        let plan = plan_scene_palettes_quantized_with_baseline(&request, &baseline, 0);
        let assignment = &plan.tiles[0];
        let baseline_error = colors.iter().fold(0u64, |total, (color, count)| {
            let nearest = baseline
                .colors
                .iter()
                .enumerate()
                .skip(1)
                .map(|(index, candidate)| (index, bgr9_weighted_distance_sq(*color, *candidate)))
                .min_by_key(|(index, distance)| (*distance, *index))
                .unwrap()
                .1;
            total + nearest * u64::from(*count) * 4
        });
        assert!(assignment.weighted_distance <= baseline_error);
        assert_eq!(plan.palettes[0], baseline);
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

    #[test]
    fn pal02_v3_keeps_asset_tile_provenance_through_deterministic_planning() {
        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::ChipSet,
            logical_name: "Interior".to_owned(),
            source_sha256: "a".repeat(64),
            origin: PaletteAssetOriginV1::Project,
        };
        let tile = PaletteTileIdentityV1 {
            asset: asset.clone(),
            region: PaletteTileRegionV1::Autotile { block: 5 },
            source_tile_index: 17,
        };
        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "interior-map".to_owned(),
            assets: vec![asset],
            tiles: vec![TilePaletteRequestV3 {
                identity: tile.clone(),
                color_histogram: vec![(0x002, 19), (0x0e0, 13)],
                constraints: PaletteConstraintsV1 {
                    allowed_bank_mask: 0b0011,
                    transparent_index: Some(0),
                    priority: 4,
                },
            }],
        };
        let plan = plan_scene_palettes_v3(&request).expect("valid v3 request");
        assert_eq!(plan.schema, SCENE_PALETTE_PLAN_V3_SCHEMA);
        assert_eq!(plan.tiles.len(), 1);
        assert_eq!(plan.tiles[0].identity, tile);
        assert_eq!(plan.tiles[0].transparent_index, Some(0));
        assert_eq!(plan.tiles[0].bank & !0b0011, 0);
        assert_eq!(plan, plan_scene_palettes_v3(&request).expect("deterministic plan"));
    }

    #[test]
    fn pal02_v3_returns_typed_diagnostics_for_invalid_identity_and_constraints() {
        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::CharSet,
            logical_name: "Hero".to_owned(),
            source_sha256: "b".repeat(64),
            origin: PaletteAssetOriginV1::Rtp { root_index: 0 },
        };
        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "battle".to_owned(),
            assets: vec![asset.clone()],
            tiles: vec![TilePaletteRequestV3 {
                identity: PaletteTileIdentityV1 {
                    asset: asset.clone(),
                    region: PaletteTileRegionV1::SpriteFrame { frame: 2 },
                    source_tile_index: 11,
                },
                color_histogram: vec![(0x004, 1)],
                constraints: PaletteConstraintsV1 {
                    allowed_bank_mask: 0b1_0000,
                    transparent_index: None,
                    priority: 1,
                },
            }],
        };
        let diagnostics = plan_scene_palettes_v3(&request).expect_err("invalid constraints rejected");
        assert_eq!(diagnostics[0].code, PaletteDiagnosticCodeV1::InvalidConstraints);
        assert!(diagnostics[0].tile.is_some());

        let mut unknown_asset = request;
        unknown_asset.assets.clear();
        let diagnostics = plan_scene_palettes_v3(&unknown_asset).expect_err("unknown asset rejected");
        assert_eq!(diagnostics[0].code, PaletteDiagnosticCodeV1::UnknownAssetIdentity);
    }

    #[test]
    fn pal02_07b_c_d_continuity_registry_and_candidate_selection_are_deterministic() {
        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::ChipSet,
            logical_name: "Interior".to_owned(),
            source_sha256: "c".repeat(64),
            origin: PaletteAssetOriginV1::Project,
        };
        let mut tiles = Vec::new();
        // Metatile 0 (4 quadrants) with warm colors + minority lilac accent
        for q in 0u16..4 {
            tiles.push(TilePaletteRequestV3 {
                identity: PaletteTileIdentityV1 {
                    asset: asset.clone(),
                    region: PaletteTileRegionV1::LowerStatic,
                    source_tile_index: q,
                },
                color_histogram: if q == 0 {
                    vec![(0x00E, 20), (0x04E, 20), (0xE2E, 2)]
                } else {
                    vec![(0x00E, 20), (0x04E, 20)]
                },
                constraints: PaletteConstraintsV1 {
                    allowed_bank_mask: 0b0011,
                    transparent_index: None,
                    priority: 2,
                },
            });
        }
        // Metatile 1 (4 quadrants) with cool colors
        for q in 4u16..8 {
            tiles.push(TilePaletteRequestV3 {
                identity: PaletteTileIdentityV1 {
                    asset: asset.clone(),
                    region: PaletteTileRegionV1::LowerStatic,
                    source_tile_index: q,
                },
                color_histogram: vec![(0xE00, 20), (0xE40, 20), (0xEC0, 12)],
                constraints: PaletteConstraintsV1 {
                    allowed_bank_mask: 0b0011,
                    transparent_index: None,
                    priority: 2,
                },
            });
        }
        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "pal02-07bcd".to_owned(),
            assets: vec![asset],
            tiles,
        };

        let registry = build_shared_color_registry(&request);
        assert_eq!(registry.unique_bgr9_count, 6);
        assert!(registry.minority_detail_colors >= 1);

        let sel_a = plan_scene_palettes_v3_candidates(&request, None).expect("candidates");
        let sel_b = plan_scene_palettes_v3_candidates(&request, None).expect("candidates");
        assert_eq!(sel_a, sel_b);
        assert_eq!(sel_a.candidates.len(), 3);
        assert!(
            sel_a
                .candidates
                .iter()
                .any(|c| c.strategy == "oklab_chromatic_ramps")
        );
        let cont = evaluate_group_continuity(&sel_a.plan);
        assert_eq!(cont.total_groups, 2);
        assert_eq!(cont.split_bank_groups, 0);
        assert_eq!(cont.coherence_ppm, 1_000_000);
    }

    #[test]
    fn pal02_chromatic_ramps_preserves_cool_ramp_and_recycles_neutrals() {
        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::ChipSet,
            logical_name: "RampTest".to_owned(),
            source_sha256: "ramp".to_owned(),
            origin: PaletteAssetOriginV1::Project,
        };
        let mut tiles = Vec::new();
        // Warm yellow/brown floor competing for the same single bank (bank 0) with 12 distinct colors
        let warm_colors = [
            rgb_to_md_bgr9(230, 210, 120),
            rgb_to_md_bgr9(220, 190, 90),
            rgb_to_md_bgr9(200, 170, 80),
            rgb_to_md_bgr9(180, 145, 70),
            rgb_to_md_bgr9(160, 120, 60),
            rgb_to_md_bgr9(140, 100, 50),
            rgb_to_md_bgr9(120, 80, 40),
            rgb_to_md_bgr9(90, 60, 30),
            rgb_to_md_bgr9(240, 225, 160),
            rgb_to_md_bgr9(210, 180, 110),
            rgb_to_md_bgr9(170, 130, 60),
            rgb_to_md_bgr9(100, 70, 35),
        ];
        for (i, &c) in warm_colors.iter().enumerate() {
            tiles.push(TilePaletteRequestV3 {
                identity: PaletteTileIdentityV1 {
                    asset: asset.clone(),
                    region: PaletteTileRegionV1::LowerStatic,
                    source_tile_index: i as u16,
                },
                color_histogram: vec![(c, 40), (rgb_to_md_bgr9(72, 72, 72), 10)],
                constraints: PaletteConstraintsV1 {
                    allowed_bank_mask: 0b0001,
                    transparent_index: None,
                    priority: 1,
                },
            });
        }
        // Lilac wall ramp (shadow, base, light) + neutral gray highlight
        let lilac_dark = rgb_to_md_bgr9(109, 72, 109);
        let lilac_base = rgb_to_md_bgr9(109, 109, 145);
        let lilac_light = rgb_to_md_bgr9(145, 145, 182);
        let neutral_light = rgb_to_md_bgr9(182, 182, 182);
        for sub in 0..4u16 {
            tiles.push(TilePaletteRequestV3 {
                identity: PaletteTileIdentityV1 {
                    asset: asset.clone(),
                    region: PaletteTileRegionV1::Autotile { block: 10 },
                    source_tile_index: sub,
                },
                color_histogram: vec![
                    (lilac_base, 30),
                    (lilac_dark, 12),
                    (lilac_light, 12),
                    (neutral_light, 10),
                ],
                constraints: PaletteConstraintsV1 {
                    allowed_bank_mask: 0b0001,
                    transparent_index: None,
                    priority: 1,
                },
            });
        }

        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "ramp-protection".to_owned(),
            assets: vec![asset],
            tiles,
        };
        let sel = plan_scene_palettes_v3_candidates(&request, None).expect("candidates");
        let ramps = sel
            .candidates
            .iter()
            .find(|c| c.strategy == "oklab_chromatic_ramps")
            .expect("oklab_chromatic_ramps candidate");
        let oklab_legacy = sel
            .candidates
            .iter()
            .find(|c| c.strategy == "oklab_group_continuity")
            .expect("oklab_group_continuity candidate");
        assert!(
            ramps.mean_hue_penalty_x1000 <= oklab_legacy.mean_hue_penalty_x1000,
            "chromatic ramps should not worsen hue penalty: {} vs {}",
            ramps.mean_hue_penalty_x1000,
            oklab_legacy.mean_hue_penalty_x1000
        );
    }
}
