use crate::resolver::DecodedAssetImage;
use crate::source_tile_regions;
use serde::Serialize;
use sgd_maker_md_map::{
    CompiledMap, LowerTileKind, MapSource, PaletteTileSource, VdpCell, decode_lower_tile,
    resolve_water_quadrants, trace_map_cells,
};

const QUADRANTS: [&str; 4] = ["top_left", "top_right", "bottom_left", "bottom_right"];
const BYTES_PER_TILE: usize = 32;
const MD_VRAM_BYTES: usize = 65_536;
const C_ANIMATION_TILE_COUNT: usize = 3 * 4 * 4;

#[derive(Debug, Serialize)]
pub struct MapTileTraceReport {
    pub project_id: String,
    pub project_revision: String,
    pub map_id: u32,
    pub map_name: String,
    pub logical_width: u32,
    pub logical_height: u32,
    pub physical_width: u32,
    pub physical_height: u32,
    pub chipset_id: u32,
    pub chipset_name: String,
    pub chipset_sha256: String,
    pub tile_user_index: u16,
    pub quadrant_order: [&'static str; 4],
    pub cells: Vec<MapCellTraceRecord>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct MapCellTraceRecord {
    pub x: u32,
    pub y: u32,
    pub lower_tile_id: u32,
    pub lower_kind: LowerTileKind,
    pub upper_tile_id: u32,
    pub upper_tile_index: u16,
    pub lower_quadrants: [MapQuadrantTrace; 4],
    pub upper_quadrants: [Option<MapQuadrantTrace>; 4],
    pub water_animation_frames: Option<Vec<MapWaterAnimationFrameTrace>>,
}

#[derive(Debug, Serialize)]
pub struct MapWaterAnimationFrameTrace {
    pub frame: u8,
    pub quadrants: [MapQuadrantTrace; 4],
}

#[derive(Debug, Serialize)]
pub struct MapQuadrantTrace {
    pub quadrant_index: u8,
    pub quadrant: &'static str,
    pub source_identity: PaletteTileSource,
    /// Source ChipSet rectangles as [x, y, width, height] in original pixels.
    pub source_chipset_regions: Vec<[u32; 4]>,
    pub source_transparent_pixel_counts: Vec<usize>,
    /// Row-major 8x8 transparency masks for every source frame (bit 0 is top-left).
    pub source_transparent_pixel_masks: Vec<u64>,
    pub compiled_cell: VdpCell,
    pub compiled_vdp_word: u16,
    pub compiled_tile_index_valid: bool,
    /// Row-major 8x8 transparency mask from the first source region (bit 0 is top-left).
    pub source_transparent_pixel_mask: Option<u64>,
    /// Compiled mask after applying the VDP H/V flips, in rendered orientation.
    pub compiled_transparent_pixel_mask: Option<u64>,
    /// Differing transparent/opaque pixels versus the first source region.
    pub transparency_mismatch_pixels: Option<u8>,
    pub compiled_transparent_pixel_counts: Vec<usize>,
    /// Runtime frame masks after VDP H/V flips; four entries for C-animation cells.
    pub compiled_transparent_pixel_masks: Option<Vec<u64>>,
    pub transparency_mismatch_pixels_by_region: Vec<Option<u8>>,
    pub compiled_transparent_pixels: Option<usize>,
    pub transparency_matches_first_region: Option<bool>,
    pub transparency_matches_all_regions: Option<bool>,
    /// Whether the runtime tile index comes from the map table or a C-animation overlay.
    pub runtime_vram_source: &'static str,
    pub runtime_vram_tile_index: u16,
    pub runtime_vram_tile_index_valid: bool,
    pub runtime_vram_byte_address: usize,
    pub runtime_vram_address_valid: bool,
}

#[derive(Clone, Copy)]
struct QuadrantTraceContext<'a> {
    original_chipset: &'a DecodedAssetImage,
    compiled_tiles: &'a [[u8; 32]],
    tile_user_index: u16,
    map_id: u32,
    x: u32,
    y: u32,
    layer: &'static str,
}

pub struct MapTileTraceInput<'a> {
    pub project_id: &'a str,
    pub project_revision: &'a str,
    pub source: &'a MapSource,
    pub compiled: &'a CompiledMap,
    pub chipset_id: u32,
    pub chipset_name: &'a str,
    pub chipset_hash: &'a str,
    pub original_chipset: &'a DecodedAssetImage,
    pub compiled_tiles: &'a [[u8; 32]],
    pub c_animation_tiles: &'a [[u8; 32]],
    pub tile_user_index: u16,
}

