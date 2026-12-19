#include <genesis.h>
#include <snd/xgm2.h>
#include <string.h>
#include "../build/md06_assets.h"
#include "../build/md07_inventory.h"
#include "../res/resources.h"
#include "event_vm.h"
#include "battle_fsm.h"
#include "save_sram.h"

#define VIEW_W_PX 320
#define VIEW_H_PX 224
#define METATILE_PX 16
#define MOVE_SPEED_PX 2

#define PASS_DOWN  0x01
#define PASS_LEFT  0x02
#define PASS_RIGHT 0x04
#define PASS_UP    0x08

typedef enum {
    SCENE_EXPLORE = 0,
    SCENE_BATTLE = 1
} AdvScene;

typedef enum {
    MENU_NONE = 0,
    MENU_ROOT = 1,
    MENU_ITEM = 2,
    MENU_EQUIP = 3,
    MENU_SKILL = 4,
    MENU_SAVE = 5,
    MENU_LOAD = 6
} MenuPage;

typedef struct {
    s16 hp;
    u16 max_hp;
    s16 mp;
    u16 max_mp;
    u16 atk_base;
    u16 def_base;
    u16 spi_base;
    u16 agi_base;
    u16 level;
    u32 exp;
    u32 gold;
    u8 equipped_weapon_idx; // item index in md07_items or 0xFF
    u8 equipped_shield_idx; // item index in md07_items or 0xFF
    u8 inv_qty[MD07_MAX_INV_SLOTS];
    u16 save_seq;
} PartyRuntime;

static AdvScene scene = SCENE_EXPLORE;
static AdvScene current_bgm = (AdvScene)255;
static u8 victory_bgm_started = 0;

static EventVm vm;
static BattleContext battle;
static PartyRuntime party;

static u8 map_index = 0;
static u16 logical_x = 3;
static u16 logical_y = 5;
static s16 pixel_x = 48;
static s16 pixel_y = 80;
static s16 cam_x = 0;
static s16 cam_y = 0;
static s8 facing_dx = 1;
static s8 facing_dy = 0;
static u8 facing_dir = 1;
static u8 walk_tick = 0;
static u8 moving = 0;
static s8 dir_x = 0;
static s8 dir_y = 0;
static u8 move_px_rem = 0;
static u8 dialog_open = 0;
static u16 prev_joy = 0;

static MenuPage menu_page = MENU_NONE;
static u8 menu_cursor = 0;
static u8 menu_dirty = 0;
static char menu_msg[34] = "";

static u16 hero_vram_tile;
static u16 npc_vram_tile;
static u16 menu_bg_tile;
static u16 battle_hero_vram_tile;
static u16 battle_enemy_vram_tile;
static u8 last_hero_frame = 255;
static u8 last_battle_pose = 255;

static const u32 solid_blue_tile[8] = {
    0x11111111, 0x11111111, 0x11111111, 0x11111111,
    0x11111111, 0x11111111, 0x11111111, 0x11111111
};

static void play_sfx(BattleSfxEvent ev) {
    switch (ev) {
        case BSFX_CURSOR:  XGM2_playPCM(sfx_cursor, sizeof(sfx_cursor), SOUND_PCM_CH1); break;
        case BSFX_CONFIRM: XGM2_playPCM(sfx_confirm, sizeof(sfx_confirm), SOUND_PCM_CH1); break;
        case BSFX_CANCEL:  XGM2_playPCM(sfx_cancel, sizeof(sfx_cancel), SOUND_PCM_CH1); break;
        case BSFX_ATTACK:  XGM2_playPCM(sfx_attack, sizeof(sfx_attack), SOUND_PCM_CH2); break;
        case BSFX_SKILL:   XGM2_playPCM(sfx_skill, sizeof(sfx_skill), SOUND_PCM_CH2); break;
        case BSFX_HEAL:    XGM2_playPCM(sfx_heal, sizeof(sfx_heal), SOUND_PCM_CH2); break;
        case BSFX_ERROR:   XGM2_playPCM(sfx_error, sizeof(sfx_error), SOUND_PCM_CH3); break;
        default: break;
    }
}

static void init_party_defaults(void) {
    memset(&party, 0, sizeof(party));
    const Md05ActorSpec *a = &md05_actors[0];
    party.max_hp = a->max_hp;
    party.hp = (s16)a->max_hp;
    party.max_mp = a->max_mp;
    party.mp = (s16)a->max_mp;
    party.atk_base = a->atk;
    party.def_base = a->def;
    party.spi_base = a->spi;
    party.agi_base = a->agi;
    party.level = 1;
    party.exp = 0;
    party.gold = 50;
    party.equipped_weapon_idx = 3; // BronzeSword
    party.equipped_shield_idx = 0xFF;
    for (u8 i = 0; i < MD07_ITEM_COUNT && i < MD07_MAX_INV_SLOTS; i++) {
        party.inv_qty[i] = md07_items[i].initial_qty;
    }
}

