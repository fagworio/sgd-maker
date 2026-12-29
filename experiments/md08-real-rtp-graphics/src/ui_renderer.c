#include "ui_renderer.h"
#include "save_sram.h"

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
void ui_draw_box(u16 ui_vram_tile, u8 x, u8 y, u8 w, u8 h) {
    for (u8 dy = 0; dy < h; dy++) {
        for (u8 dx = 0; dx < w; dx++) {
            u8 t = (u8)(UI_TILE_BG0 + ((dy * 4) / h));
            if (dy == 0 && dx == 0) t = UI_TILE_TL;
            else if (dy == 0 && dx + 1 == w) t = UI_TILE_TR;
            else if (dy + 1 == h && dx == 0) t = UI_TILE_BL;
            else if (dy + 1 == h && dx + 1 == w) t = UI_TILE_BR;
            else if (dy == 0) t = UI_TILE_T;
            else if (dy + 1 == h) t = UI_TILE_B;
            else if (dx == 0) t = UI_TILE_L;
            else if (dx + 1 == w) t = UI_TILE_R;
            VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, ui_vram_tile + t), x + dx, y + dy);
        }
    }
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

void ui_set_face_palette(RuntimeState *rt, u8 enable) {
#if MD08_FACE_COUNT > 0
    if (enable && !rt->resources.face_pal_active) {
        PAL_setPalette(PAL2, md08_face_pal, DMA);
        rt->resources.face_pal_active = 1;
    } else if (!enable && rt->resources.face_pal_active) {
        PAL_setPalette(PAL2, md08_explore_pal2, DMA);
        rt->resources.face_pal_active = 0;
    }
#else
    (void)rt;
    (void)enable;
#endif
}

void ui_draw_face(u16 face_vram_tile, u8 face_slot, u8 tx, u8 ty) {
#if MD08_FACE_COUNT > 0
    if (face_slot >= MD08_FACE_COUNT) return;
    u16 base = (u16)(face_vram_tile + (u16)face_slot * MD08_FACE_TILES_PER_PORTRAIT);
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
    (void)face_slot;
    (void)tx;
    (void)ty;
#endif
}

static const char *ui_member_status_text(const PartyMemberRuntime *m) {
    if (m->hp <= 0 || (m->status_flags & MD08_MEMBER_STATUS_KO)) return "KO";
    if (m->status_flags & MD08_MEMBER_STATUS_POISON) return "Poison";
    return md08_terms.normal_status;
}

static const char *ui_item_kind_tag(const Md08LdbItemSpec *it) {
    switch (it->kind) {
        case ITEM_KIND_MEDICINE:
            if (it->hp_restore > 0) return "[HP]";
            if (it->mp_restore > 0) return "[MP]";
            if (it->cures_poison)   return "[CR]";
            return "[MD]";
        case ITEM_KIND_WEAPON:    return "[WP]";
        case ITEM_KIND_SHIELD:    return "[SH]";
        case ITEM_KIND_ARMOR:     return "[AR]";
        case ITEM_KIND_HELMET:    return "[HL]";
        case ITEM_KIND_ACCESSORY: return "[AC]";
        default:                  return "[IT]";
    }
}

/* Draws the RM2K3 right-hand party panel (1..4 active members with 48x48 FaceSets). */
static void ui_draw_party_panel(
    const RuntimeState *rt,
    u8 highlight_cursor,
    u8 active_slot,
    u8 mark_slot
) {
    char line[32];
    u16 ui_tile = rt->resources.ui_vram_tile;
    u16 sys2_tile = rt->resources.system2_vram_tile;
    u16 face_tile = rt->resources.face_vram_tile;
    const PartyRuntime *party = &rt->party;

    ui_draw_box(ui_tile, 13, 1, 26, 26);
    for (u8 i = 0; i < party->member_count && i < MD05_MAX_PARTY; i++) {
        const PartyMemberRuntime *m = &party->members[i];
        const Md05ActorSpec *actor = &md05_actors[m->actor_spec_index < MD05_ACTOR_COUNT ? m->actor_spec_index : 0u];
        u8 base_y = (u8)(2u + i * 6u);
        u8 face_x = (m->row != 0) ? 16u : 15u; /* Back row indents right like RM2K3! */
        ui_draw_face(face_tile, m->face_slot, face_x, base_y);
        if (highlight_cursor && active_slot == i) {
            ui_draw_system2_menu_cursor(sys2_tile, 13, (u8)(base_y + 2u));
        } else if (mark_slot == i) {
            ui_draw_cursor(ui_tile, 14, (u8)(base_y + 2u));
        }

        u8 tx = 22u;
        sprintf(line, "%-9.9s %s", actor->name, (m->row != 0) ? "[BK]" : "[FR]");
        VDP_drawTextBG(WINDOW, line, tx, base_y);
        sprintf(line, "L%2u %-7.7s", (unsigned)m->level, ui_member_status_text(m));
        VDP_drawTextBG(WINDOW, line, tx, (u8)(base_y + 1u));
        sprintf(line, "H%3d/%3u", (int)m->hp, (unsigned)m->max_hp);
        VDP_drawTextBG(WINDOW, line, tx, (u8)(base_y + 2u));
        ui_draw_bar(ui_tile, tx, (u8)(base_y + 3u), 15, (u16)(m->hp > 0 ? m->hp : 0), m->max_hp, UI_TILE_BAR_HP);
        sprintf(line, "M%3d/%3u", (int)m->mp, (unsigned)m->max_mp);
        VDP_drawTextBG(WINDOW, line, tx, (u8)(base_y + 4u));
        ui_draw_bar(ui_tile, tx, (u8)(base_y + 5u), 15, (u16)(m->mp > 0 ? m->mp : 0), m->max_mp, UI_TILE_BAR_MP);
    }
}

