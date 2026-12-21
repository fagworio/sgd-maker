//! Builds versioned palette requests from the exact 8x8 ChipSet tiles referenced by a map.

use crate::resolver::DecodedAssetImage;
use sgd_maker_md_gfx::{
    SCENE_PALETTE_REQUEST_SCHEMA, ScenePaletteRequestV1, TilePaletteRequestV1, rgb_to_md_bgr9,
};
use sgd_maker_md_map::{
    LowerTileKind, MapSource, PaletteTileSource, UpperTile, decode_lower_tile, decode_upper_tile,
    resolve_autotile_quadrants, resolve_water_quadrants,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenePaletteCollectionV1 {
    pub request: ScenePaletteRequestV1,
    /// Stable request tile ID to the md-map identity used by `TilesetInput`.
    pub source_by_tile_id: BTreeMap<u32, PaletteTileSource>,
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
    let mut source_by_tile_id = BTreeMap::new();
    for (tile_id, (source, uses)) in usage.into_iter().enumerate() {
        let tile_id = tile_id as u32;
        let regions = source_regions(source);
        let mut colors = std::collections::BTreeSet::new();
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
                    colors.insert(rgb_to_md_bgr9(r, g, b));
                }
            }
        }
        requests.push(TilePaletteRequestV1 {
            tile_id,
            opaque_bgr9: colors.into_iter().collect(),
            has_transparency,
            allowed_banks: allowed_banks & 0x0f,
            priority: uses.min(usize::from(u8::MAX)) as u8,
        });
        source_by_tile_id.insert(tile_id, source);
    }

    Ok(ScenePaletteCollectionV1 {
        request: ScenePaletteRequestV1 {
            schema: SCENE_PALETTE_REQUEST_SCHEMA.to_owned(),
            scene_id: scene_id.into(),
            tiles: requests,
        },
        source_by_tile_id,
    })
}

#[cfg(test)]
mod tests {
    use super::{collect_scene_palette_request, source_regions};
    use crate::resolver::{AssetCategory, AssetOrigin, DecodedAssetImage};
    use sgd_maker_md_map::MapSource;
    use std::path::PathBuf;

    #[test]
    fn scene_palette_collection_uses_only_map_tiles_and_keeps_source_identity() {
        let mut indices = vec![1; 480 * 256];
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
    }
}

fn source_regions(source: PaletteTileSource) -> Vec<(usize, usize)> {
    match source {
        PaletteTileSource::LowerStatic { tile_index } => {
            let meta = usize::from(tile_index) / 4;
            let quadrant = usize::from(tile_index) % 4;
            if meta >= 144 {
                let block = meta - 144;
                return (0..4)
                    .map(|frame| ((3 + block) * 16 + quadrant % 2 * 8, (4 + frame) * 16 + quadrant / 2 * 8))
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
            vec![(bx * 16 + usize::from(tile_index % 6) * 8, by * 16 + usize::from(tile_index / 6) * 8)]
        }
        PaletteTileSource::Water { tile_index, .. } => {
            vec![(usize::from(tile_index % 12) * 8, usize::from(tile_index / 12) * 8)]
        }
    }
}
