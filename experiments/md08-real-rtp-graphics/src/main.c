#include <genesis.h>
#include <snd/xgm2.h>
#include <string.h>
#include "../build/md06_assets.h"
#include "../build/md07_inventory.h"
#include "../res/resources.h"
#include "event_vm.h"
#include "event_sprite.h"
#include "battle_fsm.h"
#include "battle_layout.h"
#include "save_sram.h"

#define VIEW_W_PX 320
#define VIEW_H_PX 224
#define METATILE_PX 16
#define MOVE_SPEED_PX 2
#define BATTLE_FIELD_H_PX 144
#define BATTLE_HERO_W_PX 48
#define BATTLE_HERO_H_PX 48
#define MD08_ASSET_DMA_TILES_PER_FRAME 220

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
static u16 logical_x = MD08_START_LOGICAL_X;
static u16 logical_y = MD08_START_LOGICAL_Y;
static s16 pixel_x = MD08_START_LOGICAL_X * METATILE_PX;
static s16 pixel_y = MD08_START_LOGICAL_Y * METATILE_PX;
static s16 cam_x = 0;
static s16 cam_y = 0;
static s8 facing_dx = 0;
static s8 facing_dy = 1;
static u8 facing_dir = 2;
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
static u8 event_menu_active = 0;
static char menu_msg[34] = "";

static u16 hero_vram_tile;
static u16 map_c_anim_vram_tile;
static u8 map_c_anim_frame;
static u8 map_c_anim_tick;
static u8 map_water_anim_frame;
static u16 event_sprite_vram_tile;
static u16 event_tile_vram_tile;
static u8 last_event_graphic_asset[MD08_EVENT_SPRITE_STORAGE_SLOT_COUNT];
static u8 last_event_graphic_frame[MD08_EVENT_SPRITE_STORAGE_SLOT_COUNT];
static u16 ui_vram_tile;
static u16 system2_vram_tile;
static u16 battle_hero_vram_tile[MD05_MAX_PARTY];
static u16 battle_enemy_vram_tile;
static u8 last_hero_frame = 255;
static u8 last_battle_pose[MD05_MAX_PARTY];

#define UI_TILE_BG0     0
#define UI_TILE_TL      4
#define UI_TILE_T       5
#define UI_TILE_TR      6
#define UI_TILE_L       7
#define UI_TILE_R       8
#define UI_TILE_BL      9
#define UI_TILE_B       10
#define UI_TILE_BR      11
#define UI_TILE_CURSOR  12
#define UI_TILE_BAR_BG  13
#define UI_TILE_BAR_HP  14
#define UI_TILE_BAR_MP  15
#define UI_TILE_BAR_ATB 16
#define UI_TILE_BG      UI_TILE_BG0
#define MENU_WINDOW_TOP_TILE 12
#define MENU_WINDOW_TOP_PX   (MENU_WINDOW_TOP_TILE * 8)

static void draw_ui_box(u8 x, u8 y, u8 w, u8 h) {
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

static void draw_ui_bar(u8 x, u8 y, u8 w, u16 cur, u16 max_val, u8 fill_tile) {
    u8 filled = 0;
    if (max_val > 0 && cur > 0) {
        u32 num = (u32)cur * (u32)w;
        filled = (u8)((num + max_val - 1) / max_val);
        if (filled > w) filled = w;
    }
    for (u8 i = 0; i < w; i++) {
        u8 t = (i < filled) ? fill_tile : UI_TILE_BAR_BG;
        VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, ui_vram_tile + t), x + i, y);
    }
}

static void draw_ui_cursor(u8 x, u8 y) {
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, ui_vram_tile + UI_TILE_CURSOR), x, y);
}

static void draw_system2_menu_cursor(u8 x, u8 y) {
    // RM2K3 System2A's first 16x16 hand points left; H-flip it so it points right at the menu item.
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 1), x, y);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 0), x + 1, y);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 11), x, y + 1);
    VDP_setTileMapXY(WINDOW, TILE_ATTR_FULL(PAL3, TRUE, FALSE, TRUE, system2_vram_tile + 10), x + 1, y + 1);
}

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

static u8 event_page_is_in_front_of_hero(const Md04EventSpec *event, const Md04PageSpec *page) {
    if (page->layer == 2) return 1;
    if (page->layer == 0) return 0;
    return (u16)(event->y * METATILE_PX) > (u16)pixel_y;
}

static void append_event_sprites(u8 in_front, u8 *sprite_index) {
    for (u8 i = 0; i < vm.active_npc_count; i++) {
        s16 page_index = vm.npcs[i].active_page_index;
        if (page_index < 0 || (u16)page_index >= MD04_PAGE_COUNT) continue;

        const Md04EventSpec *event = &md04_events[vm.npcs[i].event_index];
        const Md04PageSpec *page = &md04_pages[page_index];
        EventSpriteSelection selection;
        if (event_sprite_resolve(
                page, md04_event_graphics, MD04_EVENT_GRAPHIC_COUNT, &selection
            )) {
            if (event_page_is_in_front_of_hero(event, page) != in_front) continue;
            const u8 sprite_slot = event->sprite_vram_slot;
            if (sprite_slot >= MD08_EVENT_SPRITE_SLOT_COUNT) continue;

            const s16 screen_x = (s16)(event->x * METATILE_PX) - cam_x - 4;
            const s16 screen_y = (s16)(event->y * METATILE_PX) - cam_y - 16;
            if (screen_x < -24 || screen_x >= VIEW_W_PX || screen_y < -32 || screen_y >= VIEW_H_PX) {
                continue;
            }
            if (menu_page != MENU_NONE && screen_y + 32 > MENU_WINDOW_TOP_PX) {
                continue;
            }

            if (last_event_graphic_asset[sprite_slot] != selection.asset_id
                || last_event_graphic_frame[sprite_slot] != selection.frame_index) {
                const u16 tile = (u16)(event_sprite_vram_tile + (u16)sprite_slot * 12);
                /* Translucency is baked as deterministic checkerboard pixels; VDP sprites have no alpha. */
                VDP_loadTileData(
                    (const u32 *)md08_event_graphic_tiles[selection.asset_id][selection.frame_index],
                    tile, 12, DMA
                );
                last_event_graphic_asset[sprite_slot] = selection.asset_id;
                last_event_graphic_frame[sprite_slot] = selection.frame_index;
            }

            if (*sprite_index >= 80) continue;

            const u16 attr = TILE_ATTR_FULL(
                PAL2, selection.vdp_priority, FALSE, FALSE,
                (u16)(event_sprite_vram_tile + (u16)sprite_slot * 12)
            );
            VDP_setSpriteFull(
                *sprite_index, screen_x, screen_y, SPRITE_SIZE(3, 4), attr,
                (u8)(*sprite_index + 1)
            );
            (*sprite_index)++;
            continue;
        }

        EventTileSpriteSelection tile_sel;
        if (!event_tile_sprite_resolve(
                page, md04_event_tile_graphics, MD04_EVENT_TILE_GRAPHIC_COUNT, &tile_sel
            )) {
            continue;
        }
        if (event_page_is_in_front_of_hero(event, page) != in_front) continue;

        const s16 screen_x = (s16)(event->x * METATILE_PX) - cam_x;
        const s16 screen_y = (s16)(event->y * METATILE_PX) - cam_y;
        if (screen_x < -16 || screen_x >= VIEW_W_PX || screen_y < -16 || screen_y >= VIEW_H_PX) {
            continue;
        }
        if (menu_page != MENU_NONE && screen_y + 16 > MENU_WINDOW_TOP_PX) {
            continue;
        }
        if (*sprite_index >= 80) continue;

        const u8 tile_pal = md08_event_tile_palettes[tile_sel.tile_asset_id] & 0x03;
        const u16 attr = TILE_ATTR_FULL(
            tile_pal, tile_sel.vdp_priority, FALSE, FALSE,
            (u16)(event_tile_vram_tile + (u16)tile_sel.tile_asset_id * 4)
        );
        VDP_setSpriteFull(
            *sprite_index, screen_x, screen_y, SPRITE_SIZE(2, 2), attr,
            (u8)(*sprite_index + 1)
        );
        (*sprite_index)++;
    }
}

