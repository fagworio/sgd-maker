use crate::audit::{ChipsetSpec, LowerTileKind, MapSource, decode_lower_tile, decode_upper_tile};
use crate::autotile::{resolve_autotile_quadrants, resolve_water_quadrants};
use crate::collision::{CollisionMatrix, build_collision_matrix};
use serde::{Deserialize, Serialize};
use sgd_maker_md_gfx::{Tile8x8, TileRef, deduplicate_tiles_with_flips, slice_16x16_to_8x8};
use std::collections::BTreeMap;

/// A single 8x8 VDP nametable cell referencing a deduplicated physical tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VdpCell {
    pub tile_index: u16,
    pub palette_id: u8,
    pub h_flip: bool,
    pub v_flip: bool,
    pub high_priority: bool,
}

impl VdpCell {
    pub const EMPTY: Self = Self {
        tile_index: 0,
        palette_id: 0,
        h_flip: false,
        v_flip: false,
        high_priority: false,
    };

    /// Encodes the 16-bit Mega Drive VDP nametable word:
    /// `PCCVHAAAAAAAAAAA` (bit 15 = priority, bits 14..13 = palette, 12 = VFlip, 11 = HFlip, 10..0 = tile_index).
    pub fn to_vdp_word(self) -> u16 {
        let pri = if self.high_priority { 1u16 << 15 } else { 0 };
        let pal = (u16::from(self.palette_id) & 0x03) << 13;
        let vf = if self.v_flip { 1u16 << 12 } else { 0 };
        let hf = if self.h_flip { 1u16 << 11 } else { 0 };
        let idx = self.tile_index & 0x07ff;
        pri | pal | vf | hf | idx
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterAnimationCell {
    pub x: u16,
    pub y: u16,
    pub frames: [[VdpCell; 4]; 3],
}

/// Compiled Mega Drive map ready for SGDK VDP plane rendering and collision checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledMap {
    pub id: u32,
    pub name: String,
    /// Logical width/height in RM2K3 16x16 metatiles.
    pub logical_width: u32,
    pub logical_height: u32,
    /// Physical width/height in Mega Drive 8x8 VDP tiles (`logical * 2`).
    pub physical_width: u32,
    pub physical_height: u32,
    /// `BG_B` nametable (`physical_width * physical_height`), row-major.
    pub bg_b_cells: Vec<VdpCell>,
    /// Source tile identity for each `BG_B` quadrant, aligned with `bg_b_cells`.
    #[serde(default)]
    pub bg_b_sources: Vec<PaletteTileSource>,
    /// `BG_A` nametable (`physical_width * physical_height`), row-major.
    pub bg_a_cells: Vec<VdpCell>,
    /// Source identity for each `BG_A` quadrant; `None` denotes an empty upper tile.
    #[serde(default)]
    pub bg_a_sources: Vec<Option<PaletteTileSource>>,
    /// Collision matrix (`logical_width * logical_height`) from ChipSet passability.
    pub collision: CollisionMatrix,
    pub high_priority_upper_tiles: usize,
    pub transparent_upper_cells: usize,
    pub water_animation_cells: Vec<WaterAnimationCell>,
}

/// Compiled tileset + multiple maps sharing deduplicated 8x8 4bpp tiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledMapSet {
    pub unique_tiles: Vec<Tile8x8>,
    pub raw_8x8_count: usize,
    pub maps: Vec<CompiledMap>,
}

/// Input tileset sheet (quantized 4bpp indices) partitioned into RM2K3 logical tiles:
/// - `autotile_sheets`: optional 48x64 (6x8 subtiles) sheets keyed by autotile block `0..12`.
/// - `lower_static_sheet`: 16x16 metatiles for `5000..=5143` (width must be multiple of 16).
/// - `upper_static_sheet`: 16x16 metatiles for `10000..=10143` (index 0 = transparent empty tile).
pub struct TilesetInput<'a> {
    pub lower_sheet_width: usize,
    pub lower_sheet_height: usize,
    pub lower_sheet_indices: &'a [u8],
    pub upper_sheet_width: usize,
    pub upper_sheet_height: usize,
    pub upper_sheet_indices: &'a [u8],
    pub autotile_blocks: &'a BTreeMap<u8, Vec<u8>>,
    /// RM2K3 water region A1/A2/B (96x128 indexed pixels from the ChipSet).
    pub water_sheet_indices: &'a [u8],
    /// Default VDP palette used when a source tile has no explicit bank assignment.
    pub palette_id: u8,
    /// Optional bank assignments keyed by stable source-sheet tile identity. This distinguishes
    /// identical 4bpp index patterns that refer to different colors in different palettes.
    pub palette_ids_by_tile: Option<&'a BTreeMap<PaletteTileSource, u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PaletteTileSource {
    LowerStatic { tile_index: u16 },
    UpperStatic { tile_index: u16 },
    Autotile { block: u8, tile_index: u8 },
    Water { frame: u8, tile_index: u8 },
}

