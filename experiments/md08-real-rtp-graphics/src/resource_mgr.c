#include "resource_mgr.h"
#include <string.h>

u8 resource_md09_transform_tile_4bpp(
    const u8 source[MD_VRAM_TILE_BYTES],
    u8 flip_flags,
    u8 destination[MD_VRAM_TILE_BYTES]
) {
    if (!source || !destination || flip_flags > 3u) return 0;
    if (flip_flags == 0u) {
        memcpy(destination, source, MD_VRAM_TILE_BYTES);
        return 1;
    }
    memset(destination, 0, MD_VRAM_TILE_BYTES);
    for (u8 y = 0u; y < 8u; y++) {
        u8 source_y = (flip_flags & 2u) ? (u8)(7u - y) : y;
        for (u8 x = 0u; x < 8u; x++) {
            u8 source_x = (flip_flags & 1u) ? (u8)(7u - x) : x;
            u8 source_byte = source[(u16)source_y * 4u + source_x / 2u];
            u8 color = (source_x & 1u) ? (u8)(source_byte & 0x0Fu) : (u8)(source_byte >> 4);
            u16 destination_byte_index = (u16)y * 4u + x / 2u;
            if (x & 1u) {
                destination[destination_byte_index] = (u8)(
                    (destination[destination_byte_index] & 0xF0u) | color);
            } else {
                destination[destination_byte_index] = (u8)(
                    (destination[destination_byte_index] & 0x0Fu) | (u8)(color << 4));
            }
        }
    }
    return 1;
}

#define MD09_BLANK_TILE_KEY 0xFFFFu
#if !defined(MD08_RUNTIME_HOST_TEST)
#include "../build/md09_runtime_assets.h"
#define MD09_NO_ATLAS 0xFFFFu
#define MD09_FRAME_UPLOAD_TILES_PER_CALL 128u
#define MD09_SPRITE_BLOCK_SIDE 4u
#define MD09_SPRITE_BLOCK_TILES (MD09_SPRITE_BLOCK_SIDE * MD09_SPRITE_BLOCK_SIDE)
#define MD09_FRAME_UPLOAD_CAPACITY (MD09_MAX_FRAME_UNIQUE_TILES ? MD09_MAX_FRAME_UNIQUE_TILES : 1u)
#define MD09_FRAME_UPLOAD_SCRATCH_BYTES (MD09_MAX_ATLAS_TILE_BYTES / MD_VRAM_TILE_BYTES)

typedef struct {
    u16 cell_index;
    u8 tile_offset;
    u8 block_x;
    u8 block_y;
    u8 offset_x;
    u8 offset_y;
    u8 width_tiles;
    u8 height_tiles;
    u8 palette_index;
} Md09UploadedSpriteBlock;

#define MD09_FRAME_UPLOAD_BLOCK_CAPACITY \
    ((MD09_FRAME_UPLOAD_SCRATCH_BYTES - MD09_FRAME_UPLOAD_CAPACITY) \
        / sizeof(Md09UploadedSpriteBlock))

typedef struct {
    u8 tile_flip_flags[MD09_FRAME_UPLOAD_CAPACITY];
    Md09UploadedSpriteBlock sprite_blocks[MD09_FRAME_UPLOAD_BLOCK_CAPACITY];
} Md09FrameUploadPackedScratch;

typedef union {
    u8 tile_seen[MD09_FRAME_UPLOAD_SCRATCH_BYTES];
    Md09FrameUploadPackedScratch packed;
} Md09FrameUploadScratch;

static u8 md09_cached_tiles[MD09_MAX_ATLAS_TILE_BYTES];
static u8 md09_cached_refs[MD09_MAX_ATLAS_REF_BYTES];
static Md09FrameUploadScratch md09_frame_upload_scratch;
static u32 md09_frame_upload_staging[MD09_FRAME_UPLOAD_TILES_PER_CALL][8];
static u16 md09_cached_atlas_index = MD09_NO_ATLAS;
#ifdef QA_AUTODEMO
static u8 md09_debug_stage;
static u16 md09_debug_tile_count;
static u16 md09_debug_capacity;
static u16 md09_debug_layout_end;
static u16 md09_debug_layout_limit;
static u8 md09_debug_layout_fits;
static u16 md09_debug_max_frame;
static u16 md09_debug_rendered_frames;
u8 resource_md09_debug_stage(void) {
    return md09_debug_stage;
}
u16 resource_md09_debug_tile_count(void) {
    return md09_debug_tile_count;
}
u16 resource_md09_debug_capacity(void) {
    return md09_debug_capacity;
}
u16 resource_md09_debug_layout_end(void) {
    return md09_debug_layout_end;
}
u16 resource_md09_debug_layout_limit(void) {
    return md09_debug_layout_limit;
}
u8 resource_md09_debug_layout_fits(void) {
    return md09_debug_layout_fits;
}
void resource_md09_debug_record_frame(u16 frame_offset) {
    if (md09_debug_rendered_frames == 0 || frame_offset > md09_debug_max_frame) {
        md09_debug_max_frame = frame_offset;
    }
    if (md09_debug_rendered_frames < 0xFFFFu) md09_debug_rendered_frames++;
}
u16 resource_md09_debug_max_frame(void) {
    return md09_debug_max_frame;
}
u16 resource_md09_debug_rendered_frames(void) {
    return md09_debug_rendered_frames;
}
#endif
static struct {
    u16 animation_id;
    u16 frame_offset;
    u16 tile_count;
    u16 upload_cursor;
    u16 tile_indices[MD09_FRAME_UPLOAD_CAPACITY];
    u8 sprite_block_count;
    u8 valid;
} md09_frame_upload;
#ifdef QA_AUTODEMO
u8 resource_md09_debug_packed_block_count(void) {
    return md09_frame_upload.sprite_block_count;
}
#endif
#endif

u8 resource_plan_explore_vram(
    u16 tile_user_index,
    u16 max_user_tile_end,
    u16 map_tile_count,
    u16 event_sprite_vram_tiles,
    u16 event_tile_graphic_count,
    u16 ui_tile_count,
    u16 system2_tile_count,
    ExploreVramLayout *out
) {
    u32 cursor = tile_user_index;
    u32 limit = (max_user_tile_end <= MD_VRAM_MAX_TILES) ? max_user_tile_end : MD_VRAM_MAX_TILES;
    memset(out, 0, sizeof(*out));
    out->map_vram_tile = (u16)cursor;
    cursor += map_tile_count;
    out->map_c_anim_vram_tile = (u16)cursor;
    cursor += 12u;
    out->hero_vram_tile = (u16)cursor;
    cursor += 12u;
    out->event_sprite_vram_tile = (u16)cursor;
    cursor += event_sprite_vram_tiles;
    out->event_tile_vram_tile = (u16)cursor;
    cursor += (u32)event_tile_graphic_count * 4u;
    out->ui_vram_tile = (u16)cursor;
    cursor += ui_tile_count;
    out->system2_vram_tile = (u16)cursor;
    cursor += system2_tile_count;

    out->end_vram_tile = (cursor <= 0xFFFFu) ? (u16)cursor : 0xFFFFu;
    out->max_user_tile_end = (u16)limit;
    out->fits_vram = (u8)(cursor <= limit && limit > tile_user_index);
    return out->fits_vram;
}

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
) {
    u32 cursor = tile_user_index;
    u32 limit = (max_user_tile_end <= MD_VRAM_MAX_TILES) ? max_user_tile_end : MD_VRAM_MAX_TILES;
    memset(out, 0, sizeof(*out));
    out->bg_vram_tile = (u16)cursor;
    cursor += bg_tile_count;

    u8 party_slots = (max_party <= MD05_MAX_PARTY) ? max_party : MD05_MAX_PARTY;
    for (u8 i = 0; i < party_slots; i++) {
        out->battle_hero_vram_tile[i] = (u16)cursor;
        cursor += 36u;
    }
    out->battle_enemy_vram_tile = (u16)cursor;
    cursor += enemy_tile_count;
    out->ui_vram_tile = (u16)cursor;
    cursor += ui_tile_count;
    out->system2_vram_tile = (u16)cursor;
    cursor += system2_tile_count;
    out->md09_vram_tile = (u16)cursor;
    if (cursor <= limit) {
        u32 available = limit - cursor;
        out->md09_vram_capacity = (u16)(available < md09_animation_tile_count
            ? available : md09_animation_tile_count);
        cursor += out->md09_vram_capacity;
    }

    out->end_vram_tile = (cursor <= 0xFFFFu) ? (u16)cursor : 0xFFFFu;
    out->max_user_tile_end = (u16)limit;
    out->fits_vram = (u8)(cursor <= limit && limit > tile_user_index);
    return out->fits_vram;
}

