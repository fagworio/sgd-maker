use crate::compiler::{CompiledMap, CompiledMapSet};
use sgd_maker_md_gfx::MdPalette;
use std::fmt::Write as _;

/// Generates deterministic SGDK C header data containing:
/// - Palettes (BGR9 u16[16])
/// - Deduplicated 8x8 4bpp tiles (u32[8] per tile)
/// - Hero 16x16 sprite tiles (4x 8x8 tiles)
/// - Per-map BG_B / BG_A VDP nametable words (u16[]) and ChipSet collision masks (u8[])
/// - Portal coordinates for clean map transitions (MD03.08)
#[derive(Debug, Clone, Copy)]
pub struct MapPortalSpec {
    pub from_map_index: usize,
    pub trigger_x: u16,
    pub trigger_y: u16,
    pub target_map_index: usize,
    pub spawn_x: u16,
    pub spawn_y: u16,
}

/// Validates that all portal source/target map indices and coordinates fit within `compiled`.
pub fn validate_portals(
    compiled: &CompiledMapSet,
    portals: &[MapPortalSpec],
) -> Result<(), String> {
    for (idx, p) in portals.iter().enumerate() {
        let from_map = compiled.maps.get(p.from_map_index).ok_or_else(|| {
            format!(
                "portal[{idx}] invalid from_map_index={} (map_count={})",
                p.from_map_index,
                compiled.maps.len()
            )
        })?;
        if u32::from(p.trigger_x) >= from_map.logical_width
            || u32::from(p.trigger_y) >= from_map.logical_height
        {
            return Err(format!(
                "portal[{idx}] trigger ({},{}) out of bounds for map {} ({}x{})",
                p.trigger_x,
                p.trigger_y,
                from_map.id,
                from_map.logical_width,
                from_map.logical_height
            ));
        }
        let target_map = compiled.maps.get(p.target_map_index).ok_or_else(|| {
            format!(
                "portal[{idx}] invalid target_map_index={} (map_count={})",
                p.target_map_index,
                compiled.maps.len()
            )
        })?;
        if u32::from(p.spawn_x) >= target_map.logical_width
            || u32::from(p.spawn_y) >= target_map.logical_height
        {
            return Err(format!(
                "portal[{idx}] spawn ({},{}) out of bounds for target map {} ({}x{})",
                p.spawn_x,
                p.spawn_y,
                target_map.id,
                target_map.logical_width,
                target_map.logical_height
            ));
        }
    }
    Ok(())
}

pub fn emit_sgdk_maps_header(
    compiled: &CompiledMapSet,
    map_palette: &MdPalette,
    sprite_palette: &MdPalette,
    sprite_tiles: &[[u8; 32]; 4],
    portals: &[MapPortalSpec],
) -> String {
    let mut out = String::new();
    out.push_str("#ifndef MD03_MAPS_ASSETS_H\n");
    out.push_str("#define MD03_MAPS_ASSETS_H\n\n");
    out.push_str("#include <genesis.h>\n\n");

    let _ = writeln!(
        out,
        "#define MD03_TILE_COUNT {}",
        compiled.unique_tiles.len()
    );
    let _ = writeln!(out, "#define MD03_MAP_COUNT {}", compiled.maps.len());
    let _ = writeln!(out, "#define MD03_PORTAL_COUNT {}\n", portals.len());

    out.push_str("static const u16 md03_map_palette[16] = {\n    ");
    for (i, c) in map_palette.colors.iter().enumerate() {
        let _ = write!(out, "0x{c:04X}");
        if i + 1 < 16 {
            out.push_str(", ");
        }
    }
    out.push_str("\n};\n\n");

    out.push_str("static const u16 md03_sprite_palette[16] = {\n    ");
    for (i, c) in sprite_palette.colors.iter().enumerate() {
        let _ = write!(out, "0x{c:04X}");
        if i + 1 < 16 {
            out.push_str(", ");
        }
    }
    out.push_str("\n};\n\n");

    let _ = writeln!(
        out,
        "static const u32 md03_tiles_data[MD03_TILE_COUNT * 8] = {{"
    );
    for (idx, tile) in compiled.unique_tiles.iter().enumerate() {
        out.push_str("    ");
        for row in 0..8 {
            let word = u32::from_be_bytes([
                tile.bytes[row * 4],
                tile.bytes[row * 4 + 1],
                tile.bytes[row * 4 + 2],
                tile.bytes[row * 4 + 3],
            ]);
            let _ = write!(out, "0x{word:08X}");
            if idx + 1 < compiled.unique_tiles.len() || row + 1 < 8 {
                out.push_str(", ");
            }
        }
        out.push('\n');
    }
    out.push_str("};\n\n");

    out.push_str("static const u32 md03_hero_sprite_tiles[4 * 8] = {\n");
    for (idx, bytes) in sprite_tiles.iter().enumerate() {
        out.push_str("    ");
        for row in 0..8 {
            let word = u32::from_be_bytes([
                bytes[row * 4],
                bytes[row * 4 + 1],
                bytes[row * 4 + 2],
                bytes[row * 4 + 3],
            ]);
            let _ = write!(out, "0x{word:08X}");
            if idx + 1 < 4 || row + 1 < 8 {
                out.push_str(", ");
            }
        }
        out.push('\n');
    }
    out.push_str("};\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u16 x;\n");
    out.push_str("    u16 y;\n");
    out.push_str("    u16 frames[3][4];\n");
    out.push_str("} Md03WaterAnimCell;\n\n");

    for (m_idx, map) in compiled.maps.iter().enumerate() {
        emit_map_arrays(&mut out, m_idx, map);
    }

    out.push_str("typedef struct {\n");
    out.push_str("    u16 logical_w;\n");
    out.push_str("    u16 logical_h;\n");
    out.push_str("    u16 phys_w;\n");
    out.push_str("    u16 phys_h;\n");
    out.push_str("    const u16 *bg_b;\n");
    out.push_str("    const u16 *bg_a;\n");
    out.push_str("    const u8 *collision;\n");
    out.push_str("    const Md03WaterAnimCell *water_anim;\n");
    out.push_str("    u16 water_anim_count;\n");
    out.push_str("} Md03MapAsset;\n\n");

    out.push_str("static const Md03MapAsset md03_maps[MD03_MAP_COUNT] = {\n");
    for (m_idx, map) in compiled.maps.iter().enumerate() {
        let _ = writeln!(
            out,
            "    {{ {}, {}, {}, {}, md03_map{}_bg_b, md03_map{}_bg_a, md03_map{}_collision, md03_map{}_water_anim, {} }},",
            map.logical_width,
            map.logical_height,
            map.physical_width,
            map.physical_height,
            m_idx,
            m_idx,
            m_idx,
            m_idx,
            map.water_animation_cells.len()
        );
    }
    out.push_str("};\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u8 from_map;\n");
    out.push_str("    u16 trigger_x;\n");
    out.push_str("    u16 trigger_y;\n");
    out.push_str("    u8 target_map;\n");
    out.push_str("    u16 spawn_x;\n");
    out.push_str("    u16 spawn_y;\n");
    out.push_str("} Md03PortalSpec;\n\n");

    out.push_str("static const Md03PortalSpec md03_portals[MD03_PORTAL_COUNT] = {\n");
    for p in portals {
        let _ = writeln!(
            out,
            "    {{ {}, {}, {}, {}, {}, {} }},",
            p.from_map_index, p.trigger_x, p.trigger_y, p.target_map_index, p.spawn_x, p.spawn_y
        );
    }
    out.push_str("};\n\n");
    out.push_str("#endif\n");
    out
}

