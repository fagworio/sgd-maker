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
}

/// Slices a standard 480x256 RM2K3 ChipSet into lower/upper metatile sheets and autotile blocks.
/// RM2K3 ChipSet layout: 30x16 metatiles (each 16x16):
/// - Cols 0..5, Rows 0..7 (blocks 0..11, 3x4 metatiles = 48x64 each): autotiles / ocean / animated
/// - Cols 12..17 (6 cols x 16 rows) + Cols 18..23 rows 0..7: 144 Lower Static metatiles
/// - Cols 18..23 rows 8..15 + Cols 24..29 rows 0..15: 144 Upper metatiles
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
    let sheet_h = 384usize;
    let mut lower_sheet = vec![0u8; sheet_w * sheet_h];
    let mut upper_sheet = vec![0u8; sheet_w * sheet_h];

    let mut li = 0usize;
    for mx in 12..18 {
        for my in 0..16 {
            copy_metatile(mx, my, &mut lower_sheet, sheet_w, li);
            li += 1;
        }
    }
    for mx in 18..24 {
        for my in 0..8 {
            copy_metatile(mx, my, &mut lower_sheet, sheet_w, li);
            li += 1;
        }
    }

    let mut ui = 0usize;
    for mx in 18..24 {
        for my in 8..16 {
            copy_metatile(mx, my, &mut upper_sheet, sheet_w, ui);
            ui += 1;
        }
    }
    for mx in 24..30 {
        for my in 0..16 {
            copy_metatile(mx, my, &mut upper_sheet, sheet_w, ui);
            ui += 1;
        }
    }

    // Extract 12 autotile blocks (48x64 each):
    // Blocks 0..7 in cols 6..12 rows 0..16, blocks 8..11 in cols 0..6 rows 8..16
    let mut autotile_blocks = BTreeMap::new();
    for block in 0u8..12 {
        let (bx, by) = if block < 8 {
            (usize::from(block % 2) * 3 + 6, usize::from(block / 2) * 4)
        } else {
            let b = block - 8;
            (usize::from(b % 2) * 3, usize::from(b / 2) * 4 + 8)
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

    Ok(ChipsetSheets {
        lower_sheet_width: sheet_w,
        lower_sheet_height: sheet_h,
        lower_sheet_indices: lower_sheet,
        upper_sheet_width: sheet_w,
        upper_sheet_height: sheet_h,
        upper_sheet_indices: upper_sheet,
        autotile_blocks,
    })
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
