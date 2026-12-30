use serde::{Deserialize, Serialize};
use sgd_maker_md_gfx::{MdPalette, rgb_to_md_bgr9};
use std::collections::{BTreeMap, BTreeSet};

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

fn bgr9_ramp_distance(left: u16, right: u16) -> u64 {
    let channel = |color: u16, shift: u32| i32::from((color >> shift) & 7);
    let dr = channel(left, 1) - channel(right, 1);
    let dg = channel(left, 5) - channel(right, 5);
    let db = channel(left, 9) - channel(right, 9);
    let luma = |color: u16| {
        let r = channel(color, 1);
        let g = channel(color, 5);
        let b = channel(color, 9);
        (299 * r + 587 * g + 114 * b + 500) / 1000
    };
    let dy = luma(left) - luma(right);
    (dr * dr + dg * dg + db * db + 2 * dy * dy) as u64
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

/// Quantizes an indexed ChipSet while retaining a representative for each available BGR9
/// luminance level and weighting colors that define local contrast boundaries or recur across
/// 8x8 source tiles. Smooth, chromatically related ramp edges break ties only after the primary
/// score and frequency, so they cannot displace more strongly supported colors. This helps
/// preserve material ramps and minority colors without classifying assets by game-specific
/// semantics.
///
/// Palette allocation remains global to the supplied image. This is an incremental, deterministic
/// improvement over frequency-only selection; tile- and scene-level allocation remain separate work.
pub fn quantize_to_md_palette15_local_contrast(
    palette_rgb: &[[u8; 3]],
    indices: &[u8],
    width: usize,
    height: usize,
) -> Result<(MdPalette, Vec<u8>), String> {
    if width.checked_mul(height) != Some(indices.len()) {
        return Err(format!(
            "local-contrast quantizer expected {} pixels for {width}x{height}, got {}",
            width.saturating_mul(height),
            indices.len()
        ));
    }

    let to_bgr9 = |index: u8| {
        let rgb = palette_rgb
            .get(index as usize)
            .copied()
            .unwrap_or([0, 0, 0]);
        rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2])
    };
    let luminance = |color: u16| -> u8 {
        let r = (color >> 1) & 7;
        let g = (color >> 5) & 7;
        let b = (color >> 9) & 7;
        ((299 * r + 587 * g + 114 * b + 500) / 1000) as u8
    };

    let mut counts = BTreeMap::<u16, usize>::new();
    let mut local_contrast = BTreeMap::<u16, usize>::new();
    let mut ramp_support = BTreeMap::<u16, usize>::new();
    let mut tile_support = BTreeMap::<u16, usize>::new();
    for (position, &source_index) in indices.iter().enumerate() {
        if source_index == 0 {
            continue;
        }
        let color = to_bgr9(source_index);
        *counts.entry(color).or_default() += 1;
        let x = position % width;
        let y = position / width;
        let mut edge_neighbors = 0usize;
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx >= width || ny >= height {
                continue;
            }
            let neighbor_index = indices[ny * width + nx];
            if neighbor_index != 0
                && luminance(to_bgr9(neighbor_index)).abs_diff(luminance(color)) >= 2
            {
                edge_neighbors += 1;
            }
        }
        *local_contrast.entry(color).or_default() += edge_neighbors;

        // Give smooth, chromatically related one-step ramps an explicit vote. The broader
        // contrast score above intentionally ignores these subtle boundaries, so a frequent
        // flat material can otherwise displace a less common middle tone from a soft ramp.
        for (nx, ny) in [(x + 1, y), (x, y + 1)] {
            if nx >= width || ny >= height {
                continue;
            }
            let neighbor_index = indices[ny * width + nx];
            if neighbor_index == 0 {
                continue;
            }
            let neighbor = to_bgr9(neighbor_index);
            let max_channel_delta = [1, 5, 9]
                .into_iter()
                .map(|shift| {
                    (((color >> shift) & 7) as i16 - ((neighbor >> shift) & 7) as i16).abs()
                })
                .max()
                .unwrap_or_default();
            let luminance_delta = luminance(color).abs_diff(luminance(neighbor));
            if (1..=2).contains(&luminance_delta) && max_channel_delta <= 2 {
                *ramp_support.entry(color).or_default() += 1;
                *ramp_support.entry(neighbor).or_default() += 1;
            }
        }
    }

    for tile_y in (0..height).step_by(8) {
        for tile_x in (0..width).step_by(8) {
            let mut tile_colors = BTreeSet::new();
            for y in tile_y..(tile_y + 8).min(height) {
                for x in tile_x..(tile_x + 8).min(width) {
                    let source_index = indices[y * width + x];
                    if source_index != 0 {
                        tile_colors.insert(to_bgr9(source_index));
                    }
                }
            }
            for color in tile_colors {
                *tile_support.entry(color).or_default() += 1;
            }
        }
    }

    let importance = |color: u16, frequency: usize| {
        frequency
            + 2 * local_contrast.get(&color).copied().unwrap_or_default()
            + 24 * tile_support.get(&color).copied().unwrap_or_default()
    };
    let mut ranked: Vec<(u16, usize)> = counts
        .iter()
        .map(|(&color, &frequency)| (color, frequency))
        .collect();
    ranked.sort_by(|(a_color, a_freq), (b_color, b_freq)| {
        importance(*b_color, *b_freq)
            .cmp(&importance(*a_color, *a_freq))
            .then_with(|| b_freq.cmp(a_freq))
            // Smooth ramp participation breaks otherwise equal palette-selection scores without
            // displacing colors that have stronger frequency, edge, or tile support.
            .then_with(|| {
                ramp_support
                    .get(b_color)
                    .copied()
                    .unwrap_or_default()
                    .cmp(&ramp_support.get(a_color).copied().unwrap_or_default())
            })
            .then_with(|| a_color.cmp(b_color))
    });

    // Keep the established weighted ranking, then reserve missing luminance levels only by
    // exchanging a duplicated level. This protects the controlled-map baseline from a greedy
    // global objective that can overfit colors outside the currently visible autotiles.
    let mut selected = ranked
        .iter()
        .take(15)
        .map(|(color, _)| *color)
        .collect::<Vec<_>>();
    for level in 0..8 {
        if selected.iter().any(|color| luminance(*color) == level) {
            continue;
        }
        let replacement = ranked
            .iter()
            .find(|(color, _)| luminance(*color) == level)
            .map(|(color, _)| *color);
        if let Some(color) = replacement {
            let mut level_counts = BTreeMap::<u8, usize>::new();
            for &selected_color in &selected {
                *level_counts.entry(luminance(selected_color)).or_default() += 1;
            }
            if let Some(index) = selected
                .iter()
                .rposition(|selected_color| level_counts[&luminance(*selected_color)] > 1)
            {
                selected[index] = color;
            }
        }
    }

    let mut colors = [0u16; 16];
    for (slot, color) in selected.iter().copied().enumerate() {
        colors[slot + 1] = color;
    }
    let used = selected.len() + 1;
    let palette = MdPalette {
        colors,
        used_colors: used,
    };
    let out_indices = remap_indices_to_palette15(palette_rgb, indices, &palette);
    Ok((palette, out_indices))
}

