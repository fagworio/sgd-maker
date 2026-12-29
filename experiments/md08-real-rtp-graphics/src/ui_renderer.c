#include "ui_renderer.h"
#include "resource_mgr.h"
#include "save_sram.h"
#include <string.h>

u8 ui_calc_bar_filled(u8 width, u16 cur, u16 max_val) {
    if (max_val == 0 || cur == 0 || width == 0) return 0;
    u32 num = (u32)cur * (u32)width;
    u8 filled = (u8)((num + max_val - 1u) / max_val);
    if (filled > width) filled = width;
    return filled;
}

const char *ui_battle_state_code(const BattlerSlot *slot) {
    if (slot->dead) return "X";
    if (slot->poison_turns) return "P";
    if (slot->defending) return "D";
    return " ";
}

#if !defined(MD08_RUNTIME_HOST_TEST)
static void ui_draw_box_plane(VDPPlane plane, u16 ui_vram_tile, u8 x, u8 y, u8 w, u8 h) {
    u8 inner_h = (h > 2u) ? (u8)(h - 2u) : 1u;
    for (u8 dy = 0; dy < h; dy++) {
        for (u8 dx = 0; dx < w; dx++) {
            u8 t;
            if (dy == 0 && dx == 0) t = UI_TILE_TL;
            else if (dy == 0 && dx + 1 == w) t = UI_TILE_TR;
            else if (dy + 1 == h && dx == 0) t = UI_TILE_BL;
            else if (dy + 1 == h && dx + 1 == w) t = UI_TILE_BR;
            else if (dy == 0) t = UI_TILE_T;
            else if (dy + 1 == h) t = UI_TILE_B;
            else if (dx == 0) t = UI_TILE_L;
            else if (dx + 1 == w) t = UI_TILE_R;
            else if (!md08_ui_layout.bg_tiled) {
                /* P2.27: Use opaque solid PAL3[2] space tile so interior matches font background seamlessly
                 * with zero horizontal banding (UI-01) and zero map/tree bleed-through in dialogs (UI-10). */
                (void)inner_h;
                VDP_setTileMapXY(plane, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, TILE_FONT_INDEX), x + dx, y + dy);
                continue;
            } else {
                (void)inner_h;
                u8 grad = (u8)((dy - 1u) & 3u);
                t = (u8)(UI_TILE_BG0 + grad);
            }
            VDP_setTileMapXY(plane, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, ui_vram_tile + t), x + dx, y + dy);
        }
    }
}

void ui_draw_box(u16 ui_vram_tile, u8 x, u8 y, u8 w, u8 h) {
    ui_draw_box_plane(WINDOW, ui_vram_tile, x, y, w, h);
}

static void ui_draw_layout_box(u16 ui_vram_tile, Md08UiBox b) {
    ui_draw_box_plane(WINDOW, ui_vram_tile, b.x, b.y, b.w, b.h);
}

/* Renders ASCII (SGDK font) + 24 PT-BR accented glyphs (0x80..0x97) without destructive stripping. */
static void ui_draw_text_ext(VDPPlane plane, u16 font_ext_tile, const char *str, u8 x, u8 y) {
    if (!str) return;
    u8 cx = x;
    while (*str != '\0' && cx < 40u) {
        u8 b = (u8)(*str++);
        if (b >= 0x20u && b <= 0x7Eu) {
            u16 tile = (u16)(TILE_FONT_INDEX + (u16)(b - 0x20u));
            VDP_setTileMapXY(plane, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, tile), cx, y);
        } else if (b >= 0x80u && b < (u8)(0x80u + MD08_FONT_EXT_TILE_COUNT) && font_ext_tile != 0u) {
            u16 tile = (u16)(font_ext_tile + (u16)(b - 0x80u));
            VDP_setTileMapXY(plane, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, tile), cx, y);
        } else {
            u16 tile = (u16)(TILE_FONT_INDEX + (u16)(' ' - 0x20u));
            VDP_setTileMapXY(plane, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, tile), cx, y);
        }
        cx++;
    }
}

#define UI_DRAW_TEXT(str, x, y) ui_draw_text_ext(WINDOW, rt->resources.font_ext_vram_tile, (str), (x), (y))

/* Reusable key-value text layout helper: allocates available panel width dynamically
 * so long equipment/item names (e.g. "Leather Armor") are never truncated prematurely. */
static void ui_draw_kv_clipped(
    VDPPlane plane,
    u16 font_ext_tile,
    u8 x,
    u8 y,
    u8 max_w,
    const char *label,
    const char *value
) {
    char buf[40];
    if (max_w == 0 || max_w >= 40u) max_w = 38u;
    u8 vlen = value ? (u8)strlen(value) : 0u;
    u8 llen = label ? (u8)strlen(label) : 0u;
    u8 max_lbl = (vlen + 1u < max_w) ? (u8)(max_w - vlen - 1u) : 6u;
    if (max_lbl > 9u) max_lbl = 9u;
    if (max_lbl < 4u) max_lbl = 4u;
    u8 pos = 0;
    for (u8 i = 0; i < max_lbl && pos < max_w; i++) {
        buf[pos++] = (i < llen) ? label[i] : ' ';
    }
    if (pos < max_w) buf[pos++] = ' ';
    for (u8 i = 0; i < vlen && pos < max_w; i++) {
        buf[pos++] = value[i];
    }
    while (pos < max_w) buf[pos++] = ' ';
    buf[pos] = '\0';
    ui_draw_text_ext(plane, font_ext_tile, buf, x, y);
}

void ui_draw_bar(u16 ui_vram_tile, u8 x, u8 y, u8 w, u16 cur, u16 max_val, u8 fill_tile) {
    u8 filled = ui_calc_bar_filled(w, cur, max_val);
    for (u8 i = 0; i < w; i++) {
        u8 t = (i < filled) ? fill_tile : UI_TILE_BAR_BG;
        VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, ui_vram_tile + t), x + i, y);
    }
}

void ui_draw_cursor(u16 ui_vram_tile, u8 x, u8 y) {
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, ui_vram_tile + UI_TILE_CURSOR), x, y);
}

void ui_draw_system2_menu_cursor(u16 system2_vram_tile, u8 x, u8 y) {
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 1), x, y);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 0), x + 1, y);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 11), x, y + 1);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 10), x + 1, y + 1);
}

