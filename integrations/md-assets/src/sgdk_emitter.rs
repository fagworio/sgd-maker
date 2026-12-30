//! Deterministic SGDK C header & sprite-table emitter for Mega Drive (P2).
//!
//! Separated from semantic IR lowering and resource planning so artifact emission
//! preserves byte-identical ABI, layout, endianness, and ordering.

use crate::project_battle::ActorBattleAssets;
use crate::resolver::DecodedAssetImage;
use crate::sheets::{encode_sprite_rect_column_major, pad_center_image};
use sgd_maker_md_gfx::MdPalette;

pub type MapCAnimationCellBuild = (u16, u16, u8, u8, [u16; 4]);

#[derive(Debug, Clone)]
pub struct EncodedBattleSpriteChunk {
    pub x_px: usize,
    pub y_px: usize,
    pub width_tiles: usize,
    pub height_tiles: usize,
    pub tile_offset: usize,
}

#[derive(Debug, Clone)]
pub struct EncodedBattleSprite {
    pub asset_name: String,
    pub width: usize,
    pub height: usize,
    pub first_chunk: usize,
    pub first_tile: usize,
    pub tile_count: usize,
    pub chunks: Vec<EncodedBattleSpriteChunk>,
}

pub fn assert_non_trivial_tiles(label: &str, tiles: &[[u8; 32]]) -> Result<(), String> {
    let non_zero_tiles = tiles.iter().filter(|t| t.iter().any(|&b| b != 0)).count();
    if non_zero_tiles == 0 {
        return Err(format!(
            "anti-placeholder guard failed: '{label}' produced 0 non-zero tiles"
        ));
    }
    let mut unique_bytes = std::collections::BTreeSet::new();
    for t in tiles {
        for &b in t {
            unique_bytes.insert(b);
        }
    }
    if unique_bytes.len() <= 2 {
        return Err(format!(
            "anti-placeholder guard failed: '{label}' has degenerate byte diversity ({})",
            unique_bytes.len()
        ));
    }
    Ok(())
}

pub fn encode_48x48_in_4_hw_sprites(pixels: &[u8]) -> Vec<[u8; 32]> {
    // 48x48 split into 4 hardware sprites:
    // (0,0) 32x32 (4x4), (32,0) 16x32 (2x4), (0,32) 32x16 (4x2), (32,32) 16x16 (2x2)
    let mut out = Vec::with_capacity(36);
    out.extend(encode_sprite_rect_column_major(pixels, 48, 0, 0, 4, 4));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 32, 0, 2, 4));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 0, 32, 4, 2));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 32, 32, 2, 2));
    out
}

