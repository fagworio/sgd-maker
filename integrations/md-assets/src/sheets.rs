use crate::resolver::DecodedAssetImage;
use std::collections::BTreeMap;

/// Extracted RM2K3 ChipSet sheets in logical 16x16 metatile / 48x64 autotile layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChipsetSheets {
    pub lower_sheet_width: usize,
    pub lower_sheet_height: usize,
    pub lower_sheet_indices: Vec<u8>,
    pub upper_sheet_width: usize,
    pub upper_sheet_height: usize,
    pub upper_sheet_indices: Vec<u8>,
    pub autotile_blocks: BTreeMap<u8, Vec<u8>>,
    /// RM2K3 water A1/A2/B source region, 96x128 indexed pixels.
    pub water_sheet_indices: Vec<u8>,
    /// C1-C3 animation frames, ordered block, frame, quadrant (TL, TR, BL, BR).
    pub c_animation_tiles: Vec<[u8; 32]>,
}

/// Slices a standard 480x256 RM2K3 ChipSet into lower/upper metatile sheets and autotile blocks.
/// RM2K3 ChipSet layout: 30x16 metatiles (each 16x16):
/// - Cols 0..5, Rows 0..7 (blocks 0..11, 3x4 metatiles = 48x64 each): autotiles / ocean / animated
/// - E IDs are row-major in cols 12..17 rows 0..15, then cols 18..23 rows 0..7.
/// - F IDs are row-major in cols 18..23 rows 8..15, then cols 24..29 rows 0..15.
pub fn extract_chipset_sheets(img: &DecodedAssetImage) -> Result<ChipsetSheets, String> {
    if img.width < 480 || img.height < 256 {
        return Err(format!(
            "ChipSet '{}' dimensions {}x{} smaller than RM2K3 480x256",
            img.name, img.width, img.height
        ));
    }

    let copy_metatile =
        |src_mx: usize, src_my: usize, dst: &mut [u8], dst_w: usize, dst_idx: usize| {
            let cols_16 = dst_w / 16;
            let dx = (dst_idx % cols_16) * 16;
            let dy = (dst_idx / cols_16) * 16;
            for py in 0..16 {
                let s_off = (src_my * 16 + py) * img.width + src_mx * 16;
                let d_off = (dy + py) * dst_w + dx;
                dst[d_off..d_off + 16].copy_from_slice(&img.indices[s_off..s_off + 16]);
            }
        };

    // Pack 144 lower tiles into a 96x384 (6 cols * 24 rows) or 256x144 (16 cols * 9 rows) sheet
    let sheet_w = 96usize;
    // 144 E tiles plus three C animation frame-0 metatiles.
    let sheet_h = 400usize;
    let mut lower_sheet = vec![0u8; sheet_w * sheet_h];
    let mut upper_sheet = vec![0u8; sheet_w * sheet_h];

    for idx in 0usize..144 {
        let (mx, my) = if idx < 96 {
            (12 + idx % 6, idx / 6)
        } else {
            (18 + (idx - 96) % 6, (idx - 96) / 6)
        };
        copy_metatile(mx, my, &mut lower_sheet, sheet_w, idx);
    }

    for idx in 0usize..144 {
        let (mx, my) = if idx < 48 {
            (18 + idx % 6, 8 + idx / 6)
        } else {
            (24 + (idx - 48) % 6, (idx - 48) / 6)
        };
        copy_metatile(mx, my, &mut upper_sheet, sheet_w, idx);
    }

    // The bitmap places D5..D12 in cols 6..12 and D1..D4 in cols 0..6.
    // Map tile IDs are ordered D1..D12, so restore that semantic order here.
    let mut autotile_blocks = BTreeMap::new();
    for block in 0u8..12 {
        let (bx, by) = if block < 4 {
            (usize::from(block % 2) * 3, usize::from(block / 2) * 4 + 8)
        } else {
            let b = block - 4;
            (usize::from(b % 2) * 3 + 6, usize::from(b / 2) * 4)
        };
        if bx * 16 + 48 <= img.width && by * 16 + 64 <= img.height {
            let mut blk = vec![0u8; 48 * 64];
            for py in 0..64 {
                let s_off = (by * 16 + py) * img.width + bx * 16;
                blk[py * 48..(py + 1) * 48].copy_from_slice(&img.indices[s_off..s_off + 48]);
            }
            autotile_blocks.insert(block, blk);
        }
    }

    let mut water_sheet_indices = vec![0u8; 96 * 128];
    for py in 0..128 {
        let src = py * img.width;
        let dst = py * 96;
        water_sheet_indices[dst..dst + 96].copy_from_slice(&img.indices[src..src + 96]);
    }

    // C1-C3 occupy columns 3..5 and frames rows 4..7. Keep the first frame in
    // the static sheet for map compilation and retain all four for runtime DMA.
    let mut c_animation_tiles = Vec::with_capacity(3 * 4 * 4);
    for block in 0usize..3 {
        copy_metatile(3 + block, 4, &mut lower_sheet, sheet_w, 144 + block);
        for frame in 0usize..4 {
            for quadrant in 0usize..4 {
                let x = (3 + block) * 16 + (quadrant % 2) * 8;
                let y = (4 + frame) * 16 + (quadrant / 2) * 8;
                let mut tile = [0u8; 32];
                for py in 0..8 {
                    for px in 0..4 {
                        let i = (y + py) * img.width + x + px * 2;
                        tile[py * 4 + px] =
                            ((img.indices[i] & 0x0f) << 4) | (img.indices[i + 1] & 0x0f);
                    }
                }
                c_animation_tiles.push(tile);
            }
        }
    }

    Ok(ChipsetSheets {
        lower_sheet_width: sheet_w,
        lower_sheet_height: sheet_h,
        lower_sheet_indices: lower_sheet,
        upper_sheet_width: sheet_w,
        upper_sheet_height: sheet_h,
        upper_sheet_indices: upper_sheet,
        autotile_blocks,
        water_sheet_indices,
        c_animation_tiles,
    })
}