static u16 hero_atk_bonus(void) {
    if (party.equipped_weapon_idx < MD07_ITEM_COUNT) {
        return (u16)md07_items[party.equipped_weapon_idx].atk_bonus;
    }
    return 0;
}

static u16 hero_def_bonus(void) {
    if (party.equipped_shield_idx < MD07_ITEM_COUNT) {
        return (u16)md07_items[party.equipped_shield_idx].def_bonus;
    }
    return 0;
}

static u8 can_move(u16 lx, u16 ly, s8 dx, s8 dy, u8 dir_bit) {
    const Md03MapAsset *m = &md03_maps[map_index];
    s16 nx = (s16)lx + dx;
    s16 ny = (s16)ly + dy;
    if (nx < 0 || ny < 0 || nx >= (s16)m->logical_w || ny >= (s16)m->logical_h) return 0;
    if (vm_npc_blocks_tile(&vm, (u16)nx, (u16)ny)) return 0;
    return (m->collision[(u16)ny * m->logical_w + (u16)nx] & dir_bit) != 0;
}

static void update_camera(void) {
    const Md03MapAsset *m = &md03_maps[map_index];
    s16 max_cx = (s16)(m->logical_w * METATILE_PX) - VIEW_W_PX;
    s16 max_cy = (s16)(m->logical_h * METATILE_PX) - VIEW_H_PX;
    if (max_cx < 0) max_cx = 0;
    if (max_cy < 0) max_cy = 0;

    s16 cx = pixel_x + 8 - (VIEW_W_PX / 2);
    s16 cy = pixel_y + 8 - (VIEW_H_PX / 2);
    if (cx < 0) cx = 0;
    if (cy < 0) cy = 0;
    if (cx > max_cx) cx = max_cx;
    if (cy > max_cy) cy = max_cy;
    cam_x = cx;
    cam_y = cy;

    VDP_setHorizontalScroll(BG_B, -cam_x);
    VDP_setVerticalScroll(BG_B, cam_y);
    VDP_setHorizontalScroll(BG_A, -cam_x);
    VDP_setVerticalScroll(BG_A, cam_y);
}

static void update_explore_sprites_and_hud(void) {
    static const u8 walk_seq[4] = { 0, 1, 2, 1 };
    u8 pat = moving ? walk_seq[(walk_tick >> 2) & 3] : 1;
    u8 frame_idx = (u8)(facing_dir * 3 + pat);
    if (frame_idx != last_hero_frame) {
        VDP_loadTileData(md06_hero_anim_tiles[frame_idx], hero_vram_tile, 4, DMA);
        last_hero_frame = frame_idx;
    }

    u8 spr_idx = 0;
    VDP_setSpriteFull(
        0,
        pixel_x - cam_x,
        pixel_y - cam_y,
        SPRITE_SIZE(2, 2),
        TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_vram_tile),
        1
    );
    spr_idx = 1;

    for (u8 i = 0; i < vm.active_npc_count; i++) {
        s16 p_idx = vm.npcs[i].active_page_index;
        if (p_idx < 0 || !md04_pages[p_idx].has_graphic) continue;
        const Md04EventSpec *ev = &md04_events[vm.npcs[i].event_index];
        VDP_setSpriteFull(
            spr_idx,
            (s16)(ev->x * METATILE_PX) - cam_x,
            (s16)(ev->y * METATILE_PX) - cam_y,
            SPRITE_SIZE(2, 2),
            TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, npc_vram_tile),
            spr_idx + 1
        );
        spr_idx++;
    }
    VDP_setSpriteLink(spr_idx - 1, 0);
    VDP_updateSprites(spr_idx, DMA);

    char hud[40];
    sprintf(hud, "LV%u HP:%03d/%03u G:%03lu [B:MENU]",
        (unsigned)party.level, (int)party.hp, (unsigned)party.max_hp, (unsigned long)party.gold);
    VDP_drawTextBG(WINDOW, hud, 2, 0);
}