pub fn encode_battle_sprite(
    image: &DecodedAssetImage,
    remapped: &[u8],
    tiles: &mut Vec<[u8; 32]>,
    all_chunks: &mut Vec<EncodedBattleSpriteChunk>,
) -> Result<EncodedBattleSprite, String> {
    if remapped.len() != image.width * image.height {
        return Err(format!(
            "battle sprite '{}' has {} remapped pixels for {}x{} dimensions",
            image.name,
            remapped.len(),
            image.width,
            image.height
        ));
    }
    let width = image.width.div_ceil(8) * 8;
    let height = image.height.div_ceil(8) * 8;
    let quantized = DecodedAssetImage {
        indices: remapped.to_vec(),
        ..image.clone()
    };
    let padded = pad_center_image(&quantized, width, height);
    let first_chunk = all_chunks.len();
    let first_tile = tiles.len();
    let mut chunks = Vec::new();
    let tile_columns = width / 8;
    let tile_rows = height / 8;
    let mut occupied = vec![false; tile_columns * tile_rows];
    for y_tile in 0..tile_rows {
        for x_tile in 0..tile_columns {
            occupied[y_tile * tile_columns + x_tile] = (0..8).any(|py| {
                (0..8).any(|px| padded[(y_tile * 8 + py) * width + x_tile * 8 + px] != 0)
            });
        }
    }
    let mut packed = vec![false; occupied.len()];
    for y_tile in 0..tile_rows {
        for x_tile in 0..tile_columns {
            let first = y_tile * tile_columns + x_tile;
            if !occupied[first] || packed[first] {
                continue;
            }

            // Pick the <=4x4 rectangle that captures the most still-unpacked
            // opaque tiles. Including transparent tiles can join adjacent
            // runs into one hardware sprite; ties prefer fewer uploaded tiles.
            // This keeps every source pixel while reducing SAT entries for
            // shapes such as a 3x4 run with a one-tile neighbor at its edge.
            let mut chunk_width = 1usize;
            let mut chunk_height = 1usize;
            let mut best_opaque_tiles = 1usize;
            let mut best_area = 1usize;
            for candidate_height in 1..=tile_rows.saturating_sub(y_tile).min(4) {
                for candidate_width in 1..=tile_columns.saturating_sub(x_tile).min(4) {
                    let mut opaque_tiles = 0usize;
                    let mut has_packed_opaque_tile = false;
                    for dy in 0..candidate_height {
                        for dx in 0..candidate_width {
                            let index = (y_tile + dy) * tile_columns + x_tile + dx;
                            if occupied[index] {
                                if packed[index] {
                                    has_packed_opaque_tile = true;
                                } else {
                                    opaque_tiles += 1;
                                }
                            }
                        }
                    }
                    if has_packed_opaque_tile {
                        continue;
                    }
                    let area = candidate_width * candidate_height;
                    if opaque_tiles > best_opaque_tiles
                        || (opaque_tiles == best_opaque_tiles && area < best_area)
                    {
                        chunk_width = candidate_width;
                        chunk_height = candidate_height;
                        best_opaque_tiles = opaque_tiles;
                        best_area = area;
                    }
                }
            }

            for dy in 0..chunk_height {
                for dx in 0..chunk_width {
                    let index = (y_tile + dy) * tile_columns + x_tile + dx;
                    if occupied[index] {
                        packed[index] = true;
                    }
                }
            }
            let tile_offset = tiles.len();
            tiles.extend(encode_sprite_rect_column_major(
                &padded,
                width,
                x_tile * 8,
                y_tile * 8,
                chunk_width,
                chunk_height,
            ));
            let chunk = EncodedBattleSpriteChunk {
                x_px: x_tile * 8,
                y_px: y_tile * 8,
                width_tiles: chunk_width,
                height_tiles: chunk_height,
                tile_offset,
            };
            chunks.push(chunk.clone());
            all_chunks.push(chunk);
        }
    }
    if chunks.len() > u8::MAX as usize {
        return Err(format!(
            "battle sprite '{}' requires {} hardware chunks; the runtime field supports at most {}",
            image.name,
            chunks.len(),
            u8::MAX
        ));
    }
    if occupied != packed {
        return Err(format!(
            "battle sprite '{}' chunk packing did not cover every opaque tile exactly once",
            image.name
        ));
    }
    let tile_count = tiles.len() - first_tile;
    let sprite_tiles = &tiles[first_tile..];
    assert_non_trivial_tiles(&format!("Monster/{}", image.name), sprite_tiles)?;
    Ok(EncodedBattleSprite {
        asset_name: image.name.clone(),
        width,
        height,
        first_chunk,
        first_tile,
        tile_count,
        chunks,
    })
}

pub fn write_palette_c(out: &mut String, name: &str, pal: &MdPalette) {
    out.push_str(&format!("static const u16 {name}[16] = {{\n    "));
    for (i, c) in pal.colors.iter().enumerate() {
        out.push_str(&format!("0x{c:04X}"));
        if i + 1 < 16 {
            out.push_str(", ");
        }
    }
    out.push_str("\n};\n\n");
}

pub fn write_tiles_c(out: &mut String, name: &str, tiles: &[[u8; 32]]) {
    out.push_str(&format!(
        "static const u32 {name}[{}][8] = {{\n",
        tiles.len()
    ));
    for t in tiles {
        out.push_str("    {");
        for w in 0..8 {
            let v = u32::from_be_bytes([t[w * 4], t[w * 4 + 1], t[w * 4 + 2], t[w * 4 + 3]]);
            out.push_str(&format!("0x{v:08X}"));
            if w + 1 < 8 {
                out.push(',');
            }
        }
        out.push_str("},\n");
    }
    out.push_str("};\n\n");
}

