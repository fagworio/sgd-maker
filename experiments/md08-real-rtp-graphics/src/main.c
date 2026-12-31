#include <genesis.h>
#include "audio_mgr.h"
#include "battle_scene.h"
#include "explore_scene.h"
#include "persistence_mgr.h"
#include "resource_mgr.h"
#include "runtime_state.h"
#include "save_sram.h"
#include "ui_renderer.h"

/* Single authoritative runtime instance in Mega Drive Work RAM (zero heap allocation). */
static RuntimeState g_runtime;

#ifdef QA_AUTODEMO
#ifndef QA_AUTODEMO_SKILL_SLOT
#define QA_AUTODEMO_SKILL_SLOT 10
#endif
static void start_qa_md09_battle_demo(RuntimeState *rt) {
    /* QA-only render probe; defaults to Pollen (slot 10, Animation 26). */
    runtime_party_init_from_ldb(&rt->party);
    (void)battle_scene_enter(rt);
    rt->battle.state = BATTLE_EXECUTE_ACTION;
    rt->battle.active_slot = 0;
    rt->battle.chosen_action = ACT_SKILL;
    rt->battle.chosen_skill_idx = QA_AUTODEMO_SKILL_SLOT;
    rt->battle.target_cursor = 0;
    rt->battle.party[0].hp = 9999;
    rt->battle.party[0].max_hp = 9999;
    for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
        rt->battle.enemies[i].active = (u8)(i < md05_troops[0].member_count);
        rt->battle.enemies[i].dead = 0;
        if (rt->battle.enemies[i].active) {
            rt->battle.enemies[i].hp = 1000;
            rt->battle.enemies[i].max_hp = 1000;
        }
        rt->battle.enemies[i].agi = 0;
        rt->battle.enemies[i].atb_gauge = 0;
    }
    rt->battle.timer_frames = 0;
    rt->battle.ui_dirty = 1;
}
#endif

static void init_hardware_vdp(void) {
    SYS_disableInts();
    VDP_setScreenWidth320();
    VDP_setHInterrupt(0);
    VDP_setScrollingMode(HSCROLL_PLANE, VSCROLL_PLANE);
    VDP_setWindowHPos(FALSE, 0);
    SYS_enableInts();
}

static void enter_title_scene(RuntimeState *rt) {
    rt->scene = SCENE_TITLE;
    rt->title_cursor = md07_sram_has_any_valid_save() ? 1u : 0u;
    VDP_clearSprites();
    VDP_updateSprites(0, DMA);
    VDP_setHorizontalScroll(BG_A, 0);
    VDP_setVerticalScroll(BG_A, 0);
    VDP_setHorizontalScroll(BG_B, 0);
    VDP_setVerticalScroll(BG_B, 0);
    resource_load_title_vram(&rt->resources);
    ui_render_title_screen(rt);
}

static void enter_gameover_scene(RuntimeState *rt) {
    rt->scene = SCENE_GAMEOVER;
    VDP_clearSprites();
    VDP_updateSprites(0, DMA);
    VDP_setWindowVPos(TRUE, 0);
    ui_render_gameover_screen(rt);
}

int main(bool hardReset) {
    (void)hardReset;
    init_hardware_vdp();
    audio_init(&g_runtime.audio);
    runtime_state_init(&g_runtime);
    explore_scene_enter(&g_runtime);
#ifdef QA_AUTODEMO
    start_qa_md09_battle_demo(&g_runtime);
#endif

    while (1) {
        u16 joy = JOY_readJoypad(JOY_1);
        u16 edge = (u16)(joy & ~g_runtime.prev_joy);

        resource_telemetry_frame_begin(&g_runtime.resources.telemetry);

        if (g_runtime.scene == SCENE_EXPLORE) {
            u8 res = explore_scene_step_frame(&g_runtime, joy, edge);
            if (res == 1u) {
                if (!battle_scene_enter(&g_runtime)) {
                    audio_play_sfx(BSFX_ERROR);
                    explore_scene_enter(&g_runtime);
                }
            } else if (res == 2u) {
                enter_title_scene(&g_runtime);
            }
        } else if (g_runtime.scene == SCENE_BATTLE) {
            u8 res = battle_scene_step_frame(&g_runtime, joy);
            if (res == 1u) {
                explore_scene_enter(&g_runtime);
            } else if (res == 2u) {
                enter_gameover_scene(&g_runtime);
            }
        } else if (g_runtime.scene == SCENE_TITLE) {
            if ((edge & BUTTON_UP) && g_runtime.title_cursor > 0) {
                g_runtime.title_cursor--;
                audio_play_sfx(BSFX_CURSOR);
                ui_render_title_screen(&g_runtime);
            } else if ((edge & BUTTON_DOWN) && g_runtime.title_cursor < 2u) {
                g_runtime.title_cursor++;
                audio_play_sfx(BSFX_CURSOR);
                ui_render_title_screen(&g_runtime);
            } else if (edge & (BUTTON_A | BUTTON_C | BUTTON_START)) {
                if (g_runtime.title_cursor == 0) {
                    audio_play_sfx(BSFX_CONFIRM);
                    runtime_party_init_from_ldb(&g_runtime.party);
                    runtime_explore_init(&g_runtime.explore, MD08_START_LOGICAL_X, MD08_START_LOGICAL_Y);
                    explore_scene_enter(&g_runtime);
                } else if (g_runtime.title_cursor == 1 && md07_sram_has_any_valid_save()) {
                    audio_play_sfx(BSFX_CONFIRM);
                    for (u8 s = 0; s < MD08_SRAM_SLOTS; s++) {
                        if (persistence_load_slot(&g_runtime, s) == SRAM_OK) break;
                    }
                    explore_scene_enter(&g_runtime);
                } else {
                    audio_play_sfx(BSFX_ERROR);
                }
            }
        } else if (g_runtime.scene == SCENE_GAMEOVER) {
            if (edge & (BUTTON_A | BUTTON_C | BUTTON_START)) {
                audio_play_sfx(BSFX_CONFIRM);
                enter_title_scene(&g_runtime);
            }
        }

        if (g_runtime.scene == SCENE_EXPLORE) {
            explore_scene_step_animations(&g_runtime);
        }

        g_runtime.prev_joy = joy;
        SYS_doVBlankProcess();
    }
    return 0;
}
