#include <genesis.h>
#include <string.h>
#include "../build/md04_maps_assets.h"
#include "../build/md04_events_assets.h"
#include "event_vm.h"

#define VIEW_W_PX 320
#define VIEW_H_PX 224
#define METATILE_PX 16
#define MOVE_SPEED_PX 2

#define PASS_DOWN  0x01
#define PASS_LEFT  0x02
#define PASS_RIGHT 0x04
#define PASS_UP    0x08

typedef struct {
    u8 map_index;
    u16 logical_x;
    u16 logical_y;
    s16 pixel_x;
    s16 pixel_y;
    s16 cam_x;
    s16 cam_y;
    s8 facing_dx;
    s8 facing_dy;
    u8 moving;
    s8 dir_x;
    s8 dir_y;
    u8 move_px_rem;
    u8 dialog_open;
} RuntimeState;

static RuntimeState state;
static EventVm vm;
static u16 hero_vram_tile;
static u16 npc_vram_tile;
static u16 prev_joy = 0;

static u8 can_move(u8 map_idx, u16 lx, u16 ly, s8 dx, s8 dy, u8 dir_bit) {
    const Md03MapAsset *m = &md03_maps[map_idx];
    s16 nx = (s16)lx + dx;
    s16 ny = (s16)ly + dy;
    if (nx < 0 || ny < 0 || nx >= (s16)m->logical_w || ny >= (s16)m->logical_h) {
        return 0;
    }
    if (vm_npc_blocks_tile(&vm, (u16)nx, (u16)ny)) {
        return 0;
    }
    u16 idx = (u16)ny * m->logical_w + (u16)nx;
    return (m->collision[idx] & dir_bit) != 0;
}

static void update_camera(void) {
    const Md03MapAsset *m = &md03_maps[state.map_index];
    s16 max_cx = (s16)(m->logical_w * METATILE_PX) - VIEW_W_PX;
    s16 max_cy = (s16)(m->logical_h * METATILE_PX) - VIEW_H_PX;
    if (max_cx < 0) max_cx = 0;
    if (max_cy < 0) max_cy = 0;

    s16 target_cx = state.pixel_x + 8 - (VIEW_W_PX / 2);
    s16 target_cy = state.pixel_y + 8 - (VIEW_H_PX / 2);
    if (target_cx < 0) target_cx = 0;
    if (target_cy < 0) target_cy = 0;
    if (target_cx > max_cx) target_cx = max_cx;
    if (target_cy > max_cy) target_cy = max_cy;

    state.cam_x = target_cx;
    state.cam_y = target_cy;

    VDP_setHorizontalScroll(BG_B, -state.cam_x);
    VDP_setVerticalScroll(BG_B, state.cam_y);
    VDP_setHorizontalScroll(BG_A, -state.cam_x);
    VDP_setVerticalScroll(BG_A, state.cam_y);
}

static void update_sprites_and_hud(void) {
    u8 spr_idx = 0;

    // Sprite 0: Hero
    s16 hx = state.pixel_x - state.cam_x;
    s16 hy = state.pixel_y - state.cam_y;
    VDP_setSpriteFull(
        0,
        hx,
        hy,
        SPRITE_SIZE(2, 2),
        TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_vram_tile),
        1
    );
    spr_idx = 1;

    // Active NPCs
    for (u8 i = 0; i < vm.active_npc_count; i++) {
        s16 p_idx = vm.npcs[i].active_page_index;
        if (p_idx < 0) continue;
        const Md04PageSpec *pg = &md04_pages[p_idx];
        if (!pg->has_graphic) continue;
        const Md04EventSpec *ev = &md04_events[vm.npcs[i].event_index];
        s16 nx = (s16)(ev->x * METATILE_PX) - state.cam_x;
        s16 ny = (s16)(ev->y * METATILE_PX) - state.cam_y;
        u8 prio = (pg->layer == 2) ? 1 : 0;
        VDP_setSpriteFull(
            spr_idx,
            nx,
            ny,
            SPRITE_SIZE(2, 2),
            TILE_ATTR_FULL(PAL1, prio, FALSE, FALSE, npc_vram_tile),
            spr_idx + 1
        );
        spr_idx++;
    }

    // Terminate sprite link list on last active sprite
    VDP_setSpriteLink(spr_idx - 1, 0);
    VDP_updateSprites(spr_idx, DMA);

    char hud[40];
    sprintf(
        hud,
        "M%u (%02u,%02u) S1:%u V1:%02ld",
        (unsigned)(state.map_index + 1),
        (unsigned)state.logical_x,
        (unsigned)state.logical_y,
        (unsigned)vm_get_switch(&vm, 1),
        (long)vm_get_variable(&vm, 1)
    );
    VDP_drawTextBG(WINDOW, hud, 1, 0);
}