static void enter_explore_scene(void) {
    scene = SCENE_EXPLORE;
    if (current_bgm != SCENE_EXPLORE) {
        XGM2_play(bgm_explore);
        current_bgm = SCENE_EXPLORE;
    }

    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(FALSE, 1);
    VDP_setTextPalette(PAL3);

    PAL_setPalette(PAL0, md03_map_palette, DMA);
    PAL_setPalette(PAL1, md03_sprite_palette, DMA);
    PAL_setPalette(PAL3, md06_system_palette, DMA);

    VDP_loadTileData(md03_tiles_data, TILE_USER_INDEX, MD03_TILE_COUNT, DMA);
    hero_vram_tile = TILE_USER_INDEX + MD03_TILE_COUNT;
    npc_vram_tile = hero_vram_tile + 4;
    menu_bg_tile = npc_vram_tile + 4;
    last_hero_frame = 255;
    VDP_loadTileData(md06_npc_anim_tiles[2 * 3 + 1], npc_vram_tile, 4, DMA);
    VDP_loadTileData(solid_blue_tile, menu_bg_tile, 1, DMA);

    const Md03MapAsset *m = &md03_maps[map_index];
    for (u16 py = 0; py < m->phys_h; py++) {
        for (u16 px = 0; px < m->phys_w; px++) {
            u16 off = py * m->phys_w + px;
            if (m->bg_b[off] != 0) VDP_setTileMapXY(BG_B, m->bg_b[off] + TILE_USER_INDEX, px, py);
            if (m->bg_a[off] != 0) {
                u16 wa = m->bg_a[off];
                VDP_setTileMapXY(BG_A, (wa & 0xF800) | ((wa & 0x07FF) + TILE_USER_INDEX), px, py);
            }
        }
    }

    dialog_open = 0;
    menu_page = MENU_NONE;
    vm_refresh_map_npcs(&vm, map_index);
    update_camera();
    update_explore_sprites_and_hud();
}

static void render_dialog_window(void) {
    if (vm.state == VM_STATE_WAIT_DIALOG) {
        if (!dialog_open) {
            VDP_setWindowVPos(TRUE, 22);
            dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 22, 40, 6);
            VDP_drawTextBG(WINDOW, "+----------------------------------+", 2, 22);
            const char *txt = vm.dialog_text ? (vm.dialog_text + vm.dialog_offset) : "";
            char line[34];
            u8 row = 23;
            u16 pos = 0;
            while (txt[pos] != '\0' && row < 26) {
                u8 c = 0;
                while (txt[pos] != '\0' && txt[pos] != '\n' && c < 32) line[c++] = txt[pos++];
                line[c] = '\0';
                if (txt[pos] == '\n') pos++;
                VDP_drawTextBG(WINDOW, line, 4, row++);
            }
            VDP_drawTextBG(WINDOW, "[A: NEXT]", 27, 26);
            VDP_drawTextBG(WINDOW, "+----------------------------------+", 2, 27);
            vm.dialog_needs_redraw = 0;
        }
    } else if (vm.state == VM_STATE_WAIT_CHOICE) {
        if (!dialog_open) {
            VDP_setWindowVPos(TRUE, 22);
            dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 22, 40, 6);
            VDP_drawTextBG(WINDOW, "+-- CHOOSE ------------------------+", 2, 22);
            for (u8 i = 0; i < vm.choice_count && i < 4; i++) {
                const char *lbl = (vm.choice_str_ids[i] < MD04_STRING_COUNT)
                    ? (const char *)&md04_string_blob[md04_string_offsets[vm.choice_str_ids[i]]]
                    : "";
                char buf[34];
                sprintf(buf, "%c %s", (i == vm.choice_cursor) ? '>' : ' ', lbl);
                VDP_drawTextBG(WINDOW, buf, 4, 23 + i);
            }
            VDP_drawTextBG(WINDOW, "+----------------------------------+", 2, 27);
            vm.dialog_needs_redraw = 0;
        }
    } else if (dialog_open) {
        VDP_clearTextAreaBG(WINDOW, 0, 1, 40, 27);
        VDP_setWindowVPos(FALSE, 1);
        dialog_open = 0;
    }
}

static void save_current_to_slot(u8 slot) {
    Md07SaveData sd;
    memset(&sd, 0, sizeof(sd));
    party.save_seq++;
    sd.save_seq = party.save_seq;
    sd.logical_x = logical_x;
    sd.logical_y = logical_y;
    sd.facing_dir = facing_dir;
    sd.hp = party.hp;
    sd.max_hp = party.max_hp;
    sd.mp = party.mp;
    sd.max_mp = party.max_mp;
    sd.atk_base = party.atk_base;
    sd.def_base = party.def_base;
    sd.spi_base = party.spi_base;
    sd.agi_base = party.agi_base;
    sd.level = party.level;
    sd.exp = party.exp;
    sd.gold = party.gold;
    sd.equipped_weapon_idx = party.equipped_weapon_idx;
    sd.equipped_shield_idx = party.equipped_shield_idx;
    for (u8 i = 0; i < MD07_MAX_INV_SLOTS; i++) sd.inv_qty[i] = party.inv_qty[i];
    sd.switches_mask = vm_get_switch(&vm, 1) ? 1 : 0;
    sd.var1 = (s16)vm_get_variable(&vm, 1);

    if (md07_sram_save(slot, &sd) == SRAM_OK) {
        XGM2_playPCM(sfx_save, sizeof(sfx_save), SOUND_PCM_CH1);
        sprintf(menu_msg, "SAVED SLOT %u (SEQ #%u)", (unsigned)(slot + 1), (unsigned)party.save_seq);
    } else {
        XGM2_playPCM(sfx_error, sizeof(sfx_error), SOUND_PCM_CH1);
        sprintf(menu_msg, "SAVE FAILED!");
    }
}

