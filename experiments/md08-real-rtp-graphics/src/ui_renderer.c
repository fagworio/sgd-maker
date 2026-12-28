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

static const char *ui_item_kind_tag(const Md07ItemDef *it) {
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

static void ui_draw_party_footer(u16 ui_tile, const PartyRuntime *party, const char *msg) {
    char line[38];
    const Md05ActorSpec *actor = &md05_actors[0];
    ui_draw_box(ui_tile, 1, 21, 38, 6);
    sprintf(
        line,
        "%-8.8s LV%u HP:%3d/%3u MP:%2d/%2u",
        actor->name,
        (unsigned)party->level,
        (int)party->hp,
        (unsigned)party->max_hp,
        (int)party->mp,
        (unsigned)party->max_mp
    );
    VDP_drawTextBG(WINDOW, line, 3, 22);
    ui_draw_bar(ui_tile, 3, 23, 14, (u16)(party->hp > 0 ? party->hp : 0), party->max_hp, UI_TILE_BAR_HP);
    ui_draw_bar(ui_tile, 20, 23, 10, (u16)(party->mp > 0 ? party->mp : 0), party->max_mp, UI_TILE_BAR_MP);
    if (msg && msg[0] != '\0') {
        sprintf(line, "%-34.34s", msg);
        VDP_drawTextBG(WINDOW, line, 3, 25);
    }
}

void ui_render_menu_window(RuntimeState *rt) {
    if (!rt->menu.dirty) return;
    rt->menu.dirty = 0;
    char line[38];
    u16 ui_tile = rt->resources.ui_vram_tile;
    u16 sys2_tile = rt->resources.system2_vram_tile;
    const PartyRuntime *party = &rt->party;
    const Md05ActorSpec *actor = &md05_actors[0];

    /* Full-screen classic RPG menu on WINDOW plane (40x28 tiles = 320x224). */
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);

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
        /* Left-top: Command list (all 8 commands visible, 2-tile row pitch for 16x16 System2 cursor). */
        ui_draw_box(ui_tile, 1, 1, 12, 18);
        for (u8 idx = 0; idx < 8u; idx++) {
            u8 ry = (u8)(2u + idx * 2u);
            VDP_drawTextBG(WINDOW, opts[idx], 5, ry);
            if (rt->menu.cursor == idx) ui_draw_system2_menu_cursor(sys2_tile, 2, ry);
        }

        /* Left-bottom: Gold + controls legend. */
        ui_draw_box(ui_tile, 1, 19, 12, 8);
        VDP_drawTextBG(WINDOW, "GOLD", 3, 20);
        sprintf(line, "%6lu G", (unsigned long)party->gold);
        VDP_drawTextBG(WINDOW, line, 3, 21);
        VDP_drawTextBG(WINDOW, "A:Select", 3, 23);
        VDP_drawTextBG(WINDOW, "B:Return", 3, 24);
        VDP_drawTextBG(WINDOW, "ST:Close", 3, 25);

        /* Right: Party hero card (RM2K3-style summary: identity, HP/MP bars, stats, 5-slot gear). */
        ui_draw_box(ui_tile, 13, 1, 26, 26);
        sprintf(line, "%-12.12s  LV:%2u", actor->name, (unsigned)party->level);
        VDP_drawTextBG(WINDOW, line, 15, 3);
        VDP_drawTextBG(WINDOW, (party->hp > 0) ? "STATUS: NORMAL" : "STATUS: KO", 15, 5);

        sprintf(line, "HP %3d / %3u", (int)party->hp, (unsigned)party->max_hp);
        VDP_drawTextBG(WINDOW, line, 15, 7);
        ui_draw_bar(ui_tile, 15, 8, 22, (u16)(party->hp > 0 ? party->hp : 0), party->max_hp, UI_TILE_BAR_HP);

        sprintf(line, "MP %3d / %3u", (int)party->mp, (unsigned)party->max_mp);
        VDP_drawTextBG(WINDOW, line, 15, 10);
        ui_draw_bar(ui_tile, 15, 11, 22, (u16)(party->mp > 0 ? party->mp : 0), party->max_mp, UI_TILE_BAR_MP);

        sprintf(line, "EXP %4lu / %4lu", (unsigned long)party->exp, (unsigned long)runtime_party_next_level_exp(party));
        VDP_drawTextBG(WINDOW, line, 15, 13);

        sprintf(
            line,
            "ATK:%3u    DEF:%3u",
            (unsigned)(party->atk_base + runtime_party_atk_bonus(party)),
            (unsigned)(party->def_base + runtime_party_def_bonus(party))
        );
        VDP_drawTextBG(WINDOW, line, 15, 15);
        sprintf(
            line,
            "SPI:%3u    AGI:%3u",
            (unsigned)(party->spi_base + runtime_party_spi_bonus(party)),
            (unsigned)(party->agi_base + runtime_party_agi_bonus(party))
        );
        VDP_drawTextBG(WINDOW, line, 15, 16);

        VDP_drawTextBG(WINDOW, "-- EQUIPMENT (5) --", 15, 18);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = party->equipped_slots[s];
            const char *eq_name = (idx < MD07_ITEM_COUNT) ? md07_items[idx].name : "(None)";
            sprintf(line, "%s: %-16.16s", runtime_equip_slot_label(s), eq_name);
            VDP_drawTextBG(WINDOW, line, 15, 19 + s);
        }
        if (rt->menu.msg[0] != '\0') {
            sprintf(line, "%-22.22s", rt->menu.msg);
            VDP_drawTextBG(WINDOW, line, 15, 25);
        }
        return;
    }

    if (rt->menu.page == MENU_ITEM) {
        u8 items[MD07_MAX_INV_SLOTS];
        u8 count = runtime_party_collect_inventory_items(party, items, MD07_MAX_INV_SLOTS);
        ui_draw_box(ui_tile, 1, 1, 38, 4);
        VDP_drawTextBG(WINDOW, "ITEM   [A:Use  B:Back]", 3, 2);
        if (count > 0 && rt->menu.cursor < count) {
            sprintf(line, "%-34.34s", md07_items[items[rt->menu.cursor]].description);
            VDP_drawTextBG(WINDOW, line, 3, 3);
        } else {
            VDP_drawTextBG(WINDOW, "No items in bag.", 3, 3);
        }

        ui_draw_box(ui_tile, 1, 5, 38, 16);
        if (count == 0) {
            VDP_drawTextBG(WINDOW, "(Bag is empty)", 5, 7);
        } else {
            u8 first = rt->menu.scroll;
            if (rt->menu.cursor < first) first = rt->menu.cursor;
            if (rt->menu.cursor >= (u8)(first + 7u)) first = (u8)(rt->menu.cursor - 6u);
            rt->menu.scroll = first;
            for (u8 row = 0; row < 7u && (u8)(first + row) < count; row++) {
                u8 list_i = (u8)(first + row);
                u8 idx = items[list_i];
                const Md07ItemDef *it = &md07_items[idx];
                u8 ry = (u8)(6u + row * 2u);
                sprintf(
                    line,
                    "%-18.18s %s x%2u",
                    it->name,
                    ui_item_kind_tag(it),
                    (unsigned)party->inv_qty[idx]
                );
                VDP_drawTextBG(WINDOW, line, 6, ry);
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, ry);
            }
            if (first > 0) VDP_drawTextBG(WINDOW, "^", 36, 6);
            if ((u8)(first + 7u) < count) VDP_drawTextBG(WINDOW, "v", 36, 19);
        }
        ui_draw_party_footer(ui_tile, party, rt->menu.msg);
        return;
    }

    if (rt->menu.page == MENU_SKILL) {
        ui_draw_box(ui_tile, 1, 1, 38, 4);
        sprintf(line, "SKILL: %-12.12s [A:Cast B:Back]", actor->name);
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
                sprintf(
                    line,
                    "%-16.16s %2u MP  %s",
                    sk->name,
                    (unsigned)sk->mp_cost,
                    sk->is_heal ? "[FLD]" : "[BTL]"
                );
                VDP_drawTextBG(WINDOW, line, 6, ry);
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, ry);
            }
            if (first > 0) VDP_drawTextBG(WINDOW, "^", 36, 6);
            if ((u8)(first + 7u) < actor->skill_count) VDP_drawTextBG(WINDOW, "v", 36, 19);
        }
        ui_draw_party_footer(ui_tile, party, rt->menu.msg);
        return;
    }

    if (rt->menu.page == MENU_EQUIP || rt->menu.page == MENU_EQUIP_PICK) {
        u8 picking = (u8)(rt->menu.page == MENU_EQUIP_PICK);
        u8 cand[MD07_MAX_INV_SLOTS];
        u8 count = picking
            ? runtime_party_collect_slot_items(party, rt->menu.equip_slot, cand, MD07_MAX_INV_SLOTS)
            : 0u;
        u8 preview_idx = 0xFF;
        s16 da = 0, dd = 0, ds = 0, dg = 0;
        if (picking && rt->menu.cursor > 0 && (u8)(rt->menu.cursor - 1u) < count) {
            preview_idx = cand[rt->menu.cursor - 1u];
        }
        if (picking) {
            runtime_party_preview_equip_delta(party, rt->menu.equip_slot, preview_idx, &da, &dd, &ds, &dg);
        }

        /* Header */
        ui_draw_box(ui_tile, 1, 1, 38, 3);
        if (!picking) {
            sprintf(line, "EQUIP: %-10.10s [A:Slot B:Back]", actor->name);
        } else {
            sprintf(line, "SLOT %-3s [A:Equip  B:Cancel]", runtime_equip_slot_label(rt->menu.equip_slot));
        }
        VDP_drawTextBG(WINDOW, line, 3, 2);

        /* Mid-left: 5 Equipment slots (2-tile row pitch). */
        ui_draw_box(ui_tile, 1, 4, 21, 12);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = party->equipped_slots[s];
            const char *eq_name = (idx < MD07_ITEM_COUNT) ? md07_items[idx].name : "(None)";
            u8 ry = (u8)(5u + s * 2u);
            sprintf(line, "%s:%-11.11s", runtime_equip_slot_label(s), eq_name);
            VDP_drawTextBG(WINDOW, line, 5, ry);
            if (!picking && rt->menu.cursor == s) {
                ui_draw_system2_menu_cursor(sys2_tile, 2, ry);
            } else if (picking && rt->menu.equip_slot == s) {
                ui_draw_cursor(ui_tile, 3, ry);
            }
        }

        /* Mid-right: Live Stats + delta preview. */
        ui_draw_box(ui_tile, 22, 4, 17, 12);
        u16 cur_atk = (u16)(party->atk_base + runtime_party_atk_bonus(party));
        u16 cur_def = (u16)(party->def_base + runtime_party_def_bonus(party));
        u16 cur_spi = (u16)(party->spi_base + runtime_party_spi_bonus(party));
        u16 cur_agi = (u16)(party->agi_base + runtime_party_agi_bonus(party));
        if (picking) {
            sprintf(line, "ATK:%3u>%3d", (unsigned)cur_atk, (int)cur_atk + (int)da);
            VDP_drawTextBG(WINDOW, line, 24, 6);
            sprintf(line, "DEF:%3u>%3d", (unsigned)cur_def, (int)cur_def + (int)dd);
            VDP_drawTextBG(WINDOW, line, 24, 8);
            sprintf(line, "SPI:%3u>%3d", (unsigned)cur_spi, (int)cur_spi + (int)ds);
            VDP_drawTextBG(WINDOW, line, 24, 10);
            sprintf(line, "AGI:%3u>%3d", (unsigned)cur_agi, (int)cur_agi + (int)dg);
            VDP_drawTextBG(WINDOW, line, 24, 12);
        } else {
            sprintf(line, "ATK:%3u (+%u)", (unsigned)cur_atk, (unsigned)runtime_party_atk_bonus(party));
            VDP_drawTextBG(WINDOW, line, 24, 6);
            sprintf(line, "DEF:%3u (+%u)", (unsigned)cur_def, (unsigned)runtime_party_def_bonus(party));
            VDP_drawTextBG(WINDOW, line, 24, 8);
            sprintf(line, "SPI:%3u (+%u)", (unsigned)cur_spi, (unsigned)runtime_party_spi_bonus(party));
            VDP_drawTextBG(WINDOW, line, 24, 10);
            sprintf(line, "AGI:%3u (+%u)", (unsigned)cur_agi, (unsigned)runtime_party_agi_bonus(party));
            VDP_drawTextBG(WINDOW, line, 24, 12);
        }

        /* Bottom: Compatible gear picker or slot help/feedback. */
        ui_draw_box(ui_tile, 1, 16, 38, 11);
        if (!picking) {
            u8 sel_idx = party->equipped_slots[rt->menu.cursor];
            if (sel_idx < MD07_ITEM_COUNT) {
                sprintf(line, "%-34.34s", md07_items[sel_idx].description);
                VDP_drawTextBG(WINDOW, line, 3, 18);
            } else {
                VDP_drawTextBG(WINDOW, "Slot empty. Press A to equip.", 3, 18);
            }
            VDP_drawTextBG(WINDOW, "D-Pad: Choose Slot   A: Change", 3, 21);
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
                    u8 is_eq = (u8)(party->equipped_slots[rt->menu.equip_slot] == idx);
                    sprintf(line, "%-20.20s %s", md07_items[idx].name, is_eq ? "[EQ]" : "    ");
                    VDP_drawTextBG(WINDOW, line, 6, ry);
                }
                if (rt->menu.cursor == list_i) ui_draw_system2_menu_cursor(sys2_tile, 3, ry);
            }
            if (first > 0) VDP_drawTextBG(WINDOW, "^", 36, 17);
            if ((u8)(first + 4u) < total) VDP_drawTextBG(WINDOW, "v", 36, 24);
            if (preview_idx < MD07_ITEM_COUNT) {
                sprintf(line, "%-34.34s", md07_items[preview_idx].description);
                VDP_drawTextBG(WINDOW, line, 3, 25);
            }
        }
        return;
    }

    if (rt->menu.page == MENU_STATUS) {
        ui_draw_box(ui_tile, 1, 1, 38, 26);
        sprintf(line, "STATUS: %-14.14s  [B:Back]", actor->name);
        VDP_drawTextBG(WINDOW, line, 3, 2);

        sprintf(line, "LEVEL: %2u   GOLD: %lu G", (unsigned)party->level, (unsigned long)party->gold);
        VDP_drawTextBG(WINDOW, line, 3, 4);
        sprintf(line, "EXP  : %lu / NEXT: %lu", (unsigned long)party->exp, (unsigned long)runtime_party_next_level_exp(party));
        VDP_drawTextBG(WINDOW, line, 3, 5);

        sprintf(line, "HP: %3d / %3u", (int)party->hp, (unsigned)party->max_hp);
        VDP_drawTextBG(WINDOW, line, 3, 7);
        ui_draw_bar(ui_tile, 18, 7, 18, (u16)(party->hp > 0 ? party->hp : 0), party->max_hp, UI_TILE_BAR_HP);

        sprintf(line, "MP: %3d / %3u", (int)party->mp, (unsigned)party->max_mp);
        VDP_drawTextBG(WINDOW, line, 3, 9);
        ui_draw_bar(ui_tile, 18, 9, 18, (u16)(party->mp > 0 ? party->mp : 0), party->max_mp, UI_TILE_BAR_MP);

        VDP_drawTextBG(WINDOW, "-- ATTRIBUTES --", 3, 11);
        sprintf(
            line,
            "ATK: %3u (+%2u)   DEF: %3u (+%2u)",
            (unsigned)(party->atk_base + runtime_party_atk_bonus(party)),
            (unsigned)runtime_party_atk_bonus(party),
            (unsigned)(party->def_base + runtime_party_def_bonus(party)),
            (unsigned)runtime_party_def_bonus(party)
        );
        VDP_drawTextBG(WINDOW, line, 3, 13);
        sprintf(
            line,
            "SPI: %3u (+%2u)   AGI: %3u (+%2u)",
            (unsigned)(party->spi_base + runtime_party_spi_bonus(party)),
            (unsigned)runtime_party_spi_bonus(party),
            (unsigned)(party->agi_base + runtime_party_agi_bonus(party)),
            (unsigned)runtime_party_agi_bonus(party)
        );
        VDP_drawTextBG(WINDOW, line, 3, 15);

        VDP_drawTextBG(WINDOW, "-- EQUIPPED GEAR (5 SLOTS) --", 3, 17);
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 idx = party->equipped_slots[s];
            const char *eq_name = (idx < MD07_ITEM_COUNT) ? md07_items[idx].name : "(None)";
            sprintf(line, "%s: %-26.26s", runtime_equip_slot_label(s), eq_name);
            VDP_drawTextBG(WINDOW, line, 3, 19 + s);
        }
        return;
    }

    if (rt->menu.page == MENU_SAVE || rt->menu.page == MENU_LOAD) {
        ui_draw_box(ui_tile, 1, 1, 38, 4);
        VDP_drawTextBG(
            WINDOW,
            (rt->menu.page == MENU_SAVE) ? "SAVE GAME (SRAM v2) [A:Save B:Back]" : "LOAD GAME (SRAM v2) [A:Load B:Back]",
            3,
            2
        );
        VDP_drawTextBG(WINDOW, "Persists party + all 5 equip slots.", 3, 3);

        for (u8 s = 0; s < MD07_SRAM_SLOTS; s++) {
            u8 by = (u8)(6u + s * 7u);
            ui_draw_box(ui_tile, 1, by, 38, 6);
            SramSlotSummary sum = md07_sram_peek(s);
            if (sum.status == SRAM_OK) {
                sprintf(
                    line,
                    "FILE %u  LV:%2u  HP:%3d  #%u",
                    (unsigned)(s + 1),
                    (unsigned)sum.level,
                    (int)sum.hp,
                    (unsigned)sum.save_seq
                );
            } else if (sum.status == SRAM_EMPTY) {
                sprintf(line, "FILE %u   [EMPTY SLOT]", (unsigned)(s + 1));
            } else {
                sprintf(line, "FILE %u   [CORRUPT DATA]", (unsigned)(s + 1));
            }
            VDP_drawTextBG(WINDOW, line, 6, by + 2);
            if (rt->menu.cursor == s) ui_draw_system2_menu_cursor(sys2_tile, 3, by + 2);
        }
        ui_draw_party_footer(ui_tile, party, rt->menu.msg);
    }
}
#endif