/* Reorganizes CRAM dynamically for full-screen menus/dialogs (PAL3=SystemB blue gradient,
 * PAL2=FaceSet 15-color BGR9) and restores exploration palettes cleanly on exit. */
void ui_set_face_palette(RuntimeState *rt, u8 enable) {
    if (enable && !rt->resources.face_pal_active) {
        PAL_setPalette(PAL3, md08_menu_system_pal, DMA);
        PAL_setColor(0, 0x0000);
#if MD08_FACE_COUNT > 0
        PAL_setPalette(PAL2, md08_face_pal, DMA);
#endif
        rt->resources.face_pal_active = 1;
    } else if (!enable && rt->resources.face_pal_active) {
        PAL_setPalette(PAL3, md08_system_palette, DMA);
        PAL_setPalette(PAL2, md08_explore_pal2, DMA);
        PAL_setColor(0, md08_explore_pal0[0]);
        rt->resources.face_pal_active = 0;
    }
}

/* Exact (face_name, face_index) lookup against compiled FaceSet catalog — zero modulo aliasing! */
static u8 ui_resolve_face_slot_by_name(const char *face_name, u8 face_index) {
#if MD08_FACE_COUNT > 0
    if (!face_name || face_name[0] == '\0') return 0xFFu;
    for (u16 i = 0; i < MD08_FACE_COUNT; i++) {
        if (md08_face_lookup[i].face_index == face_index &&
            strcmp(md08_face_lookup[i].face_name, face_name) == 0) {
            return md08_face_lookup[i].slot;
        }
    }
#else
    (void)face_name;
    (void)face_index;
#endif
    return 0xFFu;
}

static void ui_draw_face_on_demand(RuntimeState *rt, u8 vram_slot, u8 rom_face_slot, u8 tx, u8 ty) {
#if MD08_FACE_COUNT > 0
    if (rom_face_slot >= MD08_FACE_COUNT) return;
    if (!resource_ensure_face_vram_slot(&rt->resources, vram_slot, rom_face_slot)) return;
    u16 base = (u16)(rt->resources.face_vram_tile + (u16)vram_slot * MD08_FACE_TILES_PER_PORTRAIT);
    for (u8 dy = 0; dy < 6u; dy++) {
        for (u8 dx = 0; dx < 6u; dx++) {
            u16 tile = (u16)(base + dy * 6u + dx);
            VDP_setTileMapXY(
                WINDOW,
                TILE_ATTR_FULL(PAL2, TRUE, FALSE, FALSE, tile),
                (u8)(tx + dx),
                (u8)(ty + dy)
            );
        }
    }
#else
    (void)rt;
    (void)vram_slot;
    (void)rom_face_slot;
    (void)tx;
    (void)ty;
#endif
}

void ui_draw_face(u16 face_vram_tile, u8 vram_slot, u8 tx, u8 ty) {
#if MD08_FACE_COUNT > 0
    if (vram_slot >= 4u) return;
    u16 base = (u16)(face_vram_tile + (u16)vram_slot * MD08_FACE_TILES_PER_PORTRAIT);
    for (u8 dy = 0; dy < 6u; dy++) {
        for (u8 dx = 0; dx < 6u; dx++) {
            u16 tile = (u16)(base + dy * 6u + dx);
            VDP_setTileMapXY(
                WINDOW,
                TILE_ATTR_FULL(PAL2, TRUE, FALSE, FALSE, tile),
                (u8)(tx + dx),
                (u8)(ty + dy)
            );
        }
    }
#else
    (void)face_vram_tile;
    (void)vram_slot;
    (void)tx;
    (void)ty;
#endif
}

static const char *ui_member_status_text(const PartyMemberRuntime *m) {
    if (m->hp <= 0 || (m->status_flags & MD08_MEMBER_STATUS_KO)) return "KO";
    if (m->status_flags & MD08_MEMBER_STATUS_POISON) return "Poison";
    return md08_terms.normal_status;
}

static const char *ui_member_slot_label(const PartyMemberRuntime *m, u8 slot) {
    if (slot == EQUIP_SLOT_SHIELD && runtime_member_has_two_weapon(m)) {
        return runtime_equip_slot_label(EQUIP_SLOT_WEAPON);
    }
    return runtime_equip_slot_label(slot);
}

/* Draws the RM2K3 right-hand party panel (1..4 active members with 48x48 FaceSets,
 * title/nickname, LV, Status, HP/MP numeric values, and EXP/Next — no artificial HP/MP bars). */
static void ui_draw_party_panel(
    RuntimeState *rt,
    u8 highlight_cursor,
    u8 active_slot,
    u8 mark_slot
) {
    char line[32];
    u16 ui_tile = rt->resources.ui_vram_tile;
    const PartyRuntime *party = &rt->party;

    ui_draw_layout_box(ui_tile, md08_ui_layout.root_party_box);
    for (u8 i = 0; i < party->member_count && i < MD05_MAX_PARTY; i++) {
        const PartyMemberRuntime *m = &party->members[i];
        const Md08ActorDbEntry *db = runtime_actor_db_for(m);
        u8 base_y = (u8)(1u + i * 6u + (i > 0 ? 1u : 0u));
        if (base_y + 6u > 27u) base_y = (u8)(21u);
        u8 face_x = (m->row != 0) ? md08_ui_layout.root_face_back_x : md08_ui_layout.root_face_x;
        ui_draw_face_on_demand(rt, i, m->face_slot, face_x, base_y);
        if (highlight_cursor && active_slot == i) {
            ui_draw_cursor(ui_tile, (u8)(md08_ui_layout.root_party_box.x + 1u), (u8)(base_y + 2u));
        } else if (mark_slot == i) {
            UI_DRAW_TEXT("*", (u8)(md08_ui_layout.root_party_box.x + 1u), (u8)(base_y + 2u));
        }

        u8 tx = md08_ui_layout.root_text_x;
        const char *title = (db && db->title[0] != '\0') ? db->title : "";
        sprintf(line, "%-8.8s %-8.8s", db ? db->name : "Hero", title);
        UI_DRAW_TEXT(line, tx, base_y);
        sprintf(line, "LV%2u %-10.10s", (unsigned)m->level, ui_member_status_text(m));
        UI_DRAW_TEXT(line, tx, (u8)(base_y + 1u));
        sprintf(line, "HP %4d/%4u", (int)m->hp, (unsigned)m->max_hp);
        UI_DRAW_TEXT(line, tx, (u8)(base_y + 2u));
        sprintf(line, "MP %4d/%4u", (int)m->mp, (unsigned)m->max_mp);
        UI_DRAW_TEXT(line, tx, (u8)(base_y + 3u));
        sprintf(line, "E %5lu/%5lu", (unsigned long)m->exp, (unsigned long)runtime_member_next_level_exp(m));
        UI_DRAW_TEXT(line, tx, (u8)(base_y + 4u));
    }
}