static void clear_dialog_window(void) {
    VDP_clearTextAreaBG(WINDOW, 0, 1, 40, 27);
    VDP_setWindowVPos(FALSE, 1);
    state.dialog_open = 0;
}

static void render_dialog_window(void) {
    if (vm.state == VM_STATE_WAIT_DIALOG) {
        if (!state.dialog_open) {
            VDP_setWindowVPos(TRUE, 22);
            state.dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 22, 40, 6);
            VDP_drawTextBG(WINDOW, "   +--------------------------------+", 0, 22);
            const char *txt = vm.dialog_text ? (vm.dialog_text + vm.dialog_offset) : "";
            char line[34];
            u8 row = 23;
            u16 pos = 0;
            while (txt[pos] != '\0' && row < 26) {
                u8 c = 0;
                while (txt[pos] != '\0' && txt[pos] != '\n' && c < 32) {
                    line[c++] = txt[pos++];
                }
                line[c] = '\0';
                if (txt[pos] == '\n') pos++;
                VDP_drawTextBG(WINDOW, line, 4, row++);
            }
            VDP_drawTextBG(WINDOW, "[A: NEXT]", 27, 26);
            VDP_drawTextBG(WINDOW, "   +--------------------------------+", 0, 27);
            vm.dialog_needs_redraw = 0;
        }
    } else if (vm.state == VM_STATE_WAIT_CHOICE) {
        if (!state.dialog_open) {
            VDP_setWindowVPos(TRUE, 22);
            state.dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 22, 40, 6);
            VDP_drawTextBG(WINDOW, "   +-- CHOOSE ----------------------+", 0, 22);
            for (u8 i = 0; i < vm.choice_count && i < 4; i++) {
                u16 sid = vm.choice_str_ids[i];
                const char *lbl = (sid < MD04_STRING_COUNT)
                    ? (const char *)&md04_string_blob[md04_string_offsets[sid]]
                    : "";
                char buf[34];
                sprintf(buf, "%c %s", (i == vm.choice_cursor) ? '>' : ' ', lbl);
                VDP_drawTextBG(WINDOW, buf, 4, 23 + i);
            }
            VDP_drawTextBG(WINDOW, "   +--------------------------------+", 0, 27);
            vm.dialog_needs_redraw = 0;
        }
    } else if (state.dialog_open) {
        clear_dialog_window();
    }
}

static void load_map(u8 map_idx, u16 spawn_x, u16 spawn_y) {
    const Md03MapAsset *m = &md03_maps[map_idx];
    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);

    for (u16 py = 0; py < m->phys_h; py++) {
        for (u16 px = 0; px < m->phys_w; px++) {
            u16 off = py * m->phys_w + px;
            u16 wb = m->bg_b[off];
            u16 wa = m->bg_a[off];
            if (wb != 0) {
                VDP_setTileMapXY(BG_B, wb + TILE_USER_INDEX, px, py);
            }
            if (wa != 0) {
                u16 attr = (wa & 0xF800) | ((wa & 0x07FF) + TILE_USER_INDEX);
                VDP_setTileMapXY(BG_A, attr, px, py);
            }
        }
    }

    state.map_index = map_idx;
    state.logical_x = spawn_x;
    state.logical_y = spawn_y;
    state.pixel_x = (s16)(spawn_x * METATILE_PX);
    state.pixel_y = (s16)(spawn_y * METATILE_PX);
    state.moving = 0;
    state.dir_x = 0;
    state.dir_y = 0;
    state.facing_dx = 1;
    state.facing_dy = 0;
    state.move_px_rem = 0;
    clear_dialog_window();

    vm_refresh_map_npcs(&vm, map_idx);
    update_camera();
    update_sprites_and_hud();
}