static void ui_draw_member_footer(u16 ui_tile, const PartyRuntime *party, u8 member_slot, const char *msg) {
    char line[38];
    u8 idx = (member_slot < party->member_count) ? member_slot : 0u;
    const PartyMemberRuntime *m = &party->members[idx];
    const Md05ActorSpec *actor = &md05_actors[m->actor_spec_index < MD05_ACTOR_COUNT ? m->actor_spec_index : 0u];
    ui_draw_box(ui_tile, 1, 21, 38, 6);
    sprintf(
        line,
        "%-8.8s L%2u HP:%3d/%3u MP:%3d/%3u",
        actor->name,
        (unsigned)m->level,
        (int)m->hp,
        (unsigned)m->max_hp,
        (int)m->mp,
        (unsigned)m->max_mp
    );
    VDP_drawTextBG(WINDOW, line, 3, 22);
    ui_draw_bar(ui_tile, 3, 23, 14, (u16)(m->hp > 0 ? m->hp : 0), m->max_hp, UI_TILE_BAR_HP);
    ui_draw_bar(ui_tile, 20, 23, 12, (u16)(m->mp > 0 ? m->mp : 0), m->max_mp, UI_TILE_BAR_MP);
    if (msg && msg[0] != '\0') {
        sprintf(line, "%-34.34s", msg);
        VDP_drawTextBG(WINDOW, line, 3, 25);
    }
}

void ui_render_explore_hud(const RuntimeState *rt) {
#ifdef QA_SHOW_EXPLORE_HUD
    if (rt->menu.page == MENU_NONE) {
        char hud[38];
        ui_draw_box(rt->resources.ui_vram_tile, 2, 2, 36, 4);
        sprintf(
            hud,
            "LV%u HP:%03d/%03u MP:%02d/%02u G:%03lu",
            (unsigned)rt->party.level,
            (int)rt->party.hp,
            (unsigned)rt->party.max_hp,
            (int)rt->party.mp,
            (unsigned)rt->party.max_mp,
            (unsigned long)rt->party.gold
        );
        VDP_drawTextBG(WINDOW, hud, 4, 3);
        ui_draw_bar(rt->resources.ui_vram_tile, 4, 4, 9, (u16)(rt->party.hp > 0 ? rt->party.hp : 0), rt->party.max_hp, UI_TILE_BAR_HP);
        ui_draw_bar(rt->resources.ui_vram_tile, 15, 4, 7, (u16)(rt->party.mp > 0 ? rt->party.mp : 0), rt->party.max_mp, UI_TILE_BAR_MP);
    }
#else
    (void)rt;
#endif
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
            VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
            ui_draw_box(ui_tile, 1, 19, 38, 8);
            if (vm->face_str_id < MD04_STRING_COUNT) {
                const char *fname = (const char *)&md04_string_blob[md04_string_offsets[vm->face_str_id]];
                if (fname[0] != '\0') {
                    has_face = 1;
                    ui_set_face_palette(rt, 1);
                    if (MD08_FACE_COUNT > 0) {
                        u8 slot = (u8)(vm->face_index % MD08_FACE_COUNT);
                        ui_draw_face(rt->resources.face_vram_tile, slot, 2, 20);
                    }
                }
            }
            const char *txt = vm->dialog_text ? (vm->dialog_text + vm->dialog_offset) : "";
            u8 text_x = has_face ? 9u : 3u;
            u8 max_cols = has_face ? 28u : 34u;
            char line[36];
            u8 row = 20;
            u16 pos = 0;
            while (txt[pos] != '\0' && row < 25) {
                u8 c = 0;
                while (txt[pos] != '\0' && txt[pos] != '\n' && c < max_cols) line[c++] = txt[pos++];
                line[c] = '\0';
                if (txt[pos] == '\n') pos++;
                VDP_drawTextBG(WINDOW, line, text_x, row++);
            }
            VDP_drawTextBG(WINDOW, "[A: NEXT]", 29, 25);
            vm->dialog_needs_redraw = 0;
        }
    } else if (vm->state == VM_STATE_WAIT_CHOICE) {
        if (!rt->explore.dialog_open) {
            VDP_setWindowVPos(TRUE, 19);
            rt->explore.dialog_open = 1;
        }
        if (vm->dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
            ui_draw_box(ui_tile, 1, 19, 38, 8);
            for (u8 i = 0; i < vm->choice_count && i < MD04_MAX_CHOICES_PER_PROMPT; i++) {
                const char *lbl = (vm->choice_str_ids[i] < MD04_STRING_COUNT)
                    ? (const char *)&md04_string_blob[md04_string_offsets[vm->choice_str_ids[i]]]
                    : "";
                VDP_drawTextBG(WINDOW, lbl, 5, 20 + i);
                if (i == vm->choice_cursor) ui_draw_cursor(ui_tile, 3, 20 + i);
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
            VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
            ui_draw_box(ui_tile, 1, 19, 38, 8);
            sprintf(buf, "INPUT NUMBER (%u DIGITS)", (unsigned)vm->input_number_digits);
            VDP_drawTextBG(WINDOW, buf, 3, 21);
            sprintf(buf, "VALUE: %ld", (long)vm->input_number_value);
            VDP_drawTextBG(WINDOW, buf, 3, 22);
            VDP_drawTextBG(WINDOW, "[UP/DN: EDIT  A: OK]", 3, 25);
            vm->dialog_needs_redraw = 0;
        }
    } else if (rt->explore.dialog_open) {
        ui_set_face_palette(rt, 0);
        VDP_clearTextAreaBG(WINDOW, 0, 19, 40, 9);
#ifdef QA_SHOW_EXPLORE_HUD
        VDP_setWindowVPos(FALSE, 6);
#else
        VDP_setWindowVPos(FALSE, 0);
#endif
        rt->explore.dialog_open = 0;
    }
}

