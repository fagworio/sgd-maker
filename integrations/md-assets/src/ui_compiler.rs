//! P2.16 & P2.18 — Data-driven RM2K3 UI, Menu, Item, Party, Terms & 48x48 FaceSet Compiler.
//!
//! Compiles real RM2K3 IR (`system.menu_commands`, `starting_party_actor_ids`, `actors`,
//! `classes`, `items`, `terms`, and `FaceSet` 48x48 portraits) into deterministic C tables
//! for the Mega Drive runtime, eliminating hardcoded item/menu tables (`default_md07_items`).

use crate::optimizer::quantize_to_md_palette15;
use crate::resolver::{AssetCategory, DecodedAssetImage, ResourceResolver};
use crate::sgdk_emitter::write_palette_c;
use sgd_maker_md_gfx::MdPalette;
use sgd_maker_md_ir::{IrDocument, IrItemKind};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub const MD08_MAX_MENU_COMMANDS: usize = 10;
pub const MD08_MAX_ITEMS: usize = 96;
pub const MD08_MAX_FACES: usize = 8;
pub const MD08_FACE_TILES_PER_PORTRAIT: usize = 36; // 6x6 tiles = 48x48 px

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
    pub equip_actor_mask: u16,
    pub equip_class_mask: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledFacePortrait {
    pub face_name: String,
    pub face_index: u8,
    pub tiles: Vec<[u8; 32]>, // 36 linear 8x8 tiles (row-major 6x6)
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
    pub slot_labels: [String; 5],
    pub stat_labels: [String; 4],
}

#[derive(Debug, Clone)]
pub struct CompiledUiData {
    pub menu_commands: Vec<CompiledMenuCommand>,
    pub starting_party: Vec<CompiledPartyMemberInit>,
    pub items: Vec<CompiledItemSpec>,
    pub terms: CompiledTerms,
    pub faces: Vec<CompiledFacePortrait>,
    pub face_palette: MdPalette,
}

/// Sanitizes an RM2K3 string (possibly containing CP932/non-ASCII fallback chars) into clean
/// printable ASCII for the Mega Drive 8x8 bitmap font. Falls back to `default` if empty.
pub fn sanitize_md_ascii(raw: &str, max_len: usize, default: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if (ch.is_ascii_graphic() || ch == ' ') && ch != '"' && ch != '\\' {
            out.push(ch);
        }
        if out.len() >= max_len {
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
        }
    }
    out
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

fn bool_vec_to_u16_mask(bits: &[bool]) -> u16 {
    if bits.is_empty() {
        return 0xFFFF;
    }
    let mut mask = 0u16;
    for (i, &b) in bits.iter().take(16).enumerate() {
        if b {
            mask |= 1u16 << i;
        }
    }
    if mask == 0 { 0xFFFF } else { mask }
}

fn bool_vec_to_u32_mask(bits: &[bool]) -> u32 {
    if bits.is_empty() {
        return 0xFFFF_FFFF;
    }
    let mut mask = 0u32;
    for (i, &b) in bits.iter().take(32).enumerate() {
        if b {
            mask |= 1u32 << i;
        }
    }
    if mask == 0 { 0xFFFF_FFFF } else { mask }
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
                    let c0 = remapped[y * 48 + x0] & 0x0F;
                    let c1 = remapped[y * 48 + x0 + 1] & 0x0F;
                    tile[py * 4 + px] = (c0 << 4) | c1;
                }
            }
            tiles.push(tile);
        }
    }
    tiles
}