#[cfg(test)]
mod chipset_tests {
    use super::*;
    use crate::resolver::{AssetCategory, AssetOrigin, DecodedAssetImage};
    use std::path::PathBuf;

    fn probe_image(indices: Vec<u8>, name: &str) -> DecodedAssetImage {
        DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: name.to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0]; 256],
            indices,
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: String::new(),
        }
    }

    fn paint_cell(indices: &mut [u8], tile_x: usize, tile_y: usize, value: u8) {
        for y in tile_y * 16..tile_y * 16 + 16 {
            let row = y * 480;
            for x in tile_x * 16..tile_x * 16 + 16 {
                indices[row + x] = value;
            }
        }
    }

    #[test]
    fn chipset_autotile_blocks_follow_rm2k3_d1_to_d12_id_order() {
        let locations = [
            (0, 8),
            (3, 8),
            (0, 12),
            (3, 12),
            (6, 0),
            (9, 0),
            (6, 4),
            (9, 4),
            (6, 8),
            (9, 8),
            (6, 12),
            (9, 12),
        ];
        let mut indices = vec![0; 480 * 256];
        for (block, &(tile_x, tile_y)) in locations.iter().enumerate() {
            for y in tile_y * 16..tile_y * 16 + 64 {
                let row = y * 480;
                for x in tile_x * 16..tile_x * 16 + 48 {
                    indices[row + x] = block as u8 + 1;
                }
            }
        }
        let image = DecodedAssetImage {
            category: AssetCategory::ChipSet,
            name: "index-probe".to_owned(),
            width: 480,
            height: 256,
            palette_rgb: vec![[0, 0, 0]; 256],
            indices,
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: String::new(),
        };

        let sheets = extract_chipset_sheets(&image).expect("standard ChipSet layout");
        for block in 0u8..12 {
            assert_eq!(
                sheets.autotile_blocks[&block],
                vec![block + 1; 48 * 64],
                "raw tile block {} maps to D{}",
                4000 + u32::from(block) * 50,
                block + 1
            );
        }
    }

    #[test]
    fn chipset_c1_to_c3_first_frames_are_extracted_from_their_own_columns() {
        let mut indices = vec![0; 480 * 256];
        for block in 0usize..3 {
            paint_cell(&mut indices, 3 + block, 4, block as u8 + 21);
            for frame in 1..4 {
                paint_cell(&mut indices, 3 + block, 4 + frame, block as u8 + 51);
            }
        }
        let image = probe_image(indices, "animation-index-probe");
        let sheets = extract_chipset_sheets(&image).expect("standard ChipSet layout");
        for block in 0usize..3 {
            for y in 0..16 {
                let start = 384 * 96 + y * 96 + block * 16;
                assert_eq!(
                    &sheets.lower_sheet_indices[start..start + 16],
                    vec![block as u8 + 21; 16]
                );
            }
        }
    }

    #[test]
    fn chipset_c_animation_tiles_preserve_all_four_frames_and_quadrants() {
        let mut indices = vec![0; 480 * 256];
        for block in 0usize..3 {
            for frame in 0usize..4 {
                paint_cell(
                    &mut indices,
                    3 + block,
                    4 + frame,
                    (1 + block * 4 + frame) as u8,
                );
            }
        }
        let sheets = extract_chipset_sheets(&probe_image(indices, "c-animation-probe"))
            .expect("standard ChipSet layout");
        assert_eq!(sheets.c_animation_tiles.len(), 3 * 4 * 4);
        for block in 0usize..3 {
            for frame in 0usize..4 {
                let value = (1 + block * 4 + frame) as u8;
                for quadrant in 0usize..4 {
                    let tile = &sheets.c_animation_tiles[(block * 4 + frame) * 4 + quadrant];
                    assert!(tile.iter().all(|byte| *byte == value * 0x11));
                }
            }
        }
    }

    #[test]
    fn chipset_water_region_preserves_a1_a2_and_deep_water_source_pixels() {
        let mut indices = vec![0; 480 * 256];
        for y in 0..128 {
            for x in 0..96 {
                indices[y * 480 + x] = ((y / 16) * 6 + x / 16 + 1) as u8;
            }
        }
        let sheets = extract_chipset_sheets(&probe_image(indices.clone(), "water-index-probe"))
            .expect("standard ChipSet layout");
        assert_eq!(sheets.water_sheet_indices.len(), 96 * 128);
        for y in [0usize, 63, 64, 127] {
            assert_eq!(
                &sheets.water_sheet_indices[y * 96..(y + 1) * 96],
                &indices[y * 480..y * 480 + 96]
            );
        }
    }

    #[test]
    fn chipset_e_and_f_tiles_follow_rm2k3_row_major_ids_across_both_blocks() {
        let mut indices = vec![0; 480 * 256];
        let mut expected_e = Vec::new();
        for idx in 0usize..144 {
            let (x, y) = if idx < 96 {
                (12 + idx % 6, idx / 6)
            } else {
                (18 + (idx - 96) % 6, (idx - 96) / 6)
            };
            let value = idx as u8 + 1;
            paint_cell(&mut indices, x, y, value);
            expected_e.push(value);
        }
        let mut expected_f = Vec::new();
        for idx in 0usize..144 {
            let (x, y) = if idx < 48 {
                (18 + idx % 6, 8 + idx / 6)
            } else {
                (24 + (idx - 48) % 6, (idx - 48) / 6)
            };
            let value = idx as u8 + 1;
            paint_cell(&mut indices, x, y, value);
            expected_f.push(value);
        }
        let sheets = extract_chipset_sheets(&probe_image(indices, "static-index-probe"))
            .expect("standard ChipSet layout");
        for idx in 0usize..144 {
            let x = (idx % 6) * 16;
            let y = (idx / 6) * 16;
            for py in 0..16 {
                let start = (y + py) * sheets.lower_sheet_width + x;
                assert_eq!(
                    &sheets.lower_sheet_indices[start..start + 16],
                    vec![expected_e[idx]; 16],
                    "E index {idx}"
                );
                let upper_start = (y + py) * sheets.upper_sheet_width + x;
                assert_eq!(
                    &sheets.upper_sheet_indices[upper_start..upper_start + 16],
                    vec![expected_f[idx]; 16],
                    "F index {idx}"
                );
            }
        }
    }
}

