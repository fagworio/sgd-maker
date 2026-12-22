#include <genesis.h>
#include "../build/md03_maps_assets.h"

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
    u8 moving;
    s8 dir_x;
    s8 dir_y;
    u8 move_px_rem;
    u8 blocked_flash;
} RuntimeState;

static RuntimeState state;
static u16 hero_vram_tile;

static u8 can_move(u8 map_idx, u16 lx, u16 ly, s8 dx, s8 dy, u8 dir_bit) {
    const Md03MapAsset *m = &md03_maps[map_idx];
    s16 nx = (s16)lx + dx;
    s16 ny = (s16)ly + dy;
    if (nx < 0 || ny < 0 || nx >= (s16)m->logical_w || ny >= (s16)m->logical_h) {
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

static void update_sprite_and_hud(void) {
    s16 sx = state.pixel_x - state.cam_x;
    s16 sy = state.pixel_y - state.cam_y;
    VDP_setSpriteFull(
        0,
        sx,
        sy,
        SPRITE_SIZE(2, 2),
        TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_vram_tile),
        0
    );
    VDP_updateSprites(1, DMA);

    char hud[40];
    sprintf(
        hud,
        "M%u X:%02u Y:%02u C:%03d,%03d %s",
        (unsigned)(state.map_index + 1),
        (unsigned)state.logical_x,
        (unsigned)state.logical_y,
        (int)state.cam_x,
        (int)state.cam_y,
        state.blocked_flash ? "BLK" : "OK "
    );
    VDP_drawTextBG(WINDOW, hud, 1, 0);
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
                // Keep priority, palette, flips; offset tile index by TILE_USER_INDEX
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
    state.move_px_rem = 0;
    state.blocked_flash = 0;

    update_camera();
    update_sprite_and_hud();
}

static void check_portals(void) {
    for (u16 i = 0; i < MD03_PORTAL_COUNT; i++) {
        const Md03PortalSpec *p = &md03_portals[i];
        if (p->from_map == state.map_index &&
            p->trigger_x == state.logical_x &&
            p->trigger_y == state.logical_y) {
            load_map(p->target_map, p->spawn_x, p->spawn_y);
            return;
        }
    }
}

#ifdef QA_AUTODEMO
typedef struct {
    s8 dx;
    s8 dy;
    u8 bit;
    u8 steps;
} DemoLeg;

static const DemoLeg demo_script[] = {
    { 0,  0, 0,          90 }, // pause at (3,5) -> shot 1
    { 1,  0, PASS_RIGHT,  1 }, // attempt right into water (4,5) -> BLK!
    { 0,  0, 0,          45 }, // pause showing BLK -> shot 2
    { 0, -1, PASS_UP,     2 }, // (3,5) -> (3,3)
    { 1,  0, PASS_RIGHT,  4 }, // (3,3) -> (7,3)
    { 0,  1, PASS_DOWN,   2 }, // (7,3) -> (7,5)
    { 1,  0, PASS_RIGHT, 11 }, // (7,5) -> (18,5) through canopy (9,5),(13,5), scrolling cam_x -> 64
    { 0,  0, 0,          30 }, // pause scrolled -> shot 3
    { 0,  1, PASS_DOWN,   7 }, // (18,5) -> (18,12) portal -> Map 2!
    { 0,  0, 0,          60 }, // pause in Map 2 -> shot 4
};
#define DEMO_LEG_COUNT (sizeof(demo_script) / sizeof(demo_script[0]))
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

    load_map(0, 3, 5);

#ifdef QA_AUTODEMO
    u8 demo_active = 1;
    u16 demo_idx = 0;
    u16 demo_rem = demo_script[0].steps;
#endif

    while (1) {
        if (state.moving) {
            state.pixel_x += state.dir_x * MOVE_SPEED_PX;
            state.pixel_y += state.dir_y * MOVE_SPEED_PX;
            state.move_px_rem -= MOVE_SPEED_PX;
            if (state.move_px_rem == 0) {
                state.logical_x = (u16)((s16)state.logical_x + state.dir_x);
                state.logical_y = (u16)((s16)state.logical_y + state.dir_y);
                state.moving = 0;
                check_portals();
            }
            update_camera();
            update_sprite_and_hud();
        } else {
            u16 joy = JOY_readJoypad(JOY_1);
            s8 dx = 0;
            s8 dy = 0;
            u8 bit = 0;
#ifdef QA_AUTODEMO
            if (joy & BUTTON_ALL) {
                demo_active = 0;
            }
            if (demo_active) {
                const DemoLeg *leg = &demo_script[demo_idx];
                if (leg->bit == 0) {
                    if (demo_rem > 0) {
                        demo_rem--;
                    }
                    if (demo_rem == 0) {
                        demo_idx++;
                        if (demo_idx >= DEMO_LEG_COUNT) {
                            demo_active = 0;
                        } else {
                            demo_rem = demo_script[demo_idx].steps;
                        }
                    }
                } else {
                    dx = leg->dx;
                    dy = leg->dy;
                    bit = leg->bit;
                    if (demo_rem > 0) {
                        demo_rem--;
                    }
                    if (demo_rem == 0) {
                        demo_idx++;
                        if (demo_idx >= DEMO_LEG_COUNT) {
                            demo_active = 0;
                        } else {
                            demo_rem = demo_script[demo_idx].steps;
                        }
                    }
                }
            } else
#endif
            {
                if (joy & BUTTON_RIGHT) {
                    dx = 1; bit = PASS_RIGHT;
                } else if (joy & BUTTON_LEFT) {
                    dx = -1; bit = PASS_LEFT;
                } else if (joy & BUTTON_DOWN) {
                    dy = 1; bit = PASS_DOWN;
                } else if (joy & BUTTON_UP) {
                    dy = -1; bit = PASS_UP;
                }
            }

            if (bit != 0) {
                if (can_move(state.map_index, state.logical_x, state.logical_y, dx, dy, bit)) {
                    state.moving = 1;
                    state.dir_x = dx;
                    state.dir_y = dy;
                    state.move_px_rem = METATILE_PX;
                    state.blocked_flash = 0;
                } else {
                    state.blocked_flash = 30;
                    update_sprite_and_hud();
                }
            } else if (state.blocked_flash > 0) {
                state.blocked_flash--;
                if (state.blocked_flash == 0) {
                    update_sprite_and_hud();
                }
            }
        }
        SYS_doVBlankProcess();
    }
    return 0;
}
