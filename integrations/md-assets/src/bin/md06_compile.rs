use serde::Serialize;
use sgd_maker_md_assets::{
    AssetCategory, DecodedAssetImage, ResourceResolver, SpriteRectSpec, VdpSceneBudget,
    adapt_image_nearest, encode_sprite_rect_column_major, evaluate_scene_budget,
    extract_battlecharset_pose_48x48, extract_charset_frames_24x32, extract_chipset_sheets,
    extract_system_ui_slices, pad_center_image, project_battle::ProjectBattleData,
    project_battle::select_project_battle_data, quantize_to_md_palette15,
};
use sgd_maker_md_battle::{
    UnsupportedBattlePolicy, compile_battle_database, emit_sgdk_battle_header,
};
use sgd_maker_md_event::{UnsupportedOpcodePolicy, compile_events, emit_sgdk_events_header};
use sgd_maker_md_gfx::{MdPalette, Tile8x8, deduplicate_tiles_with_flips, rgb_to_md_bgr9};
use sgd_maker_md_ir::{
    IrChoiceCancelMode, IrEventCommand, IrEventLayer, IrEventPage, IrEventTrigger, IrMap,
    IrMapEvent, IrMapKind, IrNpcGraphic, IrPageCondition, IrSwitchOp, IrVariableOp,
    IrVariableOperand, load_ir_from_project,
};
use sgd_maker_md_map::{
    ChipsetSpec, LOWER_PASSABILITY_COUNT, MapSource, PASS_ABOVE, PASS_DOWN, PASS_LEFT, PASS_RIGHT,
    PASS_UP, TilesetInput, UPPER_PASSABILITY_COUNT, compile_maps, emit_sgdk_maps_header,
    validate_portals,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

const MD08_BATTLE_BACKDROP_WIDTH: usize = 320;
const MD08_BATTLE_BACKDROP_HEIGHT: usize = 160;
const MD08_BATTLE_VIEWPORT_HEIGHT: i32 = 144;
const MD08_BATTLE_BACKDROP_MAP_WIDTH: usize = MD08_BATTLE_BACKDROP_WIDTH / 8;
const MD08_BATTLE_BACKDROP_MAP_HEIGHT: usize = MD08_BATTLE_BACKDROP_HEIGHT / 8;
const MD08_ASSET_DMA_TILES_PER_FRAME: usize = 220;

#[derive(Serialize)]
struct AssetSourceProvenance {
    category: String,
    requested_name: String,
    origin: String,
    source_path: String,
    source_sha256: String,
    source_format: String,
    width: usize,
    height: usize,
    transparency_index: u8,
    palette_entries: usize,
    used_palette_indices: usize,
}

#[derive(Serialize)]
struct Md08AssetBuildReport {
    real_assets_required: bool,
    selected_troop_id: u32,
    selected_troop_members: usize,
    enemy_asset_count: usize,
    battle_sprite_tile_count: usize,
    battle_scene_upload_frames: usize,
    battle_scene_upload_bytes: usize,
    unsupported_skill_ids: Vec<u32>,
    unsupported_troop_event_ids: Vec<u32>,
    provenance: Vec<AssetSourceProvenance>,
    explore_budget: VdpSceneBudget,
    battle_budget: VdpSceneBudget,
}

struct CliConfig {
    assets_h: PathBuf,
    report_json: PathBuf,
    project_dir: Option<PathBuf>,
    rtp_dirs: Vec<PathBuf>,
    require_real_assets: bool,
    comparison_dir: Option<PathBuf>,
    troop_id: Option<u32>,
}

fn adapt_battle_backdrop(img: &DecodedAssetImage) -> Vec<u8> {
    adapt_image_nearest(img, MD08_BATTLE_BACKDROP_WIDTH, MD08_BATTLE_BACKDROP_HEIGHT)
}

fn parse_cli() -> Result<CliConfig, String> {
    let args: Vec<String> = env::args().collect();
    let mut positional = Vec::new();
    let mut project_dir = env::var("MD06_PROJECT_DIR").ok().map(PathBuf::from);
    let mut rtp_dirs: Vec<PathBuf> = env::var("MD06_RTP_DIR")
        .ok()
        .map(|s| vec![PathBuf::from(s)])
        .unwrap_or_default();
    let mut require_real_assets = false;
    let mut comparison_dir = None;
    let mut troop_id = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--project-dir" => {
                i += 1;
                let v = args.get(i).ok_or("--project-dir requires a path")?;
                project_dir = Some(PathBuf::from(v));
            }
            "--rtp-dir" => {
                i += 1;
                let v = args.get(i).ok_or("--rtp-dir requires a path")?;
                rtp_dirs.push(PathBuf::from(v));
            }
            "--require-real-assets" => {
                require_real_assets = true;
            }
            "--comparison-dir" => {
                i += 1;
                let v = args.get(i).ok_or("--comparison-dir requires a path")?;
                comparison_dir = Some(PathBuf::from(v));
            }
            "--troop-id" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or("--troop-id requires an unsigned integer")?;
                troop_id = Some(
                    value
                        .parse::<u32>()
                        .map_err(|error| format!("invalid --troop-id '{value}': {error}"))?,
                );
            }
            "--out-h" => {
                i += 1;
                let v = args.get(i).ok_or("--out-h requires a path")?;
                positional.insert(0, v.clone());
            }
            "--out-report" => {
                i += 1;
                let v = args.get(i).ok_or("--out-report requires a path")?;
                if positional.is_empty() {
                    positional.push("build/md06_assets.h".to_owned());
                }
                positional.push(v.clone());
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag '{other}'"));
            }
            pos => positional.push(pos.to_owned()),
        }
        i += 1;
    }

    let assets_h = PathBuf::from(
        positional
            .first()
            .map(String::as_str)
            .unwrap_or("build/md06_assets.h"),
    );
    let report_json = PathBuf::from(
        positional
            .get(1)
            .map(String::as_str)
            .unwrap_or("build/md06_budget_report.json"),
    );

    if require_real_assets && project_dir.is_none() && rtp_dirs.is_empty() {
        return Err(
            "--require-real-assets set, but neither --project-dir nor --rtp-dir was provided"
                .to_owned(),
        );
    }

    Ok(CliConfig {
        assets_h,
        report_json,
        project_dir,
        rtp_dirs,
        require_real_assets,
        comparison_dir,
        troop_id,
    })
}

fn bgr9_to_rgb8(bgr9: u16) -> [u8; 3] {
    let r = (((bgr9 >> 1) & 0x07) * 255 / 7) as u8;
    let g = (((bgr9 >> 5) & 0x07) * 255 / 7) as u8;
    let b = (((bgr9 >> 9) & 0x07) * 255 / 7) as u8;
    [r, g, b]
}

fn write_png_rgb(path: &Path, width: usize, height: usize, rgb: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let file = fs::File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("png header {}: {e}", path.display()))?;
    writer
        .write_image_data(rgb)
        .map_err(|e| format!("png data {}: {e}", path.display()))?;
    Ok(())
}

fn indexed_to_rgb(width: usize, height: usize, palette: &[[u8; 3]], indices: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 3);
    for &idx in indices.iter().take(width * height) {
        if idx == 0 {
            out.extend_from_slice(&[24, 16, 40]); // dark magenta-slate backdrop for transparency preview
        } else {
            let c = palette.get(idx as usize).copied().unwrap_or([0, 0, 0]);
            out.extend_from_slice(&c);
        }
    }
    out
}

fn quantized_to_rgb(width: usize, height: usize, pal: &MdPalette, indices: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 3);
    for &idx in indices.iter().take(width * height) {
        if idx == 0 {
            out.extend_from_slice(&[24, 16, 40]);
        } else {
            let c = bgr9_to_rgb8(pal.colors[(idx & 0x0F) as usize]);
            out.extend_from_slice(&c);
        }
    }
    out
}

fn decode_4bpp_tiles_grid_to_rgb(
    tiles: &[[u8; 32]],
    cols_tiles: usize,
    rows_tiles: usize,
    pal: &MdPalette,
    column_major: bool,
) -> Vec<u8> {
    let w = cols_tiles * 8;
    let h = rows_tiles * 8;
    let mut rgb = vec![0u8; w * h * 3];
    for ty in 0..rows_tiles {
        for tx in 0..cols_tiles {
            let tile_idx = if column_major {
                tx * rows_tiles + ty
            } else {
                ty * cols_tiles + tx
            };
            let tile = tiles.get(tile_idx).copied().unwrap_or([0u8; 32]);
            for py in 0..8 {
                for px4 in 0..4 {
                    let b = tile[py * 4 + px4];
                    let p0 = (b >> 4) & 0x0F;
                    let p1 = b & 0x0F;
                    for (sub, p) in [(0, p0), (1, p1)] {
                        let gx = tx * 8 + px4 * 2 + sub;
                        let gy = ty * 8 + py;
                        let off = (gy * w + gx) * 3;
                        let c = if p == 0 {
                            [24, 16, 40]
                        } else {
                            bgr9_to_rgb8(pal.colors[p as usize])
                        };
                        rgb[off..off + 3].copy_from_slice(&c);
                    }
                }
            }
        }
    }
    rgb
}

fn tile_from_indices(indices: &[u8], stride_w: usize, x0: usize, y0: usize) -> [u8; 32] {
    let mut tile = [0u8; 32];
    for py in 0..8 {
        for px4 in 0..4 {
            let sx = x0 + px4 * 2;
            let sy = y0 + py;
            let p0 = indices[sy * stride_w + sx] & 0x0F;
            let p1 = indices[sy * stride_w + sx + 1] & 0x0F;
            tile[py * 4 + px4] = (p0 << 4) | p1;
        }
    }
    tile
}