/// Remaps indexed pixels to an already selected BGR9 palette. Source index zero remains
/// transparent. Scene planners can reuse it to apply a selected palette consistently to the
/// source indices consumed by a map compiler.
pub fn remap_indices_to_palette15(
    palette_rgb: &[[u8; 3]],
    indices: &[u8],
    palette: &MdPalette,
) -> Vec<u8> {
    let mut remap = [0u8; 256];
    let used = palette.used_colors.min(16);
    for (source_index, &rgb) in palette_rgb.iter().enumerate().skip(1).take(255) {
        let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
        let mut best_slot = 1u8;
        let mut best_distance = i32::MAX;
        for (slot, &candidate) in palette.colors.iter().enumerate().take(used).skip(1) {
            let distance = bgr9_ramp_distance(target, candidate) as i32;
            if distance < best_distance {
                best_distance = distance;
                best_slot = slot as u8;
            }
        }
        remap[source_index] = best_slot;
    }
    indices
        .iter()
        .map(|&source_index| {
            if source_index == 0 {
                0
            } else {
                remap[source_index as usize]
            }
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::{
        MdPalette, bgr9_ramp_distance, quantize_to_md_palette15_local_contrast, rgb_to_md_bgr9,
    };

    fn luma_level(bgr9: u16) -> u8 {
        let r = (bgr9 >> 1) & 7;
        let g = (bgr9 >> 5) & 7;
        let b = (bgr9 >> 9) & 7;
        ((299 * r + 587 * g + 114 * b + 500) / 1000) as u8
    }

    #[test]
    fn local_contrast_quantizer_keeps_luminance_ramp_and_transparency() {
        let mut colors_by_level = vec![Vec::<[u8; 3]>::new(); 8];
        for r in 0..8u8 {
            for g in 0..8u8 {
                for b in 0..8u8 {
                    let level =
                        ((299 * u16::from(r) + 587 * u16::from(g) + 114 * u16::from(b) + 500)
                            / 1000) as usize;
                    if colors_by_level[level].len() < 2 {
                        colors_by_level[level].push([r * 32, g * 32, b * 32]);
                    }
                }
            }
        }
        assert!(colors_by_level.iter().all(|colors| colors.len() == 2));
        let palette_rgb = std::iter::once([0, 0, 0])
            .chain(colors_by_level.iter().flatten().copied())
            .collect::<Vec<_>>();
        let mut indices = (1..=16)
            .flat_map(|index| std::iter::repeat_n(index, 4))
            .collect::<Vec<_>>();
        indices[0] = 0;

        let (palette, remapped) =
            quantize_to_md_palette15_local_contrast(&palette_rgb, &indices, 16, 4).unwrap();
        let kept_levels = palette.colors[1..palette.used_colors]
            .iter()
            .map(|&color| luma_level(color))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(kept_levels, (0..8).collect());
        assert_eq!(remapped[0], 0, "source index zero remains transparent");
        assert!(remapped.iter().all(|&index| index <= 15));
        assert_eq!(palette.used_colors, 16);
    }

    #[test]
    fn local_contrast_quantizer_is_deterministic_and_checks_dimensions() {
        let palette = vec![[0, 0, 0], [24, 40, 56], [224, 208, 192]];
        let indices = vec![1, 1, 2, 2, 1, 2, 1, 2];
        let first = quantize_to_md_palette15_local_contrast(&palette, &indices, 4, 2).unwrap();
        let second = quantize_to_md_palette15_local_contrast(&palette, &indices, 4, 2).unwrap();
        assert_eq!(first, second);
        assert!(quantize_to_md_palette15_local_contrast(&palette, &indices, 3, 2).is_err());
    }

    #[test]
    fn remap_uses_the_scene_palette_and_keeps_zero_transparent() {
        let source_palette = vec![[0, 0, 0], [255, 0, 0], [0, 0, 255], [128, 0, 0]];
        let mut colors = [0u16; 16];
        colors[1] = rgb_to_md_bgr9(255, 0, 0);
        colors[2] = rgb_to_md_bgr9(0, 0, 255);
        let selected = MdPalette {
            colors,
            used_colors: 3,
        };
        assert_eq!(
            super::remap_indices_to_palette15(&source_palette, &[0, 1, 2, 3], &selected),
            vec![0, 1, 2, 1]
        );
    }

    #[test]
    fn ramp_distance_weights_luminance_separation() {
        // The RGB-only distance between the two CRAM colors is 3 * 7^2. The additional
        // luminance term gives smooth light/dark steps enough weight during remapping.
        assert_eq!(bgr9_ramp_distance(0x000, 0xeee), 245);
        assert_eq!(bgr9_ramp_distance(0xeee, 0x000), 245);
    }

    #[test]
    fn local_contrast_quantizer_rewards_colors_supported_by_repeated_tiles() {
        let mut same_luma = Vec::new();
        for r in 0..8u8 {
            for g in 0..8u8 {
                for b in 0..8u8 {
                    let level =
                        ((299 * u16::from(r) + 587 * u16::from(g) + 114 * u16::from(b) + 500)
                            / 1000) as u8;
                    if level == 4 {
                        same_luma.push([r * 32, g * 32, b * 32]);
                    }
                }
            }
        }
        same_luma.sort_by_key(|rgb| sgd_maker_md_gfx::rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]));
        let palette_rgb = std::iter::once([0, 0, 0])
            .chain(same_luma.into_iter().take(16))
            .collect::<Vec<_>>();
        let mut indices = vec![0u8; 23 * 8 * 8];
        for tile in 0..15 {
            for y in 0..8 {
                let start = y * 23 * 8 + tile * 8;
                indices[start..start + 8].fill((tile + 1) as u8);
            }
        }
        // The final eight source tiles repeat a minority color. Tile support should preserve it
        // over one of the equally frequent colors confined to a single tile.
        for tile in 15..23 {
            let start = tile * 8;
            indices[start..start + 8].fill(16);
        }

        let (palette, _) =
            quantize_to_md_palette15_local_contrast(&palette_rgb, &indices, 23 * 8, 8).unwrap();
        let special = sgd_maker_md_gfx::rgb_to_md_bgr9(
            palette_rgb[16][0],
            palette_rgb[16][1],
            palette_rgb[16][2],
        );
        assert!(palette.colors[1..palette.used_colors].contains(&special));
    }

    #[test]
    fn local_contrast_quantizer_preserves_a_smooth_ramp_pair() {
        let mut palette_rgb = vec![[0, 0, 0]; 17];
        palette_rgb[1] = [96, 96, 96]; // BGR9 gray level 3
        palette_rgb[16] = [96, 128, 96]; // adjacent gray level 4
        for (index, color) in (2..=15).zip([
            [0, 0, 255],
            [0, 64, 255],
            [0, 128, 255],
            [0, 192, 255],
            [0, 255, 255],
            [0, 0, 128],
            [0, 64, 128],
            [0, 128, 128],
            [0, 192, 128],
            [0, 255, 128],
            [128, 0, 255],
            [128, 64, 255],
            [128, 128, 255],
            [128, 192, 255],
        ]) {
            palette_rgb[index] = color;
        }

        let mut indices = vec![0u8; 15 * 8 * 8];
        for y in 0..8 {
            for x in 0..8 {
                indices[y * 15 * 8 + x] = if (x + y) % 2 == 0 { 1 } else { 16 };
            }
        }
        for tile in 1..15 {
            for y in 0..8 {
                let start = y * 15 * 8 + tile * 8;
                indices[start..start + 4].fill(tile as u8 + 1);
            }
        }

        let (palette, _) =
            quantize_to_md_palette15_local_contrast(&palette_rgb, &indices, 15 * 8, 8).unwrap();
        let effective = &palette.colors[1..palette.used_colors];
        assert!(effective.contains(&sgd_maker_md_gfx::rgb_to_md_bgr9(96, 96, 96)));
        assert!(effective.contains(&sgd_maker_md_gfx::rgb_to_md_bgr9(96, 128, 96)));
    }

    #[test]
    fn local_contrast_quantizer_preserves_a_cool_lilac_ramp_pair() {
        // Keep a cool, low-contrast ramp together when both levels have equal primary support.
        // This guards the wall-like material class that is easy to lose beside larger flat areas.
        let mut palette_rgb = vec![[0, 0, 0]; 17];
        palette_rgb[1] = [96, 96, 128];
        palette_rgb[16] = [128, 96, 160];
        for (index, color) in (2..=15).zip([
            [0, 0, 255],
            [0, 64, 255],
            [0, 128, 255],
            [0, 192, 255],
            [0, 255, 255],
            [0, 0, 128],
            [0, 64, 128],
            [0, 128, 128],
            [0, 192, 128],
            [0, 255, 128],
            [128, 0, 255],
            [128, 64, 255],
            [128, 128, 255],
            [128, 192, 255],
        ]) {
            palette_rgb[index] = color;
        }

        let mut indices = vec![0u8; 15 * 8 * 8];
        for y in 0..8 {
            for x in 0..8 {
                indices[y * 15 * 8 + x] = if (x + y) % 2 == 0 { 1 } else { 16 };
            }
        }
        for tile in 1..15 {
            for y in 0..8 {
                let start = y * 15 * 8 + tile * 8;
                indices[start..start + 4].fill(tile as u8 + 1);
            }
        }

        let (palette, _) =
            quantize_to_md_palette15_local_contrast(&palette_rgb, &indices, 15 * 8, 8).unwrap();
        let effective = &palette.colors[1..palette.used_colors];
        assert!(effective.contains(&sgd_maker_md_gfx::rgb_to_md_bgr9(96, 96, 128)));
        assert!(effective.contains(&sgd_maker_md_gfx::rgb_to_md_bgr9(128, 96, 160)));
    }
}
