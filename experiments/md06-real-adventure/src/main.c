#include <genesis.h>
#include <string.h>
#include "../build/md06_assets.h"
#include "event_vm.h"
#include "battle_fsm.h"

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

static AdvScene scene = SCENE_EXPLORE;
static EventVm vm;
static BattleContext battle;

static u8 map_index = 0;
static u16 logical_x = 3;
static u16 logical_y = 5;
static s16 pixel_x = 48;
static s16 pixel_y = 80;
static s16 cam_x = 0;
static s16 cam_y = 0;
static s8 facing_dx = 1;
static s8 facing_dy = 0;
static u8 facing_dir = 1; // 0=Up, 1=Right, 2=Down, 3=Left (RM2K3 CharSet order)
static u8 walk_tick = 0;
static u8 moving = 0;
static s8 dir_x = 0;
static s8 dir_y = 0;
static u8 move_px_rem = 0;
static u8 dialog_open = 0;
static u16 prev_joy = 0;

static u16 hero_vram_tile;
static u16 npc_vram_tile;
static u16 battle_hero_vram_tile;
static u16 battle_enemy_vram_tile;
static u8 last_hero_frame = 255;
static u8 last_battle_pose = 255;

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
    // 4-phase walk cycle (0, 1, 2, 1) synced to grid step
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
    sprintf(hud, "MD06 (%02u,%02u) S1:%u V1:%02ld",
        (unsigned)logical_x, (unsigned)logical_y,
        (unsigned)vm_get_switch(&vm, 1), (long)vm_get_variable(&vm, 1));
    VDP_drawTextBG(WINDOW, hud, 2, 0);
}

static void enter_explore_scene(void) {
    scene = SCENE_EXPLORE;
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
    last_hero_frame = 255;
    VDP_loadTileData(md06_npc_anim_tiles[2 * 3 + 1], npc_vram_tile, 4, DMA);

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
            VDP_drawTextBG(WINDOW, "  +----------------------------------+", 0, 22);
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
            VDP_drawTextBG(WINDOW, "  +----------------------------------+", 0, 27);
            vm.dialog_needs_redraw = 0;
        }
    } else if (vm.state == VM_STATE_WAIT_CHOICE) {
        if (!dialog_open) {
            VDP_setWindowVPos(TRUE, 22);
            dialog_open = 1;
        }
        if (vm.dialog_needs_redraw) {
            VDP_clearTextAreaBG(WINDOW, 0, 22, 40, 6);
            VDP_drawTextBG(WINDOW, "  +-- CHOOSE ------------------------+", 0, 22);
            for (u8 i = 0; i < vm.choice_count && i < 4; i++) {
                const char *lbl = (vm.choice_str_ids[i] < MD04_STRING_COUNT)
                    ? (const char *)&md04_string_blob[md04_string_offsets[vm.choice_str_ids[i]]]
                    : "";
                char buf[34];
                sprintf(buf, "%c %s", (i == vm.choice_cursor) ? '>' : ' ', lbl);
                VDP_drawTextBG(WINDOW, buf, 4, 23 + i);
            }
            VDP_drawTextBG(WINDOW, "  +----------------------------------+", 0, 27);
            vm.dialog_needs_redraw = 0;
        }
    } else if (dialog_open) {
        VDP_clearTextAreaBG(WINDOW, 0, 1, 40, 27);
        VDP_setWindowVPos(FALSE, 1);
        dialog_open = 0;
    }
}

static void format_atb_bar(u16 gauge, char *out) {
    u8 filled = (u8)(((u32)gauge * 8u) / MD05_ATB_MAX);
    out[0] = '[';
    for (u8 i = 0; i < 8; i++) out[1 + i] = (i < filled) ? '=' : ' ';
    out[9] = ']';
    out[10] = '\0';
}