u8 resource_gate_vram_layout(ResourceTelemetry *t, u8 fits_vram, u16 end_vram_tile) {
    if (!fits_vram) {
        t->vram_budget_exceeded = 1;
        if (t->vram_load_aborted_count < 255) {
            t->vram_load_aborted_count++;
        }
        return 0;
    }
    t->vram_tiles_used = end_vram_tile;
    if (end_vram_tile > t->vram_tiles_peak) {
        t->vram_tiles_peak = end_vram_tile;
    }
    return 1;
}

void resource_telemetry_reset(ResourceTelemetry *t) {
    memset(t, 0, sizeof(*t));
}

void resource_telemetry_frame_begin(ResourceTelemetry *t) {
    t->dma_bytes_this_frame = 0;
    t->sprites_this_frame = 0;
}

void resource_telemetry_load_begin(ResourceTelemetry *t) {
    t->dma_bytes_load_scene = 0;
}

void resource_telemetry_record_dma(ResourceTelemetry *t, u16 bytes) {
    u32 next = (u32)t->dma_bytes_this_frame + (u32)bytes;
    t->dma_bytes_this_frame = (next <= 0xFFFFu) ? (u16)next : 0xFFFFu;
    if (t->dma_bytes_this_frame > t->dma_bytes_peak_frame) {
        t->dma_bytes_peak_frame = t->dma_bytes_this_frame;
    }
    if (next > MD_DMA_MAX_BYTES_PER_FRAME) {
        t->dma_budget_exceeded = 1;
    }
}

void resource_telemetry_record_load_dma(ResourceTelemetry *t, u16 bytes) {
    t->dma_bytes_load_scene += (u32)bytes;
    if (bytes > t->dma_bytes_load_peak_chunk) {
        t->dma_bytes_load_peak_chunk = bytes;
    }
}

void resource_telemetry_record_sprites(ResourceTelemetry *t, u8 sprite_count) {
    t->sprites_this_frame = sprite_count;
    if (sprite_count > t->sprites_peak_frame) {
        t->sprites_peak_frame = sprite_count;
    }
}

void resource_telemetry_set_vram_usage(ResourceTelemetry *t, u16 tiles_used, u16 limit_tiles) {
    t->vram_tiles_used = tiles_used;
    if (tiles_used > t->vram_tiles_peak) {
        t->vram_tiles_peak = tiles_used;
    }
    if (tiles_used > limit_tiles) {
        t->vram_budget_exceeded = 1;
    }
}

u8 resource_md09_add_frame_tile(
    u16 tile_index,
    u8 opaque,
    u16 *tile_indices,
    u16 *tile_count,
    u16 capacity
) {
    if (!tile_indices || !tile_count || *tile_count > capacity) return 0;
    if (!opaque) return 1;
    for (u16 i = 0; i < *tile_count; i++) {
        if (tile_indices[i] == tile_index) return 1;
    }
    if (*tile_count >= capacity) return 0;
    tile_indices[*tile_count] = tile_index;
    (*tile_count)++;
    return 1;
}

u8 resource_md09_add_frame_tile_seen(
    u16 tile_index,
    u8 opaque,
    u16 *tile_indices,
    u16 *tile_count,
    u16 capacity,
    u8 *seen,
    u16 seen_capacity
) {
    if (!tile_indices || !tile_count || !seen || *tile_count > capacity) return 0;
    if (!opaque) return 1;
    if (tile_index >= seen_capacity) return 0;
    if (seen[tile_index]) return 1;
    if (*tile_count >= capacity) return 0;
    seen[tile_index] = 1;
    tile_indices[*tile_count] = tile_index;
    (*tile_count)++;
    return 1;
}

u8 resource_md09_pack_sprite_block(
    const Md09SpriteBlockTileRef row_major[16],
    Md09SpriteBlockTileRef column_major[16],
    u8 *offset_x,
    u8 *offset_y,
    u8 *width_tiles,
    u8 *height_tiles,
    u8 *palette_index
) {
    if (!row_major || !column_major || !offset_x || !offset_y || !width_tiles
        || !height_tiles || !palette_index) return 0;
    Md09SpriteBlockTileRef packed[16];
    u8 palette = 0xFFu;
    u8 min_x = 4u, min_y = 4u, max_x = 0u, max_y = 0u;
    u8 opaque_count = 0u;
    for (u8 y = 0; y < 4u; y++) {
        for (u8 x = 0; x < 4u; x++) {
            const Md09SpriteBlockTileRef *src = &row_major[(u16)y * 4u + x];
            if (!src->opaque) continue;
            if (src->opaque > 1u || src->palette_index >= 4u || src->flip_flags > 3u) return 0;
            if (palette == 0xFFu) palette = src->palette_index;
            else if (palette != src->palette_index) return 0;
            if (x < min_x) min_x = x;
            if (x > max_x) max_x = x;
            if (y < min_y) min_y = y;
            if (y > max_y) max_y = y;
            opaque_count++;
        }
    }
    if (!opaque_count) return 0;
    u8 width = (u8)(max_x - min_x + 1u);
    u8 height = (u8)(max_y - min_y + 1u);
    memset(packed, 0, sizeof(packed));
    for (u8 x = min_x; x <= max_x; x++) {
        for (u8 y = min_y; y <= max_y; y++) {
            const Md09SpriteBlockTileRef *src = &row_major[(u16)y * 4u + x];
            packed[(u16)(x - min_x) * height + (y - min_y)] = src->opaque
                ? *src : (Md09SpriteBlockTileRef){ 0, 0, 0, 0 };
        }
    }
    memcpy(column_major, packed, (size_t)width * height * sizeof(packed[0]));
    *offset_x = min_x;
    *offset_y = min_y;
    *width_tiles = width;
    *height_tiles = height;
    *palette_index = palette;
    return 1;
}

u8 resource_md09_append_sprite_block(
    const Md09SpriteBlockTileRef column_major[16],
    u8 width_tiles,
    u8 height_tiles,
    u16 *tile_indices,
    u8 *tile_flip_flags,
    u16 *tile_count,
    u16 capacity
) {
    if (!column_major || !tile_indices || !tile_flip_flags || !tile_count
        || width_tiles == 0u || width_tiles > 4u
        || height_tiles == 0u || height_tiles > 4u || *tile_count > capacity
        || (u32)*tile_count + (u32)width_tiles * height_tiles > capacity) return 0;
    u8 tile_total = (u8)(width_tiles * height_tiles);
    for (u8 i = 0; i < tile_total; i++) {
        if (column_major[i].opaque > 1u || column_major[i].flip_flags > 3u) return 0;
    }
    u16 start = *tile_count;
    for (u8 i = 0; i < tile_total; i++) {
        tile_indices[start + i] = column_major[i].opaque ? column_major[i].tile_key : MD09_BLANK_TILE_KEY;
        tile_flip_flags[start + i] = column_major[i].opaque ? column_major[i].flip_flags : 0u;
    }
    *tile_count = (u16)(start + tile_total);
    return 1;
}

u8 resource_md09_cell_source_tile(
    const Md09CellInfo *cell,
    u8 tile_x,
    u8 tile_y,
    u16 *source_tile_index
) {
    if (!cell || !source_tile_index || !cell->valid
        || cell->tile_columns == 0 || cell->row_stride < cell->tile_columns || cell->rows == 0
        || tile_x >= cell->tile_columns || tile_y >= cell->rows) return 0;
    u32 source_index = (u32)cell->first_tile + (u32)tile_y * cell->row_stride + tile_x;
    if (source_index > 0xFFFFu) return 0;
    *source_tile_index = (u16)source_index;
    return 1;
}

