#include <genesis.h>
#include "audio_mgr.h"
#include "battle_scene.h"
#include "explore_scene.h"
#include "resource_mgr.h"
#include "runtime_state.h"

/* Single authoritative runtime instance in Mega Drive Work RAM (zero heap allocation). */
static RuntimeState g_runtime;

static void init_hardware_vdp(void) {
    SYS_disableInts();
    VDP_setScreenWidth320();
    VDP_setHInterrupt(0);
    VDP_setScrollingMode(HSCROLL_PLANE, VSCROLL_PLANE);
    VDP_setWindowHPos(FALSE, 0);
    SYS_enableInts();
}

int main(bool hardReset) {
    (void)hardReset;
    init_hardware_vdp();
    audio_init(&g_runtime.audio);
    runtime_state_init(&g_runtime);
    explore_scene_enter(&g_runtime);

    while (1) {
        u16 joy = JOY_readJoypad(JOY_1);
        u16 edge = (u16)(joy & ~g_runtime.prev_joy);

        resource_telemetry_frame_begin(&g_runtime.resources.telemetry);

        if (g_runtime.scene == SCENE_EXPLORE) {
            if (explore_scene_step_frame(&g_runtime, joy, edge)) {
                battle_scene_enter(&g_runtime);
            }
        } else {
            if (battle_scene_step_frame(&g_runtime, joy)) {
                explore_scene_enter(&g_runtime);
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