/// Extracts a 16x16 downsampled/cropped character frame (3 frames x 4 directions) from an RM2K3 CharSet (288x256).
/// RM2K3 CharSet grid: 4x2 characters, each 72x128 (3 frames of 24px wide x 4 directions of 32px tall).
pub fn extract_charset_frames_16x16(
    img: &DecodedAssetImage,
    char_index: usize,
) -> Result<[[u8; 16 * 16]; 12], String> {
    if img.width < 288 || img.height < 256 {
        return Err(format!(
            "CharSet '{}' dimensions {}x{} smaller than RM2K3 288x256",
            img.name, img.width, img.height
        ));
    }
    if char_index >= 8 {
        return Err(format!("CharSet char_index {char_index} out of 0..8"));
    }
    let cx = (char_index % 4) * 72;
    let cy = (char_index / 4) * 128;

    let mut frames = [[0u8; 16 * 16]; 12];
    for dir in 0..4 {
        for pat in 0..3 {
            let fx = cx + pat * 24;
            let fy = cy + dir * 32;
            let out = &mut frames[dir * 3 + pat];
            // Sample 24x32 cell cleanly into 16x16 preserving head, torso and feet silhouettes
            for dy in 0..16 {
                let sy = fy + (dy * 32) / 16 + 1;
                for dx in 0..16 {
                    let sx = fx + 4 + dx; // center 16px horizontally out of 24px cell
                    out[dy * 16 + dx] = img.indices[sy.min(img.height - 1) * img.width + sx];
                }
            }
        }
    }
    Ok(frames)
}