static void load_slot_to_runtime(u8 slot) {
    Md07SaveData sd;
    SramStatus st = md07_sram_load(slot, &sd);
    if (st == SRAM_OK) {
        logical_x = sd.logical_x;
        logical_y = sd.logical_y;
        pixel_x = (s16)(logical_x * METATILE_PX);
        pixel_y = (s16)(logical_y * METATILE_PX);
        facing_dir = sd.facing_dir;
        party.hp = sd.hp;
        party.max_hp = sd.max_hp;
        party.mp = sd.mp;
        party.max_mp = sd.max_mp;
        party.atk_base = sd.atk_base;
        party.def_base = sd.def_base;
        party.spi_base = sd.spi_base;
        party.agi_base = sd.agi_base;
        party.level = sd.level;
        party.exp = sd.exp;
        party.gold = sd.gold;
        party.equipped_weapon_idx = sd.equipped_weapon_idx;
        party.equipped_shield_idx = sd.equipped_shield_idx;
        party.save_seq = sd.save_seq;
        for (u8 i = 0; i < MD07_MAX_INV_SLOTS; i++) party.inv_qty[i] = sd.inv_qty[i];
        vm_set_switch(&vm, 1, (sd.switches_mask & 1) != 0);
        vm_set_variable(&vm, 1, sd.var1);
        update_camera();
        update_explore_sprites_and_hud();
        XGM2_playPCM(sfx_load, sizeof(sfx_load), SOUND_PCM_CH1);
        sprintf(menu_msg, "LOADED SLOT %u (LV%u %ldG)",
            (unsigned)(slot + 1), (unsigned)party.level, (long)party.gold);
    } else if (st == SRAM_EMPTY) {
        XGM2_playPCM(sfx_error, sizeof(sfx_error), SOUND_PCM_CH1);
        sprintf(menu_msg, "SLOT %u IS EMPTY!", (unsigned)(slot + 1));
    } else {
        XGM2_playPCM(sfx_error, sizeof(sfx_error), SOUND_PCM_CH1);
        sprintf(menu_msg, "SLOT %u CRC ERROR!", (unsigned)(slot + 1));
    }
}

static void render_menu_window(void) {
    if (!menu_dirty) return;
    menu_dirty = 0;
    char line[38];

    VDP_clearTextAreaBG(WINDOW, 0, 14, 40, 14);
    VDP_drawTextBG(WINDOW, "+-- RM2K3 MENU --------------------+", 2, 14);
    sprintf(line, "HP:%03d/%03u MP:%02d/%02u ATK:%u DEF:%u",
        (int)party.hp, (unsigned)party.max_hp, (int)party.mp, (unsigned)party.max_mp,
        (unsigned)(party.atk_base + hero_atk_bonus()),
        (unsigned)(party.def_base + hero_def_bonus()));
    VDP_drawTextBG(WINDOW, line, 3, 15);
    sprintf(line, "LV:%u EXP:%03lu GOLD:%03lu (%u,%u)",
        (unsigned)party.level, (unsigned long)party.exp, (unsigned long)party.gold,
        (unsigned)logical_x, (unsigned)logical_y);
    VDP_drawTextBG(WINDOW, line, 3, 16);

    if (menu_page == MENU_ROOT) {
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
            sprintf(line, "%c %-30s", (menu_cursor == i) ? '>' : ' ', opts[i]);
            VDP_drawTextBG(WINDOW, line, 3, 18 + i);
        }
    } else if (menu_page == MENU_ITEM) {
        VDP_drawTextBG(WINDOW, "[ITEM] A:Use  B:Back", 3, 18);
        for (u8 i = 0; i < 3; i++) {
            const Md07ItemDef *it = &md07_items[i];
            sprintf(line, "%c %-12s x%u", (menu_cursor == i) ? '>' : ' ', it->name, (unsigned)party.inv_qty[i]);
            VDP_drawTextBG(WINDOW, line, 3, 19 + i);
        }
    } else if (menu_page == MENU_EQUIP) {
        VDP_drawTextBG(WINDOW, "[EQUIP] A:Toggle  B:Back", 3, 18);
        for (u8 r = 0; r < 3; r++) {
            u8 idx = (u8)(3 + r);
            const Md07ItemDef *it = &md07_items[idx];
            u8 eq = (idx == party.equipped_weapon_idx || idx == party.equipped_shield_idx);
            sprintf(line, "%c %-12s +%u %s",
                (menu_cursor == r) ? '>' : ' ',
                it->name,
                (unsigned)(it->atk_bonus ? it->atk_bonus : it->def_bonus),
                eq ? "[EQ]" : "    ");
            VDP_drawTextBG(WINDOW, line, 3, 19 + r);
        }
    } else if (menu_page == MENU_SKILL) {
        VDP_drawTextBG(WINDOW, "[SKILL] A:Cast  B:Back", 3, 18);
        sprintf(line, "%c Heal (5 MP -> +50 HP)", (menu_cursor == 0) ? '>' : ' ');
        VDP_drawTextBG(WINDOW, line, 3, 19);
        sprintf(line, "  PoisonStrike (Battle 4MP)");
        VDP_drawTextBG(WINDOW, line, 3, 20);
    } else if (menu_page == MENU_SAVE || menu_page == MENU_LOAD) {
        VDP_drawTextBG(WINDOW, (menu_page == MENU_SAVE) ? "[SAVE SRAM] A:Write B:Back" : "[LOAD SRAM] A:Read B:Back", 3, 18);
        for (u8 s = 0; s < MD07_SRAM_SLOTS; s++) {
            SramSlotSummary sum = md07_sram_peek(s);
            if (sum.status == SRAM_OK) {
                sprintf(line, "%c Slot %u: LV%u HP:%d #%u",
                    (menu_cursor == s) ? '>' : ' ', (unsigned)(s + 1),
                    (unsigned)sum.level, (int)sum.hp, (unsigned)sum.save_seq);
            } else if (sum.status == SRAM_EMPTY) {
                sprintf(line, "%c Slot %u: [EMPTY]", (menu_cursor == s) ? '>' : ' ', (unsigned)(s + 1));
            } else {
                sprintf(line, "%c Slot %u: [CORRUPT]", (menu_cursor == s) ? '>' : ' ', (unsigned)(s + 1));
            }
            VDP_drawTextBG(WINDOW, line, 3, 19 + s);
        }
    }

    sprintf(line, "%-34s", menu_msg);
    VDP_drawTextBG(WINDOW, line, 3, 26);
    VDP_drawTextBG(WINDOW, "+----------------------------------+", 2, 27);
}

