//! P2.16 & P2.18 — Data-driven RM2K3 UI, Menu, Item, Actor DB, Party, Terms, Title & 48x48 FaceSet Compiler.
//!
//! Compiles real RM2K3 IR (`system.menu_commands`, `starting_party_actor_ids`, full `actors`
//! catalog with real stat/EXP curves and `two_weapon`, `classes`, `items` with unbounded bitsets,
//! `terms`, real `Title` graphic, dedicated `System` menu palette, and `(face_name, face_index)`
//! resolved `FaceSet` 48x48 portraits) into deterministic C tables for the Mega Drive runtime.

use crate::optimizer::quantize_to_md_palette15;
use crate::resolver::{AssetCategory, DecodedAssetImage, ResourceResolver};
use crate::sgdk_emitter::write_palette_c;
use sgd_maker_md_gfx::{MdPalette, Tile8x8, deduplicate_tiles_with_flips};
use sgd_maker_md_ir::{IrActor, IrClass, IrDocument, IrEventCommand, IrItem, IrItemKind};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub const MD08_MAX_MENU_COMMANDS: usize = 10;
pub const MD08_MAX_ITEMS: usize = 96;
pub const MD08_FACE_TILES_PER_PORTRAIT: usize = 36; // 6x6 tiles = 48x48 px
pub const MD08_SHOP_THUMB_TILES: usize = 12; // 3x4 tiles = 24x32 px (SPRITE_SIZE(3, 4) column-major)
pub const MD08_TITLE_WIDTH: usize = 320;
pub const MD08_TITLE_HEIGHT: usize = 224;
pub const MD08_TITLE_TILES_W: usize = 40;
pub const MD08_TITLE_TILES_H: usize = 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MdMenuCmdKind {
    Item = 1,
    Skill = 2,
    Equip = 3,
    Save = 4,
    Status = 5,
    Row = 6,
    Order = 7,
    Wait = 8,
    Quit = 9,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledMenuCommand {
    pub kind: MdMenuCmdKind,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledActorDbEntry {
    pub actor_id: u32,
    pub actor_spec_index: u16,
    pub name: String,
    pub title: String,
    pub class_id: u32,
    pub class_name: String,
    pub two_weapon: bool,
    pub initial_level: u16,
    pub exp_base: i32,
    pub exp_inflation: i32,
    pub exp_correction: i32,
    pub face_slot: u8,
    pub char_thumb_slot: u8,
    pub base_hp: u16,
    pub base_mp: u16,
    pub base_atk: u16,
    pub base_def: u16,
    pub base_spi: u16,
    pub base_agi: u16,
    pub initial_equip_item_idx: [u8; 5],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPartyMemberInit {
    pub actor_id: u32,
    pub actor_spec_index: u16,
    pub class_id: u32,
    pub class_name: String,
    pub initial_level: u16,
    pub face_slot: u8,
    pub initial_equip_item_idx: [u8; 5],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledItemSpec {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub kind: u8,
    pub price: u16,
    pub hp_restore: u16,
    pub mp_restore: u16,
    pub cures_poison: bool,
    pub atk_bonus: i16,
    pub def_bonus: i16,
    pub spi_bonus: i16,
    pub agi_bonus: i16,
    pub occasion_field: bool,
    pub occasion_battle: bool,
    pub has_actor_mask: bool,
    pub has_class_mask: bool,
    pub actor_mask_bytes: Vec<u8>,
    pub class_mask_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledFacePortrait {
    pub face_name: String,
    pub face_index: u8,
    pub tiles: Vec<[u8; 32]>, // 36 linear 8x8 tiles (row-major 6x6)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledShopThumb {
    pub charset_name: String,
    pub charset_index: u8,
    pub tiles: Vec<[u8; 32]>, // 12 column-major 8x8 tiles (3x4 = 24x32 px)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledTitleGraphic {
    pub palette: MdPalette,
    pub tiles: Vec<[u8; 32]>,
    pub tilemap: Vec<u16>, // 40 x 28
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledUiBox {
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledUiLayout {
    pub bg_tiled: bool,
    pub root_cmd_box: CompiledUiBox,
    pub root_gold_box: CompiledUiBox,
    pub root_party_box: CompiledUiBox,
    pub root_cmd_row_step: u8,
    pub root_face_x: u8,
    pub root_face_back_x: u8,
    pub root_text_x: u8,
    pub item_desc_box: CompiledUiBox,
    pub item_list_box: CompiledUiBox,
    pub item_cols: u8,
    pub item_rows_per_page: u8,
    pub skill_header_box: CompiledUiBox,
    pub skill_list_box: CompiledUiBox,
    pub skill_rows_per_page: u8,
    pub equip_desc_box: CompiledUiBox,
    pub equip_stats_box: CompiledUiBox,
    pub equip_slots_box: CompiledUiBox,
    pub equip_pick_box: CompiledUiBox,
    pub status_left_box: CompiledUiBox,
    pub status_gold_box: CompiledUiBox,
    pub status_top_box: CompiledUiBox,
    pub status_stats_box: CompiledUiBox,
    pub status_equip_box: CompiledUiBox,
    pub save_header_box: CompiledUiBox,
    pub save_slot_h: u8,
    pub save_face_x: u8,
    pub save_face_step: u8,
    pub shop_header_box: CompiledUiBox,
    pub shop_cmd_box: CompiledUiBox,
    pub shop_gold_box: CompiledUiBox,
    pub shop_desc_box: CompiledUiBox,
    pub shop_list_box: CompiledUiBox,
    pub shop_party_box: CompiledUiBox,
    pub shop_owned_box: CompiledUiBox,
    pub shop_buy_gold_box: CompiledUiBox,
    pub shop_msg_box: CompiledUiBox,
    pub inn_msg_box: CompiledUiBox,
    pub inn_choice_box: CompiledUiBox,
    pub title_cmd_box: CompiledUiBox,
    pub gameover_box: CompiledUiBox,
    pub dialog_box: CompiledUiBox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiCompileDiagnostic {
    pub code: String,
    pub resource: String,
    pub found: usize,
    pub supported: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledTerms {
    pub gold: String,
    pub status: String,
    pub normal_status: String,
    pub new_game: String,
    pub load_game: String,
    pub exit_game: String,
    pub save_msg: String,
    pub load_msg: String,
    pub file_label: String,
    pub yes_label: String,
    pub no_label: String,
    pub row_label: String,
    pub order_label: String,
    pub wait_on_label: String,
    pub wait_off_label: String,
    pub shop_greeting: String,
    pub shop_buy: String,
    pub shop_sell: String,
    pub shop_leave: String,
    pub shop_buy_select: String,
    pub shop_sell_select: String,
    pub owned_label: String,
    pub equipped_label: String,
    pub level_label: String,
    pub inn_greeting_1: String,
    pub inn_greeting_2: String,
    pub inn_accept: String,
    pub inn_cancel: String,
    pub slot_labels: [String; 5],
    pub stat_labels: [String; 4],
    pub battle_cmds: [String; 4],
    pub global_battle_cmds: [String; 3],
    pub hp_short: String,
    pub sp_short: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPictureChunk {
    pub x_px: i16,
    pub y_px: i16,
    pub width_tiles: u8,
    pub height_tiles: u8,
    pub tile_offset: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPictureAsset {
    pub name: String,
    pub width_px: u16,
    pub height_px: u16,
    pub first_chunk: u16,
    pub chunk_count: u8,
}

#[derive(Debug, Clone)]
pub struct CompiledUiData {
    pub menu_commands: Vec<CompiledMenuCommand>,
    pub actors_db: Vec<CompiledActorDbEntry>,
    pub starting_party: Vec<CompiledPartyMemberInit>,
    pub items: Vec<CompiledItemSpec>,
    pub actor_mask_bytes_len: usize,
    pub class_mask_bytes_len: usize,
    pub terms: CompiledTerms,
    pub layout: CompiledUiLayout,
    pub diagnostics: Vec<UiCompileDiagnostic>,
    pub faces: Vec<CompiledFacePortrait>,
    pub shop_thumbs: Vec<CompiledShopThumb>,
    pub face_palette: MdPalette,
    pub menu_system_palette: MdPalette,
    pub title_graphic: Option<CompiledTitleGraphic>,
    pub pictures: Vec<CompiledPictureAsset>,
    pub picture_chunks: Vec<CompiledPictureChunk>,
    pub picture_tiles: Vec<[u8; 32]>,
    pub skill_descs: Vec<String>,
}

fn ptbr_ext_code(ch: char) -> Option<u8> {
    match ch {
        'á' => Some(0x80),
        'à' => Some(0x81),
        'â' => Some(0x82),
        'ã' => Some(0x83),
        'é' => Some(0x84),
        'ê' => Some(0x85),
        'í' => Some(0x86),
        'ó' => Some(0x87),
        'ô' => Some(0x88),
        'õ' => Some(0x89),
        'ú' => Some(0x8A),
        'ç' => Some(0x8B),
        'Á' => Some(0x8C),
        'À' => Some(0x8D),
        'Â' => Some(0x8E),
        'Ã' => Some(0x8F),
        'É' => Some(0x90),
        'Ê' => Some(0x91),
        'Í' => Some(0x92),
        'Ó' => Some(0x93),
        'Ô' => Some(0x94),
        'Õ' => Some(0x95),
        'Ú' => Some(0x96),
        'Ç' => Some(0x97),
        _ => None,
    }
}

/// Sanitizes an RM2K3 string into printable ASCII + 24 PT-BR accented glyphs (`0x80..0x97`)
/// supported by the Mega Drive 8x8 bitmap font. Falls back to `default` if empty.
pub fn sanitize_md_ascii(raw: &str, max_len: usize, default: &str) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    for ch in raw.chars() {
        if ((ch.is_ascii_graphic() || ch == ' ') && ch != '"' && ch != '\\')
            || ptbr_ext_code(ch).is_some()
        {
            out.push(ch);
            count += 1;
        }
        if count >= max_len {
            break;
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        default.chars().take(max_len).collect()
    } else {
        trimmed.to_owned()
    }
}

fn c_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_graphic() || ch == ' ' {
            if ch == '"' || ch == '\\' {
                out.push(' ');
            } else {
                out.push(ch);
            }
        } else if let Some(code) = ptbr_ext_code(ch) {
            let _ = write!(out, "\\{:03o}", code);
        }
    }
    out
}

/// 8x8 1bpp bitmaps for the 24 PT-BR accented glyphs (`0x80..0x97`), emitted as 4bpp MD tiles.
const PTBR_EXT_GLYPHS_8X8: [[u8; 8]; 24] = [
    [0x0C, 0x18, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E], // 0x80 á
    [0x30, 0x18, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E], // 0x81 à
    [0x18, 0x24, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E], // 0x82 â
    [0x34, 0x2C, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E], // 0x83 ã
    [0x0C, 0x18, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C], // 0x84 é
    [0x18, 0x24, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C], // 0x85 ê
    [0x0C, 0x18, 0x00, 0x18, 0x18, 0x18, 0x18, 0x3C], // 0x86 í
    [0x0C, 0x18, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C], // 0x87 ó
    [0x18, 0x24, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C], // 0x88 ô
    [0x34, 0x2C, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C], // 0x89 õ
    [0x0C, 0x18, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E], // 0x8A ú
    [0x00, 0x3C, 0x66, 0x60, 0x66, 0x3C, 0x18, 0x30], // 0x8B ç
    [0x0C, 0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66], // 0x8C Á
    [0x30, 0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66], // 0x8D À
    [0x18, 0x24, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66], // 0x8E Â
    [0x34, 0x2C, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66], // 0x8F Ã
    [0x0C, 0x18, 0x7E, 0x60, 0x78, 0x60, 0x60, 0x7E], // 0x90 É
    [0x18, 0x24, 0x7E, 0x60, 0x78, 0x60, 0x60, 0x7E], // 0x91 Ê
    [0x0C, 0x18, 0x3C, 0x18, 0x18, 0x18, 0x18, 0x3C], // 0x92 Í
    [0x0C, 0x18, 0x3C, 0x66, 0x66, 0x66, 0x66, 0x3C], // 0x93 Ó
    [0x18, 0x24, 0x3C, 0x66, 0x66, 0x66, 0x66, 0x3C], // 0x94 Ô
    [0x34, 0x2C, 0x3C, 0x66, 0x66, 0x66, 0x66, 0x3C], // 0x95 Õ
    [0x0C, 0x18, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C], // 0x96 Ú
    [0x3C, 0x66, 0x60, 0x60, 0x66, 0x3C, 0x18, 0x30], // 0x97 Ç
];

fn compile_event_pictures(
    ir: &IrDocument,
    resolver: Option<&ResourceResolver>,
    menu_pal: &MdPalette,
) -> (
    Vec<CompiledPictureAsset>,
    Vec<CompiledPictureChunk>,
    Vec<[u8; 32]>,
) {
    let mut pic_names: Vec<String> = Vec::new();
    for map in &ir.maps {
        for ev in &map.events {
            for page in &ev.pages {
                for cmd in &page.commands {
                    if let IrEventCommand::ShowPicture { name, .. } = cmd
                        && !name.is_empty()
                        && !pic_names.contains(name)
                    {
                        pic_names.push(name.clone());
                    }
                }
            }
        }
    }
    if pic_names.is_empty() {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let Some(res) = resolver else {
        return (Vec::new(), Vec::new(), Vec::new());
    };
    let mut assets = Vec::new();
    let mut chunks = Vec::new();
    let mut tiles: Vec<[u8; 32]> = Vec::new();

    for name in pic_names.into_iter().take(16) {
        let Ok(decoded) = res.load_indexed_image(AssetCategory::Picture, &name) else {
            continue;
        };
        let w_tiles = (decoded.width.div_ceil(8)).clamp(1, 12);
        let h_tiles = (decoded.height.div_ceil(8)).clamp(1, 8);
        let first_chunk = chunks.len() as u16;
        let mut cy = 0usize;
        while cy < h_tiles {
            let ch_h = (h_tiles - cy).min(4);
            let mut cx = 0usize;
            while cx < w_tiles {
                let ch_w = (w_tiles - cx).min(4);
                let tile_offset = tiles.len() as u16;
                for tx in 0..ch_w {
                    for ty in 0..ch_h {
                        let mut tile = [0u8; 32];
                        for py in 0..8usize {
                            for px in 0..8usize {
                                let sx = (cx + tx) * 8 + px;
                                let sy = (cy + ty) * 8 + py;
                                let idx = if sx < decoded.width && sy < decoded.height {
                                    let p_idx = decoded.indices[sy * decoded.width + sx] as usize;
                                    if p_idx == 0 {
                                        0u8
                                    } else {
                                        let rgb = decoded
                                            .palette_rgb
                                            .get(p_idx)
                                            .copied()
                                            .unwrap_or([0, 0, 0]);
                                        let (r, g, b) =
                                            (rgb[0] as i32, rgb[1] as i32, rgb[2] as i32);
                                        let mut best_i = 1u8;
                                        let mut best_d = i32::MAX;
                                        for (pi, &c) in menu_pal.colors.iter().enumerate().skip(1) {
                                            let pr = (((c >> 1) & 7) * 36) as i32;
                                            let pg = (((c >> 5) & 7) * 36) as i32;
                                            let pb = (((c >> 9) & 7) * 36) as i32;
                                            let d =
                                                (r - pr).pow(2) + (g - pg).pow(2) + (b - pb).pow(2);
                                            if d < best_d {
                                                best_d = d;
                                                best_i = pi as u8;
                                            }
                                        }
                                        best_i
                                    }
                                } else {
                                    0u8
                                };
                                let byte_i = py * 4 + (px / 2);
                                if px % 2 == 0 {
                                    tile[byte_i] |= idx << 4;
                                } else {
                                    tile[byte_i] |= idx & 0x0F;
                                }
                            }
                        }
                        tiles.push(tile);
                    }
                }
                chunks.push(CompiledPictureChunk {
                    x_px: (cx * 8) as i16,
                    y_px: (cy * 8) as i16,
                    width_tiles: ch_w as u8,
                    height_tiles: ch_h as u8,
                    tile_offset,
                });
                cx += ch_w;
            }
            cy += ch_h;
        }
        let chunk_count = (chunks.len() as u16 - first_chunk) as u8;
        assets.push(CompiledPictureAsset {
            name,
            width_px: (w_tiles * 8) as u16,
            height_px: (h_tiles * 8) as u16,
            first_chunk,
            chunk_count,
        });
    }

    (assets, chunks, tiles)
}

fn ir_item_kind_code(kind: IrItemKind) -> u8 {
    match kind {
        IrItemKind::Common => 0,
        IrItemKind::Weapon => 1,
        IrItemKind::Shield => 2,
        IrItemKind::Armor => 3,
        IrItemKind::Helmet => 4,
        IrItemKind::Accessory => 5,
        IrItemKind::Medicine => 6,
        IrItemKind::Book => 7,
        IrItemKind::Material => 8,
        IrItemKind::Special => 9,
        IrItemKind::Switch => 10,
        IrItemKind::Unknown => 0,
    }
}

/// Packs an unbounded RM2K3 boolean bitset (`actor_set` or `class_set`) into `byte_len` bytes.
/// IMPORTANT: An empty `bits` slice means "unrestricted" (`has_mask = false`).
/// A non-empty slice where every entry is `false` means "nobody can equip" (`has_mask = true`,
/// all zero bytes) — never silently broadened!
fn pack_bool_bitset(bits: &[bool], byte_len: usize) -> (bool, Vec<u8>) {
    let mut out = vec![0u8; byte_len.max(1)];
    if bits.is_empty() {
        return (false, out);
    }
    for (i, &b) in bits.iter().enumerate() {
        let byte_idx = i / 8;
        if b && byte_idx < out.len() {
            out[byte_idx] |= 1u8 << (i % 8);
        }
    }
    (true, out)
}

/// Checks whether `actor` (with optional `actor_class`) can legally equip `item` into `slot_pos`
/// (0=Weapon, 1=Shield or 2nd Weapon when `two_weapon`, 2=Armor, 3=Helmet, 4=Accessory).
fn can_actor_equip_slot(
    actor: &IrActor,
    actor_class: Option<&IrClass>,
    item: &IrItem,
    slot_pos: usize,
    two_weapon: bool,
) -> bool {
    let expected_kind = match slot_pos {
        0 => IrItemKind::Weapon,
        1 => {
            if two_weapon {
                IrItemKind::Weapon
            } else {
                IrItemKind::Shield
            }
        }
        2 => IrItemKind::Armor,
        3 => IrItemKind::Helmet,
        4 => IrItemKind::Accessory,
        _ => return false,
    };
    if item.kind != expected_kind {
        return false;
    }
    if !item.actor_set.is_empty() {
        let idx = actor.id.saturating_sub(1) as usize;
        if !item.actor_set.get(idx).copied().unwrap_or(false) {
            return false;
        }
    }
    if let Some(cls) = actor_class
        && cls.id > 0
        && !item.class_set.is_empty()
    {
        let idx = cls.id.saturating_sub(1) as usize;
        if !item.class_set.get(idx).copied().unwrap_or(false) {
            return false;
        }
    }
    true
}

fn extract_face_48x48_rgb(img: &DecodedAssetImage, face_index: u8) -> Vec<[u8; 3]> {
    let col = (face_index as usize) % 4;
    let row = (face_index as usize) / 4;
    let ox = col * 48;
    let oy = row * 48;
    let mut rgb = Vec::with_capacity(48 * 48);
    for dy in 0..48 {
        for dx in 0..48 {
            let sx = ox + dx;
            let sy = oy + dy;
            let color = if sx < img.width && sy < img.height {
                let idx = img.indices[sy * img.width + sx] as usize;
                img.palette_rgb.get(idx).copied().unwrap_or([0, 0, 0])
            } else {
                [0, 0, 0]
            };
            rgb.push(color);
        }
    }
    rgb
}

fn encode_linear_48x48_tiles(remapped: &[u8]) -> Vec<[u8; 32]> {
    let mut tiles = Vec::with_capacity(MD08_FACE_TILES_PER_PORTRAIT);
    for ty in 0..6 {
        for tx in 0..6 {
            let mut tile = [0u8; 32];
            for py in 0..8 {
                for px in 0..4 {
                    let y = ty * 8 + py;
                    let x0 = tx * 8 + px * 2;
                    let c0 = (remapped[y * 48 + x0] & 0x0F).max(1);
                    let c1 = (remapped[y * 48 + x0 + 1] & 0x0F).max(1);
                    tile[py * 4 + px] = (c0 << 4) | c1;
                }
            }
            tiles.push(tile);
        }
    }
    tiles
}

/// Extracts the RM2K3 standing front-facing 24x32 CharSet frame (dir=Down(2), pattern=Center(1))
/// preserving index 0 transparency as `None`.
fn extract_charset_front_24x32_rgba(
    img: &DecodedAssetImage,
    char_index: u8,
) -> Vec<Option<[u8; 3]>> {
    let cell_col = (char_index as usize) % 4;
    let cell_row = (char_index as usize) / 4;
    let ox = cell_col * 72 + 24; // pattern 1 (center)
    let oy = cell_row * 128 + 64; // direction 2 (down/front)
    let mut out = Vec::with_capacity(24 * 32);
    for y in 0..32usize {
        for x in 0..24usize {
            let sx = ox + x;
            let sy = oy + y;
            let px = if sx < img.width && sy < img.height {
                let idx = img.indices[sy * img.width + sx] as usize;
                if idx == 0 {
                    None
                } else {
                    Some(img.palette_rgb.get(idx).copied().unwrap_or([0, 0, 0]))
                }
            } else {
                None
            };
            out.push(px);
        }
    }
    out
}

/// Encodes 24x32 remapped indices into 12 column-major 8x8 tiles matching MD `SPRITE_SIZE(3, 4)`.
fn encode_sprite_3x4_tiles(remapped: &[u8]) -> Vec<[u8; 32]> {
    let mut tiles = Vec::with_capacity(MD08_SHOP_THUMB_TILES);
    for tx in 0..3usize {
        for ty in 0..4usize {
            let mut tile = [0u8; 32];
            for py in 0..8usize {
                for px in 0..4usize {
                    let y = ty * 8 + py;
                    let x0 = tx * 8 + px * 2;
                    let c0 = remapped[y * 24 + x0] & 0x0F;
                    let c1 = remapped[y * 24 + x0 + 1] & 0x0F;
                    tile[py * 4 + px] = (c0 << 4) | c1;
                }
            }
            tiles.push(tile);
        }
    }
    tiles
}

fn tile_from_indices(indices: &[u8], width: usize, ox: usize, oy: usize) -> [u8; 32] {
    let mut tile = [0u8; 32];
    for py in 0..8 {
        for px in 0..4 {
            let y = oy + py;
            let x0 = ox + px * 2;
            let c0 = indices[y * width + x0] & 0x0F;
            let c1 = indices[y * width + x0 + 1] & 0x0F;
            tile[py * 4 + px] = (c0 << 4) | c1;
        }
    }
    tile
}

fn compile_title_graphic(
    ir: &IrDocument,
    resolver: Option<&ResourceResolver>,
) -> Option<CompiledTitleGraphic> {
    let res = resolver?;
    let title_name = ir
        .system
        .as_ref()
        .map(|s| s.title_name.as_str())
        .filter(|s| !s.trim().is_empty())?;
    let img = res
        .load_indexed_image(AssetCategory::Title, title_name)
        .ok()?;
    let (palette, q_indices) = quantize_to_md_palette15(&img.palette_rgb, &img.indices);

    // Center-crop / nearest-sample 320x240 -> 320x224 so full-screen title fits NTSC Mega Drive.
    let mut scaled = vec![0u8; MD08_TITLE_WIDTH * MD08_TITLE_HEIGHT];
    let y_off = img.height.saturating_sub(MD08_TITLE_HEIGHT) / 2;
    for dy in 0..MD08_TITLE_HEIGHT {
        let sy = if img.height >= MD08_TITLE_HEIGHT {
            (y_off + dy).min(img.height - 1)
        } else {
            (dy * img.height) / MD08_TITLE_HEIGHT
        };
        for dx in 0..MD08_TITLE_WIDTH {
            let sx = if img.width == MD08_TITLE_WIDTH {
                dx
            } else {
                (dx * img.width) / MD08_TITLE_WIDTH
            };
            scaled[dy * MD08_TITLE_WIDTH + dx] = q_indices[sy * img.width + sx];
        }
    }

    let mut raw_tiles = vec![(Tile8x8 { bytes: [0u8; 32] }, 0u8)];
    let mut raw_indices = Vec::with_capacity(MD08_TITLE_TILES_W * MD08_TITLE_TILES_H);
    for ty in 0..MD08_TITLE_TILES_H {
        for tx in 0..MD08_TITLE_TILES_W {
            let bytes = tile_from_indices(&scaled, MD08_TITLE_WIDTH, tx * 8, ty * 8);
            raw_indices.push(raw_tiles.len());
            raw_tiles.push((Tile8x8 { bytes }, 0u8));
        }
    }
    let dedup = deduplicate_tiles_with_flips(&raw_tiles);
    // Keep within safe Mega Drive VRAM budget (title scene uses only title + UI tiles + font).
    if dedup.unique_tiles.len() > 1180 {
        return None;
    }
    let tiles: Vec<[u8; 32]> = dedup.unique_tiles.iter().map(|t| t.bytes).collect();
    let tilemap: Vec<u16> = raw_indices
        .iter()
        .map(|&raw_id| {
            let m = &dedup.tile_refs[raw_id];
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

    Some(CompiledTitleGraphic {
        palette,
        tiles,
        tilemap,
    })
}

pub fn compile_ui_data_from_ir(
    ir: &IrDocument,
    resolver: Option<&ResourceResolver>,
    menu_system_palette: Option<&MdPalette>,
) -> CompiledUiData {
    let terms_ir = ir.terms.as_ref();
    let t_or = |opt: Option<&str>, max_len: usize, fallback: &str| -> String {
        match opt {
            Some(s) => sanitize_md_ascii(s, max_len, fallback),
            None => fallback.to_owned(),
        }
    };

    let terms = CompiledTerms {
        gold: t_or(terms_ir.map(|t| t.gold.as_str()), 8, "G"),
        status: t_or(terms_ir.map(|t| t.status.as_str()), 10, "Status"),
        normal_status: t_or(terms_ir.map(|t| t.normal_status.as_str()), 10, "Normal"),
        new_game: t_or(terms_ir.map(|t| t.new_game.as_str()), 14, "New Game"),
        load_game: t_or(terms_ir.map(|t| t.load_game.as_str()), 14, "Continue"),
        exit_game: t_or(terms_ir.map(|t| t.exit_game.as_str()), 14, "Shut Down"),
        save_msg: t_or(
            terms_ir.map(|t| t.save_game_message.as_str()),
            32,
            "Save to which file?",
        ),
        load_msg: t_or(
            terms_ir.map(|t| t.load_game_message.as_str()),
            32,
            "Load which file?",
        ),
        file_label: t_or(terms_ir.map(|t| t.file.as_str()), 10, "File"),
        yes_label: t_or(terms_ir.map(|t| t.yes.as_str()), 8, "Yes"),
        no_label: t_or(terms_ir.map(|t| t.no.as_str()), 8, "No"),
        row_label: t_or(terms_ir.map(|t| t.row.as_str()), 10, "Row"),
        order_label: t_or(terms_ir.map(|t| t.order.as_str()), 10, "Formation"),
        wait_on_label: t_or(terms_ir.map(|t| t.wait_on.as_str()), 10, "Wait ON"),
        wait_off_label: t_or(terms_ir.map(|t| t.wait_off.as_str()), 10, "Wait OFF"),
        shop_greeting: t_or(terms_ir.map(|t| t.shop_greeting.as_str()), 34, "Welcome!"),
        shop_buy: t_or(terms_ir.map(|t| t.shop_buy.as_str()), 10, "Buy"),
        shop_sell: t_or(terms_ir.map(|t| t.shop_sell.as_str()), 10, "Sell"),
        shop_leave: t_or(terms_ir.map(|t| t.shop_leave.as_str()), 10, "Leave"),
        shop_buy_select: t_or(
            terms_ir.map(|t| t.shop_buy_select.as_str()),
            34,
            "What will you be buying?",
        ),
        shop_sell_select: t_or(
            terms_ir.map(|t| t.shop_sell_select.as_str()),
            34,
            "What will you be selling?",
        ),
        owned_label: t_or(terms_ir.map(|t| t.possessed_items.as_str()), 8, "Owned"),
        equipped_label: t_or(terms_ir.map(|t| t.equipped_items.as_str()), 8, "Equipped"),
        level_label: t_or(terms_ir.map(|t| t.level.as_str()), 8, "Level"),
        inn_greeting_1: t_or(terms_ir.map(|t| t.inn_greeting_1.as_str()), 24, "Rest for"),
        inn_greeting_2: t_or(
            terms_ir.map(|t| t.inn_greeting_2.as_str()),
            16,
            "for one night?",
        ),
        inn_accept: t_or(terms_ir.map(|t| t.inn_accept.as_str()), 10, "Stay"),
        inn_cancel: t_or(terms_ir.map(|t| t.inn_cancel.as_str()), 10, "Leave"),
        slot_labels: [
            t_or(terms_ir.map(|t| t.weapon.as_str()), 8, "Weapon"),
            t_or(terms_ir.map(|t| t.shield.as_str()), 8, "Shield"),
            t_or(terms_ir.map(|t| t.armor.as_str()), 8, "Armor"),
            t_or(terms_ir.map(|t| t.helmet.as_str()), 8, "Helmet"),
            t_or(terms_ir.map(|t| t.accessory.as_str()), 8, "Accessory"),
        ],
        stat_labels: [
            t_or(terms_ir.map(|t| t.attack.as_str()), 6, "ATK"),
            t_or(terms_ir.map(|t| t.defense.as_str()), 6, "DEF"),
            t_or(terms_ir.map(|t| t.spirit.as_str()), 6, "INT"),
            t_or(terms_ir.map(|t| t.agility.as_str()), 6, "AGI"),
        ],
        battle_cmds: [
            t_or(terms_ir.map(|t| t.command_attack.as_str()), 9, "Attack"),
            t_or(terms_ir.map(|t| t.command_skill.as_str()), 9, "Skill"),
            t_or(terms_ir.map(|t| t.command_item.as_str()), 9, "Item"),
            t_or(terms_ir.map(|t| t.command_defend.as_str()), 9, "Defend"),
        ],
        global_battle_cmds: [
            t_or(terms_ir.map(|t| t.battle_fight.as_str()), 9, "Fight"),
            t_or(terms_ir.map(|t| t.battle_auto.as_str()), 9, "Auto"),
            t_or(terms_ir.map(|t| t.battle_escape.as_str()), 9, "Escape"),
        ],
        hp_short: t_or(terms_ir.map(|t| t.hp_short.as_str()), 4, "HP"),
        sp_short: t_or(terms_ir.map(|t| t.sp_short.as_str()), 4, "MP"),
    };

    // 1. Menu commands directly from RM2K3 system.menu_commands (distinguishing absent vs empty)
    let mut diagnostics: Vec<UiCompileDiagnostic> = Vec::new();
    let raw_cmds: Vec<u16> = match &ir.system {
        Some(sys) => {
            if sys.menu_commands.is_empty() {
                diagnostics.push(UiCompileDiagnostic {
                    code: "empty_menu_commands".to_owned(),
                    resource: "system.menu_commands".to_owned(),
                    found: 0,
                    supported: MD08_MAX_MENU_COMMANDS - 1,
                    message:
                        "Project explicitly defines 0 menu commands; only To Title will be shown."
                            .to_owned(),
                });
            }
            sys.menu_commands.clone()
        }
        None => vec![1, 2, 3, 4, 5],
    };
    if raw_cmds.len() + 1 > MD08_MAX_MENU_COMMANDS {
        diagnostics.push(UiCompileDiagnostic {
            code: "menu_commands_truncated".to_owned(),
            resource: "system.menu_commands".to_owned(),
            found: raw_cmds.len() + 1,
            supported: MD08_MAX_MENU_COMMANDS,
            message: format!(
                "Project defines {} menu commands (+ To Title), capped at {} for Mega Drive UI.",
                raw_cmds.len(),
                MD08_MAX_MENU_COMMANDS
            ),
        });
    }
    let mut menu_commands = Vec::new();
    for code in raw_cmds {
        if menu_commands.len() + 1 >= MD08_MAX_MENU_COMMANDS {
            break;
        }
        let cmd = match code {
            1 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Item,
                label: t_or(terms_ir.map(|t| t.command_item.as_str()), 10, "Items"),
            }),
            2 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Skill,
                label: t_or(terms_ir.map(|t| t.command_skill.as_str()), 10, "Skills"),
            }),
            3 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Equip,
                label: t_or(terms_ir.map(|t| t.menu_equipment.as_str()), 10, "Equipment"),
            }),
            4 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Save,
                label: t_or(terms_ir.map(|t| t.menu_save.as_str()), 10, "Save"),
            }),
            5 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Status,
                label: t_or(terms_ir.map(|t| t.status.as_str()), 10, "Status"),
            }),
            6 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Row,
                label: terms.row_label.clone(),
            }),
            7 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Order,
                label: terms.order_label.clone(),
            }),
            8 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Wait,
                label: terms.wait_on_label.clone(),
            }),
            other => {
                diagnostics.push(UiCompileDiagnostic {
                    code: "unknown_menu_command".to_owned(),
                    resource: "system.menu_commands".to_owned(),
                    found: other as usize,
                    supported: 8,
                    message: format!("Unknown RM2K3 menu command code {other} ignored."),
                });
                None
            }
        };
        if let Some(c) = cmd {
            menu_commands.push(c);
        }
    }
    menu_commands.push(CompiledMenuCommand {
        kind: MdMenuCmdKind::Quit,
        label: t_or(terms_ir.map(|t| t.menu_quit.as_str()), 10, "To Title"),
    });

    // 2. Real items from LDB with unbounded actor/class bitsets + explicit truncation diagnostic
    if ir.items.len() > MD08_MAX_ITEMS {
        diagnostics.push(UiCompileDiagnostic {
            code: "item_catalog_truncated".to_owned(),
            resource: "ldb.items".to_owned(),
            found: ir.items.len(),
            supported: MD08_MAX_ITEMS,
            message: format!(
                "LDB contains {} items; Mega Drive runtime inventory table supports {} items.",
                ir.items.len(),
                MD08_MAX_ITEMS
            ),
        });
    }
    let max_actor_id = ir.actors.iter().map(|a| a.id as usize).max().unwrap_or(1);
    let max_class_id = ir.classes.iter().map(|c| c.id as usize).max().unwrap_or(1);
    let actor_mask_bytes_len = max_actor_id.div_ceil(8).max(1);
    let class_mask_bytes_len = max_class_id.div_ceil(8).max(1);

    let mut sorted_items = ir.items.clone();
    sorted_items.sort_by_key(|it| it.id);
    let items_by_id: BTreeMap<u32, &IrItem> = ir.items.iter().map(|i| (i.id, i)).collect();
    let mut item_id_to_idx: BTreeMap<u32, u8> = BTreeMap::new();
    let mut items = Vec::new();
    for it in sorted_items.into_iter().take(MD08_MAX_ITEMS) {
        let idx = items.len() as u8;
        item_id_to_idx.insert(it.id, idx);
        let eq = it.equipment_stats.as_ref();
        let hp_restore = it
            .recover_hp
            .unwrap_or(0)
            .max(if it.recover_hp_rate.unwrap_or(0) > 0 {
                it.recover_hp_rate.unwrap_or(0) * 5
            } else {
                0
            })
            .clamp(0, u16::MAX as i32) as u16;
        let mp_restore = it
            .recover_sp
            .unwrap_or(0)
            .max(if it.recover_sp_rate.unwrap_or(0) > 0 {
                it.recover_sp_rate.unwrap_or(0)
            } else {
                0
            })
            .clamp(0, u16::MAX as i32) as u16;
        let cures_poison =
            it.kind == IrItemKind::Medicine && it.state_set.get(1).copied().unwrap_or(false);
        let (has_actor_mask, actor_mask_bytes) =
            pack_bool_bitset(&it.actor_set, actor_mask_bytes_len);
        let (has_class_mask, class_mask_bytes) =
            pack_bool_bitset(&it.class_set, class_mask_bytes_len);
        items.push(CompiledItemSpec {
            id: it.id,
            name: sanitize_md_ascii(&it.name, 18, &format!("Item{}", it.id)),
            description: sanitize_md_ascii(it.description.as_deref().unwrap_or(""), 34, ""),
            kind: ir_item_kind_code(it.kind),
            price: it.price.unwrap_or(0).clamp(0, u16::MAX as i32) as u16,
            hp_restore,
            mp_restore,
            cures_poison,
            atk_bonus: eq.map_or(0, |e| e.atk.clamp(i16::MIN as i32, i16::MAX as i32) as i16),
            def_bonus: eq.map_or(0, |e| e.def.clamp(i16::MIN as i32, i16::MAX as i32) as i16),
            spi_bonus: eq.map_or(0, |e| e.spi.clamp(i16::MIN as i32, i16::MAX as i32) as i16),
            agi_bonus: eq.map_or(0, |e| e.agi.clamp(i16::MIN as i32, i16::MAX as i32) as i16),
            occasion_field: it.occasion_field.unwrap_or(it.kind == IrItemKind::Medicine),
            occasion_battle: it
                .occasion_battle
                .unwrap_or(it.kind == IrItemKind::Medicine),
            has_actor_mask,
            has_class_mask,
            actor_mask_bytes,
            class_mask_bytes,
        });
    }

    // 3. Full Actor Catalog + Unbounded (face_name, face_index) FaceSet registry
    let mut sorted_actors = ir.actors.clone();
    sorted_actors.sort_by_key(|a| a.id);
    let classes_by_id: BTreeMap<u32, &IrClass> = ir.classes.iter().map(|c| (c.id, c)).collect();

    let mut face_requests: Vec<(String, u8)> = Vec::new();
    let mut face_slot_map: BTreeMap<(String, u8), u8> = BTreeMap::new();
    let mut register_face = |name: &str, idx: u8| -> u8 {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return 0xFF;
        }
        let key = (trimmed.to_owned(), idx);
        if let Some(&slot) = face_slot_map.get(&key) {
            return slot;
        }
        if face_requests.len() >= 254 {
            return 0xFF;
        }
        let slot = face_requests.len() as u8;
        face_requests.push(key.clone());
        face_slot_map.insert(key, slot);
        slot
    };

    let mut char_thumb_requests: Vec<(String, u8)> = Vec::new();
    let mut char_thumb_map: BTreeMap<(String, u8), u8> = BTreeMap::new();
    let mut register_char_thumb = |name: &str, idx: u8| -> u8 {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return 0xFF;
        }
        let key = (trimmed.to_owned(), idx);
        if let Some(&slot) = char_thumb_map.get(&key) {
            return slot;
        }
        if char_thumb_requests.len() >= 64 {
            return 0xFF;
        }
        let slot = char_thumb_requests.len() as u8;
        char_thumb_requests.push(key.clone());
        char_thumb_map.insert(key, slot);
        slot
    };

    // First register starting party faces so slots 0..3 match active party order deterministically.
    let party_ids: Vec<u32> = if let Some(sys) = &ir.system {
        if !sys.party.is_empty() {
            sys.party.iter().copied().take(4).collect()
        } else {
            ir.source
                .starting_party_actor_ids
                .iter()
                .copied()
                .take(4)
                .collect()
        }
    } else {
        ir.source
            .starting_party_actor_ids
            .iter()
            .copied()
            .take(4)
            .collect()
    };

    for &pid in &party_ids {
        if let Some(actor) = sorted_actors.iter().find(|a| a.id == pid)
            && let Some(fname) = &actor.face
        {
            let fidx = actor.face_index.unwrap_or(0).clamp(0, 15) as u8;
            let _ = register_face(fname, fidx);
        }
    }

    // Register all other actors and all ChangeFaceGraphic commands across maps and common events.
    let mut actors_db = Vec::with_capacity(sorted_actors.len());
    for (spec_idx, actor) in sorted_actors.iter().enumerate() {
        let face_slot = match (&actor.face, actor.face_index) {
            (Some(fname), Some(fidx)) => register_face(fname, fidx.clamp(0, 15) as u8),
            (Some(fname), None) => register_face(fname, 0),
            _ => 0xFF,
        };
        let char_thumb_slot = match (&actor.character, actor.character_index) {
            (Some(cname), Some(cidx)) => register_char_thumb(cname, cidx.clamp(0, 7) as u8),
            (Some(cname), None) => register_char_thumb(cname, 0),
            _ => 0xFF,
        };
        let class_id = actor.class_id.unwrap_or(0);
        let actor_class = classes_by_id.get(&class_id).copied();
        let class_name = actor_class
            .map(|c| sanitize_md_ascii(&c.name, 12, "Hero"))
            .unwrap_or_else(|| "Hero".to_owned());
        let two_weapon = actor.two_weapon || actor_class.is_some_and(|c| c.two_weapon);
        let init_lv = actor.initial_level.unwrap_or(1).clamp(1, 99);
        let base_stats = actor
            .parameters
            .as_ref()
            .and_then(|p| p.stats_at_level(init_lv))
            .or_else(|| {
                actor_class
                    .and_then(|c| c.parameters.as_ref())
                    .and_then(|p| p.stats_at_level(init_lv))
            })
            .unwrap_or([120, 30, 18, 14, 16, 22]);

        let exp_base = actor
            .exp_base
            .or_else(|| actor_class.and_then(|c| c.exp_base))
            .unwrap_or(300);
        let exp_inflation = actor
            .exp_inflation
            .or_else(|| actor_class.and_then(|c| c.exp_inflation))
            .unwrap_or(300);
        let exp_correction = actor
            .exp_correction
            .or_else(|| actor_class.and_then(|c| c.exp_correction))
            .unwrap_or(0);

        let eq = actor.initial_equipment.as_ref();
        let raw_eq = [
            eq.and_then(|e| e.weapon_id),
            eq.and_then(|e| e.shield_id),
            eq.and_then(|e| e.armor_id),
            eq.and_then(|e| e.helmet_id),
            eq.and_then(|e| e.accessory_id),
        ];
        let mut initial_equip_item_idx = [0xFFu8; 5];
        for (slot_pos, opt_id) in raw_eq.into_iter().enumerate() {
            if let Some(iid) = opt_id.filter(|&id| id > 0)
                && let Some(item) = items_by_id.get(&iid)
                && can_actor_equip_slot(actor, actor_class, item, slot_pos, two_weapon)
                && let Some(&idx) = item_id_to_idx.get(&iid)
            {
                initial_equip_item_idx[slot_pos] = idx;
            }
        }

        actors_db.push(CompiledActorDbEntry {
            actor_id: actor.id,
            actor_spec_index: spec_idx as u16,
            name: sanitize_md_ascii(&actor.name, 14, &format!("Actor{}", actor.id)),
            title: sanitize_md_ascii(actor.title.as_deref().unwrap_or(""), 14, ""),
            class_id,
            class_name,
            two_weapon,
            initial_level: init_lv as u16,
            exp_base,
            exp_inflation,
            exp_correction,
            face_slot,
            char_thumb_slot,
            base_hp: base_stats[0].clamp(1, 9999) as u16,
            base_mp: base_stats[1].clamp(0, 9999) as u16,
            base_atk: base_stats[2].clamp(1, 999) as u16,
            base_def: base_stats[3].clamp(1, 999) as u16,
            base_spi: base_stats[4].clamp(1, 999) as u16,
            base_agi: base_stats[5].clamp(1, 999) as u16,
            initial_equip_item_idx,
        });
    }

    // Collect ChangeFaceGraphic faces from all maps and common events.
    for map in &ir.maps {
        for ev in &map.events {
            for page in &ev.pages {
                for cmd in &page.commands {
                    if let IrEventCommand::ChangeFaceGraphic {
                        face_name,
                        face_index,
                        ..
                    } = cmd
                    {
                        let _ = register_face(face_name, *face_index);
                    }
                }
            }
        }
    }
    for ce in &ir.common_events {
        for cmd in &ce.commands {
            if let IrEventCommand::ChangeFaceGraphic {
                face_name,
                face_index,
                ..
            } = cmd
            {
                let _ = register_face(face_name, *face_index);
            }
        }
    }

    let mut starting_party = Vec::new();
    for actor_id in party_ids {
        if let Some(db_entry) = actors_db.iter().find(|a| a.actor_id == actor_id) {
            starting_party.push(CompiledPartyMemberInit {
                actor_id: db_entry.actor_id,
                actor_spec_index: db_entry.actor_spec_index,
                class_id: db_entry.class_id,
                class_name: db_entry.class_name.clone(),
                initial_level: db_entry.initial_level,
                face_slot: db_entry.face_slot,
                initial_equip_item_idx: db_entry.initial_equip_item_idx,
            });
        }
    }
    if starting_party.is_empty()
        && let Some(first) = actors_db.first()
    {
        starting_party.push(CompiledPartyMemberInit {
            actor_id: first.actor_id,
            actor_spec_index: first.actor_spec_index,
            class_id: first.class_id,
            class_name: first.class_name.clone(),
            initial_level: first.initial_level,
            face_slot: first.face_slot,
            initial_equip_item_idx: first.initial_equip_item_idx,
        });
    }

    // 4. Decode and quantize all requested 48x48 FaceSets + 24x32 Shop CharSet thumbnails into PAL2
    let mut face_palette = MdPalette {
        colors: [0u16; 16],
        used_colors: 0,
    };
    let mut faces = Vec::new();
    let mut shop_thumbs = Vec::new();
    if let Some(res) = resolver
        && (!face_requests.is_empty() || !char_thumb_requests.is_empty())
    {
        let mut sheet_cache: BTreeMap<String, Option<DecodedAssetImage>> = BTreeMap::new();
        let mut raw_rgb_portraits: Vec<(String, u8, Vec<[u8; 3]>)> = Vec::new();
        for (fname, fidx) in &face_requests {
            let sheet = sheet_cache
                .entry(fname.clone())
                .or_insert_with(|| res.load_indexed_image(AssetCategory::FaceSet, fname).ok());
            if let Some(img) = sheet.as_ref() {
                raw_rgb_portraits.push((fname.clone(), *fidx, extract_face_48x48_rgb(img, *fidx)));
            }
        }
        let mut char_cache: BTreeMap<String, Option<DecodedAssetImage>> = BTreeMap::new();
        type RawThumbEntry = (String, u8, Vec<Option<[u8; 3]>>);
        let mut raw_rgb_thumbs: Vec<RawThumbEntry> = Vec::new();
        for (cname, cidx) in &char_thumb_requests {
            let sheet = char_cache
                .entry(cname.clone())
                .or_insert_with(|| res.load_indexed_image(AssetCategory::CharSet, cname).ok());
            if let Some(img) = sheet.as_ref() {
                raw_rgb_thumbs.push((
                    cname.clone(),
                    *cidx,
                    extract_charset_front_24x32_rgba(img, *cidx),
                ));
            }
        }
        if !raw_rgb_portraits.is_empty() || !raw_rgb_thumbs.is_empty() {
            let mut pal_map: BTreeMap<[u8; 3], u8> = BTreeMap::new();
            let mut pal_rgb: Vec<[u8; 3]> = vec![[0, 0, 0]];
            let mut combined_indices = Vec::with_capacity(
                raw_rgb_portraits.len() * 48 * 48 + raw_rgb_thumbs.len() * 24 * 32,
            );
            let mut intern_rgb = |rgb: [u8; 3]| -> u8 {
                if let Some(&existing) = pal_map.get(&rgb) {
                    existing
                } else if pal_rgb.len() < 256 {
                    let next = pal_rgb.len() as u8;
                    pal_rgb.push(rgb);
                    pal_map.insert(rgb, next);
                    next
                } else {
                    let mut best = 1u8;
                    let mut best_d = i32::MAX;
                    for (ci, c) in pal_rgb.iter().enumerate().skip(1) {
                        let dr = i32::from(c[0]) - i32::from(rgb[0]);
                        let dg = i32::from(c[1]) - i32::from(rgb[1]);
                        let db = i32::from(c[2]) - i32::from(rgb[2]);
                        let d = dr * dr + dg * dg + db * db;
                        if d < best_d {
                            best_d = d;
                            best = ci as u8;
                        }
                    }
                    best
                }
            };
            for (_, _, rgb_vec) in &raw_rgb_portraits {
                for &rgb in rgb_vec {
                    combined_indices.push(intern_rgb(rgb));
                }
            }
            for (_, _, rgba_vec) in &raw_rgb_thumbs {
                for &opt_rgb in rgba_vec {
                    if let Some(rgb) = opt_rgb {
                        combined_indices.push(intern_rgb(rgb));
                    } else {
                        combined_indices.push(0); // transparent index 0 preserved for CharSet sprites
                    }
                }
            }
            let (q_pal, q_indices) = quantize_to_md_palette15(&pal_rgb, &combined_indices);
            face_palette = q_pal;
            let face_total_px = raw_rgb_portraits.len() * 48 * 48;
            for (pi, (fname, fidx, _)) in raw_rgb_portraits.into_iter().enumerate() {
                let start = pi * 48 * 48;
                let end = start + 48 * 48;
                let tiles = encode_linear_48x48_tiles(&q_indices[start..end]);
                faces.push(CompiledFacePortrait {
                    face_name: fname,
                    face_index: fidx,
                    tiles,
                });
            }
            for (ti, (cname, cidx, _)) in raw_rgb_thumbs.into_iter().enumerate() {
                let start = face_total_px + ti * 24 * 32;
                let end = start + 24 * 32;
                let tiles = encode_sprite_3x4_tiles(&q_indices[start..end]);
                shop_thumbs.push(CompiledShopThumb {
                    charset_name: cname,
                    charset_index: cidx,
                    tiles,
                });
            }
        }
    }

    let menu_sys_pal = menu_system_palette.cloned().unwrap_or(MdPalette {
        colors: [0u16; 16],
        used_colors: 0,
    });
    let title_graphic = compile_title_graphic(ir, resolver);

    // 5. Compile data-driven UI window layout (zero fixed coordinates in runtime C!)
    let bg_tiled = ir.system.as_ref().is_some_and(|s| s.message_stretch == 1);
    let cmd_h = ((menu_commands.len() as u8)
        .saturating_mul(2)
        .saturating_add(3))
    .clamp(6, 22);
    let layout = CompiledUiLayout {
        bg_tiled,
        root_cmd_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 12,
            h: cmd_h,
        },
        root_gold_box: CompiledUiBox {
            x: 0,
            y: 22,
            w: 12,
            h: 6,
        },
        root_party_box: CompiledUiBox {
            x: 12,
            y: 0,
            w: 28,
            h: 28,
        },
        root_cmd_row_step: 2,
        root_face_x: 14,
        root_face_back_x: 15,
        root_text_x: 21,
        item_desc_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 40,
            h: 4,
        },
        item_list_box: CompiledUiBox {
            x: 0,
            y: 4,
            w: 40,
            h: 24,
        },
        item_cols: 2,
        item_rows_per_page: 10,
        skill_header_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 40,
            h: 4,
        },
        skill_list_box: CompiledUiBox {
            x: 0,
            y: 4,
            w: 40,
            h: 24,
        },
        skill_rows_per_page: 10,
        equip_desc_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 40,
            h: 4,
        },
        equip_stats_box: CompiledUiBox {
            x: 0,
            y: 4,
            w: 15,
            h: 12,
        },
        equip_slots_box: CompiledUiBox {
            x: 15,
            y: 4,
            w: 25,
            h: 12,
        },
        equip_pick_box: CompiledUiBox {
            x: 0,
            y: 16,
            w: 40,
            h: 12,
        },
        status_left_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 15,
            h: 22,
        },
        status_gold_box: CompiledUiBox {
            x: 0,
            y: 22,
            w: 15,
            h: 6,
        },
        status_top_box: CompiledUiBox {
            x: 15,
            y: 0,
            w: 25,
            h: 9,
        },
        status_stats_box: CompiledUiBox {
            x: 15,
            y: 9,
            w: 25,
            h: 8,
        },
        status_equip_box: CompiledUiBox {
            x: 15,
            y: 17,
            w: 25,
            h: 11,
        },
        save_header_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 40,
            h: 3,
        },
        save_slot_h: 8,
        save_face_x: 14,
        save_face_step: 6,
        shop_header_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 40,
            h: 4,
        },
        shop_cmd_box: CompiledUiBox {
            x: 0,
            y: 4,
            w: 16,
            h: 16,
        },
        shop_gold_box: CompiledUiBox {
            x: 16,
            y: 4,
            w: 24,
            h: 16,
        },
        shop_desc_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 40,
            h: 3,
        },
        shop_list_box: CompiledUiBox {
            x: 0,
            y: 3,
            w: 24,
            h: 17,
        },
        shop_party_box: CompiledUiBox {
            x: 24,
            y: 3,
            w: 16,
            h: 7,
        },
        shop_owned_box: CompiledUiBox {
            x: 24,
            y: 10,
            w: 16,
            h: 6,
        },
        shop_buy_gold_box: CompiledUiBox {
            x: 24,
            y: 16,
            w: 16,
            h: 4,
        },
        shop_msg_box: CompiledUiBox {
            x: 0,
            y: 20,
            w: 40,
            h: 8,
        },
        inn_msg_box: CompiledUiBox {
            x: 0,
            y: 0,
            w: 40,
            h: 8,
        },
        inn_choice_box: CompiledUiBox {
            x: 0,
            y: 8,
            w: 16,
            h: 10,
        },
        title_cmd_box: CompiledUiBox {
            x: 12,
            y: 17,
            w: 16,
            h: 9,
        },
        gameover_box: CompiledUiBox {
            x: 8,
            y: 10,
            w: 24,
            h: 7,
        },
        dialog_box: CompiledUiBox {
            x: 0,
            y: 19,
            w: 40,
            h: 9,
        },
    };

    let (pictures, picture_chunks, picture_tiles) =
        compile_event_pictures(ir, resolver, &menu_sys_pal);
    let skill_descs: Vec<String> = ir
        .skills
        .iter()
        .map(|s| sanitize_md_ascii(s.description.as_deref().unwrap_or(""), 36, ""))
        .collect();

    CompiledUiData {
        menu_commands,
        actors_db,
        starting_party,
        items,
        actor_mask_bytes_len,
        class_mask_bytes_len,
        terms,
        layout,
        diagnostics,
        faces,
        shop_thumbs,
        face_palette,
        menu_system_palette: menu_sys_pal,
        title_graphic,
        pictures,
        picture_chunks,
        picture_tiles,
        skill_descs,
    }
}