/// Extracts a 32x32 frame from a BattleCharSet (144x384: 3 frames x 8 poses of 48x48).
pub fn extract_battlecharset_pose_32x32(
    img: &DecodedAssetImage,
    pose_row: usize,
    frame_col: usize,
) -> Result<[u8; 32 * 32], String> {
    if img.width < 144 || img.height < 48 * (pose_row + 1) {
        return Err(format!(
            "BattleCharSet '{}' dimensions {}x{} too small for pose {pose_row}",
            img.name, img.width, img.height
        ));
    }
    let fx = (frame_col % 3) * 48;
    let fy = pose_row * 48;
    let mut out = [0u8; 32 * 32];
    for dy in 0..32 {
        let sy = fy + 8 + dy; // centered 32x32 crop of 48x48 cell
        for dx in 0..32 {
            let sx = fx + 8 + dx;
            out[dy * 32 + dx] = img.indices[sy * img.width + sx];
        }
    }
    Ok(out)
}

/// Adapts a Monster or Backdrop image to exact `dst_w x dst_h` dimensions using nearest-neighbor sampling.
pub fn adapt_image_nearest(img: &DecodedAssetImage, dst_w: usize, dst_h: usize) -> Vec<u8> {
    let mut out = vec![0u8; dst_w * dst_h];
    for dy in 0..dst_h {
        let sy = (dy * img.height) / dst_h;
        for dx in 0..dst_w {
            let sx = (dx * img.width) / dst_w;
            out[dy * dst_w + dx] = img.indices[sy * img.width + sx];
        }
    }
    out
}