void ui_render_menu_window(RuntimeState *rt) {
    if (!rt->menu.dirty) return;
    rt->menu.dirty = 0;
    char line[38];
    u16 ui_tile = rt->resources.ui_vram_tile;
    u16 sys2_tile = rt->resources.system2_vram_tile;
    const PartyRuntime *party = &rt->party;
    u8 sel_m = (rt->menu.selected_member < party->member_count) ? rt->menu.selected_member : 0u;
    const PartyMemberRuntime *member = &party->members[sel_m];
    const Md05ActorSpec *actor = &md05_actors[member->actor_spec_index < MD05_ACTOR_COUNT ? member->actor_spec_index : 0u];

    ui_set_face_palette(rt, 1);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);

    /* === P2.19: RM2K3 Root Menu (Data-Driven Commands + 1..4 Party Members with 48x48 FaceSets) === */
    if (rt->menu.page == MENU_ROOT || rt->menu.page == MENU_PICK_ACTOR || rt->menu.page == MENU_ORDER) {
        ui_draw_box(ui_tile, 1, 1, 12, 20);
        u8 cmd_count = (u8)MD08_MENU_CMD_COUNT;
        for (u8 idx = 0; idx < cmd_count && idx < 9u; idx++) {
            u8 ry = (u8)(2u + idx * 2u);
            const char *lbl = md08_menu_commands[idx].label;
            if (md08_menu_commands[idx].kind == MD_MENU_CMD_WAIT) {
                lbl = party->wait_mode ? "Wait ON" : "Wait OFF";
            }
            VDP_drawTextBG(WINDOW, lbl, 4, ry);
            if (rt->menu.page == MENU_ROOT && rt->menu.cursor == idx) {
                ui_draw_system2_menu_cursor(sys2_tile, 2, ry);
            }
        }

        /* Bottom-left: GOLD box matching RM2K3 layout */
        ui_draw_box(ui_tile, 1, 21, 12, 6);
        sprintf(line, "%6lu %s", (unsigned long)party->gold, md08_terms.gold);
        VDP_drawTextBG(WINDOW, line, 2, 23);
        if (rt->menu.page == MENU_PICK_ACTOR) {
            VDP_drawTextBG(WINDOW, "Pick Hero", 2, 25);
        } else if (rt->menu.page == MENU_ORDER) {
            VDP_drawTextBG(WINDOW, "Swap Hero", 2, 25);
        } else if (rt->menu.msg[0] != '\0') {
            sprintf(line, "%-10.10s", rt->menu.msg);
            VDP_drawTextBG(WINDOW, line, 2, 25);
        }

        /* Right panel: 1..4 party members with 48x48 FaceSets */
        ui_draw_party_panel(
            rt,
            (u8)(rt->menu.page == MENU_PICK_ACTOR || rt->menu.page == MENU_ORDER),
            rt->menu.cursor,
            (rt->menu.page == MENU_ORDER) ? rt->menu.order_first_slot : 0xFFu
        );
        return;
    }

    /* === P2.20: ITEM & ITEM_TARGET (Full LDB Catalog) === */
    if (rt->menu.page == MENU_ITEM || rt->menu.page == MENU_ITEM_TARGET) {
        u8 items[MD08_MAX_RUNTIME_INV];
        u8 count = runtime_party_collect_inventory_items(party, items, (u8)MD08_MAX_RUNTIME_INV);
        if (rt->menu.page == MENU_ITEM_TARGET) {
            const Md08LdbItemSpec *it = &md08_ldb_items[rt->menu.pending_item_idx];
            ui_draw_box(ui_tile, 1, 1, 12, 10);
            sprintf(line, "%-10.10s", it->name);
            VDP_drawTextBG(WINDOW, line, 2, 3);
            sprintf(line, "Owned: %2u", (unsigned)party->inv_qty[rt->menu.pending_item_idx]);
            VDP_drawTextBG(WINDOW, line, 2, 5);
            VDP_drawTextBG(WINDOW, "Use on:", 2, 8);
            ui_draw_box(ui_tile, 1, 11, 12, 16);
            if (rt->menu.msg[0] != '\0') {
                sprintf(line, "%-10.10s", rt->menu.msg);
                VDP_drawTextBG(WINDOW, line, 2, 13);
            }
            VDP_drawTextBG(WINDOW, "A:Use", 2, 22);
            VDP_drawTextBG(WINDOW, "B:Back", 2, 24);
            ui_draw_party_panel(rt, 1, rt->menu.cursor, 0xFFu);
            return;
        }
        ui_draw_box(ui_tile, 1, 1, 38, 4);
        VDP_drawTextBG(WINDOW, "ITEMS  [A:Use  B:Back]", 3, 2);
        if (count > 0 && rt->menu.cursor < count) {
            sprintf(line, "%-34.34s", md08_ldb_items[items[rt->menu.cursor]].description);
            VDP_drawTextBG(WINDOW, line, 3, 3);
        } else {
            VDP_drawTextBG(WINDOW, "(Bag is empty)", 3, 3);
        }
        ui_draw_box(ui_tile, 1, 5, 38, 16);
        if (count == 0) {
            VDP_drawTextBG(WINDOW, "(No items)", 5, 7);
        } else {
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 7u)) first = (u8)(rt->menu.cursor - 6u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 7u && (u8)(first + row) < count; row++) {
                u8 list_i = (u8)(first + row);
                u8 idx = items[list_i];
                const Md08LdbItemSpec *it = &md08_ldb_items[idx];
                u8 ry = (u8)(6u + row * 2u);
                sprintf(line, "%-18.18s %s x%2u", it->name, ui_item_kind_tag(it), (unsigned)party->inv_qty[idx]);
                VDP_drawTextBG(WINDOW, line, 6, ry);
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, ry);
            }
            if (first > 0) VDP_drawTextBG(WINDOW, "^", 36, 6);
            if ((u8)(first + 7u) < count) VDP_drawTextBG(WINDOW, "v", 36, 19);
        }
        ui_draw_member_footer(ui_tile, party, sel_m, rt->menu.msg);
        return;
    }

    /* === P2.20: SKILL & SKILL_TARGET (Selected Actor) === */
    if (rt->menu.page == MENU_SKILL || rt->menu.page == MENU_SKILL_TARGET) {
        if (rt->menu.page == MENU_SKILL_TARGET) {
            const Md05SkillSpec *sk = &md05_skills[rt->menu.pending_skill_id];
            ui_draw_box(ui_tile, 1, 1, 12, 26);
            sprintf(line, "%-10.10s", sk->name);
            VDP_drawTextBG(WINDOW, line, 2, 3);
            sprintf(line, "Cost:%2uMP", (unsigned)sk->mp_cost);
            VDP_drawTextBG(WINDOW, line, 2, 5);
            VDP_drawTextBG(WINDOW, "Target:", 2, 8);
            VDP_drawTextBG(WINDOW, "A:Cast", 2, 22);
            VDP_drawTextBG(WINDOW, "B:Back", 2, 24);
            ui_draw_party_panel(rt, 1, rt->menu.cursor, 0xFFu);
            return;
        }
        ui_draw_box(ui_tile, 1, 1, 38, 4);
        sprintf(line, "SKILLS: %-12.12s [A:Cast B:Back]", actor->name);
        VDP_drawTextBG(WINDOW, line, 3, 2);
        VDP_drawTextBG(WINDOW, "[FLD]=Field usable  [BTL]=Battle", 3, 3);
        ui_draw_box(ui_tile, 1, 5, 38, 16);
        if (actor->skill_count == 0) {
            VDP_drawTextBG(WINDOW, "(No skills learned)", 5, 7);
        } else {
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 7u)) first = (u8)(rt->menu.cursor - 6u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 7u && (u8)(first + row) < actor->skill_count; row++) {
                u8 list_i = (u8)(first + row);
                u16 sk_id = actor->skill_indices[list_i];
                const Md05SkillSpec *sk = &md05_skills[sk_id];
                u8 ry = (u8)(6u + row * 2u);
                sprintf(line, "%-16.16s %2u MP  %s", sk->name, (unsigned)sk->mp_cost, sk->is_heal ? "[FLD]" : "[BTL]");
                VDP_drawTextBG(WINDOW, line, 6, ry);
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, ry);
            }
            if (first > 0) VDP_drawTextBG(WINDOW, "^", 36, 6);
            if ((u8)(first + 7u) < actor->skill_count) VDP_drawTextBG(WINDOW, "v", 36, 19);
        }
        ui_draw_member_footer(ui_tile, party, sel_m, rt->menu.msg);
        return;
    }

    /* === P2.20: EQUIP & EQUIP_PICK (Selected Actor, 5 Slots, Compatibility & Live Delta) === */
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

        ui_draw_box(ui_tile, 1, 1, 38, 3);
        if (!picking) {
            sprintf(line, "EQUIP: %-10.10s [A:Slot B:Back]", actor->name);
        } else {
            sprintf(line, "SLOT %-8.8s [A:Equip B:Back]", runtime_equip_slot_label(rt->menu.equip_slot));
        }
        VDP_drawTextBG(WINDOW, line, 3, 2);

        /* Mid-left: Live stats (matching RM2K3 Equip left panel!) */
        ui_draw_box(ui_tile, 1, 4, 17, 12);
        u16 cur_atk = (u16)(member->atk_base + runtime_member_atk_bonus(member));
        u16 cur_def = (u16)(member->def_base + runtime_member_def_bonus(member));
        u16 cur_spi = (u16)(member->spi_base + runtime_member_spi_bonus(member));
        u16 cur_agi = (u16)(member->agi_base + runtime_member_agi_bonus(member));
        VDP_drawTextBG(WINDOW, actor->name, 3, 5);
        if (picking) {
            sprintf(line, "%-3.3s %3u>%3d", md08_terms.stat_labels[0], (unsigned)cur_atk, (int)cur_atk + (int)da);
            VDP_drawTextBG(WINDOW, line, 3, 7);
            sprintf(line, "%-3.3s %3u>%3d", md08_terms.stat_labels[1], (unsigned)cur_def, (int)cur_def + (int)dd);
            VDP_drawTextBG(WINDOW, line, 3, 9);
            sprintf(line, "%-3.3s %3u>%3d", md08_terms.stat_labels[2], (unsigned)cur_spi, (int)cur_spi + (int)ds);
            VDP_drawTextBG(WINDOW, line, 3, 11);
            sprintf(line, "%-3.3s %3u>%3d", md08_terms.stat_labels[3], (unsigned)cur_agi, (int)cur_agi + (int)dg);
            VDP_drawTextBG(WINDOW, line, 3, 13);
        } else {
            sprintf(line, "%-3.3s %3u (+%u)", md08_terms.stat_labels[0], (unsigned)cur_atk, (unsigned)runtime_member_atk_bonus(member));
            VDP_drawTextBG(WINDOW, line, 3, 7);
            sprintf(line, "%-3.3s %3u (+%u)", md08_terms.stat_labels[1], (unsigned)cur_def, (unsigned)runtime_member_def_bonus(member));
            VDP_drawTextBG(WINDOW, line, 3, 9);
            sprintf(line, "%-3.3s %3u (+%u)", md08_terms.stat_labels[2], (unsigned)cur_spi, (unsigned)runtime_member_spi_bonus(member));
            VDP_drawTextBG(WINDOW, line, 3, 11);
            sprintf(line, "%-3.3s %3u (+%u)", md08_terms.stat_labels[3], (unsigned)cur_agi, (unsigned)runtime_member_agi_bonus(member));
            VDP_drawTextBG(WINDOW, line, 3, 13);
        }

        /* Mid-right: 5 Equipment slots (matching RM2K3 Equip right panel!) */
        ui_draw_box(ui_tile, 18, 4, 21, 12);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = member->equipped_slots[s];
            const char *eq_name = (idx < MD08_LDB_ITEM_COUNT) ? md08_ldb_items[idx].name : "(None)";
            u8 ry = (u8)(5u + s * 2u);
            sprintf(line, "%-4.4s %-11.11s", runtime_equip_slot_label(s), eq_name);
            VDP_drawTextBG(WINDOW, line, 21, ry);
            if (!picking && rt->menu.cursor == s) {
                ui_draw_system2_menu_cursor(sys2_tile, 19, ry);
            } else if (picking && rt->menu.equip_slot == s) {
                ui_draw_cursor(ui_tile, 19, ry);
            }
        }

        /* Bottom: Compatible gear picker or slot help/feedback */
        ui_draw_box(ui_tile, 1, 16, 38, 11);
        if (!picking) {
            u8 sel_idx = member->equipped_slots[rt->menu.cursor];
            if (sel_idx < MD08_LDB_ITEM_COUNT) {
                sprintf(line, "%-34.34s", md08_ldb_items[sel_idx].description);
                VDP_drawTextBG(WINDOW, line, 3, 18);
            } else {
                VDP_drawTextBG(WINDOW, "Slot empty. Press A to equip.", 3, 18);
            }
            if (rt->menu.msg[0] != '\0') {
                sprintf(line, "%-34.34s", rt->menu.msg);
                VDP_drawTextBG(WINDOW, line, 3, 24);
            }
        } else {
            u8 total = (u8)(count + 1u);
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 4u)) first = (u8)(rt->menu.cursor - 3u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 4u && (u8)(first + row) < total; row++) {
                u8 list_i = (u8)(first + row);
                u8 ry = (u8)(17u + row * 2u);
                if (list_i == 0) {
                    VDP_drawTextBG(WINDOW, "[UNEQUIP SLOT]", 6, ry);
                } else {
                    u8 idx = cand[list_i - 1u];
                    sprintf(line, "%-20.20s x%2u", md08_ldb_items[idx].name, (unsigned)party->inv_qty[idx]);
                    VDP_drawTextBG(WINDOW, line, 6, ry);
                }
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, ry);
            }
            if (first > 0) VDP_drawTextBG(WINDOW, "^", 36, 17);
            if ((u8)(first + 4u) < total) VDP_drawTextBG(WINDOW, "v", 36, 24);
            if (preview_idx < MD08_LDB_ITEM_COUNT) {
                sprintf(line, "%-34.34s", md08_ldb_items[preview_idx].description);
                VDP_drawTextBG(WINDOW, line, 3, 25);
            }
        }
        return;
    }

    /* === P2.20: STATUS (RM2K3 Split Layout with 48x48 FaceSet + Left/Right Actor Switch) === */
    if (rt->menu.page == MENU_STATUS) {
        /* Left panel: FaceSet + Identity + Gold */
        ui_draw_box(ui_tile, 1, 1, 14, 21);
        ui_draw_face(rt->resources.face_vram_tile, member->face_slot, 2, 2);
        VDP_drawTextBG(WINDOW, (member->row != 0) ? "Back" : "Front", 9, 3);
        VDP_drawTextBG(WINDOW, "Name", 2, 9);
        sprintf(line, " %-10.10s", actor->name);
        VDP_drawTextBG(WINDOW, line, 2, 10);
        VDP_drawTextBG(WINDOW, "Class", 2, 12);
        const char *cls = (sel_m < MD08_STARTING_PARTY_COUNT) ? md08_starting_party[sel_m].class_name : "Hero";
        sprintf(line, " %-10.10s", cls);
        VDP_drawTextBG(WINDOW, line, 2, 13);
        VDP_drawTextBG(WINDOW, "State", 2, 15);
        sprintf(line, " %-10.10s", ui_member_status_text(member));
        VDP_drawTextBG(WINDOW, line, 2, 16);
        sprintf(line, "Level %4u", (unsigned)member->level);
        VDP_drawTextBG(WINDOW, line, 2, 19);

        ui_draw_box(ui_tile, 1, 22, 14, 5);
        sprintf(line, "%7lu %s", (unsigned long)party->gold, md08_terms.gold);
        VDP_drawTextBG(WINDOW, line, 2, 24);

        /* Right top: HP / MP / EXP */
        ui_draw_box(ui_tile, 15, 1, 24, 8);
        sprintf(line, "HP %4d / %4u", (int)member->hp, (unsigned)member->max_hp);
        VDP_drawTextBG(WINDOW, line, 17, 2);
        ui_draw_bar(ui_tile, 17, 3, 19, (u16)(member->hp > 0 ? member->hp : 0), member->max_hp, UI_TILE_BAR_HP);
        sprintf(line, "MP %4d / %4u", (int)member->mp, (unsigned)member->max_mp);
        VDP_drawTextBG(WINDOW, line, 17, 4);
        ui_draw_bar(ui_tile, 17, 5, 19, (u16)(member->mp > 0 ? member->mp : 0), member->max_mp, UI_TILE_BAR_MP);
        sprintf(line, "EXP %4lu / %4lu", (unsigned long)member->exp, (unsigned long)runtime_member_next_level_exp(member));
        VDP_drawTextBG(WINDOW, line, 17, 7);

        /* Right mid: ATK/DEF/INT/AGI */
        ui_draw_box(ui_tile, 15, 9, 24, 8);
        sprintf(line, "%-4.4s %3u (+%2u)", md08_terms.stat_labels[0], (unsigned)(member->atk_base + runtime_member_atk_bonus(member)), (unsigned)runtime_member_atk_bonus(member));
        VDP_drawTextBG(WINDOW, line, 17, 10);
        sprintf(line, "%-4.4s %3u (+%2u)", md08_terms.stat_labels[1], (unsigned)(member->def_base + runtime_member_def_bonus(member)), (unsigned)runtime_member_def_bonus(member));
        VDP_drawTextBG(WINDOW, line, 17, 11);
        sprintf(line, "%-4.4s %3u (+%2u)", md08_terms.stat_labels[2], (unsigned)(member->spi_base + runtime_member_spi_bonus(member)), (unsigned)runtime_member_spi_bonus(member));
        VDP_drawTextBG(WINDOW, line, 17, 13);
        sprintf(line, "%-4.4s %3u (+%2u)", md08_terms.stat_labels[3], (unsigned)(member->agi_base + runtime_member_agi_bonus(member)), (unsigned)runtime_member_agi_bonus(member));
        VDP_drawTextBG(WINDOW, line, 17, 14);

        /* Right bottom: 5 Equipment slots */
        ui_draw_box(ui_tile, 15, 17, 24, 10);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = member->equipped_slots[s];
            const char *eq_name = (idx < MD08_LDB_ITEM_COUNT) ? md08_ldb_items[idx].name : "(None)";
            sprintf(line, "%-5.5s %-13.13s", runtime_equip_slot_label(s), eq_name);
            VDP_drawTextBG(WINDOW, line, 17, (u8)(18u + s));
        }
        VDP_drawTextBG(WINDOW, "[L/R:Hero B:Back]", 17, 25);
        return;
    }

    /* === P2.23: SAVE / LOAD (3 Files + Party FaceSet Preview Matching RM2K3!) === */
    if (rt->menu.page == MENU_SAVE || rt->menu.page == MENU_LOAD) {
        ui_draw_box(ui_tile, 1, 1, 38, 3);
        VDP_drawTextBG(
            WINDOW,
            (rt->menu.page == MENU_SAVE) ? md08_terms.save_msg : md08_terms.load_msg,
            3,
            2
        );
        for (u8 s = 0; s < MD08_SRAM_SLOTS; s++) {
            u8 by = (u8)(4u + s * 7u);
            ui_draw_box(ui_tile, 1, by, 38, 7);
            SramSlotSummary sum = md07_sram_peek(s);
            sprintf(line, "%s %u", md08_terms.file_label, (unsigned)(s + 1));
            VDP_drawTextBG(WINDOW, line, 5, (u8)(by + 1u));
            if (sum.status == SRAM_OK) {
                sprintf(line, "LV%2u HP:%3d", (unsigned)sum.level, (int)sum.hp);
                VDP_drawTextBG(WINDOW, line, 5, (u8)(by + 3u));
                sprintf(line, "%lu%s #%u", (unsigned long)sum.gold, md08_terms.gold, (unsigned)sum.save_seq);
                VDP_drawTextBG(WINDOW, line, 5, (u8)(by + 5u));
                for (u8 m = 0; m < sum.member_count && m < 3u; m++) {
                    ui_draw_face(rt->resources.face_vram_tile, sum.face_slots[m], (u8)(18u + m * 6u), (u8)(by + 1u));
                }
            } else if (sum.status == SRAM_EMPTY) {
                VDP_drawTextBG(WINDOW, "[EMPTY]", 5, (u8)(by + 3u));
            } else {
                VDP_drawTextBG(WINDOW, "[CORRUPT]", 5, (u8)(by + 3u));
            }
            if (rt->menu.cursor == s) ui_draw_system2_menu_cursor(sys2_tile, 2, (u8)(by + 2u));
        }
        if (rt->menu.msg[0] != '\0') {
            sprintf(line, "%-36.36s", rt->menu.msg);
            VDP_drawTextBG(WINDOW, line, 2, 26);
        }
        return;
    }

    /* === P2.21: SHOP (Buy / Sell / Cancel + Goods List + Owned + Gold) === */
    if (rt->menu.page == MENU_SHOP || rt->menu.page == MENU_SHOP_BUY || rt->menu.page == MENU_SHOP_SELL) {
        ui_draw_box(ui_tile, 1, 1, 38, 4);
        if (rt->menu.page == MENU_SHOP) {
            VDP_drawTextBG(WINDOW, "SHOP   [A:Select  B:Leave]", 3, 2);
            VDP_drawTextBG(WINDOW, "Welcome! How may I help you?", 3, 3);
            ui_draw_box(ui_tile, 1, 5, 16, 16);
            static const char *sopts[3] = { "Buy", "Sell", "Leave" };
            for (u8 i = 0; i < 3u; i++) {
                VDP_drawTextBG(WINDOW, sopts[i], 5, (u8)(7u + i * 3u));
                if (rt->menu.cursor == i) ui_draw_system2_menu_cursor(sys2_tile, 2, (u8)(7u + i * 3u));
            }
            ui_draw_box(ui_tile, 17, 5, 22, 16);
            sprintf(line, "GOLD: %lu %s", (unsigned long)party->gold, md08_terms.gold);
            VDP_drawTextBG(WINDOW, line, 19, 8);
            VDP_drawTextBG(WINDOW, "Real LDB prices!", 19, 11);
        } else {
            u8 list[MD08_MAX_RUNTIME_INV];
            u8 count = 0;
            if (rt->menu.page == MENU_SHOP_BUY) {
                count = rt->menu.shop_goods_count;
                for (u8 i = 0; i < count; i++) list[i] = rt->menu.shop_goods[i];
                VDP_drawTextBG(WINDOW, "SHOP BUY  [A:Buy  B:Back]", 3, 2);
            } else {
                count = runtime_party_collect_inventory_items(party, list, (u8)MD08_MAX_RUNTIME_INV);
                VDP_drawTextBG(WINDOW, "SHOP SELL [A:Sell B:Back]", 3, 2);
            }
            if (count > 0 && rt->menu.cursor < count) {
                sprintf(line, "%-34.34s", md08_ldb_items[list[rt->menu.cursor]].description);
                VDP_drawTextBG(WINDOW, line, 3, 3);
            }
            ui_draw_box(ui_tile, 1, 5, 24, 16);
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 7u)) first = (u8)(rt->menu.cursor - 6u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 7u && (u8)(first + row) < count; row++) {
                u8 li = (u8)(first + row);
                u8 idx = list[li];
                const Md08LdbItemSpec *it = &md08_ldb_items[idx];
                u16 pr = (rt->menu.page == MENU_SHOP_BUY) ? it->price : (u16)(it->price / 2u);
                u8 ry = (u8)(6u + row * 2u);
                sprintf(line, "%-13.13s %4u%s", it->name, (unsigned)pr, md08_terms.gold);
                VDP_drawTextBG(WINDOW, line, 5, ry);
                if (rt->menu.cursor == li) ui_draw_system2_menu_cursor(sys2_tile, 2, ry);
            }
            ui_draw_box(ui_tile, 25, 5, 14, 16);
            if (count > 0 && rt->menu.cursor < count) {
                sprintf(line, "Owned: %2u", (unsigned)party->inv_qty[list[rt->menu.cursor]]);
                VDP_drawTextBG(WINDOW, line, 27, 8);
            }
            sprintf(line, "%6lu %s", (unsigned long)party->gold, md08_terms.gold);
            VDP_drawTextBG(WINDOW, line, 27, 13);
        }
        ui_draw_member_footer(ui_tile, party, 0, rt->menu.msg);
        return;
    }

    /* === P2.21: INN (Price + Yes/No + Full Party Recovery) === */
    if (rt->menu.page == MENU_INN) {
        ui_draw_box(ui_tile, 1, 1, 38, 7);
        sprintf(line, "INN: Rest for %u %s?", (unsigned)rt->menu.inn_price, md08_terms.gold);
        VDP_drawTextBG(WINDOW, line, 3, 3);
        sprintf(line, "Your Gold: %lu %s", (unsigned long)party->gold, md08_terms.gold);
        VDP_drawTextBG(WINDOW, line, 3, 5);
        ui_draw_box(ui_tile, 1, 8, 16, 12);
        VDP_drawTextBG(WINDOW, md08_terms.yes_label, 5, 11);
        VDP_drawTextBG(WINDOW, md08_terms.no_label, 5, 14);
        ui_draw_system2_menu_cursor(sys2_tile, 2, (rt->menu.cursor == 0) ? 11u : 14u);
        ui_draw_member_footer(ui_tile, party, 0, rt->menu.msg);
    }
}

