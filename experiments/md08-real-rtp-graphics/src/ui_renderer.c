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
    /* RM2K3 System2A's first 16x16 hand points left; H-flip it so it points right at the menu item. */
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 1), x, y);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 0), x + 1, y);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 11), x, y + 1);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 10), x + 1, y + 1);
}

void ui_render_explore_hud(const RuntimeState *rt) {
#ifdef QA_SHOW_EXPLORE_HUD
    if (rt->menu.page == MENU_NONE) {
        char hud[38];
        /* Optional debug HUD (disabled by default to match RM2K3 exploration screen). */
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
            VDP_setWindowVPos(TRUE, 20);
            rt->explore.dialog_open = 1;
        }
        if (vm->dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
            ui_draw_box(ui_tile, 2, 20, 36, 6);
            if (vm->face_str_id < MD04_STRING_COUNT) {
                const char *fname = (const char *)&md04_string_blob[md04_string_offsets[vm->face_str_id]];
                if (fname[0] != '\0') {
                    char fhdr[24];
                    sprintf(fhdr, "[%.14s #%u]", fname, (unsigned)vm->face_index);
                    VDP_drawTextBG(WINDOW, fhdr, 4, 20);
                }
            }
            const char *txt = vm->dialog_text ? (vm->dialog_text + vm->dialog_offset) : "";
            char line[34];
            u8 row = 21;
            u16 pos = 0;
            while (txt[pos] != '\0' && row < 25) {
                u8 c = 0;
                while (txt[pos] != '\0' && txt[pos] != '\n' && c < 32) line[c++] = txt[pos++];
                line[c] = '\0';
                if (txt[pos] == '\n') pos++;
                VDP_drawTextBG(WINDOW, line, 4, row++);
            }
            VDP_drawTextBG(WINDOW, "[A: NEXT]", 28, 24);
            vm->dialog_needs_redraw = 0;
        }
    } else if (vm->state == VM_STATE_WAIT_CHOICE) {
        if (!rt->explore.dialog_open) {
            VDP_setWindowVPos(TRUE, 20);
            rt->explore.dialog_open = 1;
        }
        if (vm->dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
            ui_draw_box(ui_tile, 2, 20, 36, 6);
            for (u8 i = 0; i < vm->choice_count && i < MD04_MAX_CHOICES_PER_PROMPT; i++) {
                const char *lbl = (vm->choice_str_ids[i] < MD04_STRING_COUNT)
                    ? (const char *)&md04_string_blob[md04_string_offsets[vm->choice_str_ids[i]]]
                    : "";
                VDP_drawTextBG(WINDOW, lbl, 5, 21 + i);
                if (i == vm->choice_cursor) ui_draw_cursor(ui_tile, 3, 21 + i);
            }
            vm->dialog_needs_redraw = 0;
        }
    } else if (vm->state == VM_STATE_WAIT_INPUT_NUMBER) {
        if (!rt->explore.dialog_open) {
            VDP_setWindowVPos(TRUE, 20);
            rt->explore.dialog_open = 1;
        }
        if (vm->dialog_needs_redraw) {
            char buf[34];
            VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
            ui_draw_box(ui_tile, 2, 20, 36, 6);
            sprintf(buf, "INPUT NUMBER (%u DIGITS)", (unsigned)vm->input_number_digits);
            VDP_drawTextBG(WINDOW, buf, 4, 21);
            sprintf(buf, "VALUE: %ld", (long)vm->input_number_value);
            VDP_drawTextBG(WINDOW, buf, 4, 22);
            VDP_drawTextBG(WINDOW, "[UP/DN: EDIT  A: OK]", 4, 24);
            vm->dialog_needs_redraw = 0;
        }
    } else if (rt->explore.dialog_open) {
        VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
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
    char line[36];
    u16 ui_tile = rt->resources.ui_vram_tile;
    u16 sys2_tile = rt->resources.system2_vram_tile;
    const PartyRuntime *party = &rt->party;

    VDP_clearTextAreaBG(WINDOW, 0, 12, 40, 15);
    ui_draw_box(ui_tile, 2, 12, 36, 14);
    sprintf(line, "HP:%03d/%03u", (int)party->hp, (unsigned)party->max_hp);
    VDP_drawTextBG(WINDOW, line, 4, 13);
    ui_draw_bar(ui_tile, 15, 13, 8, (u16)(party->hp > 0 ? party->hp : 0), party->max_hp, UI_TILE_BAR_HP);
    sprintf(line, "MP:%02d/%02u", (int)party->mp, (unsigned)party->max_mp);
    VDP_drawTextBG(WINDOW, line, 24, 13);
    ui_draw_bar(ui_tile, 32, 13, 5, (u16)(party->mp > 0 ? party->mp : 0), party->max_mp, UI_TILE_BAR_MP);
    sprintf(
        line,
        "LV:%u EXP:%03lu GOLD:%03lu ATK:%u DEF:%u",
        (unsigned)party->level,
        (unsigned long)party->exp,
        (unsigned long)party->gold,
        (unsigned)(party->atk_base + runtime_party_atk_bonus(party)),
        (unsigned)(party->def_base + runtime_party_def_bonus(party))
    );
    VDP_drawTextBG(WINDOW, line, 4, 14);

    if (rt->menu.page == MENU_ROOT) {
        static const char *opts[8] = {
            "ITEM",
            "SKILL",
            "EQUIP",
            "STATUS",
            "SAVE",
            "LOAD",
            "BATTLE",
            "CLOSE"
        };
        u8 first = rt->menu.scroll;
        if (rt->menu.cursor < first) first = rt->menu.cursor;
        if (rt->menu.cursor >= (u8)(first + 6u)) first = (u8)(rt->menu.cursor - 5u);
        rt->menu.scroll = first;
        for (u8 row = 0; row < 6 && (u8)(first + row) < 8u; row++) {
            u8 idx = (u8)(first + row);
            VDP_drawTextBG(WINDOW, opts[idx], 5, 16 + row);
            if (rt->menu.cursor == idx) ui_draw_system2_menu_cursor(sys2_tile, 3, 16 + row);
        }
        if (first > 0) VDP_drawTextBG(WINDOW, "^", 35, 16);
        if ((u8)(first + 6u) < 8u) VDP_drawTextBG(WINDOW, "v", 35, 21);
    } else if (rt->menu.page == MENU_ITEM) {
        u8 items[MD07_MAX_INV_SLOTS];
        u8 count = runtime_party_collect_inventory_items(party, items, MD07_MAX_INV_SLOTS);
        VDP_drawTextBG(WINDOW, "ITEM  [A:Use  B:Back]", 4, 16);
        if (count == 0) {
            VDP_drawTextBG(WINDOW, "(Bag is empty)", 5, 17);
        } else {
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 5u)) first = (u8)(rt->menu.cursor - 4u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 5 && (u8)(first + row) < count; row++) {
                u8 list_i = (u8)(first + row);
                u8 idx = items[list_i];
                const Md07ItemDef *it = &md07_items[idx];
                sprintf(line, "%-15.15s x%u", it->name, (unsigned)party->inv_qty[idx]);
                VDP_drawTextBG(WINDOW, line, 5, 17 + row);
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, 17 + row);
            }
            if (rt->menu.msg[0] == '\0' && rt->menu.cursor < count) {
                sprintf(line, "%-32.32s", md07_items[items[rt->menu.cursor]].description);
                VDP_drawTextBG(WINDOW, line, 4, 24);
                return;
            }
        }
    } else if (rt->menu.page == MENU_SKILL) {
        const Md05ActorSpec *actor = &md05_actors[0];
        VDP_drawTextBG(WINDOW, "SKILL [A:Cast B:Back]", 4, 16);
        if (actor->skill_count == 0) {
            VDP_drawTextBG(WINDOW, "(No skills learned)", 5, 17);
        } else {
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 5u)) first = (u8)(rt->menu.cursor - 4u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 5 && (u8)(first + row) < actor->skill_count; row++) {
                u8 list_i = (u8)(first + row);
                u16 sk_id = actor->skill_indices[list_i];
                const Md05SkillSpec *sk = &md05_skills[sk_id];
                sprintf(
                    line,
                    "%-12.12s %2uMP %s",
                    sk->name,
                    (unsigned)sk->mp_cost,
                    sk->is_heal ? "[FLD]" : "[BTL]"
                );
                VDP_drawTextBG(WINDOW, line, 5, 17 + row);
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, 17 + row);
            }
        }
    } else if (rt->menu.page == MENU_EQUIP) {
        VDP_drawTextBG(WINDOW, "EQUIP [A:Slot B:Back]", 4, 16);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = party->equipped_slots[s];
            const char *eq_name = (idx < MD07_ITEM_COUNT) ? md07_items[idx].name : "(None)";
            sprintf(line, "%s: %-16.16s", runtime_equip_slot_label(s), eq_name);
            VDP_drawTextBG(WINDOW, line, 5, 17 + s);
            if (rt->menu.cursor == s) ui_draw_system2_menu_cursor(sys2_tile, 3, 17 + s);
        }
    } else if (rt->menu.page == MENU_EQUIP_PICK) {
        u8 cand[MD07_MAX_INV_SLOTS];
        u8 count = runtime_party_collect_slot_items(party, rt->menu.equip_slot, cand, MD07_MAX_INV_SLOTS);
        u8 total = (u8)(count + 1u); /* row 0 = [UNEQUIP], rows 1..count = compatible items */
        sprintf(line, "SLOT %s [A:Set B:Back]", runtime_equip_slot_label(rt->menu.equip_slot));
        VDP_drawTextBG(WINDOW, line, 4, 16);
        u8 first = rt->menu.scroll;
        if (rt->menu.cursor < first) first = rt->menu.cursor;
        if (rt->menu.cursor >= (u8)(first + 5u)) first = (u8)(rt->menu.cursor - 4u);
        rt->menu.scroll = first;
        for (u8 row = 0; row < 5 && (u8)(first + row) < total; row++) {
            u8 list_i = (u8)(first + row);
            if (list_i == 0) {
                VDP_drawTextBG(WINDOW, "[UNEQUIP]", 5, 17 + row);
            } else {
                u8 idx = cand[list_i - 1u];
                u8 is_eq = (u8)(party->equipped_slots[rt->menu.equip_slot] == idx);
                sprintf(line, "%-15.15s %s", md07_items[idx].name, is_eq ? "[EQ]" : "    ");
                VDP_drawTextBG(WINDOW, line, 5, 17 + row);
            }
            if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, 17 + row);
        }
        /* Live stat delta preview on bottom status line. */
        u8 preview_idx = (rt->menu.cursor == 0) ? 0xFF : cand[rt->menu.cursor - 1u];
        s16 da = 0, dd = 0, ds = 0, dg = 0;
        runtime_party_preview_equip_delta(party, rt->menu.equip_slot, preview_idx, &da, &dd, &ds, &dg);
        sprintf(line, "dA:%+d dD:%+d dS:%+d dG:%+d", (int)da, (int)dd, (int)ds, (int)dg);
        VDP_drawTextBG(WINDOW, line, 4, 24);
        return;
    } else if (rt->menu.page == MENU_STATUS) {
        const Md05ActorSpec *actor = &md05_actors[0];
        sprintf(line, "STATUS: %-12.12s [B:Back]", actor->name);
        VDP_drawTextBG(WINDOW, line, 4, 16);
        sprintf(
            line,
            "ATK:%3u(+%2u) DEF:%3u(+%2u)",
            (unsigned)(party->atk_base + runtime_party_atk_bonus(party)),
            (unsigned)runtime_party_atk_bonus(party),
            (unsigned)(party->def_base + runtime_party_def_bonus(party)),
            (unsigned)runtime_party_def_bonus(party)
        );
        VDP_drawTextBG(WINDOW, line, 4, 17);
        sprintf(
            line,
            "SPI:%3u(+%2u) AGI:%3u(+%2u)",
            (unsigned)(party->spi_base + runtime_party_spi_bonus(party)),
            (unsigned)runtime_party_spi_bonus(party),
            (unsigned)(party->agi_base + runtime_party_agi_bonus(party)),
            (unsigned)runtime_party_agi_bonus(party)
        );
        VDP_drawTextBG(WINDOW, line, 4, 18);
        sprintf(
            line,
            "EXP:%lu / NEXT:%lu",
            (unsigned long)party->exp,
            (unsigned long)runtime_party_next_level_exp(party)
        );
        VDP_drawTextBG(WINDOW, line, 4, 19);
        for (u8 s = 0; s < 3; s++) {
            u8 idx = party->equipped_slots[s];
            const char *n1 = (idx < MD07_ITEM_COUNT) ? md07_items[idx].name : "-";
            if (s + 3u < MD07_EQUIP_SLOT_COUNT) {
                u8 idx2 = party->equipped_slots[s + 3u];
                const char *n2 = (idx2 < MD07_ITEM_COUNT) ? md07_items[idx2].name : "-";
                sprintf(line, "%s:%-11.11s %s:%-11.11s",
                    runtime_equip_slot_label(s), n1,
                    runtime_equip_slot_label((u8)(s + 3u)), n2);
            } else {
                sprintf(line, "%s:%-11.11s", runtime_equip_slot_label(s), n1);
            }
            VDP_drawTextBG(WINDOW, line, 4, 20 + s);
        }
    } else if (rt->menu.page == MENU_SAVE || rt->menu.page == MENU_LOAD) {
        VDP_drawTextBG(
            WINDOW,
            (rt->menu.page == MENU_SAVE) ? "SAVE SRAM [A:Write B:Back]" : "LOAD SRAM [A:Read B:Back]",
            4,
            16
        );
        for (u8 s = 0; s < MD07_SRAM_SLOTS; s++) {
            SramSlotSummary sum = md07_sram_peek(s);
            if (sum.status == SRAM_OK) {
                sprintf(
                    line,
                    "Slot %u: LV%u HP:%d #%u",
                    (unsigned)(s + 1),
                    (unsigned)sum.level,
                    (int)sum.hp,
                    (unsigned)sum.save_seq
                );
            } else if (sum.status == SRAM_EMPTY) {
                sprintf(line, "Slot %u: [EMPTY]", (unsigned)(s + 1));
            } else {
                sprintf(line, "Slot %u: [CORRUPT]", (unsigned)(s + 1));
            }
            VDP_drawTextBG(WINDOW, line, 5, 17 + s);
            if (rt->menu.cursor == s) ui_draw_system2_menu_cursor(sys2_tile, 3, 17 + s);
        }
    }

    sprintf(line, "%-32s", rt->menu.msg);
    VDP_drawTextBG(WINDOW, line, 4, 24);
}
#endif