/// Extracts exact 24x32 character frames (3 frames x 4 directions) from an RM2K3 CharSet (288x256).
pub fn extract_charset_frames_24x32(
    img: &DecodedAssetImage,
    char_index: usize,
) -> Result<[[u8; 24 * 32]; 12], String> {
    if img.width < 288 || img.height < 256 {
        return Err(format!(
            "CharSet '{}' dimensions {}x{} smaller than RM2K3 288x256",
            img.name, img.width, img.height
        ));
    }
    if char_index >= 8 {
        return Err(format!("CharSet char_index {char_index} out of 0..8"));
    }
    let cx = (char_index % 4) * 72;
    let cy = (char_index / 4) * 128;

    let mut frames = [[0u8; 24 * 32]; 12];
    for dir in 0..4 {
        for pat in 0..3 {
            let fx = cx + pat * 24;
            let fy = cy + dir * 32;
            let out = &mut frames[dir * 3 + pat];
            for py in 0..32 {
                let s_off = (fy + py) * img.width + fx;
                out[py * 24..(py + 1) * 24].copy_from_slice(&img.indices[s_off..s_off + 24]);
            }
        }
    }
    Ok(frames)
}

/// Encodes all 12 frames of one RM2K3 event character as 3x4 column-major VDP sprites.
/// The RM2K3 translucent flag is approximated with a deterministic 50% checkerboard stipple;
/// Mega Drive sprites do not provide per-sprite alpha blending.
pub fn encode_event_character_frames(
    img: &DecodedAssetImage,
    character_index: usize,
    translucent: bool,
) -> Result<Vec<Vec<[u8; 32]>>, String> {
    let source_frames = extract_charset_frames_24x32(img, character_index)?;
    let mut encoded_frames = Vec::with_capacity(source_frames.len());
    for source_frame in source_frames {
        let mut pixels = source_frame.to_vec();
        if translucent {
            for y in 0..32 {
                for x in 0..24 {
                    let pixel = &mut pixels[y * 24 + x];
                    if *pixel != 0 && (x + y) % 2 == 0 {
                        *pixel = 0;
                    }
                }
            }
        }
        if pixels.iter().any(|pixel| *pixel > 15) {
            return Err(format!(
                "event CharSet '{}' contains an unquantized pixel index above 15",
                img.name
            ));
        }
        let tiles = encode_sprite_rect_column_major(&pixels, 24, 0, 0, 3, 4);
        if tiles.len() != 12 {
            return Err(format!(
                "event CharSet '{}' encoded {} tiles for a 3x4 sprite frame",
                img.name,
                tiles.len()
            ));
        }
        encoded_frames.push(tiles);
    }
    Ok(encoded_frames)
}

/// Extracts an exact 48x48 pose frame from a BattleCharSet (144x384: 3 frames x 8 poses of 48x48).
pub fn extract_battlecharset_pose_48x48(
    img: &DecodedAssetImage,
    pose_row: usize,
    frame_col: usize,
) -> Result<[u8; 48 * 48], String> {
    if img.width < 144 || img.height < 48 * (pose_row + 1) {
        return Err(format!(
            "BattleCharSet '{}' dimensions {}x{} too small for pose {pose_row}",
            img.name, img.width, img.height
        ));
    }
    let fx = (frame_col % 3) * 48;
    let fy = pose_row * 48;
    let mut out = [0u8; 48 * 48];
    for py in 0..48 {
        let s_off = (fy + py) * img.width + fx;
        out[py * 48..(py + 1) * 48].copy_from_slice(&img.indices[s_off..s_off + 48]);
    }
    Ok(out)
}

/// Centers an image onto a `dst_w x dst_h` transparent (0) canvas without distorting aspect ratio.
pub fn pad_center_image(img: &DecodedAssetImage, dst_w: usize, dst_h: usize) -> Vec<u8> {
    let mut out = vec![0u8; dst_w * dst_h];
    let ox = dst_w.saturating_sub(img.width) / 2;
    let oy = dst_h.saturating_sub(img.height) / 2;
    let copy_w = img.width.min(dst_w);
    let copy_h = img.height.min(dst_h);
    for y in 0..copy_h {
        let sy = y + img.height.saturating_sub(dst_h) / 2;
        let sx = img.width.saturating_sub(dst_w) / 2;
        let s_off = sy * img.width + sx;
        let d_off = (oy + y) * dst_w + ox;
        out[d_off..d_off + copy_w].copy_from_slice(&img.indices[s_off..s_off + copy_w]);
    }
    out
}