static void set_menu_backdrop(u8 enable) {
    const Md03MapAsset *m = &md03_maps[map_index];
    u16 sx = (u16)(cam_x >> 3);
    u16 sy = (u16)(cam_y >> 3);
    u16 bg_attr = TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, menu_bg_tile);
    for (u16 row = 14; row < 29; row++) {
        u16 py = sy + row;
        if (py >= m->phys_h) break;
        for (u16 col = 0; col < 41; col++) {
            u16 px = sx + col;
            if (px >= m->phys_w) break;
            if (enable) {
                VDP_setTileMapXY(BG_B, bg_attr, px, py);
            } else {
                u16 wb = m->bg_b[py * m->phys_w + px];
                u16 attr = (wb != 0) ? (wb + TILE_USER_INDEX) : 0;
                VDP_setTileMapXY(BG_B, attr, px, py);
            }
        }
    }
}

static void close_menu(void) {
    menu_page = MENU_NONE;
    VDP_clearTextAreaBG(WINDOW, 0, 14, 40, 14);
    set_menu_backdrop(0);
    VDP_setWindowVPos(FALSE, 1);
    update_explore_sprites_and_hud();
}

static void enter_battle_scene(void);

static void step_menu_input(u16 edge) {
    u8 up = (edge & BUTTON_UP) != 0;
    u8 down = (edge & BUTTON_DOWN) != 0;
    u8 confirm = (edge & (BUTTON_A | BUTTON_C)) != 0;
    u8 cancel = (edge & BUTTON_B) != 0;

    if (menu_page == MENU_ROOT) {
        if (cancel) {
            play_sfx(BSFX_CANCEL);
            close_menu();
            return;
        }
        if (up && menu_cursor > 0) {
            menu_cursor--;
            play_sfx(BSFX_CURSOR);
            menu_dirty = 1;
        } else if (down && menu_cursor < 6) {
            menu_cursor++;
            play_sfx(BSFX_CURSOR);
            menu_dirty = 1;
        } else if (confirm) {
            if (menu_cursor == 0) {
                menu_page = MENU_ITEM; menu_cursor = 0; menu_msg[0] = '\0'; play_sfx(BSFX_CONFIRM); menu_dirty = 1;
            } else if (menu_cursor == 1) {
                menu_page = MENU_EQUIP; menu_cursor = 0; menu_msg[0] = '\0'; play_sfx(BSFX_CONFIRM); menu_dirty = 1;
            } else if (menu_cursor == 2) {
                menu_page = MENU_SKILL; menu_cursor = 0; menu_msg[0] = '\0'; play_sfx(BSFX_CONFIRM); menu_dirty = 1;
            } else if (menu_cursor == 3) {
                menu_page = MENU_SAVE; menu_cursor = 0; menu_msg[0] = '\0'; play_sfx(BSFX_CONFIRM); menu_dirty = 1;
            } else if (menu_cursor == 4) {
                menu_page = MENU_LOAD; menu_cursor = 0; menu_msg[0] = '\0'; play_sfx(BSFX_CONFIRM); menu_dirty = 1;
            } else if (menu_cursor == 5) {
                play_sfx(BSFX_CONFIRM);
                close_menu();
                enter_battle_scene();
                return;
            } else {
                play_sfx(BSFX_CANCEL);
                close_menu();
                return;
            }
        }
    } else {
        if (cancel) {
            play_sfx(BSFX_CANCEL);
            menu_page = MENU_ROOT;
            menu_cursor = 0;
            menu_msg[0] = '\0';
            menu_dirty = 1;
            return;
        }
        u8 max_cur = (menu_page == MENU_SAVE || menu_page == MENU_LOAD) ? 1 : (menu_page == MENU_SKILL ? 0 : 2);
        if (up && menu_cursor > 0) {
            menu_cursor--;
            play_sfx(BSFX_CURSOR);
            menu_dirty = 1;
        } else if (down && menu_cursor < max_cur) {
            menu_cursor++;
            play_sfx(BSFX_CURSOR);
            menu_dirty = 1;
        } else if (confirm) {
            if (menu_page == MENU_ITEM) {
                u8 idx = menu_cursor;
                const Md07ItemDef *it = &md07_items[idx];
                if (party.inv_qty[idx] == 0) {
                    play_sfx(BSFX_ERROR);
                    sprintf(menu_msg, "%s empty!", it->name);
                } else {
                    party.inv_qty[idx]--;
                    if (it->hp_restore > 0) {
                        party.hp += (s16)it->hp_restore;
                        if (party.hp > (s16)party.max_hp) party.hp = (s16)party.max_hp;
                    }
                    if (it->mp_restore > 0) {
                        party.mp += (s16)it->mp_restore;
                        if (party.mp > (s16)party.max_mp) party.mp = (s16)party.max_mp;
                    }
                    play_sfx(BSFX_HEAL);
                    sprintf(menu_msg, "Used %s!", it->name);
                    update_explore_sprites_and_hud();
                }
            } else if (menu_page == MENU_EQUIP) {
                u8 idx = (u8)(3 + menu_cursor);
                if (idx == 3 || idx == 4) {
                    party.equipped_weapon_idx = idx;
                    sprintf(menu_msg, "Equipped %s", md07_items[idx].name);
                } else {
                    party.equipped_shield_idx = (party.equipped_shield_idx == idx) ? 0xFF : idx;
                    sprintf(menu_msg, (party.equipped_shield_idx == idx) ? "Equipped %s" : "Removed Shield", md07_items[idx].name);
                }
                play_sfx(BSFX_CONFIRM);
            } else if (menu_page == MENU_SKILL) {
                if (party.mp >= 5) {
                    party.mp -= 5;
                    party.hp += 50;
                    if (party.hp > (s16)party.max_hp) party.hp = (s16)party.max_hp;
                    play_sfx(BSFX_HEAL);
                    sprintf(menu_msg, "Cast Heal +50 HP!");
                    update_explore_sprites_and_hud();
                } else {
                    play_sfx(BSFX_ERROR);
                    sprintf(menu_msg, "Not enough MP!");
                }
            } else if (menu_page == MENU_SAVE) {
                save_current_to_slot(menu_cursor);
            } else if (menu_page == MENU_LOAD) {
                load_slot_to_runtime(menu_cursor);
            }
            menu_dirty = 1;
        }
    }
    render_menu_window();
}