void ui_render_explore_hud(const RuntimeState *rt) {
    (void)rt;
}

void ui_render_dialog_window(RuntimeState *rt) {
    EventVm *vm = &rt->vm;
    u16 ui_tile = rt->resources.ui_vram_tile;

    if (vm->state == VM_STATE_WAIT_DIALOG) {
        if (!rt->explore.dialog_open) {
            VDP_setWindowVPos(TRUE, 19);
            rt->explore.dialog_open = 1;
        }
        if (vm->dialog_needs_redraw) {
            u8 has_face = 0;
            ui_set_face_palette(rt, 1);
            VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
            ui_draw_box(ui_tile, 0, 19, 40, 9);
            if (vm->face_str_id < MD04_STRING_COUNT) {
                const char *fname = (const char *)&md04_string_blob[md04_string_offsets[vm->face_str_id]];
                u8 slot = ui_resolve_face_slot_by_name(fname, vm->face_index);
                if (slot != 0xFFu) {
                    has_face = 1;
                    ui_draw_face_on_demand(rt, 0, slot, 2, 20);
                }
            }
            const char *txt = vm->dialog_text ? (vm->dialog_text + vm->dialog_offset) : "";
            u8 text_x = has_face ? 9u : 2u;
            u8 max_cols = has_face ? 29u : 36u;
            char line[38];
            u8 row = 20;
            u16 pos = 0;
            while (txt[pos] != '\0' && row < 26) {
                u8 c = 0;
                while (txt[pos] != '\0' && txt[pos] != '\n' && c < max_cols) line[c++] = txt[pos++];
                line[c] = '\0';
                if (txt[pos] == '\n') pos++;
                UI_DRAW_TEXT(line, text_x, row++);
            }
            vm->dialog_needs_redraw = 0;
        }
    } else if (vm->state == VM_STATE_WAIT_CHOICE) {
        if (!rt->explore.dialog_open) {
            VDP_setWindowVPos(TRUE, 19);
            rt->explore.dialog_open = 1;
        }
        if (vm->dialog_needs_redraw) {
            ui_set_face_palette(rt, 1);
            VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
            ui_draw_box(ui_tile, 0, 19, 40, 9);
            for (u8 i = 0; i < vm->choice_count && i < MD04_MAX_CHOICES_PER_PROMPT; i++) {
                const char *lbl = (vm->choice_str_ids[i] < MD04_STRING_COUNT)
                    ? (const char *)&md04_string_blob[md04_string_offsets[vm->choice_str_ids[i]]]
                    : "";
                UI_DRAW_TEXT(lbl, 4, (u8)(20 + i));
                if (i == vm->choice_cursor) ui_draw_cursor(ui_tile, 2, (u8)(20 + i));
            }
            vm->dialog_needs_redraw = 0;
        }
    } else if (vm->state == VM_STATE_WAIT_INPUT_NUMBER) {
        if (!rt->explore.dialog_open) {
            VDP_setWindowVPos(TRUE, 19);
            rt->explore.dialog_open = 1;
        }
        if (vm->dialog_needs_redraw) {
            char buf[36];
            ui_set_face_palette(rt, 1);
            VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
            ui_draw_box(ui_tile, 0, 19, 40, 9);
            sprintf(buf, "Input Number (%u digits)", (unsigned)vm->input_number_digits);
            UI_DRAW_TEXT(buf, 2, 21);
            sprintf(buf, "%ld", (long)vm->input_number_value);
            UI_DRAW_TEXT(buf, 4, 23);
            vm->dialog_needs_redraw = 0;
        }
    } else if (rt->explore.dialog_open) {
        ui_set_face_palette(rt, 0);
        VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
        VDP_setWindowVPos(FALSE, 0);
        rt->explore.dialog_open = 0;
    }
}