pub fn build_map_tile_trace(input: MapTileTraceInput<'_>) -> Result<MapTileTraceReport, String> {
    let MapTileTraceInput {
        project_id,
        project_revision,
        source,
        compiled,
        chipset_id,
        chipset_name,
        chipset_hash,
        original_chipset,
        compiled_tiles,
        c_animation_tiles,
        tile_user_index,
    } = input;
    let map_c_animation_vram_tile =
        tile_user_index
            .checked_add(u16::try_from(compiled_tiles.len()).map_err(|_| {
                "compiled map tile count exceeds u16 for C-animation VRAM".to_owned()
            })?)
            .ok_or_else(|| "C-animation VRAM base tile index overflows u16".to_owned())?;
    let has_c_animation = source.lower_layer.iter().any(|raw| {
        matches!(
            decode_lower_tile(*raw),
            Some(LowerTileKind::Animated { .. })
        )
    });
    if has_c_animation && c_animation_tiles.len() != C_ANIMATION_TILE_COUNT {
        return Err(format!(
            "map {} contains C-animation cells but the C-animation tile table has {} entries; expected {}",
            source.id,
            c_animation_tiles.len(),
            C_ANIMATION_TILE_COUNT
        ));
    }
    let cells = trace_map_cells(source, compiled)?;
    let mut diagnostics = Vec::new();
    let mut traced_cells = Vec::with_capacity(cells.len());

    for cell in cells {
        let lower_context = QuadrantTraceContext {
            original_chipset,
            compiled_tiles,
            tile_user_index,
            map_id: source.id,
            x: cell.x,
            y: cell.y,
            layer: "BG_B",
        };
        let lower_quadrants = (0..4)
            .map(|quadrant_index| {
                let animation_frame_tiles = if let LowerTileKind::Animated { block, .. } =
                    cell.lower_kind
                {
                    if usize::from(block) >= 3 {
                        return Err(format!(
                            "map_id={} cell=({}, {}) has unsupported C-animation block {}",
                            source.id, cell.x, cell.y, block
                        ));
                    }
                    let runtime_tile_index = map_c_animation_vram_tile
                        .checked_add(u16::from(block) * 4 + quadrant_index as u16)
                        .ok_or_else(|| "C-animation runtime tile index overflows u16".to_owned())?;
                    let frames = (0..4usize)
                        .map(|frame| {
                            c_animation_tiles[(usize::from(block) * 4 + frame) * 4 + quadrant_index]
                        })
                        .collect::<Vec<_>>();
                    Some((runtime_tile_index, frames))
                } else {
                    None
                };
                let (runtime_tile_override, animation_tiles) = animation_frame_tiles
                    .as_ref()
                    .map_or((None, None), |(runtime_tile, frames)| {
                        (Some(*runtime_tile), Some(frames.as_slice()))
                    });
                build_quadrant_trace(
                    quadrant_index,
                    cell.lower_sources[quadrant_index],
                    cell.lower_quadrants[quadrant_index],
                    runtime_tile_override,
                    animation_tiles,
                    &lower_context,
                    &mut diagnostics,
                )
            })
            .collect::<Result<Vec<_>, String>>()?;
        let lower_quadrants = four(lower_quadrants, "lower map quadrants")?;
        let upper_context = QuadrantTraceContext {
            layer: "BG_A",
            ..lower_context
        };
        let upper_quadrants = (0..4)
            .map(|quadrant_index| {
                let Some(source_identity) = cell.upper_sources[quadrant_index] else {
                    if cell.upper_quadrants[quadrant_index] != VdpCell::EMPTY {
                        diagnostics.push(format!(
                            "map_id={} cell=({}, {}) layer=BG_A quadrant={} has a compiled cell without source identity",
                            source.id, cell.x, cell.y, QUADRANTS[quadrant_index]
                        ));
                    }
                    return Ok(None);
                };
                build_quadrant_trace(
                    quadrant_index,
                    source_identity,
                    cell.upper_quadrants[quadrant_index],
                    None,
                    None,
                    &upper_context,
                    &mut diagnostics,
                )
                .map(Some)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let upper_quadrants = four(upper_quadrants, "upper map quadrants")?;

        let water_animation_frames = match (cell.lower_kind, cell.water_animation_frames) {
            (
                LowerTileKind::Water {
                    water_type,
                    deep_mask,
                    pattern,
                },
                Some(compiled_frames),
            ) => {
                let mut frames = Vec::with_capacity(3);
                let water_context = QuadrantTraceContext {
                    layer: "BG_B/water_animation",
                    ..lower_context
                };
                for frame in 0..3u8 {
                    let tile_indices = resolve_water_quadrants(
                        water_type, deep_mask, pattern, frame,
                    )
                    .ok_or_else(|| {
                        format!("map {} trace cannot resolve water frame {frame}", source.id)
                    })?;
                    let quadrants = (0..4)
                        .map(|quadrant_index| {
                            let source_identity = PaletteTileSource::Water {
                                frame,
                                tile_index: tile_indices[quadrant_index],
                            };
                            build_quadrant_trace(
                                quadrant_index,
                                source_identity,
                                compiled_frames[usize::from(frame)][quadrant_index],
                                None,
                                None,
                                &water_context,
                                &mut diagnostics,
                            )
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    let quadrants = four(quadrants, "water animation quadrants")?;
                    frames.push(MapWaterAnimationFrameTrace { frame, quadrants });
                }
                Some(frames)
            }
            (LowerTileKind::Water { .. }, None) => {
                diagnostics.push(format!(
                    "map_id={} cell=({}, {}) is water but has no compiled animation frames",
                    source.id, cell.x, cell.y
                ));
                None
            }
            (_, Some(_)) => {
                diagnostics.push(format!(
                    "map_id={} cell=({}, {}) has water animation frames but is not a water tile",
                    source.id, cell.x, cell.y
                ));
                None
            }
            (_, None) => None,
        };

        traced_cells.push(MapCellTraceRecord {
            x: cell.x,
            y: cell.y,
            lower_tile_id: cell.lower_tile_id,
            lower_kind: cell.lower_kind,
            upper_tile_id: cell.upper_tile_id,
            upper_tile_index: cell.upper_tile_index,
            lower_quadrants,
            upper_quadrants,
            water_animation_frames,
        });
    }

    Ok(MapTileTraceReport {
        project_id: project_id.to_owned(),
        project_revision: project_revision.to_owned(),
        map_id: source.id,
        map_name: source.name.clone(),
        logical_width: source.width,
        logical_height: source.height,
        physical_width: compiled.physical_width,
        physical_height: compiled.physical_height,
        chipset_id,
        chipset_name: chipset_name.to_owned(),
        chipset_sha256: chipset_hash.to_owned(),
        tile_user_index,
        quadrant_order: QUADRANTS,
        cells: traced_cells,
        diagnostics,
    })
}

fn build_quadrant_trace(
    quadrant_index: usize,
    source_identity: PaletteTileSource,
    compiled_cell: VdpCell,
    runtime_vram_tile_override: Option<u16>,
    compiled_animation_frame_tiles: Option<&[[u8; 32]]>,
    context: &QuadrantTraceContext<'_>,
    diagnostics: &mut Vec<String>,
) -> Result<MapQuadrantTrace, String> {
    let QuadrantTraceContext {
        original_chipset,
        compiled_tiles,
        tile_user_index,
        map_id,
        x,
        y,
        layer,
    } = *context;
    let regions = source_tile_regions(source_identity)
        .into_iter()
        .map(|(region_x, region_y)| {
            let rect = [region_x as u32, region_y as u32, 8, 8];
            let end_x = region_x.checked_add(8).ok_or("ChipSet region x overflow")?;
            let end_y = region_y.checked_add(8).ok_or("ChipSet region y overflow")?;
            if end_x > original_chipset.width || end_y > original_chipset.height {
                return Err(format!(
                    "map_id={map_id} cell=({x},{y}) layer={layer} source region ({region_x},{region_y}) exceeds ChipSet {}x{}",
                    original_chipset.width, original_chipset.height
                ));
            }
            Ok((
                rect,
                source_transparency_mask(original_chipset, region_x, region_y),
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if regions.is_empty() {
        return Err(format!(
            "map_id={map_id} has empty source region for {source_identity:?}"
        ));
    }
    let source_chipset_regions = regions.iter().map(|(rect, _)| *rect).collect::<Vec<_>>();
    let source_transparent_pixel_masks = regions.iter().map(|(_, mask)| *mask).collect::<Vec<_>>();
    let source_transparent_pixel_counts = source_transparent_pixel_masks
        .iter()
        .map(|mask| mask.count_ones() as usize)
        .collect::<Vec<_>>();
    let source_transparent_pixel_mask = source_transparent_pixel_masks.first().copied();

    let tile_index = usize::from(compiled_cell.tile_index);
    let compiled_tile_index_valid =
        tile_index < compiled_tiles.len() && compiled_cell.tile_index < 2048;
    let compiled_transparent_pixel_masks = if let Some(animation_frames) =
        compiled_animation_frame_tiles
    {
        if animation_frames.len() != source_transparent_pixel_masks.len() {
            return Err(format!(
                "map_id={map_id} cell=({x},{y}) layer={layer} quadrant={} has {} C-animation tiles for {} source frames",
                QUADRANTS[quadrant_index],
                animation_frames.len(),
                source_transparent_pixel_masks.len()
            ));
        }
        Some(
            animation_frames
                .iter()
                .map(|tile| {
                    compiled_transparency_mask(tile, compiled_cell.h_flip, compiled_cell.v_flip)
                })
                .collect::<Vec<_>>(),
        )
    } else {
        compiled_tiles.get(tile_index).map(|tile| {
            vec![compiled_transparency_mask(
                tile,
                compiled_cell.h_flip,
                compiled_cell.v_flip,
            )]
        })
    };
    let compiled_transparent_pixel_mask = compiled_transparent_pixel_masks
        .as_ref()
        .and_then(|masks| masks.first().copied());
    let compiled_transparent_pixel_counts = compiled_transparent_pixel_masks
        .as_ref()
        .map(|masks| {
            masks
                .iter()
                .map(|mask| mask.count_ones() as usize)
                .collect()
        })
        .unwrap_or_default();
    let compiled_transparent_pixels =
        compiled_transparent_pixel_mask.map(|mask| mask.count_ones() as usize);
    let transparency_mismatch_pixels_by_region = source_transparent_pixel_masks
        .iter()
        .enumerate()
        .map(|(index, source_mask)| {
            compiled_transparent_pixel_masks
                .as_ref()
                .and_then(|compiled_masks| compiled_masks.get(index))
                .map(|compiled_mask| (compiled_mask ^ source_mask).count_ones() as u8)
        })
        .collect::<Vec<_>>();
    let transparency_mismatch_pixels = transparency_mismatch_pixels_by_region
        .first()
        .copied()
        .flatten();
    let transparency_matches_first_region =
        transparency_mismatch_pixels.map(|mismatch_pixels| mismatch_pixels == 0);
    let transparency_matches_all_regions = compiled_transparent_pixel_masks.as_ref().map(|masks| {
        masks.len() == source_transparent_pixel_masks.len()
            && transparency_mismatch_pixels_by_region
                .iter()
                .all(|mismatch| *mismatch == Some(0))
    });
    if !compiled_tile_index_valid {
        diagnostics.push(format!(
            "map_id={map_id} cell=({x},{y}) layer={layer} quadrant={} references invalid compiled tile index {} (tile_count={})",
            QUADRANTS[quadrant_index], compiled_cell.tile_index, compiled_tiles.len()
        ));
    }
    if transparency_matches_all_regions == Some(false) {
        diagnostics.push(format!(
            "map_id={map_id} cell=({x},{y}) layer={layer} quadrant={} transparency differs between source and compiled frame tiles",
            QUADRANTS[quadrant_index]
        ));
    }
    if compiled_cell.palette_id >= 4 {
        diagnostics.push(format!(
            "map_id={map_id} cell=({x},{y}) layer={layer} quadrant={} has invalid VDP palette bank {}",
            QUADRANTS[quadrant_index], compiled_cell.palette_id
        ));
    }

    let runtime_vram_source = if runtime_vram_tile_override.is_some() {
        "c_animation_overlay"
    } else {
        "map_tile_table"
    };
    let runtime_vram_tile_index = runtime_vram_tile_override
        .unwrap_or_else(|| tile_user_index.saturating_add(compiled_cell.tile_index));
    let runtime_vram_tile_index_valid = runtime_vram_tile_index < 2048;
    let runtime_vram_byte_address = usize::from(runtime_vram_tile_index) * BYTES_PER_TILE;
    let runtime_vram_address_valid = runtime_vram_tile_index_valid
        && runtime_vram_byte_address + BYTES_PER_TILE <= MD_VRAM_BYTES;
    if !runtime_vram_address_valid {
        diagnostics.push(format!(
            "map_id={map_id} cell=({x},{y}) layer={layer} quadrant={} runtime tile {} from {runtime_vram_source} exceeds Mega Drive VRAM bounds",
            QUADRANTS[quadrant_index], runtime_vram_tile_index
        ));
    }

    Ok(MapQuadrantTrace {
        quadrant_index: quadrant_index as u8,
        quadrant: QUADRANTS[quadrant_index],
        source_identity,
        source_chipset_regions,
        source_transparent_pixel_counts,
        source_transparent_pixel_masks,
        compiled_cell,
        compiled_vdp_word: compiled_cell.to_vdp_word(),
        compiled_tile_index_valid,
        source_transparent_pixel_mask,
        compiled_transparent_pixel_mask,
        transparency_mismatch_pixels,
        compiled_transparent_pixel_counts,
        compiled_transparent_pixel_masks,
        transparency_mismatch_pixels_by_region,
        compiled_transparent_pixels,
        transparency_matches_first_region,
        transparency_matches_all_regions,
        runtime_vram_source,
        runtime_vram_tile_index,
        runtime_vram_tile_index_valid,
        runtime_vram_byte_address,
        runtime_vram_address_valid,
    })
}

fn four<T>(values: Vec<T>, label: &str) -> Result<[T; 4], String> {
    values
        .try_into()
        .map_err(|_| format!("{label} did not contain exactly four entries"))
}

fn source_transparency_mask(image: &DecodedAssetImage, x: usize, y: usize) -> u64 {
    let mut mask = 0u64;
    for row in 0..8 {
        for column in 0..8 {
            if image.indices[(y + row) * image.width + x + column] == 0 {
                mask |= 1u64 << (row * 8 + column);
            }
        }
    }
    mask
}

fn compiled_transparency_mask(tile: &[u8; 32], h_flip: bool, v_flip: bool) -> u64 {
    let mut mask = 0u64;
    for row in 0..8 {
        for column in 0..8 {
            let source_row = if v_flip { 7 - row } else { row };
            let source_column = if h_flip { 7 - column } else { column };
            let packed = tile[source_row * 4 + source_column / 2];
            let pixel = if source_column % 2 == 0 {
                packed >> 4
            } else {
                packed & 0x0f
            };
            if pixel == 0 {
                mask |= 1u64 << (row * 8 + column);
            }
        }
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::{MapTileTraceInput, build_map_tile_trace};
    use crate::resolver::{AssetCategory, AssetOrigin, DecodedAssetImage};
    use sgd_maker_md_map::{ChipsetSpec, MapSource, PaletteTileSource, TilesetInput, compile_maps};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn compile_fixture_map(map: &MapSource) -> (sgd_maker_md_map::CompiledMap, Vec<[u8; 32]>) {
        let chipset = ChipsetSpec {
            id: 1,
            name: "Trace fixture".to_owned(),
            chipset_name: "Interior".to_owned(),
            lower_masks: vec![0x0f; 162],
            upper_masks: vec![0x1f; 144],
        };
        let lower = vec![1u8; 192 * 256];
        let upper = vec![0u8; 16 * 16];
        let water = vec![0u8; 96 * 128];
        let autotiles = BTreeMap::new();
        let compiled = compile_maps(
            &[map],
            &BTreeMap::from([(1, chipset)]),
            &TilesetInput {
                lower_sheet_width: 192,
                lower_sheet_height: 256,
                lower_sheet_indices: &lower,
                upper_sheet_width: 16,
                upper_sheet_height: 16,
                upper_sheet_indices: &upper,
                autotile_blocks: &autotiles,
                water_sheet_indices: &water,
                palette_id: 0,
                palette_ids_by_tile: None,
            },
        )
        .expect("source map compiles");
        let tiles = compiled
            .unique_tiles
            .iter()
            .map(|tile| tile.bytes)
            .collect::<Vec<_>>();
        (compiled.maps[0].clone(), tiles)
    }

    fn fixture() -> (
        MapSource,
        sgd_maker_md_map::CompiledMap,
        Vec<[u8; 32]>,
        DecodedAssetImage,
    ) {
        let map = MapSource {
            id: 1,
            name: "Trace fixture".to_owned(),
            width: 1,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000],
            upper_layer: vec![10000],
        };
        let (compiled, tiles) = compile_fixture_map(&map);
        let mut indices = vec![0u8; 480 * 256];
        for y in 0..16 {
            indices[y * 480 + 192..y * 480 + 208].fill(1);
        }
        let source_chipset = DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: "Interior".to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0], [255, 0, 0]],
            indices,
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture/ChipSet/Interior.png"),
            source_sha256: "fixture-chipset-sha256".to_owned(),
        };
        (map, compiled, tiles, source_chipset)
    }

    #[test]
    fn map_trace_records_source_region_quadrants_vdp_words_and_vram_address() {
        let (map, compiled, tiles, chipset) = fixture();
        let report = build_map_tile_trace(MapTileTraceInput {
            project_id: "fixture-project",
            project_revision: "fixture-revision",
            source: &map,
            compiled: &compiled,
            chipset_id: 1,
            chipset_name: "Interior",
            chipset_hash: &chipset.source_sha256,
            original_chipset: &chipset,
            compiled_tiles: &tiles,
            c_animation_tiles: &[],
            tile_user_index: 16,
        })
        .expect("all source and compiled map quadrants are traceable");

        assert_eq!(report.cells.len(), 1);
        assert_eq!(
            report.cells[0].lower_quadrants[0].source_identity,
            PaletteTileSource::LowerStatic { tile_index: 0 }
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].source_chipset_regions[0],
            [192, 0, 8, 8]
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].runtime_vram_tile_index,
            17
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].runtime_vram_byte_address,
            17 * 32
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].source_transparent_pixel_counts,
            [0]
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].compiled_transparent_pixels,
            Some(0)
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].transparency_matches_first_region,
            Some(true)
        );
        assert!(report.diagnostics.is_empty());
    }

    #[test]
    fn map_trace_flags_source_to_compiled_transparency_mismatch() {
        let (map, compiled, tiles, mut chipset) = fixture();
        for y in 0..8 {
            chipset.indices[y * 480 + 192..y * 480 + 200].fill(0);
        }
        let report = build_map_tile_trace(MapTileTraceInput {
            project_id: "fixture-project",
            project_revision: "fixture-revision",
            source: &map,
            compiled: &compiled,
            chipset_id: 1,
            chipset_name: "Interior",
            chipset_hash: &chipset.source_sha256,
            original_chipset: &chipset,
            compiled_tiles: &tiles,
            c_animation_tiles: &[],
            tile_user_index: 16,
        })
        .expect("transparency mismatch is diagnostic, not silently ignored");

        assert_eq!(
            report.cells[0].lower_quadrants[0].source_transparent_pixel_counts,
            [64]
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].transparency_matches_first_region,
            Some(false)
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|message| message.contains("transparency differs"))
        );
    }

    #[test]
    fn map_trace_flags_displaced_transparency_with_equal_pixel_counts() {
        let (map, compiled, mut tiles, mut chipset) = fixture();
        chipset.indices[192] = 0;
        let tile_index = usize::from(compiled.bg_b_cells[0].tile_index);
        tiles[tile_index] = [0x11; 32];
        tiles[tile_index][0] = 0x10;

        let report = build_map_tile_trace(MapTileTraceInput {
            project_id: "fixture-project",
            project_revision: "fixture-revision",
            source: &map,
            compiled: &compiled,
            chipset_id: 1,
            chipset_name: "Interior",
            chipset_hash: &chipset.source_sha256,
            original_chipset: &chipset,
            compiled_tiles: &tiles,
            c_animation_tiles: &[],
            tile_user_index: 16,
        })
        .expect("equal-count but displaced transparency must be diagnosed");

        assert_eq!(
            report.cells[0].lower_quadrants[0].source_transparent_pixel_counts,
            [1]
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].compiled_transparent_pixels,
            Some(1)
        );
        assert_eq!(
            report.cells[0].lower_quadrants[0].transparency_matches_first_region,
            Some(false)
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|message| message.contains("transparency differs"))
        );
    }

    #[test]
    fn map_trace_applies_vdp_hflip_when_comparing_transparency_masks() {
        let (map, mut compiled, mut tiles, mut chipset) = fixture();
        chipset.indices[192] = 0;
        let mut tile = [0x11; 32];
        tile[31] = 0x10;
        tiles.push(tile);
        compiled.bg_b_cells[0].tile_index = (tiles.len() - 1) as u16;
        compiled.bg_b_cells[0].h_flip = true;
        compiled.bg_b_cells[0].v_flip = true;

        let report = build_map_tile_trace(MapTileTraceInput {
            project_id: "fixture-project",
            project_revision: "fixture-revision",
            source: &map,
            compiled: &compiled,
            chipset_id: 1,
            chipset_name: "Interior",
            chipset_hash: &chipset.source_sha256,
            original_chipset: &chipset,
            compiled_tiles: &tiles,
            c_animation_tiles: &[],
            tile_user_index: 16,
        })
        .expect("VDP H/V flips are applied before comparing tile transparency masks");

        let quadrant = &report.cells[0].lower_quadrants[0];
        assert_eq!(quadrant.source_transparent_pixel_counts, [1]);
        assert_eq!(quadrant.compiled_transparent_pixels, Some(1));
        assert_eq!(quadrant.transparency_matches_first_region, Some(true));
        assert_eq!(quadrant.transparency_mismatch_pixels, Some(0));
    }

    #[test]
    fn c_animation_trace_uses_runtime_vram_slots_and_checks_all_frames() {
        let (mut map, _, _, chipset) = fixture();
        map.lower_layer[0] = 3052;
        let (compiled, tiles) = compile_fixture_map(&map);
        let c_animation_tiles = vec![[0u8; 32]; 3 * 4 * 4];

        let missing_animation_tiles = build_map_tile_trace(MapTileTraceInput {
            project_id: "fixture-project",
            project_revision: "fixture-revision",
            source: &map,
            compiled: &compiled,
            chipset_id: 1,
            chipset_name: "Interior",
            chipset_hash: &chipset.source_sha256,
            original_chipset: &chipset,
            compiled_tiles: &tiles,
            c_animation_tiles: &[],
            tile_user_index: 16,
        })
        .expect_err("animated maps require the actual C-animation frame table");
        assert!(missing_animation_tiles.contains("C-animation tile table"));

        let report = build_map_tile_trace(MapTileTraceInput {
            project_id: "fixture-project",
            project_revision: "fixture-revision",
            source: &map,
            compiled: &compiled,
            chipset_id: 1,
            chipset_name: "Interior",
            chipset_hash: &chipset.source_sha256,
            original_chipset: &chipset,
            compiled_tiles: &tiles,
            c_animation_tiles: &c_animation_tiles,
            tile_user_index: 16,
        })
        .expect("animated map trace resolves runtime frame tiles");

        let quadrant = &report.cells[0].lower_quadrants[0];
        assert_eq!(quadrant.runtime_vram_source, "c_animation_overlay");
        assert_eq!(
            quadrant.runtime_vram_tile_index,
            16 + tiles.len() as u16 + 4
        );
        assert!(quadrant.runtime_vram_tile_index_valid);
        assert_eq!(
            quadrant.transparency_mismatch_pixels_by_region,
            [Some(0); 4]
        );
        assert_eq!(quadrant.transparency_matches_all_regions, Some(true));
    }
}
