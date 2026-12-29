#ifndef MD08_RESOURCE_MGR_H
#define MD08_RESOURCE_MGR_H

#include "runtime_state.h"

/* Deterministic VRAM tile layout for the exploration scene. */
typedef struct {
    u16 map_vram_tile;
    u16 map_c_anim_vram_tile;
    u16 hero_vram_tile;
    u16 event_sprite_vram_tile;
    u16 event_tile_vram_tile;
    u16 ui_vram_tile;
    u16 system2_vram_tile;
    u16 end_vram_tile;
    u16 max_user_tile_end;
    u8 fits_vram;
} ExploreVramLayout;

/* Deterministic VRAM tile layout for the battle scene. */
typedef struct {
    u16 bg_vram_tile;
    u16 battle_hero_vram_tile[MD05_MAX_PARTY];
    u16 battle_enemy_vram_tile;
    u16 ui_vram_tile;
    u16 system2_vram_tile;
    u16 end_vram_tile;
    u16 max_user_tile_end;
    u8 fits_vram;
} BattleVramLayout;

/* Pure VRAM layout planners (enforcing VDP table/font boundary, host-testable). */
u8 resource_plan_explore_vram(
    u16 tile_user_index,
    u16 max_user_tile_end,
    u16 map_tile_count,
    u16 event_sprite_vram_tiles,
    u16 event_tile_graphic_count,
    u16 ui_tile_count,
    u16 system2_tile_count,
    ExploreVramLayout *out
);

u8 resource_plan_battle_vram(
    u16 tile_user_index,
    u16 max_user_tile_end,
    u16 bg_tile_count,
    u8 max_party,
    u16 enemy_tile_count,
    u16 ui_tile_count,
    u16 system2_tile_count,
    BattleVramLayout *out
);

/* Fail-closed layout gate: returns 1 if safe to upload, 0 if aborted before any VDP write. */
u8 resource_gate_vram_layout(ResourceTelemetry *t, u8 fits_vram, u16 end_vram_tile);

void resource_telemetry_reset(ResourceTelemetry *t);
void resource_telemetry_frame_begin(ResourceTelemetry *t);
void resource_telemetry_load_begin(ResourceTelemetry *t);
void resource_telemetry_record_dma(ResourceTelemetry *t, u16 bytes);
void resource_telemetry_record_load_dma(ResourceTelemetry *t, u16 bytes);
void resource_telemetry_record_sprites(ResourceTelemetry *t, u8 sprite_count);
void resource_telemetry_set_vram_usage(ResourceTelemetry *t, u16 tiles_used, u16 limit_tiles);

#if !defined(MD08_RUNTIME_HOST_TEST)
/* SGDK VDP resource transfer helpers (fail-closed on VRAM overflow, DMA-accounted). */
void resource_load_tiles_staggered(
    VdpResourceState *res,
    const u32 tiles[][8],
    u16 tile_base,
    u16 tile_count
);
void resource_load_map_c_animation_frame(VdpResourceState *res);
u8 resource_load_explore_vram(VdpResourceState *res);
u8 resource_load_battle_vram(VdpResourceState *res);
u8 resource_load_title_vram(VdpResourceState *res);
u8 resource_ensure_face_vram_slot(VdpResourceState *res, u8 vram_slot, u8 rom_face_slot);
u16 resource_ensure_picture_vram(VdpResourceState *res, u8 pic_slot, u16 asset_idx, u16 first_tile, u16 tile_count);
#endif

#endif