static void update_explore_sprites_and_hud(void) {
    static const u8 walk_seq[4] = { 0, 1, 2, 1 };
    u8 pat = moving ? walk_seq[(walk_tick >> 2) & 3] : 1;
    u8 frame_idx = (u8)(facing_dir * 3 + pat);
    if (frame_idx != last_hero_frame) {
        VDP_loadTileData((const u32 *)md08_hero_anim_tiles[frame_idx], hero_vram_tile, 12, DMA);
        last_hero_frame = frame_idx;
    }

    u8 spr_idx = 0;
    append_event_sprites(1, &spr_idx);
    s16 hero_sy = pixel_y - cam_y - 16;
    if (menu_page == MENU_NONE || hero_sy + 32 <= MENU_WINDOW_TOP_PX) {
        VDP_setSpriteFull(
            spr_idx,
            pixel_x - cam_x - 4,
            hero_sy,
            SPRITE_SIZE(3, 4),
            TILE_ATTR_FULL(PAL2, 0, FALSE, FALSE, hero_vram_tile),
            (u8)(spr_idx + 1)
        );
        spr_idx++;
    }
    append_event_sprites(0, &spr_idx);
    if (spr_idx > 0) {
        VDP_setSpriteLink(spr_idx - 1, 0);
        VDP_updateSprites(spr_idx, DMA);
    } else {
        VDP_clearSprites();
        VDP_updateSprites(0, DMA);
    }

#ifdef QA_SHOW_EXPLORE_HUD
    if (menu_page == MENU_NONE) {
        char hud[38];
        // Optional debug HUD (disabled by default to match RM2K3 exploration screen).
        draw_ui_box(2, 2, 36, 4);
        sprintf(hud, "LV%u HP:%03d/%03u MP:%02d/%02u G:%03lu",
            (unsigned)party.level, (int)party.hp, (unsigned)party.max_hp,
            (int)party.mp, (unsigned)party.max_mp, (unsigned long)party.gold);
        VDP_drawTextBG(WINDOW, hud, 4, 3);
        draw_ui_bar(4, 4, 9, (u16)(party.hp > 0 ? party.hp : 0), party.max_hp, UI_TILE_BAR_HP);
        draw_ui_bar(15, 4, 7, (u16)(party.mp > 0 ? party.mp : 0), party.max_mp, UI_TILE_BAR_MP);
    }
#endif
}

static void load_map_c_animation_frame(void) {
    for (u8 block = 0; block < 3; block++) {
        if ((MD08_MAP_ANIM_BLOCK_MASK & (1 << block)) == 0) continue;
        u16 first_tile = (u16)((block * 4 + map_c_anim_frame) * 4);
        VDP_loadTileData((const u32 *)&md08_c_animation_tiles[first_tile],
            map_c_anim_vram_tile + block * 4, 4, DMA);
    }
}

static void apply_map_water_animation_frame(void) {
    const Md03MapAsset *m = &md03_maps[map_index];
    for (u16 i = 0; i < m->water_anim_count; i++) {
        const Md03WaterAnimCell *cell = &m->water_anim[i];
        u16 px = cell->x * 2;
        u16 py = cell->y * 2;
        for (u16 q = 0; q < 4; q++) {
            u16 word = cell->frames[map_water_anim_frame][q];
            u16 attr = (word & 0xF800) | ((word & 0x07FF) + TILE_USER_INDEX);
            VDP_setTileMapXY(BG_B, attr, px + (q & 1), py + (q >> 1));
        }
    }
}