pub fn write_event_graphic_tiles_c(
    out: &mut String,
    graphics: &[Vec<Vec<[u8; 32]>>],
) -> Result<(), String> {
    out.push_str("#define MD08_EVENT_GRAPHIC_FRAME_COUNT 12\n");
    out.push_str("#define MD08_EVENT_GRAPHIC_TILES_PER_FRAME 12\n");
    // The outer table index is the dense asset_id stored in the MD04 page/asset tables.
    out.push_str(
        "static const u32 md08_event_graphic_tiles[MD04_EVENT_GRAPHIC_STORAGE_COUNT][12][12][8] = {\n",
    );
    if graphics.is_empty() {
        out.push_str("    { { { 0 } } },\n");
    } else {
        for (asset_index, frames) in graphics.iter().enumerate() {
            if frames.len() != 12 || frames.iter().any(|tiles| tiles.len() != 12) {
                return Err(format!(
                    "event graphic asset {asset_index} has invalid shape; expected 12 frames × 12 tiles"
                ));
            }
            out.push_str("    {\n");
            for frame in frames {
                out.push_str("        {\n");
                for tile in frame {
                    out.push_str("            {");
                    for word in 0..8 {
                        let value = u32::from_be_bytes([
                            tile[word * 4],
                            tile[word * 4 + 1],
                            tile[word * 4 + 2],
                            tile[word * 4 + 3],
                        ]);
                        out.push_str(&format!("0x{value:08X}"));
                        if word < 7 {
                            out.push(',');
                        }
                    }
                    out.push_str("},\n");
                }
                out.push_str("        },\n");
            }
            out.push_str("    },\n");
        }
    }
    out.push_str("};\n\n");
    Ok(())
}

pub fn write_event_tile_graphic_tiles_c(
    out: &mut String,
    tile_graphics: &[Vec<[u8; 32]>],
    palettes: &[u8],
) -> Result<(), String> {
    if tile_graphics.len() != palettes.len() {
        return Err(format!(
            "event tile graphic count {} disagrees with palette count {}",
            tile_graphics.len(),
            palettes.len()
        ));
    }
    out.push_str("#define MD08_EVENT_TILE_GRAPHIC_TILES_PER_FRAME 4\n");
    out.push_str(
        "static const u32 md08_event_tile_graphics[MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT][4][8] = {\n",
    );
    if tile_graphics.is_empty() {
        out.push_str("    { { 0 } },\n");
    } else {
        for (asset_index, tiles) in tile_graphics.iter().enumerate() {
            if tiles.len() != 4 {
                return Err(format!(
                    "event tile graphic asset {asset_index} has {} tiles; expected 4",
                    tiles.len()
                ));
            }
            out.push_str("    {\n");
            for tile in tiles {
                out.push_str("        {");
                for word in 0..8 {
                    let value = u32::from_be_bytes([
                        tile[word * 4],
                        tile[word * 4 + 1],
                        tile[word * 4 + 2],
                        tile[word * 4 + 3],
                    ]);
                    out.push_str(&format!("0x{value:08X}"));
                    if word < 7 {
                        out.push(',');
                    }
                }
                out.push_str("},\n");
            }
            out.push_str("    },\n");
        }
    }
    out.push_str("};\n\n");
    out.push_str(
        "static const u8 md08_event_tile_palettes[MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT] = {\n    ",
    );
    if palettes.is_empty() {
        out.push('0');
    } else {
        for (idx, pal) in palettes.iter().enumerate() {
            if idx > 0 {
                out.push_str(", ");
            }
            out.push_str(&pal.to_string());
        }
    }
    out.push_str("\n};\n\n");
    Ok(())
}

pub fn validate_event_graphic_asset_ids(
    asset_ids: impl IntoIterator<Item = u8>,
) -> Result<(), String> {
    for (table_index, asset_id) in asset_ids.into_iter().enumerate() {
        if usize::from(asset_id) != table_index {
            return Err(format!(
                "event graphic asset id {asset_id} does not match C table index {table_index}"
            ));
        }
    }
    Ok(())
}

pub fn write_map_c_animation_table_c(
    out: &mut String,
    cells: &[MapCAnimationCellBuild],
    block_mask: u8,
) {
    out.push_str(
        "typedef struct { u16 x; u16 y; u8 block; u8 source_variant; u16 attributes[4]; } Md08MapAnimCell;\n",
    );
    out.push_str(&format!(
        "#define MD08_MAP_ANIM_CELL_COUNT {}\n#define MD08_MAP_ANIM_BLOCK_MASK {}\n",
        cells.len(),
        block_mask
    ));
    out.push_str(&format!(
        "static const Md08MapAnimCell md08_map_anim_cells[{}] = {{\n",
        cells.len().max(1)
    ));
    if cells.is_empty() {
        out.push_str("    { 0, 0, 0, 0, { 0, 0, 0, 0 } },\n");
    } else {
        for (x, y, block, source_variant, attributes) in cells {
            let attrs = attributes
                .iter()
                .map(|word| format!("0x{word:04X}"))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "    {{ {x}, {y}, {block}, {source_variant}, {{ {attrs} }} }},\n"
            ));
        }
    }
    out.push_str("};\n\n");
}