fn palette_id_for_tile(
    source: PaletteTileSource,
    tileset: &TilesetInput<'_>,
) -> Result<u8, String> {
    let palette_id = tileset
        .palette_ids_by_tile
        .and_then(|assignments| assignments.get(&source).copied())
        .unwrap_or(tileset.palette_id);
    if palette_id >= 4 {
        return Err(format!(
            "palette id {palette_id} for a map tile is outside the VDP range 0..=3"
        ));
    }
    Ok(palette_id)
}

fn static_tile_sources(meta_index: u16, upper: bool) -> [PaletteTileSource; 4] {
    std::array::from_fn(|quadrant| {
        let tile_index = meta_index * 4 + quadrant as u16;
        if upper {
            PaletteTileSource::UpperStatic { tile_index }
        } else {
            PaletteTileSource::LowerStatic { tile_index }
        }
    })
}

fn blank_transparent_tile() -> Tile8x8 {
    Tile8x8 { bytes: [0u8; 32] }
}

fn extract_8x8_from_sheet(
    width: usize,
    indices: &[u8],
    tile_col: usize,
    tile_row: usize,
) -> Result<Tile8x8, String> {
    let mut bytes = [0u8; 32];
    for py in 0..8 {
        let sy = tile_row * 8 + py;
        for px in 0..4 {
            let sx = tile_col * 8 + px * 2;
            let idx = sy * width + sx;
            let left = *indices
                .get(idx)
                .ok_or_else(|| format!("tileset pixel ({sx},{sy}) out of bounds"))?;
            let right = *indices
                .get(idx + 1)
                .ok_or_else(|| format!("tileset pixel ({},{sy}) out of bounds", sx + 1))?;
            bytes[py * 4 + px] = ((left & 0x0f) << 4) | (right & 0x0f);
        }
    }
    Ok(Tile8x8 { bytes })
}

fn metatile_subtiles_from_sheet(
    width: usize,
    height: usize,
    indices: &[u8],
    meta_index: usize,
) -> Result<[Tile8x8; 4], String> {
    let cols_16 = width / 16;
    if cols_16 == 0 || height < 16 {
        return Err("tileset sheet must be at least 16x16".to_owned());
    }
    let mx = meta_index % cols_16;
    let my = meta_index / cols_16;
    if (my + 1) * 16 > height {
        return Err(format!("metatile index {meta_index} exceeds sheet height"));
    }
    // Slice via md-gfx to keep 16x16->8x8 slicing consistent across MD02/MD03
    let mut patch = vec![0u8; 16 * 16];
    for py in 0..16 {
        let src_start = (my * 16 + py) * width + mx * 16;
        patch[py * 16..(py + 1) * 16].copy_from_slice(&indices[src_start..src_start + 16]);
    }
    let subtiles = slice_16x16_to_8x8(16, 16, &patch)?;
    Ok([
        subtiles[0].clone(),
        subtiles[1].clone(),
        subtiles[2].clone(),
        subtiles[3].clone(),
    ])
}

fn autotile_subtiles(
    block: u8,
    autotile_id: u8,
    autotile_blocks: &BTreeMap<u8, Vec<u8>>,
) -> Result<[Tile8x8; 4], String> {
    let sheet = autotile_blocks
        .get(&block)
        .ok_or_else(|| format!("missing autotile block {block}"))?;
    if sheet.len() != 48 * 64 {
        return Err(format!(
            "autotile block {block} expected 48x64 (3072) pixels, got {}",
            sheet.len()
        ));
    }
    let quads = resolve_autotile_quadrants(autotile_id);
    Ok([
        extract_8x8_from_sheet(48, sheet, (quads[0] % 6) as usize, (quads[0] / 6) as usize)?,
        extract_8x8_from_sheet(48, sheet, (quads[1] % 6) as usize, (quads[1] / 6) as usize)?,
        extract_8x8_from_sheet(48, sheet, (quads[2] % 6) as usize, (quads[2] / 6) as usize)?,
        extract_8x8_from_sheet(48, sheet, (quads[3] % 6) as usize, (quads[3] / 6) as usize)?,
    ])
}

