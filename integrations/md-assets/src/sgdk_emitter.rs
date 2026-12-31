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

#[derive(Debug, Clone, Copy)]
pub struct BattleSpriteLayer<'a> {
    pub x_px: i32,
    pub y_px: i32,
    pub width_px: usize,
    pub height_px: usize,
    pub pixels: &'a [u8],
}

#[derive(Debug, Clone)]
pub struct EncodedBattleCompositeBand {
    pub x_px: usize,
    pub y_px: usize,
    pub width_px: usize,
    pub tiles: Vec<[u8; 32]>,
    pub chunks: Vec<EncodedBattleSpriteChunk>,
}

#[derive(Debug, Clone)]
pub struct EncodedBattleCompositeSprite {
    pub tiles: Vec<[u8; 32]>,
    pub chunks: Vec<EncodedBattleSpriteChunk>,
}

/// Composites ordered sprite layers into one exact indexed-pixel canvas and
/// packs the occupied tile grid into hardware sprites no larger than 4x4 tiles.
/// Color index zero remains transparent; nonzero pixels from later layers win.
pub fn encode_battle_composite_sprite(
    layers: &[BattleSpriteLayer<'_>],
    screen_width_px: usize,
    screen_height_px: usize,
) -> Result<EncodedBattleCompositeSprite, String> {
    if screen_width_px == 0
        || screen_height_px == 0
        || !screen_width_px.is_multiple_of(8)
        || !screen_height_px.is_multiple_of(8)
    {
        return Err("battle composite sprite requires a non-zero tile-aligned canvas".into());
    }
    let mut pixels = vec![0u8; screen_width_px * screen_height_px];
    for layer in layers {
        if layer.width_px == 0
            || layer.height_px == 0
            || layer.pixels.len() != layer.width_px.saturating_mul(layer.height_px)
            || layer.pixels.iter().any(|&pixel| pixel > 0x0f)
        {
            return Err("battle composite layer dimensions or 4bpp pixels are invalid".into());
        }
        let sx0 = (-layer.x_px).max(0) as usize;
        let sy0 = (-layer.y_px).max(0) as usize;
        let sx1 = layer.width_px.min(screen_width_px.saturating_sub(layer.x_px.max(0) as usize));
        let sy1 = layer.height_px.min(screen_height_px.saturating_sub(layer.y_px.max(0) as usize));
        for sy in sy0..sy1 {
            let dy = (layer.y_px + sy as i32) as usize;
            for sx in sx0..sx1 {
                let color = layer.pixels[sy * layer.width_px + sx];
                if color != 0 {
                    let dx = (layer.x_px + sx as i32) as usize;
                    pixels[dy * screen_width_px + dx] = color;
                }
            }
        }
    }

    let tile_columns = screen_width_px / 8;
    let tile_rows = screen_height_px / 8;
    let mut occupied = vec![false; tile_columns * tile_rows];
    for ty in 0..tile_rows {
        for tx in 0..tile_columns {
            occupied[ty * tile_columns + tx] = (0..8).any(|py| {
                (0..8).any(|px| pixels[(ty * 8 + py) * screen_width_px + tx * 8 + px] != 0)
            });
        }
    }
    let mut packed = vec![false; occupied.len()];
    let mut tiles = Vec::new();
    let mut chunks = Vec::new();
    for ty in 0..tile_rows {
        for tx in 0..tile_columns {
            let first = ty * tile_columns + tx;
            if !occupied[first] || packed[first] {
                continue;
            }
            let (mut best_w, mut best_h, mut best_area) = (1usize, 1usize, 1usize);
            for height in 1..=tile_rows.saturating_sub(ty).min(4) {
                for width in 1..=tile_columns.saturating_sub(tx).min(4) {
                    let full_opaque_rectangle = (0..height).all(|dy| {
                        (0..width).all(|dx| {
                            let index = (ty + dy) * tile_columns + tx + dx;
                            occupied[index] && !packed[index]
                        })
                    });
                    if full_opaque_rectangle && width * height > best_area {
                        (best_w, best_h, best_area) = (width, height, width * height);
                    }
                }
            }
            for dy in 0..best_h {
                for dx in 0..best_w {
                    let index = (ty + dy) * tile_columns + tx + dx;
                    if occupied[index] {
                        packed[index] = true;
                    }
                }
            }
            let tile_offset = tiles.len();
            tiles.extend(encode_sprite_rect_column_major(
                &pixels, screen_width_px, tx * 8, ty * 8, best_w, best_h,
            ));
            chunks.push(EncodedBattleSpriteChunk {
                x_px: tx * 8,
                y_px: ty * 8,
                width_tiles: best_w,
                height_tiles: best_h,
                tile_offset,
            });
        }
    }
    Ok(EncodedBattleCompositeSprite { tiles, chunks })
}

#[derive(Debug, Clone)]
pub struct EncodedBattleSpriteBand {
    pub tiles: Vec<[u8; 32]>,
    pub chunks: Vec<EncodedBattleSpriteChunk>,
    pub width_px: usize,
}

pub fn encode_battle_sprite_band(
    layer: BattleSpriteLayer<'_>,
    screen_width_px: usize,
    band_y_px: usize,
) -> Result<Option<EncodedBattleSpriteBand>, String> {
    if screen_width_px == 0
        || !screen_width_px.is_multiple_of(8)
        || !band_y_px.is_multiple_of(8)
        || layer.width_px == 0
        || layer.height_px == 0
        || layer.pixels.len() != layer.width_px.saturating_mul(layer.height_px)
        || layer.pixels.iter().any(|&pixel| pixel > 0x0f)
    {
        return Err(
            "battle sprite band has invalid dimensions, alignment, or indexed pixels".into(),
        );
    }
    let mut pixels = vec![0u8; screen_width_px * 8];
    let src_x0 = (-layer.x_px).max(0) as usize;
    let src_x1 = layer
        .width_px
        .min(screen_width_px.saturating_sub(layer.x_px.max(0) as usize));
    if src_x0 < src_x1 {
        let dst_x = (layer.x_px + src_x0 as i32) as usize;
        for dy in 0..8 {
            let sy = band_y_px as i32 + dy as i32 - layer.y_px;
            if sy < 0 || sy >= layer.height_px as i32 {
                continue;
            }
            let source = sy as usize * layer.width_px;
            for sx in src_x0..src_x1 {
                pixels[dy * screen_width_px + dst_x + sx - src_x0] = layer.pixels[source + sx];
            }
        }
    }
    let mut active = (0..screen_width_px / 8)
        .filter(|&tx| {
            (0..8).any(|y| (tx * 8..tx * 8 + 8).any(|x| pixels[y * screen_width_px + x] != 0))
        })
        .collect::<Vec<_>>();
    if active.is_empty() {
        return Ok(None);
    }
    let mut tiles = Vec::new();
    let mut chunks = Vec::new();
    while let Some(&start) = active.first() {
        let mut end = start + 1;
        for &tile_x in active.iter().skip(1) {
            if tile_x >= start + 4 {
                break;
            }
            end = tile_x + 1;
        }
        let width_tiles = end - start;
        let tile_offset = tiles.len();
        tiles.extend(encode_sprite_rect_column_major(
            &pixels,
            screen_width_px,
            start * 8,
            0,
            width_tiles,
            1,
        ));
        chunks.push(EncodedBattleSpriteChunk {
            x_px: start * 8,
            y_px: 0,
            width_tiles,
            height_tiles: 1,
            tile_offset,
        });
        active.retain(|&tile_x| tile_x < start || tile_x >= end);
    }
    let width_px = chunks.iter().map(|chunk| chunk.width_tiles * 8).sum();
    Ok(Some(EncodedBattleSpriteBand {
        tiles,
        chunks,
        width_px,
    }))
}

#[derive(Debug, Clone, Copy)]
pub struct EncodedBattleCompositeRuntimeChunk {
    pub x_px: i16,
    pub y_px: u16,
    pub tile_offset: usize,
    pub width_tiles: usize,
    pub height_tiles: usize,
    /// `None` means the tile is in the separately loaded composite bank.
    pub source_asset_index: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct EncodedBattleCompositeRuntimeBand {
    pub y_px: usize,
    pub chunks: Vec<EncodedBattleCompositeRuntimeChunk>,
    pub composed: bool,
}

pub fn write_battle_composite_runtime_tables_c(
    out: &mut String,
    troop_id: u32,
    bands: &[EncodedBattleCompositeRuntimeBand],
    composite_tile_count: usize,
) -> Result<(), String> {
    let chunk_count: usize = bands.iter().map(|band| band.chunks.len()).sum();
    if bands.len() > u16::MAX as usize
        || chunk_count > u16::MAX as usize
        || composite_tile_count > u16::MAX as usize
    {
        return Err("battle composite runtime table exceeds its C ABI bounds".into());
    }
    out.push_str("typedef struct { u16 y_px; u16 first_chunk; u8 chunk_count; u8 composed; } Md08BattleCompositeBandSpec;\n");
    out.push_str("typedef struct { s16 x_px; u16 y_px; u16 tile_offset; u8 width_tiles; u8 height_tiles; u8 source_asset_index; } Md08BattleCompositeChunkSpec;\n");
    out.push_str(&format!(
        "#define MD08_BATTLE_COMPOSITE_TROOP_ID {troop_id}u\n"
    ));
    out.push_str(&format!(
        "#define MD08_BATTLE_COMPOSITE_BAND_COUNT {}\n",
        bands.len()
    ));
    out.push_str(&format!(
        "#define MD08_BATTLE_COMPOSITE_CHUNK_COUNT {chunk_count}\n"
    ));
    out.push_str(&format!(
        "#define MD08_BATTLE_COMPOSITE_TILE_COUNT {composite_tile_count}\n"
    ));
    out.push_str("static const Md08BattleCompositeBandSpec md08_battle_composite_bands[MD08_BATTLE_COMPOSITE_BAND_COUNT ? MD08_BATTLE_COMPOSITE_BAND_COUNT : 1] = {\n");
    let mut first_chunk = 0usize;
    for band in bands {
        out.push_str(&format!(
            "    {{ {}, {}, {}, {} }},\n",
            band.y_px,
            first_chunk,
            band.chunks.len(),
            u8::from(band.composed)
        ));
        first_chunk += band.chunks.len();
    }
    if bands.is_empty() {
        out.push_str("    { 0, 0, 0, 0 },\n");
    }
    out.push_str("};\n");
    out.push_str("static const Md08BattleCompositeChunkSpec md08_battle_composite_chunks[MD08_BATTLE_COMPOSITE_CHUNK_COUNT ? MD08_BATTLE_COMPOSITE_CHUNK_COUNT : 1] = {\n");
    for band in bands {
        for chunk in &band.chunks {
            let asset = chunk.source_asset_index.unwrap_or(u8::MAX as usize);
            if asset > u8::MAX as usize
                || chunk.tile_offset > u16::MAX as usize
                || chunk.width_tiles == 0
                || chunk.width_tiles > 4
                || chunk.height_tiles == 0
                || chunk.height_tiles > 4
            {
                return Err("battle composite chunk exceeds its C ABI bounds".into());
            }
            out.push_str(&format!(
                "    {{ {}, {}, {}, {}, {}, {} }},\n",
                chunk.x_px, chunk.y_px, chunk.tile_offset, chunk.width_tiles,
                chunk.height_tiles, asset
            ));
        }
    }
    if chunk_count == 0 {
        out.push_str("    { 0, 0, 0, 0, 0, 255 },\n");
    }
    out.push_str("};\n\n");
    Ok(())
}

/// Composites same-palette sprite layers into one 8-pixel-high hardware-sprite band.
/// Layers are applied in draw order; source palette index zero stays transparent.
/// The result is diagnostic/build-time data until a runtime uploader consumes it.
pub fn encode_battle_composite_band(
    layers: &[BattleSpriteLayer<'_>],
    screen_width_px: usize,
    band_y_px: usize,
) -> Result<Option<EncodedBattleCompositeBand>, String> {
    if screen_width_px == 0
        || screen_width_px > i32::MAX as usize
        || !screen_width_px.is_multiple_of(8)
        || band_y_px > (i32::MAX - 8) as usize
        || !band_y_px.is_multiple_of(8)
    {
        return Err(
            "battle composite band requires non-zero tile-aligned screen width and y".into(),
        );
    }
    let mut pixels = vec![0u8; screen_width_px * 8];
    for layer in layers {
        if layer.width_px == 0
            || layer.height_px == 0
            || layer.width_px > i32::MAX as usize
            || layer.height_px > i32::MAX as usize
            || layer.pixels.len() != layer.width_px.saturating_mul(layer.height_px)
            || layer.pixels.iter().any(|&pixel| pixel > 0x0F)
        {
            return Err("battle composite layer dimensions or 4bpp pixels are invalid".into());
        }
        let src_x0 = (-layer.x_px).max(0) as usize;
        let src_x1 = layer
            .width_px
            .min(screen_width_px.saturating_sub(layer.x_px.max(0) as usize));
        if src_x0 >= src_x1 {
            continue;
        }
        let dst_x = (layer.x_px + src_x0 as i32) as usize;
        for dst_y in 0..8 {
            let source_y = band_y_px as i32 + dst_y as i32 - layer.y_px;
            if source_y < 0 || source_y >= layer.height_px as i32 {
                continue;
            }
            for src_x in src_x0..src_x1 {
                let color = layer.pixels[source_y as usize * layer.width_px + src_x];
                if color != 0 {
                    pixels[dst_y * screen_width_px + dst_x + src_x - src_x0] = color;
                }
            }
        }
    }

    let mut active_tile_columns = (0..screen_width_px / 8)
        .filter(|&tile_x| {
            (0..8).any(|py| {
                (tile_x * 8..tile_x * 8 + 8).any(|x| pixels[py * screen_width_px + x] != 0)
            })
        })
        .peekable();
    let Some(first_tile_x) = active_tile_columns.next() else {
        return Ok(None);
    };
    let mut tiles = Vec::new();
    let mut chunks = Vec::new();
    let mut run_start = first_tile_x;
    let mut run_end = first_tile_x + 1;
    let flush_run = |run_start: usize,
                     run_end: usize,
                     tiles: &mut Vec<[u8; 32]>,
                     chunks: &mut Vec<EncodedBattleSpriteChunk>| {
        let mut chunk_x = run_start;
        while chunk_x < run_end {
            let width_tiles = (run_end - chunk_x).min(4);
            let tile_offset = tiles.len();
            tiles.extend(encode_sprite_rect_column_major(
                &pixels,
                screen_width_px,
                chunk_x * 8,
                0,
                width_tiles,
                1,
            ));
            chunks.push(EncodedBattleSpriteChunk {
                x_px: (chunk_x - first_tile_x) * 8,
                y_px: 0,
                width_tiles,
                height_tiles: 1,
                tile_offset,
            });
            chunk_x += width_tiles;
        }
    };
    for tile_x in active_tile_columns {
        if tile_x == run_end {
            run_end += 1;
        } else {
            flush_run(run_start, run_end, &mut tiles, &mut chunks);
            run_start = tile_x;
            run_end = tile_x + 1;
        }
    }
    flush_run(run_start, run_end, &mut tiles, &mut chunks);
    let x_px = first_tile_x * 8;
    let width_tiles = chunks
        .iter()
        .map(|chunk| chunk.x_px / 8 + chunk.width_tiles)
        .max()
        .unwrap_or(0);
    Ok(Some(EncodedBattleCompositeBand {
        x_px,
        y_px: band_y_px,
        width_px: width_tiles * 8,
        tiles,
        chunks,
    }))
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
    fn composite_runtime_table_serializes_composed_and_source_fallback_rows() {
        let bands = [
            EncodedBattleCompositeRuntimeBand {
                y_px: 80,
                composed: true,
                chunks: vec![EncodedBattleCompositeRuntimeChunk {
                    x_px: 8,
                    y_px: 4,
                    tile_offset: 12,
                    width_tiles: 4,
                    height_tiles: 2,
                    source_asset_index: None,
                }],
            },
            EncodedBattleCompositeRuntimeBand {
                y_px: 88,
                composed: false,
                chunks: vec![EncodedBattleCompositeRuntimeChunk {
                    x_px: -8,
                    y_px: 6,
                    tile_offset: 3,
                    width_tiles: 2,
                    height_tiles: 1,
                    source_asset_index: Some(7),
                }],
            },
        ];
        let mut out = String::new();
        write_battle_composite_runtime_tables_c(&mut out, 42, &bands, 20).unwrap();
        assert!(out.contains("#define MD08_BATTLE_COMPOSITE_TROOP_ID 42u"));
        assert!(out.contains("{ 80, 0, 1, 1 }"));
        assert!(out.contains("{ 88, 1, 1, 0 }"));
        assert!(out.contains("{ 8, 4, 12, 4, 2, 255 }"));
        assert!(out.contains("{ -8, 6, 3, 2, 1, 7 }"));
    }

    #[test]
    fn battle_sprite_band_preserves_separated_runs_without_widening_the_row() {
        let mut pixels = vec![0; 40 * 8];
        pixels[0..8].fill(1);
        pixels[32..40].fill(2);
        let band = encode_battle_sprite_band(
            BattleSpriteLayer {
                x_px: 0,
                y_px: 0,
                width_px: 40,
                height_px: 8,
                pixels: &pixels,
            },
            320,
            0,
        )
        .unwrap()
        .unwrap();
        assert_eq!(band.width_px, 16);
        assert_eq!(band.chunks.len(), 2);
        assert_eq!(band.chunks[0].x_px, 0);
        assert_eq!(band.chunks[1].x_px, 32);
    }

    #[test]
    fn battle_composite_sprite_round_trips_overlaps_with_vertical_rectangles() {
        let lower = vec![1u8; 16 * 16];
        let mut upper = vec![0u8; 8 * 8];
        for y in 0..8 {
            for x in 0..8 {
                if (x + y) % 3 != 0 {
                    upper[y * 8 + x] = 2;
                }
            }
        }
        let layers = [
            BattleSpriteLayer {
                x_px: 0,
                y_px: 0,
                width_px: 16,
                height_px: 16,
                pixels: &lower,
            },
            BattleSpriteLayer {
                x_px: 8,
                y_px: 8,
                width_px: 8,
                height_px: 8,
                pixels: &upper,
            },
        ];
        let encoded = encode_battle_composite_sprite(&layers, 24, 24).unwrap();
        assert_eq!(encoded.chunks.len(), 1);
        assert_eq!(
            (encoded.chunks[0].width_tiles, encoded.chunks[0].height_tiles),
            (2, 2)
        );

        let mut decoded = vec![0u8; 24 * 24];
        for chunk in &encoded.chunks {
            let mut tile_index = chunk.tile_offset;
            for dx in 0..chunk.width_tiles {
                for dy in 0..chunk.height_tiles {
                    let tile = &encoded.tiles[tile_index];
                    tile_index += 1;
                    for py in 0..8 {
                        for px in 0..8 {
                            let pixel_index = py * 8 + px;
                            let byte = tile[pixel_index / 2];
                            let color = if pixel_index % 2 == 0 {
                                byte >> 4
                            } else {
                                byte & 0x0f
                            };
                            decoded[(chunk.y_px + dy * 8 + py) * 24
                                + chunk.x_px
                                + dx * 8
                                + px] = color;
                        }
                    }
                }
            }
        }
        let mut expected = vec![0u8; 24 * 24];
        for y in 0..16 {
            for x in 0..16 {
                expected[y * 24 + x] = 1;
            }
        }
        for y in 0..8 {
            for x in 0..8 {
                if upper[y * 8 + x] != 0 {
                    expected[(y + 8) * 24 + x + 8] = 2;
                }
            }
        }
        assert_eq!(decoded, expected);
    }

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
    fn battle_composite_band_preserves_pixels_and_reduces_overlapping_width() {
        let rear = vec![1u8; 72 * 8];
        let mut front = vec![2u8; 72 * 8];
        for y in 0..8 {
            for x in 24..32 {
                front[y * 72 + x] = 0;
            }
        }
        let layers = [
            BattleSpriteLayer {
                x_px: 8,
                y_px: 0,
                width_px: 72,
                height_px: 8,
                pixels: &rear,
            },
            BattleSpriteLayer {
                x_px: 24,
                y_px: 0,
                width_px: 72,
                height_px: 8,
                pixels: &front,
            },
        ];
        let composite = encode_battle_composite_band(&layers, 240, 0)
            .unwrap()
            .unwrap();

        assert_eq!(
            (composite.x_px, composite.y_px, composite.width_px),
            (8, 0, 88)
        );
        assert_eq!(composite.chunks.len(), 3);
        assert_eq!(
            composite
                .chunks
                .iter()
                .map(|chunk| chunk.width_tiles)
                .collect::<Vec<_>>(),
            [4, 4, 3]
        );
        assert!(composite.chunks.iter().all(|chunk| chunk.width_tiles <= 4));

        let mut reconstructed = vec![0u8; 240 * 8];
        for chunk in &composite.chunks {
            for tile_x in 0..chunk.width_tiles {
                let tile = &composite.tiles[chunk.tile_offset + tile_x];
                for y in 0..8 {
                    for x in 0..8 {
                        let packed = tile[y * 4 + x / 2];
                        let color = if x % 2 == 0 {
                            packed >> 4
                        } else {
                            packed & 0x0F
                        };
                        let dst_x = composite.x_px + chunk.x_px + tile_x * 8 + x;
                        reconstructed[y * 240 + dst_x] = color;
                    }
                }
            }
        }
        for y in 0..8 {
            for x in 0..240 {
                let expected = if (48..56).contains(&x) {
                    1
                } else if (24..96).contains(&x) {
                    2
                } else if (8..80).contains(&x) {
                    1
                } else {
                    0
                };
                assert_eq!(reconstructed[y * 240 + x], expected, "pixel ({x},{y})");
            }
        }
        assert!(composite.width_px < layers.iter().map(|layer| layer.width_px).sum());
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