/// Encodes a sub-rectangle `(rx, ry, rw_tiles*8, rh_tiles*8)` into Mega Drive 4bpp 8x8 tiles
/// in column-major order (required by Mega Drive VDP hardware sprites).
pub fn encode_sprite_rect_column_major(
    pixels: &[u8],
    img_w: usize,
    rx: usize,
    ry: usize,
    rw_tiles: usize,
    rh_tiles: usize,
) -> Vec<[u8; 32]> {
    let mut tiles = Vec::with_capacity(rw_tiles * rh_tiles);
    for tx in 0..rw_tiles {
        for ty in 0..rh_tiles {
            let mut tile = [0u8; 32];
            for py in 0..8 {
                let sy = ry + ty * 8 + py;
                for px4 in 0..4 {
                    let sx = rx + tx * 8 + px4 * 2;
                    let p0 = pixels[sy * img_w + sx] & 0x0F;
                    let p1 = pixels[sy * img_w + sx + 1] & 0x0F;
                    tile[py * 4 + px4] = (p0 << 4) | p1;
                }
            }
            tiles.push(tile);
        }
    }
    tiles
}

/// UI pieces extracted from RM2K3 System (160x80): window background gradient rows (0,0 32x32),
/// frame corners/edges (32,0 32x32), a right-pointing cursor derived from the System down-arrow
/// (128,16) and gauge colour indices sampled from the System colour swatches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemUiSlices {
    pub bg_rows: [[u8; 64]; 4],
    pub frame_tl: [u8; 64],
    pub frame_t: [u8; 64],
    pub frame_tr: [u8; 64],
    pub frame_l: [u8; 64],
    pub frame_r: [u8; 64],
    pub frame_bl: [u8; 64],
    pub frame_b: [u8; 64],
    pub frame_br: [u8; 64],
    pub cursor_8x8: [u8; 64],
    pub gauge_border_idx: u8,
    pub gauge_bg_idx: u8,
    pub gauge_hp_idx: u8,
    pub gauge_mp_idx: u8,
    pub gauge_atb_idx: u8,
}

fn copy_8x8(img: &DecodedAssetImage, x: usize, y: usize) -> [u8; 64] {
    let mut out = [0u8; 64];
    for py in 0..8 {
        let s_off = (y + py) * img.width + x;
        out[py * 8..(py + 1) * 8].copy_from_slice(&img.indices[s_off..s_off + 8]);
    }
    out
}

pub fn extract_system_ui_slices(img: &DecodedAssetImage) -> Result<SystemUiSlices, String> {
    if img.width < 160 || img.height < 80 {
        return Err(format!(
            "System '{}' dimensions {}x{} smaller than RM2K3 160x80",
            img.name, img.width, img.height
        ));
    }
    let arrow = copy_8x8(img, 128, 16);
    let mut cursor = [0u8; 64];
    for y in 0..8 {
        for x in 0..8 {
            cursor[y * 8 + x] = arrow[x * 8 + y]; // transpose: down arrow -> right arrow
        }
    }
    let px = |x: usize, y: usize| img.indices[y * img.width + x];
    Ok(SystemUiSlices {
        bg_rows: [
            copy_8x8(img, 8, 0),
            copy_8x8(img, 8, 8),
            copy_8x8(img, 8, 16),
            copy_8x8(img, 8, 24),
        ],
        frame_tl: copy_8x8(img, 32, 0),
        frame_t: copy_8x8(img, 40, 0),
        frame_tr: copy_8x8(img, 56, 0),
        frame_l: copy_8x8(img, 32, 8),
        frame_r: copy_8x8(img, 56, 8),
        frame_bl: copy_8x8(img, 32, 24),
        frame_b: copy_8x8(img, 40, 24),
        frame_br: copy_8x8(img, 56, 24),
        cursor_8x8: cursor,
        gauge_border_idx: px(4, 36),
        gauge_bg_idx: px(100, 36),
        gauge_hp_idx: px(24, 76),
        gauge_mp_idx: px(24, 62),
        gauge_atb_idx: px(72, 54),
    })
}