pub fn compile_ui_data_from_ir(
    ir: &IrDocument,
    resolver: Option<&ResourceResolver>,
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
    };

    // 1. Menu commands directly from RM2K3 system.menu_commands
    let raw_cmds: Vec<u16> = ir
        .system
        .as_ref()
        .map(|s| s.menu_commands.clone())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![1, 2, 3, 4, 5]);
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
                label: t_or(
                    terms_ir.map(|t| t.menu_equipment.as_str()),
                    10,
                    "Equipment",
                ),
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
                label: "Row".to_owned(),
            }),
            7 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Order,
                label: "Formation".to_owned(),
            }),
            8 => Some(CompiledMenuCommand {
                kind: MdMenuCmdKind::Wait,
                label: "Wait ON".to_owned(),
            }),
            _ => None,
        };
        if let Some(c) = cmd {
            menu_commands.push(c);
        }
    }
    // RM2K3 always appends Quit / To Title at the bottom of the root menu
    menu_commands.push(CompiledMenuCommand {
        kind: MdMenuCmdKind::Quit,
        label: t_or(terms_ir.map(|t| t.menu_quit.as_str()), 10, "To Title"),
    });

    // 2. Real items from LDB (sorted by ID, capped at MD08_MAX_ITEMS)
    let mut sorted_items = ir.items.clone();
    sorted_items.sort_by_key(|it| it.id);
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
        items.push(CompiledItemSpec {
            id: it.id,
            name: sanitize_md_ascii(&it.name, 18, &format!("Item{}", it.id)),
            description: sanitize_md_ascii(
                it.description.as_deref().unwrap_or(""),
                34,
                "",
            ),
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
            occasion_battle: it.occasion_battle.unwrap_or(it.kind == IrItemKind::Medicine),
            equip_actor_mask: bool_vec_to_u16_mask(&it.actor_set),
            equip_class_mask: bool_vec_to_u32_mask(&it.class_set),
        });
    }

    // 3. Collect unique FaceSets (48x48) from starting party actors (up to 4)
    let mut sorted_actors = ir.actors.clone();
    sorted_actors.sort_by_key(|a| a.id);
    let class_names: BTreeMap<u32, String> = ir
        .classes
        .iter()
        .map(|c| (c.id, sanitize_md_ascii(&c.name, 12, "Adventurer")))
        .collect();

    let party_ids: Vec<u32> = if let Some(sys) = &ir.system {
        if !sys.party.is_empty() {
            sys.party.iter().copied().take(4).collect()
        } else {
            ir.source.starting_party_actor_ids.iter().copied().take(4).collect()
        }
    } else {
        ir.source.starting_party_actor_ids.iter().copied().take(4).collect()
    };

    let mut face_requests: Vec<(String, u8)> = Vec::new();
    let mut face_slot_map: BTreeMap<(String, u8), u8> = BTreeMap::new();
    let mut register_face = |name: &str, idx: u8| -> u8 {
        if name.trim().is_empty() {
            return 0xFF;
        }
        let key = (name.trim().to_owned(), idx);
        if let Some(&slot) = face_slot_map.get(&key) {
            return slot;
        }
        if face_requests.len() >= MD08_MAX_FACES {
            return 0xFF;
        }
        let slot = face_requests.len() as u8;
        face_requests.push(key.clone());
        face_slot_map.insert(key, slot);
        slot
    };

    let mut starting_party = Vec::new();
    for actor_id in party_ids {
        if let Some((spec_idx, actor)) = sorted_actors
            .iter()
            .enumerate()
            .find(|(_, a)| a.id == actor_id)
        {
            let face_slot = match (&actor.face, actor.face_index) {
                (Some(fname), Some(fidx)) => register_face(fname, fidx.clamp(0, 15) as u8),
                (Some(fname), None) => register_face(fname, 0),
                _ => 0xFF,
            };
            let map_eq = |opt_id: Option<u32>| -> u8 {
                opt_id
                    .filter(|&id| id > 0)
                    .and_then(|id| item_id_to_idx.get(&id).copied())
                    .unwrap_or(0xFF)
            };
            let eq = actor.initial_equipment.as_ref();
            let class_id = actor.class_id.unwrap_or(0);
            starting_party.push(CompiledPartyMemberInit {
                actor_id: actor.id,
                actor_spec_index: spec_idx as u16,
                class_id,
                class_name: class_names
                    .get(&class_id)
                    .cloned()
                    .unwrap_or_else(|| "Hero".to_owned()),
                initial_level: actor.initial_level.unwrap_or(1).clamp(1, 99) as u16,
                face_slot,
                initial_equip_item_idx: [
                    map_eq(eq.and_then(|e| e.weapon_id)),
                    map_eq(eq.and_then(|e| e.shield_id)),
                    map_eq(eq.and_then(|e| e.armor_id)),
                    map_eq(eq.and_then(|e| e.helmet_id)),
                    map_eq(eq.and_then(|e| e.accessory_id)),
                ],
            });
        }
    }

    // 4. Decode and quantize all collected FaceSet 48x48 portraits into a shared 15-color palette
    let mut faces = Vec::new();
    let mut face_palette = MdPalette {
        colors: [0u16; 16],
        used_colors: 0,
    };
    if let Some(res) = resolver {
        let mut decoded_cache: BTreeMap<String, DecodedAssetImage> = BTreeMap::new();
        let mut portrait_rgbs: Vec<(String, u8, Vec<[u8; 3]>)> = Vec::new();
        for (fname, fidx) in &face_requests {
            if !decoded_cache.contains_key(fname)
                && let Ok(img) = res.load_indexed_image(AssetCategory::FaceSet, fname)
            {
                decoded_cache.insert(fname.clone(), img);
            }
            if let Some(img) = decoded_cache.get(fname) {
                portrait_rgbs.push((fname.clone(), *fidx, extract_face_48x48_rgb(img, *fidx)));
            }
        }
        if !portrait_rgbs.is_empty() {
            // Build combined DecodedAssetImage-like RGB palette via quantize_to_md_palette15
            let total_px = portrait_rgbs.len() * 48 * 48;
            let mut palette_rgb: Vec<[u8; 3]> = vec![[0, 0, 0]]; // index 0 = transparent/bg
            let mut color_to_idx: BTreeMap<[u8; 3], u8> = BTreeMap::new();
            let mut combined_indices = Vec::with_capacity(total_px);
            for (_, _, rgb) in &portrait_rgbs {
                for &c in rgb {
                    let idx = if let Some(&i) = color_to_idx.get(&c) {
                        i
                    } else if palette_rgb.len() < 256 {
                        let i = palette_rgb.len() as u8;
                        palette_rgb.push(c);
                        color_to_idx.insert(c, i);
                        i
                    } else {
                        // Nearest existing entry in palette_rgb[1..]
                        palette_rgb
                            .iter()
                            .enumerate()
                            .skip(1)
                            .min_by_key(|&(_, p)| {
                                let dr = p[0] as i32 - c[0] as i32;
                                let dg = p[1] as i32 - c[1] as i32;
                                let db = p[2] as i32 - c[2] as i32;
                                dr * dr + dg * dg + db * db
                            })
                            .map_or(1, |(i, _)| i as u8)
                    };
                    combined_indices.push(idx);
                }
            }
            let (q_pal, remapped_all) =
                quantize_to_md_palette15(&palette_rgb, &combined_indices);
            face_palette = q_pal;
            for (i, (fname, fidx, _)) in portrait_rgbs.into_iter().enumerate() {
                let slice = &remapped_all[i * 48 * 48..(i + 1) * 48 * 48];
                faces.push(CompiledFacePortrait {
                    face_name: fname,
                    face_index: fidx,
                    tiles: encode_linear_48x48_tiles(slice),
                });
            }
        }
    }

    // Remap face_slot if any requested face failed to decode
    for m in &mut starting_party {
        if m.face_slot != 0xFF && (m.face_slot as usize) >= faces.len() {
            m.face_slot = 0xFF;
        }
    }

    CompiledUiData {
        menu_commands,
        starting_party,
        items,
        terms,
        faces,
        face_palette,
    }
}

