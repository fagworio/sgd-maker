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
        46..=48 => [FILL_TL, FILL_TR, FILL_BL, FILL_BR],
        49 => [ISO_TL, ISO_TR, ISO_BL, ISO_BR],
        _ => [ISO_TL, ISO_TR, ISO_BL, ISO_BR],
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_autotile_quadrants;

    #[test]
    fn rm2k3_special_ground_variants_do_not_fall_back_to_isolated_tile() {
        let center = resolve_autotile_quadrants(0);
        let preview = resolve_autotile_quadrants(49);

        assert_eq!(resolve_autotile_quadrants(46), center);
        assert_eq!(resolve_autotile_quadrants(47), center);
        assert_eq!(resolve_autotile_quadrants(48), center);
        assert_eq!(preview, [0, 1, 6, 7]);
        assert_ne!(preview, center);
    }
}
