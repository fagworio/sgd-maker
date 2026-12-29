#ifndef MD08_BATTLE_SCENE_H
#define MD08_BATTLE_SCENE_H

#include "runtime_state.h"

/* Pure battle pose selector (host-testable). */
u8 battle_scene_select_hero_pose(const BattleContext *battle, u8 party_slot);
u8 battle_scene_requested_animation(const BattleContext *battle, u16 *animation_id);

#if !defined(MD08_RUNTIME_HOST_TEST)
void battle_scene_enter(RuntimeState *rt);
/* Returns 1 when the battle finishes and requests returning to SCENE_EXPLORE. */
u8 battle_scene_step_frame(RuntimeState *rt, u16 joy);
#endif

#endif