u8 resource_md09_find_frame_tile(
    u16 source_atlas_tile,
    const u16 *frame_tile_indices,
    u16 frame_tile_count,
    u16 vram_base,
    u16 *vram_tile
) {
    if (!frame_tile_indices || !vram_tile) return 0;
    for (u16 i = 0; i < frame_tile_count; i++) {
        if (frame_tile_indices[i] != source_atlas_tile) continue;
        u32 destination = (u32)vram_base + i;
        if (destination > 0xFFFFu) return 0;
        *vram_tile = (u16)destination;
        return 1;
    }
    return 0;
}

u8 resource_md09_animation_info(u16 animation_id, Md09AnimationInfo *out) {
    if (!out) return 0;
#if !defined(MD08_RUNTIME_HOST_TEST)
    for (u16 i = 0; i < MD09_ANIMATION_COUNT; i++) {
        const Md09AnimationSpec *animation = &md09_animations[i];
        if (animation->id != animation_id || animation->atlas_index >= MD09_ATLAS_COUNT) continue;
        out->atlas_index = animation->atlas_index;
        out->first_frame = animation->first_frame;
        out->frame_count = animation->frame_count;
        out->duration_ticks = animation->duration_ticks;
        out->scope = animation->scope;
        out->position = animation->position;
        out->first_timing = animation->first_timing;
        out->timing_count = animation->timing_count;
        return 1;
    }
#else
    (void)animation_id;
#endif
    return 0;
}

u8 resource_md09_timeline_frame(
    const Md09AnimationInfo *animation,
    u16 elapsed_tick,
    u16 *frame_offset,
    u8 *finished
) {
    if (!animation || !frame_offset || !finished || animation->frame_count == 0) return 0;
    if (elapsed_tick >= animation->duration_ticks) {
        *frame_offset = (u16)(animation->frame_count - 1u);
        *finished = 1;
        return 1;
    }
    *frame_offset = elapsed_tick < animation->frame_count
        ? elapsed_tick
        : (u16)(animation->frame_count - 1u);
    *finished = 0;
    return 1;
}

u8 resource_md09_timing_info(u16 animation_id, u16 timing_offset, Md09TimingInfo *out) {
    Md09AnimationInfo animation;
    if (!out || !resource_md09_animation_info(animation_id, &animation)
        || timing_offset >= animation.timing_count) return 0;
#if !defined(MD08_RUNTIME_HOST_TEST)
    u16 index = (u16)(animation.first_timing + timing_offset);
    if (index >= MD09_TIMING_COUNT) return 0;
    const Md09TimingSpec *timing = &md09_timings[index];
    out->frame = timing->frame;
    out->presence = timing->presence;
    out->se_name = NULL;
    if ((timing->presence & 1u) != 0) {
        if (timing->se_name_offset >= MD09_TIMING_NAME_BYTES) return 0;
        out->se_name = (const char *)&md09_timing_se_names[timing->se_name_offset];
    }
    out->se_volume = timing->se_volume;
    out->se_tempo = timing->se_tempo;
    out->se_balance = timing->se_balance;
    out->flash_scope = timing->flash_scope;
    out->flash_red = timing->flash_red;
    out->flash_green = timing->flash_green;
    out->flash_blue = timing->flash_blue;
    out->flash_power = timing->flash_power;
    out->screen_shake = timing->screen_shake;
    return 1;
#else
    return 0;
#endif
}

u8 resource_md09_frame_info(u16 animation_id, u16 frame_offset, Md09FrameInfo *out) {
    Md09AnimationInfo animation;
    if (!out || !resource_md09_animation_info(animation_id, &animation)
        || frame_offset >= animation.frame_count) return 0;
#if !defined(MD08_RUNTIME_HOST_TEST)
    u16 index = (u16)(animation.first_frame + frame_offset);
    if (index >= MD09_FRAME_COUNT) return 0;
    const Md09FrameSpec *frame = &md09_frames[index];
    if ((u32)frame->first_cell + frame->cell_count > MD09_CELL_COUNT) return 0;
    out->frame_index = index;
    out->first_cell = frame->first_cell;
    out->cell_count = frame->cell_count;
    out->source_frame_id = frame->source_frame_id;
    return 1;
#else
    return 0;
#endif
}

u8 resource_md09_cell_info(u16 cell_index, Md09CellInfo *out) {
    if (!out) return 0;
#if !defined(MD08_RUNTIME_HOST_TEST)
    if (cell_index >= MD09_CELL_COUNT) return 0;
    const Md09CellSpec *cell = &md09_cells[cell_index];
    out->first_tile = cell->first_tile;
    out->x = cell->x;
    out->y = cell->y;
    out->zoom = cell->zoom;
    out->tone_red = cell->tone_red;
    out->tone_green = cell->tone_green;
    out->tone_blue = cell->tone_blue;
    out->tone_gray = cell->tone_gray;
    out->transparency = cell->transparency;
    out->cell_id = cell->cell_id;
    out->valid = cell->valid;
    out->tile_columns = cell->tile_columns;
    out->row_stride = cell->row_stride;
    out->rows = cell->rows;
    out->variant_index = cell->variant_index;
    return 1;
#else
    (void)cell_index;
    return 0;
#endif
}

u8 resource_load_md09_animation(VdpResourceState *res, u16 animation_id) {
    Md09AnimationInfo animation;
    if (!res || !resource_md09_animation_info(animation_id, &animation)) return 0;
#if !defined(MD08_RUNTIME_HOST_TEST)
    if (md09_cached_atlas_index == animation.atlas_index) return 1;
    const Md09AtlasSpec *atlas = &md09_atlases[animation.atlas_index];
    if (atlas->tile_raw_bytes > sizeof(md09_cached_tiles)
        || atlas->refs_raw_bytes > sizeof(md09_cached_refs)) {
        res->telemetry.md09_atlas_load_failed = 1;
        return 0;
    }
    md09_cached_atlas_index = MD09_NO_ATLAS;
    u32 tile_bytes = unpack(COMPRESSION_LZ4W, (u8 *)atlas->packed_tiles, md09_cached_tiles);
    u32 ref_bytes = unpack(COMPRESSION_LZ4W, (u8 *)atlas->packed_refs, md09_cached_refs);
    if (tile_bytes != atlas->tile_raw_bytes || ref_bytes != atlas->refs_raw_bytes) {
        res->telemetry.md09_atlas_load_failed = 1;
        return 0;
    }
    md09_cached_atlas_index = animation.atlas_index;
    if (res->telemetry.md09_atlas_load_count < 0xFFFFu) res->telemetry.md09_atlas_load_count++;
    return 1;
#else
    return 0;
#endif
}

u16 resource_md09_loaded_atlas(void) {
#if !defined(MD08_RUNTIME_HOST_TEST)
    return md09_cached_atlas_index;
#else
    return 0xFFFFu;
#endif
}

u8 resource_md09_source_tile(u16 source_tile_index, Md09TileRefInfo *out) {
    if (!out) return 0;
#if !defined(MD08_RUNTIME_HOST_TEST)
    if (md09_cached_atlas_index >= MD09_ATLAS_COUNT) return 0;
    const Md09AtlasSpec *atlas = &md09_atlases[md09_cached_atlas_index];
    if ((u32)source_tile_index * 4u + 4u > atlas->refs_raw_bytes) return 0;
    const u8 *raw = &md09_cached_refs[(u32)source_tile_index * 4u];
    out->tile_index = (u16)(raw[0] | ((u16)raw[1] << 8));
    out->palette_index = raw[2];
    out->flip_flags = raw[3];
    return (u8)(out->tile_index < atlas->unique_tile_count && out->palette_index < 4u);
#else
    (void)source_tile_index;
    return 0;
#endif
}