/// Emits C structs and const tables for the compiled RM2K3 UI/Menu/Item/Party/FaceSet data.
pub fn emit_ui_data_c(data: &CompiledUiData) -> String {
    let mut out = String::new();
    out.push_str("\n/* === P2.16/P2.18 Compiled RM2K3 UI, Menu, Party, Item & FaceSet Data === */\n");
    out.push_str("#define MD_MENU_CMD_ITEM   1u\n");
    out.push_str("#define MD_MENU_CMD_SKILL  2u\n");
    out.push_str("#define MD_MENU_CMD_EQUIP  3u\n");
    out.push_str("#define MD_MENU_CMD_SAVE   4u\n");
    out.push_str("#define MD_MENU_CMD_STATUS 5u\n");
    out.push_str("#define MD_MENU_CMD_ROW    6u\n");
    out.push_str("#define MD_MENU_CMD_ORDER  7u\n");
    out.push_str("#define MD_MENU_CMD_WAIT   8u\n");
    out.push_str("#define MD_MENU_CMD_QUIT   9u\n\n");

    let _ = writeln!(out, "#define MD08_MENU_CMD_COUNT {}u", data.menu_commands.len());
    out.push_str("typedef struct {\n    u8 kind;\n    const char *label;\n} Md08MenuCmdSpec;\n");
    out.push_str("static const Md08MenuCmdSpec md08_menu_commands[MD08_MENU_CMD_COUNT] = {\n");
    for cmd in &data.menu_commands {
        let _ = writeln!(
            out,
            "    {{ {}u, \"{}\" }},",
            cmd.kind as u8,
            c_escape(&cmd.label)
        );
    }
    out.push_str("};\n\n");

    let party_count = data.starting_party.len().max(1);
    let _ = writeln!(out, "#define MD08_STARTING_PARTY_COUNT {}u", data.starting_party.len());
    out.push_str(
        "typedef struct {\n\
            u16 actor_id;\n\
            u16 actor_spec_index;\n\
            u16 class_id;\n\
            const char *class_name;\n\
            u16 initial_level;\n\
            u8 face_slot;\n\
            u8 initial_equip_idx[5];\n\
        } Md08PartyInitSpec;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08PartyInitSpec md08_starting_party[{}] = {{",
        party_count
    );
    if data.starting_party.is_empty() {
        out.push_str("    { 1u, 0u, 0u, \"Hero\", 1u, 0xFFu, { 0xFFu, 0xFFu, 0xFFu, 0xFFu, 0xFFu } },\n");
    } else {
        for m in &data.starting_party {
            let _ = writeln!(
                out,
                "    {{ {}u, {}u, {}u, \"{}\", {}u, {}u, {{ {}u, {}u, {}u, {}u, {}u }} }},",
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

    // Real LDB items table (replaces hardcoded default_md07_items in real builds)
    let _ = writeln!(out, "#define MD08_LDB_ITEM_COUNT {}u", data.items.len());
    out.push_str(
        "typedef struct {\n\
            u16 id;\n\
            const char *name;\n\
            const char *description;\n\
            u8 kind;\n\
            u16 price;\n\
            u16 hp_restore;\n\
            u16 mp_restore;\n\
            u8 cures_poison;\n\
            s16 atk_bonus;\n\
            s16 def_bonus;\n\
            s16 spi_bonus;\n\
            s16 agi_bonus;\n\
            u8 occasion_field;\n\
            u8 occasion_battle;\n\
            u16 equip_actor_mask;\n\
            u32 equip_class_mask;\n\
        } Md08LdbItemSpec;\n",
    );
    let item_storage = data.items.len().max(1);
    let _ = writeln!(
        out,
        "static const Md08LdbItemSpec md08_ldb_items[{}] = {{",
        item_storage
    );
    if data.items.is_empty() {
        out.push_str("    { 0u, \"(None)\", \"\", 0u, 0u, 0u, 0u, 0u, 0, 0, 0, 0, 0u, 0u, 0xFFFFu, 0xFFFFFFFFu },\n");
    } else {
        for it in &data.items {
            let _ = writeln!(
                out,
                "    {{ {}u, \"{}\", \"{}\", {}u, {}u, {}u, {}u, {}u, {}, {}, {}, {}, {}u, {}u, 0x{:04X}u, 0x{:08X}u }},",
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
                it.equip_actor_mask,
                it.equip_class_mask,
            );
        }
    }
    out.push_str("};\n\n");

    // Terms table
    let t = &data.terms;
    out.push_str(
        "typedef struct {\n\
            const char *gold;\n\
            const char *status;\n\
            const char *normal_status;\n\
            const char *new_game;\n\
            const char *load_game;\n\
            const char *exit_game;\n\
            const char *save_msg;\n\
            const char *load_msg;\n\
            const char *file_label;\n\
            const char *yes_label;\n\
            const char *no_label;\n\
            const char *slot_labels[5];\n\
            const char *stat_labels[4];\n\
        } Md08TermsSpec;\n",
    );
    let _ = writeln!(
        out,
        "static const Md08TermsSpec md08_terms = {{\n\
            \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\", \"{}\",\n\
            {{ \"{}\", \"{}\", \"{}\", \"{}\", \"{}\" }},\n\
            {{ \"{}\", \"{}\", \"{}\", \"{}\" }}\n\
        }};\n",
        c_escape(&t.gold),
        c_escape(&t.status),
        c_escape(&t.normal_status),
        c_escape(&t.new_game),
        c_escape(&t.load_game),
        c_escape(&t.exit_game),
        c_escape(&t.save_msg),
        c_escape(&t.load_msg),
        c_escape(&t.file_label),
        c_escape(&t.yes_label),
        c_escape(&t.no_label),
        c_escape(&t.slot_labels[0]),
        c_escape(&t.slot_labels[1]),
        c_escape(&t.slot_labels[2]),
        c_escape(&t.slot_labels[3]),
        c_escape(&t.slot_labels[4]),
        c_escape(&t.stat_labels[0]),
        c_escape(&t.stat_labels[1]),
        c_escape(&t.stat_labels[2]),
        c_escape(&t.stat_labels[3]),
    );

    // 48x48 FaceSet portraits (36 linear tiles each) + shared BGR9 palette
    let face_count = data.faces.len();
    let face_storage = face_count.max(1);
    let _ = writeln!(out, "#define MD08_FACE_COUNT {}u", face_count);
    let _ = writeln!(out, "#define MD08_FACE_TILES_PER_PORTRAIT {}u", MD08_FACE_TILES_PER_PORTRAIT);
    write_palette_c(&mut out, "md08_face_pal", &data.face_palette);
    let _ = writeln!(
        out,
        "static const u32 md08_face_tiles[{}][{}][8] = {{",
        face_storage, MD08_FACE_TILES_PER_PORTRAIT
    );
    if data.faces.is_empty() {
        out.push_str("    { { 0 } },\n");
    } else {
        for face in &data.faces {
            out.push_str("    {\n");
            for tile in &face.tiles {
                out.push_str("        {");
                for w in 0..8 {
                    let v = u32::from_be_bytes([
                        tile[w * 4],
                        tile[w * 4 + 1],
                        tile[w * 4 + 2],
                        tile[w * 4 + 3],
                    ]);
                    let _ = write!(out, "0x{v:08X}");
                    if w + 1 < 8 {
                        out.push(',');
                    }
                }
                out.push_str("},\n");
            }
            out.push_str("    },\n");
        }
    }
    out.push_str("};\n\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgd_maker_md_ir::{
        IR_SCHEMA_VERSION, IrActor, IrClass, IrDocument, IrEquipmentStats, IrInitialEquipment,
        IrItem, IrProjectMetadata, IrSystemConfig, IrTerms,
    };

    #[test]
    fn compiles_custom_menu_commands_and_real_ldb_items_without_hardcoding() {
        let doc = IrDocument {
            ir_version: IR_SCHEMA_VERSION.to_owned(),
            source: IrProjectMetadata {
                project_id: "test".to_owned(),
                project_revision: "rev1".to_owned(),
                project_name: Some("Custom RPG".to_owned()),
                source_engine: "rm2k3".to_owned(),
                player_start: None,
                starting_party_actor_ids: vec![1, 2],
            },
            maps: vec![],
            actors: vec![
                IrActor {
                    id: 1,
                    name: "Alden".to_owned(),
                    title: None,
                    class_id: Some(1),
                    initial_level: Some(3),
                    final_level: Some(99),
                    character: None,
                    character_index: None,
                    face: Some("Actor1".to_owned()),
                    face_index: Some(0),
                    battle_x: None,
                    battle_y: None,
                    battler_animation_id: None,
                    initial_equipment: Some(IrInitialEquipment {
                        weapon_id: Some(10),
                        shield_id: None,
                        armor_id: None,
                        helmet_id: None,
                        accessory_id: None,
                    }),
                    learned_skills: vec![],
                },
                IrActor {
                    id: 2,
                    name: "Mira".to_owned(),
                    title: None,
                    class_id: Some(2),
                    initial_level: Some(2),
                    final_level: Some(99),
                    character: None,
                    character_index: None,
                    face: Some("Actor1".to_owned()),
                    face_index: Some(1),
                    battle_x: None,
                    battle_y: None,
                    battler_animation_id: None,
                    initial_equipment: None,
                    learned_skills: vec![],
                },
            ],
            classes: vec![
                IrClass { id: 1, name: "Knight".to_owned(), ..Default::default() },
                IrClass { id: 2, name: "Mage".to_owned(), ..Default::default() },
            ],
            skills: vec![],
            items: vec![
                IrItem {
                    id: 1,
                    name: "Herb".to_owned(),
                    description: Some("Heals 60 HP".to_owned()),
                    kind: IrItemKind::Medicine,
                    price: Some(25),
                    uses: Some(1),
                    equipment_stats: None,
                    recover_hp: Some(60),
                    recover_hp_rate: None,
                    recover_sp: None,
                    recover_sp_rate: None,
                    occasion_field: Some(true),
                    occasion_battle: Some(true),
                    actor_set: vec![],
                    class_set: vec![],
                    state_set: vec![false, true],
                },
                IrItem {
                    id: 10,
                    name: "Iron Lance".to_owned(),
                    description: Some("Knight spear".to_owned()),
                    kind: IrItemKind::Weapon,
                    price: Some(180),
                    uses: Some(0),
                    equipment_stats: Some(IrEquipmentStats {
                        atk: 14,
                        def: 2,
                        spi: 0,
                        agi: -1,
                        two_handed: false,
                        sp_cost: 0,
                        hit: 95,
                        critical_hit: 5,
                        animation_id: None,
                        weapon_animation: None,
                        state_chance: 0,
                    }),
                    recover_hp: None,
                    recover_hp_rate: None,
                    recover_sp: None,
                    recover_sp_rate: None,
                    occasion_field: Some(false),
                    occasion_battle: Some(false),
                    actor_set: vec![true, false],
                    class_set: vec![true, false],
                    state_set: vec![],
                },
            ],
            states: vec![],
            attributes: vec![],
            animations: vec![],
            enemies: vec![],
            troops: vec![],
            battler_animations: vec![],
            chipsets: vec![],
            common_events: vec![],
            system: Some(IrSystemConfig {
                party: vec![1, 2],
                menu_commands: vec![3, 1, 5, 4], // Custom order: Equip, Item, Status, Save
                ..Default::default()
            }),
            terrains: vec![],
            vehicles: vec![],
            terms: Some(IrTerms {
                command_item: "Bag".to_owned(),
                menu_equipment: "Gear".to_owned(),
                menu_save: "Journal".to_owned(),
                status: "Hero".to_owned(),
                menu_quit: "Exit".to_owned(),
                gold: "Gil".to_owned(),
                ..Default::default()
            }),
            unknown_chunks: vec![],
        };

        let compiled = compile_ui_data_from_ir(&doc, None);
        assert_eq!(compiled.menu_commands.len(), 5);
        assert_eq!(compiled.menu_commands[0].label, "Gear");
        assert_eq!(compiled.menu_commands[1].label, "Bag");
        assert_eq!(compiled.menu_commands[2].label, "Hero");
        assert_eq!(compiled.menu_commands[3].label, "Journal");
        assert_eq!(compiled.menu_commands[4].label, "Exit");
        assert_eq!(compiled.starting_party.len(), 2);
        assert_eq!(compiled.starting_party[0].initial_equip_item_idx[0], 1); // Iron Lance at idx 1
        assert_eq!(compiled.items.len(), 2);
        assert_eq!(compiled.items[0].hp_restore, 60);
        assert!(compiled.items[0].cures_poison);
        assert_eq!(compiled.items[1].equip_actor_mask, 0b0001);
        let c_src = emit_ui_data_c(&compiled);
        assert!(c_src.contains("md08_menu_commands"));
        assert!(c_src.contains("md08_ldb_items"));
        assert!(c_src.contains("\"Iron Lance\""));
        assert!(c_src.contains("\"Gil\""));
    }
}
