use crate::audit::{ChipsetSpec, LowerTileKind, MapSource, decode_lower_tile, decode_upper_tile};
use crate::autotile::resolve_autotile_quadrants;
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
    /// `BG_A` nametable (`physical_width * physical_height`), row-major.
    pub bg_a_cells: Vec<VdpCell>,
    /// Collision matrix (`logical_width * logical_height`) from ChipSet passability.
    pub collision: CollisionMatrix,
    pub high_priority_upper_tiles: usize,
    pub transparent_upper_cells: usize,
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
    pub palette_id: u8,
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

/// Compiles a list of RM2K3 maps + ChipSet specs into deduplicated 8x8 4bpp tiles,
/// `BG_B`/`BG_A` nametables, and ChipSet-derived collision matrices.
pub fn compile_maps(
    maps: &[&MapSource],
    chipsets: &BTreeMap<u32, ChipsetSpec>,
    tileset: &TilesetInput<'_>,
) -> Result<CompiledMapSet, String> {
    // Tile 0 is reserved as the transparent empty tile in VRAM.
    let mut raw_tiles: Vec<(Tile8x8, u8)> = vec![(blank_transparent_tile(), tileset.palette_id)];

    struct PendingMap {
        id: u32,
        name: String,
        w: u32,
        h: u32,
        collision: CollisionMatrix,
        bg_b_raw_indices: Vec<usize>,
        bg_a_raw_indices: Vec<(usize, bool)>,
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
        let mut bg_a_raw_indices = vec![(0usize, false); pw * ph];
        let mut high_priority_upper_tiles = 0usize;
        let mut transparent_upper_cells = 0usize;

        for my in 0..(map.height as usize) {
            for mx in 0..(map.width as usize) {
                let cell_idx = my * (map.width as usize) + mx;
                let lower_raw = map.lower_layer[cell_idx];
                let lower_subs = match decode_lower_tile(lower_raw).ok_or_else(|| {
                    format!(
                        "unsupported tile in map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}",
                        map.id
                    )
                })? {
                    LowerTileKind::Static { index } => metatile_subtiles_from_sheet(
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
                    LowerTileKind::Autotile { block, autotile_id } => {
                        autotile_subtiles(block, autotile_id, tileset.autotile_blocks).map_err(
                            |e| {
                                format!(
                                    "unsupported autotile in map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                    map.id
                                )
                            },
                        )?
                    }
                    LowerTileKind::Ocean { block, .. } => {
                        metatile_subtiles_from_sheet(
                            tileset.lower_sheet_width,
                            tileset.lower_sheet_height,
                            tileset.lower_sheet_indices,
                            block as usize,
                        )
                        .map_err(|e| {
                            format!(
                                "map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                map.id
                            )
                        })?
                    }
                    LowerTileKind::Animated { block, .. } => {
                        metatile_subtiles_from_sheet(
                            tileset.lower_sheet_width,
                            tileset.lower_sheet_height,
                            tileset.lower_sheet_indices,
                            144 + block as usize,
                        )
                        .map_err(|e| {
                            format!(
                                "map_id={} layer=lower ({mx},{my}) tile_id={lower_raw}: {e}",
                                map.id
                            )
                        })?
                    }
                };

                let base_b = raw_tiles.len();
                for sub in lower_subs {
                    raw_tiles.push((sub, tileset.palette_id));
                }

                let px = mx * 2;
                let py = my * 2;
                bg_b_raw_indices[py * pw + px] = base_b;
                bg_b_raw_indices[py * pw + px + 1] = base_b + 1;
                bg_b_raw_indices[(py + 1) * pw + px] = base_b + 2;
                bg_b_raw_indices[(py + 1) * pw + px + 1] = base_b + 3;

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
                let base_a = raw_tiles.len();
                for sub in upper_subs {
                    raw_tiles.push((sub, tileset.palette_id));
                }
                bg_a_raw_indices[py * pw + px] = (base_a, high_pri);
                bg_a_raw_indices[py * pw + px + 1] = (base_a + 1, high_pri);
                bg_a_raw_indices[(py + 1) * pw + px] = (base_a + 2, high_pri);
                bg_a_raw_indices[(py + 1) * pw + px + 1] = (base_a + 3, high_pri);
            }
        }

        pending.push(PendingMap {
            id: map.id,
            name: map.name.clone(),
            w: map.width,
            h: map.height,
            collision,
            bg_b_raw_indices,
            bg_a_raw_indices,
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

        compiled_maps.push(CompiledMap {
            id: p.id,
            name: p.name,
            logical_width: p.w,
            logical_height: p.h,
            physical_width: p.w * 2,
            physical_height: p.h * 2,
            bg_b_cells,
            bg_a_cells,
            collision: p.collision,
            high_priority_upper_tiles: p.high_priority_upper_tiles,
            transparent_upper_cells: p.transparent_upper_cells,
        });
    }

    Ok(CompiledMapSet {
        unique_tiles: dedup.unique_tiles,
        raw_8x8_count,
        maps: compiled_maps,
    })
}