const u8 *resource_md09_tile_data(u16 tile_index) {
#if !defined(MD08_RUNTIME_HOST_TEST)
    if ((tile_index & 0x8000u) != 0u) {
#if MD09_VARIANT_COUNT > 0
        u16 vidx = (u16)(tile_index & 0x7FFFu);
        if (vidx >= MD09_VARIANT_TILE_COUNT) return NULL;
        return &md09_variant_tiles[(u32)vidx * MD_VRAM_TILE_BYTES];
#else
        return NULL;
#endif
    }
    if (md09_cached_atlas_index >= MD09_ATLAS_COUNT) return NULL;
    if (tile_index >= md09_atlases[md09_cached_atlas_index].unique_tile_count) return NULL;
    return &md09_cached_tiles[(u32)tile_index * MD_VRAM_TILE_BYTES];
#else
    (void)tile_index;
    return NULL;
#endif
}

u8 resource_md09_variant_info(
    u16 variant_index,
    u8 *tile_columns,
    u8 *rows,
    u32 *first_ref
) {
#if !defined(MD08_RUNTIME_HOST_TEST) && (MD09_VARIANT_COUNT > 0)
    if (!tile_columns || !rows || !first_ref || variant_index >= MD09_VARIANT_COUNT) return 0;
    const Md09VariantSpec *v = &md09_variants[variant_index];
    *tile_columns = v->tile_columns;
    *rows = v->rows;
    *first_ref = v->first_ref;
    return 1;
#else
    (void)variant_index; (void)tile_columns; (void)rows; (void)first_ref;
    return 0;
#endif
}

#if !defined(MD08_RUNTIME_HOST_TEST)
static u8 resource_md09_variant_tile_ref(u32 ref_idx, Md09TileRefInfo *out) {
#if MD09_VARIANT_COUNT > 0
    if (!out || ref_idx >= MD09_VARIANT_REF_COUNT) return 0;
    const u8 *raw = &md09_variant_refs[ref_idx * 4u];
    u16 tid = (u16)(raw[0] | ((u16)raw[1] << 8));
    if (tid == 0xFFFFu) return 2; /* transparent */
    if (tid >= MD09_VARIANT_TILE_COUNT || raw[2] >= 4u) return 0;
    out->tile_index = tid;
    out->palette_index = raw[2];
    out->flip_flags = raw[3];
    return 1;
#else
    (void)ref_idx; (void)out;
    return 0;
#endif
}

static u8 resource_md09_read_sprite_block_tiles(
    const Md09CellInfo *cell,
    u8 block_x,
    u8 block_y,
    Md09SpriteBlockTileRef row_major[16]
) {
    if (!cell || !row_major || !cell->valid) return 0;
    u8 cols = cell->tile_columns;
    u8 rows = cell->rows;
    u8 use_variant = (u8)(cell->variant_index != 0xFFFFu);
    u32 variant_first = 0;
    if (use_variant && !resource_md09_variant_info(cell->variant_index, &cols, &rows, &variant_first)) return 0;
    if ((u16)block_x + MD09_SPRITE_BLOCK_SIDE > cols
        || (u16)block_y + MD09_SPRITE_BLOCK_SIDE > rows) return 0;

    for (u8 y = 0; y < MD09_SPRITE_BLOCK_SIDE; y++) {
        for (u8 x = 0; x < MD09_SPRITE_BLOCK_SIDE; x++) {
            u8 tile_x = (u8)(block_x + x);
            u8 tile_y = (u8)(block_y + y);
            Md09SpriteBlockTileRef *dst = &row_major[(u16)y * MD09_SPRITE_BLOCK_SIDE + x];
            Md09TileRefInfo tile_ref;
            u16 tile_key;
            if (use_variant) {
                u8 status = resource_md09_variant_tile_ref(
                    variant_first + (u32)tile_y * cols + tile_x, &tile_ref);
                if (status == 2u) {
                    *dst = (Md09SpriteBlockTileRef){ 0, 0, 0, 0 };
                    continue;
                }
                if (status != 1u) return 0;
                tile_key = (u16)(0x8000u | tile_ref.tile_index);
            } else {
                u16 source_index;
                if (!resource_md09_cell_source_tile(cell, tile_x, tile_y, &source_index)
                    || !resource_md09_source_tile(source_index, &tile_ref)) return 0;
                tile_key = tile_ref.tile_index;
            }
            const u8 *tile = resource_md09_tile_data(tile_key);
            if (!tile) return 0;
            u8 opaque = 0;
            for (u8 byte = 0; byte < MD_VRAM_TILE_BYTES; byte++) {
                if (tile[byte] != 0u) { opaque = 1; break; }
            }
            *dst = (Md09SpriteBlockTileRef){
                tile_key, tile_ref.palette_index, tile_ref.flip_flags, opaque
            };
        }
    }
    return 1;
}

static u8 resource_md09_pack_frame_sprite_blocks(
    VdpResourceState *res,
    const Md09FrameInfo *frame
) {
    if (!res || !frame) return 0;
    u16 capacity = res->md09_animation_vram_capacity;
    if (capacity > MD09_MAX_FRAME_UNIQUE_TILES) capacity = MD09_MAX_FRAME_UNIQUE_TILES;
    u16 base_tile_count = md09_frame_upload.tile_count;
    md09_frame_upload.sprite_block_count = 0;
    for (u16 i = 0; i < frame->cell_count; i++) {
        u16 cell_index = (u16)(frame->first_cell + i);
        Md09CellInfo cell;
        if (!resource_md09_cell_info(cell_index, &cell)) return 0;
        if (!cell.valid || cell.zoom <= 0 || cell.transparency >= 100) continue;
        u8 cols = cell.tile_columns;
        u8 rows = cell.rows;
        if (cell.variant_index != 0xFFFFu) {
            u32 ignored_variant_first = 0;
            if (!resource_md09_variant_info(
                    cell.variant_index, &cols, &rows, &ignored_variant_first)) return 0;
        }
        for (u16 by = 0; by + MD09_SPRITE_BLOCK_SIDE <= rows; by += MD09_SPRITE_BLOCK_SIDE) {
            for (u16 bx = 0; bx + MD09_SPRITE_BLOCK_SIDE <= cols; bx += MD09_SPRITE_BLOCK_SIDE) {
                Md09SpriteBlockTileRef row_major[MD09_SPRITE_BLOCK_TILES];
                Md09SpriteBlockTileRef column_major[MD09_SPRITE_BLOCK_TILES];
                u8 offset_x = 0u, offset_y = 0u, width_tiles = 0u, height_tiles = 0u;
                u8 palette_index = 0;
                if (!resource_md09_read_sprite_block_tiles(&cell, (u8)bx, (u8)by, row_major)) return 0;
                if (!resource_md09_pack_sprite_block(
                        row_major, column_major, &offset_x, &offset_y,
                        &width_tiles, &height_tiles, &palette_index)) continue;
                if (md09_frame_upload.sprite_block_count >= MD09_FRAME_UPLOAD_BLOCK_CAPACITY) {
                    md09_frame_upload.tile_count = base_tile_count;
                    md09_frame_upload.sprite_block_count = 0;
                    return 1;
                }
                u16 tile_offset = md09_frame_upload.tile_count;
                if (!resource_md09_append_sprite_block(
                        column_major,
                        width_tiles,
                        height_tiles,
                        md09_frame_upload.tile_indices,
                        md09_frame_upload_scratch.packed.tile_flip_flags,
                        &md09_frame_upload.tile_count,
                        capacity)) {
                    md09_frame_upload.tile_count = base_tile_count;
                    md09_frame_upload.sprite_block_count = 0;
                    return 1;
                }
                Md09UploadedSpriteBlock *block = &md09_frame_upload_scratch.packed.sprite_blocks[
                    md09_frame_upload.sprite_block_count++];
                block->cell_index = cell_index;
                block->tile_offset = (u8)tile_offset;
                block->block_x = (u8)bx;
                block->block_y = (u8)by;
                block->offset_x = offset_x;
                block->offset_y = offset_y;
                block->width_tiles = width_tiles;
                block->height_tiles = height_tiles;
                block->palette_index = palette_index;
            }
        }
    }
    return 1;
}
#endif