static void render_battle_ui(void) {
    // Select animated BattleCharSet pose (0=Idle, 1=Attack, 2=Cast)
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
        s16 hx = (desired_pose == 1) ? 72 : 48; // lunge forward during attack pose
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

    char line[40];
    VDP_clearTextAreaBG(WINDOW, 0, 17, 40, 11);
    VDP_drawTextBG(WINDOW, "  +----------------------------------+", 0, 17);
    sprintf(line, "  %-34s", battle.log_line);
    VDP_drawTextBG(WINDOW, line, 0, 18);

    if (battle.enemies[0].active) {
        char ebar[12];
        format_atb_bar(battle.enemies[0].atb_gauge, ebar);
        sprintf(line, "  FOE:%-8s HP:%03d/%03u %s%s",
            battle.enemies[0].name, (int)battle.enemies[0].hp,
            (unsigned)battle.enemies[0].max_hp, ebar,
            battle.enemies[0].poison_turns ? " PSN" : "");
        VDP_drawTextBG(WINDOW, line, 0, 19);
    }

    char hbar[12];
    format_atb_bar(battle.party[0].atb_gauge, hbar);
    sprintf(line, "  %-6s HP:%03d/%03u MP:%02d %s",
        battle.party[0].name, (int)battle.party[0].hp,
        (unsigned)battle.party[0].max_hp, (int)battle.party[0].mp, hbar);
    VDP_drawTextBG(WINDOW, line, 0, 21);

    if (battle.state == BATTLE_PLAYER_MENU) {
        static const char *cmds[3] = { "ATTACK", "SKILL:PoisonStrike", "DEFEND" };
        for (u8 c = 0; c < 3; c++) {
            sprintf(line, "  %c %s", (battle.menu_cursor == c) ? '>' : ' ', cmds[c]);
            VDP_drawTextBG(WINDOW, line, 2, 23 + c);
        }
    } else if (battle.state == BATTLE_TARGET_SELECT) {
        VDP_drawTextBG(WINDOW, "  [A: CONFIRM TARGET]  [B: CANCEL]", 2, 24);
    } else if (battle.state == BATTLE_VICTORY) {
        sprintf(line, "  VICTORY! EXP:%lu GOLD:%lu",
            (unsigned long)battle.total_exp, (unsigned long)battle.total_gold);
        VDP_drawTextBG(WINDOW, line, 2, 24);
    }
    VDP_drawTextBG(WINDOW, "  +----------------------------------+", 0, 27);
}

static void enter_battle_scene(void) {
    scene = SCENE_BATTLE;
    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_setHorizontalScroll(BG_B, 0);
    VDP_setVerticalScroll(BG_B, 0);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(TRUE, 17);
    VDP_setTextPalette(PAL3);

    PAL_setPalette(PAL2, md06_backdrop_palette, DMA);
    PAL_setPalette(PAL3, md06_system_palette, DMA);

    // Clean VRAM swap for Battle Scene: Backdrop on BG_B (PAL2) + BattleCharSet & Monster sprites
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

    VDP_drawTextBG(WINDOW, "  MD06 REAL GRAPHICS ATB", 2, 0);
    battle_start(&battle, 0, 0x20260601u);
    render_battle_ui();
}

int main(bool hardReset) {
    (void)hardReset;

    VDP_setScreenWidth320();
    VDP_setPlaneSize(64, 32, TRUE);
    VDP_setScrollingMode(HSCROLL_PLANE, VSCROLL_PLANE);
    VDP_setTextPlane(WINDOW);

    vm_init(&vm);
    enter_explore_scene();

    while (1) {
        u16 joy = JOY_readJoypad(JOY_1);
        u16 edge = joy & ~prev_joy;

        if (scene == SCENE_EXPLORE) {
            EventVmState prev_vm_state = vm.state;
            vm_step_frame(&vm, joy, prev_joy);

            if (vm.state == VM_STATE_IDLE && vm_get_switch(&vm, 1)) {
                vm_set_switch(&vm, 1, 0);
                enter_battle_scene();
            } else if (prev_vm_state == VM_STATE_IDLE && vm.state == VM_STATE_IDLE) {
                if (vm.state_dirty) {
                    vm_refresh_map_npcs(&vm, map_index);
                    update_explore_sprites_and_hud();
                }
                if (dialog_open) render_dialog_window();

                if (moving) {
                    pixel_x += dir_x * MOVE_SPEED_PX;
                    pixel_y += dir_y * MOVE_SPEED_PX;
                    move_px_rem -= MOVE_SPEED_PX;
                    walk_tick++;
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
                        } else {
                            update_explore_sprites_and_hud();
                        }
                    } else if (edge & (BUTTON_A | BUTTON_C)) {
                        s16 tx = (s16)logical_x + facing_dx;
                        s16 ty = (s16)logical_y + facing_dy;
                        if (tx >= 0 && ty >= 0) {
                            s16 act = vm_find_triggered_event(&vm, (u16)tx, (u16)ty, 0);
                            if (act >= 0) vm_start_page(&vm, (u16)act);
                        }
                    } else if (edge & BUTTON_START) {
                        enter_battle_scene();
                    }
                }
            } else {
                render_dialog_window();
                update_explore_sprites_and_hud();
            }
        } else {
            battle_step_frame(&battle, joy, prev_joy);
            if (battle.state == BATTLE_EXIT) {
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