fn emit_map_arrays(out: &mut String, idx: usize, map: &CompiledMap) {
    let _ = writeln!(
        out,
        "static const u16 md03_map{idx}_bg_b[{}] = {{",
        map.bg_b_cells.len()
    );
    for (i, c) in map.bg_b_cells.iter().enumerate() {
        if i % 16 == 0 {
            out.push_str("    ");
        }
        let _ = write!(out, "0x{:04X}", c.to_vdp_word());
        if i + 1 < map.bg_b_cells.len() {
            out.push_str(", ");
        }
        if (i + 1) % 16 == 0 || i + 1 == map.bg_b_cells.len() {
            out.push('\n');
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const u16 md03_map{idx}_bg_a[{}] = {{",
        map.bg_a_cells.len()
    );
    for (i, c) in map.bg_a_cells.iter().enumerate() {
        if i % 16 == 0 {
            out.push_str("    ");
        }
        let _ = write!(out, "0x{:04X}", c.to_vdp_word());
        if i + 1 < map.bg_a_cells.len() {
            out.push_str(", ");
        }
        if (i + 1) % 16 == 0 || i + 1 == map.bg_a_cells.len() {
            out.push('\n');
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const u8 md03_map{idx}_collision[{}] = {{",
        map.collision.cell_masks.len()
    );
    for (i, m) in map.collision.cell_masks.iter().enumerate() {
        if i % 16 == 0 {
            out.push_str("    ");
        }
        let _ = write!(out, "0x{m:02X}");
        if i + 1 < map.collision.cell_masks.len() {
            out.push_str(", ");
        }
        if (i + 1) % 16 == 0 || i + 1 == map.collision.cell_masks.len() {
            out.push('\n');
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md03WaterAnimCell md03_map{idx}_water_anim[{}] = {{",
        map.water_animation_cells.len().max(1)
    );
    if map.water_animation_cells.is_empty() {
        out.push_str("    { 0, 0, { { 0, 0, 0, 0 }, { 0, 0, 0, 0 }, { 0, 0, 0, 0 } } },\n");
    } else {
        for cell in &map.water_animation_cells {
            let _ = write!(out, "    {{ {}, {}, {{ ", cell.x, cell.y);
            for (frame_index, frame) in cell.frames.iter().enumerate() {
                out.push_str("{ ");
                for (tile_index, tile) in frame.iter().enumerate() {
                    let _ = write!(out, "0x{:04X}", tile.to_vdp_word());
                    if tile_index + 1 < frame.len() {
                        out.push_str(", ");
                    }
                }
                out.push_str(" }");
                if frame_index + 1 < cell.frames.len() {
                    out.push_str(", ");
                }
            }
            out.push_str(" } },\n");
        }
    }
    out.push_str("};\n\n");
}
