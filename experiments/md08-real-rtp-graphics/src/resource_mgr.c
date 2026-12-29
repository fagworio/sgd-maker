#include "resource_mgr.h"
#include <string.h>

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

u8 resource_load_battle_vram(VdpResourceState *res) {
    BattleVramLayout layout;
    u16 vram_limit = (u16)(TILE_USER_MAX_INDEX + 1u);
    u8 fits = resource_plan_battle_vram(
        TILE_USER_INDEX,
        vram_limit,
        MD08_BG_TILE_COUNT,
        MD05_MAX_PARTY,
        MD08_ENEMY_TILE_COUNT,
        MD08_UI_TILE_COUNT,
        MD08_SYSTEM2_TILE_COUNT,
        &layout
    );
    /* Fail-closed: abort before any CRAM/VRAM transfer if layout exceeds safe user tile space. */
    if (!resource_gate_vram_layout(&res->telemetry, fits, layout.end_vram_tile)) {
        return 0;
    }

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        res->battle_hero_vram_tile[i] = layout.battle_hero_vram_tile[i];
        res->last_battle_pose[i] = 255;
    }
    res->battle_enemy_vram_tile = layout.battle_enemy_vram_tile;
    res->ui_vram_tile = layout.ui_vram_tile;
    res->system2_vram_tile = layout.system2_vram_tile;

    resource_telemetry_load_begin(&res->telemetry);
    PAL_setPalette(PAL0, md08_battle_pal0, DMA);
    PAL_setPalette(PAL1, md08_battle_pal1, DMA);
    PAL_setPalette(PAL2, md08_battle_pal2, DMA);
    PAL_setPalette(PAL3, md08_system_palette, DMA);
    resource_telemetry_record_load_dma(&res->telemetry, (u16)(4u * MD_CRAM_PALETTE_BYTES));

    resource_load_tiles_staggered(res, md08_bg_tiles, layout.bg_vram_tile, MD08_BG_TILE_COUNT);
    resource_load_tiles_staggered(res, md08_enemy_tiles, res->battle_enemy_vram_tile, MD08_ENEMY_TILE_COUNT);
    resource_load_tiles_staggered(res, md08_ui_tiles, res->ui_vram_tile, MD08_UI_TILE_COUNT);
    resource_load_tiles_staggered(res, md08_system2_tiles, res->system2_vram_tile, MD08_SYSTEM2_TILE_COUNT);
    return 1;
}
#endif