static void enter_explore_scene(void) {
    scene = SCENE_EXPLORE;
    if (current_bgm != SCENE_EXPLORE) {
        XGM2_play(bgm_explore);
        current_bgm = SCENE_EXPLORE;
    }

    SYS_doVBlankProcess();
    VDP_setEnable(FALSE);
    VDP_clearSprites();
    VDP_updateSprites(0, DMA);
    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
#ifdef QA_SHOW_EXPLORE_HUD
    VDP_setWindowVPos(FALSE, 6);
#else
    VDP_setWindowVPos(FALSE, 0);
#endif
    VDP_setTextPalette(PAL3);
    VDP_setTextPriority(TRUE);

    PAL_setPalette(PAL0, md08_explore_pal0, DMA);
    PAL_setPalette(PAL1, md08_explore_pal1, DMA);
    PAL_setPalette(PAL2, md08_explore_pal2, DMA);
    PAL_setPalette(PAL3, md08_system_palette, DMA);

    VDP_loadTileData((const u32 *)md08_map_tiles_data, TILE_USER_INDEX, MD08_MAP_TILE_COUNT, DMA);
    map_c_anim_vram_tile = TILE_USER_INDEX + MD08_MAP_TILE_COUNT;
    map_c_anim_frame = 0;
    map_c_anim_tick = 0;
    map_water_anim_frame = 0;
    load_map_c_animation_frame();
    hero_vram_tile = map_c_anim_vram_tile + 12;
    event_sprite_vram_tile = hero_vram_tile + 12;
    event_tile_vram_tile = event_sprite_vram_tile + MD08_EVENT_SPRITE_VRAM_TILES;
    ui_vram_tile = event_tile_vram_tile + (MD04_EVENT_TILE_GRAPHIC_COUNT * 4);
    if (MD04_EVENT_TILE_GRAPHIC_COUNT > 0) {
        VDP_loadTileData(
            (const u32 *)md08_event_tile_graphics,
            event_tile_vram_tile,
            MD04_EVENT_TILE_GRAPHIC_COUNT * 4,
            DMA
        );
    }
    last_hero_frame = 255;
    for (u8 i = 0; i < MD08_EVENT_SPRITE_SLOT_COUNT; i++) {
        last_event_graphic_asset[i] = MD04_NO_EVENT_GRAPHIC;
        last_event_graphic_frame[i] = 255;
    }
    VDP_loadTileData((const u32 *)md08_ui_tiles, ui_vram_tile, MD08_UI_TILE_COUNT, DMA);
    system2_vram_tile = ui_vram_tile + MD08_UI_TILE_COUNT;
    VDP_loadTileData((const u32 *)md08_system2_tiles, system2_vram_tile, MD08_SYSTEM2_TILE_COUNT, DMA);

    const Md03MapAsset *m = &md03_maps[map_index];
    const u16 *bg_b_src = m->bg_b;
    const u16 *bg_a_src = m->bg_a;
    for (u16 py = 0; py < m->phys_h; py++) {
        for (u16 px = 0; px < m->phys_w; px++) {
            u16 off = py * m->phys_w + px;
            u16 wb = bg_b_src[off];
            if (wb != 0) {
                VDP_setTileMapXY(BG_B, (wb & 0xF800) | ((wb & 0x07FF) + TILE_USER_INDEX), px, py);
            }
            u16 wa = bg_a_src[off];
            if (wa != 0) {
                VDP_setTileMapXY(BG_A, (wa & 0xF800) | ((wa & 0x07FF) + TILE_USER_INDEX), px, py);
            }
        }
    }
    for (u16 i = 0; i < MD08_MAP_ANIM_CELL_COUNT; i++) {
        const Md08MapAnimCell *cell = &md08_map_anim_cells[i];
        u16 px = cell->x * 2;
        u16 py = cell->y * 2;
        u16 tile = map_c_anim_vram_tile + cell->block * 4;
        for (u8 quadrant = 0; quadrant < 4; quadrant++) {
            u16 qx = px + (quadrant & 1);
            u16 qy = py + (quadrant >> 1);
            u16 attributes = cell->attributes[quadrant] & 0xF800;
            u16 tile_index = (tile + quadrant) & 0x07FF;
            VDP_setTileMapXY(BG_B, attributes | tile_index, qx, qy);
        }
    }
    apply_map_water_animation_frame();

    dialog_open = 0;
    menu_page = MENU_NONE;
    vm_refresh_map_npcs(&vm, map_index);
    update_camera();
    update_explore_sprites_and_hud();
    SYS_doVBlankProcess();
    VDP_setEnable(TRUE);
}

static void apply_explore_screen_tint(void) {
    if (!vm.tint_dirty) return;
    vm.tint_dirty = 0;
    if (vm.tint_r == 100 && vm.tint_g == 100 && vm.tint_b == 100) {
        PAL_setPalette(PAL0, md08_explore_pal0, DMA);
        PAL_setPalette(PAL1, md08_explore_pal1, DMA);
        PAL_setPalette(PAL2, md08_explore_pal2, DMA);
        return;
    }
    const u16 *src_pals[3] = { md08_explore_pal0, md08_explore_pal1, md08_explore_pal2 };
    u16 tinted[16];
    for (u8 p = 0; p < 3; p++) {
        tinted[0] = src_pals[p][0];
        for (u8 i = 1; i < 16; i++) {
            tinted[i] = vm_apply_bgr9_tint(src_pals[p][i], vm.tint_r, vm.tint_g, vm.tint_b);
        }
        PAL_setPalette(p, tinted, DMA);
    }
}

