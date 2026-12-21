use serde::{Deserialize, Serialize};
use sgd_maker_md_gfx::{MdPalette, rgb_to_md_bgr9};
use std::collections::BTreeMap;

pub const MD_MAX_VRAM_BYTES: usize = 65_536;
pub const MD_VBLANK_DMA_BYTES_PER_FRAME: usize = 7_680;
pub const MD_MAX_SPRITES_TOTAL: usize = 80;
pub const MD_MAX_SPRITES_PER_SCANLINE: usize = 20;
pub const MD_MAX_SPRITE_PIXELS_PER_SCANLINE: usize = 320;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VdpSceneBudget {
    pub scene_name: String,
    pub unique_bg_tiles: usize,
    pub sprite_tiles: usize,
    pub system_font_tiles: usize,
    pub tile_vram_bytes: usize,
    pub plane_nametables_vram_bytes: usize,
    pub sat_and_hscroll_bytes: usize,
    pub total_vram_bytes: usize,
    pub vram_fits: bool,
    pub max_sprites_active: usize,
    pub max_sprites_on_scanline: usize,
    pub max_sprite_px_on_scanline: usize,
    pub scanline_fits: bool,
    pub per_frame_dma_bytes: usize,
    pub dma_fits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteRectSpec {
    pub x: i32,
    pub y: i32,
    pub width_px: i32,
    pub height_px: i32,
}

/// Evaluates VDP scanline sprite limits (20 sprites / 320px per scanline, 80 total) for a scene.
pub fn check_scanline_limits(sprites: &[SpriteRectSpec]) -> Result<(usize, usize), String> {
    let active_hw_sprites = hardware_sprite_count(sprites);
    if active_hw_sprites > MD_MAX_SPRITES_TOTAL {
        return Err(format!(
            "total hardware sprite count {active_hw_sprites} exceeds Mega Drive VDP max {MD_MAX_SPRITES_TOTAL}"
        ));
    }
    let mut max_cnt = 0usize;
    let mut max_px = 0usize;
    for y in 0..224 {
        let mut cnt = 0usize;
        let mut px = 0usize;
        for s in sprites {
            if y >= s.y && y < s.y + s.height_px {
                // Mega Drive splits >32px width into multiple hardware sprites, here max 32x32
                let hw_sprites = ((s.width_px + 31) / 32).max(1) as usize;
                cnt += hw_sprites;
                px += s.width_px.max(0) as usize;
            }
        }
        max_cnt = max_cnt.max(cnt);
        max_px = max_px.max(px);
    }
    if max_cnt > MD_MAX_SPRITES_PER_SCANLINE {
        return Err(format!(
            "scanline sprite count {max_cnt} exceeds VDP max {MD_MAX_SPRITES_PER_SCANLINE}"
        ));
    }
    if max_px > MD_MAX_SPRITE_PIXELS_PER_SCANLINE {
        return Err(format!(
            "scanline sprite width {max_px}px exceeds VDP max {MD_MAX_SPRITE_PIXELS_PER_SCANLINE}px"
        ));
    }
    Ok((max_cnt, max_px))
}

fn hardware_sprite_count(sprites: &[SpriteRectSpec]) -> usize {
    sprites
        .iter()
        .map(|sprite| {
            let across = (sprite.width_px.max(0) + 31) / 32;
            let down = (sprite.height_px.max(0) + 31) / 32;
            (across * down) as usize
        })
        .sum()
}

/// Quantizes an arbitrary 256-color indexed image deterministically into 15 usable BGR9 colors
/// (slot 0 preserved as transparent) and remaps all pixel indices to `0..=15`.
pub fn quantize_to_md_palette15(palette_rgb: &[[u8; 3]], indices: &[u8]) -> (MdPalette, Vec<u8>) {
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for &idx in indices {
        if idx == 0 {
            continue;
        }
        let rgb = palette_rgb.get(idx as usize).copied().unwrap_or([0, 0, 0]);
        let bgr9 = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
        *counts.entry(bgr9).or_insert(0) += 1;
    }

    // Sort by frequency descending, then BGR9 value ascending for 100% determinism
    let mut ranked: Vec<(u16, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut colors = [0u16; 16];
    let mut used = 1usize;
    for (bgr9, _) in ranked.into_iter().take(15) {
        colors[used] = bgr9;
        used += 1;
    }

    let mut remap = [0u8; 256];
    for (src_idx, rgb) in palette_rgb.iter().enumerate() {
        if src_idx == 0 {
            continue;
        }
        let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
        let mut best_slot = 1u8;
        let mut best_dist = i32::MAX;
        for (slot, &c) in colors.iter().enumerate().take(used).skip(1) {
            let dr = ((target >> 1) & 7) as i32 - ((c >> 1) & 7) as i32;
            let dg = ((target >> 5) & 7) as i32 - ((c >> 5) & 7) as i32;
            let db = ((target >> 9) & 7) as i32 - ((c >> 9) & 7) as i32;
            let d = dr * dr + dg * dg + db * db;
            if d < best_dist {
                best_dist = d;
                best_slot = slot as u8;
            }
        }
        remap[src_idx] = best_slot;
    }

    let out_indices: Vec<u8> = indices.iter().map(|&i| remap[i as usize]).collect();
    (
        MdPalette {
            colors,
            used_colors: used,
        },
        out_indices,
    )
}

/// Evaluates full VDP budget for a scene (Explore or Battle).
pub fn evaluate_scene_budget(
    scene_name: &str,
    unique_bg_tiles: usize,
    sprite_tiles: usize,
    system_font_tiles: usize,
    per_frame_dma_bytes: usize,
    sprites: &[SpriteRectSpec],
) -> Result<VdpSceneBudget, String> {
    let (max_sprites_on_scanline, max_sprite_px_on_scanline) = check_scanline_limits(sprites)?;
    let tile_vram_bytes = (unique_bg_tiles + sprite_tiles + system_font_tiles) * 32;
    let plane_nametables_vram_bytes = 64 * 32 * 2 * 3; // BG_A + BG_B + WINDOW (12288 B)
    let sat_and_hscroll_bytes = 640 + 1024;
    let total_vram_bytes = tile_vram_bytes + plane_nametables_vram_bytes + sat_and_hscroll_bytes;
    let vram_fits = total_vram_bytes <= MD_MAX_VRAM_BYTES;
    let dma_fits = per_frame_dma_bytes <= MD_VBLANK_DMA_BYTES_PER_FRAME;
    if !vram_fits {
        return Err(format!(
            "scene '{scene_name}' VRAM {total_vram_bytes} exceeds {MD_MAX_VRAM_BYTES} bytes"
        ));
    }
    if !dma_fits {
        return Err(format!(
            "scene '{scene_name}' VBlank DMA {per_frame_dma_bytes} exceeds {MD_VBLANK_DMA_BYTES_PER_FRAME} bytes/frame"
        ));
    }

    Ok(VdpSceneBudget {
        scene_name: scene_name.to_owned(),
        unique_bg_tiles,
        sprite_tiles,
        system_font_tiles,
        tile_vram_bytes,
        plane_nametables_vram_bytes,
        sat_and_hscroll_bytes,
        total_vram_bytes,
        vram_fits,
        max_sprites_active: hardware_sprite_count(sprites),
        max_sprites_on_scanline,
        max_sprite_px_on_scanline,
        scanline_fits: true,
        per_frame_dma_bytes,
        dma_fits,
    })
}
