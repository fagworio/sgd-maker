#ifndef MD08_BATTLE_SCENE_H
#define MD08_BATTLE_SCENE_H

#include "runtime_state.h"

#define MD09_SPRITE_TILE_LIMIT 80u
#define MD09_SPRITES_PER_SCANLINE_LIMIT 20u
#define MD09_SPRITE_PIXELS_PER_SCANLINE_LIMIT 320u
#define MD09_COMPOSITE_PLANE_W_TILES 40u
#define MD09_COMPOSITE_PLANE_H_TILES 18u
#define MD09_COMPOSITE_PLANE_CELLS (MD09_COMPOSITE_PLANE_W_TILES * MD09_COMPOSITE_PLANE_H_TILES)
#define MD09_COMPOSITE_PLANE_MAX_TILES 808u

typedef enum {
    MD09_ERR_NONE = 0,
    MD09_ERR_METADATA = 1,
    MD09_ERR_TRANSFORM = 2,
    MD09_ERR_ATLAS_VRAM = 3,
    MD09_ERR_SAT_BUDGET = 4,
    MD09_ERR_SCANLINE = 5
} Md09AnimErrorCode;

typedef struct {
    s16 x;
    s16 y;
    u16 vram_tile;
    u8 width_tiles;
    u8 height_tiles;
    u8 palette_index;
    u8 flip_flags;
    u8 priority;
    u8 transparency;
    u8 cell_phase;
} Md09SpriteTile;

/* Sparse PAL indexed 4bpp plane composition for one 320x144 battle frame. */
typedef struct {
    u16 capacity;
    u16 tile_count;
    u16 active_cell_count;
    /* Number of occupied cell slots per palette, maintained on slot allocation. */
    u16 palette_tile_counts[4];
    u8 *tile_pixels;
    u16 active_cells[MD09_COMPOSITE_PLANE_CELLS];
    /* Two disjoint palette tiles per screen cell. Each packed ref stores tile+1, palette, valid. */
    u16 cell_tiles[MD09_COMPOSITE_PLANE_CELLS][2];
} Md09CompositePlane;

u8 battle_scene_md09_composite_plane_begin(
    Md09CompositePlane *plane,
    u8 *tile_pixels,
    u16 capacity
);
/* Reuses an initialized or zero-initialized plane and clears only its active cells. */
u8 battle_scene_md09_composite_plane_begin_sparse(
    Md09CompositePlane *plane,
    u8 *tile_pixels,
    u16 capacity
);
/* Deduplicates identical 4bpp patterns and rewrites cell mappings in place. */
u8 battle_scene_md09_composite_plane_compact(Md09CompositePlane *plane);
/* Adds one source tile in SAT order; first opaque pixel wins across all output palettes. */
u8 battle_scene_md09_composite_plane_add_tile(
    Md09CompositePlane *plane,
    s16 x,
    s16 y,
    const u8 *source_pixels,
    u8 palette_index,
    u8 flip_flags,
    u8 visible
);

/* Resolves an authored LDB troop ID into its compiled index; returns 0 (fail-closed) when missing. */
u8 battle_scene_resolve_troop_index(
    u16 req_troop_ldb_id,
    const Md05TroopSpec *troops,
    u8 troop_count,
    u8 *out_index
);
/* Static initial-layout enemy bands are valid only for the compiled live troop, with all members alive and no enemy attack lunge. */
u8 battle_scene_md09_static_composite_eligible(
    const BattleContext *battle,
    u16 troop_ldb_id,
    u16 compiled_troop_ldb_id,
    u8 composite_available,
    u8 live_enemy_count,
    u8 troop_member_count
);
/* Physical 60Hz VBlank proportional visibility for RM2K3 cell transparency (0..100). */
u8 battle_scene_md09_transparency_visible(u8 transparency, u8 vblank_tick, u8 cell_idx);