#ifdef QA_AUTODEMO
typedef struct {
    u16 duration;
    u16 buttons;
} QaInputStep;

static const QaInputStep qa_script[] = {
    {  40, 0 },            // initial Map 1 frame
    {  10, BUTTON_RIGHT }, // (3,5) -> (4,5) facing Elder at (5,5)
    {  15, 0 },
    {   4, BUTTON_A },     // trigger Elder ActionKey -> dialog 1
    {  45, 0 },
    {   4, BUTTON_A },     // confirm dialog -> ShowChoices
    {  45, 0 },
    {   4, BUTTON_A },     // choose "Accept Quest" -> Switch 1=ON, Var 1=10, Wait 12f, Dialog 2
    {  50, 0 },
    {   4, BUTTON_A },     // close dialog
    {  10, 0 },
    {  10, BUTTON_UP },    // (4,5) -> (4,4) around Elder
    {  26, BUTTON_RIGHT }, // (4,4) -> (7,4)
    {  10, BUTTON_DOWN },  // (7,4) -> (7,5)
    {  44, BUTTON_RIGHT }, // (7,5) -> (12,5) through canopy -> Gate Page 2 (PlayerTouch)
    {  40, 0 },            // pause showing transfer message
    {   4, BUTTON_A },     // confirm -> TransferPlayer to Map 2 (Shrine) at (4,7)
    {  15, 0 },
    {  18, BUTTON_RIGHT }, // walk (4,7) -> (6,7) facing Oracle at (7,7)
    {   6, 0 },
    {   4, BUTTON_A },     // talk to Oracle -> Quest Complete dialog
    {  90, 0 },
};
#define QA_SCRIPT_LEN (sizeof(qa_script) / sizeof(qa_script[0]))
#endif