void ui_render_menu_window(RuntimeState *rt) {
    if (!rt->menu.dirty) return;
    rt->menu.dirty = 0;
    char line[40];
    u16 ui_tile = rt->resources.ui_vram_tile;
    const PartyRuntime *party = &rt->party;
    u8 sel_m = (rt->menu.selected_member < party->member_count) ? rt->menu.selected_member : 0u;
    const PartyMemberRuntime *member = &party->members[sel_m];
    const Md08ActorDbEntry *db = runtime_actor_db_for(member);
    const Md05ActorSpec *actor = &md05_actors[member->actor_spec_index < MD05_ACTOR_COUNT ? member->actor_spec_index : 0u];

    ui_set_face_palette(rt, 1);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    if (rt->menu.page != MENU_SHOP_BUY && rt->menu.page != MENU_SHOP_SELL) {
        VDP_clearSprites();
        VDP_updateSprites(0, DMA);
    }

    /* === MENU.01: RM2K3 Root Menu (Compiled Layout + Data-Driven Commands + GOLD + 1..4 Party Members) === */
    if (rt->menu.page == MENU_ROOT || rt->menu.page == MENU_PICK_ACTOR || rt->menu.page == MENU_ORDER) {
        Md08UiBox cb = md08_ui_layout.root_cmd_box;
        Md08UiBox gb = md08_ui_layout.root_gold_box;
        ui_draw_layout_box(ui_tile, cb);
        u8 cmd_count = (u8)MD08_MENU_CMD_COUNT;
        for (u8 idx = 0; idx < cmd_count && idx < 10u; idx++) {
            u8 ry = (u8)(cb.y + 2u + idx * md08_ui_layout.root_cmd_row_step);
            if (ry + 1u >= (u8)(cb.y + cb.h)) break;
            const char *lbl = md08_menu_commands[idx].label;
            if (md08_menu_commands[idx].kind == MD_MENU_CMD_WAIT) {
                lbl = party->wait_mode ? md08_terms.wait_on_label : md08_terms.wait_off_label;
            }
            UI_DRAW_TEXT(lbl, (u8)(cb.x + 2u), ry);
            if (rt->menu.page == MENU_ROOT && rt->menu.cursor == idx) {
                ui_draw_cursor(ui_tile, (u8)(cb.x + 1u), ry);
            }
        }

        ui_draw_layout_box(ui_tile, gb);
        sprintf(line, "%5lu %-4.4s", (unsigned long)party->gold, md08_terms.gold);
        UI_DRAW_TEXT(line, (u8)(gb.x + 1u), (u8)(gb.y + 2u));
        if (rt->menu.msg[0] != '\0') {
            sprintf(line, "%-10.10s", rt->menu.msg);
            UI_DRAW_TEXT(line, (u8)(gb.x + 1u), (u8)(gb.y + 4u));
        }

        ui_draw_party_panel(
            rt,
            (u8)(rt->menu.page == MENU_PICK_ACTOR || rt->menu.page == MENU_ORDER),
            rt->menu.cursor,
            (rt->menu.page == MENU_ORDER) ? rt->menu.order_first_slot : 0xFFu
        );
        return;
    }

    /* === MENU.02: RM2K3 Inventory (Top Description + 2-Column Item List, no artificial footer) === */
    if (rt->menu.page == MENU_ITEM || rt->menu.page == MENU_ITEM_TARGET) {
        u8 items[MD08_MAX_RUNTIME_INV];
        u8 count = runtime_party_collect_inventory_items(party, items, (u8)MD08_MAX_RUNTIME_INV);
        if (rt->menu.page == MENU_ITEM_TARGET) {
            const Md08LdbItemSpec *it = &md08_ldb_items[rt->menu.pending_item_idx];
            ui_draw_box(ui_tile, 0, 0, 12, 8);
            sprintf(line, "%-10.10s", it->name);
            UI_DRAW_TEXT(line, 1, 2);
            sprintf(line, "Owned: %2u", (unsigned)party->inv_qty[rt->menu.pending_item_idx]);
            UI_DRAW_TEXT(line, 1, 5);
            ui_draw_box(ui_tile, 0, 8, 12, 20);
            if (rt->menu.msg[0] != '\0') {
                sprintf(line, "%-10.10s", rt->menu.msg);
                UI_DRAW_TEXT(line, 1, 10);
            }
            ui_draw_party_panel(rt, 1, rt->menu.cursor, 0xFFu);
            return;
        }
        /* Top description box matching RM2K3 (clean description only) */
        ui_draw_box(ui_tile, 0, 0, 40, 4);
        if (count > 0 && rt->menu.cursor < count) {
            sprintf(line, "%-36.36s", md08_ldb_items[items[rt->menu.cursor]].description);
            UI_DRAW_TEXT(line, 2, 1);
        }
        if (rt->menu.msg[0] != '\0') {
            sprintf(line, "%-36.36s", rt->menu.msg);
            UI_DRAW_TEXT(line, 2, 2);
        }
        /* Main 2-column item window */
        ui_draw_box(ui_tile, 0, 4, 40, 24);
        if (count > 0) {
            u8 cur_row = (u8)(rt->menu.cursor / 2u);
            u8 first_row = rt->menu.scroll;
            if (cur_row < first_row) first_row = cur_row;
            if (cur_row >= (u8)(first_row + 10u)) first_row = (u8)(cur_row - 9u);
            rt->menu.scroll = first_row;
            for (u8 r = 0; r < 10u; r++) {
                for (u8 col = 0; col < 2u; col++) {
                    u8 list_i = (u8)((first_row + r) * 2u + col);
                    if (list_i >= count) break;
                    u8 idx = items[list_i];
                    const Md08LdbItemSpec *it = &md08_ldb_items[idx];
                    u8 rx = (col == 0) ? 2u : 21u;
                    u8 ry = (u8)(6u + r * 2u);
                    sprintf(line, "%-13.13s:%2u", it->name, (unsigned)party->inv_qty[idx]);
                    UI_DRAW_TEXT(line, rx, ry);
                    if (rt->menu.cursor == list_i) {
                        ui_draw_cursor(ui_tile, (u8)(rx - 1u), ry);
                    }
                }
            }
        }
        return;
    }

    /* === MENU.03: RM2K3 Skills (Top Description + Actor Bar + 2-Column/List) === */
    if (rt->menu.page == MENU_SKILL || rt->menu.page == MENU_SKILL_TARGET) {
        if (rt->menu.page == MENU_SKILL_TARGET) {
            const Md05SkillSpec *sk = &md05_skills[rt->menu.pending_skill_id];
            ui_draw_box(ui_tile, 0, 0, 12, 28);
            sprintf(line, "%-10.10s", sk->name);
            UI_DRAW_TEXT(line, 1, 2);
            sprintf(line, "MP %3u", (unsigned)sk->mp_cost);
            UI_DRAW_TEXT(line, 1, 5);
            ui_draw_party_panel(rt, 1, rt->menu.cursor, 0xFFu);
            return;
        }
        ui_draw_box(ui_tile, 0, 0, 40, 4);
        sprintf(line, "%-10.10s LV%2u %-7.7s HP%4d MP%3d",
            db ? db->name : actor->name, (unsigned)member->level,
            ui_member_status_text(member), (int)member->hp, (int)member->mp);
        UI_DRAW_TEXT(line, 2, 1);
        if (rt->menu.msg[0] != '\0') {
            sprintf(line, "%-36.36s", rt->menu.msg);
            UI_DRAW_TEXT(line, 2, 2);
        } else if (actor->skill_count > 0 && rt->menu.cursor < actor->skill_count) {
            u16 sk_id = actor->skill_indices[rt->menu.cursor];
            if (sk_id < MD08_SKILL_DESC_COUNT && md08_skill_descs[sk_id][0] != '\0') {
                sprintf(line, "%-36.36s", md08_skill_descs[sk_id]);
                UI_DRAW_TEXT(line, 2, 2);
            }
        }
        ui_draw_box(ui_tile, 0, 4, 40, 24);
        if (actor->skill_count == 0) {
            UI_DRAW_TEXT("(No skills)", 3, 6);
        } else {
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 10u)) first = (u8)(rt->menu.cursor - 9u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 10u && (u8)(first + row) < actor->skill_count; row++) {
                u8 list_i = (u8)(first + row);
                u16 sk_id = actor->skill_indices[list_i];
                const Md05SkillSpec *sk = &md05_skills[sk_id];
                u8 ry = (u8)(6u + row * 2u);
                sprintf(line, "%-20.20s  %3u MP", sk->name, (unsigned)sk->mp_cost);
                UI_DRAW_TEXT(line, 3, ry);
                if (rt->menu.cursor == list_i) ui_draw_cursor(ui_tile, 2, ry);
            }
        }
        return;
    }

    /* === MENU.04: RM2K3 Equipment (Top Description, Stats Left, 5 Slots Right with two_weapon) === */
    if (rt->menu.page == MENU_EQUIP || rt->menu.page == MENU_EQUIP_PICK) {
        u8 picking = (u8)(rt->menu.page == MENU_EQUIP_PICK);
        u8 cand[MD08_MAX_RUNTIME_INV];
        u8 count = picking
            ? runtime_party_collect_member_slot_items(party, sel_m, rt->menu.equip_slot, cand, (u8)MD08_MAX_RUNTIME_INV)
            : 0u;
        u8 preview_idx = 0xFF;
        s16 da = 0, dd = 0, ds = 0, dg = 0;
        if (picking && rt->menu.cursor > 0 && (u8)(rt->menu.cursor - 1u) < count) {
            preview_idx = cand[rt->menu.cursor - 1u];
        }
        if (picking) {
            runtime_party_preview_member_equip_delta(party, sel_m, rt->menu.equip_slot, preview_idx, &da, &dd, &ds, &dg);
        }

        /* Top description window */
        ui_draw_box(ui_tile, 0, 0, 40, 4);
        if (!picking) {
            u8 sel_idx = member->equipped_slots[rt->menu.cursor];
            if (sel_idx < MD08_LDB_ITEM_COUNT) {
                sprintf(line, "%-36.36s", md08_ldb_items[sel_idx].description);
                UI_DRAW_TEXT(line, 2, 1);
            }
        } else if (preview_idx < MD08_LDB_ITEM_COUNT) {
            sprintf(line, "%-36.36s", md08_ldb_items[preview_idx].description);
            UI_DRAW_TEXT(line, 2, 1);
        }

        /* Mid-left: Actor + real ATK/DEF/INT/AGI */
        ui_draw_box(ui_tile, 0, 4, 15, 12);
        u16 cur_atk = (u16)(member->atk_base + runtime_member_atk_bonus(member));
        u16 cur_def = (u16)(member->def_base + runtime_member_def_bonus(member));
        u16 cur_spi = (u16)(member->spi_base + runtime_member_spi_bonus(member));
        u16 cur_agi = (u16)(member->agi_base + runtime_member_agi_bonus(member));
        UI_DRAW_TEXT(db ? db->name : actor->name, 2, 5);
        if (picking) {
            sprintf(line, "%-3.3s%3u>%3d%c", md08_terms.stat_labels[0], (unsigned)cur_atk, (int)cur_atk + (int)da, da > 0 ? '+' : (da < 0 ? '-' : '='));
            UI_DRAW_TEXT(line, 2, 7);
            sprintf(line, "%-3.3s%3u>%3d%c", md08_terms.stat_labels[1], (unsigned)cur_def, (int)cur_def + (int)dd, dd > 0 ? '+' : (dd < 0 ? '-' : '='));
            UI_DRAW_TEXT(line, 2, 9);
            sprintf(line, "%-3.3s%3u>%3d%c", md08_terms.stat_labels[2], (unsigned)cur_spi, (int)cur_spi + (int)ds, ds > 0 ? '+' : (ds < 0 ? '-' : '='));
            UI_DRAW_TEXT(line, 2, 11);
            sprintf(line, "%-3.3s%3u>%3d%c", md08_terms.stat_labels[3], (unsigned)cur_agi, (int)cur_agi + (int)dg, dg > 0 ? '+' : (dg < 0 ? '-' : '='));
            UI_DRAW_TEXT(line, 2, 13);
        } else {
            sprintf(line, "%-5.5s %4u", md08_terms.stat_labels[0], (unsigned)cur_atk);
            UI_DRAW_TEXT(line, 2, 7);
            sprintf(line, "%-5.5s %4u", md08_terms.stat_labels[1], (unsigned)cur_def);
            UI_DRAW_TEXT(line, 2, 9);
            sprintf(line, "%-5.5s %4u", md08_terms.stat_labels[2], (unsigned)cur_spi);
            UI_DRAW_TEXT(line, 2, 11);
            sprintf(line, "%-5.5s %4u", md08_terms.stat_labels[3], (unsigned)cur_agi);
            UI_DRAW_TEXT(line, 2, 13);
        }

        /* Mid-right: 5 Equipment slots (2nd slot shows Weapon when actor has two_weapon) */
        ui_draw_layout_box(ui_tile, md08_ui_layout.equip_slots_box);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = member->equipped_slots[s];
            const char *eq_name = (idx < MD08_LDB_ITEM_COUNT) ? md08_ldb_items[idx].name : "";
            u8 ry = (u8)(5u + s * 2u);
            ui_draw_kv_clipped(
                WINDOW,
                rt->resources.font_ext_vram_tile,
                17,
                ry,
                22,
                ui_member_slot_label(member, s),
                eq_name
            );
            if (!picking && rt->menu.cursor == s) {
                ui_draw_cursor(ui_tile, 16, ry);
            } else if (picking && rt->menu.equip_slot == s) {
                UI_DRAW_TEXT("*", 16, ry);
            }
        }

        /* Bottom: Compatible equipment list */
        ui_draw_box(ui_tile, 0, 16, 40, 12);
        if (picking) {
            u8 total = (u8)(count + 1u);
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 5u)) first = (u8)(rt->menu.cursor - 4u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 5u && (u8)(first + row) < total; row++) {
                u8 list_i = (u8)(first + row);
                u8 ry = (u8)(17u + row * 2u);
                if (list_i == 0) {
                    UI_DRAW_TEXT("(Unequip)", 3, ry);
                } else {
                    u8 idx = cand[list_i - 1u];
                    sprintf(line, "%-18.18s :%2u", md08_ldb_items[idx].name, (unsigned)party->inv_qty[idx]);
                    UI_DRAW_TEXT(line, 3, ry);
                }
                if (rt->menu.cursor == list_i) ui_draw_cursor(ui_tile, 2, ry);
            }
        }
        return;
    }

    /* === MENU.05: RM2K3 Status (Identity by actor_id + Nickname + Class + Real Curves + 5 Slots) === */
    if (rt->menu.page == MENU_STATUS) {
        ui_draw_box(ui_tile, 0, 0, 15, 22);
        ui_draw_face_on_demand(rt, 0, member->face_slot, 2, 2);
        UI_DRAW_TEXT("Name", 2, 9);
        sprintf(line, " %-11.11s", db ? db->name : actor->name);
        UI_DRAW_TEXT(line, 2, 10);
        UI_DRAW_TEXT("Class", 2, 12);
        sprintf(line, " %-11.11s", db ? db->class_name : "Hero");
        UI_DRAW_TEXT(line, 2, 13);
        UI_DRAW_TEXT("Title", 2, 15);
        sprintf(line, " %-11.11s", (db && db->title[0] != '\0') ? db->title : "");
        UI_DRAW_TEXT(line, 2, 16);
        UI_DRAW_TEXT("Status", 2, 18);
        sprintf(line, " %-11.11s", ui_member_status_text(member));
        UI_DRAW_TEXT(line, 2, 19);
        sprintf(line, "%-5.5s:%-5.5s", md08_terms.row_label, member->row ? "Back" : "Front");
        UI_DRAW_TEXT(line, 2, 20);

        ui_draw_box(ui_tile, 0, 22, 15, 6);
        sprintf(line, "%7lu %-4.4s", (unsigned long)party->gold, md08_terms.gold);
        UI_DRAW_TEXT(line, 2, 24);

        /* Right top: Level / HP / MP / EXP / Next */
        ui_draw_layout_box(ui_tile, md08_ui_layout.status_top_box);
        sprintf(line, "%-5.5s %4u", md08_terms.level_label, (unsigned)member->level);
        UI_DRAW_TEXT(line, 17, 1);
        sprintf(line, "HP    %4d / %4u", (int)member->hp, (unsigned)member->max_hp);
        UI_DRAW_TEXT(line, 17, 3);
        sprintf(line, "MP    %4d / %4u", (int)member->mp, (unsigned)member->max_mp);
        UI_DRAW_TEXT(line, 17, 4);
        sprintf(line, "EXP   %6lu", (unsigned long)member->exp);
        UI_DRAW_TEXT(line, 17, 6);
        sprintf(line, "Next  %6lu", (unsigned long)runtime_member_next_level_exp(member));
        UI_DRAW_TEXT(line, 17, 7);

        /* Right mid: ATK/DEF/INT/AGI */
        ui_draw_layout_box(ui_tile, md08_ui_layout.status_stats_box);
        sprintf(line, "%-8.8s %4u", md08_terms.stat_labels[0], (unsigned)(member->atk_base + runtime_member_atk_bonus(member)));
        UI_DRAW_TEXT(line, 17, 10);
        sprintf(line, "%-8.8s %4u", md08_terms.stat_labels[1], (unsigned)(member->def_base + runtime_member_def_bonus(member)));
        UI_DRAW_TEXT(line, 17, 11);
        sprintf(line, "%-8.8s %4u", md08_terms.stat_labels[2], (unsigned)(member->spi_base + runtime_member_spi_bonus(member)));
        UI_DRAW_TEXT(line, 17, 13);
        sprintf(line, "%-8.8s %4u", md08_terms.stat_labels[3], (unsigned)(member->agi_base + runtime_member_agi_bonus(member)));
        UI_DRAW_TEXT(line, 17, 14);

        /* Right bottom: 5 Equipment slots (dynamic width avoids truncating "Leather Armor") */
        ui_draw_layout_box(ui_tile, md08_ui_layout.status_equip_box);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = member->equipped_slots[s];
            const char *eq_name = (idx < MD08_LDB_ITEM_COUNT) ? md08_ldb_items[idx].name : "";
            ui_draw_kv_clipped(
                WINDOW,
                rt->resources.font_ext_vram_tile,
                (u8)(md08_ui_layout.status_equip_box.x + 1u),
                (u8)(md08_ui_layout.status_equip_box.y + 1u + s),
                (u8)(md08_ui_layout.status_equip_box.w - 2u),
                ui_member_slot_label(member, s),
                eq_name
            );
        }
        return;
    }

    /* === MENU.12: RM2K3 Save / Load (3 Files + ALL 4 Party FaceSets Visible!) === */
    if (rt->menu.page == MENU_SAVE || rt->menu.page == MENU_LOAD) {
        ui_draw_box(ui_tile, 0, 0, 40, 3);
        UI_DRAW_TEXT((rt->menu.page == MENU_SAVE) ? md08_terms.save_msg : md08_terms.load_msg, 2, 1);
        for (u8 s = 0; s < MD08_SRAM_SLOTS; s++) {
            u8 by = (u8)(3u + s * 8u);
            ui_draw_box(ui_tile, 0, by, 40, 8);
            SramSlotSummary sum = md07_sram_peek(s);
            sprintf(line, "%s %u", md08_terms.file_label, (unsigned)(s + 1));
            UI_DRAW_TEXT(line, 3, (u8)(by + 1u));
            if (sum.status == SRAM_OK) {
                sprintf(line, "LV%2u HP%4d", (unsigned)sum.level, (int)sum.hp);
                UI_DRAW_TEXT(line, 3, (u8)(by + 3u));
                sprintf(line, "%lu %s", (unsigned long)sum.gold, md08_terms.gold);
                UI_DRAW_TEXT(line, 3, (u8)(by + 5u));
                for (u8 m = 0; m < sum.member_count && m < 4u; m++) {
                    ui_draw_face_on_demand(rt, m, sum.face_slots[m], (u8)(14u + m * 6u), (u8)(by + 1u));
                }
            } else if (sum.status == SRAM_EMPTY) {
                UI_DRAW_TEXT("(Empty)", 3, (u8)(by + 3u));
            } else {
                UI_DRAW_TEXT("(Corrupt)", 3, (u8)(by + 3u));
            }
            if (rt->menu.cursor == s) ui_draw_cursor(ui_tile, 1, (u8)(by + 1u));
        }
        return;
    }

    /* === MENU.07: RM2K3 Shop (Buy / Sell / Leave + Real LDB Terms & Prices) === */
    if (rt->menu.page == MENU_SHOP || rt->menu.page == MENU_SHOP_BUY || rt->menu.page == MENU_SHOP_SELL) {
        ui_draw_layout_box(ui_tile, md08_ui_layout.shop_header_box);
        if (rt->menu.page == MENU_SHOP) {
            UI_DRAW_TEXT(md08_terms.shop_greeting, 2, 1);
            ui_draw_layout_box(ui_tile, md08_ui_layout.shop_cmd_box);
            const char *sopts[3] = { md08_terms.shop_buy, md08_terms.shop_sell, md08_terms.shop_leave };
            for (u8 i = 0; i < 3u; i++) {
                UI_DRAW_TEXT(sopts[i], 3, (u8)(6u + i * 3u));
                if (rt->menu.cursor == i) ui_draw_cursor(ui_tile, 2, (u8)(6u + i * 3u));
            }
            ui_draw_layout_box(ui_tile, md08_ui_layout.shop_gold_box);
            sprintf(line, "%8lu %s", (unsigned long)party->gold, md08_terms.gold);
            UI_DRAW_TEXT(line, 18, 8);
        } else {
            u8 list[MD08_MAX_RUNTIME_INV];
            u8 count = 0;
            if (rt->menu.page == MENU_SHOP_BUY) {
                count = rt->menu.shop_goods_count;
                for (u8 i = 0; i < count; i++) list[i] = rt->menu.shop_goods[i];
            } else {
                count = runtime_party_collect_inventory_items(party, list, (u8)MD08_MAX_RUNTIME_INV);
            }
            /* P2.27.1: Data-driven 6-panel RM2K3 Shop Layout (all boxes from md08_ui_layout) */
            Md08UiBox dbx = md08_ui_layout.shop_desc_box;
            Md08UiBox lbx = md08_ui_layout.shop_list_box;
            Md08UiBox pbx = md08_ui_layout.shop_party_box;
            Md08UiBox obx = md08_ui_layout.shop_owned_box;
            Md08UiBox gbx = md08_ui_layout.shop_buy_gold_box;
            Md08UiBox mbx = md08_ui_layout.shop_msg_box;

            ui_draw_layout_box(ui_tile, dbx);
            u8 sel_item = (count > 0 && rt->menu.cursor < count) ? list[rt->menu.cursor] : 0xFFu;
            if (sel_item < MD08_LDB_ITEM_COUNT) {
                sprintf(line, "%-36.36s", md08_ldb_items[sel_item].description);
                UI_DRAW_TEXT(line, (u8)(dbx.x + 2u), (u8)(dbx.y + 1u));
            }
            /* Left: Goods list */
            ui_draw_layout_box(ui_tile, lbx);
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 7u)) first = (u8)(rt->menu.cursor - 6u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 7u && (u8)(first + row) < count; row++) {
                u8 li = (u8)(first + row);
                u8 idx = list[li];
                const Md08LdbItemSpec *it = &md08_ldb_items[idx];
                u16 pr = (rt->menu.page == MENU_SHOP_BUY) ? it->price : (u16)(it->price / 2u);
                u8 ry = (u8)(lbx.y + 2u + row * 2u);
                sprintf(line, "%-13.13s %4u", it->name, (unsigned)pr);
                UI_DRAW_TEXT(line, (u8)(lbx.x + 3u), ry);
                if (rt->menu.cursor == li) ui_draw_cursor(ui_tile, (u8)(lbx.x + 2u), ry);
            }
            /* Right-top: Real CharSet 24x32 thumbnails (hardware sprites) + equip indicator underneath */
            ui_draw_layout_box(ui_tile, pbx);
            u8 shop_spr = 0;
            for (u8 m = 0; m < party->member_count && m < MD05_MAX_PARTY; m++) {
                s8 cmp = (sel_item < MD08_LDB_ITEM_COUNT)
                    ? runtime_member_shop_equip_compare(party, m, sel_item)
                    : -2;
                const char *tag = (cmp == -2) ? "--" : (cmp == 2 ? "EQ" : (cmp > 0 ? "UP" : (cmp < 0 ? "DN" : "OK")));
                u8 tx = (u8)(pbx.x + 1u + m * 3u + (m > 1u ? 1u : 0u));
                UI_DRAW_TEXT(tag, tx, (u8)(pbx.y + pbx.h - 2u));
#if MD08_SHOP_THUMB_COUNT > 0
                const Md08ActorDbEntry *mdb = runtime_actor_db_for(&party->members[m]);
                if (mdb && mdb->char_thumb_slot < MD08_SHOP_THUMB_COUNT) {
                    u16 base_vram = (u16)(rt->resources.face_vram_tile + (u16)m * MD08_SHOP_THUMB_TILES);
                    u8 cache_tag = (u8)(0x80u | mdb->char_thumb_slot);
                    if (rt->resources.loaded_face_rom_slot[m] != cache_tag) {
                        VDP_loadTileData(
                            (const u32 *)md08_shop_thumb_tiles[mdb->char_thumb_slot],
                            base_vram,
                            MD08_SHOP_THUMB_TILES,
                            DMA
                        );
                        resource_telemetry_record_dma(&rt->resources.telemetry, (u16)(MD08_SHOP_THUMB_TILES * MD_VRAM_TILE_BYTES));
                        rt->resources.loaded_face_rom_slot[m] = cache_tag;
                    }
                    s16 sx = (s16)((pbx.x + 1u) * 8u + m * 28u);
                    s16 sy = (s16)((pbx.y + 1u) * 8u);
                    VDP_setSpriteFull(
                        shop_spr,
                        sx,
                        sy,
                        SPRITE_SIZE(3, 4),
                        TILE_ATTR_FULL(PAL2, TRUE, FALSE, FALSE, base_vram),
                        (u8)(shop_spr + 1u)
                    );
                    shop_spr++;
                }
#endif
            }
            if (shop_spr > 0) {
                VDP_setSpriteLink((u8)(shop_spr - 1u), 0);
                VDP_updateSprites(shop_spr, DMA);
                resource_telemetry_record_dma(&rt->resources.telemetry, (u16)((u16)shop_spr * MD_SAT_ENTRY_BYTES));
            } else {
                VDP_clearSprites();
                VDP_updateSprites(0, DMA);
            }
            /* Right-mid: Possessed & Equipped counters (LDB Terms) */
            ui_draw_layout_box(ui_tile, obx);
            if (sel_item < MD08_LDB_ITEM_COUNT) {
                sprintf(line, "%-8.8s %3u", md08_terms.owned_label, (unsigned)party->inv_qty[sel_item]);
                UI_DRAW_TEXT(line, (u8)(obx.x + 2u), (u8)(obx.y + 2u));
                sprintf(line, "%-8.8s %3u", md08_terms.equipped_label, (unsigned)runtime_party_count_equipped_item(party, sel_item));
                UI_DRAW_TEXT(line, (u8)(obx.x + 2u), (u8)(obx.y + 4u));
            }
            /* Right-bottom: Gold */
            ui_draw_layout_box(ui_tile, gbx);
            sprintf(line, "%7lu %-4.4s", (unsigned long)party->gold, md08_terms.gold);
            UI_DRAW_TEXT(line, (u8)(gbx.x + 2u), (u8)(gbx.y + 2u));
            /* Bottom: Contextual vendor message from LDB Terms */
            ui_draw_layout_box(ui_tile, mbx);
            const char *default_msg = (rt->menu.page == MENU_SHOP_BUY)
                ? md08_terms.shop_buy_select
                : md08_terms.shop_sell_select;
            if (rt->menu.msg[0] != '\0') {
                sprintf(line, "%-36.36s", rt->menu.msg);
                UI_DRAW_TEXT(line, (u8)(mbx.x + 2u), (u8)(mbx.y + 2u));
            } else {
                sprintf(line, "%-36.36s", default_msg);
                UI_DRAW_TEXT(line, (u8)(mbx.x + 2u), (u8)(mbx.y + 2u));
            }
        }
        return;
    }

    /* === MENU.08: RM2K3 Inn (Compiled Layout + Real LDB Terms) === */
    if (rt->menu.page == MENU_INN) {
        ui_draw_layout_box(ui_tile, md08_ui_layout.inn_msg_box);
        sprintf(line, "%s %u %s", md08_terms.inn_greeting_1, (unsigned)rt->menu.inn_price, md08_terms.gold);
        UI_DRAW_TEXT(line, 2, 2);
        sprintf(line, "%-34.34s", md08_terms.inn_greeting_2);
        UI_DRAW_TEXT(line, 2, 4);
        sprintf(line, "%8lu %s", (unsigned long)party->gold, md08_terms.gold);
        UI_DRAW_TEXT(line, 2, 6);
        ui_draw_layout_box(ui_tile, md08_ui_layout.inn_choice_box);
        UI_DRAW_TEXT(md08_terms.inn_accept, 3, 11);
        UI_DRAW_TEXT(md08_terms.inn_cancel, 3, 14);
        ui_draw_cursor(ui_tile, 2, (rt->menu.cursor == 0) ? 11u : 14u);
    }
}

