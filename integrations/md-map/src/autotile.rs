/// Resolves RM2K3 autotile neighborhood variant (`0..=49`) into 4 sub-quadrant
/// indices (`[top_left, top_right, bottom_left, bottom_right]`) inside a 6x8
/// 8x8-subtile grid (3 metatiles wide = 48 px, 4 metatiles tall = 64 px).
///
/// Quadrant index encoding: `row * 6 + col`, where `col in 0..6`, `row in 0..8`.
/// Sub-quadrant layout in a standard RM2K3 48x64 autotile block:
/// - Rows 0..2: inner-corner quarters and the 16x16 preview tile
/// - Rows 2..8, Cols 0..6: border/corner/fill combinations assembled per autotile ID.
pub fn resolve_autotile_quadrants(autotile_id: u8) -> [u8; 4] {
    // Corner fill indices in the 6x8 subtile sheet (center fill at rows 4..6, cols 2..4)
    const FILL_TL: u8 = 4 * 6 + 2;
    const FILL_TR: u8 = 4 * 6 + 3;
    const FILL_BL: u8 = 5 * 6 + 2;
    const FILL_BR: u8 = 5 * 6 + 3;

    // Outer edge / border sub-quadrants
    const EDGE_TOP_L: u8 = 2 * 6 + 2;
    const EDGE_TOP_R: u8 = 2 * 6 + 3;
    const EDGE_BOT_L: u8 = 7 * 6 + 2;
    const EDGE_BOT_R: u8 = 7 * 6 + 3;
    const EDGE_LEFT_T: u8 = 4 * 6;
    const EDGE_LEFT_B: u8 = 5 * 6;
    const EDGE_RIGHT_T: u8 = 4 * 6 + 5;
    const EDGE_RIGHT_B: u8 = 5 * 6 + 5;

    // Outer convex corners
    const OUT_TL: u8 = 2 * 6;
    const OUT_TR: u8 = 2 * 6 + 5;
    const OUT_BL: u8 = 7 * 6;
    const OUT_BR: u8 = 7 * 6 + 5;

    // Inner concave corners (cols 4..6, rows 0..2)
    const IN_TL: u8 = 4;
    const IN_TR: u8 = 5;
    const IN_BL: u8 = 6 + 4;
    const IN_BR: u8 = 6 + 5;

    // Isolated 1x1 block (cols 0..2, rows 0..2)
    const ISO_TL: u8 = 0;
    const ISO_TR: u8 = 1;
    const ISO_BL: u8 = 6;
    const ISO_BR: u8 = 7;

    match autotile_id {
        0 => [FILL_TL, FILL_TR, FILL_BL, FILL_BR],
        1 => [IN_TL, FILL_TR, FILL_BL, FILL_BR],
        2 => [FILL_TL, IN_TR, FILL_BL, FILL_BR],
        3 => [IN_TL, IN_TR, FILL_BL, FILL_BR],
        4 => [FILL_TL, FILL_TR, FILL_BL, IN_BR],
        5 => [IN_TL, FILL_TR, FILL_BL, IN_BR],
        6 => [FILL_TL, IN_TR, FILL_BL, IN_BR],
        7 => [IN_TL, IN_TR, FILL_BL, IN_BR],
        8 => [FILL_TL, FILL_TR, IN_BL, FILL_BR],
        9 => [IN_TL, FILL_TR, IN_BL, FILL_BR],
        10 => [FILL_TL, IN_TR, IN_BL, FILL_BR],
        11 => [IN_TL, IN_TR, IN_BL, FILL_BR],
        12 => [FILL_TL, FILL_TR, IN_BL, IN_BR],
        13 => [IN_TL, FILL_TR, IN_BL, IN_BR],
        14 => [FILL_TL, IN_TR, IN_BL, IN_BR],
        15 => [IN_TL, IN_TR, IN_BL, IN_BR],
        16 => [EDGE_LEFT_T, FILL_TR, EDGE_LEFT_B, FILL_BR],
        17 => [EDGE_LEFT_T, IN_TR, EDGE_LEFT_B, FILL_BR],
        18 => [EDGE_LEFT_T, FILL_TR, EDGE_LEFT_B, IN_BR],
        19 => [EDGE_LEFT_T, IN_TR, EDGE_LEFT_B, IN_BR],
        20 => [EDGE_TOP_L, EDGE_TOP_R, FILL_BL, FILL_BR],
        21 => [EDGE_TOP_L, EDGE_TOP_R, FILL_BL, IN_BR],
        22 => [EDGE_TOP_L, EDGE_TOP_R, IN_BL, FILL_BR],
        23 => [EDGE_TOP_L, EDGE_TOP_R, IN_BL, IN_BR],
        24 => [FILL_TL, EDGE_RIGHT_T, FILL_BL, EDGE_RIGHT_B],
        25 => [FILL_TL, EDGE_RIGHT_T, IN_BL, EDGE_RIGHT_B],
        26 => [IN_TL, EDGE_RIGHT_T, FILL_BL, EDGE_RIGHT_B],
        27 => [IN_TL, EDGE_RIGHT_T, IN_BL, EDGE_RIGHT_B],
        28 => [FILL_TL, FILL_TR, EDGE_BOT_L, EDGE_BOT_R],
        29 => [IN_TL, FILL_TR, EDGE_BOT_L, EDGE_BOT_R],
        30 => [FILL_TL, IN_TR, EDGE_BOT_L, EDGE_BOT_R],
        31 => [IN_TL, IN_TR, EDGE_BOT_L, EDGE_BOT_R],
        32 => [EDGE_LEFT_T, EDGE_RIGHT_T, EDGE_LEFT_B, EDGE_RIGHT_B],
        33 => [EDGE_TOP_L, EDGE_TOP_R, EDGE_BOT_L, EDGE_BOT_R],
        34 => [OUT_TL, EDGE_TOP_R, EDGE_LEFT_B, FILL_BR],
        35 => [OUT_TL, EDGE_TOP_R, EDGE_LEFT_B, IN_BR],
        36 => [EDGE_TOP_L, OUT_TR, FILL_BL, EDGE_RIGHT_B],
        37 => [EDGE_TOP_L, OUT_TR, IN_BL, EDGE_RIGHT_B],
        38 => [FILL_TL, EDGE_RIGHT_T, EDGE_BOT_L, OUT_BR],
        39 => [IN_TL, EDGE_RIGHT_T, EDGE_BOT_L, OUT_BR],
        40 => [EDGE_LEFT_T, FILL_TR, OUT_BL, EDGE_BOT_R],
        41 => [EDGE_LEFT_T, IN_TR, OUT_BL, EDGE_BOT_R],
        42 => [OUT_TL, OUT_TR, EDGE_LEFT_B, EDGE_RIGHT_B],
        43 => [OUT_TL, EDGE_TOP_R, OUT_BL, EDGE_BOT_R],
        44 => [EDGE_LEFT_T, EDGE_RIGHT_T, OUT_BL, OUT_BR],
        45 => [EDGE_TOP_L, OUT_TR, EDGE_BOT_L, OUT_BR],
        46 => [OUT_TL, OUT_TR, OUT_BL, OUT_BR],
        47..=48 => [FILL_TL, FILL_TR, FILL_BL, FILL_BR],
        49 => [ISO_TL, ISO_TR, ISO_BL, ISO_BR],
        _ => [ISO_TL, ISO_TR, ISO_BL, ISO_BR],
    }
}