static void render_dialog_window(void) {
    if (vm.state == VM_STATE_WAIT_DIALOG) {
        if (!dialog_open) {
            VDP_setWindowVPos(TRUE, 20);
            dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
            draw_ui_box(2, 20, 36, 6);
            if (vm.face_str_id < MD04_STRING_COUNT) {
                const char *fname = (const char *)&md04_string_blob[md04_string_offsets[vm.face_str_id]];
                if (fname[0] != '\0') {
                    char fhdr[24];
                    sprintf(fhdr, "[%.14s #%u]", fname, (unsigned)vm.face_index);
                    VDP_drawTextBG(WINDOW, fhdr, 4, 20);
                }
            }
            const char *txt = vm.dialog_text ? (vm.dialog_text + vm.dialog_offset) : "";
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
            vm.dialog_needs_redraw = 0;
        }
    } else if (vm.state == VM_STATE_WAIT_CHOICE) {
        if (!dialog_open) {
            VDP_setWindowVPos(TRUE, 20);
            dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
            draw_ui_box(2, 20, 36, 6);
            for (u8 i = 0; i < vm.choice_count && i < MD04_MAX_CHOICES_PER_PROMPT; i++) {
                const char *lbl = (vm.choice_str_ids[i] < MD04_STRING_COUNT)
                    ? (const char *)&md04_string_blob[md04_string_offsets[vm.choice_str_ids[i]]]
                    : "";
                VDP_drawTextBG(WINDOW, lbl, 5, 21 + i);
                if (i == vm.choice_cursor) draw_ui_cursor(3, 21 + i);
            }
            vm.dialog_needs_redraw = 0;
        }
    } else if (vm.state == VM_STATE_WAIT_INPUT_NUMBER) {
        if (!dialog_open) {
            VDP_setWindowVPos(TRUE, 20);
            dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            char buf[34];
            VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
            draw_ui_box(2, 20, 36, 6);
            sprintf(buf, "INPUT NUMBER (%u DIGITS)", (unsigned)vm.input_number_digits);
            VDP_drawTextBG(WINDOW, buf, 4, 21);
            sprintf(buf, "VALUE: %ld", (long)vm.input_number_value);
            VDP_drawTextBG(WINDOW, buf, 4, 22);
            VDP_drawTextBG(WINDOW, "[UP/DN: EDIT  A: OK]", 4, 24);
            vm.dialog_needs_redraw = 0;
        }
    } else if (dialog_open) {
        VDP_clearTextAreaBG(WINDOW, 0, 20, 40, 7);
#ifdef QA_SHOW_EXPLORE_HUD
        VDP_setWindowVPos(FALSE, 6);
#else
        VDP_setWindowVPos(FALSE, 0);
#endif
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
    char line[36];

    VDP_clearTextAreaBG(WINDOW, 0, 12, 40, 15);
    draw_ui_box(2, 12, 36, 14);
    sprintf(line, "HP:%03d/%03u", (int)party.hp, (unsigned)party.max_hp);
    VDP_drawTextBG(WINDOW, line, 4, 13);
    draw_ui_bar(15, 13, 8, (u16)(party.hp > 0 ? party.hp : 0), party.max_hp, UI_TILE_BAR_HP);
    sprintf(line, "MP:%02d/%02u", (int)party.mp, (unsigned)party.max_mp);
    VDP_drawTextBG(WINDOW, line, 24, 13);
    draw_ui_bar(32, 13, 5, (u16)(party.mp > 0 ? party.mp : 0), party.max_mp, UI_TILE_BAR_MP);
    sprintf(line, "LV:%u EXP:%03lu GOLD:%03lu ATK:%u DEF:%u",
        (unsigned)party.level, (unsigned long)party.exp, (unsigned long)party.gold,
        (unsigned)(party.atk_base + hero_atk_bonus()),
        (unsigned)(party.def_base + hero_def_bonus()));
    VDP_drawTextBG(WINDOW, line, 4, 14);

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
            VDP_drawTextBG(WINDOW, opts[i], 5, 16 + i);
            if (menu_cursor == i) draw_system2_menu_cursor(3, 16 + i);
        }
    } else if (menu_page == MENU_ITEM) {
        VDP_drawTextBG(WINDOW, "ITEM  [A:Use  B:Back]", 4, 16);
        for (u8 i = 0; i < 3; i++) {
            const Md07ItemDef *it = &md07_items[i];
            sprintf(line, "%-14s x%u", it->name, (unsigned)party.inv_qty[i]);
            VDP_drawTextBG(WINDOW, line, 5, 17 + i);
            if (menu_cursor == i) draw_system2_menu_cursor(3, 17 + i);
        }
    } else if (menu_page == MENU_EQUIP) {
        VDP_drawTextBG(WINDOW, "EQUIP  [A:Toggle  B:Back]", 4, 16);
        for (u8 r = 0; r < 3; r++) {
            u8 idx = (u8)(3 + r);
            const Md07ItemDef *it = &md07_items[idx];
            u8 eq = (idx == party.equipped_weapon_idx || idx == party.equipped_shield_idx);
            sprintf(line, "%-14s +%u %s",
                it->name,
                (unsigned)(it->atk_bonus ? it->atk_bonus : it->def_bonus),
                eq ? "[EQ]" : "    ");
            VDP_drawTextBG(WINDOW, line, 5, 17 + r);
            if (menu_cursor == r) draw_system2_menu_cursor(3, 17 + r);
        }
    } else if (menu_page == MENU_SKILL) {
        VDP_drawTextBG(WINDOW, "SKILL  [A:Cast  B:Back]", 4, 16);
        VDP_drawTextBG(WINDOW, "Heal (5 MP -> +50 HP)", 5, 17);
        if (menu_cursor == 0) draw_system2_menu_cursor(3, 17);
        VDP_drawTextBG(WINDOW, "PoisonStrike (Battle 4MP)", 5, 18);
    } else if (menu_page == MENU_SAVE || menu_page == MENU_LOAD) {
        VDP_drawTextBG(WINDOW, (menu_page == MENU_SAVE) ? "SAVE SRAM [A:Write B:Back]" : "LOAD SRAM [A:Read B:Back]", 4, 16);
        for (u8 s = 0; s < MD07_SRAM_SLOTS; s++) {
            SramSlotSummary sum = md07_sram_peek(s);
            if (sum.status == SRAM_OK) {
                sprintf(line, "Slot %u: LV%u HP:%d #%u",
                    (unsigned)(s + 1), (unsigned)sum.level, (int)sum.hp, (unsigned)sum.save_seq);
            } else if (sum.status == SRAM_EMPTY) {
                sprintf(line, "Slot %u: [EMPTY]", (unsigned)(s + 1));
            } else {
                sprintf(line, "Slot %u: [CORRUPT]", (unsigned)(s + 1));
            }
            VDP_drawTextBG(WINDOW, line, 5, 17 + s);
            if (menu_cursor == s) draw_system2_menu_cursor(3, 17 + s);
        }
    }

    sprintf(line, "%-32s", menu_msg);
    VDP_drawTextBG(WINDOW, line, 4, 24);
}

static void set_menu_backdrop(u8 enable) {
    const Md03MapAsset *m = &md03_maps[map_index];
    const u16 *bg_b_src = m->bg_b;
    u16 sx = (u16)(cam_x >> 3);
    u16 sy = (u16)(cam_y >> 3);
    u16 bg_attr = TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, ui_vram_tile + UI_TILE_BG);
    for (u16 row = MENU_WINDOW_TOP_TILE; row < 28; row++) {
        u16 py = sy + row;
        if (py >= m->phys_h) break;
        for (u16 col = 0; col < 41; col++) {
            u16 px = sx + col;
            if (px >= m->phys_w) break;
            if (enable) {
                VDP_setTileMapXY(BG_B, bg_attr, px, py);
            } else {
                u16 wb = bg_b_src[py * m->phys_w + px];
                u16 attr = (wb != 0) ? ((wb & 0xF800) | ((wb & 0x07FF) + TILE_USER_INDEX)) : 0;
                VDP_setTileMapXY(BG_B, attr, px, py);
            }
        }
    }
}