u8 resource_load_md09_frame_tiles(
    VdpResourceState *res,
    u16 animation_id,
    u16 frame_offset
) {
#if !defined(MD08_RUNTIME_HOST_TEST)
    Md09AnimationInfo animation;
    Md09FrameInfo frame;
#ifdef QA_AUTODEMO
    md09_debug_stage = 1;
#endif
    if (!res) return 0;
    if (!resource_load_md09_animation(res, animation_id)) {
#ifdef QA_AUTODEMO
        md09_debug_stage = 2;
#endif
        return 0;
    }
    if (!resource_md09_animation_info(animation_id, &animation)) {
#ifdef QA_AUTODEMO
        md09_debug_stage = 3;
#endif
        return 0;
    }
    if (!resource_md09_frame_info(animation_id, frame_offset, &frame)) {
#ifdef QA_AUTODEMO
        md09_debug_stage = 4;
#endif
        return 0;
    }

    if (!md09_frame_upload.valid
        || md09_frame_upload.animation_id != animation_id
        || md09_frame_upload.frame_offset != frame_offset) {
        md09_frame_upload.valid = 0;
        md09_frame_upload.animation_id = animation_id;
        md09_frame_upload.frame_offset = frame_offset;
        md09_frame_upload.tile_count = 0;
        md09_frame_upload.upload_cursor = 0;
        md09_frame_upload.sprite_block_count = 0;
        memset(md09_frame_upload_scratch.tile_seen, 0, sizeof(md09_frame_upload_scratch.tile_seen));
        for (u16 i = 0; i < frame.cell_count; i++) {
            Md09CellInfo cell;
            if (!resource_md09_cell_info((u16)(frame.first_cell + i), &cell)) {
#ifdef QA_AUTODEMO
                md09_debug_stage = 5;
#endif
                return 0;
            }
            if (!cell.valid) continue;
            if (cell.zoom <= 0 || cell.transparency >= 100) continue;
            u16 capacity = res->md09_animation_vram_capacity;
            if (capacity > MD09_MAX_FRAME_UNIQUE_TILES) capacity = MD09_MAX_FRAME_UNIQUE_TILES;
            if (cell.variant_index != 0xFFFFu) {
                u8 vcols = 0, vrows = 0;
                u32 vfirst = 0;
                if (!resource_md09_variant_info(cell.variant_index, &vcols, &vrows, &vfirst)) {
                    res->telemetry.md09_atlas_load_failed = 1;
                    return 0;
                }
                for (u16 vy = 0; vy < vrows; vy++) {
                    for (u16 vx = 0; vx < vcols; vx++) {
                        Md09TileRefInfo tref;
                        u8 vr = resource_md09_variant_tile_ref(vfirst + (u32)vy * vcols + vx, &tref);
                        if (vr == 2u) continue;
                        if (vr != 1u) {
                            res->telemetry.md09_atlas_load_failed = 1;
                            return 0;
                        }
                        if (!resource_md09_add_frame_tile(
                                (u16)(0x8000u | tref.tile_index),
                                1,
                                md09_frame_upload.tile_indices,
                                &md09_frame_upload.tile_count,
                                capacity
                            )) {
                            res->telemetry.md09_atlas_load_failed = 1;
                            return 0;
                        }
                    }
                }
                continue;
            }
            if (cell.tile_columns == 0 || cell.row_stride < cell.tile_columns || cell.rows == 0) {
                res->telemetry.md09_atlas_load_failed = 1;
#ifdef QA_AUTODEMO
                md09_debug_stage = 6;
#endif
                return 0;
            }
            for (u16 y = 0; y < cell.rows; y++) {
                for (u16 x = 0; x < cell.tile_columns; x++) {
                    u16 source_index;
                    Md09TileRefInfo tile_ref;
                    if (x > 0xFFu || y > 0xFFu
                        || !resource_md09_cell_source_tile(&cell, (u8)x, (u8)y, &source_index)
                        || !resource_md09_source_tile(source_index, &tile_ref)) {
                        res->telemetry.md09_atlas_load_failed = 1;
#ifdef QA_AUTODEMO
                        md09_debug_stage = 7;
#endif
                        return 0;
                    }
                    const u8 *tile = resource_md09_tile_data(tile_ref.tile_index);
                    if (!tile) {
#ifdef QA_AUTODEMO
                        md09_debug_stage = 8;
#endif
                        return 0;
                    }
                    u8 opaque = 0;
                    for (u8 byte = 0; byte < MD_VRAM_TILE_BYTES; byte++) {
                        if (tile[byte] != 0) { opaque = 1; break; }
                    }
                    if (!opaque) continue;
                    u16 capacity = res->md09_animation_vram_capacity;
                    if (capacity > MD09_MAX_FRAME_UNIQUE_TILES) capacity = MD09_MAX_FRAME_UNIQUE_TILES;
#ifdef QA_AUTODEMO
                    md09_debug_tile_count = md09_frame_upload.tile_count;
                    md09_debug_capacity = capacity;
#endif
                    if (!resource_md09_add_frame_tile_seen(
                            tile_ref.tile_index,
                            1,
                            md09_frame_upload.tile_indices,
                            &md09_frame_upload.tile_count,
                            capacity,
                            md09_frame_upload_scratch.tile_seen,
                            (u16)sizeof(md09_frame_upload_scratch.tile_seen)
                        )) {
                        res->telemetry.md09_atlas_load_failed = 1;
#ifdef QA_AUTODEMO
                        md09_debug_stage = 9;
#endif
                        return 0;
                    }
                }
            }
        }
        /* tile_seen is dead after the base tile scan; reuse its scratch for packed flags/blocks. */
        memset(md09_frame_upload_scratch.packed.tile_flip_flags, 0,
            sizeof(md09_frame_upload_scratch.packed.tile_flip_flags));
        if (!resource_md09_pack_frame_sprite_blocks(res, &frame)) {
            res->telemetry.md09_atlas_load_failed = 1;
            md09_frame_upload.sprite_block_count = 0;
            return 0;
        }
        md09_frame_upload.valid = 1;
    }

    if (md09_frame_upload.upload_cursor < md09_frame_upload.tile_count) {
        u16 count = (u16)(md09_frame_upload.tile_count - md09_frame_upload.upload_cursor);
        if (count > MD09_FRAME_UPLOAD_TILES_PER_CALL) count = MD09_FRAME_UPLOAD_TILES_PER_CALL;
        for (u16 i = 0; i < count; i++) {
            u16 upload_index = (u16)(md09_frame_upload.upload_cursor + i);
            if (md09_frame_upload.tile_indices[upload_index] == MD09_BLANK_TILE_KEY) {
                memset(md09_frame_upload_staging[i], 0, MD_VRAM_TILE_BYTES);
                continue;
            }
            u16 source_tile = md09_frame_upload.tile_indices[upload_index];
            const u8 *tile = resource_md09_tile_data(source_tile);
            if (!tile) {
                md09_frame_upload.valid = 0;
                res->telemetry.md09_atlas_load_failed = 1;
#ifdef QA_AUTODEMO
                md09_debug_stage = 10;
#endif
                return 0;
            }
            if (!resource_md09_transform_tile_4bpp(
                    tile,
                    md09_frame_upload_scratch.packed.tile_flip_flags[upload_index],
                    (u8 *)md09_frame_upload_staging[i])) {
                md09_frame_upload.valid = 0;
                res->telemetry.md09_atlas_load_failed = 1;
                return 0;
            }
        }
        VDP_loadTileData(
            md09_frame_upload_staging[0],
            (u16)(res->md09_animation_vram_tile + md09_frame_upload.upload_cursor),
            count,
            DMA
        );
        u16 bytes = (u16)(count * MD_VRAM_TILE_BYTES);
        resource_telemetry_record_dma(&res->telemetry, bytes);
        md09_frame_upload.upload_cursor = (u16)(md09_frame_upload.upload_cursor + count);
    }
    u8 status = (md09_frame_upload.upload_cursor == md09_frame_upload.tile_count) ? 1u : 2u;
#ifdef QA_AUTODEMO
    md09_debug_stage = status == 1u ? 11u : 12u;
#endif
    return status;
#else
    (void)res;
    (void)animation_id;
    (void)frame_offset;
    return 0;
#endif
}