fn quantize_shared_palette15(images: &[&DecodedAssetImage]) -> (MdPalette, Vec<Vec<u8>>) {
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for img in images {
        for &idx in &img.indices {
            if idx == 0 {
                continue;
            }
            let rgb = img
                .palette_rgb
                .get(idx as usize)
                .copied()
                .unwrap_or([0, 0, 0]);
            let bgr9 = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
            *counts.entry(bgr9).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<(u16, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut colors = [0u16; 16];
    let mut used = 1usize;
    for (bgr9, _) in ranked.into_iter().take(15) {
        colors[used] = bgr9;
        used += 1;
    }
    let pal = MdPalette {
        colors,
        used_colors: used,
    };

    let remapped_list = images
        .iter()
        .map(|img| {
            let mut remap = [0u8; 256];
            for (src_idx, rgb) in img.palette_rgb.iter().enumerate() {
                if src_idx == 0 {
                    remap[src_idx] = 0;
                    continue;
                }
                let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
                let tr = ((target >> 1) & 7) as i32;
                let tg = ((target >> 5) & 7) as i32;
                let tb = ((target >> 9) & 7) as i32;
                let mut best = 1u8;
                let mut best_dist = i32::MAX;
                for (slot, &c) in colors.iter().enumerate().skip(1) {
                    if c == 0 && slot >= used {
                        continue;
                    }
                    let dr = (((c >> 1) & 7) as i32) - tr;
                    let dg = (((c >> 5) & 7) as i32) - tg;
                    let db = (((c >> 9) & 7) as i32) - tb;
                    let dist = dr * dr + dg * dg + db * db;
                    if dist < best_dist {
                        best_dist = dist;
                        best = slot as u8;
                    }
                }
                remap[src_idx] = best;
            }
            img.indices.iter().map(|&idx| remap[idx as usize]).collect()
        })
        .collect();

    (pal, remapped_list)
}

fn quantize_system_palette_with_text(img: &DecodedAssetImage) -> (MdPalette, Vec<u8>) {
    // Reserve slot 15 for crisp white text (0x0EEE) used by SGDK VDP_drawTextBG.
    // Quantize System.png into slots 1..14, keeping slot 0 transparent.
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for &idx in &img.indices {
        if idx == 0 {
            continue;
        }
        let rgb = img
            .palette_rgb
            .get(idx as usize)
            .copied()
            .unwrap_or([0, 0, 0]);
        let bgr9 = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
        *counts.entry(bgr9).or_insert(0) += 1;
    }
    let mut ranked: Vec<(u16, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut colors = [0u16; 16];
    let mut used = 1usize;
    for (bgr9, _) in ranked.into_iter().take(14) {
        colors[used] = bgr9;
        used += 1;
    }
    colors[15] = 0x0EEE; // Crisp white for VDP text

    let mut remap = [0u8; 256];
    for (src_idx, rgb) in img.palette_rgb.iter().enumerate() {
        if src_idx == 0 {
            remap[src_idx] = 0;
            continue;
        }
        let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
        let tr = ((target >> 1) & 7) as i32;
        let tg = ((target >> 5) & 7) as i32;
        let tb = ((target >> 9) & 7) as i32;
        let mut best = 1u8;
        let mut best_dist = i32::MAX;
        for (slot, &c) in colors.iter().enumerate().take(15).skip(1) {
            if c == 0 && slot >= used {
                continue;
            }
            let dr = (((c >> 1) & 7) as i32) - tr;
            let dg = (((c >> 5) & 7) as i32) - tg;
            let db = (((c >> 9) & 7) as i32) - tb;
            let dist = dr * dr + dg * dg + db * db;
            if dist < best_dist {
                best_dist = dist;
                best = slot as u8;
            }
        }
        remap[src_idx] = best;
    }
    let remapped = img.indices.iter().map(|&idx| remap[idx as usize]).collect();
    (
        MdPalette {
            colors,
            used_colors: used,
        },
        remapped,
    )
}

fn remap_to_md_palette(img: &DecodedAssetImage, palette: &MdPalette) -> Vec<u8> {
    img.indices
        .iter()
        .map(|&src_idx| {
            if src_idx == 0 {
                return 0;
            }
            let rgb = img
                .palette_rgb
                .get(src_idx as usize)
                .copied()
                .unwrap_or([0, 0, 0]);
            let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
            let mut best_idx = 1usize;
            let mut best_dist = i32::MAX;
            for (slot, &candidate) in palette
                .colors
                .iter()
                .enumerate()
                .take(palette.used_colors)
                .skip(1)
            {
                let dr = (((candidate >> 1) & 7) as i32) - (((target >> 1) & 7) as i32);
                let dg = (((candidate >> 5) & 7) as i32) - (((target >> 5) & 7) as i32);
                let db = (((candidate >> 9) & 7) as i32) - (((target >> 9) & 7) as i32);
                let distance = dr * dr + dg * dg + db * db;
                if distance < best_dist {
                    best_dist = distance;
                    best_idx = slot;
                }
            }
            best_idx as u8
        })
        .collect()
}

fn encode_48x48_in_4_hw_sprites(pixels: &[u8]) -> Vec<[u8; 32]> {
    // 48x48 split into 4 hardware sprites:
    // (0,0) 32x32 (4x4), (32,0) 16x32 (2x4), (0,32) 32x16 (4x2), (32,32) 16x16 (2x2)
    let mut out = Vec::with_capacity(36);
    out.extend(encode_sprite_rect_column_major(pixels, 48, 0, 0, 4, 4));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 32, 0, 2, 4));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 0, 32, 4, 2));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 32, 32, 2, 2));
    out
}

#[derive(Debug, Clone)]
struct EncodedBattleSpriteChunk {
    x_px: usize,
    y_px: usize,
    width_tiles: usize,
    height_tiles: usize,
    tile_offset: usize,
}

#[derive(Debug, Clone)]
struct EncodedBattleSprite {
    asset_name: String,
    width: usize,
    height: usize,
    first_chunk: usize,
    chunks: Vec<EncodedBattleSpriteChunk>,
}