static void open_event_menu_page(MenuPage initial_page) {
    if (dialog_open) {
        dialog_open = 0;
#ifdef QA_SHOW_EXPLORE_HUD
        VDP_setWindowVPos(FALSE, 6);
#else
        VDP_setWindowVPos(FALSE, 0);
#endif
    }
    menu_page = initial_page;
    menu_cursor = 0;
    menu_msg[0] = '\0';
    menu_dirty = 1;
    event_menu_active = 1;
    set_menu_backdrop(1);
    VDP_setWindowVPos(TRUE, MENU_WINDOW_TOP_TILE);
    update_explore_sprites_and_hud();
    play_sfx(BSFX_CONFIRM);
    render_menu_window();
}

static void close_menu(void) {
    menu_page = MENU_NONE;
    if (event_menu_active) {
        event_menu_active = 0;
        vm_resume_after_menu(&vm);
    }
    VDP_clearTextAreaBG(WINDOW, 0, 13, 40, 15);
    set_menu_backdrop(0);
    apply_map_water_animation_frame();
#ifdef QA_SHOW_EXPLORE_HUD
    VDP_setWindowVPos(FALSE, 6);
#else
    VDP_setWindowVPos(FALSE, 0);
#endif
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
            if (event_menu_active) {
                close_menu();
            } else {
                menu_page = MENU_ROOT;
                menu_cursor = 0;
                menu_msg[0] = '\0';
                menu_dirty = 1;
            }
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


static const char *battle_state_code(const BattlerSlot *slot) {
    if (slot->dead) return "X";
    if (slot->poison_turns) return "P";
    if (slot->defending) return "D";
    return " ";
}

static void load_md08_tiles_staggered(const u32 tiles[][8], u16 tile_base, u16 tile_count) {
    for (u16 offset = 0; offset < tile_count; offset += MD08_ASSET_DMA_TILES_PER_FRAME) {
        u16 count = (u16)(tile_count - offset);
        if (count > MD08_ASSET_DMA_TILES_PER_FRAME) count = MD08_ASSET_DMA_TILES_PER_FRAME;
        VDP_loadTileData((const u32 *)tiles[offset], (u16)(tile_base + offset), count, DMA);
        VDP_waitVSync();
    }
}

static u8 append_battle_monster(u8 spr_idx, u8 asset_index, s16 x, s16 y) {
    const Md08EnemyAssetSpec *asset = &md08_enemy_assets[asset_index];
    for (u8 i = 0; i < asset->chunk_count; i++) {
        const Md08SpriteChunkSpec *chunk = &md08_enemy_sprite_chunks[asset->first_chunk + i];
        VDP_setSpriteFull(
            spr_idx,
            (s16)(x + chunk->x_px),
            (s16)(y + chunk->y_px),
            SPRITE_SIZE(chunk->width_tiles, chunk->height_tiles),
            TILE_ATTR_FULL(PAL2, 0, FALSE, FALSE, battle_enemy_vram_tile + chunk->tile_offset),
            spr_idx + 1
        );
        spr_idx++;
    }
    return spr_idx;
}

static u8 append_battle_hero(u8 spr_idx, s16 x, s16 y, u16 hero_tile) {
    // RM2K3 BattleCharSet poses already face left toward the enemies; do not H-flip them.
    VDP_setSpriteFull(spr_idx, x,      y,      SPRITE_SIZE(4, 4), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 0),  spr_idx + 1); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 32, y,      SPRITE_SIZE(2, 4), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 16), spr_idx + 1); spr_idx++;
    VDP_setSpriteFull(spr_idx, x,      y + 32, SPRITE_SIZE(4, 2), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 24), spr_idx + 1); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 32, y + 32, SPRITE_SIZE(2, 2), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 32), spr_idx + 1); spr_idx++;
    return spr_idx;
}

static u8 append_battle_target_cursor(u8 spr_idx, s16 x, s16 y) {
    if (y < 1) y = 1;
    VDP_setSpriteFull(spr_idx, x, y, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 0), spr_idx + 1); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 8, y, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 1), spr_idx + 1); spr_idx++;
    VDP_setSpriteFull(spr_idx, x, y + 8, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 10), spr_idx + 1); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 8, y + 8, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 11), spr_idx + 1); spr_idx++;
    return spr_idx;
}

