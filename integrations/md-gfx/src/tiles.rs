use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TILE_SIZE: usize = 8;
pub const RM2K3_TILE_SIZE: usize = 16;
pub const BYTES_PER_TILE_4BPP: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tile8x8 {
    pub bytes: [u8; BYTES_PER_TILE_4BPP],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileRef {
    pub tile_index: u16,
    pub palette_index: u8,
    pub h_flip: bool,
    pub v_flip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeduplicatedTiles {
    #[serde(skip)]
    pub unique_tiles: Vec<Tile8x8>,
    pub tile_refs: Vec<TileRef>,
    pub total_input_tiles: usize,
    pub unique_tiles_count: usize,
    pub reused_exact: usize,
    pub reused_h_flip: usize,
    pub reused_v_flip: usize,
    pub reused_hv_flip: usize,
}

impl Tile8x8 {
    fn from_pixels(pixels: &[u8; TILE_SIZE * TILE_SIZE]) -> Self {
        let mut bytes = [0u8; BYTES_PER_TILE_4BPP];
        for row in 0..TILE_SIZE {
            for col_pair in 0..4 {
                let p0 = pixels[row * TILE_SIZE + col_pair * 2] & 0x0F;
                let p1 = pixels[row * TILE_SIZE + col_pair * 2 + 1] & 0x0F;
                bytes[row * 4 + col_pair] = (p0 << 4) | p1;
            }
        }
        Self { bytes }
    }

    pub fn flipped(&self, h_flip: bool, v_flip: bool) -> Self {
        if !h_flip && !v_flip {
            return self.clone();
        }
        let mut pixels = [0u8; TILE_SIZE * TILE_SIZE];
        for row in 0..TILE_SIZE {
            let src_row = if v_flip { TILE_SIZE - 1 - row } else { row };
            for col in 0..TILE_SIZE {
                let src_col = if h_flip { TILE_SIZE - 1 - col } else { col };
                let byte = self.bytes[src_row * 4 + (src_col / 2)];
                let nib = if src_col % 2 == 0 {
                    (byte >> 4) & 0x0F
                } else {
                    byte & 0x0F
                };
                pixels[row * TILE_SIZE + col] = nib;
            }
        }
        Self::from_pixels(&pixels)
    }
}

/// Slices a `16×16`-aligned indexed image into `8×8` 4bpp (`32-byte`) Mega Drive tiles.
pub fn slice_16x16_to_8x8(width: u32, height: u32, indices: &[u8]) -> Result<Vec<Tile8x8>, String> {
    if width == 0 || height == 0 || !width.is_multiple_of(16) || !height.is_multiple_of(16) {
        return Err(format!(
            "tile sheet dimensions {width}x{height} must be non-zero multiples of 16"
        ));
    }
    let w = width as usize;
    let h = height as usize;
    if indices.len() != w * h {
        return Err(format!(
            "indexed buffer length {} does not match {w}x{h}",
            indices.len()
        ));
    }

    let mut out = Vec::with_capacity((w / 8) * (h / 8));
    for my in 0..(h / RM2K3_TILE_SIZE) {
        for mx in 0..(w / RM2K3_TILE_SIZE) {
            for (sub_x, sub_y) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
                let base_x = mx * RM2K3_TILE_SIZE + sub_x;
                let base_y = my * RM2K3_TILE_SIZE + sub_y;
                let mut px = [0u8; TILE_SIZE * TILE_SIZE];
                for row in 0..TILE_SIZE {
                    let src = (base_y + row) * w + base_x;
                    px[row * TILE_SIZE..(row + 1) * TILE_SIZE]
                        .copy_from_slice(&indices[src..src + TILE_SIZE]);
                }
                out.push(Tile8x8::from_pixels(&px));
            }
        }
    }
    Ok(out)
}

/// Deduplicates `8×8` tiles and reuses H/V/HV flip variants deterministically.
pub fn deduplicate_tiles_with_flips(subtiles: &[(Tile8x8, u8)]) -> DeduplicatedTiles {
    let mut unique_tiles: Vec<Tile8x8> = Vec::new();
    let mut index_by_bytes: BTreeMap<[u8; BYTES_PER_TILE_4BPP], u16> = BTreeMap::new();
    let mut tile_refs = Vec::with_capacity(subtiles.len());

    let mut reused_exact = 0usize;
    let mut reused_h_flip = 0usize;
    let mut reused_v_flip = 0usize;
    let mut reused_hv_flip = 0usize;

    for (tile, palette_index) in subtiles {
        if let Some(&idx) = index_by_bytes.get(&tile.bytes) {
            reused_exact += 1;
            tile_refs.push(TileRef {
                tile_index: idx,
                palette_index: *palette_index,
                h_flip: false,
                v_flip: false,
            });
            continue;
        }
        let h_variant = tile.flipped(true, false);
        if let Some(&idx) = index_by_bytes.get(&h_variant.bytes) {
            reused_h_flip += 1;
            tile_refs.push(TileRef {
                tile_index: idx,
                palette_index: *palette_index,
                h_flip: true,
                v_flip: false,
            });
            continue;
        }
        let v_variant = tile.flipped(false, true);
        if let Some(&idx) = index_by_bytes.get(&v_variant.bytes) {
            reused_v_flip += 1;
            tile_refs.push(TileRef {
                tile_index: idx,
                palette_index: *palette_index,
                h_flip: false,
                v_flip: true,
            });
            continue;
        }
        let hv_variant = tile.flipped(true, true);
        if let Some(&idx) = index_by_bytes.get(&hv_variant.bytes) {
            reused_hv_flip += 1;
            tile_refs.push(TileRef {
                tile_index: idx,
                palette_index: *palette_index,
                h_flip: true,
                v_flip: true,
            });
            continue;
        }

        let new_idx = unique_tiles.len() as u16;
        index_by_bytes.insert(tile.bytes, new_idx);
        unique_tiles.push(tile.clone());
        tile_refs.push(TileRef {
            tile_index: new_idx,
            palette_index: *palette_index,
            h_flip: false,
            v_flip: false,
        });
    }

    let unique_tiles_count = unique_tiles.len();
    DeduplicatedTiles {
        unique_tiles,
        tile_refs,
        total_input_tiles: subtiles.len(),
        unique_tiles_count,
        reused_exact,
        reused_h_flip,
        reused_v_flip,
        reused_hv_flip,
    }
}