fn water_subtiles(
    water_type: u8,
    deep_mask: u8,
    pattern: u8,
    frame: u8,
    water_sheet_indices: &[u8],
) -> Result<[Tile8x8; 4], String> {
    const WIDTH: usize = 96;
    const HEIGHT: usize = 128;
    if water_sheet_indices.len() != WIDTH * HEIGHT {
        return Err(format!(
            "RM2K3 water sheet expected {WIDTH}x{HEIGHT} indexed pixels, got {}",
            water_sheet_indices.len()
        ));
    }
    let quarters = resolve_water_quadrants(water_type, deep_mask, pattern, frame)
        .ok_or_else(|| format!("unsupported RM2K3 water pattern {pattern}"))?;
    Ok([
        extract_8x8_from_sheet(
            WIDTH,
            water_sheet_indices,
            quarters[0] as usize % 12,
            quarters[0] as usize / 12,
        )?,
        extract_8x8_from_sheet(
            WIDTH,
            water_sheet_indices,
            quarters[1] as usize % 12,
            quarters[1] as usize / 12,
        )?,
        extract_8x8_from_sheet(
            WIDTH,
            water_sheet_indices,
            quarters[2] as usize % 12,
            quarters[2] as usize / 12,
        )?,
        extract_8x8_from_sheet(
            WIDTH,
            water_sheet_indices,
            quarters[3] as usize % 12,
            quarters[3] as usize / 12,
        )?,
    ])
}