pub fn write_u16_array_c(out: &mut String, name: &str, data: &[u16]) {
    out.push_str(&format!("static const u16 {name}[{}] = {{\n", data.len()));
    for (i, &v) in data.iter().enumerate() {
        if i % 16 == 0 {
            out.push_str("    ");
        }
        out.push_str(&format!("0x{v:04X}"));
        if i + 1 < data.len() {
            out.push(',');
        }
        if i % 16 == 15 || i + 1 == data.len() {
            out.push('\n');
        } else {
            out.push(' ');
        }
    }
    out.push_str("};\n\n");
}

pub fn write_battle_sprite_tables_c(
    out: &mut String,
    actor_assets: &[ActorBattleAssets],
    enemy_assets: &[EncodedBattleSprite],
    enemy_chunks: &[EncodedBattleSpriteChunk],
    enemy_asset_for_enemy: &[usize],
) {
    out.push_str("typedef struct { u16 x_px; u16 y_px; u16 tile_offset; u8 width_tiles; u8 height_tiles; } Md08SpriteChunkSpec;\n");
    out.push_str("typedef struct { u16 width_px; u16 height_px; u16 first_chunk; u8 chunk_count; u16 first_tile; u16 tile_count; } Md08EnemyAssetSpec;\n\n");
    out.push_str(&format!(
        "#define MD08_BATTLE_ACTOR_COUNT {}\n",
        actor_assets.len()
    ));
    out.push_str(&format!(
        "#define MD08_ENEMY_ASSET_COUNT {}\n",
        enemy_assets.len()
    ));
    out.push_str(&format!(
        "#define MD08_ENEMY_SPRITE_CHUNK_COUNT {}\n",
        enemy_chunks.len()
    ));
    out.push_str("static const u16 md08_battle_actor_x[MD08_BATTLE_ACTOR_COUNT] = { ");
    for (index, actor) in actor_assets.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&actor.battle_x.to_string());
    }
    out.push_str(" };\nstatic const u16 md08_battle_actor_y[MD08_BATTLE_ACTOR_COUNT] = { ");
    for (index, actor) in actor_assets.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&actor.battle_y.to_string());
    }
    out.push_str(
        " };\nstatic const u16 md08_start_party_actor_spec_indices[MD08_BATTLE_ACTOR_COUNT] = { ",
    );
    for (index, actor) in actor_assets.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&actor.actor_spec_index.to_string());
    }
    out.push_str(" };\n\n");

    out.push_str("static const Md08EnemyAssetSpec md08_enemy_assets[MD08_ENEMY_ASSET_COUNT] = {\n");
    for asset in enemy_assets {
        out.push_str(&format!(
            "    {{ {}, {}, {}, {}, {}, {} }}, /* {} */\n",
            asset.width,
            asset.height,
            asset.first_chunk,
            asset.chunks.len(),
            asset.first_tile,
            asset.tile_count,
            asset.asset_name.replace("*/", "")
        ));
    }
    out.push_str("};\n\n");

    out.push_str(
        "static const Md08SpriteChunkSpec md08_enemy_sprite_chunks[MD08_ENEMY_SPRITE_CHUNK_COUNT] = {\n",
    );
    for chunk in enemy_chunks {
        out.push_str(&format!(
            "    {{ {}, {}, {}, {}, {} }},\n",
            chunk.x_px, chunk.y_px, chunk.tile_offset, chunk.width_tiles, chunk.height_tiles
        ));
    }
    out.push_str("};\n\n");

    out.push_str(&format!(
        "static const u8 md08_enemy_asset_for_enemy[{}] = {{ ",
        enemy_asset_for_enemy.len()
    ));
    for (index, asset_index) in enemy_asset_for_enemy.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&asset_index.to_string());
    }
    out.push_str(" };\n\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolver::{AssetCategory, AssetOrigin};

    #[test]
    fn sgdk_emitter_outputs_deterministic_c_palette_and_tiles() {
        let mut pal = MdPalette {
            colors: [0; 16],
            used_colors: 2,
        };
        pal.colors[1] = 0x0CAA;
        let mut out_a = String::new();
        let mut out_b = String::new();
        write_palette_c(&mut out_a, "test_pal", &pal);
        write_palette_c(&mut out_b, "test_pal", &pal);
        assert_eq!(out_a, out_b);
        assert!(out_a.contains("0x0CAA"));

        let mut tile_a = String::new();
        let tiles = [[0x12u8; 32]];
        write_tiles_c(&mut tile_a, "test_tiles", &tiles);
        assert!(tile_a.contains("0x12121212"));
    }

    #[test]
    fn event_tile_emitter_rejects_mismatched_palette_count() {
        let mut out = String::new();
        let err = write_event_tile_graphic_tiles_c(&mut out, &[vec![[1u8; 32]; 4]], &[])
            .expect_err("palette count mismatch must fail closed");
        assert!(err.contains("disagrees with palette count"));
    }

    #[test]
    fn battle_sprite_packing_joins_adjacent_runs_without_losing_source_tiles() {
        let mut indices = vec![0u8; 32 * 32];
        for (tile_x, tile_y) in [
            (1usize, 0usize),
            (2, 0),
            (1, 1),
            (2, 1),
            (3, 1),
            (1, 2),
            (2, 2),
        ] {
            for y in 0..8 {
                for x in 0..8 {
                    indices[(tile_y * 8 + y) * 32 + tile_x * 8 + x] = ((x + y) % 4 + 1) as u8;
                }
            }
        }
        let image = DecodedAssetImage {
            category: AssetCategory::Monster,
            name: "chunk-packing-probe".to_owned(),
            width: 32,
            height: 32,
            palette_rgb: vec![[0, 0, 0]; 16],
            indices: indices.clone(),
            origin: AssetOrigin::RtpRoot(0),
            source_path: std::path::PathBuf::from("probe.png"),
            source_sha256: "probe".to_owned(),
        };
        let mut tiles = Vec::new();
        let mut chunks = Vec::new();
        let encoded = encode_battle_sprite(&image, &indices, &mut tiles, &mut chunks).unwrap();

        assert_eq!(encoded.width, 32);
        assert_eq!(encoded.height, 32);
        assert_eq!(encoded.tile_count, 9);
        assert_eq!(encoded.chunks.len(), 1);
        assert_eq!(
            (
                encoded.chunks[0].x_px,
                encoded.chunks[0].y_px,
                encoded.chunks[0].width_tiles,
                encoded.chunks[0].height_tiles,
                encoded.chunks[0].tile_offset
            ),
            (8, 0, 3, 3, 0)
        );
        assert_eq!(chunks.len(), 1);
        assert_eq!(tiles.len(), 9);
        assert_eq!(
            tiles,
            encode_sprite_rect_column_major(&indices, 32, 8, 0, 3, 3)
        );
    }

    #[test]
    fn battle_sprite_packing_bridges_one_empty_vertical_tile_row() {
        let mut indices = vec![0u8; 8 * 24];
        for y in (0..8).chain(16..24) {
            for x in 0..8 {
                indices[y * 8 + x] = ((x + y) % 4 + 1) as u8;
            }
        }
        let image = DecodedAssetImage {
            category: AssetCategory::Monster,
            name: "vertical-gap-probe".to_owned(),
            width: 8,
            height: 24,
            palette_rgb: vec![[0, 0, 0]; 16],
            indices: indices.clone(),
            origin: AssetOrigin::RtpRoot(0),
            source_path: std::path::PathBuf::from("probe.png"),
            source_sha256: "probe".to_owned(),
        };
        let mut tiles = Vec::new();
        let mut chunks = Vec::new();
        let encoded = encode_battle_sprite(&image, &indices, &mut tiles, &mut chunks).unwrap();

        assert_eq!(encoded.chunks.len(), 1);
        assert_eq!(encoded.chunks[0].height_tiles, 3);
        assert_eq!(encoded.tile_count, 3);
        assert!(tiles[0].iter().any(|byte| *byte != 0));
        assert!(tiles[1].iter().all(|byte| *byte == 0));
        assert!(tiles[2].iter().any(|byte| *byte != 0));
    }
}