#if !defined(MD08_RUNTIME_HOST_TEST) && defined(QA_PIXEL_PLANE)
u8 *resource_md09_atlas_composite_scratch(u16 *tile_capacity) {
    if (!tile_capacity || md09_cached_atlas_index >= MD09_ATLAS_COUNT) return NULL;
    const Md09AtlasSpec *atlas = &md09_atlases[md09_cached_atlas_index];
    if (atlas->tile_raw_bytes > sizeof(md09_cached_tiles)
        || atlas->tile_raw_bytes % MD_VRAM_TILE_BYTES != 0u) return NULL;
    u32 available_bytes = (u32)sizeof(md09_cached_tiles) - atlas->tile_raw_bytes;
    *tile_capacity = (u16)(available_bytes / MD_VRAM_TILE_BYTES);
    if (*tile_capacity == 0u) return NULL;
    return &md09_cached_tiles[atlas->tile_raw_bytes];
}
#endif

u8 resource_md09_uploaded_source_tile(
    u16 source_tile_index,
    u16 vram_base,
    u16 *vram_tile,
    Md09TileRefInfo *tile_ref
) {
#if !defined(MD08_RUNTIME_HOST_TEST)
    if (!vram_tile || !tile_ref || !md09_frame_upload.valid
        || md09_frame_upload.upload_cursor != md09_frame_upload.tile_count
        || !resource_md09_source_tile(source_tile_index, tile_ref)) return 0;
    const u8 *tile = resource_md09_tile_data(tile_ref->tile_index);
    if (!tile) return 0;
    u8 opaque = 0;
    for (u8 byte = 0; byte < MD_VRAM_TILE_BYTES; byte++) {
        if (tile[byte] != 0) { opaque = 1; break; }
    }
    if (!opaque) {
        *vram_tile = 0;
        return 2;
    }
    return resource_md09_find_frame_tile(
        tile_ref->tile_index,
        md09_frame_upload.tile_indices,
        md09_frame_upload.tile_count,
        vram_base,
        vram_tile
    );
#else
    (void)source_tile_index;
    (void)vram_base;
    (void)vram_tile;
    (void)tile_ref;
    return 0;
#endif
}

u8 resource_md09_uploaded_variant_tile(
    u32 ref_idx,
    u16 vram_base,
    u16 *vram_tile,
    Md09TileRefInfo *tile_ref
) {
#if !defined(MD08_RUNTIME_HOST_TEST) && (MD09_VARIANT_COUNT > 0)
    if (!vram_tile || !tile_ref || !md09_frame_upload.valid
        || md09_frame_upload.upload_cursor != md09_frame_upload.tile_count) return 0;
    u8 vr = resource_md09_variant_tile_ref(ref_idx, tile_ref);
    if (vr == 2u) {
        *vram_tile = 0;
        return 2;
    }
    if (vr != 1u) return 0;
    return resource_md09_find_frame_tile(
        (u16)(0x8000u | tile_ref->tile_index),
        md09_frame_upload.tile_indices,
        md09_frame_upload.tile_count,
        vram_base,
        vram_tile
    );
#else
    (void)ref_idx; (void)vram_base; (void)vram_tile; (void)tile_ref;
    return 0;
#endif
}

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
) {
#if !defined(MD08_RUNTIME_HOST_TEST)
    if (!offset_x || !offset_y || !width_tiles || !height_tiles || !vram_tile || !palette_index
        || !md09_frame_upload.valid
        || md09_frame_upload.upload_cursor != md09_frame_upload.tile_count) return 0;
    for (u8 i = 0; i < md09_frame_upload.sprite_block_count; i++) {
        const Md09UploadedSpriteBlock *block = &md09_frame_upload_scratch.packed.sprite_blocks[i];
        if (block->cell_index != cell_index || block->block_x != block_x || block->block_y != block_y) continue;
        u32 destination = (u32)vram_base + block->tile_offset;
        if (destination > 0xFFFFu) return 0;
        *offset_x = block->offset_x;
        *offset_y = block->offset_y;
        *width_tiles = block->width_tiles;
        *height_tiles = block->height_tiles;
        *vram_tile = (u16)destination;
        *palette_index = block->palette_index;
        return 1;
    }
    return 0;
#else
    (void)cell_index; (void)block_x; (void)block_y; (void)vram_base;
    (void)offset_x; (void)offset_y; (void)width_tiles; (void)height_tiles;
    (void)vram_tile; (void)palette_index;
    return 0;
#endif
}

#if !defined(MD08_RUNTIME_HOST_TEST)
void resource_load_tiles_staggered(
    VdpResourceState *res,
    const u32 tiles[][8],
    u16 tile_base,
    u16 tile_count
) {
    for (u16 offset = 0; offset < tile_count; offset += MD_ASSET_DMA_TILES_PER_FRAME) {
        u16 count = (u16)(tile_count - offset);
        if (count > MD_ASSET_DMA_TILES_PER_FRAME) count = MD_ASSET_DMA_TILES_PER_FRAME;
        VDP_loadTileData((const u32 *)tiles[offset], (u16)(tile_base + offset), count, DMA);
        resource_telemetry_record_load_dma(&res->telemetry, (u16)(count * MD_VRAM_TILE_BYTES));
        VDP_waitVSync();
    }
}

void resource_load_map_c_animation_frame(VdpResourceState *res) {
    for (u8 block = 0; block < 3; block++) {
        if ((MD08_MAP_ANIM_BLOCK_MASK & (1 << block)) == 0) continue;
        u16 first_tile = (u16)((block * 4 + res->map_c_anim_frame) * 4);
        VDP_loadTileData(
            (const u32 *)&md08_c_animation_tiles[first_tile],
            (u16)(res->map_c_anim_vram_tile + block * 4),
            4,
            DMA
        );
        resource_telemetry_record_dma(&res->telemetry, (u16)(4u * MD_VRAM_TILE_BYTES));
    }
}