/* === MENU.10: RM2K3 Title Screen (Real Title graphic on BG_B + command window on BG_A, zero SGD Maker branding) === */
void ui_render_title_screen(RuntimeState *rt) {
    u16 ui_tile = rt->resources.ui_vram_tile;
    u8 has_save = md07_sram_has_any_valid_save();
    VDP_setWindowVPos(FALSE, 0);
    VDP_clearPlane(BG_A, TRUE);
    VDP_clearPlane(BG_B, TRUE);
#if MD08_HAS_TITLE_GFX
    for (u8 ty = 0; ty < 28u; ty++) {
        for (u8 tx = 0; tx < 40u; tx++) {
            u16 w = md08_title_map[(u16)ty * 40u + tx];
            u16 tid = (u16)(rt->resources.title_vram_tile + (w & 0x07FFu));
            u8 hf = (u8)((w >> 11) & 1u);
            u8 vf = (u8)((w >> 12) & 1u);
            VDP_setTileMapXY(BG_B, TILE_ATTR_FULL(PAL0, FALSE, vf, hf, tid), tx, ty);
        }
    }
#endif
    Md08UiBox tb = md08_ui_layout.title_cmd_box;
    ui_draw_box_plane(BG_A, ui_tile, tb.x, tb.y, tb.w, tb.h);
    VDP_drawTextBG(BG_A, md08_terms.new_game, (u8)(tb.x + 3u), (u8)(tb.y + 2u));
    VDP_drawTextBG(BG_A, has_save ? md08_terms.load_game : "(No Save)", (u8)(tb.x + 3u), (u8)(tb.y + 4u));
    VDP_drawTextBG(BG_A, md08_terms.exit_game, (u8)(tb.x + 3u), (u8)(tb.y + 6u));
    VDP_setTileMapXY(
        BG_A,
        TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, ui_tile + UI_TILE_CURSOR),
        (u8)(tb.x + 2u),
        (u8)(tb.y + 2u + rt->title_cursor * 2u)
    );
}

/* === MENU.13: RM2K3 Game Over Screen === */
void ui_render_gameover_screen(RuntimeState *rt) {
    u16 ui_tile = rt->resources.ui_vram_tile;
    ui_set_face_palette(rt, 1);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    if (rt->menu.page != MENU_SHOP_BUY && rt->menu.page != MENU_SHOP_SELL) {
        VDP_clearSprites();
        VDP_updateSprites(0, DMA);
    }
    ui_draw_layout_box(ui_tile, md08_ui_layout.gameover_box);
    UI_DRAW_TEXT("G A M E   O V E R", (u8)(md08_ui_layout.gameover_box.x + 4u), (u8)(md08_ui_layout.gameover_box.y + 3u));
}
#endif
