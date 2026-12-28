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
        static const char *opts[7] = {
            "ITEM (Inventory)",
            "EQUIP (Weapon/Shield)",
            "SKILL (Field Heal)",
            "SAVE (SRAM 2 Slots)",
            "LOAD (SRAM Readback)",
            "BATTLE (Start ATB)",
            "CLOSE"
        };
        for (u8 i = 0; i < 7; i++) {
            VDP_drawTextBG(WINDOW, opts[i], 5, 16 + i);
            if (rt->menu.cursor == i) ui_draw_system2_menu_cursor(sys2_tile, 3, 16 + i);
        }
    } else if (rt->menu.page == MENU_ITEM) {
        VDP_drawTextBG(WINDOW, "ITEM  [A:Use  B:Back]", 4, 16);
        for (u8 i = 0; i < 3; i++) {
            const Md07ItemDef *it = &md07_items[i];
            sprintf(line, "%-14s x%u", it->name, (unsigned)party->inv_qty[i]);
            VDP_drawTextBG(WINDOW, line, 5, 17 + i);
            if (rt->menu.cursor == i) ui_draw_system2_menu_cursor(sys2_tile, 3, 17 + i);
        }
    } else if (rt->menu.page == MENU_EQUIP) {
        VDP_drawTextBG(WINDOW, "EQUIP  [A:Toggle  B:Back]", 4, 16);
        for (u8 r = 0; r < 3; r++) {
            u8 idx = (u8)(3 + r);
            const Md07ItemDef *it = &md07_items[idx];
            u8 eq = (idx == party->equipped_weapon_idx || idx == party->equipped_shield_idx);
            sprintf(
                line,
                "%-14s +%u %s",
                it->name,
                (unsigned)(it->atk_bonus ? it->atk_bonus : it->def_bonus),
                eq ? "[EQ]" : "    "
            );
            VDP_drawTextBG(WINDOW, line, 5, 17 + r);
            if (rt->menu.cursor == r) ui_draw_system2_menu_cursor(sys2_tile, 3, 17 + r);
        }
    } else if (rt->menu.page == MENU_SKILL) {
        VDP_drawTextBG(WINDOW, "SKILL  [A:Cast  B:Back]", 4, 16);
        VDP_drawTextBG(WINDOW, "Heal (5 MP -> +50 HP)", 5, 17);
        if (rt->menu.cursor == 0) ui_draw_system2_menu_cursor(sys2_tile, 3, 17);
        VDP_drawTextBG(WINDOW, "PoisonStrike (Battle 4MP)", 5, 18);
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
