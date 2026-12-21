//! Builds versioned palette requests from the exact 8x8 ChipSet tiles referenced by a map.

use crate::resolver::{AssetCategory, AssetOrigin, DecodedAssetImage};
use sgd_maker_md_gfx::{
    MdPalette, PaletteAssetCategoryV1, PaletteAssetIdentityV1, PaletteAssetOriginV1,
    PaletteAssignmentPlanV3, PaletteConstraintsV1, PaletteTileIdentityV1, PaletteTileRegionV1,
    SCENE_PALETTE_PLAN_V2_SCHEMA, SCENE_PALETTE_PLAN_V3_SCHEMA, SCENE_PALETTE_REQUEST_SCHEMA,
    SCENE_PALETTE_REQUEST_V2_SCHEMA, SCENE_PALETTE_REQUEST_V3_SCHEMA, ScenePalettePlanV2,
    ScenePaletteRequestV1, ScenePaletteRequestV2, ScenePaletteRequestV3, TilePaletteRequestV1,
    TilePaletteRequestV2, TilePaletteRequestV3, rgb_to_md_bgr9,
};
use sgd_maker_md_map::{
    LowerTileKind, MapSource, PaletteTileSource, UpperTile, decode_lower_tile, decode_upper_tile,
    resolve_autotile_quadrants, resolve_water_quadrants,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenePaletteCollectionV1 {
    pub request: ScenePaletteRequestV1,
    pub quantization_request: ScenePaletteRequestV2,
    /// Provenance-rich PAL.02 request; the v1/v2 fields remain compatibility adapters.
    pub request_v3: ScenePaletteRequestV3,
    /// Stable request tile ID to the md-map identity used by `TilesetInput`.
    pub source_by_tile_id: BTreeMap<u32, PaletteTileSource>,
    pub source_by_identity: BTreeMap<PaletteTileIdentityV1, PaletteTileSource>,
}

fn palette_asset_identity(image: &DecodedAssetImage) -> PaletteAssetIdentityV1 {
    let category = match image.category {
        AssetCategory::ChipSet => PaletteAssetCategoryV1::ChipSet,
        AssetCategory::CharSet => PaletteAssetCategoryV1::CharSet,
        AssetCategory::BattleCharSet => PaletteAssetCategoryV1::BattleCharSet,
        AssetCategory::Monster => PaletteAssetCategoryV1::Monster,
        AssetCategory::Backdrop => PaletteAssetCategoryV1::Backdrop,
        AssetCategory::System => PaletteAssetCategoryV1::System,
        AssetCategory::System2 => PaletteAssetCategoryV1::System2,
        AssetCategory::Battle => PaletteAssetCategoryV1::Battle,
        AssetCategory::Battle2 => PaletteAssetCategoryV1::Battle2,
        AssetCategory::FaceSet => PaletteAssetCategoryV1::FaceSet,
        AssetCategory::Weapon => PaletteAssetCategoryV1::Weapon,
        AssetCategory::Panorama => PaletteAssetCategoryV1::Panorama,
    };
    let origin = match &image.origin {
        AssetOrigin::ProjectLocal => PaletteAssetOriginV1::Project,
        AssetOrigin::RtpRoot(root_index) => PaletteAssetOriginV1::Rtp {
            root_index: (*root_index).min(u32::MAX as usize) as u32,
        },
    };
    PaletteAssetIdentityV1 {
        category,
        logical_name: image.name.clone(),
        source_sha256: image.source_sha256.clone(),
        origin,
    }
}

fn palette_tile_identity(
    asset: &PaletteAssetIdentityV1,
    source: PaletteTileSource,
) -> PaletteTileIdentityV1 {
    let (region, source_tile_index) = match source {
        PaletteTileSource::LowerStatic { tile_index } if tile_index / 4 >= 144 => {
            (PaletteTileRegionV1::CAnimation, tile_index)
        }
        PaletteTileSource::LowerStatic { tile_index } => (PaletteTileRegionV1::LowerStatic, tile_index),
        PaletteTileSource::UpperStatic { tile_index } => (PaletteTileRegionV1::UpperStatic, tile_index),
        PaletteTileSource::Autotile { block, tile_index } => {
            (PaletteTileRegionV1::Autotile { block }, u16::from(tile_index))
        }
        PaletteTileSource::Water { frame, tile_index } => {
            (PaletteTileRegionV1::Water { frame }, u16::from(tile_index))
        }
    };
    PaletteTileIdentityV1 { asset: asset.clone(), region, source_tile_index }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedScenePaletteV2 {
    pub image: DecodedAssetImage,
    pub palettes: Vec<MdPalette>,
    pub palette_ids_by_tile: BTreeMap<PaletteTileSource, u8>,
}

fn add_source(usage: &mut BTreeMap<PaletteTileSource, usize>, source: PaletteTileSource) {
    *usage.entry(source).or_default() += 1;
}

fn add_static_sources(
    usage: &mut BTreeMap<PaletteTileSource, usize>,
    meta_index: u16,
    upper: bool,
) {
    for quadrant in 0..4u16 {
        let tile_index = meta_index * 4 + quadrant;
        add_source(
            usage,
            if upper {
                PaletteTileSource::UpperStatic { tile_index }
            } else {
                PaletteTileSource::LowerStatic { tile_index }
            },
        );
    }
}

/// Collects unique 8x8 source tiles referenced by map layers and all water/C-animation frames.
/// `allowed_banks` comes from the caller's complete scene resource plan (map, sprites and UI).
pub fn collect_scene_palette_request(
    scene_id: impl Into<String>,
    chipset: &DecodedAssetImage,
    map: &MapSource,
    allowed_banks: u8,
) -> Result<ScenePaletteCollectionV1, String> {
    let scene_id = scene_id.into();
    if map.width.checked_mul(map.height).map(|n| n as usize)
        != Some(map.lower_layer.len())
        || map.lower_layer.len() != map.upper_layer.len()
    {
        return Err(format!("map {} has inconsistent layer dimensions", map.id));
    }
    if chipset.width < 480
        || chipset.height < 256
        || chipset.width.checked_mul(chipset.height) != Some(chipset.indices.len())
    {
        return Err(format!("ChipSet '{}' is not a valid RM2K3 480x256 indexed image", chipset.name));
    }

    let mut usage = BTreeMap::new();
    for (&lower, &upper) in map.lower_layer.iter().zip(&map.upper_layer) {
        match decode_lower_tile(lower).ok_or_else(|| format!("unsupported lower tile {lower}"))? {
            LowerTileKind::Static { index } => add_static_sources(&mut usage, index, false),
            LowerTileKind::Animated { block, .. } => {
                add_static_sources(&mut usage, 144 + u16::from(block), false)
            }
            LowerTileKind::Autotile { block, autotile_id } => {
                for tile_index in resolve_autotile_quadrants(autotile_id) {
                    add_source(&mut usage, PaletteTileSource::Autotile { block, tile_index });
                }
            }
            LowerTileKind::Water { water_type, deep_mask, pattern } => {
                for frame in 0..3 {
                    let quads = resolve_water_quadrants(water_type, deep_mask, pattern, frame)
                        .ok_or_else(|| format!("unsupported water tile {lower}, frame {frame}"))?;
                    for tile_index in quads {
                        add_source(&mut usage, PaletteTileSource::Water { frame, tile_index });
                    }
                }
            }
        }
        match decode_upper_tile(upper) {
            Some(UpperTile { index, .. }) if index != 0 => {
                add_static_sources(&mut usage, index, true);
            }
            Some(_) => {}
            None if upper == 0 => {}
            None => return Err(format!("unsupported upper tile {upper}")),
        }
    }

    let mut requests = Vec::with_capacity(usage.len());
    let mut quantization_requests = Vec::with_capacity(usage.len());
    let mut versioned_requests = Vec::with_capacity(usage.len());
    let mut source_by_tile_id = BTreeMap::new();
    let mut source_by_identity = BTreeMap::new();
    let asset_identity = palette_asset_identity(chipset);
    for (tile_id, (source, uses)) in usage.into_iter().enumerate() {
        let tile_id = tile_id as u32;
        // The existing C-animation overlay writes its four frame tiles with PAL0.
        // Keep all four source frames in that bank so the runtime overlay stays coherent.
        let tile_allowed_banks = match source {
            PaletteTileSource::LowerStatic { tile_index } if tile_index / 4 >= 144 => {
                allowed_banks & 0b0001
            }
            _ => allowed_banks & 0x0f,
        };
        let regions = source_regions(source);
        let mut color_histogram = BTreeMap::<u16, u32>::new();
        let mut has_transparency = false;
        for (tile_x, tile_y) in regions {
            for y in tile_y..tile_y + 8 {
                for x in tile_x..tile_x + 8 {
                    let palette_index = chipset.indices[y * chipset.width + x];
                    if palette_index == 0 {
                        has_transparency = true;
                        continue;
                    }
                    let [r, g, b] = *chipset.palette_rgb.get(palette_index as usize).ok_or_else(|| {
                        format!("ChipSet '{}' pixel index {palette_index} exceeds its source palette", chipset.name)
                    })?;
                    *color_histogram.entry(rgb_to_md_bgr9(r, g, b)).or_default() += 1;
                }
            }
        }
        requests.push(TilePaletteRequestV1 {
            tile_id,
            opaque_bgr9: color_histogram.keys().copied().collect(),
            has_transparency,
            allowed_banks: tile_allowed_banks,
            priority: uses.min(usize::from(u8::MAX)) as u8,
        });
        let color_histogram: Vec<_> = color_histogram.into_iter().collect();
        quantization_requests.push(TilePaletteRequestV2 {
            tile_id,
            color_histogram: color_histogram.clone(),
            has_transparency,
            allowed_banks: tile_allowed_banks,
            priority: uses.min(usize::from(u8::MAX)) as u8,
        });
        let identity = palette_tile_identity(&asset_identity, source);
        source_by_identity.insert(identity.clone(), source);
        versioned_requests.push(TilePaletteRequestV3 {
            identity,
            color_histogram,
            constraints: PaletteConstraintsV1 {
                allowed_bank_mask: tile_allowed_banks,
                transparent_index: has_transparency.then_some(0),
                priority: uses.min(usize::from(u8::MAX)) as u8,
            },
        });
        source_by_tile_id.insert(tile_id, source);
    }

    Ok(ScenePaletteCollectionV1 {
        request: ScenePaletteRequestV1 {
            schema: SCENE_PALETTE_REQUEST_SCHEMA.to_owned(),
            scene_id: scene_id.clone(),
            tiles: requests,
        },
        quantization_request: ScenePaletteRequestV2 {
            schema: SCENE_PALETTE_REQUEST_V2_SCHEMA.to_owned(),
            scene_id: scene_id.clone(),
            tiles: quantization_requests,
        },
        request_v3: ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id,
            assets: vec![asset_identity],
            tiles: versioned_requests,
        },
        source_by_tile_id,
        source_by_identity,
    })
}

/// Adapts a provenance-rich v3 plan to the current md-map tile identity only after checking
/// that the plan covers exactly this scene's source identities and preserves explicit constraints.
pub fn adapt_scene_palette_plan_v3(
    collection: &ScenePaletteCollectionV1,
    plan: &PaletteAssignmentPlanV3,
) -> Result<ScenePalettePlanV2, String> {
    if plan.schema != SCENE_PALETTE_PLAN_V3_SCHEMA {
        return Err(format!("unsupported scene palette v3 plan schema {}", plan.schema));
    }
    if plan.scene_id != collection.request_v3.scene_id {
        return Err(format!("scene palette v3 plan belongs to another scene: {}", plan.scene_id));
    }
    if plan.palettes.len() != 4 {
        return Err(format!("scene palette v3 plan has {} banks, expected 4", plan.palettes.len()));
    }
    let expected: BTreeSet<_> = collection.request_v3.tiles.iter().map(|tile| tile.identity.clone()).collect();
    let actual: BTreeSet<_> = plan.tiles.iter().map(|tile| tile.identity.clone()).collect();
    if expected.len() != collection.request_v3.tiles.len()
        || actual.len() != plan.tiles.len()
        || actual != expected
    {
        return Err("scene palette v3 plan identities do not match its request".to_owned());
    }

    let mut tiles = Vec::with_capacity(plan.tiles.len());
    for assignment in &plan.tiles {
        let request = collection
            .request_v3
            .tiles
            .iter()
            .find(|tile| tile.identity == assignment.identity)
            .ok_or_else(|| "scene palette v3 plan contains an unknown tile identity".to_owned())?;
        if assignment.bank >= 4
            || request.constraints.allowed_bank_mask & (1 << assignment.bank) == 0
            || assignment.transparent_index != request.constraints.transparent_index
        {
            return Err(format!("scene palette v3 plan violates constraints for {:?}", assignment.identity));
        }
        let source = *collection
            .source_by_identity
            .get(&assignment.identity)
            .ok_or_else(|| "scene palette v3 identity has no md-map source mapping".to_owned())?;
        let tile_id = collection
            .source_by_tile_id
            .iter()
            .find_map(|(tile_id, candidate)| (*candidate == source).then_some(*tile_id))
            .ok_or_else(|| "scene palette v3 source has no compatibility tile ID".to_owned())?;
        let output_colors = assignment
            .color_indices
            .iter()
            .map(|(_, index)| *index)
            .collect::<BTreeSet<_>>()
            .len();
        tiles.push(sgd_maker_md_gfx::PlannedTilePaletteV2 {
            tile_id,
            bank: assignment.bank,
            color_indices: assignment.color_indices.clone(),
            has_transparency: assignment.transparent_index.is_some(),
            weighted_distance: assignment.weighted_distance,
            source_colors: assignment.color_indices.len(),
            output_colors,
        });
    }
    tiles.sort_by_key(|tile| tile.tile_id);
    Ok(ScenePalettePlanV2 {
        schema: SCENE_PALETTE_PLAN_V2_SCHEMA.to_owned(),
        scene_id: plan.scene_id.clone(),
        palettes: plan.palettes.clone(),
        tiles,
        diagnostics: plan.diagnostics.iter().map(|item| item.detail.clone()).collect(),
        iterations: plan.iterations,
        total_weighted_distance: plan.total_weighted_distance,
    })
}

/// Applies a complete version-2 scene plan to a private copy of the indexed ChipSet.
/// The original decoded asset is never mutated; incomplete/invalid plans and conflicting
/// assignments to overlapping source pixels fail closed.
pub fn apply_scene_palette_plan(
    chipset: &DecodedAssetImage,
    collection: &ScenePaletteCollectionV1,
    plan: &ScenePalettePlanV2,
) -> Result<AppliedScenePaletteV2, String> {
    if plan.schema != SCENE_PALETTE_PLAN_V2_SCHEMA {
        return Err(format!("unsupported scene palette plan schema {}", plan.schema));
    }
    if plan.scene_id != collection.quantization_request.scene_id {
        return Err(format!(
            "scene palette plan belongs to scene '{}', expected '{}'",
            plan.scene_id, collection.quantization_request.scene_id
        ));
    }
    if collection.quantization_request.schema != SCENE_PALETTE_REQUEST_V2_SCHEMA {
        return Err(format!(
            "unsupported scene palette request schema {}",
            collection.quantization_request.schema
        ));
    }
    if plan.palettes.len() != 4 {
        return Err(format!("scene palette plan has {} banks, expected 4", plan.palettes.len()));
    }
    if plan.tiles.len() != collection.quantization_request.tiles.len() {
        return Err(format!(
            "incomplete scene palette plan: {} assignments for {} requested tiles",
            plan.tiles.len(),
            collection.quantization_request.tiles.len()
        ));
    }
    let expected_ids: BTreeSet<u32> = collection
        .quantization_request
        .tiles
        .iter()
        .map(|tile| tile.tile_id)
        .collect();
    let actual_ids: BTreeSet<u32> = plan.tiles.iter().map(|tile| tile.tile_id).collect();
    if actual_ids.len() != plan.tiles.len() || actual_ids != expected_ids {
        return Err("scene palette plan tile identities do not match its request".to_owned());
    }
    let requests_by_id: BTreeMap<u32, &TilePaletteRequestV2> = collection
        .quantization_request
        .tiles
        .iter()
        .map(|request| (request.tile_id, request))
        .collect();
    let mut remapped = chipset.clone();
    let mut palette_ids_by_tile = BTreeMap::new();
    let mut pixel_assignments = BTreeMap::<usize, (u8, u8)>::new();
    for assignment in &plan.tiles {
        let request = requests_by_id
            .get(&assignment.tile_id)
            .ok_or_else(|| format!("palette plan references unknown tile {}", assignment.tile_id))?;
        if assignment.bank >= 4 || request.allowed_banks & (1 << assignment.bank) == 0 {
            return Err(format!(
                "plan for tile {} uses forbidden palette bank {} (allowed mask 0x{:X})",
                assignment.tile_id, assignment.bank, request.allowed_banks
            ));
        }
        if assignment.has_transparency != request.has_transparency {
            return Err(format!("plan for tile {} changed its transparency contract", assignment.tile_id));
        }
        let source = collection
            .source_by_tile_id
            .get(&assignment.tile_id)
            .copied()
            .ok_or_else(|| format!("palette plan references unknown tile {}", assignment.tile_id))?;
        let mapping: BTreeMap<u16, u8> = assignment.color_indices.iter().copied().collect();
        if mapping.len() != assignment.color_indices.len() {
            return Err(format!("plan for tile {} repeats a source color", assignment.tile_id));
        }
        let source_colors: BTreeSet<u16> = request.color_histogram.iter().map(|(color, _)| *color).collect();
        if mapping.keys().copied().collect::<BTreeSet<_>>() != source_colors {
            return Err(format!("plan for tile {} does not map exactly its requested source colors", assignment.tile_id));
        }
        if mapping.values().any(|index| {
            *index == 0 || *index > 15 || usize::from(*index) >= plan.palettes[assignment.bank as usize].used_colors
        }) {
            return Err(format!("plan for tile {} has an invalid 4bpp color index", assignment.tile_id));
        }
        for (tile_x, tile_y) in source_regions(source) {
            for y in tile_y..tile_y + 8 {
                for x in tile_x..tile_x + 8 {
                    let source_offset = y * chipset.width + x;
                    let source_index = chipset.indices[source_offset];
                    if source_index == 0 {
                        if let Some(previous) = pixel_assignments.insert(source_offset, (assignment.bank, 0))
                            && previous != (assignment.bank, 0)
                        {
                            return Err(format!(
                                "overlapping scene palette tiles disagree at transparent pixel ({x},{y})"
                            ));
                        }
                        remapped.indices[source_offset] = 0;
                        continue;
                    }
                    let [r, g, b] = *chipset.palette_rgb.get(source_index as usize).ok_or_else(|| {
                        format!("ChipSet '{}' pixel index {source_index} exceeds its source palette", chipset.name)
                    })?;
                    let color = rgb_to_md_bgr9(r, g, b);
                    let output_index = *mapping.get(&color).ok_or_else(|| {
                        format!("plan for tile {} omits source color 0x{color:03X}", assignment.tile_id)
                    })?;
                    if let Some(previous) = pixel_assignments.insert(source_offset, (assignment.bank, output_index))
                        && previous != (assignment.bank, output_index)
                    {
                        return Err(format!(
                            "overlapping scene palette tiles disagree at pixel ({x},{y})"
                        ));
                    }
                    remapped.indices[source_offset] = output_index;
                }
            }
        }
        palette_ids_by_tile.insert(source, assignment.bank);
    }
    Ok(AppliedScenePaletteV2 { image: remapped, palettes: plan.palettes.clone(), palette_ids_by_tile })
}

/// Reconstructs the scene-planned ChipSet preview from compiled BGR9 palette data.
/// Pixels outside referenced source tiles retain the PAL.01 BGR9 baseline for context.
pub fn render_scene_palette_preview_rgb(
    chipset: &DecodedAssetImage,
    collection: &ScenePaletteCollectionV1,
    applied: &AppliedScenePaletteV2,
    baseline_indices: &[u8],
    baseline_palette: &sgd_maker_md_gfx::MdPalette,
) -> Result<Vec<u8>, String> {
    if applied.image.width != chipset.width
        || applied.image.height != chipset.height
        || baseline_indices.len() != chipset.indices.len()
    {
        return Err("scene palette preview dimensions differ from the source ChipSet".to_owned());
    }
    let to_rgb = |bgr9: u16| {
        [
            (((bgr9 >> 1) & 7) * 255 / 7) as u8,
            (((bgr9 >> 5) & 7) * 255 / 7) as u8,
            (((bgr9 >> 9) & 7) * 255 / 7) as u8,
        ]
    };
    let mut rgb = Vec::with_capacity(baseline_indices.len() * 3);
    for &index in baseline_indices {
        if index == 0 {
            rgb.extend_from_slice(&[24, 16, 40]);
            continue;
        }
        let bgr9 = *baseline_palette.colors.get(index as usize).ok_or_else(|| {
            format!("baseline palette preview index {index} is outside the BGR9 palette")
        })?;
        rgb.extend_from_slice(&to_rgb(bgr9));
    }
    for (&tile_id, &source) in &collection.source_by_tile_id {
        let bank = *applied.palette_ids_by_tile.get(&source).ok_or_else(|| {
            format!("scene palette preview lacks bank for tile {tile_id}")
        })? as usize;
        let palette = applied.palettes.get(bank).ok_or_else(|| {
            format!("scene palette preview references missing bank {bank}")
        })?;
        for (tile_x, tile_y) in source_regions(source) {
            for y in tile_y..tile_y + 8 {
                for x in tile_x..tile_x + 8 {
                    let offset = y * chipset.width + x;
                    let index = applied.image.indices[offset] as usize;
                    if index == 0 {
                        rgb[offset * 3..offset * 3 + 3].copy_from_slice(&[24, 16, 40]);
                        continue;
                    }
                    let bgr9 = *palette.colors.get(index).ok_or_else(|| {
                        format!("scene palette preview index {index} is outside bank {bank}")
                    })?;
                    let reconstructed = to_rgb(bgr9);
                    if rgb_to_md_bgr9(reconstructed[0], reconstructed[1], reconstructed[2]) != bgr9 {
                        return Err(format!(
                            "scene palette preview failed BGR9 reconstruction at pixel ({x},{y})"
                        ));
                    }
                    rgb[offset * 3..offset * 3 + 3].copy_from_slice(&reconstructed);
                }
            }
        }
    }
    Ok(rgb)
}

fn source_regions(source: PaletteTileSource) -> Vec<(usize, usize)> {
    match source {
        PaletteTileSource::LowerStatic { tile_index } => {
            let meta = usize::from(tile_index) / 4;
            let quadrant = usize::from(tile_index) % 4;
            if meta >= 144 {
                let block = meta - 144;
                return (0..4)
                    .map(|frame| {
                        (
                            (3 + block) * 16 + quadrant % 2 * 8,
                            (4 + frame) * 16 + quadrant / 2 * 8,
                        )
                    })
                    .collect();
            }
            let (mx, my) = if meta < 96 {
                (12 + meta % 6, meta / 6)
            } else {
                (18 + (meta - 96) % 6, (meta - 96) / 6)
            };
            vec![(mx * 16 + quadrant % 2 * 8, my * 16 + quadrant / 2 * 8)]
        }
        PaletteTileSource::UpperStatic { tile_index } => {
            let meta = usize::from(tile_index) / 4;
            let quadrant = usize::from(tile_index) % 4;
            let (mx, my) = if meta < 48 {
                (18 + meta % 6, 8 + meta / 6)
            } else {
                (24 + (meta - 48) % 6, (meta - 48) / 6)
            };
            vec![(mx * 16 + quadrant % 2 * 8, my * 16 + quadrant / 2 * 8)]
        }
        PaletteTileSource::Autotile { block, tile_index } => {
            let (bx, by) = if block < 4 {
                (usize::from(block % 2) * 3, usize::from(block / 2) * 4 + 8)
            } else {
                let adjusted = usize::from(block - 4);
                (adjusted % 2 * 3 + 6, adjusted / 2 * 4)
            };
            vec![(
                bx * 16 + usize::from(tile_index % 6) * 8,
                by * 16 + usize::from(tile_index / 6) * 8,
            )]
        }
        PaletteTileSource::Water { tile_index, .. } => {
            vec![(usize::from(tile_index % 12) * 8, usize::from(tile_index / 12) * 8)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_scene_palette_plan, collect_scene_palette_request, render_scene_palette_preview_rgb,
        source_regions,
    };
    use crate::resolver::{AssetCategory, AssetOrigin, DecodedAssetImage};
    use sgd_maker_md_gfx::{PaletteTileRegionV1, plan_scene_palettes_quantized, plan_scene_palettes_v3};
    use sgd_maker_md_map::MapSource;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    #[test]
    fn scene_palette_collection_uses_only_map_tiles_and_keeps_source_identity() {
        let mut indices = vec![1; 480 * 256];
        // This color exists in the source ChipSet but lies outside every tile
        // referenced by the map. It must not compete for a scene palette entry.
        indices[0] = 2;
        indices[192] = 0;
        let image = DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: "palette-collector-probe".to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0], [32, 64, 96], [64, 96, 128]],
            indices,
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: String::new(),
        };
        let map = MapSource {
            id: 1,
            name: "probe".to_owned(),
            width: 2,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000, 5000],
            upper_layer: vec![10000, 10000],
        };
        let collection = collect_scene_palette_request("scene-probe", &image, &map, 0b0011)
            .expect("valid map and ChipSet");

        assert_eq!(collection.request.tiles.len(), 4);
        assert_eq!(collection.source_by_tile_id.len(), 4);
        assert!(collection.request.tiles.iter().all(|tile| tile.allowed_banks == 0b0011));
        assert!(collection.request.tiles.iter().all(|tile| tile.priority == 2));
        assert_eq!(collection.request.tiles[0].opaque_bgr9.len(), 1);
        assert!(collection.request.tiles[0].has_transparency);
        assert!(collection.request.tiles[1..].iter().all(|tile| !tile.has_transparency));
        assert_eq!(collection.quantization_request.tiles[0].color_histogram[0].1, 63);
        let unreferenced_color = sgd_maker_md_gfx::rgb_to_md_bgr9(64, 96, 128);
        assert!(collection.request_v3.tiles.iter().all(|tile| {
            tile.color_histogram
                .iter()
                .all(|(color, _)| *color != unreferenced_color)
        }));
        assert_eq!(collection.request_v3.scene_id, "scene-probe");
        assert_eq!(collection.request_v3.assets.len(), 1);
        assert_eq!(collection.request_v3.assets[0].category, sgd_maker_md_gfx::PaletteAssetCategoryV1::ChipSet);
        assert_eq!(collection.request_v3.assets[0].logical_name, "palette-collector-probe");
        assert_eq!(collection.request_v3.assets[0].origin, sgd_maker_md_gfx::PaletteAssetOriginV1::Project);
        assert_eq!(collection.request_v3.tiles.len(), 4);
        assert!(collection
            .request_v3
            .tiles
            .iter()
            .all(|tile| tile.identity.region == PaletteTileRegionV1::LowerStatic));
        assert!(collection
            .request_v3
            .tiles
            .iter()
            .all(|tile| tile.constraints.allowed_bank_mask == 0b0011));
        let plan_v3 = plan_scene_palettes_v3(&collection.request_v3).expect("v3 plan");
        assert_eq!(plan_v3.tiles.len(), 4);
        assert!(plan_v3.tiles.iter().all(|tile| {
            tile.identity.asset.logical_name == "palette-collector-probe"
                && tile.identity.region == PaletteTileRegionV1::LowerStatic
        }));
    }

    #[test]
    fn scene_palette_application_remaps_a_copy_and_preserves_transparency_zero() {
        let mut indices = vec![1; 480 * 256];
        indices[192] = 0;
        let image = DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: "palette-apply-probe".to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0], [32, 64, 96]],
            indices,
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: String::new(),
        };
        let map = MapSource {
            id: 1,
            name: "probe".to_owned(),
            width: 1,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000],
            upper_layer: vec![10000],
        };
        let collection = collect_scene_palette_request("apply-probe", &image, &map, 1)
            .expect("collection");
        let plan = plan_scene_palettes_quantized(&collection.quantization_request);
        let applied = apply_scene_palette_plan(&image, &collection, &plan).expect("complete plan");

        assert_eq!(image.indices[192], 0);
        assert_eq!(applied.image.indices[192], 0);
        assert_eq!(applied.image.indices[193], 1);
        assert_eq!(applied.palette_ids_by_tile.len(), 4);
        assert_eq!(applied.palettes.len(), 4);
        let preview = render_scene_palette_preview_rgb(
            &image,
            &collection,
            &applied,
            &image.indices,
            &applied.palettes[0],
        )
            .expect("reconstruct from scene CRAM data");
        assert_eq!(preview.len(), 480 * 256 * 3);
        assert_eq!(&preview[192 * 3..192 * 3 + 3], &[24, 16, 40]);
        assert_eq!(&preview[193 * 3..193 * 3 + 3], &[36, 72, 109]);
    }

    #[test]
    fn scene_palette_application_rejects_plan_scene_bank_and_transparency_mismatches() {
        let image = DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: "palette-contract-probe".to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0], [32, 64, 96]],
            indices: vec![1; 480 * 256],
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: String::new(),
        };
        let map = MapSource {
            id: 2,
            name: "contract probe".to_owned(),
            width: 1,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000],
            upper_layer: vec![10000],
        };
        let collection = collect_scene_palette_request("scene-contract", &image, &map, 1)
            .expect("collection");
        let plan = plan_scene_palettes_quantized(&collection.quantization_request);

        let mut wrong_scene = plan.clone();
        wrong_scene.scene_id = "another-scene".to_owned();
        assert!(apply_scene_palette_plan(&image, &collection, &wrong_scene)
            .expect_err("a plan from another scene must be rejected")
            .contains("belongs to scene"));

        let mut forbidden_bank = plan.clone();
        forbidden_bank.tiles[0].bank = 1;
        assert!(apply_scene_palette_plan(&image, &collection, &forbidden_bank)
            .expect_err("a disallowed bank must be rejected")
            .contains("forbidden palette bank"));

        let mut changed_transparency = plan.clone();
        changed_transparency.tiles[0].has_transparency = true;
        assert!(apply_scene_palette_plan(&image, &collection, &changed_transparency)
            .expect_err("transparency semantics must match the request")
            .contains("transparency contract"));

        let mut unexpected_source_color = plan;
        unexpected_source_color.tiles[0].color_indices.push((0x3ff, 1));
        assert!(apply_scene_palette_plan(&image, &collection, &unexpected_source_color)
            .expect_err("a plan cannot introduce source colors outside the request")
            .contains("exactly its requested source colors"));
    }

    #[test]
    fn scene_palette_source_regions_match_rm2k3_static_autotile_water_and_c_frames() {
        use sgd_maker_md_map::PaletteTileSource;

        assert_eq!(
            source_regions(PaletteTileSource::LowerStatic { tile_index: 0 }),
            vec![(192, 0)]
        );
        assert_eq!(
            source_regions(PaletteTileSource::UpperStatic { tile_index: 0 }),
            vec![(288, 128)]
        );
        assert_eq!(
            source_regions(PaletteTileSource::Autotile { block: 0, tile_index: 0 }),
            vec![(0, 128)]
        );
        assert_eq!(
            source_regions(PaletteTileSource::Water { frame: 0, tile_index: 23 }),
            vec![(88, 8)]
        );
        assert_eq!(
            source_regions(PaletteTileSource::LowerStatic { tile_index: 576 }),
            vec![(48, 64), (48, 80), (48, 96), (48, 112)]
        );

        let mut occupied = BTreeSet::new();
        for block in 0..12 {
            for tile_index in 0..48 {
                let regions = source_regions(PaletteTileSource::Autotile { block, tile_index });
                assert_eq!(regions.len(), 1);
                let (x, y) = regions[0];
                assert!(occupied.insert((x, y)), "autotile blocks overlap at ({x},{y})");
            }
        }
    }

    #[test]
    fn c_animation_palette_bank_is_pinned_to_pal0_for_runtime_overlay() {
        let image = DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: "c-animation-probe".to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0], [32, 64, 96]],
            indices: vec![1; 480 * 256],
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: String::new(),
        };
        let map = MapSource {
            id: 1,
            name: "c-animation-probe".to_owned(),
            width: 1,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![3000],
            upper_layer: vec![10000],
        };
        let collection = collect_scene_palette_request("c-animation", &image, &map, 0b0011)
            .expect("valid C-animation probe");
        assert_eq!(collection.quantization_request.tiles.len(), 4);
        assert!(collection
            .quantization_request
            .tiles
            .iter()
            .all(|tile| tile.allowed_banks == 0b0001));
    }
}