static void format_atb_bar(u16 gauge, char *out) {
    u8 filled = (u8)(((u32)gauge * 8u) / MD05_ATB_MAX);
    out[0] = '[';
    for (u8 i = 0; i < 8; i++) out[1 + i] = (i < filled) ? '=' : ' ';
    out[9] = ']';
    out[10] = '\0';
}

static void render_battle_ui(void) {
    if (battle.pending_sfx != BSFX_NONE) {
        if (battle.pending_sfx == BSFX_VICTORY) {
            if (!victory_bgm_started) {
                XGM2_play(bgm_victory);
                victory_bgm_started = 1;
                current_bgm = (AdvScene)255;
            }
        } else {
            play_sfx((BattleSfxEvent)battle.pending_sfx);
        }
        battle.pending_sfx = BSFX_NONE;
    }

    u8 desired_pose = 0;
    if (battle.state == BATTLE_EXECUTE_ACTION && battle.active_slot < MD05_MAX_PARTY) {
        desired_pose = (battle.chosen_action == ACT_SKILL) ? 2 : 1;
    }
    if (desired_pose != last_battle_pose) {
        VDP_loadTileData(md06_hero_battle_poses[desired_pose], battle_hero_vram_tile, 16, DMA);
        last_battle_pose = desired_pose;
    }

    if (!battle.ui_dirty) return;
    battle.ui_dirty = 0;

    u8 spr_idx = 0;
    const Md05TroopSpec *tr = &md05_troops[battle.troop_index];
    for (u8 i = 0; i < tr->member_count && i < MD05_MAX_ENEMIES; i++) {
        if (!battle.enemies[i].active || battle.enemies[i].dead) continue;
        VDP_setSpriteFull(
            spr_idx,
            (s16)tr->members[i].x,
            (s16)tr->members[i].y,
            SPRITE_SIZE(4, 4),
            TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, battle_enemy_vram_tile),
            spr_idx + 1
        );
        spr_idx++;
    }
    if (!battle.party[0].dead) {
        s16 hx = (desired_pose == 1) ? 72 : 48;
        VDP_setSpriteFull(
            spr_idx,
            hx,
            84,
            SPRITE_SIZE(4, 4),
            TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, battle_hero_vram_tile),
            0
        );
        spr_idx++;
    }
    if (spr_idx > 0) VDP_setSpriteLink(spr_idx - 1, 0);
    VDP_updateSprites(spr_idx, DMA);

    char line[38];
    VDP_clearTextAreaBG(WINDOW, 0, 17, 40, 11);
    VDP_drawTextBG(WINDOW, "+----------------------------------+", 2, 17);
    sprintf(line, "%-34s", battle.log_line);
    VDP_drawTextBG(WINDOW, line, 3, 18);

    if (battle.enemies[0].active) {
        char ebar[12];
        format_atb_bar(battle.enemies[0].atb_gauge, ebar);
        sprintf(line, "FOE:%-7s HP:%03d/%03u %s%s",
            battle.enemies[0].name, (int)battle.enemies[0].hp,
            (unsigned)battle.enemies[0].max_hp, ebar,
            battle.enemies[0].poison_turns ? " PSN" : "");
        VDP_drawTextBG(WINDOW, line, 3, 19);
    }

    char hbar[12];
    format_atb_bar(battle.party[0].atb_gauge, hbar);
    sprintf(line, "%-5s HP:%03d/%03u MP:%02d %s",
        battle.party[0].name, (int)battle.party[0].hp,
        (unsigned)battle.party[0].max_hp, (int)battle.party[0].mp, hbar);
    VDP_drawTextBG(WINDOW, line, 3, 21);

    if (battle.state == BATTLE_PLAYER_MENU) {
        char item_lbl[24];
        sprintf(item_lbl, "ITEM:Potion (x%u)", (unsigned)party.inv_qty[0]);
        const char *cmds[4] = { "ATTACK", "SKILL:PoisonStrike", item_lbl, "DEFEND" };
        for (u8 c = 0; c < 4; c++) {
            sprintf(line, "%c %-28s", (battle.menu_cursor == c) ? '>' : ' ', cmds[c]);
            VDP_drawTextBG(WINDOW, line, 3, 23 + c);
        }
    } else if (battle.state == BATTLE_TARGET_SELECT) {
        VDP_drawTextBG(WINDOW, "[A: CONFIRM TARGET]  [B: CANCEL]", 3, 24);
    } else if (battle.state == BATTLE_VICTORY) {
        sprintf(line, "VICTORY! +%lu EXP  +%lu GOLD",
            (unsigned long)battle.total_exp, (unsigned long)battle.total_gold);
        VDP_drawTextBG(WINDOW, line, 3, 24);
    }
    VDP_drawTextBG(WINDOW, "+----------------------------------+", 2, 27);
}