/// Compiles a list of RM2K3 maps + ChipSet specs into deduplicated 8x8 4bpp tiles,
/// `BG_B`/`BG_A` nametables, and ChipSet-derived collision matrices.
pub fn compile_maps(
    maps: &[&MapSource],
    chipsets: &BTreeMap<u32, ChipsetSpec>,
    tileset: &TilesetInput<'_>,
) -> Result<CompiledMapSet, String> {
    // Tile 0 is reserved as the transparent empty tile in VRAM.
    let default_palette = if tileset.palette_id < 4 {
        tileset.palette_id
    } else {
        return Err(format!(
            "default map palette id {} is outside the VDP range 0..=3",
            tileset.palette_id
        ));
    };
    let mut raw_tiles: Vec<(Tile8x8, u8)> = vec![(blank_transparent_tile(), default_palette)];

    struct PendingMap {
        id: u32,
        name: String,
        w: u32,
        h: u32,
        collision: CollisionMatrix,
        bg_b_raw_indices: Vec<usize>,
        bg_b_sources: Vec<Option<PaletteTileSource>>,
        bg_a_raw_indices: Vec<(usize, bool)>,
        bg_a_sources: Vec<Option<PaletteTileSource>>,
        water_animation_raw: Vec<(u16, u16, [[usize; 4]; 3])>,
        high_priority_upper_tiles: usize,
        transparent_upper_cells: usize,
    }

    let mut pending = Vec::with_capacity(maps.len());

    for map in maps {
        let chipset = chipsets
            .get(&map.chipset_id)
            .ok_or_else(|| format!("missing chipset {} for map {}", map.chipset_id, map.id))?;
        let collision = build_collision_matrix(map, chipset)?;
        let pw = (map.width * 2) as usize;
        let ph = (map.height * 2) as usize;
        let mut bg_b_raw_indices = vec![0usize; pw * ph];
        let mut bg_b_sources = vec![None; pw * ph];
        let mut bg_a_raw_indices = vec![(0usize, false); pw * ph];
        let mut bg_a_sources = vec![None; pw * ph];
        let mut water_animation_raw = Vec::new();
        let mut high_priority_upper_tiles = 0usize;
        let mut transparent_upper_cells = 0usize;

        for my in 0..(map.height as usize) {
            for mx in 0..(map.width as usize) {
                let cell_idx = my * (map.width as usize) + mx;
                let lower_raw = map.lower_layer[cell_idx];
                let lower_kind = decode_lower_tile(lower_raw).ok_or_else(|| {
                    format!(
                        "unsupported tile in map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}",
                        map.id
                    )
                })?;
                let (lower_subs, lower_sources) = match lower_kind {
                    LowerTileKind::Static { index } => (
                        metatile_subtiles_from_sheet(
                            tileset.lower_sheet_width,
                            tileset.lower_sheet_height,
                            tileset.lower_sheet_indices,
                            index as usize,
                        )
                        .map_err(|e| {
                            format!(
                                "map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                map.id
                            )
                        })?,
                        static_tile_sources(index, false),
                    ),
                    LowerTileKind::Autotile { block, autotile_id } => {
                        let quads = resolve_autotile_quadrants(autotile_id);
                        (
                            autotile_subtiles(block, autotile_id, tileset.autotile_blocks)
                                .map_err(|e| {
                                format!(
                                    "unsupported autotile in map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                    map.id
                                )
                                })?,
                            quads.map(|tile_index| PaletteTileSource::Autotile {
                                block,
                                tile_index,
                            }),
                        )
                    }
                    LowerTileKind::Water {
                        water_type,
                        deep_mask,
                        pattern,
                    } => {
                        let quads = resolve_water_quadrants(water_type, deep_mask, pattern, 0)
                            .ok_or_else(|| {
                                format!(
                                    "unsupported water in map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}",
                                    map.id
                                )
                            })?;
                        (
                            water_subtiles(
                                water_type,
                                deep_mask,
                                pattern,
                                0,
                                tileset.water_sheet_indices,
                            )
                            .map_err(|e| {
                                format!(
                                    "map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                    map.id
                                )
                            })?,
                            quads.map(|tile_index| PaletteTileSource::Water {
                                frame: 0,
                                tile_index,
                            }),
                        )
                    }
                    LowerTileKind::Animated { block, .. } => {
                        let meta_index = 144 + block as usize;
                        (
                            metatile_subtiles_from_sheet(
                                tileset.lower_sheet_width,
                                tileset.lower_sheet_height,
                                tileset.lower_sheet_indices,
                                meta_index,
                            )
                            .map_err(|e| {
                                format!(
                                    "map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                    map.id
                                )
                            })?,
                            static_tile_sources(meta_index as u16, false),
                        )
                    }
                };

                let base_b = raw_tiles.len();
                for (sub, source) in lower_subs.into_iter().zip(lower_sources.iter().copied()) {
                    raw_tiles.push((sub, palette_id_for_tile(source, tileset)?));
                }

                if let LowerTileKind::Water {
                    water_type,
                    deep_mask,
                    pattern,
                } = lower_kind
                {
                    let mut frames = [[0usize; 4]; 3];
                    frames[0] = [base_b, base_b + 1, base_b + 2, base_b + 3];
                    for frame in 1..3u8 {
                        let frame_tiles = water_subtiles(
                            water_type,
                            deep_mask,
                            pattern,
                            frame,
                            tileset.water_sheet_indices,
                        )
                        .map_err(|e| {
                            format!(
                                "map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                map.id
                            )
                        })?;
                        let frame_base = raw_tiles.len();
                        let frame_quads =
                            resolve_water_quadrants(water_type, deep_mask, pattern, frame)
                                .ok_or_else(|| {
                                    format!(
                                        "unsupported water animation frame {frame} for map {}",
                                        map.id
                                    )
                                })?;
                        for (tile, tile_index) in frame_tiles.into_iter().zip(frame_quads) {
                            let source = PaletteTileSource::Water { frame, tile_index };
                            raw_tiles.push((tile, palette_id_for_tile(source, tileset)?));
                        }
                        frames[usize::from(frame)] =
                            [frame_base, frame_base + 1, frame_base + 2, frame_base + 3];
                    }
                    water_animation_raw.push((mx as u16, my as u16, frames));
                }

                let px = mx * 2;
                let py = my * 2;
                bg_b_raw_indices[py * pw + px] = base_b;
                bg_b_raw_indices[py * pw + px + 1] = base_b + 1;
                bg_b_raw_indices[(py + 1) * pw + px] = base_b + 2;
                bg_b_raw_indices[(py + 1) * pw + px + 1] = base_b + 3;
                bg_b_sources[py * pw + px] = Some(lower_sources[0]);
                bg_b_sources[py * pw + px + 1] = Some(lower_sources[1]);
                bg_b_sources[(py + 1) * pw + px] = Some(lower_sources[2]);
                bg_b_sources[(py + 1) * pw + px + 1] = Some(lower_sources[3]);

                let upper_raw = map.upper_layer[cell_idx];
                let upper = decode_upper_tile(upper_raw).ok_or_else(|| {
                    format!(
                        "unsupported tile in map_id={} layer=upper ({mx},{my}) tile_id={upper_raw}",
                        map.id
                    )
                })?;

                if upper.index == 0 {
                    transparent_upper_cells += 4;
                    continue;
                }

                let high_pri = chipset.upper_is_above_player(upper_raw);
                if high_pri {
                    high_priority_upper_tiles += 1;
                }
                let upper_subs = metatile_subtiles_from_sheet(
                    tileset.upper_sheet_width,
                    tileset.upper_sheet_height,
                    tileset.upper_sheet_indices,
                    upper.index as usize,
                )
                .map_err(|e| {
                    format!(
                        "map_id={} layer=upper ({mx},{my}) tile_id={upper_raw}: {e}",
                        map.id
                    )
                })?;
                let upper_sources = static_tile_sources(upper.index, true);
                let base_a = raw_tiles.len();
                for (sub, source) in upper_subs.into_iter().zip(upper_sources.iter().copied()) {
                    raw_tiles.push((sub, palette_id_for_tile(source, tileset)?));
                }
                bg_a_raw_indices[py * pw + px] = (base_a, high_pri);
                bg_a_raw_indices[py * pw + px + 1] = (base_a + 1, high_pri);
                bg_a_raw_indices[(py + 1) * pw + px] = (base_a + 2, high_pri);
                bg_a_raw_indices[(py + 1) * pw + px + 1] = (base_a + 3, high_pri);
                bg_a_sources[py * pw + px] = Some(upper_sources[0]);
                bg_a_sources[py * pw + px + 1] = Some(upper_sources[1]);
                bg_a_sources[(py + 1) * pw + px] = Some(upper_sources[2]);
                bg_a_sources[(py + 1) * pw + px + 1] = Some(upper_sources[3]);
            }
        }

        pending.push(PendingMap {
            id: map.id,
            name: map.name.clone(),
            w: map.width,
            h: map.height,
            collision,
            bg_b_raw_indices,
            bg_b_sources,
            bg_a_raw_indices,
            bg_a_sources,
            water_animation_raw,
            high_priority_upper_tiles,
            transparent_upper_cells,
        });
    }

    let raw_8x8_count = raw_tiles.len();
    let dedup = deduplicate_tiles_with_flips(&raw_tiles);

    let to_cell = |ref_: &TileRef, high_priority: bool| -> VdpCell {
        VdpCell {
            tile_index: ref_.tile_index,
            palette_id: ref_.palette_index,
            h_flip: ref_.h_flip,
            v_flip: ref_.v_flip,
            high_priority,
        }
    };

    let mut compiled_maps = Vec::with_capacity(pending.len());
    for p in pending {
        let bg_b_cells = p
            .bg_b_raw_indices
            .into_iter()
            .map(|raw_idx| to_cell(&dedup.tile_refs[raw_idx], false))
            .collect();
        let bg_b_sources = p
            .bg_b_sources
            .into_iter()
            .enumerate()
            .map(|(index, source)| {
                source.ok_or_else(|| format!("map {} BG_B source missing at cell {index}", p.id))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let bg_a_cells = p
            .bg_a_raw_indices
            .into_iter()
            .map(|(raw_idx, high_pri)| {
                if raw_idx == 0 {
                    VdpCell::EMPTY
                } else {
                    to_cell(&dedup.tile_refs[raw_idx], high_pri)
                }
            })
            .collect();
        let bg_a_sources = p.bg_a_sources;
        let water_animation_cells = p
            .water_animation_raw
            .into_iter()
            .map(|(x, y, frames)| WaterAnimationCell {
                x,
                y,
                frames: frames
                    .map(|frame| frame.map(|raw_idx| to_cell(&dedup.tile_refs[raw_idx], false))),
            })
            .collect();

        compiled_maps.push(CompiledMap {
            id: p.id,
            name: p.name,
            logical_width: p.w,
            logical_height: p.h,
            physical_width: p.w * 2,
            physical_height: p.h * 2,
            bg_b_cells,
            bg_b_sources,
            bg_a_cells,
            bg_a_sources,
            collision: p.collision,
            high_priority_upper_tiles: p.high_priority_upper_tiles,
            transparent_upper_cells: p.transparent_upper_cells,
            water_animation_cells,
        });
    }

    Ok(CompiledMapSet {
        unique_tiles: dedup.unique_tiles,
        raw_8x8_count,
        maps: compiled_maps,
    })
}

/// One logical LCF cell with the exact source identity and compiled VDP cells for both planes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapCellTileTrace {
    pub x: u32,
    pub y: u32,
    pub lower_tile_id: u32,
    pub lower_kind: LowerTileKind,
    pub upper_tile_id: u32,
    pub upper_tile_index: u16,
    pub lower_sources: [PaletteTileSource; 4],
    pub upper_sources: [Option<PaletteTileSource>; 4],
    pub lower_quadrants: [VdpCell; 4],
    pub upper_quadrants: [VdpCell; 4],
    pub water_animation_frames: Option<[[VdpCell; 4]; 3]>,
}

/// Traces every source map cell into the exact four physical `BG_B`/`BG_A` VDP quadrants.
pub fn trace_map_cells(
    source: &MapSource,
    compiled: &CompiledMap,
) -> Result<Vec<MapCellTileTrace>, String> {
    if source.width == 0 || source.height == 0 {
        return Err(format!(
            "map {} trace requires nonzero dimensions",
            source.id
        ));
    }
    if source.id != compiled.id
        || source.width != compiled.logical_width
        || source.height != compiled.logical_height
        || compiled.physical_width != compiled.logical_width * 2
        || compiled.physical_height != compiled.logical_height * 2
    {
        return Err(format!(
            "map trace identity/dimensions mismatch: source {} {}x{}, compiled {} {}x{}",
            source.id,
            source.width,
            source.height,
            compiled.id,
            compiled.logical_width,
            compiled.logical_height
        ));
    }
    let physical_len = (compiled.physical_width as usize)
        .checked_mul(compiled.physical_height as usize)
        .ok_or_else(|| "compiled physical map dimensions overflow".to_owned())?;
    if compiled.bg_b_cells.len() != physical_len
        || compiled.bg_a_cells.len() != physical_len
        || compiled.bg_b_sources.len() != physical_len
        || compiled.bg_a_sources.len() != physical_len
    {
        return Err(format!(
            "map {} trace requires complete cell/source arrays of {physical_len} quadrants",
            source.id
        ));
    }
    let logical_len = (source.width as usize)
        .checked_mul(source.height as usize)
        .ok_or_else(|| "source logical map dimensions overflow".to_owned())?;
    if source.lower_layer.len() != logical_len || source.upper_layer.len() != logical_len {
        return Err(format!(
            "map {} source layer length does not match {} logical cells",
            source.id, logical_len
        ));
    }

    let mut traces = Vec::with_capacity(logical_len);
    for index in 0..logical_len {
        let x = (index % source.width as usize) as u32;
        let y = (index / source.width as usize) as u32;
        let lower_tile_id = source.lower_layer[index];
        let lower_kind = decode_lower_tile(lower_tile_id).ok_or_else(|| {
            format!(
                "map {} trace found unsupported lower tile {lower_tile_id} at ({x},{y})",
                source.id
            )
        })?;
        let upper_tile_id = source.upper_layer[index];
        let upper_tile_index = decode_upper_tile(upper_tile_id)
            .ok_or_else(|| {
                format!(
                    "map {} trace found unsupported upper tile {upper_tile_id} at ({x},{y})",
                    source.id
                )
            })?
            .index;
        let px = (x * 2) as usize;
        let py = (y * 2) as usize;
        let row0 = py * compiled.physical_width as usize;
        let row1 = row0 + compiled.physical_width as usize;
        let indices = [row0 + px, row0 + px + 1, row1 + px, row1 + px + 1];
        let lower_sources = indices.map(|cell_index| compiled.bg_b_sources[cell_index]);
        let upper_sources = indices.map(|cell_index| compiled.bg_a_sources[cell_index]);
        let lower_quadrants = indices.map(|cell_index| compiled.bg_b_cells[cell_index]);
        let upper_quadrants = indices.map(|cell_index| compiled.bg_a_cells[cell_index]);
        let water_animation_frames = compiled
            .water_animation_cells
            .iter()
            .find(|cell| u32::from(cell.x) == x && u32::from(cell.y) == y)
            .map(|cell| cell.frames);

        traces.push(MapCellTileTrace {
            x,
            y,
            lower_tile_id,
            lower_kind,
            upper_tile_id,
            upper_tile_index,
            lower_sources,
            upper_sources,
            lower_quadrants,
            upper_quadrants,
            water_animation_frames,
        });
    }
    Ok(traces)
}

#[cfg(test)]
mod water_tests {
    use super::{PaletteTileSource, TilesetInput, compile_maps, water_subtiles};
    use crate::audit::{ChipsetSpec, MapSource};
    use sgd_maker_md_gfx::MdPalette;
    use std::collections::BTreeMap;

    #[test]
    fn map_compiler_preserves_optional_per_tile_palette_assignments() {
        let chipset = ChipsetSpec {
            id: 1,
            name: "palette probe".to_owned(),
            chipset_name: "palette probe".to_owned(),
            lower_masks: vec![0; 162],
            upper_masks: vec![0; 144],
        };
        let map = MapSource {
            id: 1,
            name: "palette probe".to_owned(),
            width: 1,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000],
            upper_layer: vec![10000],
        };
        let palette_assignments = (0..4)
            .map(|tile_index| {
                (
                    PaletteTileSource::LowerStatic { tile_index },
                    tile_index as u8,
                )
            })
            .collect::<BTreeMap<_, _>>();
        let lower = vec![1u8; 16 * 16];
        let upper = vec![0u8; 16 * 16];
        let empty_tiles = BTreeMap::new();
        let compiled = compile_maps(
            &[&map],
            &BTreeMap::from([(1, chipset)]),
            &TilesetInput {
                lower_sheet_width: 16,
                lower_sheet_height: 16,
                lower_sheet_indices: &lower,
                upper_sheet_width: 16,
                upper_sheet_height: 16,
                upper_sheet_indices: &upper,
                autotile_blocks: &empty_tiles,
                water_sheet_indices: &[],
                palette_id: 0,
                palette_ids_by_tile: Some(&palette_assignments),
            },
        )
        .expect("per-tile palette map compiles");

        assert_eq!(
            compiled.maps[0]
                .bg_b_cells
                .iter()
                .map(|cell| cell.palette_id)
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        let trace = super::trace_map_cells(&map, &compiled.maps[0])
            .expect("trace preserves source identity for each physical quadrant");
        assert_eq!(trace.len(), 1);
        assert_eq!(
            trace[0].lower_sources,
            [
                PaletteTileSource::LowerStatic { tile_index: 0 },
                PaletteTileSource::LowerStatic { tile_index: 1 },
                PaletteTileSource::LowerStatic { tile_index: 2 },
                PaletteTileSource::LowerStatic { tile_index: 3 },
            ]
        );
        assert_eq!(trace[0].upper_sources, [None; 4]);
        assert_eq!(trace[0].upper_quadrants, [super::VdpCell::EMPTY; 4]);
        assert_eq!(
            compiled.maps[0]
                .bg_b_cells
                .iter()
                .map(|cell| cell.to_vdp_word() & 0x6000)
                .collect::<Vec<_>>(),
            vec![0x0000, 0x2000, 0x4000, 0x6000]
        );
    }

    #[test]
    fn map_compiler_rejects_palette_assignments_outside_vdp_range() {
        let chipset = ChipsetSpec {
            id: 1,
            name: "invalid palette probe".to_owned(),
            chipset_name: "invalid palette probe".to_owned(),
            lower_masks: vec![0; 162],
            upper_masks: vec![0; 144],
        };
        let map = MapSource {
            id: 1,
            name: "invalid palette probe".to_owned(),
            width: 1,
            height: 1,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000],
            upper_layer: vec![10000],
        };
        let assignments = BTreeMap::from([(PaletteTileSource::LowerStatic { tile_index: 0 }, 4)]);
        let lower = vec![1u8; 16 * 16];
        let upper = vec![0u8; 16 * 16];
        let empty_tiles = BTreeMap::new();
        let result = compile_maps(
            &[&map],
            &BTreeMap::from([(1, chipset)]),
            &TilesetInput {
                lower_sheet_width: 16,
                lower_sheet_height: 16,
                lower_sheet_indices: &lower,
                upper_sheet_width: 16,
                upper_sheet_height: 16,
                upper_sheet_indices: &upper,
                autotile_blocks: &empty_tiles,
                water_sheet_indices: &[],
                palette_id: 0,
                palette_ids_by_tile: Some(&assignments),
            },
        );
        assert!(result.unwrap_err().contains("outside the VDP range 0..=3"));
    }

    #[test]
    fn water_tiles_are_assembled_from_a1_a2_and_deep_chipset_regions() {
        let mut sheet = vec![0u8; 96 * 128];
        for tile_y in 0..16 {
            for tile_x in 0..12 {
                let value = ((tile_y * 12 + tile_x) % 15 + 1) as u8;
                for y in tile_y * 8..tile_y * 8 + 8 {
                    for x in tile_x * 8..tile_x * 8 + 8 {
                        sheet[y * 96 + x] = value;
                    }
                }
            }
        }

        let a1 = water_subtiles(0, 0, 0, 0, &sheet).expect("A1 water");
        let a2 = water_subtiles(1, 0, 0, 0, &sheet).expect("A2 water");
        let deep = water_subtiles(2, 0, 0, 0, &sheet).expect("deep water");
        assert_eq!(a1[0].bytes, [7 * 0x11; 32]);
        assert_eq!(a2[0].bytes, [13 * 0x11; 32]);
        assert_eq!(deep[0].bytes, [4 * 0x11; 32]);
        assert!(water_subtiles(0, 0, 49, 0, &sheet).is_err());
        assert!(water_subtiles(0, 0, 0, 0, &[]).is_err());
    }

    #[test]
    fn compiled_water_cell_keeps_all_three_vdp_frames_for_a1_a2_and_b() {
        let mut water = vec![0u8; 96 * 128];
        for tile_y in 0..16usize {
            for tile_x in 0..12usize {
                let color = ((tile_y * 12 + tile_x) % 15 + 1) as u8;
                for y in tile_y * 8..tile_y * 8 + 8 {
                    for x in tile_x * 8..tile_x * 8 + 8 {
                        water[y * 96 + x] = color;
                    }
                }
            }
        }
        let chipset = ChipsetSpec {
            id: 1,
            name: "water probe".to_owned(),
            chipset_name: "water probe".to_owned(),
            lower_masks: vec![0; 162],
            upper_masks: vec![0; 144],
        };
        let tileset = TilesetInput {
            lower_sheet_width: 16,
            lower_sheet_height: 16,
            lower_sheet_indices: &[0; 256],
            upper_sheet_width: 16,
            upper_sheet_height: 16,
            upper_sheet_indices: &[0; 256],
            autotile_blocks: &BTreeMap::new(),
            water_sheet_indices: &water,
            palette_id: 0,
            palette_ids_by_tile: None,
        };

        for water_type in 0..=2u8 {
            let map = MapSource {
                id: 77,
                name: format!("water type {water_type}"),
                width: 1,
                height: 1,
                chipset_id: 1,
                scroll_type: 0,
                lower_layer: vec![u32::from(water_type) * 1000],
                upper_layer: vec![10000],
            };
            let compiled = compile_maps(&[&map], &BTreeMap::from([(1, chipset.clone())]), &tileset)
                .expect("water map compiles");
            let map = &compiled.maps[0];
            assert_eq!(
                map.water_animation_cells.len(),
                1,
                "water type {water_type}"
            );
            let cell = &map.water_animation_cells[0];
            assert_eq!((cell.x, cell.y), (0, 0));
            for q in 0..4 {
                assert_eq!(map.bg_b_cells[q], cell.frames[0][q]);
            }
            assert_ne!(cell.frames[0], cell.frames[1], "water type {water_type}");
            assert_ne!(cell.frames[1], cell.frames[2], "water type {water_type}");
            assert_ne!(cell.frames[0], cell.frames[2], "water type {water_type}");

            let budget = crate::budget::evaluate_map_budget(&compiled, 0);
            assert_eq!(budget.water_animation_rom_bytes, 28);
            assert_eq!(budget.water_animation_tilemap_bytes_per_update, 8);
            assert_eq!(
                budget.rom_map_data_bytes,
                budget.tile_vram_bytes
                    + (map.bg_a_cells.len() + map.bg_b_cells.len()) * 2
                    + map.collision.cell_masks.len()
                    + 28
            );

            let palette = MdPalette {
                colors: [0; 16],
                used_colors: 1,
            };
            let header = crate::codegen::emit_sgdk_maps_header(
                &compiled,
                &palette,
                &palette,
                &[[0; 32]; 4],
                &[],
            );
            assert!(header.contains("md03_map0_water_anim[1]"));
            assert!(header.contains("md03_map0_water_anim, 1"));
        }
    }
}
