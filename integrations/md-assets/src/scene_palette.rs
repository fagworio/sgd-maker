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
    /// The map subset of `request_v3.tiles`; other live scene assets may also be present.
    pub map_tile_identities: BTreeSet<PaletteTileIdentityV1>,
}

/// One tile-aligned region of an asset that is simultaneously live in a scene.
/// Partial right/bottom edge tiles are accepted and count only in-bounds pixels.
#[derive(Debug, Clone)]
pub struct ScenePaletteImageRegionV1<'a> {
    pub image: &'a DecodedAssetImage,
    pub region: PaletteTileRegionV1,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    /// Tile index base within this region, before any VRAM packing.
    pub source_tile_index_base: u16,
    pub allowed_bank_mask: u8,
    pub priority: u8,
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
        AssetCategory::Panorama
        | AssetCategory::Title
        | AssetCategory::GameOver
        | AssetCategory::Picture => PaletteAssetCategoryV1::Panorama,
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
        PaletteTileSource::LowerStatic { tile_index } => {
            (PaletteTileRegionV1::LowerStatic, tile_index)
        }
        PaletteTileSource::UpperStatic { tile_index } => {
            (PaletteTileRegionV1::UpperStatic, tile_index)
        }
        PaletteTileSource::Autotile { block, tile_index } => (
            PaletteTileRegionV1::Autotile { block },
            u16::from(tile_index),
        ),
        PaletteTileSource::Water { frame, tile_index } => {
            (PaletteTileRegionV1::Water { frame }, u16::from(tile_index))
        }
    };
    PaletteTileIdentityV1 {
        asset: asset.clone(),
        region,
        source_tile_index,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedScenePaletteV2 {
    pub image: DecodedAssetImage,
    pub palettes: Vec<MdPalette>,
    pub palette_ids_by_tile: BTreeMap<PaletteTileSource, u8>,
}

/// Remapped copies of scene assets covered by a provenance-rich v3 plan.
/// Tile indices are local to their assigned CRAM bank; consumers retain the per-tile bank map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedScenePaletteRegionsV3 {
    pub palettes: Vec<MdPalette>,
    pub images: BTreeMap<PaletteAssetIdentityV1, DecodedAssetImage>,
    pub palette_ids_by_tile: BTreeMap<PaletteTileIdentityV1, u8>,
}

impl AppliedScenePaletteRegionsV3 {
    pub fn image_for(&self, source: &DecodedAssetImage) -> Result<&DecodedAssetImage, String> {
        let identity = palette_asset_identity(source);
        self.images.get(&identity).ok_or_else(|| {
            format!(
                "scene palette plan did not apply asset '{}' ({})",
                identity.logical_name, identity.source_sha256
            )
        })
    }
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
    collect_scene_palette_request_with_event_tiles(scene_id, chipset, map, &[], allowed_banks)
}

/// Collects unique 8x8 source tiles referenced by map layers, event upper tiles, and animations.
pub fn collect_scene_palette_request_with_event_tiles(
    scene_id: impl Into<String>,
    chipset: &DecodedAssetImage,
    map: &MapSource,
    extra_upper_tile_indices: &[u16],
    allowed_banks: u8,
) -> Result<ScenePaletteCollectionV1, String> {
    let scene_id = scene_id.into();
    if map.width.checked_mul(map.height).map(|n| n as usize) != Some(map.lower_layer.len())
        || map.lower_layer.len() != map.upper_layer.len()
    {
        return Err(format!("map {} has inconsistent layer dimensions", map.id));
    }
    if chipset.width < 480
        || chipset.height < 256
        || chipset.width.checked_mul(chipset.height) != Some(chipset.indices.len())
    {
        return Err(format!(
            "ChipSet '{}' is not a valid RM2K3 480x256 indexed image",
            chipset.name
        ));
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
                    add_source(
                        &mut usage,
                        PaletteTileSource::Autotile { block, tile_index },
                    );
                }
            }
            LowerTileKind::Water {
                water_type,
                deep_mask,
                pattern,
            } => {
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
    for &index in extra_upper_tile_indices {
        if index != 0 {
            add_static_sources(&mut usage, index, true);
        }
    }

    let mut requests = Vec::with_capacity(usage.len());
    let mut quantization_requests = Vec::with_capacity(usage.len());
    let mut versioned_requests = Vec::with_capacity(usage.len());
    let mut source_by_tile_id = BTreeMap::new();
    let mut source_by_identity = BTreeMap::new();
    let mut map_tile_identities = BTreeSet::new();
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
        map_tile_identities.insert(identity.clone());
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
        map_tile_identities,
    })
}