static void render_battle_sprites(void) {
    u8 hero_slots[MD05_MAX_PARTY];
    u8 enemy_slots[MD05_MAX_ENEMIES];
    u16 hero_widths[MD05_MAX_PARTY];
    u16 hero_heights[MD05_MAX_PARTY];
    s16 actor_x[MD05_MAX_PARTY];
    s16 actor_y[MD05_MAX_PARTY];
    u16 enemy_widths[MD05_MAX_ENEMIES];
    u16 enemy_heights[MD05_MAX_ENEMIES];
    s16 troop_x[MD05_MAX_ENEMIES];
    s16 troop_y[MD05_MAX_ENEMIES];
    u8 enemy_asset_by_slot[MD05_MAX_ENEMIES] = { 0 };
    Md08BattleRect hero_rects[MD05_MAX_PARTY];
    Md08BattleRect enemy_rects[MD05_MAX_ENEMIES];
    Md08BattleRect hero_by_slot[MD05_MAX_PARTY] = { 0 };
    Md08BattleRect enemy_by_slot[MD05_MAX_ENEMIES] = { 0 };
    u8 hero_count = 0;
    u8 enemy_count = 0;
    u8 spr_idx = 0;
    const Md05TroopSpec *tr = &md05_troops[battle.troop_index];

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        if (!battle.party[i].active || battle.party[i].dead) continue;
        if (battle.party[i].asset_index >= MD08_BATTLE_ACTOR_COUNT) continue;
        hero_slots[hero_count] = i;
        hero_widths[hero_count] = BATTLE_HERO_W_PX;
        hero_heights[hero_count] = BATTLE_HERO_H_PX;
        actor_x[hero_count] = (s16)md08_battle_actor_x[battle.party[i].asset_index];
        actor_y[hero_count] = (s16)md08_battle_actor_y[battle.party[i].asset_index];
        hero_count++;
    }
    for (u8 i = 0; i < tr->member_count && i < MD05_MAX_ENEMIES; i++) {
        if (!battle.enemies[i].active || battle.enemies[i].dead) continue;
        enemy_slots[enemy_count] = i;
        enemy_asset_by_slot[i] = md08_enemy_asset_for_enemy[battle.enemies[i].spec_index];
        enemy_widths[enemy_count] = md08_enemy_assets[enemy_asset_by_slot[i]].width_px;
        enemy_heights[enemy_count] = md08_enemy_assets[enemy_asset_by_slot[i]].height_px;
        troop_x[enemy_count] = (s16)tr->members[i].x;
        troop_y[enemy_count] = (s16)tr->members[i].y;
        enemy_count++;
    }

    if (hero_count && md08_layout_party_authored(
            actor_x, actor_y, hero_widths, hero_heights, hero_count,
            VIEW_W_PX, BATTLE_FIELD_H_PX, hero_rects)) {
        for (u8 i = 0; i < hero_count; i++) hero_by_slot[hero_slots[i]] = hero_rects[i];
    } else if (hero_count && md08_layout_party(
            hero_widths, hero_heights, hero_count, VIEW_W_PX, BATTLE_FIELD_H_PX, hero_rects)) {
        for (u8 i = 0; i < hero_count; i++) hero_by_slot[hero_slots[i]] = hero_rects[i];
    }
    if (enemy_count && (tr->auto_alignment
        ? md08_layout_enemies_auto(enemy_widths, enemy_heights, enemy_count,
                                   VIEW_W_PX, BATTLE_FIELD_H_PX, enemy_rects)
        : md08_layout_enemies(troop_x, troop_y, enemy_widths, enemy_heights,
                              enemy_count, VIEW_W_PX, BATTLE_FIELD_H_PX, enemy_rects))) {
        for (u8 i = 0; i < enemy_count; i++) enemy_by_slot[enemy_slots[i]] = enemy_rects[i];
    }

    for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
        Md08BattleRect *r = &enemy_by_slot[i];
        if (r->width == 0) continue;
        s16 lunge = 0;
        if (battle.state == BATTLE_EXECUTE_ACTION && battle.active_slot == MD05_MAX_PARTY + i
            && battle.chosen_action == ACT_ATTACK && battle.timer_frames > 30
            && battle.target_cursor < MD05_MAX_PARTY && hero_by_slot[battle.target_cursor].width) {
            lunge = md08_battle_attack_lunge_x(r, &hero_by_slot[battle.target_cursor], 16);
        }
        spr_idx = append_battle_monster(
            spr_idx,
            enemy_asset_by_slot[i],
            (s16)(r->x + lunge),
            r->y
        );
    }
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        Md08BattleRect *r = &hero_by_slot[i];
        if (r->width == 0) continue;
        s16 lunge = 0;
        if (battle.state == BATTLE_EXECUTE_ACTION && battle.active_slot == i && battle.timer_frames > 30) {
            u8 attack_target = (u8)(battle.chosen_action == ACT_ATTACK);
            u8 damaging_skill = (u8)(battle.chosen_action == ACT_SKILL
                && battle.chosen_skill_idx < MD05_SKILL_COUNT
                && !md05_skills[battle.chosen_skill_idx].is_heal);
            if ((attack_target || damaging_skill) && battle.target_cursor < MD05_MAX_ENEMIES
                && enemy_by_slot[battle.target_cursor].width) {
                lunge = md08_battle_attack_lunge_x(
                    r,
                    &enemy_by_slot[battle.target_cursor],
                    attack_target ? 16 : 8
                );
            }
        }
        spr_idx = append_battle_hero(
            spr_idx,
            (s16)(r->x + lunge),
            r->y,
            battle_hero_vram_tile[i]
        );
    }

    if (battle.state == BATTLE_TARGET_SELECT) {
        u8 party_target = (u8)(battle.chosen_action == ACT_ITEM
            || (battle.chosen_action == ACT_SKILL && md05_skills[battle.chosen_skill_idx].is_heal));
        Md08BattleRect *target = party_target
            ? &hero_by_slot[battle.target_cursor]
            : &enemy_by_slot[battle.target_cursor];
        if (target->width) {
            s16 cx = (s16)(target->x + (target->width - 16) / 2);
            s16 cy = (s16)(target->y - 18);
            spr_idx = append_battle_target_cursor(spr_idx, cx, cy);
        }
    }
    if (spr_idx > 0) VDP_setSpriteLink(spr_idx - 1, 0);
    VDP_updateSprites(spr_idx, DMA);
}

static void draw_battle_command_cursor(u8 y) {
    draw_ui_cursor(31, y);
}

