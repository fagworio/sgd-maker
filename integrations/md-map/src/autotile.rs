/// Resolves RM2K3 autotile neighborhood variant (`0..=49`) into 4 sub-quadrant
/// indices (`[top_left, top_right, bottom_left, bottom_right]`) inside a 6x8
/// 8x8-subtile grid (3 metatiles wide = 48 px, 4 metatiles tall = 64 px).
///
/// Quadrant index encoding: `row * 6 + col`, where `col in 0..6`, `row in 0..8`.
/// Sub-quadrant layout in a standard RM2K3 48x64 autotile block:
/// - Rows 0..2: inner-corner quarters and the 16x16 preview tile
/// - Rows 2..8, Cols 0..6: border/corner/fill combinations assembled per autotile ID.
const LEFT: u8 = 1;
const TOP: u8 = 2;
const RIGHT: u8 = 4;
const BOTTOM: u8 = 8;
const TL: u8 = 1;
const TR: u8 = 2;
const BR: u8 = 4;
const BL: u8 = 8;

/// Returns terrain-side and concave-corner bits encoded by a ground variant.
fn ground_pattern_geometry(pattern: u8) -> Option<(u8, u8)> {
    Some(match pattern {
        0..=15 => (0, pattern),
        16..=19 => (
            LEFT,
            (((pattern - 16) & 1) * TR) | ((((pattern - 16) >> 1) & 1) * BR),
        ),
        20..=23 => (
            TOP,
            (((pattern - 20) & 1) * BR) | ((((pattern - 20) >> 1) & 1) * BL),
        ),
        24..=27 => (
            RIGHT,
            (((pattern - 24) & 1) * BL) | ((((pattern - 24) >> 1) & 1) * TL),
        ),
        28..=31 => (
            BOTTOM,
            (((pattern - 28) & 1) * TL) | ((((pattern - 28) >> 1) & 1) * TR),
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
    })
}

pub fn resolve_autotile_quadrants(autotile_id: u8) -> [u8; 4] {
    if autotile_id >= 49 {
        return [0, 1, 6, 7];
    }
    if autotile_id >= 47 {
        return [26, 27, 32, 33];
    }

    let (sides, corners) = ground_pattern_geometry(autotile_id).expect("valid pattern 0..46");
    std::array::from_fn(|q| {
        let is_left = q == 0 || q == 2;
        let is_top = q < 2;
        let corner = [TL, TR, BL, BR][q];
        let (tile_col, tile_row) = if corners & corner != 0 {
            (2, 0)
        } else {
            let col = if sides & LEFT != 0 && sides & RIGHT != 0 {
                if is_left { 0 } else { 2 }
            } else if sides & LEFT != 0 {
                0
            } else if sides & RIGHT != 0 {
                2
            } else {
                1
            };
            let row = if sides & TOP != 0 && sides & BOTTOM != 0 {
                if is_top { 1 } else { 3 }
            } else if sides & TOP != 0 {
                1
            } else if sides & BOTTOM != 0 {
                3
            } else {
                2
            };
            (col, row)
        };
        let x = tile_col * 2 + usize::from(!is_left);
        let y = tile_row * 2 + usize::from(!is_top);
        (y * 6 + x) as u8
    })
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
    if water_type > 2 || deep_mask > 19 || pattern > 46 || frame > 2 {
        return None;
    }

    let (sides, corners) = ground_pattern_geometry(pattern)?;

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
    fn all_ground_patterns_match_rm2k3_side_and_corner_quadrant_rules() {
        // Fixed expected values generated from the independent RM2K3 layout rules:
        // godot-lcf-editor/extension/src/tile_rules.h, detail::ground().
        const EXPECTED: [[u8; 4]; 50] = [
            [26, 27, 32, 33],
            [4, 27, 32, 33],
            [26, 5, 32, 33],
            [4, 5, 32, 33],
            [26, 27, 32, 11],
            [4, 27, 32, 11],
            [26, 5, 32, 11],
            [4, 5, 32, 11],
            [26, 27, 10, 33],
            [4, 27, 10, 33],
            [26, 5, 10, 33],
            [4, 5, 10, 33],
            [26, 27, 10, 11],
            [4, 27, 10, 11],
            [26, 5, 10, 11],
            [4, 5, 10, 11],
            [24, 25, 30, 31],
            [24, 5, 30, 31],
            [24, 25, 30, 11],
            [24, 5, 30, 11],
            [14, 15, 20, 21],
            [14, 15, 20, 11],
            [14, 15, 10, 21],
            [14, 15, 10, 11],
            [28, 29, 34, 35],
            [28, 29, 10, 35],
            [4, 29, 34, 35],
            [4, 29, 10, 35],
            [38, 39, 44, 45],
            [4, 39, 44, 45],
            [38, 5, 44, 45],
            [4, 5, 44, 45],
            [24, 29, 30, 35],
            [14, 15, 44, 45],
            [12, 13, 18, 19],
            [12, 13, 18, 11],
            [16, 17, 22, 23],
            [16, 17, 10, 23],
            [40, 41, 46, 47],
            [4, 41, 46, 47],
            [36, 37, 42, 43],
            [36, 5, 42, 43],
            [12, 17, 18, 23],
            [12, 13, 42, 43],
            [36, 41, 42, 47],
            [16, 17, 46, 47],
            [12, 17, 42, 47],
            [26, 27, 32, 33],
            [26, 27, 32, 33],
            [0, 1, 6, 7],
        ];

        for (id, expected) in EXPECTED.into_iter().enumerate() {
            assert_eq!(
                resolve_autotile_quadrants(id as u8),
                expected,
                "pattern {id}"
            );
            assert!(expected.into_iter().all(|index| index < 48), "pattern {id}");
        }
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