/* Pure battle pose selector (host-testable). */
u8 battle_scene_select_hero_pose(const BattleContext *battle, u8 party_slot);
u8 battle_scene_requested_animation(const BattleContext *battle, u16 *animation_id);
/* Resolves the RM2K3 skill scope into live target slots for action and animation fan-out. */
u8 battle_scene_md09_collect_skill_targets(
    u8 skill_scope,
    u8 active_slot,
    u8 target_cursor,
    u8 party_active_mask,
    u8 enemy_active_mask,
    u8 target_capacity,
    u8 *targets_party,
    u8 *target_count,
    u8 *target_slots
);
/* Resolves RM2K3 target/screen animation anchors (scope 0=target, 1=screen; position up/middle/down). */
u8 battle_scene_md09_anchor(
    s16 scope,
    s16 position,
    s16 target_x,
    s16 target_y,
    s16 target_width,
    s16 target_height,
    s16 *anchor_x,
    s16 *anchor_y
);
u16 battle_scene_animation_action_ticks(u16 current_ticks, u16 animation_duration_ticks);
u8 battle_scene_md09_flash_power(u16 age_ticks, u8 authored_power);
u8 battle_scene_md09_timing_due(u16 authored_frame, u16 elapsed_tick);
s16 battle_scene_md09_shake_step(u8 ticks_left, s16 current_position);
/* Adds one visible animation tile without collapsing overlapping instances. */
u8 battle_scene_md09_queue_sprite_tile(
    Md09SpriteTile *placements,
    u8 *placement_count,
    u8 capacity,
    const Md09SpriteTile *placement
);
u8 battle_scene_md09_sprite_budget_fits(u8 battle_sprite_count, u8 animation_sprite_count);
/* Safely coalesces vertically contiguous column-major VRAM tiles (1x1..1x4) to reduce SAT entries. */
u8 battle_scene_md09_coalesce_sprites(Md09SpriteTile *placements, u8 count);
/* Checks Mega Drive hardware 20-sprite-per-scanline and 320px-per-scanline limits across composed sprites. */
u8 battle_scene_md09_global_scanline_budget_fits(
    const Md09SpriteTile *all_sprites,
    u8 count,
    u8 max_per_scanline,
    u16 max_pixels_per_scanline
);
u8 battle_scene_md09_scanline_budget_fits(
    const Md09SpriteTile *placements,
    u8 count,
    u8 max_per_scanline
);
u16 battle_scene_md09_flash_color(
    u16 base_bgr9,
    u8 flash_red,
    u8 flash_green,
    u8 flash_blue,
    u8 power
);
/* Builds one flash frame from immutable base palettes so previous masks cannot linger. */
void battle_scene_md09_flash_palettes(
    const u16 *const base_palettes[4],
    u8 palette_mask,
    u8 red,
    u8 green,
    u8 blue,
    u8 power,
    u16 out_palettes[4][16]
);

/* Pure composition budget validator (host-testable): enforces SAT 80 and scanline 20/320px even with 0 effects. */
u8 battle_scene_validate_composition_budget(
    const Md09SpriteTile *vdp_list,
    u8 vdp_count,
    u8 queue_overflow,
    u8 *out_error
);
u8 battle_scene_finalize_vdp_composition(
    const Md09SpriteTile *vdp_list,
    u8 vdp_count,
    u8 queue_overflow,
    u8 *out_emit_count,
    u8 *out_error
);
#if !defined(MD08_RUNTIME_HOST_TEST)
/* Validates troop identity and loads battle VRAM before entering SCENE_BATTLE. Returns 1 on success, 0 on fail-closed abort. */
u8 battle_scene_enter(RuntimeState *rt);
/* Returns 1 when the battle finishes and requests returning to SCENE_EXPLORE, 2 for SCENE_GAMEOVER. */
u8 battle_scene_step_frame(RuntimeState *rt, u16 joy);
#endif

#endif