static void draw_battle_ui_frame(void) {
    draw_ui_box(1, 18, 38, 4);
    draw_ui_box(1, 22, 13, 6);
    draw_ui_box(14, 22, 16, 6);
    draw_ui_box(30, 22, 9, 6);
    VDP_drawTextBG(WINDOW, "ENEMY", 2, 22);
    VDP_drawTextBG(WINDOW, "HP", 9, 22);
    VDP_drawTextBG(WINDOW, "T", 11, 22);
    VDP_drawTextBG(WINDOW, "S", 12, 22);
    VDP_drawTextBG(WINDOW, "GROUP", 15, 22);
    VDP_drawTextBG(WINDOW, "HP", 21, 22);
    VDP_drawTextBG(WINDOW, "MP", 24, 22);
    VDP_drawTextBG(WINDOW, "T", 27, 22);
    VDP_drawTextBG(WINDOW, "S", 28, 22);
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

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        if (!battle.party[i].active || battle.party[i].asset_index >= MD08_BATTLE_ACTOR_COUNT) continue;
        u8 desired_pose = (u8)(battle.state == BATTLE_VICTORY ? 3 : 0);
        if (battle.state == BATTLE_EXECUTE_ACTION && battle.active_slot == i) {
            if (battle.chosen_action == ACT_SKILL) {
                desired_pose = (battle.timer_frames > 12) ? 2 : 0;
            } else if (battle.chosen_action == ACT_ATTACK) {
                if (battle.timer_frames > 33) desired_pose = 1;
                else if (battle.timer_frames > 18) desired_pose = 2;
            }
        }
        if (desired_pose != last_battle_pose[i]) {
            u16 actor_index = battle.party[i].asset_index;
            VDP_loadTileData(
                (const u32 *)md08_battle_hero_poses[actor_index][desired_pose],
                battle_hero_vram_tile[i],
                36,
                DMA
            );
            last_battle_pose[i] = desired_pose;
        }
    }

    render_battle_sprites();

    if (!battle.ui_dirty) return;
    battle.ui_dirty = 0;

    char line[40];
    sprintf(line, "%-36.36s", battle.log_line);
    VDP_drawTextBG(WINDOW, line, 2, 20);

    for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
        BattlerSlot *enemy = &battle.enemies[i];
        u8 y = (u8)(23 + i);
        if (!enemy->active) continue;
        u8 is_enemy_target = (u8)(battle.state == BATTLE_TARGET_SELECT
            && battle.chosen_action != ACT_ITEM
            && !(battle.chosen_action == ACT_SKILL && md05_skills[battle.chosen_skill_idx].is_heal)
            && battle.target_cursor == i);
        sprintf(line, is_enemy_target ? ">%-6.6s" : " %-6.6s", enemy->name);
        VDP_drawTextBG(WINDOW, line, 2, y);
        draw_ui_bar(9, y, 2, (u16)(enemy->hp > 0 ? enemy->hp : 0), enemy->max_hp, UI_TILE_BAR_HP);
        draw_ui_bar(11, y, 1, enemy->atb_gauge, 1000, UI_TILE_BAR_ATB);
        VDP_drawTextBG(WINDOW, battle_state_code(enemy), 12, y);
    }

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        BattlerSlot *actor = &battle.party[i];
        u8 y = (u8)(23 + i);
        if (!actor->active) continue;
        u8 party_target = (u8)(battle.state == BATTLE_TARGET_SELECT
            && (battle.chosen_action == ACT_ITEM
                || (battle.chosen_action == ACT_SKILL && md05_skills[battle.chosen_skill_idx].is_heal))
            && battle.target_cursor == i);
        sprintf(line, party_target ? ">%-5.5s" : " %-5.5s", actor->name);
        VDP_drawTextBG(WINDOW, line, 15, y);
        draw_ui_bar(21, y, 2, (u16)(actor->hp > 0 ? actor->hp : 0), actor->max_hp, UI_TILE_BAR_HP);
        draw_ui_bar(24, y, 2, (u16)(actor->mp > 0 ? actor->mp : 0), actor->max_mp, UI_TILE_BAR_MP);
        draw_ui_bar(27, y, 1, actor->atb_gauge, 1000, UI_TILE_BAR_ATB);
        VDP_drawTextBG(WINDOW, actor->dead ? "X" : actor->poison_turns ? "P" : actor->defending ? "D" : " ", 28, y);
    }

    if (battle.state == BATTLE_PLAYER_MENU) {
        const char *cmds[4] = { "ATK   ", "SKILL ", "ITEM  ", "DEFEND" };
        VDP_drawTextBG(WINDOW, "COMMAND", 31, 22);
        for (u8 c = 0; c < 4; c++) {
            u8 y = (u8)(23 + c);
            VDP_drawTextBG(WINDOW, " ", 31, y);
            VDP_drawTextBG(WINDOW, cmds[c], 32, y);
            if (battle.menu_cursor == c) draw_battle_command_cursor(y);
        }
    } else if (battle.state == BATTLE_SKILL_SELECT) {
        const Md05ActorSpec *actor = &md05_actors[battle.party[battle.active_slot].spec_index];
        VDP_drawTextBG(WINDOW, "SKILLS ", 31, 22);
        u8 first = (battle.skill_cursor >= 4) ? (u8)(battle.skill_cursor - 3) : 0;
        for (u8 row = 0; row < 4; row++) {
            u8 y = (u8)(23 + row);
            VDP_drawTextBG(WINDOW, " ", 31, y);
            if (first + row < actor->skill_count) {
                u8 idx = (u8)(first + row);
                u16 skill_id = actor->skill_indices[idx];
                sprintf(line, "%-6.6s", md05_skills[skill_id].name);
                VDP_drawTextBG(WINDOW, line, 32, y);
                if (battle.skill_cursor == idx) draw_battle_command_cursor(y);
            } else {
                VDP_drawTextBG(WINDOW, "      ", 32, y);
            }
        }
    } else if (battle.state == BATTLE_ITEM_SELECT) {
        u8 items[MD07_ITEM_COUNT];
        u8 item_count = 0;
        for (u8 i = 0; i < MD07_ITEM_COUNT; i++) {
            u8 idx = (u8)((battle.item_cursor + i) % MD07_ITEM_COUNT);
            if (party.inv_qty[idx] > 0 && md07_items[idx].kind == ITEM_KIND_MEDICINE) items[item_count++] = idx;
        }
        VDP_drawTextBG(WINDOW, "ITEMS  ", 31, 22);
        for (u8 row = 0; row < 4; row++) {
            u8 y = (u8)(23 + row);
            VDP_drawTextBG(WINDOW, " ", 31, y);
            if (row < item_count) {
                u8 idx = items[row];
                sprintf(line, "%-3.3sx%-2u", md07_items[idx].name, (unsigned)party.inv_qty[idx]);
                VDP_drawTextBG(WINDOW, line, 32, y);
                if (battle.item_cursor == idx) draw_battle_command_cursor(y);
            } else {
                VDP_drawTextBG(WINDOW, "      ", 32, y);
            }
        }
    } else if (battle.state == BATTLE_TARGET_SELECT) {
        u8 party_target = (u8)(battle.chosen_action == ACT_ITEM
            || (battle.chosen_action == ACT_SKILL && md05_skills[battle.chosen_skill_idx].is_heal));
        const BattlerSlot *target = party_target
            ? &battle.party[battle.target_cursor]
            : &battle.enemies[battle.target_cursor];
        VDP_drawTextBG(WINDOW, "TARGET ", 31, 22);
        sprintf(line, "%-7.7s", target->name);
        VDP_drawTextBG(WINDOW, line, 31, 23);
        VDP_drawTextBG(WINDOW, party_target ? "ALLY   " : "ENEMY  ", 31, 24);
        VDP_drawTextBG(WINDOW, "A: OK  ", 31, 25);
        VDP_drawTextBG(WINDOW, "B: BACK", 31, 26);
    } else if (battle.state == BATTLE_VICTORY) {
        VDP_drawTextBG(WINDOW, "VICTORY", 31, 22);
        sprintf(line, "+%-5luE", (unsigned long)battle.total_exp);
        VDP_drawTextBG(WINDOW, line, 31, 23);
        sprintf(line, "+%-5luG", (unsigned long)battle.total_gold);
        VDP_drawTextBG(WINDOW, line, 31, 24);
        VDP_drawTextBG(WINDOW, "       ", 31, 25);
        VDP_drawTextBG(WINDOW, "       ", 31, 26);
    } else if (battle.state == BATTLE_DEFEAT) {
        VDP_drawTextBG(WINDOW, "DEFEAT ", 31, 22);
        VDP_drawTextBG(WINDOW, "PRESS A", 31, 23);
        VDP_drawTextBG(WINDOW, "RETURN ", 31, 24);
        VDP_drawTextBG(WINDOW, "       ", 31, 25);
        VDP_drawTextBG(WINDOW, "       ", 31, 26);
    } else {
        VDP_drawTextBG(WINDOW, "       ", 31, 22);
        VDP_drawTextBG(WINDOW, "       ", 31, 23);
        VDP_drawTextBG(WINDOW, "       ", 31, 24);
        VDP_drawTextBG(WINDOW, "       ", 31, 25);
        VDP_drawTextBG(WINDOW, "       ", 31, 26);
    }
}