void ui_render_title_screen(RuntimeState *rt) {
    u16 ui_tile = rt->resources.ui_vram_tile;
    u16 sys2_tile = rt->resources.system2_vram_tile;
    u8 has_save = md07_sram_has_any_valid_save();
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    ui_draw_box(ui_tile, 4, 3, 32, 7);
    VDP_drawTextBG(WINDOW, "SGD MAKER - RM2K3 ENGINE", 8, 5);
    VDP_drawTextBG(WINDOW, "MEGA DRIVE EDITION", 11, 7);

    ui_draw_box(ui_tile, 12, 13, 16, 10);
    VDP_drawTextBG(WINDOW, md08_terms.new_game, 16, 15);
    VDP_drawTextBG(WINDOW, has_save ? md08_terms.load_game : "(No Save)", 16, 17);
    VDP_drawTextBG(WINDOW, md08_terms.exit_game, 16, 19);
    ui_draw_system2_menu_cursor(sys2_tile, 13, (u8)(15u + rt->title_cursor * 2u));
}

void ui_render_gameover_screen(RuntimeState *rt) {
    u16 ui_tile = rt->resources.ui_vram_tile;
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    ui_draw_box(ui_tile, 6, 9, 28, 9);
    VDP_drawTextBG(WINDOW, "G A M E   O V E R", 11, 12);
    VDP_drawTextBG(WINDOW, "Press A/START for Title", 8, 15);
}
#endif