/// Emits C definitions and static const tables to be appended to `md06_assets.h`.
pub fn emit_ui_data_c(ui: &CompiledUiData) -> String {
    let mut out = String::new();
    out.push_str("\n/* === P2.16-P2.25 Data-Driven RM2K3 UI, Actor DB, Party, Items, Title & 48x48 FaceSets === */\n");
    out.push_str("#define MD08_MENU_CMD_ITEM   1\n");
    out.push_str("#define MD08_MENU_CMD_SKILL  2\n");
    out.push_str("#define MD08_MENU_CMD_EQUIP  3\n");
    out.push_str("#define MD08_MENU_CMD_SAVE   4\n");
    out.push_str("#define MD08_MENU_CMD_STATUS 5\n");
    out.push_str("#define MD08_MENU_CMD_ROW    6\n");
    out.push_str("#define MD08_MENU_CMD_ORDER  7\n");
    out.push_str("#define MD08_MENU_CMD_WAIT   8\n");
    out.push_str("#define MD08_MENU_CMD_QUIT   9\n");
    out.push_str("#define MD_MENU_CMD_ITEM     MD08_MENU_CMD_ITEM\n");
    out.push_str("#define MD_MENU_CMD_SKILL    MD08_MENU_CMD_SKILL\n");
    out.push_str("#define MD_MENU_CMD_EQUIP    MD08_MENU_CMD_EQUIP\n");
    out.push_str("#define MD_MENU_CMD_SAVE     MD08_MENU_CMD_SAVE\n");
    out.push_str("#define MD_MENU_CMD_STATUS   MD08_MENU_CMD_STATUS\n");
    out.push_str("#define MD_MENU_CMD_ROW      MD08_MENU_CMD_ROW\n");
    out.push_str("#define MD_MENU_CMD_ORDER    MD08_MENU_CMD_ORDER\n");
    out.push_str("#define MD_MENU_CMD_WAIT     MD08_MENU_CMD_WAIT\n");
    out.push_str("#define MD_MENU_CMD_QUIT     MD08_MENU_CMD_QUIT\n\n");

    let _ = writeln!(
        out,
        "#define MD08_MENU_CMD_COUNT {}",
        ui.menu_commands.len()
    );
    out.push_str("typedef struct {\n    u8 kind;\n    const char *label;\n} Md08MenuCmdDef;\n");
    let _ = writeln!(
        out,
        "static const Md08MenuCmdDef md08_menu_commands[{}] = {{",
        ui.menu_commands.len().max(1)
    );
    for c in &ui.menu_commands {
        let _ = writeln!(
            out,
            "    {{ {}, \"{}\" }},",
            c.kind as u8,
            c_escape(&c.label)
        );
    }
    out.push_str("};\n\n");

    // Full Actor DB (decoupled from starting party order)
    let _ = writeln!(out, "#define MD08_ACTOR_DB_COUNT {}", ui.actors_db.len());
    out.push_str(
        "typedef struct {\n    u16 actor_id;\n    u16 actor_spec_index;\n    const char *name;\n    const char *title;\n    u16 class_id;\n    const char *class_name;\n    u8 two_weapon;\n    u16 initial_level;\n    s32 exp_base;\n    s32 exp_inflation;\n    s32 exp_correction;\n    u8 face_slot;\n    u8 char_thumb_slot;\n    u16 base_hp;\n    u16 base_mp;\n    u16 base_atk;\n    u16 base_def;\n    u16 base_spi;\n    u16 base_agi;\n    u8 initial_equip_idx[5];\n} Md08ActorDbEntry;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08ActorDbEntry md08_actors_db[{}] = {{",
        ui.actors_db.len().max(1)
    );
    if ui.actors_db.is_empty() {
        out.push_str("    { 1, 0, \"Hero\", \"\", 1, \"Hero\", 0, 1, 300, 300, 0, 0xFF, 0xFF, 120, 30, 18, 14, 16, 22, { 0xFF, 0xFF, 0xFF, 0xFF, 0xFF } },\n");
    } else {
        for a in &ui.actors_db {
            let _ = writeln!(
                out,
                "    {{ {}, {}, \"{}\", \"{}\", {}, \"{}\", {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {{ {}, {}, {}, {}, {} }} }},",
                a.actor_id,
                a.actor_spec_index,
                c_escape(&a.name),
                c_escape(&a.title),
                a.class_id,
                c_escape(&a.class_name),
                u8::from(a.two_weapon),
                a.initial_level,
                a.exp_base,
                a.exp_inflation,
                a.exp_correction,
                a.face_slot,
                a.char_thumb_slot,
                a.base_hp,
                a.base_mp,
                a.base_atk,
                a.base_def,
                a.base_spi,
                a.base_agi,
                a.initial_equip_item_idx[0],
                a.initial_equip_item_idx[1],
                a.initial_equip_item_idx[2],
                a.initial_equip_item_idx[3],
                a.initial_equip_item_idx[4],
            );
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "#define MD08_START_PARTY_COUNT {}\n#define MD08_STARTING_PARTY_COUNT MD08_START_PARTY_COUNT",
        ui.starting_party.len()
    );
    out.push_str(
        "typedef struct {\n    u16 actor_id;\n    u16 actor_spec_index;\n    u16 class_id;\n    const char *class_name;\n    u16 initial_level;\n    u8 face_slot;\n    u8 initial_equip_idx[5];\n} Md08PartyInitDef;\ntypedef Md08PartyInitDef Md08PartyInitSpec;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08PartyInitDef md08_starting_party[{}] = {{",
        ui.starting_party.len().max(1)
    );
    if ui.starting_party.is_empty() {
        out.push_str("    { 1, 0, 0, \"Hero\", 1, 0xFF, { 0xFF, 0xFF, 0xFF, 0xFF, 0xFF } },\n");
    } else {
        for m in &ui.starting_party {
            let _ = writeln!(
                out,
                "    {{ {}, {}, {}, \"{}\", {}, {}, {{ {}, {}, {}, {}, {} }} }},",
                m.actor_id,
                m.actor_spec_index,
                m.class_id,
                c_escape(&m.class_name),
                m.initial_level,
                m.face_slot,
                m.initial_equip_item_idx[0],
                m.initial_equip_item_idx[1],
                m.initial_equip_item_idx[2],
                m.initial_equip_item_idx[3],
                m.initial_equip_item_idx[4],
            );
        }
    }
    out.push_str("};\n\n");

    // Unbounded actor/class bitset items
    let _ = writeln!(out, "#define MD08_LDB_ITEM_COUNT {}", ui.items.len());
    let _ = writeln!(
        out,
        "#define MD08_ACTOR_MASK_BYTES {}",
        ui.actor_mask_bytes_len.max(1)
    );
    let _ = writeln!(
        out,
        "#define MD08_CLASS_MASK_BYTES {}",
        ui.class_mask_bytes_len.max(1)
    );
    out.push_str(
        "typedef struct {\n    u16 id;\n    const char *name;\n    const char *description;\n    u8 kind;\n    u16 price;\n    u16 hp_restore;\n    u16 mp_restore;\n    u8 cures_poison;\n    s16 atk_bonus;\n    s16 def_bonus;\n    s16 spi_bonus;\n    s16 agi_bonus;\n    u8 occasion_field;\n    u8 occasion_battle;\n    u8 has_actor_mask;\n    u8 has_class_mask;\n    u8 actor_mask[MD08_ACTOR_MASK_BYTES];\n    u8 class_mask[MD08_CLASS_MASK_BYTES];\n} Md08ItemDef;\ntypedef Md08ItemDef Md08LdbItemSpec;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08ItemDef md08_ldb_items[{}] = {{",
        ui.items.len().max(1)
    );
    if ui.items.is_empty() {
        out.push_str("    { 1, \"Potion\", \"Restores HP.\", 6, 30, 50, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, { 0 }, { 0 } },\n");
    } else {
        for it in &ui.items {
            let amask: String = it
                .actor_mask_bytes
                .iter()
                .map(|b| format!("0x{b:02X}"))
                .collect::<Vec<_>>()
                .join(", ");
            let cmask: String = it
                .class_mask_bytes
                .iter()
                .map(|b| format!("0x{b:02X}"))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                out,
                "    {{ {}, \"{}\", \"{}\", {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {{ {} }}, {{ {} }} }},",
                it.id,
                c_escape(&it.name),
                c_escape(&it.description),
                it.kind,
                it.price,
                it.hp_restore,
                it.mp_restore,
                u8::from(it.cures_poison),
                it.atk_bonus,
                it.def_bonus,
                it.spi_bonus,
                it.agi_bonus,
                u8::from(it.occasion_field),
                u8::from(it.occasion_battle),
                u8::from(it.has_actor_mask),
                u8::from(it.has_class_mask),
                amask,
                cmask,
            );
        }
    }
    out.push_str("};\n\n");

    out.push_str(
        "typedef struct {\n    const char *gold;\n    const char *status;\n    const char *normal_status;\n    const char *new_game;\n    const char *load_game;\n    const char *exit_game;\n    const char *save_msg;\n    const char *load_msg;\n    const char *file_label;\n    const char *yes_label;\n    const char *no_label;\n    const char *row_label;\n    const char *order_label;\n    const char *wait_on_label;\n    const char *wait_off_label;\n    const char *shop_greeting;\n    const char *shop_buy;\n    const char *shop_sell;\n    const char *shop_leave;\n    const char *shop_buy_select;\n    const char *shop_sell_select;\n    const char *owned_label;\n    const char *equipped_label;\n    const char *level_label;\n    const char *inn_greeting_1;\n    const char *inn_greeting_2;\n    const char *inn_accept;\n    const char *inn_cancel;\n    const char *slot_labels[5];\n    const char *stat_labels[4];\n    const char *battle_cmds[4];\n    const char *global_battle_cmds[3];\n    const char *hp_short;\n    const char *sp_short;\n} Md08TermsDef;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08TermsDef md08_terms = {{\n    \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\",\n    \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\",\n    {{ \"{}\", \"{}\", \"{}\", \"{}\", \"{}\" }},\n    {{ \"{}\", \"{}\", \"{}\", \"{}\" }},\n    {{ \"{}\", \"{}\", \"{}\", \"{}\" }},\n    {{ \"{}\", \"{}\", \"{}\" }},\n    \"{}\", \"{}\"\n}};\n",
        c_escape(&ui.terms.gold),
        c_escape(&ui.terms.status),
        c_escape(&ui.terms.normal_status),
        c_escape(&ui.terms.new_game),
        c_escape(&ui.terms.load_game),
        c_escape(&ui.terms.exit_game),
        c_escape(&ui.terms.save_msg),
        c_escape(&ui.terms.load_msg),
        c_escape(&ui.terms.file_label),
        c_escape(&ui.terms.yes_label),
        c_escape(&ui.terms.no_label),
        c_escape(&ui.terms.row_label),
        c_escape(&ui.terms.order_label),
        c_escape(&ui.terms.wait_on_label),
        c_escape(&ui.terms.wait_off_label),
        c_escape(&ui.terms.shop_greeting),
        c_escape(&ui.terms.shop_buy),
        c_escape(&ui.terms.shop_sell),
        c_escape(&ui.terms.shop_leave),
        c_escape(&ui.terms.shop_buy_select),
        c_escape(&ui.terms.shop_sell_select),
        c_escape(&ui.terms.owned_label),
        c_escape(&ui.terms.equipped_label),
        c_escape(&ui.terms.level_label),
        c_escape(&ui.terms.inn_greeting_1),
        c_escape(&ui.terms.inn_greeting_2),
        c_escape(&ui.terms.inn_accept),
        c_escape(&ui.terms.inn_cancel),
        c_escape(&ui.terms.slot_labels[0]),
        c_escape(&ui.terms.slot_labels[1]),
        c_escape(&ui.terms.slot_labels[2]),
        c_escape(&ui.terms.slot_labels[3]),
        c_escape(&ui.terms.slot_labels[4]),
        c_escape(&ui.terms.stat_labels[0]),
        c_escape(&ui.terms.stat_labels[1]),
        c_escape(&ui.terms.stat_labels[2]),
        c_escape(&ui.terms.stat_labels[3]),
        c_escape(&ui.terms.battle_cmds[0]),
        c_escape(&ui.terms.battle_cmds[1]),
        c_escape(&ui.terms.battle_cmds[2]),
        c_escape(&ui.terms.battle_cmds[3]),
        c_escape(&ui.terms.global_battle_cmds[0]),
        c_escape(&ui.terms.global_battle_cmds[1]),
        c_escape(&ui.terms.global_battle_cmds[2]),
        c_escape(&ui.terms.hp_short),
        c_escape(&ui.terms.sp_short),
    );

    // P2.26 Compiled UI Layout Descriptor (separates window geometry from ui_renderer.c)
    let bfmt = |b: CompiledUiBox| format!("{{ {}, {}, {}, {} }}", b.x, b.y, b.w, b.h);
    let ly = &ui.layout;
    out.push_str(
        "typedef struct { u8 x; u8 y; u8 w; u8 h; } Md08UiBox;\n\
typedef struct {\n\
    u8 bg_tiled;\n\
    Md08UiBox root_cmd_box;\n\
    Md08UiBox root_gold_box;\n\
    Md08UiBox root_party_box;\n\
    u8 root_cmd_row_step;\n\
    u8 root_face_x;\n\
    u8 root_face_back_x;\n\
    u8 root_text_x;\n\
    Md08UiBox item_desc_box;\n\
    Md08UiBox item_list_box;\n\
    u8 item_cols;\n\
    u8 item_rows_per_page;\n\
    Md08UiBox skill_header_box;\n\
    Md08UiBox skill_list_box;\n\
    u8 skill_rows_per_page;\n\
    Md08UiBox equip_desc_box;\n\
    Md08UiBox equip_stats_box;\n\
    Md08UiBox equip_slots_box;\n\
    Md08UiBox equip_pick_box;\n\
    Md08UiBox status_left_box;\n\
    Md08UiBox status_gold_box;\n\
    Md08UiBox status_top_box;\n\
    Md08UiBox status_stats_box;\n\
    Md08UiBox status_equip_box;\n\
    Md08UiBox save_header_box;\n\
    u8 save_slot_h;\n\
    u8 save_face_x;\n\
    u8 save_face_step;\n\
    Md08UiBox shop_header_box;\n\
    Md08UiBox shop_cmd_box;\n\
    Md08UiBox shop_gold_box;\n\
    Md08UiBox shop_desc_box;\n\
    Md08UiBox shop_list_box;\n\
    Md08UiBox shop_party_box;\n\
    Md08UiBox shop_owned_box;\n\
    Md08UiBox shop_buy_gold_box;\n\
    Md08UiBox shop_msg_box;\n\
    Md08UiBox inn_msg_box;\n\
    Md08UiBox inn_choice_box;\n\
    Md08UiBox title_cmd_box;\n\
    Md08UiBox gameover_box;\n\
    Md08UiBox dialog_box;\n\
} Md08UiLayoutConfig;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08UiLayoutConfig md08_ui_layout = {{\n\
    {}, {}, {}, {}, {}, {}, {}, {},\n\
    {}, {}, {}, {},\n\
    {}, {}, {},\n\
    {}, {}, {}, {},\n\
    {}, {}, {}, {}, {},\n\
    {}, {}, {}, {},\n\
    {}, {}, {}, {}, {}, {}, {}, {}, {},\n\
    {}, {},\n\
    {}, {}, {}\n\
}};\n",
        u8::from(ly.bg_tiled),
        bfmt(ly.root_cmd_box),
        bfmt(ly.root_gold_box),
        bfmt(ly.root_party_box),
        ly.root_cmd_row_step,
        ly.root_face_x,
        ly.root_face_back_x,
        ly.root_text_x,
        bfmt(ly.item_desc_box),
        bfmt(ly.item_list_box),
        ly.item_cols,
        ly.item_rows_per_page,
        bfmt(ly.skill_header_box),
        bfmt(ly.skill_list_box),
        ly.skill_rows_per_page,
        bfmt(ly.equip_desc_box),
        bfmt(ly.equip_stats_box),
        bfmt(ly.equip_slots_box),
        bfmt(ly.equip_pick_box),
        bfmt(ly.status_left_box),
        bfmt(ly.status_gold_box),
        bfmt(ly.status_top_box),
        bfmt(ly.status_stats_box),
        bfmt(ly.status_equip_box),
        bfmt(ly.save_header_box),
        ly.save_slot_h,
        ly.save_face_x,
        ly.save_face_step,
        bfmt(ly.shop_header_box),
        bfmt(ly.shop_cmd_box),
        bfmt(ly.shop_gold_box),
        bfmt(ly.shop_desc_box),
        bfmt(ly.shop_list_box),
        bfmt(ly.shop_party_box),
        bfmt(ly.shop_owned_box),
        bfmt(ly.shop_buy_gold_box),
        bfmt(ly.shop_msg_box),
        bfmt(ly.inn_msg_box),
        bfmt(ly.inn_choice_box),
        bfmt(ly.title_cmd_box),
        bfmt(ly.gameover_box),
        bfmt(ly.dialog_box),
    );

    // Dedicated full-screen Menu System palette (e.g. SystemB blue gradient + crisp white text)
    write_palette_c(&mut out, "md08_menu_system_pal", &ui.menu_system_palette);

    // FaceSet palette, lookup table (name + index -> slot), and 48x48 ROM tiles
    let _ = writeln!(out, "#define MD08_FACE_COUNT {}", ui.faces.len());
    let _ = writeln!(
        out,
        "#define MD08_FACE_TILES_PER_PORTRAIT {MD08_FACE_TILES_PER_PORTRAIT}"
    );
    write_palette_c(&mut out, "md08_face_pal", &ui.face_palette);
    out.push_str(
        "typedef struct {\n    const char *face_name;\n    u8 face_index;\n    u8 slot;\n} Md08FaceLookupDef;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08FaceLookupDef md08_face_lookup[{}] = {{",
        ui.faces.len().max(1)
    );
    if ui.faces.is_empty() {
        out.push_str("    { \"\", 0, 0xFF },\n");
    } else {
        for (slot, face) in ui.faces.iter().enumerate() {
            let _ = writeln!(
                out,
                "    {{ \"{}\", {}, {} }},",
                c_escape(&face.face_name),
                face.face_index,
                slot
            );
        }
    }
    out.push_str("};\n");

    let _ = writeln!(
        out,
        "static const u32 md08_face_tiles[{}][{}][8] = {{",
        ui.faces.len().max(1),
        MD08_FACE_TILES_PER_PORTRAIT
    );
    if ui.faces.is_empty() {
        out.push_str("    { { 0 } }\n");
    } else {
        for face in &ui.faces {
            out.push_str("    {\n");
            for tile in &face.tiles {
                out.push_str("        { ");
                for row in 0..8 {
                    let b0 = tile[row * 4] as u32;
                    let b1 = tile[row * 4 + 1] as u32;
                    let b2 = tile[row * 4 + 2] as u32;
                    let b3 = tile[row * 4 + 3] as u32;
                    let word = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
                    let _ = write!(out, "0x{word:08X}");
                    if row < 7 {
                        out.push_str(", ");
                    }
                }
                out.push_str(" },\n");
            }
            out.push_str("    },\n");
        }
    }
    out.push_str("};\n\n");

    // P2.27.1 Shop CharSet 24x32 thumbnails (3x4 column-major sprites sharing PAL2 face_palette)
    let _ = writeln!(
        out,
        "#define MD08_SHOP_THUMB_COUNT {}",
        ui.shop_thumbs.len()
    );
    let _ = writeln!(out, "#define MD08_SHOP_THUMB_TILES {MD08_SHOP_THUMB_TILES}");
    let _ = writeln!(
        out,
        "static const u32 md08_shop_thumb_tiles[{}][{}][8] = {{",
        ui.shop_thumbs.len().max(1),
        MD08_SHOP_THUMB_TILES
    );
    if ui.shop_thumbs.is_empty() {
        out.push_str("    { { 0 } }\n");
    } else {
        for thumb in &ui.shop_thumbs {
            out.push_str("    {\n");
            for tile in &thumb.tiles {
                out.push_str("        { ");
                for row in 0..8 {
                    let b0 = tile[row * 4] as u32;
                    let b1 = tile[row * 4 + 1] as u32;
                    let b2 = tile[row * 4 + 2] as u32;
                    let b3 = tile[row * 4 + 3] as u32;
                    let word = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
                    let _ = write!(out, "0x{word:08X}");
                    if row < 7 {
                        out.push_str(", ");
                    }
                }
                out.push_str(" },\n");
            }
            out.push_str("    },\n");
        }
    }
    out.push_str("};\n\n");

    // Title graphic (real Title/*.png from project)
    if let Some(tg) = &ui.title_graphic {
        out.push_str("#define MD08_HAS_TITLE_GFX 1\n");
        let _ = writeln!(out, "#define MD08_TITLE_TILE_COUNT {}", tg.tiles.len());
        write_palette_c(&mut out, "md08_title_pal", &tg.palette);
        let _ = writeln!(
            out,
            "static const u32 md08_title_tiles[{}][8] = {{",
            tg.tiles.len().max(1)
        );
        for tile in &tg.tiles {
            out.push_str("    { ");
            for row in 0..8 {
                let b0 = tile[row * 4] as u32;
                let b1 = tile[row * 4 + 1] as u32;
                let b2 = tile[row * 4 + 2] as u32;
                let b3 = tile[row * 4 + 3] as u32;
                let word = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
                let _ = write!(out, "0x{word:08X}");
                if row < 7 {
                    out.push_str(", ");
                }
            }
            out.push_str(" },\n");
        }
        out.push_str("};\n");
        let _ = writeln!(
            out,
            "static const u16 md08_title_map[{}] = {{",
            tg.tilemap.len()
        );
        for (i, &w) in tg.tilemap.iter().enumerate() {
            if i % 16 == 0 {
                out.push_str("    ");
            }
            let _ = write!(out, "0x{w:04X},");
            if i % 16 == 15 || i + 1 == tg.tilemap.len() {
                out.push('\n');
            } else {
                out.push(' ');
            }
        }
        out.push_str("};\n");
    } else {
        out.push_str("#define MD08_HAS_TITLE_GFX 0\n");
        out.push_str("#define MD08_TITLE_TILE_COUNT 0\n");
    }

    // Opaque 4bpp ASCII (96 tiles) + PT-BR Extended (24 tiles) Font Glyphs (SystemSet-adaptive)
    crate::ui_font::emit_opaque_ascii_font_c(&mut out, &ui.menu_system_palette);
    crate::ui_font::emit_opaque_ptbr_font_c(
        &mut out,
        &PTBR_EXT_GLYPHS_8X8,
        &ui.menu_system_palette,
    );

    // Skill descriptions from LDB (P2.27: restored in MENU_SKILL top panel)
    let _ = writeln!(
        out,
        "#define MD08_SKILL_DESC_COUNT {}",
        ui.skill_descs.len()
    );
    let _ = writeln!(
        out,
        "static const char * const md08_skill_descs[{}] = {{",
        ui.skill_descs.len().max(1)
    );
    if ui.skill_descs.is_empty() {
        out.push_str("    \"\",\n");
    } else {
        for d in &ui.skill_descs {
            let _ = writeln!(out, "    \"{}\",", c_escape(d));
        }
    }
    out.push_str("};\n\n");

    // Event Pictures (ShowPicture / MovePicture / ErasePicture)
    let _ = writeln!(out, "#define MD08_PICTURE_COUNT {}", ui.pictures.len());
    let _ = writeln!(
        out,
        "#define MD08_PICTURE_TILE_COUNT {}",
        ui.picture_tiles.len()
    );
    out.push_str(
        "typedef struct {\n    const char *name;\n    u16 width_px;\n    u16 height_px;\n    u16 first_chunk;\n    u8 chunk_count;\n} Md08PictureAssetDef;\n",
    );
    out.push_str(
        "typedef struct {\n    s16 x_px;\n    s16 y_px;\n    u8 width_tiles;\n    u8 height_tiles;\n    u16 tile_offset;\n} Md08PictureChunkDef;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08PictureAssetDef md08_picture_assets[{}] = {{",
        ui.pictures.len().max(1)
    );
    if ui.pictures.is_empty() {
        out.push_str("    { \"\", 0, 0, 0, 0 },\n");
    } else {
        for p in &ui.pictures {
            let _ = writeln!(
                out,
                "    {{ \"{}\", {}, {}, {}, {} }},",
                c_escape(&p.name),
                p.width_px,
                p.height_px,
                p.first_chunk,
                p.chunk_count
            );
        }
    }
    out.push_str("};\n");
    let _ = writeln!(
        out,
        "static const Md08PictureChunkDef md08_picture_chunks[{}] = {{",
        ui.picture_chunks.len().max(1)
    );
    if ui.picture_chunks.is_empty() {
        out.push_str("    { 0, 0, 1, 1, 0 },\n");
    } else {
        for ch in &ui.picture_chunks {
            let _ = writeln!(
                out,
                "    {{ {}, {}, {}, {}, {} }},",
                ch.x_px, ch.y_px, ch.width_tiles, ch.height_tiles, ch.tile_offset
            );
        }
    }
    out.push_str("};\n");
    let _ = writeln!(
        out,
        "static const u32 md08_picture_tiles[{}][8] = {{",
        ui.picture_tiles.len().max(1)
    );
    if ui.picture_tiles.is_empty() {
        out.push_str("    { 0 }\n");
    } else {
        for tile in &ui.picture_tiles {
            out.push_str("    { ");
            for row in 0..8 {
                let b0 = tile[row * 4] as u32;
                let b1 = tile[row * 4 + 1] as u32;
                let b2 = tile[row * 4 + 2] as u32;
                let b3 = tile[row * 4 + 3] as u32;
                let word = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
                let _ = write!(out, "0x{word:08X}");
                if row < 7 {
                    out.push_str(", ");
                }
            }
            out.push_str(" },\n");
        }
    }
    out.push_str("};\n");

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgd_maker_md_ir::{
        IR_SCHEMA_VERSION, IrActor, IrClass, IrEquipmentStats, IrInitialEquipment, IrItem,
        IrProjectMetadata, IrStatCurves, IrSystemConfig, IrTerms,
    };

    fn sample_ir() -> IrDocument {
        IrDocument {
            ir_version: IR_SCHEMA_VERSION.to_owned(),
            source: IrProjectMetadata {
                project_id: "test-project".to_owned(),
                project_name: Some("Test".to_owned()),
                project_revision: "rev1".to_owned(),
                source_engine: "rpgmaker2003".to_owned(),
                starting_party_actor_ids: vec![1, 2],
                player_start: None,
            },
            maps: Vec::new(),
            actors: vec![
                IrActor {
                    id: 1,
                    name: "Brian".to_owned(),
                    title: Some("Survivor".to_owned()),
                    class_id: Some(1),
                    initial_level: Some(1),
                    final_level: Some(99),
                    face: Some("Actor1".to_owned()),
                    face_index: Some(0),
                    two_weapon: true,
                    exp_base: Some(1),
                    exp_inflation: Some(677),
                    exp_correction: Some(40),
                    parameters: Some(IrStatCurves {
                        max_hp: vec![514, 535],
                        max_sp: vec![43, 45],
                        attack: vec![64, 67],
                        defense: vec![53, 56],
                        spirit: vec![45, 47],
                        agility: vec![43, 45],
                    }),
                    initial_equipment: Some(IrInitialEquipment {
                        weapon_id: Some(17),
                        shield_id: Some(44),
                        armor_id: Some(55),
                        helmet_id: Some(67),
                        accessory_id: None,
                    }),
                    ..Default::default()
                },
                IrActor {
                    id: 2,
                    name: "Elena".to_owned(),
                    class_id: Some(2),
                    initial_level: Some(1),
                    final_level: Some(99),
                    face: Some("Actor1".to_owned()),
                    face_index: Some(1),
                    ..Default::default()
                },
            ],
            skills: Vec::new(),
            items: vec![
                IrItem {
                    id: 17,
                    name: "Club".to_owned(),
                    description: Some("A wooden club.".to_owned()),
                    kind: IrItemKind::Weapon,
                    price: Some(40),
                    uses: Some(1),
                    equipment_stats: Some(IrEquipmentStats {
                        atk: 5,
                        def: 0,
                        spi: 0,
                        agi: 0,
                        two_handed: false,
                        sp_cost: 0,
                        hit: 90,
                        critical_hit: 5,
                        animation_id: None,
                        weapon_animation: None,
                        state_chance: 0,
                    }),
                    recover_hp: None,
                    recover_hp_rate: None,
                    recover_sp: None,
                    recover_sp_rate: None,
                    occasion_field: None,
                    occasion_battle: None,
                    actor_set: vec![true, true],
                    class_set: vec![true, false],
                    state_set: Vec::new(),
                },
                IrItem {
                    id: 44,
                    name: "Wood Shield".to_owned(),
                    description: None,
                    kind: IrItemKind::Shield,
                    price: Some(65),
                    uses: Some(1),
                    equipment_stats: Some(IrEquipmentStats {
                        atk: 0,
                        def: 2,
                        spi: 0,
                        agi: 0,
                        two_handed: false,
                        sp_cost: 0,
                        hit: 90,
                        critical_hit: 0,
                        animation_id: None,
                        weapon_animation: None,
                        state_chance: 0,
                    }),
                    recover_hp: None,
                    recover_hp_rate: None,
                    recover_sp: None,
                    recover_sp_rate: None,
                    occasion_field: None,
                    occasion_battle: None,
                    actor_set: vec![false, false],
                    class_set: vec![true, true],
                    state_set: Vec::new(),
                },
                IrItem {
                    id: 55,
                    name: "Leather Armor".to_owned(),
                    description: None,
                    kind: IrItemKind::Armor,
                    price: Some(180),
                    uses: Some(1),
                    equipment_stats: Some(IrEquipmentStats {
                        atk: 0,
                        def: 6,
                        spi: 0,
                        agi: 0,
                        two_handed: false,
                        sp_cost: 0,
                        hit: 90,
                        critical_hit: 0,
                        animation_id: None,
                        weapon_animation: None,
                        state_chance: 0,
                    }),
                    recover_hp: None,
                    recover_hp_rate: None,
                    recover_sp: None,
                    recover_sp_rate: None,
                    occasion_field: None,
                    occasion_battle: None,
                    actor_set: vec![true, true],
                    class_set: vec![true, true],
                    state_set: Vec::new(),
                },
                IrItem {
                    id: 67,
                    name: "Leather Hat".to_owned(),
                    description: None,
                    kind: IrItemKind::Helmet,
                    price: Some(50),
                    uses: Some(1),
                    equipment_stats: Some(IrEquipmentStats {
                        atk: 0,
                        def: 2,
                        spi: 0,
                        agi: 0,
                        two_handed: false,
                        sp_cost: 0,
                        hit: 90,
                        critical_hit: 0,
                        animation_id: None,
                        weapon_animation: None,
                        state_chance: 0,
                    }),
                    recover_hp: None,
                    recover_hp_rate: None,
                    recover_sp: None,
                    recover_sp_rate: None,
                    occasion_field: None,
                    occasion_battle: None,
                    actor_set: vec![false, false],
                    class_set: Vec::new(),
                    state_set: Vec::new(),
                },
            ],
            classes: vec![
                IrClass {
                    id: 1,
                    name: "Hero A".to_owned(),
                    two_weapon: true,
                    ..Default::default()
                },
                IrClass {
                    id: 2,
                    name: "Mage A".to_owned(),
                    ..Default::default()
                },
            ],
            states: Vec::new(),
            attributes: Vec::new(),
            enemies: Vec::new(),
            troops: Vec::new(),
            chipsets: Vec::new(),
            battler_animations: Vec::new(),
            animations: Vec::new(),
            common_events: Vec::new(),
            terrains: Vec::new(),
            vehicles: Vec::new(),
            terms: Some(IrTerms {
                gold: "G".to_owned(),
                command_item: "Items".to_owned(),
                command_skill: "Skills".to_owned(),
                menu_equipment: "Equipment".to_owned(),
                menu_save: "Save".to_owned(),
                status: "Status".to_owned(),
                menu_quit: "To Title".to_owned(),
                ..Default::default()
            }),
            system: Some(IrSystemConfig {
                party: vec![1, 2],
                menu_commands: vec![1, 2, 3, 4, 5, 6, 7, 8],
                ..Default::default()
            }),
            unknown_chunks: Vec::new(),
        }
    }

    #[test]
    fn compiles_real_curves_two_weapon_and_strict_equip_masks() {
        let ir = sample_ir();
        let ui = compile_ui_data_from_ir(&ir, None, None);
        assert_eq!(ui.menu_commands.len(), 9);
        assert_eq!(ui.actors_db.len(), 2);
        let brian = &ui.actors_db[0];
        assert_eq!(brian.title, "Survivor");
        assert!(brian.two_weapon);
        assert_eq!(brian.base_hp, 514);
        assert_eq!(brian.base_mp, 43);
        assert_eq!(brian.base_atk, 64);
        assert_eq!(brian.base_def, 53);
        assert_eq!(brian.exp_base, 1);
        assert_eq!(brian.exp_inflation, 677);
        assert_eq!(brian.exp_correction, 40);
        // Club (idx 0) and Leather Armor (idx 2) valid; Wood Shield & Leather Hat rejected!
        assert_eq!(brian.initial_equip_item_idx, [0, 0xFF, 2, 0xFF, 0xFF]);

        // Wood Shield has all-false actor_set -> has_actor_mask=true and mask=[0] (never 0xFF!)
        let shield = &ui.items[1];
        assert!(shield.has_actor_mask);
        assert_eq!(shield.actor_mask_bytes, vec![0x00]);

        let c_code = emit_ui_data_c(&ui);
        assert!(c_code.contains("md08_actors_db"));
        assert!(c_code.contains("\"Survivor\""));
        assert!(c_code.contains("md08_face_lookup"));
        assert!(c_code.contains("md08_menu_system_pal"));
    }
}