static void enter_battle_scene(void) {
    // Blank display during VRAM/plane/palette swap to prevent mid-transition corruption.
    SYS_doVBlankProcess();
    VDP_setEnable(FALSE);
    VDP_clearSprites();
    VDP_updateSprites(0, DMA);
    dialog_open = 0;
    menu_page = MENU_NONE;
    menu_dirty = 0;
    VDP_setWindowVPos(FALSE, 0);
    VDP_clearPlane(WINDOW, TRUE);
    scene = SCENE_BATTLE;
    victory_bgm_started = 0;
    XGM2_play(bgm_battle);
    current_bgm = SCENE_BATTLE;

    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_setWindowHPos(FALSE, 0);
    VDP_setHorizontalScroll(BG_B, 0);
    VDP_setVerticalScroll(BG_B, 0);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(TRUE, 18);
    VDP_setTextPalette(PAL3);
    VDP_setTextPriority(TRUE);

    PAL_setPalette(PAL0, md08_battle_pal0, DMA);
    PAL_setPalette(PAL1, md08_battle_pal1, DMA);
    PAL_setPalette(PAL2, md08_battle_pal2, DMA);
    PAL_setPalette(PAL3, md08_system_palette, DMA);

    load_md08_tiles_staggered(md08_bg_tiles, TILE_USER_INDEX, MD08_BG_TILE_COUNT);
    for (u16 ty = 0; ty < MD08_BG_MAP_HEIGHT; ty++) {
        for (u16 tx = 0; tx < MD08_BG_MAP_WIDTH; tx++) {
            u16 w = md08_bg_map[ty * MD08_BG_MAP_WIDTH + tx];
            u16 attr = (w & 0xF800) | ((w & 0x07FF) + TILE_USER_INDEX);
            VDP_setTileMapXY(BG_B, attr, tx, ty);
        }
    }

    u16 battle_sprites_base = TILE_USER_INDEX + MD08_BG_TILE_COUNT;
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        battle_hero_vram_tile[i] = (u16)(battle_sprites_base + i * 36);
        last_battle_pose[i] = 255;
    }
    battle_enemy_vram_tile = (u16)(battle_sprites_base + MD05_MAX_PARTY * 36);
    load_md08_tiles_staggered(md08_enemy_tiles, battle_enemy_vram_tile, MD08_ENEMY_TILE_COUNT);
    ui_vram_tile = (u16)(battle_enemy_vram_tile + MD08_ENEMY_TILE_COUNT);
    load_md08_tiles_staggered(md08_ui_tiles, ui_vram_tile, MD08_UI_TILE_COUNT);
    system2_vram_tile = ui_vram_tile + MD08_UI_TILE_COUNT;
    load_md08_tiles_staggered(md08_system2_tiles, system2_vram_tile, MD08_SYSTEM2_TILE_COUNT);

    battle_start_with_party(
        &battle, 0, md08_start_party_actor_spec_indices, MD08_BATTLE_ACTOR_COUNT, 0x20260701u,
        party.hp, party.max_hp, party.mp, party.max_mp,
        hero_atk_bonus(), hero_def_bonus(), party.inv_qty
    );
    draw_battle_ui_frame();
    battle.ui_dirty = 1;
    render_battle_ui();
    SYS_doVBlankProcess();
    VDP_setEnable(TRUE);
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
                if (vm.state_dirty) {
                    vm_refresh_map_npcs(&vm, map_index);
                    update_explore_sprites_and_hud();
                }
                apply_explore_screen_tint();

                if (vm.state == VM_STATE_OPEN_SAVE_MENU) {
                    vm.state = VM_STATE_WAIT_MENU;
                    open_event_menu_page(MENU_SAVE);
                } else if (vm.state == VM_STATE_OPEN_LOAD_MENU) {
                    vm.state = VM_STATE_WAIT_MENU;
                    open_event_menu_page(MENU_LOAD);
                } else if (vm.state == VM_STATE_WAIT_MENU) {
                    // The menu owns input until close_menu resumes the event VM.
                } else if (vm_get_switch(&vm, 1)) {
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
                            if (!vm.menu_allowed) {
                                play_sfx(BSFX_ERROR);
                            } else {
                                menu_page = MENU_ROOT;
                                menu_cursor = 0;
                                menu_msg[0] = '\0';
                                menu_dirty = 1;
                                set_menu_backdrop(1);
                                VDP_setWindowVPos(TRUE, 12);
                                update_explore_sprites_and_hud();
                                play_sfx(BSFX_CONFIRM);
                                render_menu_window();
                            }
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

        if (scene == SCENE_EXPLORE
            && (MD08_MAP_ANIM_BLOCK_MASK != 0 || md03_maps[map_index].water_anim_count != 0)) {
            if (++map_c_anim_tick >= 6) {
                map_c_anim_tick = 0;
                map_c_anim_frame = (map_c_anim_frame + 1) & 3;
                load_map_c_animation_frame();
                map_water_anim_frame = (map_water_anim_frame + 1) % 3;
                apply_map_water_animation_frame();
            }
        }
        prev_joy = joy;
        SYS_doVBlankProcess();
    }
    return 0;
}
