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
    u16 md09_vram_tile;
    u16 md09_vram_capacity;
    u16 end_vram_tile;
    u16 max_user_tile_end;
    u8 fits_vram;
} BattleVramLayout;

typedef struct {
    u16 atlas_index;
    u16 first_frame;
    u16 frame_count;
    u16 duration_ticks;
    s16 scope;
    s16 position;
    u16 first_timing;
    u16 timing_count;
} Md09AnimationInfo;

typedef struct {
    u16 frame_index;
    u16 first_cell;
    u8 cell_count;
    u16 source_frame_id;
} Md09FrameInfo;

typedef struct {
    u16 first_tile;
    s16 x;
    s16 y;
    s16 zoom;
    s16 tone_red;
    s16 tone_green;
    s16 tone_blue;
    s16 tone_gray;
    s16 transparency;
    u8 cell_id;
    u8 valid;
    u8 tile_columns;
    u8 row_stride;
    u8 rows;
    u16 variant_index;
} Md09CellInfo;

typedef struct {
    u16 tile_index;
    u8 palette_index;
    u8 flip_flags;
} Md09TileRefInfo;

/* One 8x8 tile in a candidate 4x4 sprite block; tile_key uses the runtime atlas/variant key. */
typedef struct {
    u16 tile_key;
    u8 palette_index;
    u8 flip_flags;
    u8 opaque;
} Md09SpriteBlockTileRef;

typedef struct {
    u16 frame;
    u16 presence;
    const char *se_name;
    s16 se_volume;
    s16 se_tempo;
    s16 se_balance;
    s16 flash_scope;
    s16 flash_red;
    s16 flash_green;
    s16 flash_blue;
    s16 flash_power;
    s16 screen_shake;
} Md09TimingInfo;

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
    u16 md09_animation_tile_count,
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

/* Deduplicates an opaque atlas tile into a bounded per-frame upload set. */
u8 resource_md09_add_frame_tile(
    u16 tile_index,
    u8 opaque,
    u16 *tile_indices,
    u16 *tile_count,
    u16 capacity
);
u8 resource_md09_add_frame_tile_seen(
    u16 tile_index,
    u8 opaque,
    u16 *tile_indices,
    u16 *tile_count,
    u16 capacity,
    u8 *seen,
    u16 seen_capacity
);
/* Trims transparent edges, validates one palette, preserves flips; arrays must not overlap. */
u8 resource_md09_pack_sprite_block(
    const Md09SpriteBlockTileRef row_major[restrict 16],
    Md09SpriteBlockTileRef column_major[restrict 16],
    u8 *offset_x,
    u8 *offset_y,
    u8 *width_tiles,
    u8 *height_tiles,
    u8 *palette_index
);
/* Appends one validated trimmed block atomically; 0xFFFF marks transparent upload slots. */
u8 resource_md09_append_sprite_block(
    const Md09SpriteBlockTileRef column_major[16],
    u8 width_tiles,
    u8 height_tiles,
    u16 *tile_indices,
    u8 *tile_flip_flags,
    u16 *tile_count,
    u16 capacity
);
/* Materializes source-tile flips into a 4bpp tile for a packed multi-tile sprite. */
u8 resource_md09_transform_tile_4bpp(
    const u8 source[MD_VRAM_TILE_BYTES],
    u8 flip_flags,
    u8 destination[MD_VRAM_TILE_BYTES]
);
/* Resolves one clipped cell tile through the source sheet row stride. */
u8 resource_md09_cell_source_tile(
    const Md09CellInfo *cell,
    u8 tile_x,
    u8 tile_y,
    u16 *source_tile_index
);

/* MD09 compiled animation metadata and one-at-a-time decompressed atlas cache. */
u8 resource_md09_animation_info(u16 animation_id, Md09AnimationInfo *out);
/* One authoring frame per runtime tick; hold the last frame through timing-only tail ticks. */
u8 resource_md09_timeline_frame(
    const Md09AnimationInfo *animation,
    u16 elapsed_tick,
    u16 *frame_offset,
    u8 *finished
);
u8 resource_md09_frame_info(u16 animation_id, u16 frame_offset, Md09FrameInfo *out);
u8 resource_md09_timing_info(u16 animation_id, u16 timing_offset, Md09TimingInfo *out);
u8 resource_md09_cell_info(u16 cell_index, Md09CellInfo *out);
u8 resource_load_md09_animation(VdpResourceState *res, u16 animation_id);
/* Returns 0 on error, 1 when the frame tile set is resident, or 2 while DMA is pending. */
u8 resource_load_md09_frame_tiles(
    VdpResourceState *res,
    u16 animation_id,
    u16 frame_offset
);
#if !defined(MD08_RUNTIME_HOST_TEST) && defined(QA_PIXEL_PLANE)
/* Scratch after the decompressed active atlas, safe until a different atlas is loaded. */
u8 *resource_md09_atlas_composite_scratch(u16 *tile_capacity);
#endif
#ifdef QA_AUTODEMO
u8 resource_md09_debug_stage(void);
u16 resource_md09_debug_tile_count(void);
u16 resource_md09_debug_capacity(void);
u16 resource_md09_debug_layout_end(void);
u16 resource_md09_debug_layout_limit(void);
u8 resource_md09_debug_layout_fits(void);
void resource_md09_debug_record_frame(u16 frame_offset);
u16 resource_md09_debug_max_frame(void);
u16 resource_md09_debug_rendered_frames(void);
u8 resource_md09_debug_packed_block_count(void);
#endif
/* Returns 1 for a resident opaque tile, 2 for a transparent tile, 0 if unavailable. */
u8 resource_md09_uploaded_source_tile(
    u16 source_tile_index,
    u16 vram_base,
    u16 *vram_tile,
    Md09TileRefInfo *tile_ref
);
u8 resource_md09_variant_info(
    u16 variant_index,
    u8 *tile_columns,
    u8 *rows,
    u32 *first_ref
);
u8 resource_md09_uploaded_variant_tile(
    u32 ref_idx,
    u16 vram_base,
    u16 *vram_tile,
    Md09TileRefInfo *tile_ref
);
/* Returns the base VRAM pattern and palette for a packed 4x4 cell block, or 0 for tile fallback. */
u8 resource_md09_uploaded_sprite_block(
    u16 cell_index,
    u8 block_x,
    u8 block_y,
    u16 vram_base,
    u8 *offset_x,
    u8 *offset_y,
    u8 *width_tiles,
    u8 *height_tiles,
    u16 *vram_tile,
    u8 *palette_index
);
/* Pure frame working-set lookup (host-testable). */
u8 resource_md09_find_frame_tile(
    u16 source_atlas_tile,
    const u16 *frame_tile_indices,
    u16 frame_tile_count,
    u16 vram_base,
    u16 *vram_tile
);
u16 resource_md09_loaded_atlas(void);
u8 resource_md09_source_tile(u16 source_tile_index, Md09TileRefInfo *out);
const u8 *resource_md09_tile_data(u16 tile_index);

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
u8 resource_load_battle_vram(VdpResourceState *res, u8 troop_index);
u8 resource_ensure_battle_face_vram(VdpResourceState *res, u8 actor_asset_idx);
u8 resource_load_title_vram(VdpResourceState *res);
u8 resource_ensure_face_vram_slot(VdpResourceState *res, u8 vram_slot, u8 rom_face_slot);
u16 resource_ensure_picture_vram(VdpResourceState *res, u8 pic_slot, u16 asset_idx, u16 first_tile, u16 tile_count);
#endif

#endif