u8 resource_load_explore_vram(VdpResourceState *res) {
    ExploreVramLayout layout;
    u16 vram_limit = (u16)(TILE_USER_MAX_INDEX + 1u);
    u8 fits = resource_plan_explore_vram(
        TILE_USER_INDEX,
        vram_limit,
        MD08_MAP_TILE_COUNT,
        MD08_EVENT_SPRITE_VRAM_TILES,
        MD04_EVENT_TILE_GRAPHIC_COUNT,
        MD08_UI_TILE_COUNT,
        MD08_SYSTEM2_TILE_COUNT,
        &layout
    );
    /* Fail-closed: abort before any CRAM/VRAM transfer if layout exceeds safe user tile space. */
    if (!resource_gate_vram_layout(&res->telemetry, fits, layout.end_vram_tile)) {
        return 0;
    }

    res->map_c_anim_vram_tile = layout.map_c_anim_vram_tile;
    res->hero_vram_tile = layout.hero_vram_tile;
    res->event_sprite_vram_tile = layout.event_sprite_vram_tile;
    res->event_tile_vram_tile = layout.event_tile_vram_tile;
    res->ui_vram_tile = layout.ui_vram_tile;
    res->system2_vram_tile = layout.system2_vram_tile;
    res->loaded_battle_face_actor = 0xFFu;
    res->battle_face_vram_tile = 0u;
#if MD08_HAS_BATTLE_FACES
    if ((u32)layout.end_vram_tile + 36u <= (u32)vram_limit) {
        res->battle_face_vram_tile = layout.end_vram_tile;
        resource_telemetry_set_vram_usage(
            &res->telemetry,
            (u16)(layout.end_vram_tile + 36u),
            vram_limit
        );
    }
#endif

    res->map_c_anim_frame = 0;
    res->map_c_anim_tick = 0;
    res->map_water_anim_frame = 0;
    res->last_hero_frame = 255;
    for (u8 i = 0; i < MD08_EVENT_SPRITE_SLOT_COUNT; i++) {
        res->last_event_graphic_asset[i] = MD04_NO_EVENT_GRAPHIC;
        res->last_event_graphic_frame[i] = 255;
    }

    resource_telemetry_load_begin(&res->telemetry);
    PAL_setPalette(PAL0, md08_explore_pal0, DMA);
    PAL_setPalette(PAL1, md08_explore_pal1, DMA);
    PAL_setPalette(PAL2, md08_explore_pal2, DMA);
    PAL_setPalette(PAL3, md08_system_palette, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(4u * MD_CRAM_PALETTE_BYTES));

    VDP_loadTileData((const u32 *)md08_map_tiles_data, layout.map_vram_tile, MD08_MAP_TILE_COUNT, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(MD08_MAP_TILE_COUNT * MD_VRAM_TILE_BYTES));
    resource_load_map_c_animation_frame(res);
    if (MD04_EVENT_TILE_GRAPHIC_COUNT > 0) {
        VDP_loadTileData(
            (const u32 *)md08_event_tile_graphics,
            res->event_tile_vram_tile,
            MD04_EVENT_TILE_GRAPHIC_COUNT * 4,
            DMA
        );
        resource_telemetry_record_load_dma(
            &res->telemetry,
            (u16)((MD04_EVENT_TILE_GRAPHIC_COUNT * 4u) * MD_VRAM_TILE_BYTES)
        );
    }
    VDP_loadTileData((const u32 *)md08_ui_tiles, res->ui_vram_tile, MD08_UI_TILE_COUNT, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(MD08_UI_TILE_COUNT * MD_VRAM_TILE_BYTES));
    VDP_loadTileData((const u32 *)md08_system2_tiles, res->system2_vram_tile, MD08_SYSTEM2_TILE_COUNT, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(MD08_SYSTEM2_TILE_COUNT * MD_VRAM_TILE_BYTES));
#if MD08_FONT_ASCII_TILE_COUNT > 0
    VDP_loadTileData((const u32 *)md08_font_ascii_tiles, TILE_FONT_INDEX, MD08_FONT_ASCII_TILE_COUNT, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(MD08_FONT_ASCII_TILE_COUNT * MD_VRAM_TILE_BYTES));
#endif

    u16 dyn_cursor = layout.end_vram_tile;
    res->font_ext_vram_tile = 0;
#if MD08_FONT_EXT_TILE_COUNT > 0
    if ((u32)dyn_cursor + MD08_FONT_EXT_TILE_COUNT <= (u32)vram_limit) {
        res->font_ext_vram_tile = dyn_cursor;
        VDP_loadTileData((const u32 *)md08_font_ext_tiles, res->font_ext_vram_tile, MD08_FONT_EXT_TILE_COUNT, DMA);
        resource_telemetry_record_load_dma(&res->telemetry, (u16)(MD08_FONT_EXT_TILE_COUNT * MD_VRAM_TILE_BYTES));
        dyn_cursor = (u16)(dyn_cursor + MD08_FONT_EXT_TILE_COUNT);
    }
#endif
    res->picture_vram_tile = 0;
    res->picture_vram_capacity = 0;
    res->loaded_picture_asset[0] = 0xFFFFu;
    res->loaded_picture_asset[1] = 0xFFFFu;
    res->loaded_picture_vram_off[0] = 0u;
    res->loaded_picture_vram_off[1] = 96u;
#if MD08_PICTURE_COUNT > 0
    {
        /* Reserve a bounded on-demand VRAM pool (up to 112 tiles = 96 panel + 16 cursor) for active Pictures. */
        u16 want = (MD08_PICTURE_TILE_COUNT < 112u) ? (u16)MD08_PICTURE_TILE_COUNT : 112u;
        if ((u32)dyn_cursor + want <= (u32)vram_limit) {
            res->picture_vram_tile = dyn_cursor;
            res->picture_vram_capacity = want;
            dyn_cursor = (u16)(dyn_cursor + want);
        }
    }
#endif
    res->face_vram_tile = dyn_cursor;
    res->face_vram_capacity = 0;
    res->face_pal_active = 0;
    for (u8 s = 0; s < 4; s++) {
        res->loaded_face_rom_slot[s] = 0xFF;
    }
#if MD08_FACE_COUNT > 0
    {
        /* Reserve up to 4 on-demand VRAM face slots (4 * 36 = 144 tiles) regardless of global ROM catalog size. */
        u8 max_slots = 4;
        while (max_slots > 0 &&
               (u32)res->face_vram_tile + (u32)max_slots * MD08_FACE_TILES_PER_PORTRAIT > (u32)vram_limit) {
            max_slots--;
        }
        res->face_vram_capacity = max_slots;
        if (max_slots > 0) {
            u16 reserved_tiles = (u16)((u16)max_slots * MD08_FACE_TILES_PER_PORTRAIT);
            resource_telemetry_set_vram_usage(
                &res->telemetry,
                (u16)(res->face_vram_tile + reserved_tiles),
                vram_limit
            );
        }
    }
#else
    resource_telemetry_set_vram_usage(&res->telemetry, dyn_cursor, vram_limit);
#endif
    return 1;
}

u8 resource_ensure_face_vram_slot(VdpResourceState *res, u8 vram_slot, u8 rom_face_slot) {
#if MD08_FACE_COUNT > 0
    if (vram_slot >= res->face_vram_capacity || rom_face_slot >= MD08_FACE_COUNT) {
        return 0;
    }
    if (res->loaded_face_rom_slot[vram_slot] == rom_face_slot) {
        return 1;
    }
    VDP_loadTileData(
        (const u32 *)md08_face_tiles[rom_face_slot],
        (u16)(res->face_vram_tile + (u16)vram_slot * MD08_FACE_TILES_PER_PORTRAIT),
        MD08_FACE_TILES_PER_PORTRAIT,
        DMA
    );
    resource_telemetry_record_dma(
        &res->telemetry,
        (u16)(MD08_FACE_TILES_PER_PORTRAIT * MD_VRAM_TILE_BYTES)
    );
    res->loaded_face_rom_slot[vram_slot] = rom_face_slot;
    return 1;
#else
    (void)res;
    (void)vram_slot;
    (void)rom_face_slot;
    return 0;
#endif
}

u16 resource_ensure_picture_vram(VdpResourceState *res, u8 pic_slot, u16 asset_idx, u16 first_tile, u16 tile_count) {
#if MD08_PICTURE_COUNT > 0
    if (res->picture_vram_tile == 0 || pic_slot >= 2u || tile_count == 0u) return 0u;
    u16 slot_off = (pic_slot == 0u) ? 0u : 96u;
    if ((u32)slot_off + tile_count > (u32)res->picture_vram_capacity) {
        if (tile_count <= res->picture_vram_capacity) {
            slot_off = 0u;
        } else {
            return 0u;
        }
    }
    u16 dst = (u16)(res->picture_vram_tile + slot_off);
    if (res->loaded_picture_asset[pic_slot] != asset_idx) {
        VDP_loadTileData((const u32 *)md08_picture_tiles[first_tile], dst, tile_count, DMA);
        resource_telemetry_record_dma(&res->telemetry, (u16)(tile_count * MD_VRAM_TILE_BYTES));
        res->loaded_picture_asset[pic_slot] = asset_idx;
        res->loaded_picture_vram_off[pic_slot] = slot_off;
    }
    return dst;
#else
    (void)res; (void)pic_slot; (void)asset_idx; (void)first_tile; (void)tile_count;
    return 0u;
#endif
}