#[cfg(test)]
mod event_graphic_sprite_tests {
    use super::encode_event_character_frames;
    use crate::resolver::{AssetCategory, AssetOrigin, DecodedAssetImage};
    use std::path::PathBuf;

    fn charset_probe() -> DecodedAssetImage {
        let mut indices = vec![0; 288 * 256];
        for y in 0..128 {
            for x in 0..72 {
                indices[y * 288 + x] = 5;
            }
        }
        indices[1] = 0; // Keep source color index zero transparent.
        DecodedAssetImage {
            category: AssetCategory::CharSet,
            name: "Npc".to_owned(),
            width: 288,
            height: 256,
            palette_rgb: vec![[0, 0, 0]; 16],
            indices,
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("fixture-only"),
            source_sha256: String::new(),
        }
    }

    #[test]
    fn event_sprite_frames_keep_transparency_and_apply_stable_stipple() {
        let image = charset_probe();

        let opaque = encode_event_character_frames(&image, 0, false).expect("opaque frames");
        let translucent = encode_event_character_frames(&image, 0, true).expect("stippled frames");

        assert_eq!(opaque.len(), 12);
        assert_eq!(opaque[0].len(), 12);
        assert_eq!(opaque[0][0][0], 0x50);
        assert_eq!(translucent[0][0][0], 0x00);
        assert_eq!(translucent[0][0][1], 0x05);
    }

    #[test]
    fn synthetic_3x4_sprite_orders_12_distinct_tiles_column_major_for_all_12_frames() {
        let mut indices = vec![0u8; 288 * 256];
        for dir in 0..4usize {
            for pat in 0..3usize {
                let fx = pat * 24;
                let fy = dir * 32;
                for ty in 0..4usize {
                    for tx in 0..3usize {
                        let tile_val = (tx * 4 + ty + 1) as u8;
                        for py in 0..8usize {
                            for px in 0..8usize {
                                indices[(fy + ty * 8 + py) * 288 + (fx + tx * 8 + px)] = tile_val;
                            }
                        }
                    }
                }
                let frame_marker = ((dir * 3 + pat) % 15 + 1) as u8;
                indices[fy * 288 + fx] = frame_marker;
            }
        }
        let img = DecodedAssetImage {
            category: AssetCategory::CharSet,
            name: "Synthetic3x4".to_owned(),
            width: 288,
            height: 256,
            palette_rgb: vec![[0, 0, 0]; 16],
            indices,
            origin: AssetOrigin::ProjectLocal,
            source_path: PathBuf::from("synthetic-3x4"),
            source_sha256: String::new(),
        };

        let frames = encode_event_character_frames(&img, 0, false).expect("12 synthetic frames");
        assert_eq!(frames.len(), 12);
        for (frame_idx, tiles) in frames.iter().enumerate() {
            assert_eq!(tiles.len(), 12);
            let expected_marker = ((frame_idx % 15) + 1) as u8;
            for (t, tile) in tiles.iter().enumerate() {
                let expected = (t + 1) as u8;
                for (byte_idx, &byte) in tile.iter().enumerate() {
                    let hi = (byte >> 4) & 0x0F;
                    let lo = byte & 0x0F;
                    if t == 0 && byte_idx == 0 {
                        assert_eq!(hi, expected_marker);
                        assert_eq!(lo, expected);
                    } else {
                        assert_eq!(hi, expected);
                        assert_eq!(lo, expected);
                    }
                }
            }
        }
    }
}