int main(bool hardReset) {
    (void)hardReset;

    VDP_setScreenWidth320();
    VDP_setPlaneSize(64, 32, TRUE);
    VDP_setScrollingMode(HSCROLL_PLANE, VSCROLL_PLANE);
    VDP_setWindowVPos(FALSE, 1);
    VDP_setTextPlane(WINDOW);

    PAL_setPalette(PAL0, md03_map_palette, DMA);
    PAL_setPalette(PAL1, md03_sprite_palette, DMA);

    VDP_loadTileData(md03_tiles_data, TILE_USER_INDEX, MD03_TILE_COUNT, DMA);
    hero_vram_tile = TILE_USER_INDEX + MD03_TILE_COUNT;
    VDP_loadTileData(md03_hero_sprite_tiles, hero_vram_tile, 4, DMA);
    npc_vram_tile = hero_vram_tile + 4;
    VDP_loadTileData(md04_npc_sprite_tiles, npc_vram_tile, 4, DMA);

    vm_init(&vm);
    load_map(0, 3, 5);

#ifdef QA_AUTODEMO
    u16 qa_idx = 0;
    u16 qa_rem = qa_script[0].duration;
#endif

    while (1) {
        u16 joy = JOY_readJoypad(JOY_1);
#ifdef QA_AUTODEMO
        if (qa_idx < QA_SCRIPT_LEN && (joy & BUTTON_ALL) == 0) {
            joy = qa_script[qa_idx].buttons;
            if (qa_rem > 0) qa_rem--;
            if (qa_rem == 0) {
                qa_idx++;
                if (qa_idx < QA_SCRIPT_LEN) {
                    qa_rem = qa_script[qa_idx].duration;
                }
            }
        }
#endif

        // Cooperative non-blocking Event VM step every frame
        EventVmState prev_vm_state = vm.state;
        vm_step_frame(&vm, joy, prev_joy);

        if (vm.state == VM_STATE_MAP_TRANSFER) {
            u8 target_map = vm.pending_map_index;
            u16 sx = vm.pending_spawn_x;
            u16 sy = vm.pending_spawn_y;
            vm.state = VM_STATE_IDLE;
            load_map(target_map, sx, sy);
        } else if (prev_vm_state == VM_STATE_IDLE && vm.state == VM_STATE_IDLE) {
            if (vm.state_dirty) {
                vm_refresh_map_npcs(&vm, state.map_index);
                update_sprites_and_hud();
            }
            if (state.dialog_open) {
                clear_dialog_window();
            }

            if (state.moving) {
                state.pixel_x += state.dir_x * MOVE_SPEED_PX;
                state.pixel_y += state.dir_y * MOVE_SPEED_PX;
                state.move_px_rem -= MOVE_SPEED_PX;
                if (state.move_px_rem == 0) {
                    state.logical_x = (u16)((s16)state.logical_x + state.dir_x);
                    state.logical_y = (u16)((s16)state.logical_y + state.dir_y);
                    state.moving = 0;
                    // Check Player Touch event at stepped tile
                    s16 touch_page = vm_find_triggered_event(&vm, state.logical_x, state.logical_y, 1);
                    if (touch_page >= 0) {
                        vm_start_page(&vm, (u16)touch_page);
                    }
                }
                update_camera();
                update_sprites_and_hud();
            } else {
                s8 dx = 0, dy = 0;
                u8 bit = 0;
                if (joy & BUTTON_RIGHT) { dx = 1; bit = PASS_RIGHT; }
                else if (joy & BUTTON_LEFT) { dx = -1; bit = PASS_LEFT; }
                else if (joy & BUTTON_DOWN) { dy = 1; bit = PASS_DOWN; }
                else if (joy & BUTTON_UP) { dy = -1; bit = PASS_UP; }

                if (bit != 0) {
                    state.facing_dx = dx;
                    state.facing_dy = dy;
                    if (can_move(state.map_index, state.logical_x, state.logical_y, dx, dy, bit)) {
                        state.moving = 1;
                        state.dir_x = dx;
                        state.dir_y = dy;
                        state.move_px_rem = METATILE_PX;
                    } else {
                        // Also check Player Touch on bumped tile
                        s16 tx = (s16)state.logical_x + dx;
                        s16 ty = (s16)state.logical_y + dy;
                        if (tx >= 0 && ty >= 0) {
                            s16 touch_page = vm_find_triggered_event(&vm, (u16)tx, (u16)ty, 1);
                            if (touch_page >= 0) {
                                vm_start_page(&vm, (u16)touch_page);
                            }
                        }
                    }
                } else if (((joy & ~prev_joy) & (BUTTON_A | BUTTON_C)) != 0) {
                    s16 tx = (s16)state.logical_x + state.facing_dx;
                    s16 ty = (s16)state.logical_y + state.facing_dy;
                    if (tx >= 0 && ty >= 0) {
                        s16 act_page = vm_find_triggered_event(&vm, (u16)tx, (u16)ty, 0);
                        if (act_page >= 0) {
                            vm_start_page(&vm, (u16)act_page);
                        }
                    }
                }
            }
        } else {
            // While VM is active (WAIT_DIALOG, WAIT_CHOICE, WAIT_FRAMES), keep rendering UI & sprites
            render_dialog_window();
            update_sprites_and_hud();
        }

        prev_joy = joy;
        SYS_doVBlankProcess();
    }
    return 0;
}
