use crate::bytecode::{
    MAX_ACTIVE_NPCS, MAX_CHOICES_PER_PROMPT, MAX_SWITCHES, MAX_VARIABLES, NO_EVENT_GRAPHIC,
    OP_CALL_BATTLE, OP_CALL_COMMON_EVENT, OP_CALL_SHOP, OP_CHANGE_GOLD, OP_CHANGE_ITEMS,
    OP_CTRL_SWITCH, OP_CTRL_VAR, OP_END, OP_ERASE_EVENT, OP_FULL_HEAL, OP_INPUT_NUMBER, OP_JUMP,
    OP_JUMP_IF_NOT, OP_KEY_INPUT, OP_MOVE_EVENT, OP_NOP, OP_OPEN_LOAD_MENU, OP_OPEN_MAIN_MENU,
    OP_OPEN_SAVE_MENU, OP_PICTURE_OP, OP_SET_FACE, OP_SET_MENU_ACCESS, OP_SHOW_CHOICES,
    OP_SHOW_INN, OP_SHOW_MSG, OP_TINT_SCREEN, OP_TRANSFER, OP_WAIT,
};
use crate::compiler::CompiledEventSet;
use std::fmt::Write as _;

/// Generates deterministic SGDK C header data for compiled events, pages, bytecode, and strings.
pub fn emit_sgdk_events_header(compiled: &CompiledEventSet) -> String {
    let mut out = String::new();
    out.push_str("#ifndef MD04_EVENTS_ASSETS_H\n");
    out.push_str("#define MD04_EVENTS_ASSETS_H\n\n");
    out.push_str("#include <genesis.h>\n\n");

    let _ = writeln!(out, "#define MD04_MAX_SWITCHES {MAX_SWITCHES}");
    let _ = writeln!(out, "#define MD04_MAX_VARIABLES {MAX_VARIABLES}");
    let _ = writeln!(out, "#define MD04_MAX_ACTIVE_NPCS {MAX_ACTIVE_NPCS}");
    let _ = writeln!(
        out,
        "#define MD04_MAX_CHOICES_PER_PROMPT {MAX_CHOICES_PER_PROMPT}"
    );
    let _ = writeln!(
        out,
        "#define MD04_EVENT_GRAPHIC_COUNT {}",
        compiled.graphic_assets.len()
    );
    let _ = writeln!(
        out,
        "#define MD04_EVENT_GRAPHIC_STORAGE_COUNT {}",
        compiled.graphic_assets.len().max(1)
    );
    let _ = writeln!(
        out,
        "#define MD04_EVENT_TILE_GRAPHIC_COUNT {}",
        compiled.tile_graphic_assets.len()
    );
    let _ = writeln!(
        out,
        "#define MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT {}",
        compiled.tile_graphic_assets.len().max(1)
    );
    let _ = writeln!(out, "#define MD04_NO_EVENT_GRAPHIC {NO_EVENT_GRAPHIC}");
    let _ = writeln!(out, "#define MD04_EVENT_COUNT {}", compiled.events.len());
    let _ = writeln!(out, "#define MD04_PAGE_COUNT {}", compiled.pages.len());
    let _ = writeln!(
        out,
        "#define MD04_STRING_COUNT {}",
        compiled.string_offsets.len()
    );
    let _ = writeln!(
        out,
        "#define MD04_BYTECODE_LEN {}",
        compiled.bytecode.len().max(1)
    );
    let _ = writeln!(
        out,
        "#define MD04_STRING_BLOB_LEN {}\n",
        compiled.string_blob.len().max(1)
    );

    let _ = writeln!(out, "#define OP_END          0x{OP_END:02X}");
    let _ = writeln!(out, "#define OP_NOP          0x{OP_NOP:02X}");
    let _ = writeln!(out, "#define OP_SHOW_MSG     0x{OP_SHOW_MSG:02X}");
    let _ = writeln!(out, "#define OP_SHOW_CHOICES 0x{OP_SHOW_CHOICES:02X}");
    let _ = writeln!(out, "#define OP_JUMP         0x{OP_JUMP:02X}");
    let _ = writeln!(out, "#define OP_CTRL_SWITCH  0x{OP_CTRL_SWITCH:02X}");
    let _ = writeln!(out, "#define OP_CTRL_VAR     0x{OP_CTRL_VAR:02X}");
    let _ = writeln!(out, "#define OP_JUMP_IF_NOT  0x{OP_JUMP_IF_NOT:02X}");
    let _ = writeln!(out, "#define OP_WAIT         0x{OP_WAIT:02X}");
    let _ = writeln!(out, "#define OP_OPEN_SAVE_MENU 0x{OP_OPEN_SAVE_MENU:02X}");
    let _ = writeln!(out, "#define OP_OPEN_LOAD_MENU 0x{OP_OPEN_LOAD_MENU:02X}");
    let _ = writeln!(out, "#define OP_ERASE_EVENT    0x{OP_ERASE_EVENT:02X}");
    let _ = writeln!(out, "#define OP_SET_FACE       0x{OP_SET_FACE:02X}");
    let _ = writeln!(out, "#define OP_INPUT_NUMBER   0x{OP_INPUT_NUMBER:02X}");
    let _ = writeln!(out, "#define OP_TINT_SCREEN    0x{OP_TINT_SCREEN:02X}");
    let _ = writeln!(out, "#define OP_PICTURE_OP     0x{OP_PICTURE_OP:02X}");
    let _ = writeln!(out, "#define OP_MOVE_EVENT     0x{OP_MOVE_EVENT:02X}");
    let _ = writeln!(out, "#define OP_SET_MENU_ACCESS 0x{OP_SET_MENU_ACCESS:02X}");
    let _ = writeln!(
        out,
        "#define OP_CALL_COMMON_EVENT 0x{OP_CALL_COMMON_EVENT:02X}"
    );
    let _ = writeln!(out, "#define OP_CHANGE_GOLD    0x{OP_CHANGE_GOLD:02X}");
    let _ = writeln!(out, "#define OP_CHANGE_ITEMS   0x{OP_CHANGE_ITEMS:02X}");
    let _ = writeln!(out, "#define OP_FULL_HEAL      0x{OP_FULL_HEAL:02X}");
    let _ = writeln!(out, "#define OP_CALL_SHOP      0x{OP_CALL_SHOP:02X}");
    let _ = writeln!(out, "#define OP_OPEN_MAIN_MENU 0x{OP_OPEN_MAIN_MENU:02X}");
    let _ = writeln!(out, "#define OP_SHOW_INN       0x{OP_SHOW_INN:02X}");
    let _ = writeln!(out, "#define OP_KEY_INPUT      0x{OP_KEY_INPUT:02X}");
    let _ = writeln!(out, "#define OP_CALL_BATTLE    0x{OP_CALL_BATTLE:02X}");
    let _ = writeln!(out, "#define OP_TRANSFER     0x{OP_TRANSFER:02X}\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u8 map_index;\n");
    out.push_str("    u16 event_id;\n");
    out.push_str("    u16 x;\n");
    out.push_str("    u16 y;\n");
    out.push_str("    u16 first_page_index;\n");
    out.push_str("    u8 page_count;\n");
    out.push_str("    u8 sprite_vram_slot;\n");
    out.push_str("} Md04EventSpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u16 page_id;\n");
    out.push_str("    u16 switch_a_id;\n");
    out.push_str("    u16 switch_b_id;\n");
    out.push_str("    u16 variable_id;\n");
    out.push_str("    s32 variable_value;\n");
    out.push_str("    u8 variable_compare_op;\n");
    out.push_str("    u8 trigger;\n");
    out.push_str("    u8 layer;\n");
    out.push_str("    u8 overlap_forbidden;\n");
    out.push_str("    u8 has_graphic;\n");
    out.push_str("    u8 graphic_asset_id;\n");
    out.push_str("    u8 graphic_index;\n");
    out.push_str("    u8 tile_graphic_asset_id;\n");
    out.push_str("    u8 direction;\n");
    out.push_str("    u8 pattern;\n");
    out.push_str("    u8 translucent;\n");
    out.push_str("    u32 bytecode_offset;\n");
    out.push_str("    u16 bytecode_len;\n");
    out.push_str("} Md04PageSpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u8 asset_id;\n");
    out.push_str("    u8 character_index;\n");
    out.push_str("    u8 translucent;\n");
    out.push_str("} Md04EventGraphicSpec;\n\n");

    out.push_str("typedef struct {\n");
    out.push_str("    u8 tile_asset_id;\n");
    out.push_str("    u8 upper_tile_index;\n");
    out.push_str("    u8 translucent;\n");
    out.push_str("} Md04EventTileGraphicSpec;\n\n");

    let _ = writeln!(
        out,
        "static const Md04EventGraphicSpec md04_event_graphics[{}] = {{",
        compiled.graphic_assets.len().max(1)
    );
    if compiled.graphic_assets.is_empty() {
        out.push_str("    { 0, 0, 0 }\n");
    } else {
        for asset in &compiled.graphic_assets {
            let _ = writeln!(
                out,
                "    {{ {}, {}, {} }},",
                asset.asset_id,
                asset.character_index,
                u8::from(asset.translucent)
            );
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md04EventTileGraphicSpec md04_event_tile_graphics[{}] = {{",
        compiled.tile_graphic_assets.len().max(1)
    );
    if compiled.tile_graphic_assets.is_empty() {
        out.push_str("    { 0, 0, 0 }\n");
    } else {
        for asset in &compiled.tile_graphic_assets {
            let _ = writeln!(
                out,
                "    {{ {}, {}, {} }},",
                asset.tile_asset_id,
                asset.upper_tile_index,
                u8::from(asset.translucent)
            );
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md04EventSpec md04_events[{}] = {{",
        compiled.events.len().max(1)
    );
    if compiled.events.is_empty() {
        out.push_str("    { 0, 0, 0, 0, 0, 0, 255 }\n");
    } else {
        for ev in &compiled.events {
            let _ = writeln!(
                out,
                "    {{ {}, {}, {}, {}, {}, {}, {} }},",
                ev.map_index,
                ev.event_id,
                ev.x,
                ev.y,
                ev.first_page_index,
                ev.page_count,
                ev.sprite_vram_slot
            );
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const Md04PageSpec md04_pages[{}] = {{",
        compiled.pages.len().max(1)
    );
    if compiled.pages.is_empty() {
        out.push_str("    { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 255, 0, 0, 0, 0, 0 }\n");
    } else {
        for p in &compiled.pages {
            let _ = writeln!(
                out,
                "    {{ {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {} }},",
                p.page_id,
                p.switch_a_id,
                p.switch_b_id,
                p.variable_id,
                p.variable_value,
                p.variable_compare_op,
                p.trigger,
                p.layer,
                u8::from(p.overlap_forbidden),
                u8::from(p.has_graphic),
                p.graphic_asset_id,
                p.graphic_index,
                p.tile_graphic_asset_id,
                p.direction,
                p.pattern,
                u8::from(p.translucent),
                p.bytecode_offset,
                p.bytecode_len
            );
        }
    }
    out.push_str("};\n\n");

    out.push_str("static const u8 md04_bytecode[MD04_BYTECODE_LEN] = {\n");
    if compiled.bytecode.is_empty() {
        out.push_str("    0x00\n");
    } else {
        for (i, b) in compiled.bytecode.iter().enumerate() {
            if i % 16 == 0 {
                out.push_str("    ");
            }
            let _ = write!(out, "0x{b:02X}");
            if i + 1 < compiled.bytecode.len() {
                out.push_str(", ");
            }
            if (i + 1) % 16 == 0 || i + 1 == compiled.bytecode.len() {
                out.push('\n');
            }
        }
    }
    out.push_str("};\n\n");

    let _ = writeln!(
        out,
        "static const u16 md04_string_offsets[{}] = {{",
        compiled.string_offsets.len().max(1)
    );
    if compiled.string_offsets.is_empty() {
        out.push_str("    0\n");
    } else {
        for (i, off) in compiled.string_offsets.iter().enumerate() {
            if i % 16 == 0 {
                out.push_str("    ");
            }
            let _ = write!(out, "{off}");
            if i + 1 < compiled.string_offsets.len() {
                out.push_str(", ");
            }
            if (i + 1) % 16 == 0 || i + 1 == compiled.string_offsets.len() {
                out.push('\n');
            }
        }
    }
    out.push_str("};\n\n");

    out.push_str("static const u8 md04_string_blob[MD04_STRING_BLOB_LEN] = {\n");
    if compiled.string_blob.is_empty() {
        out.push_str("    0x00\n");
    } else {
        for (i, b) in compiled.string_blob.iter().enumerate() {
            if i % 16 == 0 {
                out.push_str("    ");
            }
            let _ = write!(out, "0x{b:02X}");
            if i + 1 < compiled.string_blob.len() {
                out.push_str(", ");
            }
            if (i + 1) % 16 == 0 || i + 1 == compiled.string_blob.len() {
                out.push('\n');
            }
        }
    }
    out.push_str("};\n\n");
    out.push_str("#endif\n");
    out
}