fn encode_battle_sprite(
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
    for y_tile in (0..height / 8).step_by(4) {
        for x_tile in (0..width / 8).step_by(4) {
            let chunk_width = (width / 8 - x_tile).min(4);
            let chunk_height = (height / 8 - y_tile).min(4);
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
    let sprite_tiles = &tiles[first_tile..];
    assert_non_trivial_tiles(&format!("Monster/{}", image.name), sprite_tiles)?;
    Ok(EncodedBattleSprite {
        asset_name: image.name.clone(),
        width,
        height,
        first_chunk,
        chunks,
    })
}

fn rectangles_overlap(left: &SpriteRectSpec, right: &SpriteRectSpec) -> bool {
    left.x < right.x + right.width_px
        && right.x < left.x + left.width_px
        && left.y < right.y + right.height_px
        && right.y < left.y + left.height_px
}

fn center_anchors_to_rectangles(anchors: &[SpriteRectSpec]) -> Vec<SpriteRectSpec> {
    anchors
        .iter()
        .map(|anchor| SpriteRectSpec {
            x: anchor.x - anchor.width_px / 2,
            y: anchor.y - anchor.height_px / 2,
            width_px: anchor.width_px,
            height_px: anchor.height_px,
        })
        .collect()
}

fn clamp_authored_rectangles(
    authored: &[SpriteRectSpec],
    region_left: i32,
    region_right: i32,
    field_height: i32,
) -> Option<Vec<SpriteRectSpec>> {
    let mut placed = Vec::with_capacity(authored.len());
    for rect in authored {
        if rect.width_px <= 0
            || rect.height_px <= 0
            || rect.width_px > region_right - region_left
            || rect.height_px > field_height
        {
            return None;
        }
        let x = rect.x.clamp(region_left, region_right - rect.width_px);
        let y = rect.y.clamp(0, field_height - rect.height_px);
        let candidate = SpriteRectSpec {
            x,
            y,
            width_px: rect.width_px,
            height_px: rect.height_px,
        };
        if placed
            .iter()
            .any(|other| rectangles_overlap(&candidate, other))
        {
            return None;
        }
        placed.push(candidate);
    }
    Some(placed)
}

fn layout_party_rectangles(authored: &[SpriteRectSpec]) -> Result<Vec<SpriteRectSpec>, String> {
    const SCREEN_WIDTH: i32 = 320;
    const FIELD_HEIGHT: i32 = MD08_BATTLE_VIEWPORT_HEIGHT;
    const GAP: i32 = 8;
    let region_left = SCREEN_WIDTH / 2 + 8;
    let region_right = SCREEN_WIDTH - 8;
    let centered = center_anchors_to_rectangles(authored);
    if let Some(placed) =
        clamp_authored_rectangles(&centered, region_left, region_right, FIELD_HEIGHT)
    {
        return Ok(placed);
    }
    if authored.is_empty() || authored.len() > 4 {
        return Err(format!(
            "party formation has {} members; the battle layout supports 1..=4",
            authored.len()
        ));
    }
    let max_width = authored.iter().map(|rect| rect.width_px).max().unwrap_or(0);
    let max_height = authored
        .iter()
        .map(|rect| rect.height_px)
        .max()
        .unwrap_or(0);
    if authored.len() == 4
        && max_width <= (region_right - region_left) / 3
        && max_height * 2 <= FIELD_HEIGHT
    {
        return Ok(authored
            .iter()
            .enumerate()
            .map(|(index, rect)| {
                let column = if index < 3 { index as i32 } else { 0 };
                SpriteRectSpec {
                    x: region_right - rect.width_px - column * max_width,
                    y: if index < 3 {
                        0
                    } else {
                        FIELD_HEIGHT - rect.height_px
                    },
                    width_px: rect.width_px,
                    height_px: rect.height_px,
                }
            })
            .collect());
    }
    let columns = if authored.len() == 2 {
        1
    } else {
        ((region_right - region_left + GAP) / (max_width + GAP)).clamp(1, 2)
    };
    let rows = (authored.len() as i32 + columns - 1) / columns;
    let group_height = rows * max_height + (rows - 1) * GAP;
    if group_height > FIELD_HEIGHT {
        return Err("party formation exceeds the 320x144 battle viewport".to_owned());
    }
    let start_y = (FIELD_HEIGHT - group_height) / 2;
    Ok(authored
        .iter()
        .enumerate()
        .map(|(index, rect)| {
            let column = index as i32 % columns;
            let row = index as i32 / columns;
            SpriteRectSpec {
                x: region_right - rect.width_px - column * (max_width + GAP),
                y: start_y + row * (max_height + GAP),
                width_px: rect.width_px,
                height_px: rect.height_px,
            }
        })
        .collect())
}

fn layout_enemy_rectangles(authored: &[SpriteRectSpec]) -> Result<Vec<SpriteRectSpec>, String> {
    const SCREEN_WIDTH: i32 = 320;
    const FIELD_HEIGHT: i32 = MD08_BATTLE_VIEWPORT_HEIGHT;
    const RIGHT_EDGE: i32 = SCREEN_WIDTH / 2 + 8;
    const LEFT_MARGIN: i32 = 8;
    let centered = center_anchors_to_rectangles(authored);
    let mut placed = Vec::with_capacity(centered.len());
    for rect in &centered {
        if rect.width_px <= 0
            || rect.height_px <= 0
            || rect.width_px > RIGHT_EDGE - LEFT_MARGIN
            || rect.height_px > FIELD_HEIGHT
        {
            return Err(format!(
                "enemy surface {}x{} cannot fit the left battle region",
                rect.width_px, rect.height_px
            ));
        }
        /* TroopMember x/y are center anchors. Preserve authored overlaps and order. */
        placed.push(SpriteRectSpec {
            x: rect.x.clamp(LEFT_MARGIN, RIGHT_EDGE - rect.width_px),
            y: rect.y.clamp(0, FIELD_HEIGHT - rect.height_px),
            width_px: rect.width_px,
            height_px: rect.height_px,
        });
    }
    Ok(placed)
}

fn project_battle_entity_rectangles(
    battle: &ProjectBattleData,
    enemy_assets: &[EncodedBattleSprite],
    enemy_asset_index_by_name: &BTreeMap<String, usize>,
) -> Result<Vec<SpriteRectSpec>, String> {
    let authored_party = battle
        .actor_assets
        .iter()
        .map(|actor| SpriteRectSpec {
            x: i32::from(actor.battle_x),
            y: i32::from(actor.battle_y),
            width_px: 48,
            height_px: 48,
        })
        .collect::<Vec<_>>();
    let mut entities = layout_party_rectangles(&authored_party)?;

    let troop = battle.document.troops.first().ok_or_else(|| {
        format!(
            "selected troop id={} is missing from battle IR",
            battle.selected_troop_id
        )
    })?;
    if troop.members.len() != battle.enemy_asset_names.len() {
        return Err(format!(
            "selected troop id={} member/asset counts differ ({} vs {})",
            troop.id,
            troop.members.len(),
            battle.enemy_asset_names.len()
        ));
    }
    let authored_enemies = troop
        .members
        .iter()
        .zip(&battle.enemy_asset_names)
        .map(|(member, asset_name)| {
            let name = asset_name.as_ref().ok_or_else(|| {
                format!(
                    "troop id={} member id={} has no real Monster asset",
                    troop.id, member.id
                )
            })?;
            let asset_index = *enemy_asset_index_by_name.get(name).ok_or_else(|| {
                format!("Monster asset '{}' has no encoded sprite dimensions", name)
            })?;
            let asset = enemy_assets
                .get(asset_index)
                .ok_or_else(|| format!("Monster asset '{}' has invalid encoded index", name))?;
            Ok(SpriteRectSpec {
                x: member.x,
                y: member.y,
                width_px: asset.width as i32,
                height_px: asset.height as i32,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    entities.extend(layout_enemy_rectangles(&authored_enemies)?);
    Ok(entities)
}

fn evaluate_project_battle_budget(
    entity_rectangles: &[SpriteRectSpec],
    unique_bg_tiles: usize,
    sprite_tiles: usize,
    system_font_tiles: usize,
    per_frame_dma_bytes: usize,
) -> Result<VdpSceneBudget, String> {
    let mut best = None;
    for target in entity_rectangles {
        let mut sprites = entity_rectangles.to_vec();
        let cursor_x = target.x + (target.width_px - 16) / 2;
        let cursor_y = (target.y - 18).max(1);
        for dy in [0, 8] {
            for dx in [0, 8] {
                sprites.push(SpriteRectSpec {
                    x: cursor_x + dx,
                    y: cursor_y + dy,
                    width_px: 8,
                    height_px: 8,
                });
            }
        }
        let candidate = evaluate_scene_budget(
            "battle",
            unique_bg_tiles,
            sprite_tiles,
            system_font_tiles,
            per_frame_dma_bytes,
            &sprites,
        )?;
        let replace = best.as_ref().is_none_or(|current: &VdpSceneBudget| {
            (
                candidate.max_sprites_on_scanline,
                candidate.max_sprite_px_on_scanline,
            ) > (
                current.max_sprites_on_scanline,
                current.max_sprite_px_on_scanline,
            )
        });
        if replace {
            best = Some(candidate);
        }
    }
    best.ok_or_else(|| "battle scene has no renderable entities for VDP budget".to_owned())
}

fn assert_non_trivial_tiles(label: &str, tiles: &[[u8; 32]]) -> Result<(), String> {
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

type RealMapLayouts = (
    MdPalette,
    MdPalette,
    Vec<Tile8x8>,
    Vec<u16>,
    Vec<u16>,
    Vec<u16>,
    Vec<u16>,
);

fn build_real_map_layouts(chipset: &DecodedAssetImage) -> Result<RealMapLayouts, String> {
    if chipset.width < 480 || chipset.height < 256 {
        return Err(format!(
            "ChipSet '{}' dimensions {}x{} smaller than RM2K3 480x256",
            chipset.name, chipset.width, chipset.height
        ));
    }
    // Direct 16x16 metatile coordinates (col,row) of the real RM2K3 Exterior ChipSet.
    let meta_px = |c: usize, r: usize| -> Vec<u8> {
        let mut out = Vec::with_capacity(256);
        for py in 0..16 {
            let off = (r * 16 + py) * chipset.width + c * 16;
            out.extend_from_slice(&chipset.indices[off..off + 16]);
        }
        out
    };
    // PAL0 = ground/structure tiles; PAL1 = upper objects (bush/tree with transparency)
    let ground_coords: [(usize, usize); 6] = [(0, 8), (1, 4), (15, 10), (7, 13), (12, 5), (14, 13)];
    let upper_coords: [(usize, usize); 5] = [(19, 9), (22, 8), (23, 8), (22, 9), (23, 9)];
    let quant_group = |coords: &[(usize, usize)]| -> (MdPalette, Vec<u8>) {
        let mut idx = Vec::new();
        for &(c, r) in coords {
            idx.extend(meta_px(c, r));
        }
        let img = DecodedAssetImage {
            width: 16,
            height: 16 * coords.len(),
            indices: idx,
            ..chipset.clone()
        };
        let (pal, mut rem) = quantize_shared_palette15(&[&img]);
        (pal, rem.remove(0))
    };
    let (pal0, ground_q) = quant_group(&ground_coords);
    let (pal1, upper_q) = quant_group(&upper_coords);

    // Tile pool: index 0 = empty transparent tile
    let mut raw_tiles: Vec<(Tile8x8, u8)> = vec![(Tile8x8 { bytes: [0u8; 32] }, 0u8)];

    let mut add_metatile_4 = |px_buf: &[u8], slot: usize, pal_id: u8| -> [usize; 4] {
        let mut ids = [0usize; 4];
        for sy in 0..2 {
            for sx in 0..2 {
                let bytes = tile_from_indices(px_buf, 16, sx * 8, slot * 16 + sy * 8);
                let id = raw_tiles.len();
                raw_tiles.push((Tile8x8 { bytes }, pal_id));
                ids[sy * 2 + sx] = id;
            }
        }
        ids
    };

    let mt_grass = add_metatile_4(&ground_q, 0, 0);
    let mt_water = add_metatile_4(&ground_q, 1, 0);
    let mt_road = add_metatile_4(&ground_q, 2, 0);
    let mt_stone = add_metatile_4(&ground_q, 3, 0);
    let mt_wall = add_metatile_4(&ground_q, 4, 0);
    let mt_roof = add_metatile_4(&ground_q, 5, 0);
    let mt_bush = add_metatile_4(&upper_q, 0, 1);
    let mt_tree_tl = add_metatile_4(&upper_q, 1, 1);
    let mt_tree_tr = add_metatile_4(&upper_q, 2, 1);
    let mt_tree_bl = add_metatile_4(&upper_q, 3, 1);
    let mt_tree_br = add_metatile_4(&upper_q, 4, 1);

    let dedup = deduplicate_tiles_with_flips(&raw_tiles);

    let make_attr = |raw_id: usize, pal_id: u8| -> u16 {
        let m = &dedup.tile_refs[raw_id];
        let mut attr = m.tile_index & 0x07FF;
        attr |= ((pal_id as u16) & 0x03) << 13;
        if m.h_flip {
            attr |= 1 << 11;
        }
        if m.v_flip {
            attr |= 1 << 12;
        }
        attr
    };

    let put_metatile =
        |plane: &mut [u16], pw: usize, mx: usize, my: usize, mt: [usize; 4], pal_id: u8| {
            for sy in 0..2 {
                for sx in 0..2 {
                    plane[(my * 2 + sy) * pw + (mx * 2 + sx)] = make_attr(mt[sy * 2 + sx], pal_id);
                }
            }
        };

    // Village: 24x18 metatiles -> 48x36 tiles 8x8
    let vw = 48usize;
    let vh = 36usize;
    let mut v_bg_b = vec![0u16; vw * vh];
    let mut v_bg_a = vec![0u16; vw * vh];
    for my in 0..18 {
        for mx in 0..24 {
            let base = if my <= 1 || my >= 16 || mx == 0 || mx == 23 {
                mt_water
            } else if my == 8 || mx == 10 {
                mt_road
            } else {
                mt_grass
            };
            put_metatile(&mut v_bg_b, vw, mx, my, base, 0);
            if ((4..=7).contains(&mx) && (3..=4).contains(&my))
                || ((15..=18).contains(&mx) && (3..=4).contains(&my))
            {
                put_metatile(&mut v_bg_a, vw, mx, my, mt_roof, 1);
            } else if ((4..=7).contains(&mx) && my == 5) || ((15..=18).contains(&mx) && my == 5) {
                put_metatile(&mut v_bg_a, vw, mx, my, mt_wall, 1);
            } else if (mx == 2 || mx == 20) && my % 3 == 0 && my > 2 && my < 15 {
                put_metatile(&mut v_bg_a, vw, mx, my, mt_tree_tl, 1);
                put_metatile(&mut v_bg_a, vw, mx + 1, my, mt_tree_tr, 1);
                put_metatile(&mut v_bg_a, vw, mx, my + 1, mt_tree_bl, 1);
                put_metatile(&mut v_bg_a, vw, mx + 1, my + 1, mt_tree_br, 1);
            } else if (mx == 12 || mx == 16) && my == 12 {
                put_metatile(&mut v_bg_a, vw, mx, my, mt_bush, 1);
            }
        }
    }

    // Shrine: 20x15 metatiles -> 40x30 tiles 8x8
    let sw = 40usize;
    let sh = 30usize;
    let mut s_bg_b = vec![0u16; sw * sh];
    let mut s_bg_a = vec![0u16; sw * sh];
    for my in 0..15 {
        for mx in 0..20 {
            put_metatile(&mut s_bg_b, sw, mx, my, mt_stone, 0);
            if my == 0 || my == 14 || mx == 0 || mx == 19 {
                put_metatile(&mut s_bg_a, sw, mx, my, mt_wall, 1);
            }
        }
    }

    Ok((
        pal0,
        pal1,
        dedup.unique_tiles,
        v_bg_b,
        v_bg_a,
        s_bg_b,
        s_bg_a,
    ))
}

fn write_palette_c(out: &mut String, name: &str, pal: &MdPalette) {
    out.push_str(&format!("static const u16 {name}[16] = {{\n    "));
    for (i, c) in pal.colors.iter().enumerate() {
        out.push_str(&format!("0x{c:04X}"));
        if i + 1 < 16 {
            out.push_str(", ");
        }
    }
    out.push_str("\n};\n\n");
}

fn write_tiles_c(out: &mut String, name: &str, tiles: &[[u8; 32]]) {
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

fn write_u16_array_c(out: &mut String, name: &str, data: &[u16]) {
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

fn write_battle_sprite_tables_c(
    out: &mut String,
    actor_assets: &[sgd_maker_md_assets::project_battle::ActorBattleAssets],
    enemy_assets: &[EncodedBattleSprite],
    enemy_chunks: &[EncodedBattleSpriteChunk],
    enemy_asset_for_enemy: &[usize],
) {
    out.push_str("typedef struct { u16 x_px; u16 y_px; u16 tile_offset; u8 width_tiles; u8 height_tiles; } Md08SpriteChunkSpec;\n");
    out.push_str("typedef struct { u16 width_px; u16 height_px; u16 first_chunk; u8 chunk_count; } Md08EnemyAssetSpec;\n\n");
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
            "    {{ {}, {}, {}, {} }}, /* {} */\n",
            asset.width,
            asset.height,
            asset.first_chunk,
            asset.chunks.len(),
            asset.asset_name.replace("*/", "")
        ));
    }
    out.push_str("};\n\n");

    out.push_str("static const Md08SpriteChunkSpec md08_enemy_sprite_chunks[MD08_ENEMY_SPRITE_CHUNK_COUNT] = {\n");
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

fn main() -> Result<(), String> {
    let cfg = parse_cli()?;
    let project_dir = cfg.project_dir.clone().ok_or(
        "missing --project-dir (real RM2K3 project directory is required; placeholder fallback disabled)",
    )?;
    let resolver = ResourceResolver::new(&project_dir, cfg.rtp_dirs.clone());
    let ir_bundle = load_ir_from_project(&project_dir).map_err(|error| error.to_string())?;
    let project_battle = select_project_battle_data(&ir_bundle.document, cfg.troop_id)?;
    let selected_actor = project_battle.actor_assets.first().ok_or_else(|| {
        "project battle database has no actor battler animation; real-asset mode refuses placeholders".to_owned()
    })?;
    if project_battle.actor_assets.len() > 4 {
        return Err(format!(
            "project has {} actor battlers; the MD08 party profile supports at most 4",
            project_battle.actor_assets.len()
        ));
    }

    let chipset = resolver.load_indexed_image(AssetCategory::ChipSet, "Exterior")?;
    let charset = resolver.load_indexed_image(AssetCategory::CharSet, "Actor1")?;
    let mut actor_pose_images = Vec::with_capacity(project_battle.actor_assets.len() * 4);
    for actor in &project_battle.actor_assets {
        for pose in [&actor.idle, &actor.attack, &actor.skill, &actor.victory] {
            actor_pose_images
                .push(resolver.load_indexed_image(AssetCategory::BattleCharSet, &pose.asset_name)?);
        }
    }
    let enemy_asset_names = project_battle
        .enemy_asset_names
        .iter()
        .flatten()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    if enemy_asset_names.is_empty() {
        return Err(format!(
            "selected project troop {} has no visible enemy with a real battler asset",
            project_battle.selected_troop_id
        ));
    }
    let enemy_images = enemy_asset_names
        .iter()
        .map(|name| {
            resolver
                .load_indexed_image(AssetCategory::Monster, name)
                .map(|image| (name.clone(), image))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let battlechar = actor_pose_images[0].clone();
    let monster = enemy_images.values().next().cloned().ok_or_else(|| {
        "selected project troop has no decoded Monster asset; placeholder fallback is disabled"
            .to_owned()
    })?;
    let backdrop = resolver.load_indexed_image(AssetCategory::Backdrop, "Grassland")?;
    let system = resolver.load_indexed_image(AssetCategory::System, "System")?;
    let system2 = resolver.load_indexed_image(AssetCategory::System2, "System2A")?;

    let mut provenance_sources = vec![&chipset, &charset, &backdrop, &system, &system2];
    provenance_sources.extend(actor_pose_images.iter());
    provenance_sources.extend(enemy_images.values());
    let provenance = provenance_sources
        .into_iter()
        .map(|img| AssetSourceProvenance {
            category: img.category.folder_name().to_owned(),
            requested_name: img.name.clone(),
            origin: format!("{:?}", img.origin),
            source_path: img.source_path.display().to_string(),
            source_sha256: img.source_sha256.clone(),
            source_format: img
                .source_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_uppercase())
                .unwrap_or_else(|| "UNKNOWN".to_owned()),
            width: img.width,
            height: img.height,
            transparency_index: 0,
            palette_entries: img.palette_rgb.len(),
            used_palette_indices: img
                .indices
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
        })
        .collect::<Vec<_>>();

    // 1. ChipSet -> Explore PAL0/PAL1 + Map tiles + Village/Shrine planes
    let (exp_pal0, exp_pal1, map_tiles, v_bg_b, v_bg_a, s_bg_b, s_bg_a) =
        build_real_map_layouts(&chipset)?;
    let map_tiles_raw: Vec<[u8; 32]> = map_tiles.iter().map(|t| t.bytes).collect();
    assert_non_trivial_tiles("ChipSet/Exterior", &map_tiles_raw)?;

    // 2. CharSet (Actor1) -> Explore PAL2 + 24x32 column-major frames for Hero (idx 0) & NPC (idx 4)
    let (exp_pal2, char_remapped_list) = quantize_shared_palette15(&[&charset]);
    let charset_q = DecodedAssetImage {
        indices: char_remapped_list[0].clone(),
        ..charset.clone()
    };
    let hero_frames = extract_charset_frames_24x32(&charset_q, 0)?;
    let npc_frames = extract_charset_frames_24x32(&charset_q, 4)?;
    let hero_frames_cm: Vec<Vec<[u8; 32]>> = hero_frames
        .iter()
        .map(|f| encode_sprite_rect_column_major(f, 24, 0, 0, 3, 4))
        .collect();
    let npc_frames_cm: Vec<Vec<[u8; 32]>> = npc_frames
        .iter()
        .map(|f| encode_sprite_rect_column_major(f, 24, 0, 0, 3, 4))
        .collect();
    assert_non_trivial_tiles("CharSet/Actor1/Hero", &hero_frames_cm[6])?;
    assert_non_trivial_tiles("CharSet/Actor1/NPC", &npc_frames_cm[6])?;

    // 3. Project-selected actor pose sheets share Battle PAL1.
    let actor_pose_refs = actor_pose_images.iter().collect::<Vec<_>>();
    let (bat_pal1, actor_pose_remapped) = quantize_shared_palette15(&actor_pose_refs);
    let actor_pose_quantized = actor_pose_images
        .iter()
        .zip(actor_pose_remapped)
        .map(|(image, indices)| DecodedAssetImage {
            indices,
            ..image.clone()
        })
        .collect::<Vec<_>>();
    let mut battle_poses_tiles = Vec::with_capacity(project_battle.actor_assets.len());
    for (actor_index, actor) in project_battle.actor_assets.iter().enumerate() {
        let pose_rows = [
            actor.idle.row,
            actor.attack.row,
            actor.skill.row,
            actor.victory.row,
        ];
        let mut actor_tiles = Vec::with_capacity(4);
        for (pose_index, row) in pose_rows.into_iter().enumerate() {
            let image = &actor_pose_quantized[actor_index * 4 + pose_index];
            let pose_px = extract_battlecharset_pose_48x48(image, row, 1)?;
            let tiles = encode_48x48_in_4_hw_sprites(&pose_px);
            assert_non_trivial_tiles(
                &format!("BattleCharSet/{}/pose-row-{row}", image.name),
                &tiles,
            )?;
            actor_tiles.push(tiles);
        }
        battle_poses_tiles.push(actor_tiles);
    }

    // 4. Every distinct Monster used by this project's selected troop is kept at
    // its source dimensions, padded only to an 8px tile boundary, then split into
    // hardware sprites no larger than 4x4 tiles.
    let enemy_image_refs = enemy_images.values().collect::<Vec<_>>();
    let (bat_pal2, enemy_remapped) = quantize_shared_palette15(&enemy_image_refs);
    let mut enemy_sprite_tiles = Vec::new();
    let mut enemy_sprite_chunks = Vec::new();
    let mut enemy_sprite_assets = Vec::new();
    let mut enemy_asset_index_by_name = BTreeMap::new();
    for ((asset_name, image), remapped) in enemy_images.iter().zip(enemy_remapped) {
        let mut encoded = encode_battle_sprite(
            image,
            &remapped,
            &mut enemy_sprite_tiles,
            &mut enemy_sprite_chunks,
        )?;
        encoded.asset_name.clone_from(asset_name);
        enemy_asset_index_by_name.insert(asset_name.clone(), enemy_sprite_assets.len());
        enemy_sprite_assets.push(encoded);
    }

    // 5. Backdrop (Grassland 320x240 -> faithful 320x160 viewport) -> Battle PAL0 + deduplicated tiles
    let (bat_pal0, bg_remapped) =
        quantize_to_md_palette15(&backdrop.palette_rgb, &backdrop.indices);
    let bg_q = DecodedAssetImage {
        indices: bg_remapped,
        ..backdrop.clone()
    };
    let bg_320x160 = adapt_battle_backdrop(&bg_q);
    let mut bg_raw_tiles = vec![(Tile8x8 { bytes: [0u8; 32] }, 0u8)];
    let mut bg_raw_indices =
        Vec::with_capacity(MD08_BATTLE_BACKDROP_MAP_WIDTH * MD08_BATTLE_BACKDROP_MAP_HEIGHT);
    for ty in 0..MD08_BATTLE_BACKDROP_MAP_HEIGHT {
        for tx in 0..MD08_BATTLE_BACKDROP_MAP_WIDTH {
            let bytes = tile_from_indices(&bg_320x160, MD08_BATTLE_BACKDROP_WIDTH, tx * 8, ty * 8);
            bg_raw_indices.push(bg_raw_tiles.len());
            bg_raw_tiles.push((Tile8x8 { bytes }, 0u8));
        }
    }
    let bg_dedup = deduplicate_tiles_with_flips(&bg_raw_tiles);
    let bg_tiles_raw: Vec<[u8; 32]> = bg_dedup.unique_tiles.iter().map(|t| t.bytes).collect();
    assert_non_trivial_tiles("Backdrop/Grassland", &bg_tiles_raw)?;
    let bg_map_u16: Vec<u16> = bg_raw_indices
        .iter()
        .map(|&raw_id| {
            let m = &bg_dedup.tile_refs[raw_id];
            let mut attr = m.tile_index & 0x07FF;
            if m.h_flip {
                attr |= 1 << 11;
            }
            if m.v_flip {
                attr |= 1 << 12;
            }
            attr
        })
        .collect();

    // 6. System (System.png 160x80) -> PAL3 + window bg gradient + frame + cursor + gauge bars
    let ui_slices = extract_system_ui_slices(&system)?;
    let make_bar_raw = |fill_idx: u8| -> [u8; 64] {
        let mut px = [0u8; 64];
        for y in 0..8 {
            for x in 0..8 {
                px[y * 8 + x] = if y == 0 || y == 7 {
                    ui_slices.gauge_border_idx
                } else {
                    fill_idx
                };
            }
        }
        px
    };
    let raw_ui: Vec<[u8; 64]> = vec![
        ui_slices.bg_rows[0],
        ui_slices.bg_rows[1],
        ui_slices.bg_rows[2],
        ui_slices.bg_rows[3],
        ui_slices.frame_tl,
        ui_slices.frame_t,
        ui_slices.frame_tr,
        ui_slices.frame_l,
        ui_slices.frame_r,
        ui_slices.frame_bl,
        ui_slices.frame_b,
        ui_slices.frame_br,
        ui_slices.cursor_8x8,
        make_bar_raw(ui_slices.gauge_bg_idx),
        make_bar_raw(ui_slices.gauge_hp_idx),
        make_bar_raw(ui_slices.gauge_mp_idx),
        make_bar_raw(ui_slices.gauge_atb_idx),
    ];
    let ui_count = raw_ui.len();
    let ui_strip_indices: Vec<u8> = raw_ui.iter().flat_map(|t| t.iter().copied()).collect();
    let ui_strip_img = DecodedAssetImage {
        width: 8,
        height: 8 * ui_count,
        indices: ui_strip_indices.clone(),
        ..system.clone()
    };
    let (sys_pal, ui_strip_q) = quantize_system_palette_with_text(&ui_strip_img);
    let system2_q = remap_to_md_palette(&system2, &sys_pal);
    let mut system2_tiles = Vec::with_capacity((system2.width / 8) * (system2.height / 8));
    for ty in 0..system2.height / 8 {
        for tx in 0..system2.width / 8 {
            system2_tiles.push(tile_from_indices(&system2_q, system2.width, tx * 8, ty * 8));
        }
    }
    assert_non_trivial_tiles("System2/System2A", &system2_tiles)?;
    let ui_tiles: Vec<[u8; 32]> = (0..ui_count)
        .map(|i| tile_from_indices(&ui_strip_q, 8, 0, i * 8))
        .collect();
    assert_non_trivial_tiles("System/UI", &ui_tiles)?;

    // Optional: emit stages 1..4 PNGs for 5-stage visual proof board (MD08.00-A.04)
    if let Some(cmp_dir) = &cfg.comparison_dir {
        fs::create_dir_all(cmp_dir).map_err(|e| format!("mkdir {}: {e}", cmp_dir.display()))?;
        // 1. ChipSet (96x64 crop of Lower sheet)
        write_png_rgb(
            &cmp_dir.join("chipset_1_orig.png"),
            chipset.width,
            chipset.height,
            &indexed_to_rgb(
                chipset.width,
                chipset.height,
                &chipset.palette_rgb,
                &chipset.indices,
            ),
        )?;
        let exp_sheets = extract_chipset_sheets(&chipset)?;
        write_png_rgb(
            &cmp_dir.join("chipset_2_ext.png"),
            96,
            64,
            &indexed_to_rgb(
                96,
                64,
                &chipset.palette_rgb,
                &exp_sheets.lower_sheet_indices[..96 * 64],
            ),
        )?;
        let (pal_c, q_c) =
            quantize_to_md_palette15(&chipset.palette_rgb, &exp_sheets.lower_sheet_indices);
        write_png_rgb(
            &cmp_dir.join("chipset_3_bgr9.png"),
            96,
            64,
            &quantized_to_rgb(96, 64, &pal_c, &q_c[..96 * 64]),
        )?;
        let mut rebuilt_c = Vec::new();
        for ty in 0..8 {
            for tx in 0..12 {
                rebuilt_c.push(tile_from_indices(&q_c, 96, tx * 8, ty * 8));
            }
        }
        write_png_rgb(
            &cmp_dir.join("chipset_4_tiles.png"),
            96,
            64,
            &decode_4bpp_tiles_grid_to_rgb(&rebuilt_c, 12, 8, &pal_c, false),
        )?;

        // 2. CharSet Hero Down Walk Frame (24x32)
        let hero_orig = extract_charset_frames_24x32(&charset, 0)?;
        write_png_rgb(
            &cmp_dir.join("charset_1_orig.png"),
            charset.width,
            charset.height,
            &indexed_to_rgb(
                charset.width,
                charset.height,
                &charset.palette_rgb,
                &charset.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("charset_2_ext.png"),
            24,
            32,
            &indexed_to_rgb(24, 32, &charset.palette_rgb, &hero_orig[7]),
        )?;
        write_png_rgb(
            &cmp_dir.join("charset_3_bgr9.png"),
            24,
            32,
            &quantized_to_rgb(24, 32, &exp_pal2, &hero_frames[7]),
        )?;
        write_png_rgb(
            &cmp_dir.join("charset_4_tiles.png"),
            24,
            32,
            &decode_4bpp_tiles_grid_to_rgb(&hero_frames_cm[7], 3, 4, &exp_pal2, true),
        )?;

        // 3. Project-selected actor idle BattleCharSet pose (48x48)
        let bchar_orig_pose =
            extract_battlecharset_pose_48x48(&battlechar, selected_actor.idle.row, 1)?;
        let bchar_q_pose =
            extract_battlecharset_pose_48x48(&actor_pose_quantized[0], selected_actor.idle.row, 1)?;
        write_png_rgb(
            &cmp_dir.join("battlechar_1_orig.png"),
            battlechar.width,
            battlechar.height,
            &indexed_to_rgb(
                battlechar.width,
                battlechar.height,
                &battlechar.palette_rgb,
                &battlechar.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("battlechar_2_ext.png"),
            48,
            48,
            &indexed_to_rgb(48, 48, &battlechar.palette_rgb, &bchar_orig_pose),
        )?;
        write_png_rgb(
            &cmp_dir.join("battlechar_3_bgr9.png"),
            48,
            48,
            &quantized_to_rgb(48, 48, &bat_pal1, &bchar_q_pose),
        )?;
        let bchar_cm = encode_sprite_rect_column_major(&bchar_q_pose, 48, 0, 0, 6, 6);
        write_png_rgb(
            &cmp_dir.join("battlechar_4_tiles.png"),
            48,
            48,
            &decode_4bpp_tiles_grid_to_rgb(&bchar_cm, 6, 6, &bat_pal1, true),
        )?;

        // 4. First real Monster used by the selected troop; pad only to 8px tiles.
        let mon_pad_w = monster.width.div_ceil(8) * 8;
        let mon_pad_h = monster.height.div_ceil(8) * 8;
        let mon_orig_pad = pad_center_image(&monster, mon_pad_w, mon_pad_h);
        let mon_remapped = remap_to_md_palette(&monster, &bat_pal2);
        let mon_quantized = DecodedAssetImage {
            indices: mon_remapped,
            ..monster.clone()
        };
        let mon_quantized_pad = pad_center_image(&mon_quantized, mon_pad_w, mon_pad_h);
        write_png_rgb(
            &cmp_dir.join("monster_1_orig.png"),
            monster.width,
            monster.height,
            &indexed_to_rgb(
                monster.width,
                monster.height,
                &monster.palette_rgb,
                &monster.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("monster_2_ext.png"),
            mon_pad_w,
            mon_pad_h,
            &indexed_to_rgb(mon_pad_w, mon_pad_h, &monster.palette_rgb, &mon_orig_pad),
        )?;
        write_png_rgb(
            &cmp_dir.join("monster_3_bgr9.png"),
            mon_pad_w,
            mon_pad_h,
            &quantized_to_rgb(mon_pad_w, mon_pad_h, &bat_pal2, &mon_quantized_pad),
        )?;
        let mon_cm = encode_sprite_rect_column_major(
            &mon_quantized_pad,
            mon_pad_w,
            0,
            0,
            mon_pad_w / 8,
            mon_pad_h / 8,
        );
        write_png_rgb(
            &cmp_dir.join("monster_4_tiles.png"),
            mon_pad_w,
            mon_pad_h,
            &decode_4bpp_tiles_grid_to_rgb(&mon_cm, mon_pad_w / 8, mon_pad_h / 8, &bat_pal2, true),
        )?;

        // 5. Backdrop Grassland (320x160)
        let bg_orig_320x160 = adapt_battle_backdrop(&backdrop);
        write_png_rgb(
            &cmp_dir.join("backdrop_1_orig.png"),
            backdrop.width,
            backdrop.height,
            &indexed_to_rgb(
                backdrop.width,
                backdrop.height,
                &backdrop.palette_rgb,
                &backdrop.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("backdrop_2_ext.png"),
            MD08_BATTLE_BACKDROP_WIDTH,
            MD08_BATTLE_BACKDROP_HEIGHT,
            &indexed_to_rgb(
                MD08_BATTLE_BACKDROP_WIDTH,
                MD08_BATTLE_BACKDROP_HEIGHT,
                &backdrop.palette_rgb,
                &bg_orig_320x160,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("backdrop_3_bgr9.png"),
            MD08_BATTLE_BACKDROP_WIDTH,
            MD08_BATTLE_BACKDROP_HEIGHT,
            &quantized_to_rgb(
                MD08_BATTLE_BACKDROP_WIDTH,
                MD08_BATTLE_BACKDROP_HEIGHT,
                &bat_pal0,
                &bg_320x160,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("backdrop_4_tiles.png"),
            MD08_BATTLE_BACKDROP_WIDTH,
            MD08_BATTLE_BACKDROP_HEIGHT,
            &decode_4bpp_tiles_grid_to_rgb(
                &bg_raw_tiles[1..]
                    .iter()
                    .map(|t| t.0.bytes)
                    .collect::<Vec<_>>(),
                MD08_BATTLE_BACKDROP_MAP_WIDTH,
                MD08_BATTLE_BACKDROP_MAP_HEIGHT,
                &bat_pal0,
                false,
            ),
        )?;

        // 6. System UI strip (17 tiles 8x8: bg rows, frame, cursor, gauges)
        let strip_w = 8 * ui_count;
        // lay tiles horizontally for readability
        let mut orig_h = vec![0u8; strip_w * 8];
        let mut q_h = vec![0u8; strip_w * 8];
        for t in 0..ui_count {
            for y in 0..8 {
                for x in 0..8 {
                    orig_h[y * strip_w + t * 8 + x] = ui_strip_indices[t * 64 + y * 8 + x];
                    q_h[y * strip_w + t * 8 + x] = ui_strip_q[t * 64 + y * 8 + x];
                }
            }
        }
        write_png_rgb(
            &cmp_dir.join("system_1_orig.png"),
            system.width,
            system.height,
            &indexed_to_rgb(
                system.width,
                system.height,
                &system.palette_rgb,
                &system.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("system_2_ext.png"),
            strip_w,
            8,
            &indexed_to_rgb(strip_w, 8, &system.palette_rgb, &orig_h),
        )?;
        write_png_rgb(
            &cmp_dir.join("system_3_bgr9.png"),
            strip_w,
            8,
            &quantized_to_rgb(strip_w, 8, &sys_pal, &q_h),
        )?;
        write_png_rgb(
            &cmp_dir.join("system_4_tiles.png"),
            strip_w,
            8,
            &decode_4bpp_tiles_grid_to_rgb(&ui_tiles, ui_count, 1, &sys_pal, false),
        )?;

        // System2: extract its 16x16 right-arrow cursor, quantize it to PAL3,
        // and reconstruct its exact 2x2 8x8 tile grid for the runtime.
        write_png_rgb(
            &cmp_dir.join("system2_1_orig.png"),
            system2.width,
            system2.height,
            &indexed_to_rgb(
                system2.width,
                system2.height,
                &system2.palette_rgb,
                &system2.indices,
            ),
        )?;
        let mut arrow_indices = Vec::with_capacity(16 * 16);
        for y in 0..16 {
            arrow_indices
                .extend_from_slice(&system2.indices[y * system2.width..y * system2.width + 16]);
        }
        let arrow = DecodedAssetImage {
            width: 16,
            height: 16,
            indices: arrow_indices,
            ..system2.clone()
        };
        write_png_rgb(
            &cmp_dir.join("system2_2_ext.png"),
            16,
            16,
            &indexed_to_rgb(16, 16, &arrow.palette_rgb, &arrow.indices),
        )?;
        let arrow_q = remap_to_md_palette(&arrow, &sys_pal);
        write_png_rgb(
            &cmp_dir.join("system2_3_bgr9.png"),
            16,
            16,
            &quantized_to_rgb(16, 16, &sys_pal, &arrow_q),
        )?;
        let mut arrow_tiles = Vec::with_capacity(4);
        for ty in 0..2 {
            for tx in 0..2 {
                arrow_tiles.push(tile_from_indices(&arrow_q, 16, tx * 8, ty * 8));
            }
        }
        write_png_rgb(
            &cmp_dir.join("system2_4_tiles.png"),
            16,
            16,
            &decode_4bpp_tiles_grid_to_rgb(&arrow_tiles, 2, 2, &sys_pal, true),
        )?;
    }

    // Evaluate VDP scene budgets (per-frame DMA: active sprite frame swap + SAT)
    let explore_budget = evaluate_scene_budget(
        "exploration",
        map_tiles.len(),
        24 + ui_tiles.len() + system2_tiles.len(),
        128,
        12 * 32 + 640,
        &[],
    )?;
    let battle_upload_tile_groups = [
        bg_dedup.unique_tiles.len(),
        project_battle.actor_assets.len() * 36,
        enemy_sprite_tiles.len(),
        ui_tiles.len(),
        system2_tiles.len(),
    ];
    let battle_scene_upload_frames = battle_upload_tile_groups
        .iter()
        .map(|tiles| tiles.div_ceil(MD08_ASSET_DMA_TILES_PER_FRAME))
        .sum::<usize>();
    let battle_scene_upload_bytes = battle_upload_tile_groups.iter().sum::<usize>() * 32;
    let battle_upload_dma_bytes = battle_upload_tile_groups
        .iter()
        .map(|tiles| (*tiles).min(MD08_ASSET_DMA_TILES_PER_FRAME) * 32)
        .max()
        .unwrap_or(0);
    let battle_entity_rectangles = project_battle_entity_rectangles(
        &project_battle,
        &enemy_sprite_assets,
        &enemy_asset_index_by_name,
    )?;
    let battle_budget = evaluate_project_battle_budget(
        &battle_entity_rectangles,
        bg_dedup.unique_tiles.len(),
        project_battle.actor_assets.len() * 36
            + enemy_sprite_tiles.len()
            + ui_tiles.len()
            + system2_tiles.len(),
        128,
        (36 * 32 + 640).max(battle_upload_dma_bytes),
    )?;

    // Compile logic data (maps collision, Event VM, Battle DB)
    let mut lower_masks = vec![0x0f; LOWER_PASSABILITY_COUNT];
    lower_masks[18 + 1] = 0x00;
    let mut upper_masks = vec![0x1f; UPPER_PASSABILITY_COUNT];
    upper_masks[1] = 0x00;
    upper_masks[2] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP;

    let mut chipsets = BTreeMap::new();
    chipsets.insert(
        1,
        ChipsetSpec {
            id: 1,
            name: "Exterior".to_owned(),
            chipset_name: "Exterior".to_owned(),
            lower_masks,
            upper_masks,
        },
    );
    let mut l1 = vec![5000u32; 24 * 18];
    let mut u1 = vec![10000u32; 24 * 18];
    for my in 0..18 {
        for mx in 0..24 {
            if my <= 1 || my >= 16 || mx == 0 || mx == 23 {
                l1[my * 24 + mx] = 5001; // water impassable border
            } else if ((4..=7).contains(&mx) && (3..=5).contains(&my))
                || ((15..=18).contains(&mx) && (3..=5).contains(&my))
            {
                u1[my * 24 + mx] = 10001; // house walls/roof impassable
            } else if ((mx == 2 || mx == 3 || mx == 20 || mx == 21)
                && ((my % 3 == 0 && my > 2 && my < 15) || ((my - 1) % 3 == 0 && my > 3 && my < 16)))
                || ((mx == 12 || mx == 16) && my == 12)
            {
                u1[my * 24 + mx] = 10001; // trees impassable
            }
        }
    }
    let map1 = MapSource {
        id: 1,
        name: "Village".to_owned(),
        width: 24,
        height: 18,
        chipset_id: 1,
        scroll_type: 0,
        lower_layer: l1,
        upper_layer: u1,
    };
    let chipset_sheets = extract_chipset_sheets(&chipset)?;
    let compiled_maps = compile_maps(
        &[&map1],
        &chipsets,
        &TilesetInput {
            lower_sheet_width: chipset_sheets.lower_sheet_width,
            lower_sheet_height: chipset_sheets.lower_sheet_height,
            lower_sheet_indices: &chipset_sheets.lower_sheet_indices,
            upper_sheet_width: chipset_sheets.upper_sheet_width,
            upper_sheet_height: chipset_sheets.upper_sheet_height,
            upper_sheet_indices: &chipset_sheets.upper_sheet_indices,
            autotile_blocks: &chipset_sheets.autotile_blocks,
            palette_id: 0,
        },
    )?;
    validate_portals(&compiled_maps, &[])?;

    let ir_map = IrMap {
        id: 1,
        name: "Village".to_owned(),
        parent_id: None,
        kind: IrMapKind::Map,
        width: Some(24),
        height: Some(18),
        events: vec![IrMapEvent {
            id: 1,
            name: "Elder".to_owned(),
            x: 5,
            y: 6,
            pages: vec![IrEventPage {
                id: 1,
                condition: IrPageCondition::default(),
                graphic: IrNpcGraphic {
                    character_name: "Actor1".to_owned(),
                    character_index: 4,
                    direction: 2,
                    pattern: 1,
                    translucent: false,
                },
                trigger: IrEventTrigger::ActionKey,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                commands: vec![
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Real RM2K3 graphics!".to_owned()],
                    },
                    IrEventCommand::ShowChoices {
                        options: vec!["Enter Battle".to_owned(), "Keep Exploring".to_owned()],
                        cancel_mode: IrChoiceCancelMode::Disallow,
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 0,
                        label: "Enter Battle".to_owned(),
                    },
                    IrEventCommand::ControlSwitch {
                        switch_id: 1,
                        op: IrSwitchOp::SetOn,
                    },
                    IrEventCommand::ControlVariable {
                        variable_id: 1,
                        op: IrVariableOp::Add,
                        operand: IrVariableOperand::Constant(1),
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 1,
                        label: "Keep Exploring".to_owned(),
                    },
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Enjoy the village.".to_owned()],
                    },
                    IrEventCommand::ChoiceEnd,
                ],
            }],
        }],
    };
    let compiled_events = compile_events(&[&ir_map], UnsupportedOpcodePolicy::Reject)?;

    let mut battle_doc = project_battle.document.clone();
    let unsupported_skill_ids = battle_doc
        .skills
        .iter()
        .filter(|skill| skill.kind.unwrap_or(0) != 0)
        .map(|skill| skill.id)
        .collect::<Vec<_>>();
    let unsupported_skill_set = unsupported_skill_ids
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    battle_doc
        .skills
        .retain(|skill| !unsupported_skill_set.contains(&skill.id));
    for actor in &mut battle_doc.actors {
        actor
            .learned_skills
            .retain(|skill| !unsupported_skill_set.contains(&skill.skill_id));
    }
    let compiled_battle =
        compile_battle_database(&battle_doc, UnsupportedBattlePolicy::DiagnosticOnly)?;
    let unsupported_troop_event_ids = compiled_battle
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.scope == "troop_event_pages")
        .map(|diagnostic| diagnostic.target_id)
        .collect::<Vec<_>>();
    let enemy_asset_for_enemy = compiled_battle
        .enemies
        .iter()
        .map(|compiled_enemy| {
            let enemy = battle_doc
                .enemies
                .iter()
                .find(|enemy| enemy.id == compiled_enemy.enemy_id)
                .ok_or_else(|| {
                    format!(
                        "compiled enemy id={} is missing from the imported project database",
                        compiled_enemy.enemy_id
                    )
                })?;
            let asset_name = enemy
                .battler_name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .ok_or_else(|| {
                    format!(
                        "enemy id={} ({}) has no real Monster asset reference",
                        enemy.id, enemy.name
                    )
                })?;
            enemy_asset_index_by_name
                .get(asset_name)
                .copied()
                .ok_or_else(|| {
                    format!(
                        "enemy id={} asset '{}' was not decoded from the selected troop",
                        enemy.id, asset_name
                    )
                })
        })
        .collect::<Result<Vec<_>, String>>()?;

    // Emit C header
    let mut out = String::new();
    out.push_str("#ifndef MD06_ASSETS_H\n#define MD06_ASSETS_H\n\n#include <genesis.h>\n\n");
    let dummy_spr = [[0u8; 32]; 4];
    out.push_str(&emit_sgdk_maps_header(
        &compiled_maps,
        &exp_pal0,
        &exp_pal2,
        &dummy_spr,
        &[],
    ));
    out.push_str(&emit_sgdk_events_header(&compiled_events));
    out.push_str(&emit_sgdk_battle_header(&compiled_battle));
    write_battle_sprite_tables_c(
        &mut out,
        &project_battle.actor_assets,
        &enemy_sprite_assets,
        &enemy_sprite_chunks,
        &enemy_asset_for_enemy,
    );
    for p in &provenance {
        out.push_str(&format!(
            "/* ASSET {}: {} ({}) sha256={} */\n",
            p.category, p.requested_name, p.origin, p.source_sha256
        ));
    }
    out.push('\n');

    write_palette_c(&mut out, "md08_explore_pal0", &exp_pal0);
    write_palette_c(&mut out, "md08_explore_pal1", &exp_pal1);
    write_palette_c(&mut out, "md08_explore_pal2", &exp_pal2);
    write_palette_c(&mut out, "md08_battle_pal0", &bat_pal0);
    write_palette_c(&mut out, "md08_battle_pal1", &bat_pal1);
    write_palette_c(&mut out, "md08_battle_pal2", &bat_pal2);
    write_palette_c(&mut out, "md08_system_palette", &sys_pal);

    out.push_str(&format!(
        "#define MD08_MAP_TILE_COUNT {}\n",
        map_tiles_raw.len()
    ));
    write_tiles_c(&mut out, "md08_map_tiles_data", &map_tiles_raw);
    write_u16_array_c(&mut out, "md08_village_bg_b", &v_bg_b);
    write_u16_array_c(&mut out, "md08_village_bg_a", &v_bg_a);
    write_u16_array_c(&mut out, "md08_shrine_bg_b", &s_bg_b);
    write_u16_array_c(&mut out, "md08_shrine_bg_a", &s_bg_a);

    out.push_str("static const u32 md08_hero_anim_tiles[12][12][8] = {\n");
    for f in &hero_frames_cm {
        out.push_str("    {\n");
        for t in f {
            out.push_str("        {");
            for w in 0..8 {
                let v = u32::from_be_bytes([t[w * 4], t[w * 4 + 1], t[w * 4 + 2], t[w * 4 + 3]]);
                out.push_str(&format!("0x{v:08X}"));
                if w + 1 < 8 {
                    out.push(',');
                }
            }
            out.push_str("},\n");
        }
        out.push_str("    },\n");
    }
    out.push_str("};\n\n");

    out.push_str("static const u32 md08_npc_anim_tiles[12][12][8] = {\n");
    for f in &npc_frames_cm {
        out.push_str("    {\n");
        for t in f {
            out.push_str("        {");
            for w in 0..8 {
                let v = u32::from_be_bytes([t[w * 4], t[w * 4 + 1], t[w * 4 + 2], t[w * 4 + 3]]);
                out.push_str(&format!("0x{v:08X}"));
                if w + 1 < 8 {
                    out.push(',');
                }
            }
            out.push_str("},\n");
        }
        out.push_str("    },\n");
    }
    out.push_str("};\n\n");

    out.push_str(
        "static const u32 md08_battle_hero_poses[MD08_BATTLE_ACTOR_COUNT][4][36][8] = {\n",
    );
    for actor_poses in &battle_poses_tiles {
        out.push_str("    {\n");
        for pose_tiles in actor_poses {
            out.push_str("        {\n");
            for t in pose_tiles {
                out.push_str("            {");
                for w in 0..8 {
                    let v =
                        u32::from_be_bytes([t[w * 4], t[w * 4 + 1], t[w * 4 + 2], t[w * 4 + 3]]);
                    out.push_str(&format!("0x{v:08X}"));
                    if w + 1 < 8 {
                        out.push(',');
                    }
                }
                out.push_str("},\n");
            }
            out.push_str("        },\n");
        }
        out.push_str("    },\n");
    }
    out.push_str("};\n\n");

    out.push_str(&format!(
        "#define MD08_ENEMY_TILE_COUNT {}\n",
        enemy_sprite_tiles.len()
    ));
    write_tiles_c(&mut out, "md08_enemy_tiles", &enemy_sprite_tiles);

    out.push_str(&format!(
        "#define MD08_BG_TILE_COUNT {}\n",
        bg_tiles_raw.len()
    ));
    out.push_str(&format!(
        "#define MD08_BG_MAP_WIDTH {}\n#define MD08_BG_MAP_HEIGHT {}\n",
        MD08_BATTLE_BACKDROP_MAP_WIDTH, MD08_BATTLE_BACKDROP_MAP_HEIGHT
    ));
    write_tiles_c(&mut out, "md08_bg_tiles", &bg_tiles_raw);
    write_u16_array_c(&mut out, "md08_bg_map", &bg_map_u16);

    out.push_str(&format!("#define MD08_UI_TILE_COUNT {}\n", ui_tiles.len()));
    write_tiles_c(&mut out, "md08_ui_tiles", &ui_tiles);
    out.push_str(&format!(
        "#define MD08_SYSTEM2_TILE_COUNT {}\n",
        system2_tiles.len()
    ));
    write_tiles_c(&mut out, "md08_system2_tiles", &system2_tiles);

    out.push_str("#endif\n");

    if let Some(parent) = cfg.assets_h.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(&cfg.assets_h, out).map_err(|e| format!("write {}: {e}", cfg.assets_h.display()))?;

    let report = Md08AssetBuildReport {
        real_assets_required: cfg.require_real_assets,
        selected_troop_id: project_battle.selected_troop_id,
        selected_troop_members: project_battle
            .document
            .troops
            .first()
            .map_or(0, |troop| troop.members.len()),
        enemy_asset_count: enemy_sprite_assets.len(),
        battle_sprite_tile_count: enemy_sprite_tiles.len(),
        battle_scene_upload_frames,
        battle_scene_upload_bytes,
        unsupported_skill_ids,
        unsupported_troop_event_ids,
        provenance,
        explore_budget,
        battle_budget,
    };
    if let Some(parent) = cfg.report_json.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(&report).map_err(|e| format!("json: {e}"))?;
    fs::write(&cfg.report_json, json)
        .map_err(|e| format!("write {}: {e}", cfg.report_json.display()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        EncodedBattleSprite, EncodedBattleSpriteChunk, MD08_BATTLE_BACKDROP_HEIGHT,
        MD08_BATTLE_BACKDROP_MAP_HEIGHT, MD08_BATTLE_BACKDROP_MAP_WIDTH,
        MD08_BATTLE_BACKDROP_WIDTH, adapt_battle_backdrop, assert_non_trivial_tiles,
        evaluate_project_battle_budget, layout_enemy_rectangles, layout_party_rectangles,
        write_battle_sprite_tables_c,
    };
    use sgd_maker_md_assets::project_battle::{ActorBattleAssets, BattlePoseAsset};
    use sgd_maker_md_assets::{AssetCategory, AssetOrigin, DecodedAssetImage, SpriteRectSpec};
    use std::path::PathBuf;

    #[test]
    fn md08_backdrop_is_adapted_to_320x160_and_twenty_tile_rows() {
        let mut indices = Vec::with_capacity(320 * 240);
        for y in 0..240 {
            indices.extend(std::iter::repeat_n(y as u8, 320));
        }
        let backdrop = DecodedAssetImage {
            category: AssetCategory::Backdrop,
            name: "Grassland".to_owned(),
            width: 320,
            height: 240,
            palette_rgb: vec![[0, 0, 0]; 256],
            indices,
            origin: AssetOrigin::RtpRoot(0),
            source_path: PathBuf::from("Grassland.png"),
            source_sha256: "0".repeat(64),
        };

        let pixels = adapt_battle_backdrop(&backdrop);
        assert_eq!(
            (MD08_BATTLE_BACKDROP_WIDTH, MD08_BATTLE_BACKDROP_HEIGHT),
            (320, 160)
        );
        assert_eq!(
            (
                MD08_BATTLE_BACKDROP_MAP_WIDTH,
                MD08_BATTLE_BACKDROP_MAP_HEIGHT
            ),
            (40, 20)
        );
        assert_eq!(pixels.len(), 320 * 160);
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[159 * 320], 238);
    }

    #[test]
    fn md08_anti_placeholder_guard_rejects_blank_and_geometric_byte_runs() {
        let blank = [[0u8; 32]; 12];
        let blank_error = assert_non_trivial_tiles("synthetic blank", &blank).unwrap_err();
        assert!(blank_error.contains("0 non-zero tiles"));

        let mut repeated = [[0u8; 32]; 12];
        for tile in &mut repeated {
            tile.fill(0x11);
        }
        let repeated_error = assert_non_trivial_tiles("synthetic bands", &repeated).unwrap_err();
        assert!(repeated_error.contains("degenerate byte diversity"));
    }

    #[test]
    fn md08_anti_placeholder_guard_accepts_palette_rich_asset_tiles() {
        let mut tiles = [[0u8; 32]; 12];
        for (tile_idx, tile) in tiles.iter_mut().enumerate() {
            for (byte_idx, byte) in tile.iter_mut().enumerate() {
                *byte = ((tile_idx * 17 + byte_idx * 11) & 0xFF) as u8;
            }
        }
        assert_non_trivial_tiles("real asset sample", &tiles).unwrap();
    }

    #[test]
    fn md08_battle_budget_uses_project_dimensions_and_target_cursor() {
        let party = layout_party_rectangles(&[SpriteRectSpec {
            x: 264,
            y: 96,
            width_px: 48,
            height_px: 48,
        }])
        .unwrap();
        let enemies = layout_enemy_rectangles(&[
            SpriteRectSpec {
                x: 132,
                y: 108,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 44,
                y: 120,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 68,
                y: 80,
                width_px: 88,
                height_px: 88,
            },
        ])
        .unwrap();
        assert_eq!(
            enemies
                .iter()
                .map(|rect| (rect.x, rect.y))
                .collect::<Vec<_>>(),
            [(96, 72), (8, 72), (24, 36)]
        );
        let mut entities = party;
        entities.extend(enemies);

        let budget = evaluate_project_battle_budget(&entities, 771, 375, 128, 7040).unwrap();
        assert_eq!(budget.max_sprites_active, 35);
        assert_eq!(budget.max_sprites_on_scanline, 11);
        assert_eq!(budget.max_sprite_px_on_scanline, 280);
        assert!(budget.scanline_fits);
    }

    #[test]
    fn md08_battle_budget_covers_dynamic_one_three_and_four_member_formations() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let enemy = |x, y, width_px, height_px| SpriteRectSpec {
            x,
            y,
            width_px,
            height_px,
        };
        let evaluate =
            |scenario: &str, party_anchors: &[SpriteRectSpec], enemy_anchors: &[SpriteRectSpec]| {
                let mut entities = layout_party_rectangles(party_anchors).unwrap();
                entities.extend(layout_enemy_rectangles(enemy_anchors).unwrap());
                evaluate_project_battle_budget(&entities, 771, 375, 128, 7040)
                    .unwrap_or_else(|error| panic!("{scenario}: {error}"))
            };

        let one_vs_one = evaluate("1v1", &[actor(264, 96)], &[enemy(52, 80, 88, 88)]);
        assert_eq!(
            (
                one_vs_one.max_sprites_on_scanline,
                one_vs_one.max_sprite_px_on_scanline
            ),
            (5, 136)
        );

        let three_vs_two = evaluate(
            "3v2",
            &[actor(192, 80), actor(240, 80), actor(288, 80)],
            &[enemy(52, 44, 88, 88), enemy(132, 132, 72, 72)],
        );
        assert_eq!(
            (
                three_vs_two.max_sprites_on_scanline,
                three_vs_two.max_sprite_px_on_scanline
            ),
            (12, 304)
        );

        // Four authored battlers use two rows; varied enemy dimensions and the
        // target cursor are included in the per-scanline budget.
        let four_vs_four = evaluate(
            "4v4",
            &[
                actor(192, 44),
                actor(256, 44),
                actor(192, 112),
                actor(256, 112),
            ],
            &[
                enemy(32, 32, 32, 32),
                enemy(112, 32, 32, 32),
                enemy(32, 112, 48, 32),
                enemy(112, 112, 32, 48),
            ],
        );
        assert_eq!(
            (
                four_vs_four.max_sprites_on_scanline,
                four_vs_four.max_sprite_px_on_scanline
            ),
            (7, 176)
        );
        assert!(
            one_vs_one.scanline_fits && three_vs_two.scanline_fits && four_vs_four.scanline_fits
        );
    }

    #[test]
    fn md08_two_member_party_avoids_vdp_overflow_against_real_troop_dimensions() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let mut entities = layout_party_rectangles(&[actor(264, 96), actor(220, 120)])
            .expect("two-member project party should fit the battle viewport");
        assert_eq!((entities[0].x, entities[0].y), (264, 20));
        assert_eq!((entities[1].x, entities[1].y), (264, 76));

        let enemies = layout_enemy_rectangles(&[
            SpriteRectSpec {
                x: 132,
                y: 108,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 44,
                y: 120,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 68,
                y: 80,
                width_px: 88,
                height_px: 88,
            },
        ])
        .expect("real Mantis and Horse dimensions should fit the left region");
        entities.extend(enemies);

        let budget = evaluate_project_battle_budget(&entities, 771, 375, 128, 7040)
            .expect("two heroes against three real enemy surfaces should fit VDP scanline limits");
        assert_eq!(budget.max_sprite_px_on_scanline, 280);
        assert!(budget.scanline_fits);
    }

    #[test]
    fn md08_four_member_party_fits_real_three_enemy_troop_scanline_budget() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let mut entities = layout_party_rectangles(&[
            actor(264, 96),
            actor(252, 108),
            actor(276, 116),
            actor(264, 124),
        ])
        .expect("four overlapping authored actor positions should use a safe layout");
        assert_eq!(
            entities
                .iter()
                .map(|rect| (rect.x, rect.y))
                .collect::<Vec<_>>(),
            [(264, 0), (216, 0), (168, 0), (264, 96)]
        );

        entities.extend(
            layout_enemy_rectangles(&[
                SpriteRectSpec {
                    x: 132,
                    y: 108,
                    width_px: 72,
                    height_px: 72,
                },
                SpriteRectSpec {
                    x: 44,
                    y: 120,
                    width_px: 72,
                    height_px: 72,
                },
                SpriteRectSpec {
                    x: 68,
                    y: 80,
                    width_px: 88,
                    height_px: 88,
                },
            ])
            .expect("real Mantis and Horse dimensions should fit the left region"),
        );

        let budget = evaluate_project_battle_budget(&entities, 771, 375, 128, 7040)
            .expect("four heroes against the real three-enemy troop should fit scanline limits");
        assert_eq!(budget.max_sprite_px_on_scanline, 280);
        assert!(budget.scanline_fits);
    }

    #[test]
    fn md08_four_member_non_overlapping_authored_formation_is_preserved() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let layout = layout_party_rectangles(&[
            actor(192, 40),
            actor(256, 40),
            actor(192, 104),
            actor(256, 104),
        ])
        .expect("a valid four-member project formation should remain authored");
        assert_eq!(
            layout
                .iter()
                .map(|rect| (rect.x, rect.y))
                .collect::<Vec<_>>(),
            [(168, 16), (232, 16), (168, 80), (232, 80)]
        );
    }

    #[test]
    fn md08_emits_project_ordered_multi_actor_and_enemy_asset_tables() {
        let actors = vec![
            ActorBattleAssets {
                actor_id: 1,
                actor_spec_index: 0,
                battle_x: 264,
                battle_y: 96,
                idle: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 0,
                },
                attack: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 1,
                },
                skill: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 2,
                },
                victory: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 3,
                },
            },
            ActorBattleAssets {
                actor_id: 2,
                actor_spec_index: 4,
                battle_x: 248,
                battle_y: 112,
                idle: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 4,
                },
                attack: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 5,
                },
                skill: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 6,
                },
                victory: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 7,
                },
            },
        ];
        let enemies = vec![
            EncodedBattleSprite {
                asset_name: "Mantis".to_owned(),
                width: 66,
                height: 70,
                first_chunk: 0,
                chunks: vec![EncodedBattleSpriteChunk {
                    x_px: 0,
                    y_px: 0,
                    width_tiles: 4,
                    height_tiles: 4,
                    tile_offset: 0,
                }],
            },
            EncodedBattleSprite {
                asset_name: "Horse".to_owned(),
                width: 85,
                height: 82,
                first_chunk: 1,
                chunks: vec![EncodedBattleSpriteChunk {
                    x_px: 0,
                    y_px: 0,
                    width_tiles: 4,
                    height_tiles: 4,
                    tile_offset: 16,
                }],
            },
        ];
        let chunks = enemies
            .iter()
            .flat_map(|enemy| enemy.chunks.clone())
            .collect::<Vec<_>>();
        let mut header = String::new();

        write_battle_sprite_tables_c(&mut header, &actors, &enemies, &chunks, &[0, 1, 0]);

        assert!(header.contains("#define MD08_BATTLE_ACTOR_COUNT 2"));
        assert!(header.contains("#define MD08_ENEMY_ASSET_COUNT 2"));
        assert!(header.contains("{ 264, 248 }"));
        assert!(header.contains("{ 96, 112 }"));
        assert!(
            header.contains(
                "md08_start_party_actor_spec_indices[MD08_BATTLE_ACTOR_COUNT] = { 0, 4 }"
            )
        );
        assert!(header.contains("66, 70, 0, 1 }, /* Mantis */"));
        assert!(header.contains("85, 82, 1, 1 }, /* Horse */"));
        assert!(header.contains("md08_enemy_asset_for_enemy[3] = { 0, 1, 0 }"));
    }
}