u8 resource_load_title_vram(VdpResourceState *res) {
    u16 vram_limit = (u16)(TILE_USER_MAX_INDEX + 1u);
    u32 cursor = TILE_USER_INDEX;
    res->title_vram_tile = (u16)cursor;
#if MD08_HAS_TITLE_GFX
    cursor += MD08_TITLE_TILE_COUNT;
#endif
    res->ui_vram_tile = (u16)cursor;
    cursor += MD08_UI_TILE_COUNT;
    if (!resource_gate_vram_layout(&res->telemetry, (u8)(cursor <= vram_limit), (u16)cursor)) {
        return 0;
    }
    resource_telemetry_load_begin(&res->telemetry);
#if MD08_HAS_TITLE_GFX
    PAL_setPalette(PAL0, md08_title_pal, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, MD_CRAM_PALETTE_BYTES);
    resource_load_tiles_staggered(res, md08_title_tiles, res->title_vram_tile, MD08_TITLE_TILE_COUNT);
#endif
    PAL_setPalette(PAL3, md08_menu_system_pal, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, MD_CRAM_PALETTE_BYTES);
    VDP_loadTileData((const u32 *)md08_ui_tiles, res->ui_vram_tile, MD08_UI_TILE_COUNT, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(MD08_UI_TILE_COUNT * MD_VRAM_TILE_BYTES));
    return 1;
}

u8 resource_load_battle_vram(VdpResourceState *res, u8 troop_index) {
    BattleVramLayout layout;
    if (troop_index >= MD05_TROOP_COUNT) return 0;

    /* Collect unique enemy assets required by the active troop for on-demand VRAM loading. */
    u8 active_assets[MD05_MAX_ENEMIES];
    u8 active_asset_count = 0;
    u16 active_enemy_tiles = 0;
    const Md05TroopSpec *tr = &md05_troops[troop_index];
    u8 composite_available = (u8)(MD08_BATTLE_COMPOSITE_BAND_COUNT > 0
        && tr->ldb_id == MD08_BATTLE_COMPOSITE_TROOP_ID);
    for (u8 i = 0; i < tr->member_count && i < MD05_MAX_ENEMIES; i++) {
        u16 eidx = tr->members[i].enemy_index;
        if (eidx >= MD05_ENEMY_COUNT) return 0;
        u8 aidx = md08_enemy_asset_for_enemy[eidx];
        if (aidx >= MD08_ENEMY_ASSET_COUNT || aidx >= 32u) return 0;
        u8 dup = 0;
        for (u8 j = 0; j < active_asset_count; j++) {
            if (active_assets[j] == aidx) { dup = 1; break; }
        }
        if (!dup) {
            active_assets[active_asset_count++] = aidx;
            active_enemy_tiles = (u16)(active_enemy_tiles + md08_enemy_assets[aidx].tile_count);
        }
    }
    if (composite_available) {
        if (MD08_BATTLE_COMPOSITE_TILE_COUNT > (u16)(0xFFFFu - active_enemy_tiles)) return 0;
        active_enemy_tiles = (u16)(active_enemy_tiles + MD08_BATTLE_COMPOSITE_TILE_COUNT);
    }

    u16 vram_limit = (u16)(TILE_USER_MAX_INDEX + 1u);
    if (vram_limit > MD_VRAM_BATTLE_TILE_DATA_LIMIT) {
        vram_limit = MD_VRAM_BATTLE_TILE_DATA_LIMIT;
    }
    u8 fits = resource_plan_battle_vram(
        TILE_USER_INDEX,
        vram_limit,
        MD08_BG_TILE_COUNT,
        MD08_BATTLE_ACTOR_COUNT,
        active_enemy_tiles,
        MD08_UI_TILE_COUNT,
        MD08_SYSTEM2_TILE_COUNT,
        MD09_MAX_FRAME_UNIQUE_TILES,
        &layout
    );
#ifdef QA_AUTODEMO
    md09_debug_layout_end = layout.end_vram_tile;
    md09_debug_layout_limit = layout.max_user_tile_end;
    md09_debug_layout_fits = fits;
#endif
    /* Fail-closed: abort before any CRAM/VRAM transfer if layout exceeds safe user tile space. */
    if (!resource_gate_vram_layout(&res->telemetry, fits, layout.end_vram_tile)) {
        return 0;
    }

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        res->battle_hero_vram_tile[i] = layout.battle_hero_vram_tile[i];
        res->last_battle_pose[i] = 255;
    }
    res->battle_enemy_vram_tile = layout.battle_enemy_vram_tile;
    res->battle_composite_vram_tile = 0u;
    memset(res->battle_enemy_asset_vram_tile, 0, sizeof(res->battle_enemy_asset_vram_tile));
    res->md09_animation_vram_tile = layout.md09_vram_tile;
    res->md09_animation_vram_capacity = layout.md09_vram_capacity;
    res->md09_rendered_animation_id = 0xFFFFu;
    res->md09_rendered_frame_offset = 0xFFFFu;
    res->md09_playing_animation_id = 0xFFFFu;
    res->md09_animation_elapsed_tick = 0;
    res->md09_frame_rendered = 0;
    res->md09_animation_finished = 0;
    res->ui_vram_tile = layout.ui_vram_tile;
    res->system2_vram_tile = layout.system2_vram_tile;
    res->loaded_battle_face_actor = 0xFFu;
    res->battle_face_vram_tile = 0u;
#if MD08_HAS_BATTLE_FACES
    if ((u32)layout.end_vram_tile + 36u <= (u32)vram_limit) {
        res->battle_face_vram_tile = layout.end_vram_tile;
        resource_telemetry_set_vram_usage(
            &res->telemetry,
            (u16)(layout.end_vram_tile + 36u),
            vram_limit
        );
    }
#endif

    resource_telemetry_load_begin(&res->telemetry);
    PAL_setPalette(PAL0, md08_battle_pal0, DMA);
    PAL_setPalette(PAL1, md08_battle_pal1, DMA);
    PAL_setPalette(PAL2, md08_battle_pal2, DMA);
    PAL_setPalette(PAL3, md08_system_palette, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(4u * MD_CRAM_PALETTE_BYTES));

    resource_load_tiles_staggered(res, md08_bg_tiles, layout.bg_vram_tile, MD08_BG_TILE_COUNT);
    u16 enemy_vram_cursor = res->battle_enemy_vram_tile;
    for (u8 j = 0; j < active_asset_count; j++) {
        u8 aidx = active_assets[j];
        const Md08EnemyAssetSpec *asset = &md08_enemy_assets[aidx];
        res->battle_enemy_asset_vram_tile[aidx] = enemy_vram_cursor;
        resource_load_tiles_staggered(
            res,
            md08_enemy_tiles + asset->first_tile,
            enemy_vram_cursor,
            asset->tile_count
        );
        enemy_vram_cursor = (u16)(enemy_vram_cursor + asset->tile_count);
    }
    if (composite_available) {
        res->battle_composite_vram_tile = enemy_vram_cursor;
        resource_load_tiles_staggered(
            res,
            md08_battle_composite_tiles,
            enemy_vram_cursor,
            MD08_BATTLE_COMPOSITE_TILE_COUNT
        );
        enemy_vram_cursor = (u16)(enemy_vram_cursor + MD08_BATTLE_COMPOSITE_TILE_COUNT);
    }
    resource_load_tiles_staggered(res, md08_ui_tiles, res->ui_vram_tile, MD08_UI_TILE_COUNT);
    resource_load_tiles_staggered(res, md08_system2_tiles, res->system2_vram_tile, MD08_SYSTEM2_TILE_COUNT);
    return 1;
}

u8 resource_ensure_battle_face_vram(VdpResourceState *res, u8 actor_asset_idx) {
#if MD08_HAS_BATTLE_FACES
    if (!res || res->battle_face_vram_tile == 0u || actor_asset_idx >= MD08_BATTLE_ACTOR_COUNT) {
        return 0;
    }
    if (!md08_battle_actor_has_face[actor_asset_idx]) return 0;
    if (res->loaded_battle_face_actor == actor_asset_idx) return 1;
    VDP_loadTileData(
        (const u32 *)md08_battle_face_tiles[actor_asset_idx],
        res->battle_face_vram_tile,
        36u,
        DMA
    );
    resource_telemetry_record_dma(&res->telemetry, (u16)(36u * MD_VRAM_TILE_BYTES));
    res->loaded_battle_face_actor = actor_asset_idx;
    return 1;
#else
    (void)res;
    (void)actor_asset_idx;
    return 0;
#endif
}
#endif