static void enter_battle_scene(void) {
    scene = SCENE_BATTLE;
    victory_bgm_started = 0;
    XGM2_play(bgm_battle);
    current_bgm = SCENE_BATTLE;

    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_setHorizontalScroll(BG_B, 0);
    VDP_setVerticalScroll(BG_B, 0);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(TRUE, 17);
    VDP_setTextPalette(PAL3);

    PAL_setPalette(PAL2, md06_backdrop_palette, DMA);
    PAL_setPalette(PAL3, md06_system_palette, DMA);

    VDP_loadTileData(md06_bg_tiles, TILE_USER_INDEX, MD06_BG_TILE_COUNT, DMA);
    for (u16 ty = 0; ty < 17; ty++) {
        for (u16 tx = 0; tx < 40; tx++) {
            u16 w = md06_bg_map[ty * 40 + tx];
            u16 attr = (w & 0xF800) | ((w & 0x07FF) + TILE_USER_INDEX);
            VDP_setTileMapXY(BG_B, attr, tx, ty);
        }
    }

    battle_hero_vram_tile = TILE_USER_INDEX + MD06_BG_TILE_COUNT;
    battle_enemy_vram_tile = battle_hero_vram_tile + 16;
    VDP_loadTileData(md06_enemy_tiles, battle_enemy_vram_tile, 16, DMA);
    last_battle_pose = 255;

    VDP_drawTextBG(WINDOW, "MD07 AUDIO + ITEMS + ATB", 2, 0);
    battle_start_with_party(
        &battle, 0, 0x20260701u,
        party.hp, party.max_hp, party.mp, party.max_mp,
        hero_atk_bonus(), hero_def_bonus(), party.inv_qty
    );
    render_battle_ui();
}

