#ifndef MD08_EXPLORE_SCENE_H
#define MD08_EXPLORE_SCENE_H

#include "runtime_state.h"

/* Pure exploration geometry, collision & priority helpers (host-testable). */
u8 explore_opposite_dir_bit(u8 dir_bit);
u8 explore_can_step_collision(
    const u8 *collision,
    u16 map_logical_w,
    u16 map_logical_h,
    u16 lx,
    u16 ly,
    s8 dx,
    s8 dy,
    u8 out_bit
);
void explore_calc_camera(
    s16 pixel_x,
    s16 pixel_y,
    u16 map_logical_w,
    u16 map_logical_h,
    s16 *out_cam_x,
    s16 *out_cam_y
);
u8 explore_event_layer_is_in_front(u8 page_layer, u16 event_y, s16 hero_pixel_y);
u8 explore_step_tile_movement(ExploreState *explore);

#if !defined(MD08_RUNTIME_HOST_TEST)
void explore_scene_enter(RuntimeState *rt);
void explore_scene_update_camera(RuntimeState *rt);
void explore_scene_update_sprites_and_hud(RuntimeState *rt);
void explore_scene_step_animations(RuntimeState *rt);
/* Returns 1 if the scene requested a transition to SCENE_BATTLE. */
u8 explore_scene_step_frame(RuntimeState *rt, u16 joy, u16 edge);
#endif

#endif