/// Resolves an RM2K3 A1/A2/B water tile to four 8x8 quarters in the combined
/// 96x128 water region. The map ID stores the shore pattern and deep-edge mask.
/// Returns `None` for non-water types or reserved water preview patterns 47–49.
pub fn resolve_water_quadrants(
    water_type: u8,
    deep_mask: u8,
    pattern: u8,
    frame: u8,
) -> Option<[u8; 4]> {
    const LEFT: u8 = 1;
    const TOP: u8 = 2;
    const RIGHT: u8 = 4;
    const BOTTOM: u8 = 8;
    const TL: u8 = 1;
    const TR: u8 = 2;
    const BR: u8 = 4;
    const BL: u8 = 8;

    if water_type > 2 || deep_mask > 19 || pattern > 46 || frame > 2 {
        return None;
    }

    // Ground variants encode open sides and the remaining concave corners.
    let (sides, corners) = match pattern {
        0..=15 => (0, pattern),
        16..=19 => (
            LEFT,
            ((pattern - 16) & 1) * TR | (((pattern - 16) >> 1) & 1) * BR,
        ),
        20..=23 => (
            TOP,
            ((pattern - 20) & 1) * BR | (((pattern - 20) >> 1) & 1) * BL,
        ),
        24..=27 => (
            RIGHT,
            ((pattern - 24) & 1) * BL | (((pattern - 24) >> 1) & 1) * TL,
        ),
        28..=31 => (
            BOTTOM,
            ((pattern - 28) & 1) * TL | (((pattern - 28) >> 1) & 1) * TR,
        ),
        32 => (LEFT | RIGHT, 0),
        33 => (TOP | BOTTOM, 0),
        34..=35 => (TOP | LEFT, (pattern - 34) * BR),
        36..=37 => (TOP | RIGHT, (pattern - 36) * BL),
        38..=39 => (BOTTOM | RIGHT, (pattern - 38) * TL),
        40..=41 => (BOTTOM | LEFT, (pattern - 40) * TR),
        42 => (TOP | LEFT | RIGHT, 0),
        43 => (TOP | LEFT | BOTTOM, 0),
        44 => (LEFT | BOTTOM | RIGHT, 0),
        45 => (TOP | RIGHT | BOTTOM, 0),
        46 => (LEFT | TOP | RIGHT | BOTTOM, 0),
        _ => return None,
    };

    let mut quarters = [0u8; 4];
    for (q, quarter) in quarters.iter_mut().enumerate() {
        let is_left = q == 0 || q == 2;
        let is_top = q < 2;
        let h_open = sides & if is_left { LEFT } else { RIGHT } != 0;
        let v_open = sides & if is_top { TOP } else { BOTTOM } != 0;
        let corner_bit = match q {
            0 => TL,
            1 => TR,
            2 => BL,
            _ => BR,
        };
        let shore = if h_open && v_open {
            Some(0usize)
        } else if h_open {
            Some(1)
        } else if v_open {
            Some(2)
        } else if corners & corner_bit != 0 {
            Some(3)
        } else {
            None
        };
        let deep = (deep_mask & (1 << q)) != 0;

        let (tile_x, tile_y) = if let Some(shore_row) = shore {
            if deep && pattern != 0 {
                (usize::from(frame), if water_type == 2 { 6 } else { 5 })
            } else {
                (
                    usize::from(frame) + if water_type == 1 { 3 } else { 0 },
                    shore_row,
                )
            }
        } else if water_type == 2 {
            // B-water's interior uses rows 4..7 in reverse bit order: the
            // source tile rule is 4 + (deep_bit XOR 3).
            (usize::from(frame), 4 + if deep { 2 } else { 3 })
        } else {
            (
                usize::from(frame) + if water_type == 1 { 3 } else { 0 },
                4 + usize::from(deep),
            )
        };

        let x8 = tile_x * 2 + usize::from(!is_left);
        let y8 = tile_y * 2 + usize::from(!is_top);
        *quarter = (y8 * 12 + x8) as u8;
    }
    Some(quarters)
}

