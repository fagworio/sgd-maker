use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_PALETTES: usize = 4;
pub const COLORS_PER_PALETTE: usize = 16;
pub const USABLE_COLORS_PER_PALETTE: usize = 15;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GfxDiagnostic {
    pub code: String,
    pub severity: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdPalette {
    /// 16 entries in Mega Drive BGR9 format (`0x0BGR`, index 0 = transparent 0x0000).
    pub colors: [u16; COLORS_PER_PALETTE],
    pub used_colors: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantizedImage {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub palette_index: u8,
    /// 4-bit palette indices (`0..=15`) per pixel in row-major order.
    pub indices: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCompileResult {
    pub palettes: Vec<MdPalette>,
    pub images: Vec<QuantizedImage>,
    pub diagnostics: Vec<GfxDiagnostic>,
}

/// Converts 8-bit RGB to Mega Drive VDP BGR9 (`0000 BBB0 GGG0 RRR0`).
pub const fn rgb_to_md_bgr9(r: u8, g: u8, b: u8) -> u16 {
    let r3 = ((r as u16) >> 5) & 0x07;
    let g3 = ((g as u16) >> 5) & 0x07;
    let b3 = ((b as u16) >> 5) & 0x07;
    (b3 << 9) | (g3 << 5) | (r3 << 1)
}

pub(crate) fn bgr9_distance_sq(a: u16, b: u16) -> u32 {
    let ar = ((a >> 1) & 0x07) as i32;
    let ag = ((a >> 5) & 0x07) as i32;
    let ab = ((a >> 9) & 0x07) as i32;
    let br = ((b >> 1) & 0x07) as i32;
    let bg = ((b >> 5) & 0x07) as i32;
    let bb = ((b >> 9) & 0x07) as i32;
    let dr = ar - br;
    let dg = ag - bg;
    let db = ab - bb;
    (dr * dr + dg * dg + db * db) as u32
}

/// RGB3 squared distance plus the local-contrast luminance term used by PAL.02.
pub fn bgr9_weighted_distance_sq(a: u16, b: u16) -> u64 {
    let luminance = |color: u16| -> i32 {
        let r = i32::from((color >> 1) & 7);
        let g = i32::from((color >> 5) & 7);
        let b = i32::from((color >> 9) & 7);
        (299 * r + 587 * g + 114 * b + 500) / 1000
    };
    let delta = luminance(a) - luminance(b);
    u64::from(bgr9_distance_sq(a, b)) + 2 * (delta * delta) as u64
}

/// Deterministically converts RGBA8 images into up to `4 × 16` Mega Drive BGR9 palettes.
pub fn compile_palettes(inputs: &[(&str, u32, u32, &[u8])]) -> PaletteCompileResult {
    let mut palettes: Vec<MdPalette> = Vec::new();
    let mut images: Vec<QuantizedImage> = Vec::with_capacity(inputs.len());
    let mut diagnostics: Vec<GfxDiagnostic> = Vec::new();

    for &(name, width, height, rgba) in inputs {
        let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
        for &[r, g, b, a] in rgba.as_chunks::<4>().0 {
            if a >= 128 {
                let bgr9 = rgb_to_md_bgr9(r, g, b);
                *counts.entry(bgr9).or_insert(0) += 1;
            }
        }

        // Deterministic ordering: highest frequency first, then lowest BGR9 value.
        let mut ranked: Vec<(u16, usize)> = counts.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        if ranked.len() > USABLE_COLORS_PER_PALETTE {
            diagnostics.push(GfxDiagnostic {
                code: "gfx_palette_color_overflow".to_string(),
                severity: "warning".to_string(),
                message: format!(
                    "Asset '{name}' has {} unique BGR9 colors; quantized deterministically to 15 opaque colors.",
                    ranked.len()
                ),
            });
        }

        let pal_slot = palettes.len();
        if pal_slot >= MAX_PALETTES {
            diagnostics.push(GfxDiagnostic {
                code: "gfx_palette_slot_overflow".to_string(),
                severity: "error".to_string(),
                message: format!(
                    "Asset '{name}' exceeds Mega Drive 4-palette limit (assigned to palette 3)."
                ),
            });
        }

        let target_pal_idx = pal_slot.min(MAX_PALETTES - 1);
        if palettes.len() <= target_pal_idx {
            let mut colors = [0u16; COLORS_PER_PALETTE];
            let used = ranked.len().min(USABLE_COLORS_PER_PALETTE);
            for (i, &(bgr9, _)) in ranked.iter().take(used).enumerate() {
                colors[i + 1] = bgr9;
            }
            palettes.push(MdPalette {
                colors,
                used_colors: used + 1,
            });
        }

        let pal = &palettes[target_pal_idx];
        let mut indices = Vec::with_capacity((width * height) as usize);
        for &[r, g, b, a] in rgba.as_chunks::<4>().0 {
            if a < 128 {
                indices.push(0);
                continue;
            }
            let bgr9 = rgb_to_md_bgr9(r, g, b);
            let mut best_idx = 1u8;
            let mut best_dist = u32::MAX;
            for (idx, &pal_color) in pal.colors.iter().enumerate().take(pal.used_colors).skip(1) {
                let dist = bgr9_distance_sq(bgr9, pal_color);
                if dist < best_dist {
                    best_dist = dist;
                    best_idx = idx as u8;
                    if dist == 0 {
                        break;
                    }
                }
            }
            indices.push(best_idx);
        }

        images.push(QuantizedImage {
            name: name.to_string(),
            width,
            height,
            palette_index: target_pal_idx as u8,
            indices,
        });
    }

    PaletteCompileResult {
        palettes,
        images,
        diagnostics,
    }
}