/// Collects the exact 8x8 source tiles from assets that are live in one scene.
/// Bank masks describe this scene's runtime composition; they do not bind banks to categories.
pub fn collect_scene_palette_image_regions(
    scene_id: impl Into<String>,
    regions: &[ScenePaletteImageRegionV1<'_>],
) -> Result<ScenePaletteRequestV3, String> {
    let scene_id = scene_id.into();
    let mut assets = BTreeSet::new();
    let mut tiles = BTreeMap::<PaletteTileIdentityV1, TilePaletteRequestV3>::new();
    for region in regions {
        let image = region.image;
        if image.width.checked_mul(image.height) != Some(image.indices.len()) {
            return Err(format!(
                "asset '{}' has inconsistent image dimensions",
                image.name
            ));
        }
        if region.width == 0 || region.height == 0 || region.x % 8 != 0 || region.y % 8 != 0 {
            return Err(format!(
                "asset '{}' scene palette regions must be non-empty and 8x8 aligned",
                image.name
            ));
        }
        let x_end = region
            .x
            .checked_add(region.width)
            .ok_or_else(|| format!("asset '{}' region x extent overflowed", image.name))?;
        let y_end = region
            .y
            .checked_add(region.height)
            .ok_or_else(|| format!("asset '{}' region y extent overflowed", image.name))?;
        if x_end > image.width || y_end > image.height {
            return Err(format!(
                "asset '{}' scene palette region exceeds image bounds",
                image.name
            ));
        }
        if region.allowed_bank_mask == 0 || region.allowed_bank_mask & !0x0f != 0 {
            return Err(format!(
                "asset '{}' region has invalid allowed bank mask 0x{:X}",
                image.name, region.allowed_bank_mask
            ));
        }

        let asset = palette_asset_identity(image);
        assets.insert(asset.clone());
        let tile_columns = region.width.div_ceil(8);
        let tile_rows = region.height.div_ceil(8);
        for tile_y in 0..tile_rows {
            for tile_x in 0..tile_columns {
                let source_tile_index = usize::from(region.source_tile_index_base)
                    .checked_add(tile_y * tile_columns + tile_x)
                    .and_then(|index| u16::try_from(index).ok())
                    .ok_or_else(|| {
                        format!(
                            "asset '{}' has too many source tiles in a region",
                            image.name
                        )
                    })?;
                let identity = PaletteTileIdentityV1 {
                    asset: asset.clone(),
                    region: region.region.clone(),
                    source_tile_index,
                };
                let mut color_histogram = BTreeMap::<u16, u32>::new();
                let mut has_transparency = false;
                let start_x = region.x + tile_x * 8;
                let start_y = region.y + tile_y * 8;
                let end_x = (start_x + 8).min(x_end);
                let end_y = (start_y + 8).min(y_end);
                for y in start_y..end_y {
                    for x in start_x..end_x {
                        let index = image.indices[y * image.width + x];
                        if index == 0 {
                            has_transparency = true;
                            continue;
                        }
                        let [r, g, b] =
                            *image.palette_rgb.get(index as usize).ok_or_else(|| {
                                format!(
                                    "asset '{}' pixel index {index} exceeds its source palette",
                                    image.name
                                )
                            })?;
                        *color_histogram.entry(rgb_to_md_bgr9(r, g, b)).or_default() += 1;
                    }
                }
                let request = TilePaletteRequestV3 {
                    identity: identity.clone(),
                    color_histogram: color_histogram.into_iter().collect(),
                    constraints: PaletteConstraintsV1 {
                        allowed_bank_mask: region.allowed_bank_mask,
                        transparent_index: has_transparency.then_some(0),
                        priority: region.priority,
                    },
                };
                if tiles.insert(identity, request).is_some() {
                    return Err(format!(
                        "scene '{}' repeats an asset tile identity from '{}'",
                        scene_id, image.name
                    ));
                }
            }
        }
    }

    Ok(ScenePaletteRequestV3 {
        schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
        scene_id,
        assets: assets.into_iter().collect(),
        tiles: tiles.into_values().collect(),
    })
}

/// Applies the v3 assignment to the requested image regions without changing source assets.
/// The full plan must exactly cover its request; `regions` may select a subset of those assets
/// for a specific compiler consumer, such as sprites or UI tiles.
pub fn apply_scene_palette_plan_to_image_regions_v3(
    request: &ScenePaletteRequestV3,
    plan: &PaletteAssignmentPlanV3,
    regions: &[ScenePaletteImageRegionV1<'_>],
) -> Result<AppliedScenePaletteRegionsV3, String> {
    if request.schema != SCENE_PALETTE_REQUEST_V3_SCHEMA {
        return Err(format!(
            "unsupported scene palette request schema {}",
            request.schema
        ));
    }
    if plan.schema != SCENE_PALETTE_PLAN_V3_SCHEMA {
        return Err(format!(
            "unsupported scene palette plan schema {}",
            plan.schema
        ));
    }
    if plan.scene_id != request.scene_id {
        return Err(format!(
            "scene palette plan belongs to scene '{}', expected '{}'",
            plan.scene_id, request.scene_id
        ));
    }
    if plan.palettes.len() != 4 {
        return Err(format!(
            "scene palette plan has {} banks, expected 4",
            plan.palettes.len()
        ));
    }
    if !plan.diagnostics.is_empty() {
        return Err(format!(
            "scene palette plan has unresolved diagnostics: {:?}",
            plan.diagnostics
        ));
    }

    let requested_assets: BTreeSet<_> = request.assets.iter().cloned().collect();
    if requested_assets.len() != request.assets.len() {
        return Err("scene palette request repeats an asset identity".to_owned());
    }
    let mut requests_by_identity = BTreeMap::new();
    for tile in &request.tiles {
        if !requested_assets.contains(&tile.identity.asset) {
            return Err(format!(
                "scene palette tile references undeclared asset {:?}",
                tile.identity
            ));
        }
        if requests_by_identity
            .insert(tile.identity.clone(), tile)
            .is_some()
        {
            return Err(format!(
                "scene palette request repeats tile identity {:?}",
                tile.identity
            ));
        }
    }
    let mut assignments_by_identity = BTreeMap::new();
    for assignment in &plan.tiles {
        if assignments_by_identity
            .insert(assignment.identity.clone(), assignment)
            .is_some()
        {
            return Err(format!(
                "scene palette plan repeats tile identity {:?}",
                assignment.identity
            ));
        }
    }
    if assignments_by_identity.keys().collect::<BTreeSet<_>>()
        != requests_by_identity.keys().collect::<BTreeSet<_>>()
    {
        return Err("scene palette plan does not cover its request exactly".to_owned());
    }

    let mut source_images = BTreeMap::<PaletteAssetIdentityV1, DecodedAssetImage>::new();
    let mut images = BTreeMap::<PaletteAssetIdentityV1, DecodedAssetImage>::new();
    let mut palette_ids_by_tile = BTreeMap::new();
    let mut pixel_assignments = BTreeMap::<(PaletteAssetIdentityV1, usize), (u8, u8)>::new();
    let mut visited_tiles = BTreeSet::new();
    for region in regions {
        let image = region.image;
        if image.width.checked_mul(image.height) != Some(image.indices.len()) {
            return Err(format!(
                "asset '{}' has inconsistent image dimensions",
                image.name
            ));
        }
        if region.width == 0 || region.height == 0 || region.x % 8 != 0 || region.y % 8 != 0 {
            return Err(format!(
                "asset '{}' scene palette regions must be non-empty and 8x8 aligned",
                image.name
            ));
        }
        let x_end = region
            .x
            .checked_add(region.width)
            .ok_or_else(|| format!("asset '{}' region x extent overflowed", image.name))?;
        let y_end = region
            .y
            .checked_add(region.height)
            .ok_or_else(|| format!("asset '{}' region y extent overflowed", image.name))?;
        if x_end > image.width || y_end > image.height {
            return Err(format!(
                "asset '{}' scene palette region exceeds image bounds",
                image.name
            ));
        }

        let asset = palette_asset_identity(image);
        if !requested_assets.contains(&asset) {
            return Err(format!(
                "asset '{}' is absent from scene palette request",
                image.name
            ));
        }
        if let Some(source) = source_images.get(&asset) {
            if source.width != image.width || source.height != image.height || source != image {
                return Err(format!(
                    "asset identity '{}' refers to inconsistent decoded image data",
                    image.name
                ));
            }
        } else {
            source_images.insert(asset.clone(), image.clone());
        }
        let output = images.entry(asset.clone()).or_insert_with(|| image.clone());
        if output.width != image.width || output.height != image.height {
            return Err(format!(
                "asset identity '{}' refers to inconsistent decoded image data",
                image.name
            ));
        }

        let tile_columns = region.width.div_ceil(8);
        let tile_rows = region.height.div_ceil(8);
        for tile_y in 0..tile_rows {
            for tile_x in 0..tile_columns {
                let source_tile_index = usize::from(region.source_tile_index_base)
                    .checked_add(tile_y * tile_columns + tile_x)
                    .and_then(|index| u16::try_from(index).ok())
                    .ok_or_else(|| {
                        format!(
                            "asset '{}' has too many source tiles in a region",
                            image.name
                        )
                    })?;
                let identity = PaletteTileIdentityV1 {
                    asset: asset.clone(),
                    region: region.region.clone(),
                    source_tile_index,
                };
                if !visited_tiles.insert(identity.clone()) {
                    return Err(format!(
                        "scene palette regions repeat tile identity {identity:?}"
                    ));
                }
                let request_tile = requests_by_identity.get(&identity).ok_or_else(|| {
                    format!("scene palette request omits tile identity {identity:?}")
                })?;
                let assignment = assignments_by_identity.get(&identity).ok_or_else(|| {
                    format!("scene palette plan omits tile identity {identity:?}")
                })?;
                if assignment.bank >= 4
                    || request_tile.constraints.allowed_bank_mask & (1 << assignment.bank) == 0
                    || assignment.transparent_index != request_tile.constraints.transparent_index
                {
                    return Err(format!(
                        "scene palette assignment violates constraints for {identity:?}"
                    ));
                }
                let mut actual_histogram = BTreeMap::<u16, u32>::new();
                let mut has_transparency = false;
                let start_x = region.x + tile_x * 8;
                let start_y = region.y + tile_y * 8;
                let tile_end_x = (start_x + 8).min(x_end);
                let tile_end_y = (start_y + 8).min(y_end);
                for y in start_y..tile_end_y {
                    for x in start_x..tile_end_x {
                        let source_index = image.indices[y * image.width + x];
                        if source_index == 0 {
                            has_transparency = true;
                            continue;
                        }
                        let [r, g, b] = *image.palette_rgb.get(source_index as usize).ok_or_else(|| {
                            format!("asset '{}' pixel index {source_index} exceeds its source palette", image.name)
                        })?;
                        *actual_histogram.entry(rgb_to_md_bgr9(r, g, b)).or_default() += 1;
                    }
                }
                if actual_histogram.into_iter().collect::<Vec<_>>() != request_tile.color_histogram
                    || has_transparency != request_tile.constraints.transparent_index.is_some()
                {
                    return Err(format!(
                        "scene palette request no longer matches source pixels for {identity:?}"
                    ));
                }

                let mapping: BTreeMap<u16, u8> = assignment.color_indices.iter().copied().collect();
                if mapping.len() != assignment.color_indices.len()
                    || mapping.keys().copied().collect::<BTreeSet<_>>()
                        != request_tile
                            .color_histogram
                            .iter()
                            .map(|(color, _)| *color)
                            .collect()
                    || mapping.values().any(|index| {
                        *index == 0
                            || *index > 15
                            || usize::from(*index)
                                >= plan.palettes[assignment.bank as usize].used_colors
                    })
                {
                    return Err(format!(
                        "scene palette assignment has invalid color indices for {identity:?}"
                    ));
                }

                for y in start_y..tile_end_y {
                    for x in start_x..tile_end_x {
                        let offset = y * image.width + x;
                        let source_index = image.indices[offset];
                        let output_index = if source_index == 0 {
                            0
                        } else {
                            let [r, g, b] = image.palette_rgb[source_index as usize];
                            let color = rgb_to_md_bgr9(r, g, b);
                            *mapping.get(&color).ok_or_else(|| {
                                format!("scene palette assignment omits source color 0x{color:03X} for {identity:?}")
                            })?
                        };
                        let value = (assignment.bank, output_index);
                        if let Some(previous) =
                            pixel_assignments.insert((asset.clone(), offset), value)
                            && previous != value
                        {
                            return Err(format!(
                                "overlapping palette regions disagree at asset pixel {offset}"
                            ));
                        }
                        output.indices[offset] = output_index;
                    }
                }
                palette_ids_by_tile.insert(identity, assignment.bank);
            }
        }
    }

    Ok(AppliedScenePaletteRegionsV3 {
        palettes: plan.palettes.clone(),
        images,
        palette_ids_by_tile,
    })
}

/// Adapts a provenance-rich v3 plan to the current md-map tile identity only after checking
/// that the plan covers exactly this scene's source identities and preserves explicit constraints.
pub fn adapt_scene_palette_plan_v3(
    collection: &ScenePaletteCollectionV1,
    plan: &PaletteAssignmentPlanV3,
) -> Result<ScenePalettePlanV2, String> {
    if plan.schema != SCENE_PALETTE_PLAN_V3_SCHEMA {
        return Err(format!(
            "unsupported scene palette v3 plan schema {}",
            plan.schema
        ));
    }
    if plan.scene_id != collection.request_v3.scene_id {
        return Err(format!(
            "scene palette v3 plan belongs to another scene: {}",
            plan.scene_id
        ));
    }
    if plan.palettes.len() != 4 {
        return Err(format!(
            "scene palette v3 plan has {} banks, expected 4",
            plan.palettes.len()
        ));
    }
    let expected = &collection.map_tile_identities;
    let requested: BTreeSet<_> = collection
        .request_v3
        .tiles
        .iter()
        .map(|tile| tile.identity.clone())
        .collect();
    let actual: BTreeSet<_> = plan
        .tiles
        .iter()
        .filter(|tile| expected.contains(&tile.identity))
        .map(|tile| tile.identity.clone())
        .collect();
    if requested.len() != collection.request_v3.tiles.len()
        || !expected.is_subset(&requested)
        || actual.len() != expected.len()
        || &actual != expected
    {
        return Err(
            "scene palette v3 plan does not cover the map tile identities exactly".to_owned(),
        );
    }

    let mut tiles = Vec::with_capacity(expected.len());
    for assignment in &plan.tiles {
        if !expected.contains(&assignment.identity) {
            continue;
        }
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
            return Err(format!(
                "scene palette v3 plan violates constraints for {:?}",
                assignment.identity
            ));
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
    let total_weighted_distance = tiles.iter().fold(0u64, |total, tile| {
        total.saturating_add(tile.weighted_distance)
    });
    Ok(ScenePalettePlanV2 {
        schema: SCENE_PALETTE_PLAN_V2_SCHEMA.to_owned(),
        scene_id: plan.scene_id.clone(),
        palettes: plan.palettes.clone(),
        tiles,
        diagnostics: plan
            .diagnostics
            .iter()
            .filter(|item| {
                item.tile
                    .as_ref()
                    .is_none_or(|tile| expected.contains(tile))
            })
            .map(|item| item.detail.clone())
            .collect(),
        iterations: plan.iterations,
        total_weighted_distance,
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
        return Err(format!(
            "unsupported scene palette plan schema {}",
            plan.schema
        ));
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
        return Err(format!(
            "scene palette plan has {} banks, expected 4",
            plan.palettes.len()
        ));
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
        let request = requests_by_id.get(&assignment.tile_id).ok_or_else(|| {
            format!(
                "palette plan references unknown tile {}",
                assignment.tile_id
            )
        })?;
        if assignment.bank >= 4 || request.allowed_banks & (1 << assignment.bank) == 0 {
            return Err(format!(
                "plan for tile {} uses forbidden palette bank {} (allowed mask 0x{:X})",
                assignment.tile_id, assignment.bank, request.allowed_banks
            ));
        }
        if assignment.has_transparency != request.has_transparency {
            return Err(format!(
                "plan for tile {} changed its transparency contract",
                assignment.tile_id
            ));
        }
        let source = collection
            .source_by_tile_id
            .get(&assignment.tile_id)
            .copied()
            .ok_or_else(|| {
                format!(
                    "palette plan references unknown tile {}",
                    assignment.tile_id
                )
            })?;
        let mapping: BTreeMap<u16, u8> = assignment.color_indices.iter().copied().collect();
        if mapping.len() != assignment.color_indices.len() {
            return Err(format!(
                "plan for tile {} repeats a source color",
                assignment.tile_id
            ));
        }
        let source_colors: BTreeSet<u16> = request
            .color_histogram
            .iter()
            .map(|(color, _)| *color)
            .collect();
        if mapping.keys().copied().collect::<BTreeSet<_>>() != source_colors {
            return Err(format!(
                "plan for tile {} does not map exactly its requested source colors",
                assignment.tile_id
            ));
        }
        if mapping.values().any(|index| {
            *index == 0
                || *index > 15
                || usize::from(*index) >= plan.palettes[assignment.bank as usize].used_colors
        }) {
            return Err(format!(
                "plan for tile {} has an invalid 4bpp color index",
                assignment.tile_id
            ));
        }
        for (tile_x, tile_y) in source_regions(source) {
            for y in tile_y..tile_y + 8 {
                for x in tile_x..tile_x + 8 {
                    let source_offset = y * chipset.width + x;
                    let source_index = chipset.indices[source_offset];
                    if source_index == 0 {
                        if let Some(previous) =
                            pixel_assignments.insert(source_offset, (assignment.bank, 0))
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
                        format!(
                            "plan for tile {} omits source color 0x{color:03X}",
                            assignment.tile_id
                        )
                    })?;
                    if let Some(previous) =
                        pixel_assignments.insert(source_offset, (assignment.bank, output_index))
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
    Ok(AppliedScenePaletteV2 {
        image: remapped,
        palettes: plan.palettes.clone(),
        palette_ids_by_tile,
    })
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
        let bank = *applied
            .palette_ids_by_tile
            .get(&source)
            .ok_or_else(|| format!("scene palette preview lacks bank for tile {tile_id}"))?
            as usize;
        let palette = applied
            .palettes
            .get(bank)
            .ok_or_else(|| format!("scene palette preview references missing bank {bank}"))?;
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
                    if rgb_to_md_bgr9(reconstructed[0], reconstructed[1], reconstructed[2]) != bgr9
                    {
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
            vec![(
                usize::from(tile_index % 12) * 8,
                usize::from(tile_index / 12) * 8,
            )]
        }
    }
}

/// Returns the source ChipSet 8x8 pixel regions for one normalized map tile identity.
/// C-animation identities return one region per source frame in runtime order.
pub fn source_tile_regions(source: PaletteTileSource) -> Vec<(usize, usize)> {
    source_regions(source)
}

#[cfg(test)]
mod tests {
    use super::{
        ScenePaletteImageRegionV1, adapt_scene_palette_plan_v3, apply_scene_palette_plan,
        apply_scene_palette_plan_to_image_regions_v3, collect_scene_palette_image_regions,
        collect_scene_palette_request, render_scene_palette_preview_rgb, source_regions,
    };
    use crate::resolver::{AssetCategory, AssetOrigin, DecodedAssetImage};
    use sgd_maker_md_gfx::{
        PaletteTileRegionV1, plan_scene_palettes_quantized, plan_scene_palettes_v3,
    };
    use sgd_maker_md_map::MapSource;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    #[test]
    fn v3_region_application_remaps_indices_and_keeps_bank_assignment_per_tile() {
        let image = DecodedAssetImage {
            category: AssetCategory::CharSet,
            name: "scene-v3-probe".to_owned(),
            width: 16,
            height: 8,
            palette_rgb: vec![[0, 0, 0], [32, 64, 96], [160, 128, 64]],
            indices: (0..128)
                .map(|offset| match offset % 3 {
                    0 => 1,
                    1 => 2,
                    _ => 0,
                })
                .collect(),
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: "v3-probe-sha256".to_owned(),
        };
        let regions = [ScenePaletteImageRegionV1 {
            image: &image,
            region: PaletteTileRegionV1::ImageRegion,
            x: 0,
            y: 0,
            width: image.width,
            height: image.height,
            source_tile_index_base: 0,
            allowed_bank_mask: 0b0010,
            priority: 255,
        }];
        let request =
            collect_scene_palette_image_regions("v3-apply-probe", &regions).expect("v3 request");
        let plan = plan_scene_palettes_v3(&request).expect("v3 plan");
        let applied = apply_scene_palette_plan_to_image_regions_v3(&request, &plan, &regions)
            .expect("v3 region application");

        assert_eq!(applied.palette_ids_by_tile.len(), 2);
        assert!(applied.palette_ids_by_tile.values().all(|bank| *bank == 1));
        assert_eq!(
            applied
                .image_for(&image)
                .expect("applied image")
                .indices
                .len(),
            128
        );
        assert!(
            applied
                .image_for(&image)
                .expect("applied image")
                .indices
                .contains(&0)
        );
        assert!(
            applied
                .image_for(&image)
                .expect("applied image")
                .indices
                .iter()
                .all(|index| *index <= 2)
        );
        assert_eq!(image.indices[2], 0, "source image remains immutable");
    }

    #[test]
    fn v3_region_application_rejects_changed_source_histograms_and_forbidden_banks() {
        let image = DecodedAssetImage {
            category: AssetCategory::Monster,
            name: "scene-v3-guard".to_owned(),
            width: 8,
            height: 8,
            palette_rgb: vec![[0, 0, 0], [32, 64, 96]],
            indices: vec![1; 64],
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: "v3-guard-sha256".to_owned(),
        };
        let regions = [ScenePaletteImageRegionV1 {
            image: &image,
            region: PaletteTileRegionV1::ImageRegion,
            x: 0,
            y: 0,
            width: 8,
            height: 8,
            source_tile_index_base: 0,
            allowed_bank_mask: 0b0100,
            priority: 1,
        }];
        let request =
            collect_scene_palette_image_regions("v3-guard", &regions).expect("v3 request");
        let plan = plan_scene_palettes_v3(&request).expect("v3 plan");

        let mut changed_request = request.clone();
        changed_request.tiles[0].color_histogram[0].1 += 1;
        assert!(
            apply_scene_palette_plan_to_image_regions_v3(&changed_request, &plan, &regions)
                .expect_err("request must remain bound to source pixels")
                .contains("no longer matches source pixels")
        );

        let mut forbidden_bank = plan;
        forbidden_bank.tiles[0].bank = 1;
        assert!(
            apply_scene_palette_plan_to_image_regions_v3(&request, &forbidden_bank, &regions)
                .expect_err("assignment must obey the scene bank mask")
                .contains("violates constraints")
        );
    }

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
        assert!(
            collection
                .request
                .tiles
                .iter()
                .all(|tile| tile.allowed_banks == 0b0011)
        );
        assert!(
            collection
                .request
                .tiles
                .iter()
                .all(|tile| tile.priority == 2)
        );
        assert_eq!(collection.request.tiles[0].opaque_bgr9.len(), 1);
        assert!(collection.request.tiles[0].has_transparency);
        assert!(
            collection.request.tiles[1..]
                .iter()
                .all(|tile| !tile.has_transparency)
        );
        assert_eq!(
            collection.quantization_request.tiles[0].color_histogram[0].1,
            63
        );
        let unreferenced_color = sgd_maker_md_gfx::rgb_to_md_bgr9(64, 96, 128);
        assert!(collection.request_v3.tiles.iter().all(|tile| {
            tile.color_histogram
                .iter()
                .all(|(color, _)| *color != unreferenced_color)
        }));
        assert_eq!(collection.request_v3.scene_id, "scene-probe");
        assert_eq!(collection.request_v3.assets.len(), 1);
        assert_eq!(
            collection.request_v3.assets[0].category,
            sgd_maker_md_gfx::PaletteAssetCategoryV1::ChipSet
        );
        assert_eq!(
            collection.request_v3.assets[0].logical_name,
            "palette-collector-probe"
        );
        assert_eq!(
            collection.request_v3.assets[0].origin,
            sgd_maker_md_gfx::PaletteAssetOriginV1::Project
        );
        assert_eq!(collection.request_v3.tiles.len(), 4);
        assert!(
            collection
                .request_v3
                .tiles
                .iter()
                .all(|tile| tile.identity.region == PaletteTileRegionV1::LowerStatic)
        );
        assert!(
            collection
                .request_v3
                .tiles
                .iter()
                .all(|tile| tile.constraints.allowed_bank_mask == 0b0011)
        );
        let plan_v3 = plan_scene_palettes_v3(&collection.request_v3).expect("v3 plan");
        assert_eq!(plan_v3.tiles.len(), 4);
        assert!(plan_v3.tiles.iter().all(|tile| {
            tile.identity.asset.logical_name == "palette-collector-probe"
                && tile.identity.region == PaletteTileRegionV1::LowerStatic
        }));
    }

    #[test]
    fn pal02_scene_request_collects_coexisting_assets_and_keeps_map_adapter_scoped() {
        let chipset = DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: "map-probe".to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0], [32, 64, 96]],
            indices: vec![1; 480 * 256],
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only/map.xyz"),
            source_sha256: "a".repeat(64),
        };
        let map = MapSource {
            id: 1,
            name: "map-probe".to_owned(),
            width: 1,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000],
            upper_layer: vec![10000],
        };
        let mut collection = collect_scene_palette_request("explore-probe", &chipset, &map, 0b0011)
            .expect("map collection");
        let mut actor_indices = vec![0; 16 * 8];
        for y in 0..8 {
            for x in 0..8 {
                actor_indices[y * 16 + x] = 1;
            }
        }
        actor_indices[7 * 16 + 15] = 2;
        let actor = DecodedAssetImage {
            category: AssetCategory::CharSet,
            name: "Actor1".to_owned(),
            width: 16,
            height: 8,
            palette_rgb: vec![[0, 0, 0], [224, 48, 32], [32, 208, 224]],
            indices: actor_indices,
            origin: AssetOrigin::RtpRoot(0),
            source_path: PathBuf::from("fixture-only/Actor1.png"),
            source_sha256: "b".repeat(64),
        };
        let actor_request = collect_scene_palette_image_regions(
            "explore-probe",
            &[ScenePaletteImageRegionV1 {
                image: &actor,
                region: PaletteTileRegionV1::SpriteFrame { frame: 7 },
                x: 0,
                y: 0,
                width: 16,
                height: 8,
                source_tile_index_base: 0,
                allowed_bank_mask: 0b0100,
                priority: 255,
            }],
        )
        .expect("actor collection");
        assert_eq!(actor_request.assets.len(), 1);
        assert_eq!(actor_request.tiles.len(), 2);
        assert_eq!(actor_request.tiles[0].constraints.allowed_bank_mask, 0b0100);
        assert_eq!(actor_request.tiles[0].constraints.priority, 255);
        assert_eq!(actor_request.tiles[0].color_histogram[0].1, 64);
        assert_eq!(
            actor_request.tiles[1].constraints.transparent_index,
            Some(0)
        );
        assert_eq!(actor_request.tiles[1].color_histogram.len(), 1);
        assert_eq!(actor_request.tiles[1].color_histogram[0].1, 1);

        collection.request_v3.assets.extend(actor_request.assets);
        collection.request_v3.tiles.extend(actor_request.tiles);
        let plan = plan_scene_palettes_v3(&collection.request_v3).expect("joint scene plan");
        assert_eq!(plan.tiles.len(), collection.request_v3.tiles.len());
        assert!(
            plan.tiles
                .iter()
                .filter(|tile| {
                    tile.identity.asset.category
                        == sgd_maker_md_gfx::PaletteAssetCategoryV1::CharSet
                })
                .all(|tile| tile.bank == 2)
        );

        let map_plan = adapt_scene_palette_plan_v3(&collection, &plan).expect("map projection");
        assert_eq!(map_plan.tiles.len(), collection.map_tile_identities.len());
        assert_eq!(map_plan.palettes, plan.palettes);
        assert_eq!(
            map_plan.total_weighted_distance,
            map_plan
                .tiles
                .iter()
                .map(|tile| tile.weighted_distance)
                .sum::<u64>()
        );
        let applied = apply_scene_palette_plan(&chipset, &collection, &map_plan)
            .expect("map assignments remain applicable");
        assert_eq!(applied.palette_ids_by_tile.len(), 4);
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
        let collection =
            collect_scene_palette_request("apply-probe", &image, &map, 1).expect("collection");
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
        let collection =
            collect_scene_palette_request("scene-contract", &image, &map, 1).expect("collection");
        let plan = plan_scene_palettes_quantized(&collection.quantization_request);

        let mut wrong_scene = plan.clone();
        wrong_scene.scene_id = "another-scene".to_owned();
        assert!(
            apply_scene_palette_plan(&image, &collection, &wrong_scene)
                .expect_err("a plan from another scene must be rejected")
                .contains("belongs to scene")
        );

        let mut forbidden_bank = plan.clone();
        forbidden_bank.tiles[0].bank = 1;
        assert!(
            apply_scene_palette_plan(&image, &collection, &forbidden_bank)
                .expect_err("a disallowed bank must be rejected")
                .contains("forbidden palette bank")
        );

        let mut changed_transparency = plan.clone();
        changed_transparency.tiles[0].has_transparency = true;
        assert!(
            apply_scene_palette_plan(&image, &collection, &changed_transparency)
                .expect_err("transparency semantics must match the request")
                .contains("transparency contract")
        );

        let mut unexpected_source_color = plan;
        unexpected_source_color.tiles[0]
            .color_indices
            .push((0x3ff, 1));
        assert!(
            apply_scene_palette_plan(&image, &collection, &unexpected_source_color)
                .expect_err("a plan cannot introduce source colors outside the request")
                .contains("exactly its requested source colors")
        );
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
            source_regions(PaletteTileSource::Autotile {
                block: 0,
                tile_index: 0
            }),
            vec![(0, 128)]
        );
        assert_eq!(
            source_regions(PaletteTileSource::Water {
                frame: 0,
                tile_index: 23
            }),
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
                assert!(
                    occupied.insert((x, y)),
                    "autotile blocks overlap at ({x},{y})"
                );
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
        assert!(
            collection
                .quantization_request
                .tiles
                .iter()
                .all(|tile| tile.allowed_banks == 0b0001)
        );
    }
}