#[cfg(test)]
mod tests {
    use super::{resolve_autotile_quadrants, resolve_water_quadrants};

    #[test]
    fn all_ground_autotile_patterns_resolve_inside_the_chipset_sheet() {
        for id in 0..=49 {
            let quadrants = resolve_autotile_quadrants(id);
            assert!(quadrants.into_iter().all(|index| index < 48), "pattern {id}: {quadrants:?}");
        }
        assert_eq!(resolve_autotile_quadrants(46), [12, 17, 42, 47]);
        assert_eq!(resolve_autotile_quadrants(47), resolve_autotile_quadrants(0));
        assert_eq!(resolve_autotile_quadrants(48), resolve_autotile_quadrants(0));
        assert_eq!(resolve_autotile_quadrants(49), [0, 1, 6, 7]);
    }

    #[test]
    fn rm2k3_special_ground_variants_keep_full_border_center_and_preview_distinct() {
        let center = resolve_autotile_quadrants(0);
        let preview = resolve_autotile_quadrants(49);

        assert_eq!(resolve_autotile_quadrants(46), [12, 17, 42, 47]);
        assert_eq!(resolve_autotile_quadrants(47), center);
        assert_eq!(resolve_autotile_quadrants(48), center);
        assert_eq!(preview, [0, 1, 6, 7]);
        assert_ne!(preview, center);
    }

    #[test]
    fn rm2k3_water_types_use_shore_and_deep_regions() {
        assert_eq!(
            resolve_water_quadrants(0, 0, 0, 0),
            Some([96, 97, 108, 109])
        );
        assert_eq!(
            resolve_water_quadrants(1, 0, 0, 0),
            Some([102, 103, 114, 115])
        );
        assert_eq!(
            resolve_water_quadrants(2, 0, 0, 0),
            Some([168, 169, 180, 181])
        );
        assert_ne!(
            resolve_water_quadrants(0, 0, 0, 0),
            resolve_water_quadrants(0, 0, 0, 1)
        );
        assert!(resolve_water_quadrants(3, 0, 0, 0).is_none());
        assert!(resolve_water_quadrants(0, 0, 49, 0).is_none());
    }

    #[test]
    fn rm2k3_water_shores_corners_and_deep_edges_select_distinct_quarters() {
        assert_eq!(
            resolve_water_quadrants(0, 0, 20, 0),
            Some([48, 49, 108, 109])
        );
        assert_eq!(
            resolve_water_quadrants(0, 0, 1, 0),
            Some([72, 97, 108, 109])
        );
        assert_eq!(
            resolve_water_quadrants(0, 1, 20, 0),
            Some([120, 49, 108, 109])
        );
        // B-water interior maps deep-mask bits to source rows 7, 6, 5, 4.
        assert_eq!(
            resolve_water_quadrants(2, 0b0011, 0, 0),
            Some([144, 145, 180, 181])
        );
    }

    #[test]
    fn all_supported_water_patterns_stay_inside_chipset_water_region() {
        for water_type in 0..=2 {
            for deep_mask in 0..=19 {
                for pattern in 0..=46 {
                    for frame in 0..=2 {
                        let quarters =
                            resolve_water_quadrants(water_type, deep_mask, pattern, frame)
                                .expect("supported water encoding");
                        assert!(quarters.into_iter().all(|quarter| quarter < 192));
                    }
                }
            }
        }
    }
}