static void commit_battle_rewards(void) {
    if (battle.party[0].hp > 0) {
        party.hp = battle.party[0].hp;
        party.mp = battle.party[0].mp;
        party.exp += battle.total_exp;
        party.gold += battle.total_gold;
        while (party.exp >= (u32)(party.level * 50u)) {
            party.exp -= (u32)(party.level * 50u);
            party.level++;
            party.max_hp += 15;
            party.max_mp += 5;
            party.atk_base += 2;
            party.def_base += 1;
            party.hp = (s16)party.max_hp;
            party.mp = (s16)party.max_mp;
        }
    } else {
        // Recover cleanly in town on defeat
        party.hp = (s16)party.max_hp;
        party.mp = (s16)party.max_mp;
    }
}

int main(bool hardReset) {
    (void)hardReset;
    SYS_disableInts();
    VDP_setScreenWidth320();
    VDP_setHInterrupt(0);
    VDP_setScrollingMode(HSCROLL_PLANE, VSCROLL_PLANE);
    VDP_setWindowHPos(FALSE, 0);
    SYS_enableInts();

    XGM2_loadDriver(TRUE);
    init_party_defaults();
    vm_init(&vm);
    enter_explore_scene();

    while (1) {
        u16 joy = JOY_readJoypad(JOY_1);
        u16 edge = joy & ~prev_joy;

        if (scene == SCENE_EXPLORE) {
            if (menu_page != MENU_NONE) {
                step_menu_input(edge);
            } else {
                vm_step_frame(&vm, joy, prev_joy);

                if (vm_get_switch(&vm, 1)) {
                    vm_set_switch(&vm, 1, 0);
                    enter_battle_scene();
                } else if (vm.state == VM_STATE_IDLE) {
                    if (dialog_open) render_dialog_window();

                    if (moving) {
                        pixel_x += dir_x * MOVE_SPEED_PX;
                        pixel_y += dir_y * MOVE_SPEED_PX;
                        walk_tick++;
                        move_px_rem -= MOVE_SPEED_PX;
                        if (move_px_rem == 0) {
                            logical_x = (u16)((s16)logical_x + dir_x);
                            logical_y = (u16)((s16)logical_y + dir_y);
                            moving = 0;
                        }
                        update_camera();
                        update_explore_sprites_and_hud();
                    } else {
                        s8 dx = 0, dy = 0;
                        u8 bit = 0;
                        if (joy & BUTTON_RIGHT) { dx = 1; bit = PASS_RIGHT; facing_dir = 1; }
                        else if (joy & BUTTON_LEFT) { dx = -1; bit = PASS_LEFT; facing_dir = 3; }
                        else if (joy & BUTTON_DOWN) { dy = 1; bit = PASS_DOWN; facing_dir = 2; }
                        else if (joy & BUTTON_UP) { dy = -1; bit = PASS_UP; facing_dir = 0; }

                        if (bit != 0) {
                            facing_dx = dx;
                            facing_dy = dy;
                            if (can_move(logical_x, logical_y, dx, dy, bit)) {
                                moving = 1;
                                dir_x = dx;
                                dir_y = dy;
                                move_px_rem = METATILE_PX;
                            }
                            update_explore_sprites_and_hud();
                        } else if (edge & BUTTON_B) {
                            menu_page = MENU_ROOT;
                            menu_cursor = 0;
                            menu_msg[0] = '\0';
                            menu_dirty = 1;
                            set_menu_backdrop(1);
                            VDP_setWindowVPos(TRUE, 14);
                            play_sfx(BSFX_CONFIRM);
                            render_menu_window();
                        } else if (edge & (BUTTON_A | BUTTON_C)) {
                            s16 tx = (s16)logical_x + facing_dx;
                            s16 ty = (s16)logical_y + facing_dy;
                            if (tx >= 0 && ty >= 0) {
                                s16 act = vm_find_triggered_event(&vm, (u16)tx, (u16)ty, 0);
                                if (act >= 0) {
                                    play_sfx(BSFX_CONFIRM);
                                    vm_start_page(&vm, (u16)act);
                                }
                            }
                        } else if (edge & BUTTON_START) {
                            play_sfx(BSFX_CONFIRM);
                            enter_battle_scene();
                        }
                    }
                } else {
                    render_dialog_window();
                    update_explore_sprites_and_hud();
                }
            }
        } else {
            battle_step_frame(&battle, joy, prev_joy);
            if (battle.state == BATTLE_EXIT) {
                commit_battle_rewards();
                enter_explore_scene();
            } else {
                render_battle_ui();
            }
        }

        prev_joy = joy;
        SYS_doVBlankProcess();
    }
    return 0;
}
