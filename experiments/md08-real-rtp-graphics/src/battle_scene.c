#include "battle_scene.h"
#include "audio_mgr.h"
#include "battle_layout.h"
#include "resource_mgr.h"
#include "ui_renderer.h"
#include <string.h>

#if !defined(MD08_RUNTIME_HOST_TEST) && defined(QA_OVERLAY)
static u8 md09_qa_plane_error;
static u16 md09_qa_plane_error_cell;
static u8 md09_qa_plane_error_palette;
static u8 md09_qa_plane_error_old_palette;
#endif

#ifdef QA_OVERLAY
static u8 md09_qa_failure_scanline_sprites;
static u16 md09_qa_failure_scanline_pixels;
static u8 md09_qa_failure_scanline_y;
static u8 md09_qa_failure_scanline_base;
static u8 md09_qa_failure_scanline_effect;
static u16 md09_qa_failure_scanline_base_pixels;
static u16 md09_qa_failure_scanline_effect_pixels;
static u8 md09_qa_base_sprite_count;
static char md09_qa_failure_widths[32];

static u8 md09_qa_append_text(char *out, u8 at, u8 capacity, const char *text) {
    if (!out || capacity == 0u) return 0u;
    if (at >= capacity) at = (u8)(capacity - 1u);
    while (*text && (u16)at + 1u < capacity) out[at++] = *text++;
    out[at] = '\0';
    return at;
}

static u8 md09_qa_append_u16(char *out, u8 at, u8 capacity, u16 value) {
    char digits[5];
    u8 count = 0u;
    do {
        digits[count++] = (char)('0' + (value % 10u));
        value = (u16)(value / 10u);
    } while (value != 0u && count < sizeof(digits));
    if (!out || capacity == 0u) return 0u;
    if (at >= capacity) at = (u8)(capacity - 1u);
    while (count > 0u && (u16)at + 1u < capacity) out[at++] = digits[--count];
    out[at] = '\0';
    return at;
}
#endif

u8 battle_scene_resolve_troop_index(
    u16 req_troop_ldb_id,
    const Md05TroopSpec *troops,
    u8 troop_count,
    u8 *out_index
) {
    if (!troops || !out_index || troop_count == 0u) return 0;
    if (req_troop_ldb_id == 0u) {
        *out_index = 0u;
        return 1;
    }
    for (u8 t = 0; t < troop_count; t++) {
        if (troops[t].ldb_id == req_troop_ldb_id) {
            *out_index = t;
            return 1;
        }
    }
    return 0;
}

u8 battle_scene_md09_static_composite_eligible(
    const BattleContext *battle,
    u16 troop_ldb_id,
    u16 compiled_troop_ldb_id,
    u8 composite_available,
    u8 live_enemy_count,
    u8 troop_member_count
) {
    if (!battle || !composite_available || troop_ldb_id == 0u
        || troop_ldb_id != compiled_troop_ldb_id
        || troop_member_count == 0u || troop_member_count > MD05_MAX_ENEMIES
        || live_enemy_count != troop_member_count) return 0u;
    for (u8 i = 0u; i < troop_member_count; i++) {
        if (!battle->enemies[i].active || battle->enemies[i].dead) return 0u;
    }
    if (battle->state == BATTLE_EXECUTE_ACTION
        && battle->active_slot >= MD05_MAX_PARTY
        && battle->chosen_action == ACT_ATTACK
        && battle->timer_frames > 30u) return 0u;
    return 1u;
}

u8 battle_scene_md09_transparency_visible(u8 transparency, u8 vblank_tick, u8 cell_idx) {
    if (transparency == 0u) return 1;
    if (transparency >= 100u) return 0;
    /* Combine lower 4 bits (cell index) and upper 4 bits (target instance) so distinct instances
     * at the same cell index do not collapse onto identical temporal phases. */
    u8 phase = (u8)((vblank_tick + (cell_idx & 0x0Fu) + (cell_idx >> 4)) & 3u);
    if (transparency <= 33u) return (u8)(phase != 0u);  /* ~75% visible (3 of 4 VBlanks) */
    if (transparency <= 66u) return (u8)((phase & 1u) != 0u); /* 50% visible (2 of 4 VBlanks) */
    return (u8)(phase == 0u); /* ~25% visible (1 of 4 VBlanks) */
}

static u8 battle_scene_md09_tile_pixel(const u8 *tile, u8 x, u8 y) {
    u8 packed = tile[(u16)y * 4u + (x >> 1)];
    return (u8)((x & 1u) ? (packed & 0x0Fu) : (packed >> 4));
}

static u8 battle_scene_md09_set_tile_pixel(u8 *tile, u8 x, u8 y, u8 color) {
    u16 offset = (u16)y * 4u + (x >> 1);
    u8 packed = tile[offset];
    u8 old_color = (u8)((x & 1u) ? (packed & 0x0Fu) : (packed >> 4));
    if (old_color != 0u) return old_color;
    if (x & 1u) tile[offset] = (u8)((packed & 0xF0u) | color);
    else tile[offset] = (u8)((packed & 0x0Fu) | (u8)(color << 4));
    return 0u;
}

#define MD09_PLANE_TILE_INDEX_MASK 0x03FFu
#define MD09_PLANE_TILE_PALETTE_SHIFT 10u
#define MD09_PLANE_TILE_VALID 0x1000u

static u16 battle_scene_md09_plane_ref(u16 tile_index, u8 palette_index) {
    return (u16)(MD09_PLANE_TILE_VALID
        | ((u16)palette_index << MD09_PLANE_TILE_PALETTE_SHIFT)
        | (tile_index + 1u));
}

static u8 battle_scene_md09_plane_ref_read(
    u16 ref,
    u16 *tile_index,
    u8 *palette_index
) {
    if ((ref & MD09_PLANE_TILE_VALID) == 0u) return 0u;
    u16 encoded_index = (u16)(ref & MD09_PLANE_TILE_INDEX_MASK);
    if (encoded_index == 0u || !tile_index || !palette_index) return 0u;
    *tile_index = (u16)(encoded_index - 1u);
    *palette_index = (u8)((ref >> MD09_PLANE_TILE_PALETTE_SHIFT) & 3u);
    return 1u;
}

static void battle_scene_md09_reset_active_cells(Md09CompositePlane *plane) {
    for (u16 active = 0u; active < plane->active_cell_count; active++) {
        u16 cell = plane->active_cells[active];
        memset(plane->cell_tiles[cell], 0, sizeof(plane->cell_tiles[cell]));
    }
    plane->active_cell_count = 0u;
}

u8 battle_scene_md09_composite_plane_begin(
    Md09CompositePlane *plane,
    u8 *tile_pixels,
    u16 capacity
) {
    if (!plane || !tile_pixels || capacity == 0u || capacity > MD09_COMPOSITE_PLANE_MAX_TILES) return 0;
    plane->capacity = capacity;
    plane->tile_count = 0u;
    plane->active_cell_count = 0u;
    memset(plane->palette_tile_counts, 0, sizeof(plane->palette_tile_counts));
    plane->tile_pixels = tile_pixels;
    memset(plane->cell_tiles, 0, sizeof(plane->cell_tiles));
    return 1;
}

u8 battle_scene_md09_composite_plane_begin_sparse(
    Md09CompositePlane *plane,
    u8 *tile_pixels,
    u16 capacity
) {
    if (!plane || !tile_pixels || capacity == 0u || capacity > MD09_COMPOSITE_PLANE_MAX_TILES) return 0;
    battle_scene_md09_reset_active_cells(plane);
    plane->capacity = capacity;
    plane->tile_count = 0u;
    memset(plane->palette_tile_counts, 0, sizeof(plane->palette_tile_counts));
    plane->tile_pixels = tile_pixels;
    return 1;
}

u8 battle_scene_md09_composite_plane_compact(Md09CompositePlane *plane) {
    /* Each slot packs a 6-bit generation and a 10-bit candidate+1 index. */
    static u16 hash_slots[1024];
    static u16 remap[MD09_COMPOSITE_PLANE_MAX_TILES];
    static u8 hash_generation;
    if (!plane || !plane->tile_pixels || plane->capacity == 0u
        || plane->capacity > MD09_COMPOSITE_PLANE_MAX_TILES
        || plane->tile_count > plane->capacity) return 0u;

    hash_generation = (u8)((hash_generation + 1u) & 0x3Fu);
    if (hash_generation == 0u) {
        /* Clear once per 63 compactions so stale generation tags cannot alias. */
        memset(hash_slots, 0, sizeof(hash_slots));
        hash_generation = 1u;
    }
    u16 unique_count = 0u;
    for (u16 source = 0u; source < plane->tile_count; source++) {
        const u8 *source_pixels = &plane->tile_pixels[(u32)source * MD_VRAM_TILE_BYTES];
        u16 hash = 0x811Cu;
        for (u8 byte = 0u; byte < MD_VRAM_TILE_BYTES; byte++) {
            hash = (u16)((hash ^ source_pixels[byte]) * 0x0193u);
        }
        u16 slot = (u16)(hash & 0x03FFu);
        u16 match = 0xFFFFu;
        for (u16 probes = 0u; probes < 1024u; probes++) {
            u16 encoded = hash_slots[slot];
            if ((encoded >> 10) != hash_generation) break;
            u16 encoded_candidate = (u16)(encoded & 0x03FFu);
            if (encoded_candidate == 0u) break;
            u16 candidate = (u16)(encoded_candidate - 1u);
            const u8 *candidate_pixels = &plane->tile_pixels[(u32)candidate * MD_VRAM_TILE_BYTES];
            u8 equal = 1u;
            for (u8 byte = 0u; byte < MD_VRAM_TILE_BYTES; byte++) {
                if (source_pixels[byte] != candidate_pixels[byte]) {
                    equal = 0u;
                    break;
                }
            }
            if (equal) {
                match = candidate;
                break;
            }
            slot = (u16)((slot + 1u) & 0x03FFu);
        }
        if (match == 0xFFFFu) {
            match = unique_count;
            u16 encoded = hash_slots[slot];
            if ((encoded >> 10) == hash_generation && (encoded & 0x03FFu) != 0u) return 0u;
            if (match != source) {
                u8 *destination_pixels =
                    &plane->tile_pixels[(u32)match * MD_VRAM_TILE_BYTES];
                for (u8 byte = 0u; byte < MD_VRAM_TILE_BYTES; byte++) {
                    destination_pixels[byte] = source_pixels[byte];
                }
            }
            hash_slots[slot] = (u16)(((u16)hash_generation << 10) | (match + 1u));
            unique_count++;
        }
        remap[source] = match;
    }

    for (u16 active = 0u; active < plane->active_cell_count; active++) {
        u16 cell = plane->active_cells[active];
        for (u8 slot = 0u; slot < 2u; slot++) {
            u16 source;
            u8 palette;
            if (battle_scene_md09_plane_ref_read(
                    plane->cell_tiles[cell][slot], &source, &palette)) {
                if (source >= plane->tile_count) return 0u;
                plane->cell_tiles[cell][slot] = battle_scene_md09_plane_ref(remap[source], palette);
            }
        }
    }
    plane->tile_count = unique_count;
    return 1u;
}

u8 battle_scene_md09_composite_plane_add_tile(
    Md09CompositePlane *plane,
    s16 x,
    s16 y,
    const u8 *source_pixels,
    u8 palette_index,
    u8 flip_flags,
    u8 visible
) {
    if (!plane || !source_pixels || palette_index > 3u || flip_flags > 3u
        || plane->capacity == 0u || plane->capacity > MD09_COMPOSITE_PLANE_MAX_TILES) return 0;
    if (!visible) return 1;

    /* An aligned tile on an untouched cell can be placed as one packed tile.
     * Materialize flips before insertion instead of checking ownership per pixel. */
    if (x >= 0 && y >= 0
        && x + 8 <= (s16)MD_VIEW_W_PX && y + 8 <= (s16)MD_BATTLE_FIELD_H_PX
        && (((u16)x | (u16)y) & 7u) == 0u) {
        u8 has_opaque_pixel = 0u;
        for (u8 byte = 0u; byte < MD_VRAM_TILE_BYTES; byte++) {
            if (source_pixels[byte] != 0u) {
                has_opaque_pixel = 1u;
                break;
            }
        }
        if (!has_opaque_pixel) return 1u;

        u16 cell = (u16)(((u16)y >> 3) * MD09_COMPOSITE_PLANE_W_TILES + ((u16)x >> 3));
        if (plane->cell_tiles[cell][0] == 0u && plane->cell_tiles[cell][1] == 0u) {
            if (plane->tile_count >= plane->capacity
                || plane->active_cell_count >= MD09_COMPOSITE_PLANE_CELLS) return 0u;
            u16 tile_index = plane->tile_count++;
            plane->active_cells[plane->active_cell_count++] = cell;
            plane->cell_tiles[cell][0] = battle_scene_md09_plane_ref(tile_index, palette_index);
            plane->palette_tile_counts[palette_index]++;
            u8 *destination_pixels =
                &plane->tile_pixels[(u32)tile_index * MD_VRAM_TILE_BYTES];
            if (flip_flags == 0u) {
                memcpy(destination_pixels, source_pixels, MD_VRAM_TILE_BYTES);
            } else if (!resource_md09_transform_tile_4bpp(
                    source_pixels, flip_flags, destination_pixels)) {
                return 0u;
            }
            return 1u;
        }
    }

    const s16 view_width = (s16)MD_VIEW_W_PX;
    const s16 field_height = (s16)MD_BATTLE_FIELD_H_PX;
    if (x <= -8 || x >= view_width || y <= -8 || y >= field_height) return 1u;

    u8 sx_begin = 0u;
    u8 sx_end = 8u;
    u8 sy_begin = 0u;
    u8 sy_end = 8u;
    if (x < 0) sx_begin = (u8)-x;
    else if ((s16)(x + 8) > view_width) sx_end = (u8)(view_width - x);
    if (y < 0) sy_begin = (u8)-y;
    else if ((s16)(y + 8) > field_height) sy_end = (u8)(field_height - y);

    for (u8 sy = sy_begin; sy < sy_end; sy++) {
        u16 dst_y = (u16)(y + sy);
        for (u8 sx = sx_begin; sx < sx_end; sx++) {
            u8 src_x = (flip_flags & 1u) ? (u8)(7u - sx) : sx;
            u8 src_y = (flip_flags & 2u) ? (u8)(7u - sy) : sy;
            u8 color = battle_scene_md09_tile_pixel(source_pixels, src_x, src_y);
            if (color == 0u) continue;
            u16 dst_x = (u16)(x + sx);

            u16 cell = (u16)((dst_y >> 3) * MD09_COMPOSITE_PLANE_W_TILES + (dst_x >> 3));
            u8 owned = 0u;
            u8 slot = 0xFFu;
            for (u8 owner_slot = 0u; owner_slot < 2u; owner_slot++) {
                u16 owner_tile;
                u8 owner_palette;
                if (!battle_scene_md09_plane_ref_read(
                        plane->cell_tiles[cell][owner_slot], &owner_tile, &owner_palette)) {
                    if (slot == 0xFFu) slot = owner_slot;
                    continue;
                }
                if (owner_palette == palette_index) slot = owner_slot;
                const u8 *owner_pixels = &plane->tile_pixels[(u32)owner_tile * MD_VRAM_TILE_BYTES];
                if (battle_scene_md09_tile_pixel(owner_pixels, (u8)(dst_x & 7), (u8)(dst_y & 7)) != 0u) {
                    owned = 1u;
                    break;
                }
            }
            if (owned) continue; /* First SAT entry owns opaque pixels, independent of palette. */

            u16 tile_index = 0u;
            u8 existing_palette = 0u;
            if (slot == 0xFFu) {
#if !defined(MD08_RUNTIME_HOST_TEST) && defined(QA_PIXEL_PLANE) && defined(QA_OVERLAY)
                md09_qa_plane_error = 8u; /* More than two visible palettes in one screen cell. */
                md09_qa_plane_error_cell = cell;
                md09_qa_plane_error_palette = palette_index;
#endif
                return 0u;
            }
            u8 slot_has_tile = battle_scene_md09_plane_ref_read(
                plane->cell_tiles[cell][slot], &tile_index, &existing_palette);
            (void)existing_palette;
            if (!slot_has_tile) {
                if (plane->tile_count >= plane->capacity) {
#if !defined(MD08_RUNTIME_HOST_TEST) && defined(QA_PIXEL_PLANE) && defined(QA_OVERLAY)
                    md09_qa_plane_error = 1u;
                    md09_qa_plane_error_cell = cell;
#endif
                    return 0;
                }
                if (plane->cell_tiles[cell][0] == 0u && plane->cell_tiles[cell][1] == 0u) {
                    if (plane->active_cell_count >= MD09_COMPOSITE_PLANE_CELLS) return 0u;
                    plane->active_cells[plane->active_cell_count++] = cell;
                }
                tile_index = plane->tile_count++;
                plane->cell_tiles[cell][slot] = battle_scene_md09_plane_ref(tile_index, palette_index);
                plane->palette_tile_counts[palette_index]++;
                memset(
                    &plane->tile_pixels[(u32)tile_index * MD_VRAM_TILE_BYTES],
                    0,
                    MD_VRAM_TILE_BYTES);
            }
            u8 local_x = (u8)(dst_x & 7);
            u8 local_y = (u8)(dst_y & 7);
            u8 *destination_tile = &plane->tile_pixels[(u32)tile_index * MD_VRAM_TILE_BYTES];
            (void)battle_scene_md09_set_tile_pixel(
                destination_tile, local_x, local_y, color);
        }
    }
    return 1;
}

u8 battle_scene_select_hero_pose(const BattleContext *battle, u8 party_slot) {
    u8 desired_pose = (u8)(battle->state == BATTLE_VICTORY ? 3 : 0);
    if (battle->state == BATTLE_EXECUTE_ACTION && battle->active_slot == party_slot) {
        if (battle->chosen_action == ACT_SKILL) {
            desired_pose = (battle->timer_frames > 12) ? 2 : 0;
        } else if (battle->chosen_action == ACT_ATTACK) {
            if (battle->timer_frames > 33) desired_pose = 1;
            else if (battle->timer_frames > 18) desired_pose = 2;
        }
    }
    return desired_pose;
}

u8 battle_scene_requested_animation(const BattleContext *battle, u16 *animation_id) {
    if (!battle || !animation_id
        || battle->state != BATTLE_EXECUTE_ACTION
        || battle->chosen_action != ACT_SKILL
        || battle->chosen_skill_idx >= MD05_SKILL_COUNT) return 0;
    const Md05SkillSpec *skill = &md05_skills[battle->chosen_skill_idx];
    if (!skill->has_animation_id) return 0;
    *animation_id = skill->animation_id;
    return 1;
}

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
) {
    if (skill_scope > SKILL_SCOPE_ALL_ALLIES || target_capacity == 0u
        || !targets_party || !target_count || !target_slots) return 0;
    u8 party = (u8)(skill_scope == SKILL_SCOPE_SELF
        || skill_scope == SKILL_SCOPE_ONE_ALLY || skill_scope == SKILL_SCOPE_ALL_ALLIES);
    u8 all = (u8)(skill_scope == SKILL_SCOPE_ALL_ENEMIES || skill_scope == SKILL_SCOPE_ALL_ALLIES);
    u8 active_mask = party ? party_active_mask : enemy_active_mask;
    u8 max_slots = party ? MD05_MAX_PARTY : MD05_MAX_ENEMIES;
    u8 count = 0;
    if (skill_scope == SKILL_SCOPE_SELF) {
        if (active_slot >= max_slots || (active_mask & (u8)(1u << active_slot)) == 0u) return 0;
        target_slots[count++] = active_slot;
    } else if (all) {
        for (u8 slot = 0; slot < max_slots; slot++) {
            if ((active_mask & (u8)(1u << slot)) != 0u) {
                if (count >= target_capacity) return 0;
                target_slots[count++] = slot;
            }
        }
        if (count == 0u) return 0;
    } else {
        if (target_cursor >= max_slots || target_capacity == 0u
            || (active_mask & (u8)(1u << target_cursor)) == 0u) return 0;
        target_slots[count++] = target_cursor;
    }
    *targets_party = party;
    *target_count = count;
    return 1;
}

u8 battle_scene_md09_anchor(
    s16 scope,
    s16 position,
    s16 target_x,
    s16 target_y,
    s16 target_width,
    s16 target_height,
    s16 *anchor_x,
    s16 *anchor_y
) {
    if (!anchor_x || !anchor_y || position < 0 || position > 2) return 0;
    s16 x;
    s16 y;
    if (scope == 1) {
        x = (s16)(MD_VIEW_W_PX / 2);
        y = (s16)((MD_BATTLE_FIELD_H_PX * position) / 2);
    } else if (scope == 0 && target_width > 0 && target_height > 0) {
        x = (s16)(target_x + target_width / 2);
        y = position == 0
            ? target_y
            : position == 1
                ? (s16)(target_y + target_height / 2)
                : (s16)(target_y + target_height);
    } else {
        return 0;
    }
    *anchor_x = x;
    *anchor_y = y;
    return 1;
}

u16 battle_scene_animation_action_ticks(u16 current_ticks, u16 animation_duration_ticks) {
    return current_ticks < animation_duration_ticks ? animation_duration_ticks : current_ticks;
}

u8 battle_scene_md09_flash_power(u16 age_ticks, u8 authored_power) {
    if (age_ticks > 10u || authored_power == 0u) return 0;
    u16 factor = (u16)(7u - ((age_ticks + 1u) / 2u));
    u16 power = (u16)((factor * authored_power) / 6u);
    return (u8)(power > 31u ? 31u : power);
}

u8 battle_scene_md09_timing_due(u16 authored_frame, u16 elapsed_tick) {
    return (u8)(authored_frame != 0u && (u16)(authored_frame - 1u) == elapsed_tick);
}

u8 battle_scene_md09_queue_sprite_tile(
    Md09SpriteTile *placements,
    u8 *placement_count,
    u8 capacity,
    const Md09SpriteTile *placement
) {
    if (!placements || !placement_count || !placement || capacity > MD09_SPRITE_TILE_LIMIT
        || *placement_count > capacity || placement->palette_index > 3u
        || placement->flip_flags > 3u || placement->width_tiles == 0u
        || placement->width_tiles > 4u || placement->height_tiles == 0u
        || placement->height_tiles > 4u) return 0;
    if (*placement_count >= capacity) return 0;
    placements[*placement_count] = *placement;
    (*placement_count)++;
    return 1;
}

u8 battle_scene_md09_sprite_budget_fits(u8 battle_sprite_count, u8 animation_sprite_count) {
    return (u8)(battle_sprite_count <= MD09_SPRITE_TILE_LIMIT
        && animation_sprite_count <= MD09_SPRITE_TILE_LIMIT
        && (u16)battle_sprite_count + animation_sprite_count <= MD09_SPRITE_TILE_LIMIT);
}

u8 battle_scene_md09_coalesce_sprites(Md09SpriteTile *placements, u8 count) {
    if (!placements || count <= 1u) return count;
    u8 out_count = 0;
    for (u8 i = 0; i < count; i++) {
        const Md09SpriteTile *cur = &placements[i];
        u8 merged = 0;
        /* Only merge non-vflipped 1-column strips whose VRAM tiles are contiguous column-major. */
        if (cur->width_tiles == 1u && cur->height_tiles == 1u && (cur->flip_flags & 2u) == 0u) {
            for (u8 j = 0; j < out_count; j++) {
                Md09SpriteTile *dst = &placements[j];
                if (dst->width_tiles == 1u && dst->height_tiles < 4u
                    && dst->x == cur->x
                    && dst->y + (s16)dst->height_tiles * 8 == cur->y
                    && dst->palette_index == cur->palette_index
                    && dst->flip_flags == cur->flip_flags
                    && dst->priority == cur->priority
                    && dst->transparency == cur->transparency
                    && dst->cell_phase == cur->cell_phase
                    && (u16)(dst->vram_tile + dst->height_tiles) == cur->vram_tile) {
                    dst->height_tiles++;
                    merged = 1;
                    break;
                }
            }
        }
        if (!merged) {
            placements[out_count++] = *cur;
        }
    }
    return out_count;
}

u8 battle_scene_md09_global_scanline_budget_fits(
    const Md09SpriteTile *all_sprites,
    u8 count,
    u8 max_per_scanline,
    u16 max_pixels_per_scanline
) {
    if (!all_sprites || count == 0u) return 1;
    for (u8 i = 0; i < count; i++) {
        s16 y0 = all_sprites[i].y;
        s16 y1 = (s16)(y0 + (s16)all_sprites[i].height_tiles * 8);
        if (y1 <= 0 || y0 >= 224) continue;
        if (y0 < 0) y0 = 0;
        u8 overlap = 0;
        u16 pixels = 0;
        for (u8 j = 0; j < count; j++) {
            s16 oy0 = all_sprites[j].y;
            s16 oy1 = (s16)(oy0 + (s16)all_sprites[j].height_tiles * 8);
            if (oy0 <= y0 && oy1 > y0) {
                overlap++;
                pixels = (u16)(pixels + (u16)all_sprites[j].width_tiles * 8u);
                if (overlap > max_per_scanline || pixels > max_pixels_per_scanline) {
#ifdef QA_OVERLAY
                    md09_qa_failure_scanline_sprites = overlap;
                    md09_qa_failure_scanline_pixels = pixels;
                    md09_qa_failure_scanline_y = (u8)y0;
                    md09_qa_failure_scanline_base = 0;
                    md09_qa_failure_scanline_effect = 0;
                    md09_qa_failure_scanline_base_pixels = 0;
                    md09_qa_failure_scanline_effect_pixels = 0;
                    u8 width_cursor = 0;
                    md09_qa_failure_widths[width_cursor++] = 'B';
                    for (u8 k = 0; k < count; k++) {
                        s16 ky0 = all_sprites[k].y;
                        s16 ky1 = (s16)(ky0 + (s16)all_sprites[k].height_tiles * 8);
                        if (ky0 <= y0 && ky1 > y0) {
                            if (k == md09_qa_base_sprite_count
                                && width_cursor < (u8)(sizeof(md09_qa_failure_widths) - 1u)) {
                                md09_qa_failure_widths[width_cursor++] = 'E';
                            }
                            if (width_cursor < (u8)(sizeof(md09_qa_failure_widths) - 1u)) {
                                md09_qa_failure_widths[width_cursor++] = (char)(
                                    '0' + all_sprites[k].width_tiles);
                            }
                            if (k < md09_qa_base_sprite_count) {
                                md09_qa_failure_scanline_base++;
                                md09_qa_failure_scanline_base_pixels = (u16)(
                                    md09_qa_failure_scanline_base_pixels
                                    + (u16)all_sprites[k].width_tiles * 8u);
                            } else {
                                md09_qa_failure_scanline_effect++;
                                md09_qa_failure_scanline_effect_pixels = (u16)(
                                    md09_qa_failure_scanline_effect_pixels
                                    + (u16)all_sprites[k].width_tiles * 8u);
                            }
                        }
                    }
                    md09_qa_failure_widths[width_cursor] = '\0';
#endif
                    return 0;
                }
            }
        }
    }
    return 1;
}

u8 battle_scene_md09_scanline_budget_fits(
    const Md09SpriteTile *placements,
    u8 count,
    u8 max_per_scanline
) {
    return battle_scene_md09_global_scanline_budget_fits(
        placements, count, max_per_scanline, MD09_SPRITE_PIXELS_PER_SCANLINE_LIMIT);
}

u8 battle_scene_validate_composition_budget(
    const Md09SpriteTile *vdp_list,
    u8 vdp_count,
    u8 queue_overflow,
    u8 *out_error
) {
    if (queue_overflow || vdp_count > MD09_SPRITE_TILE_LIMIT) {
        if (out_error) *out_error = MD09_ERR_SAT_BUDGET;
        return 0;
    }
    if (!battle_scene_md09_global_scanline_budget_fits(
            vdp_list, vdp_count, MD09_SPRITES_PER_SCANLINE_LIMIT,
            MD09_SPRITE_PIXELS_PER_SCANLINE_LIMIT)) {
        if (out_error) *out_error = MD09_ERR_SCANLINE;
        return 0;
    }
    if (out_error) *out_error = MD09_ERR_NONE;
    return 1;
}

u8 battle_scene_finalize_vdp_composition(
    const Md09SpriteTile *vdp_list,
    u8 vdp_count,
    u8 queue_overflow,
    u8 *out_emit_count,
    u8 *out_error
) {
    u8 err = MD09_ERR_NONE;
    if (!battle_scene_validate_composition_budget(vdp_list, vdp_count, queue_overflow, &err)) {
        if (out_emit_count) *out_emit_count = 0u;
        if (out_error) *out_error = err;
        return 0;
    }
    if (out_emit_count) *out_emit_count = vdp_count;
    if (out_error) *out_error = MD09_ERR_NONE;
    return 1;
}

s16 battle_scene_md09_shake_step(u8 ticks_left, s16 current_position) {
    static const s8 positions[32] = {
        0, -4, -6, -6, -2, 2, 5, 6, 4, 0, -3, -6, -6, -3, 1, 5,
        7, 5, 1, -3, -6, -6, -3, 0, 4, 6, 5, 2, -2, -6, -6, -4
    };
    if (ticks_left == 0u || ticks_left > 31u) return 0;
    s16 next = positions[ticks_left];
    if (next > current_position + 5) next = (s16)(current_position + 5);
    if (next < current_position - 5) next = (s16)(current_position - 5);
    return next;
}

static u8 battle_scene_md09_blend_channel(u8 base, u8 flash, u8 power) {
    if (base > 7u) base = 7u;
    if (flash > 31u) flash = 31u;
    if (power > 31u) power = 31u;
    u16 flash_3bit = (u16)(((u16)flash * 7u + 15u) / 31u);
    return (u8)(((u16)base * (31u - power) + flash_3bit * power + 15u) / 31u);
}

u16 battle_scene_md09_flash_color(
    u16 base_bgr9,
    u8 flash_red,
    u8 flash_green,
    u8 flash_blue,
    u8 power
) {
    u8 red = battle_scene_md09_blend_channel((u8)((base_bgr9 >> 1) & 7u), flash_red, power);
    u8 green = battle_scene_md09_blend_channel((u8)((base_bgr9 >> 5) & 7u), flash_green, power);
    u8 blue = battle_scene_md09_blend_channel((u8)((base_bgr9 >> 9) & 7u), flash_blue, power);
    return (u16)(((u16)blue << 9) | ((u16)green << 5) | ((u16)red << 1));
}

void battle_scene_md09_flash_palettes(
    const u16 *const base_palettes[4],
    u8 palette_mask,
    u8 red,
    u8 green,
    u8 blue,
    u8 power,
    u16 out_palettes[4][16]
) {
    if (!base_palettes || !out_palettes) return;
    for (u8 palette = 0u; palette < 4u; palette++) {
        for (u8 color = 0u; color < 16u; color++) {
            out_palettes[palette][color] = base_palettes[palette][color];
            if (color != 0u && (palette_mask & (u8)(1u << palette)) != 0u) {
                out_palettes[palette][color] = battle_scene_md09_flash_color(
                    base_palettes[palette][color], red, green, blue, power);
            }
        }
    }
}

#if !defined(MD08_RUNTIME_HOST_TEST)
static Md09SpriteTile md09_animation_sprite_tiles[MD09_SPRITE_TILE_LIMIT];
static u8 md09_animation_sprite_count;
#if defined(QA_PIXEL_PLANE)
static Md09CompositePlane md09_animation_plane;
#endif
#if defined(QA_PIXEL_PLANE)
static u8 battle_scene_queue_animation_sprite(RuntimeState *rt, const Md09SpriteTile *placement);
#endif
#ifdef QA_OVERLAY
static u8 md09_qa_effect_sprite_count;
static u8 md09_qa_composed_sprite_count;
static u16 md09_qa_plane_tile_count;
#endif

#if defined(QA_PIXEL_PLANE)
static void battle_scene_md09_clear_composite_plane(void) {
    for (u16 active = 0u; active < md09_animation_plane.active_cell_count; active++) {
        u16 cell = md09_animation_plane.active_cells[active];
        VDP_setTileMapXY(BG_A, 0u,
            (u8)(cell % MD09_COMPOSITE_PLANE_W_TILES),
            (u8)(cell / MD09_COMPOSITE_PLANE_W_TILES));
    }
    battle_scene_md09_reset_active_cells(&md09_animation_plane);
    md09_animation_plane.tile_count = 0u;
#ifdef QA_OVERLAY
    md09_qa_plane_tile_count = 0u;
#endif
}

static u8 battle_scene_md09_emit_composite_plane(
    RuntimeState *rt,
    u8 *pixels,
    u16 tile_count
) {
    Md09CompositePlane *plane = &md09_animation_plane;
    u8 primary_palette = 0u;
    for (u8 palette = 1u; palette < 4u; palette++) {
        if (plane->palette_tile_counts[palette] > plane->palette_tile_counts[primary_palette]) {
            primary_palette = palette;
        }
    }

    /* Every output palette owns disjoint opaque pixels, so layer order cannot change ownership. */
    md09_animation_sprite_count = 0u;
    for (u16 active = 0u; active < plane->active_cell_count; active++) {
        u16 cell = plane->active_cells[active];
        for (u8 slot = 0u; slot < 2u; slot++) {
            u16 tile;
            u8 palette;
            if (!battle_scene_md09_plane_ref_read(
                    plane->cell_tiles[cell][slot], &tile, &palette)) continue;
            if (tile == 0xFFFFu || palette == primary_palette) continue;
            Md09SpriteTile split = {
                .x = (s16)((cell % MD09_COMPOSITE_PLANE_W_TILES) * 8u),
                .y = (s16)((cell / MD09_COMPOSITE_PLANE_W_TILES) * 8u),
                .vram_tile = (u16)(rt->resources.md09_animation_vram_tile + tile),
                .width_tiles = 1u,
                .height_tiles = 1u,
                .palette_index = palette,
                .flip_flags = 0u,
                .priority = 1u,
                .transparency = 0u,
                .cell_phase = 0u
            };
            if (!battle_scene_queue_animation_sprite(rt, &split)) return 0u;
        }
    }
    md09_animation_sprite_count = battle_scene_md09_coalesce_sprites(
        md09_animation_sprite_tiles, md09_animation_sprite_count);
    if (!battle_scene_md09_scanline_budget_fits(
            md09_animation_sprite_tiles, md09_animation_sprite_count,
            MD09_SPRITES_PER_SCANLINE_LIMIT)) return 0u;

    if (tile_count != 0u) {
        VDP_loadTileData(
            (const u32 *)pixels,
            rt->resources.md09_animation_vram_tile,
            tile_count,
            DMA
        );
        resource_telemetry_record_dma(
            &rt->resources.telemetry, (u16)(tile_count * MD_VRAM_TILE_BYTES));
    }
    for (u16 active = 0u; active < plane->active_cell_count; active++) {
        u16 cell = plane->active_cells[active];
        u16 tile = 0u;
        u8 found_primary = 0u;
        for (u8 slot = 0u; slot < 2u; slot++) {
            u16 candidate_tile;
            u8 candidate_palette;
            if (battle_scene_md09_plane_ref_read(
                    plane->cell_tiles[cell][slot], &candidate_tile, &candidate_palette)
                && candidate_palette == primary_palette) {
                tile = candidate_tile;
                found_primary = 1u;
                break;
            }
        }
        if (!found_primary) continue;
        VDP_setTileMapXY(
            BG_A,
            TILE_ATTR_FULL(
                primary_palette, TRUE, FALSE, FALSE,
                (u16)(rt->resources.md09_animation_vram_tile + tile)),
            (u8)(cell % MD09_COMPOSITE_PLANE_W_TILES),
            (u8)(cell / MD09_COMPOSITE_PLANE_W_TILES)
        );
    }
    return 1u;
}

static u8 battle_scene_md09_compose_animation_plane(
    RuntimeState *rt,
    const Md09FrameInfo *frame,
    const s16 *anchor_x,
    const s16 *anchor_y,
    u8 instance_count
) {
#ifdef QA_OVERLAY
    md09_qa_plane_error = 3u;
    md09_qa_plane_error_cell = 0u;
    md09_qa_plane_error_palette = 0u;
    md09_qa_plane_error_old_palette = 0u;
#endif
    u16 scratch_capacity = 0u;
    u8 *scratch = resource_md09_atlas_composite_scratch(&scratch_capacity);
    if (!scratch || scratch_capacity == 0u) {
#ifdef QA_OVERLAY
        md09_qa_plane_error = 4u;
#endif
        return 0;
    }
    u16 capacity = scratch_capacity;
    if (capacity > MD09_COMPOSITE_PLANE_MAX_TILES) capacity = MD09_COMPOSITE_PLANE_MAX_TILES;
    if (capacity == 0u) {
#ifdef QA_OVERLAY
        md09_qa_plane_error = 5u;
#endif
        return 0;
    }
    battle_scene_md09_clear_composite_plane();
    if (!battle_scene_md09_composite_plane_begin_sparse(&md09_animation_plane, scratch, capacity)) {
#ifdef QA_OVERLAY
        md09_qa_plane_error = 6u;
#endif
        return 0;
    }

    for (u8 instance = 0; instance < instance_count; instance++) {
        for (u16 i = 0; i < frame->cell_count; i++) {
            Md09CellInfo cell;
            u16 cell_index = (u16)(frame->first_cell + i);
            if (!resource_md09_cell_info(cell_index, &cell)) return 0;
            if (!cell.valid || cell.zoom <= 0 || cell.transparency >= 100) continue;
            u8 cell_phase = (u8)(((instance & 0x0Fu) << 4) | (i & 0x0Fu));
            if (!battle_scene_md09_transparency_visible(
                    (u8)cell.transparency, rt->resources.md09_vblank_tick, cell_phase)) continue;

            u8 cols = cell.tile_columns;
            u8 rows = cell.rows;
            u8 use_variant = (u8)(cell.variant_index != 0xFFFFu);
            u32 variant_first_ref = 0u;
            if (use_variant && !resource_md09_variant_info(
                    cell.variant_index, &cols, &rows, &variant_first_ref)) return 0;
            s16 cell_x = (s16)(anchor_x[instance] + cell.x);
            s16 cell_y = (s16)(anchor_y[instance] + cell.y);
            if (use_variant) {
                cell_x = (s16)(cell_x + ((s16)cell.tile_columns - (s16)cols) * 4);
                cell_y = (s16)(cell_y + ((s16)cell.rows - (s16)rows) * 4);
            }
            for (u8 y = 0; y < rows; y++) {
                for (u8 x = 0; x < cols; x++) {
                    u16 vram_tile = 0u;
                    Md09TileRefInfo tile_ref;
                    u8 resident;
                    u16 source_tile = 0u;
                    if (use_variant) {
                        resident = resource_md09_uploaded_variant_tile(
                            variant_first_ref + (u32)y * cols + x,
                            rt->resources.md09_animation_vram_tile,
                            &vram_tile,
                            &tile_ref);
                    } else {
                        u16 source_index;
                        if (!resource_md09_cell_source_tile(&cell, x, y, &source_index)) return 0;
                        resident = resource_md09_uploaded_source_tile(
                            source_index,
                            rt->resources.md09_animation_vram_tile,
                            &vram_tile,
                            &tile_ref);
                        source_tile = tile_ref.tile_index;
                    }
                    if (resident == 2u) continue;
                    if (resident != 1u) return 0;
                    if (use_variant) source_tile = (u16)(0x8000u | tile_ref.tile_index);
                    const u8 *source_pixels = resource_md09_tile_data(source_tile);
                    if (!source_pixels || !battle_scene_md09_composite_plane_add_tile(
                            &md09_animation_plane,
                            (s16)(cell_x + (s16)x * 8),
                            (s16)(cell_y + (s16)y * 8),
                            source_pixels,
                            tile_ref.palette_index,
                            tile_ref.flip_flags,
                            1u)) return 0;
                }
            }
        }
    }

    if (!battle_scene_md09_composite_plane_compact(&md09_animation_plane)) return 0u;
    u16 dma_used = rt->resources.telemetry.dma_bytes_this_frame;
    u16 dma_budget_tiles = 0u;
    if (dma_used < MD_DMA_MAX_BYTES_PER_FRAME) {
        u16 remaining = (u16)(MD_DMA_MAX_BYTES_PER_FRAME - dma_used);
        /* Leave room for the SAT and routine battle UI/pose DMA later this frame. */
        if (remaining > 1024u) dma_budget_tiles = (u16)((remaining - 1024u) / MD_VRAM_TILE_BYTES);
    }
    if (md09_animation_plane.tile_count > rt->resources.md09_animation_vram_capacity
        || md09_animation_plane.tile_count > dma_budget_tiles) {
#ifdef QA_OVERLAY
        md09_qa_plane_error = 1u;
#endif
        return 0u;
    }

    if (!battle_scene_md09_emit_composite_plane(rt, scratch, md09_animation_plane.tile_count)) {
#ifdef QA_OVERLAY
        md09_qa_plane_error = 7u;
#endif
        return 0;
    }
#ifdef QA_OVERLAY
    md09_qa_plane_tile_count = md09_animation_plane.tile_count;
    md09_qa_plane_error = 0u;
#endif
    return 1;
}
#endif

static u8 battle_scene_animation_target_rect(
    const RuntimeState *rt,
    u8 party_target,
    u8 target_slot,
    Md08BattleRect *out
) {
    const BattleContext *battle = &rt->battle;
    if (!out || battle->troop_index >= MD05_TROOP_COUNT) return 0;
    if (party_target) {
        u8 slots[MD05_MAX_PARTY];
        u16 widths[MD05_MAX_PARTY];
        u16 heights[MD05_MAX_PARTY];
        s16 center_x[MD05_MAX_PARTY];
        s16 center_y[MD05_MAX_PARTY];
        Md08BattleRect rects[MD05_MAX_PARTY];
        u8 count = 0;
        for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
            if (!battle->party[i].active || battle->party[i].dead
                || battle->party[i].asset_index >= MD08_BATTLE_ACTOR_COUNT) continue;
            slots[count] = i;
            widths[count] = MD_BATTLE_HERO_W_PX;
            heights[count] = MD_BATTLE_HERO_H_PX;
            center_x[count] = (s16)md08_battle_actor_x[battle->party[i].asset_index];
            center_y[count] = (s16)md08_battle_actor_y[battle->party[i].asset_index];
            count++;
        }
        u8 laid_out = (u8)(count && md08_layout_party_authored(
            center_x, center_y, widths, heights, count, MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, rects));
        if (!laid_out) laid_out = (u8)(count && md08_layout_party(
            widths, heights, count, MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, rects));
        if (!laid_out) return 0;
        for (u8 i = 0; i < count; i++) {
            if (slots[i] == target_slot) {
                *out = rects[i];
                return 1;
            }
        }
        return 0;
    }

    const Md05TroopSpec *troop = &md05_troops[battle->troop_index];
    u8 slots[MD05_MAX_ENEMIES];
    u16 widths[MD05_MAX_ENEMIES];
    u16 heights[MD05_MAX_ENEMIES];
    s16 center_x[MD05_MAX_ENEMIES];
    s16 center_y[MD05_MAX_ENEMIES];
    Md08BattleRect rects[MD05_MAX_ENEMIES];
    u8 count = 0;
    for (u8 i = 0; i < troop->member_count && i < MD05_MAX_ENEMIES; i++) {
        if (!battle->enemies[i].active || battle->enemies[i].dead
            || battle->enemies[i].spec_index >= MD05_ENEMY_COUNT) continue;
        u8 asset = md08_enemy_asset_for_enemy[battle->enemies[i].spec_index];
        if (asset >= MD08_ENEMY_ASSET_COUNT) continue;
        slots[count] = i;
        widths[count] = md08_enemy_assets[asset].width_px;
        heights[count] = md08_enemy_assets[asset].height_px;
        center_x[count] = (s16)troop->members[i].x;
        center_y[count] = (s16)troop->members[i].y;
        count++;
    }
    u8 laid_out = troop->auto_alignment
        ? (u8)(count && md08_layout_enemies_auto(
            widths, heights, count, MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, rects))
        : (u8)(count && md08_layout_enemies(
            center_x, center_y, widths, heights, count, MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, rects));
    if (!laid_out) return 0;
    for (u8 i = 0; i < count; i++) {
        if (slots[i] == target_slot) {
            *out = rects[i];
            return 1;
        }
    }
    return 0;
}

static u8 battle_scene_queue_animation_sprite(RuntimeState *rt, const Md09SpriteTile *placement) {
    if (!rt || !placement) return 0;
    if (md09_animation_sprite_count >= MD09_SPRITE_TILE_LIMIT) {
        md09_animation_sprite_count = battle_scene_md09_coalesce_sprites(
            md09_animation_sprite_tiles, md09_animation_sprite_count);
    }
    if (md09_animation_sprite_count >= MD09_SPRITE_TILE_LIMIT
        || !battle_scene_md09_queue_sprite_tile(
            md09_animation_sprite_tiles, &md09_animation_sprite_count,
            MD09_SPRITE_TILE_LIMIT, placement)) {
        rt->resources.telemetry.md09_sprite_budget_exceeded = 1;
        rt->resources.telemetry.md09_last_error = MD09_ERR_SAT_BUDGET;
        md09_animation_sprite_count = 0;
        return 0;
    }
#ifdef QA_OVERLAY
    md09_qa_effect_sprite_count = md09_animation_sprite_count;
#endif
    return 1;
}

static u8 battle_scene_render_md09_frame(RuntimeState *rt, u16 animation_id, u16 frame_offset) {
    Md09AnimationInfo animation;
    Md09FrameInfo frame;
    s16 anchor_x[MD05_MAX_BATTLE_TARGETS];
    s16 anchor_y[MD05_MAX_BATTLE_TARGETS];
    u8 instance_count = 1;
    if (!resource_md09_animation_info(animation_id, &animation)
        || !resource_md09_frame_info(animation_id, frame_offset, &frame)) {
        rt->resources.telemetry.md09_last_error = MD09_ERR_METADATA;
        return 0;
    }
    if (animation.scope == 0) {
        if (rt->battle.chosen_skill_idx >= MD05_SKILL_COUNT) return 0;
        u8 skill_scope = md05_skills[rt->battle.chosen_skill_idx].scope;
        u8 party_mask = 0;
        u8 enemy_mask = 0;
        for (u8 slot = 0; slot < MD05_MAX_PARTY; slot++) {
            if (rt->battle.party[slot].active && !rt->battle.party[slot].dead) {
                party_mask |= (u8)(1u << slot);
            }
        }
        for (u8 slot = 0; slot < MD05_MAX_ENEMIES; slot++) {
            if (rt->battle.enemies[slot].active && !rt->battle.enemies[slot].dead) {
                enemy_mask |= (u8)(1u << slot);
            }
        }
        u8 targets_party;
        u8 target_slots[MD05_MAX_BATTLE_TARGETS];
        if (!battle_scene_md09_collect_skill_targets(skill_scope, rt->battle.active_slot,
                rt->battle.target_cursor, party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
                &targets_party, &instance_count, target_slots)) return 0;
        for (u8 instance = 0; instance < instance_count; instance++) {
            Md08BattleRect target;
            if (!battle_scene_animation_target_rect(rt, targets_party, target_slots[instance], &target)
                || !battle_scene_md09_anchor(animation.scope, animation.position,
                    target.x, target.y, (s16)target.width, (s16)target.height,
                    &anchor_x[instance], &anchor_y[instance])) return 0;
        }
    } else if (!battle_scene_md09_anchor(animation.scope, animation.position,
            0, 0, 0, 0, &anchor_x[0], &anchor_y[0])) {
        return 0;
    }

    /* Sprite tiles preserve independent target instances and exact authored x/y offsets. */
    for (u8 instance = 0; instance < instance_count; instance++) {
        for (u16 i = 0; i < frame.cell_count; i++) {
            Md09CellInfo cell;
            if (!resource_md09_cell_info((u16)(frame.first_cell + i), &cell)) return 0;
            if (!cell.valid) continue;
            if (cell.zoom <= 0 || cell.transparency >= 100) continue;
            if (cell.variant_index == 0xFFFFu) {
                /* Neutral bucket check: cells outside neutral bucket without a precompiled variant fail closed. */
                if (cell.zoom < 88 || cell.zoom > 112
                    || cell.tone_red < 76 || cell.tone_red > 124
                    || cell.tone_green < 76 || cell.tone_green > 124
                    || cell.tone_blue < 76 || cell.tone_blue > 124
                    || cell.tone_gray < 76 || cell.tone_gray > 124) {
                    rt->resources.telemetry.md09_last_error = MD09_ERR_TRANSFORM;
                    return 0;
                }
            }
        }
    }

#if defined(QA_PIXEL_PLANE)
    if (battle_scene_md09_compose_animation_plane(rt, &frame, anchor_x, anchor_y, instance_count)) {
#ifdef QA_OVERLAY
        md09_qa_effect_sprite_count = md09_animation_sprite_count;
        md09_qa_composed_sprite_count = md09_animation_sprite_count;
#endif
        return 1;
    }
    battle_scene_md09_clear_composite_plane();
#ifdef QA_OVERLAY
    md09_qa_plane_tile_count = 0u;
#endif
#endif

    md09_animation_sprite_count = 0;
#ifdef QA_OVERLAY
    md09_qa_failure_scanline_sprites = 0;
    md09_qa_failure_scanline_pixels = 0;
    md09_qa_failure_scanline_y = 0;
    md09_qa_failure_scanline_base = 0;
    md09_qa_failure_scanline_effect = 0;
    md09_qa_failure_scanline_base_pixels = 0;
    md09_qa_failure_scanline_effect_pixels = 0;
    md09_qa_failure_widths[0] = '\0';
    md09_qa_effect_sprite_count = 0;
#endif
    for (u8 instance = 0; instance < instance_count; instance++) {
        for (u16 i = 0; i < frame.cell_count; i++) {
            Md09CellInfo cell;
            u16 cell_index = (u16)(frame.first_cell + i);
            if (!resource_md09_cell_info(cell_index, &cell)) return 0;
            if (!cell.valid) continue;
            if (cell.zoom <= 0 || cell.transparency >= 100) continue;
            u8 rows = cell.rows;
            u8 cols = cell.tile_columns;
            u32 var_first_ref = 0;
            u8 use_variant = 0;
            s16 cell_x = (s16)(anchor_x[instance] + cell.x);
            s16 cell_y = (s16)(anchor_y[instance] + cell.y);
            if (cell.variant_index != 0xFFFFu) {
                if (!resource_md09_variant_info(cell.variant_index, &cols, &rows, &var_first_ref)) {
                    rt->resources.telemetry.md09_last_error = MD09_ERR_TRANSFORM;
                    md09_animation_sprite_count = 0;
                    return 0;
                }
                /* Keep scaled cell centered on the original authored cell midpoint. */
                cell_x = (s16)(cell_x + ((s16)cell.tile_columns - (s16)cols) * 4);
                cell_y = (s16)(cell_y + ((s16)cell.rows - (s16)rows) * 4);
                use_variant = 1;
            }
            for (u16 by = 0; by + 4u <= rows; by += 4u) {
                for (u16 bx = 0; bx + 4u <= cols; bx += 4u) {
                    u16 vram_tile;
                    u8 palette_index, packed_x, packed_y, width_tiles, height_tiles;
                    if (!resource_md09_uploaded_sprite_block(
                            cell_index, (u8)bx, (u8)by,
                            rt->resources.md09_animation_vram_tile,
                            &packed_x, &packed_y, &width_tiles, &height_tiles,
                            &vram_tile, &palette_index)) continue;
                    s16 px = (s16)(cell_x + (s16)(bx + packed_x) * 8);
                    s16 py = (s16)(cell_y + (s16)(by + packed_y) * 8);
                    if (px <= (s16)(-(s16)width_tiles * 8) || px >= MD_VIEW_W_PX
                        || py <= (s16)(-(s16)height_tiles * 8) || py >= MD_BATTLE_FIELD_H_PX) continue;
                    Md09SpriteTile placement = {
                        .x = px,
                        .y = py,
                        .vram_tile = vram_tile,
                        .width_tiles = width_tiles,
                        .height_tiles = height_tiles,
                        .palette_index = palette_index,
                        .flip_flags = 0,
                        .priority = 1,
                        .transparency = (u8)(cell.transparency > 0 ? cell.transparency : 0),
                        .cell_phase = (u8)(((instance & 0x0Fu) << 4) | (i & 0x0Fu))
                    };
                    if (!battle_scene_queue_animation_sprite(rt, &placement)) return 0;
                }
            }
            for (u8 y = 0; y < rows; y++) {
                for (u8 x = 0; x < cols; x++) {
                    u16 grouped_vram_tile;
                    u8 grouped_palette, packed_x, packed_y, width_tiles, height_tiles;
                    if (resource_md09_uploaded_sprite_block(
                            cell_index, (u8)(x & 0xFCu), (u8)(y & 0xFCu),
                            rt->resources.md09_animation_vram_tile,
                            &packed_x, &packed_y, &width_tiles, &height_tiles,
                            &grouped_vram_tile, &grouped_palette)) continue;
                    s16 px = (s16)(cell_x + (s16)x * 8);
                    s16 py = (s16)(cell_y + (s16)y * 8);
                    if (px <= -8 || px >= MD_VIEW_W_PX
                        || py <= -8 || py >= MD_BATTLE_FIELD_H_PX) continue;
                    u16 vram_tile;
                    Md09TileRefInfo tile_ref;
                    u8 resident;
                    if (use_variant) {
                        resident = resource_md09_uploaded_variant_tile(
                            var_first_ref + (u32)y * cols + x,
                            rt->resources.md09_animation_vram_tile,
                            &vram_tile,
                            &tile_ref
                        );
                    } else {
                        u16 source_tile;
                        if (!resource_md09_cell_source_tile(&cell, x, y, &source_tile)) return 0;
                        resident = resource_md09_uploaded_source_tile(
                            source_tile, rt->resources.md09_animation_vram_tile, &vram_tile, &tile_ref);
                    }
                    if (resident == 2u) continue;
                    if (resident != 1u) {
                        rt->resources.telemetry.md09_atlas_load_failed = 1;
                        rt->resources.telemetry.md09_last_error = MD09_ERR_ATLAS_VRAM;
                        md09_animation_sprite_count = 0;
                        return 0;
                    }
                    Md09SpriteTile placement = {
                        .x = px,
                        .y = py,
                        .vram_tile = vram_tile,
                        .width_tiles = 1,
                        .height_tiles = 1,
                        .palette_index = tile_ref.palette_index,
                        .flip_flags = tile_ref.flip_flags,
                        .priority = 1,
                        .transparency = (u8)(cell.transparency > 0 ? cell.transparency : 0),
                        .cell_phase = (u8)(((instance & 0x0Fu) << 4) | (i & 0x0Fu))
                    };
                    if (!battle_scene_queue_animation_sprite(rt, &placement)) return 0;
                }
            }
        }
    }
    md09_animation_sprite_count = battle_scene_md09_coalesce_sprites(
        md09_animation_sprite_tiles, md09_animation_sprite_count);
    if (!battle_scene_md09_scanline_budget_fits(
            md09_animation_sprite_tiles, md09_animation_sprite_count, MD09_SPRITES_PER_SCANLINE_LIMIT)) {
        rt->resources.telemetry.md09_sprite_budget_exceeded = 1;
        rt->resources.telemetry.md09_last_error = MD09_ERR_SCANLINE;
        md09_animation_sprite_count = 0;
        return 0;
    }
    return 1;
}

static void battle_scene_stop_md09_animation(RuntimeState *rt) {
    md09_animation_sprite_count = 0;
#if defined(QA_PIXEL_PLANE)
    if (rt->resources.md09_frame_rendered) battle_scene_md09_clear_composite_plane();
#endif
    rt->resources.md09_frame_rendered = 0;
    rt->resources.md09_rendered_animation_id = 0xFFFFu;
    rt->resources.md09_rendered_frame_offset = 0xFFFFu;
    rt->resources.md09_playing_animation_id = 0xFFFFu;
    rt->resources.md09_animation_elapsed_tick = 0;
    rt->resources.md09_timing_dispatched_tick = 0xFFFFu;
    rt->resources.md09_animation_finished = 0;
}

static void battle_scene_update_md09_screen_flash(RuntimeState *rt) {
    if (!rt->resources.md09_screen_flash_active) return;
    if (rt->resources.md09_screen_flash_age > 10u) {
        PAL_setPalette(PAL0, md08_battle_pal0, DMA);
        PAL_setPalette(PAL1, md08_battle_pal1, DMA);
        PAL_setPalette(PAL2, md08_battle_pal2, DMA);
        PAL_setPalette(PAL3, md08_system_palette, DMA);
        resource_telemetry_record_dma(&rt->resources.telemetry, 4u * MD_CRAM_PALETTE_BYTES);
        rt->resources.md09_screen_flash_active = 0;
        return;
    }
    u8 power = battle_scene_md09_flash_power(
        rt->resources.md09_screen_flash_age,
        (u8)rt->resources.md09_screen_flash_power
    );
    const u16 *source[4] = {
        md08_battle_pal0, md08_battle_pal1, md08_battle_pal2, md08_system_palette
    };
    static u16 flashed[4][16];
    u8 pal_mask = rt->resources.md09_screen_flash_pal_mask ? rt->resources.md09_screen_flash_pal_mask : 0x0Fu;
    battle_scene_md09_flash_palettes(
        source,
        pal_mask,
        (u8)rt->resources.md09_screen_flash_red,
        (u8)rt->resources.md09_screen_flash_green,
        (u8)rt->resources.md09_screen_flash_blue,
        power,
        flashed
    );
    for (u8 palette = 0; palette < 4u; palette++) {
        PAL_setPalette(palette, flashed[palette], DMA);
    }
    resource_telemetry_record_dma(&rt->resources.telemetry, 4u * MD_CRAM_PALETTE_BYTES);
    rt->resources.md09_screen_flash_age++;
}

static void battle_scene_update_md09_screen_shake(RuntimeState *rt) {
    if (rt->resources.md09_screen_shake_ticks_left == 0u) {
        if (rt->resources.md09_screen_shake_position != 0) {
            rt->resources.md09_screen_shake_position = 0;
            VDP_setHorizontalScroll(BG_A, 0);
            VDP_setHorizontalScroll(BG_B, 0);
        }
        return;
    }
    rt->resources.md09_screen_shake_ticks_left--;
    rt->resources.md09_screen_shake_position = battle_scene_md09_shake_step(
        rt->resources.md09_screen_shake_ticks_left,
        rt->resources.md09_screen_shake_position
    );
    VDP_setHorizontalScroll(BG_A, (s16)-rt->resources.md09_screen_shake_position);
    VDP_setHorizontalScroll(BG_B, (s16)-rt->resources.md09_screen_shake_position);
    VDP_setVerticalScroll(BG_A, 0);
    VDP_setVerticalScroll(BG_B, 0);
}

static void render_battle_sprites(RuntimeState *rt) {
    const BattleContext *battle = &rt->battle;
    u8 hero_slots[MD05_MAX_PARTY];
    u8 enemy_slots[MD05_MAX_ENEMIES];
    u16 hero_widths[MD05_MAX_PARTY];
    u16 hero_heights[MD05_MAX_PARTY];
    s16 actor_x[MD05_MAX_PARTY];
    s16 actor_y[MD05_MAX_PARTY];
    u16 enemy_widths[MD05_MAX_ENEMIES];
    u16 enemy_heights[MD05_MAX_ENEMIES];
    s16 troop_x[MD05_MAX_ENEMIES];
    s16 troop_y[MD05_MAX_ENEMIES];
    u8 enemy_asset_by_slot[MD05_MAX_ENEMIES] = { 0 };
    Md08BattleRect hero_rects[MD05_MAX_PARTY];
    Md08BattleRect enemy_rects[MD05_MAX_ENEMIES];
    Md08BattleRect hero_by_slot[MD05_MAX_PARTY] = { 0 };
    Md08BattleRect enemy_by_slot[MD05_MAX_ENEMIES] = { 0 };
    u8 hero_count = 0;
    u8 enemy_count = 0;
    u8 spr_idx = 0;
    const Md05TroopSpec *tr = &md05_troops[battle->troop_index];

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        if (!battle->party[i].active || battle->party[i].dead) continue;
        if (battle->party[i].asset_index >= MD08_BATTLE_ACTOR_COUNT) continue;
        hero_slots[hero_count] = i;
        hero_widths[hero_count] = MD_BATTLE_HERO_W_PX;
        hero_heights[hero_count] = MD_BATTLE_HERO_H_PX;
        actor_x[hero_count] = (s16)md08_battle_actor_x[battle->party[i].asset_index];
        actor_y[hero_count] = (s16)md08_battle_actor_y[battle->party[i].asset_index];
        hero_count++;
    }
    for (u8 i = 0; i < tr->member_count && i < MD05_MAX_ENEMIES; i++) {
        if (!battle->enemies[i].active || battle->enemies[i].dead) continue;
        enemy_slots[enemy_count] = i;
        enemy_asset_by_slot[i] = md08_enemy_asset_for_enemy[battle->enemies[i].spec_index];
        enemy_widths[enemy_count] = md08_enemy_assets[enemy_asset_by_slot[i]].width_px;
        enemy_heights[enemy_count] = md08_enemy_assets[enemy_asset_by_slot[i]].height_px;
        troop_x[enemy_count] = (s16)tr->members[i].x;
        troop_y[enemy_count] = (s16)tr->members[i].y;
        enemy_count++;
    }

    if (hero_count && md08_layout_party_authored(
            actor_x, actor_y, hero_widths, hero_heights, hero_count,
            MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, hero_rects)) {
        for (u8 i = 0; i < hero_count; i++) hero_by_slot[hero_slots[i]] = hero_rects[i];
    } else if (hero_count && md08_layout_party(
            hero_widths, hero_heights, hero_count, MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, hero_rects)) {
        for (u8 i = 0; i < hero_count; i++) hero_by_slot[hero_slots[i]] = hero_rects[i];
    }
    if (enemy_count && (tr->auto_alignment
        ? md08_layout_enemies_auto(enemy_widths, enemy_heights, enemy_count,
                                   MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, enemy_rects)
        : md08_layout_enemies(troop_x, troop_y, enemy_widths, enemy_heights,
                              enemy_count, MD_VIEW_W_PX, MD_BATTLE_FIELD_H_PX, enemy_rects))) {
        for (u8 i = 0; i < enemy_count; i++) enemy_by_slot[enemy_slots[i]] = enemy_rects[i];
    }

    /* Single canonical VDP composition list: validated AND emitted from the exact same array (zero silent truncation). */
    Md09SpriteTile vdp_list[MD09_SPRITE_TILE_LIMIT];
    u8 vdp_count = 0;
    u8 base_overflow = 0;

    u8 use_static_composite = battle_scene_md09_static_composite_eligible(
        battle,
        tr->ldb_id,
        MD08_BATTLE_COMPOSITE_TROOP_ID,
        (u8)(MD08_BATTLE_COMPOSITE_BAND_COUNT > 0),
        enemy_count,
        tr->member_count
    );
    if (use_static_composite) {
        for (u8 b = 0; b < MD08_BATTLE_COMPOSITE_BAND_COUNT; b++) {
            const Md08BattleCompositeBandSpec *band = &md08_battle_composite_bands[b];
            for (u8 c = 0; c < band->chunk_count; c++) {
                const Md08BattleCompositeChunkSpec *chunk =
                    &md08_battle_composite_chunks[band->first_chunk + c];
                u16 tile_base;
                if (chunk->source_asset_index == 255u) {
                    tile_base = rt->resources.battle_composite_vram_tile;
                } else if (chunk->source_asset_index < MD08_ENEMY_ASSET_COUNT) {
                    tile_base = rt->resources.battle_enemy_asset_vram_tile[chunk->source_asset_index];
                } else {
                    base_overflow = 1;
                    continue;
                }
                Md09SpriteTile sp = {
                    (s16)(chunk->x_px + rt->resources.md09_screen_shake_position),
                    (s16)(band->y_px + chunk->y_px),
                    (u16)(tile_base + chunk->tile_offset),
                    chunk->width_tiles, chunk->height_tiles, PAL2, 0, 0, 0, 0
                };
                if (!battle_scene_md09_queue_sprite_tile(
                        vdp_list, &vdp_count, MD09_SPRITE_TILE_LIMIT, &sp)) {
                    base_overflow = 1;
                }
            }
        }
    } else {
        for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
            Md08BattleRect *r = &enemy_by_slot[i];
            if (r->width == 0) continue;
            s16 lunge = 0;
            if (battle->state == BATTLE_EXECUTE_ACTION && battle->active_slot == MD05_MAX_PARTY + i
                && battle->chosen_action == ACT_ATTACK && battle->timer_frames > 30
                && battle->target_cursor < MD05_MAX_PARTY && hero_by_slot[battle->target_cursor].width) {
                lunge = md08_battle_attack_lunge_x(r, &hero_by_slot[battle->target_cursor], 16);
            }
            s16 ex = (s16)(r->x + lunge + rt->resources.md09_screen_shake_position);
            const Md08EnemyAssetSpec *asset = &md08_enemy_assets[enemy_asset_by_slot[i]];
            u16 asset_vram_base = rt->resources.battle_enemy_asset_vram_tile[enemy_asset_by_slot[i]];
            for (u8 c = 0; c < asset->chunk_count; c++) {
                const Md08SpriteChunkSpec *ch = &md08_enemy_sprite_chunks[asset->first_chunk + c];
                Md09SpriteTile sp = {
                    (s16)(ex + ch->x_px), (s16)(r->y + ch->y_px),
                    (u16)(asset_vram_base + (ch->tile_offset - asset->first_tile)),
                    ch->width_tiles, ch->height_tiles, PAL2, 0, 0, 0, 0
                };
                if (!battle_scene_md09_queue_sprite_tile(vdp_list, &vdp_count, MD09_SPRITE_TILE_LIMIT, &sp)) {
                    base_overflow = 1;
                }
            }
        }
    }
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        Md08BattleRect *r = &hero_by_slot[i];
        if (r->width == 0) continue;
        s16 lunge = 0;
        if (battle->state == BATTLE_EXECUTE_ACTION && battle->active_slot == i && battle->timer_frames > 30) {
            u8 attack_target = (u8)(battle->chosen_action == ACT_ATTACK);
            u8 damaging_skill = (u8)(battle->chosen_action == ACT_SKILL
                && !battle_fsm_action_targets_party(battle));
            if ((attack_target || damaging_skill) && battle->target_cursor < MD05_MAX_ENEMIES
                && enemy_by_slot[battle->target_cursor].width) {
                lunge = md08_battle_attack_lunge_x(
                    r, &enemy_by_slot[battle->target_cursor], attack_target ? 16 : 8);
            }
        }
        s16 hx = (s16)(r->x + lunge + rt->resources.md09_screen_shake_position);
        u16 ht = rt->resources.battle_hero_vram_tile[i];
        Md09SpriteTile hparts[4] = {
            { hx, r->y, (u16)(ht + 0), 4, 4, PAL1, 0, 0, 0, 0 },
            { (s16)(hx + 32), r->y, (u16)(ht + 16), 2, 4, PAL1, 0, 0, 0, 0 },
            { hx, (s16)(r->y + 32), (u16)(ht + 24), 4, 2, PAL1, 0, 0, 0, 0 },
            { (s16)(hx + 32), (s16)(r->y + 32), (u16)(ht + 32), 2, 2, PAL1, 0, 0, 0, 0 }
        };
        for (u8 p = 0; p < 4u; p++) {
            if (!battle_scene_md09_queue_sprite_tile(vdp_list, &vdp_count, MD09_SPRITE_TILE_LIMIT, &hparts[p])) {
                base_overflow = 1;
            }
        }
    }
    if (battle->state == BATTLE_TARGET_SELECT) {
        u8 party_target = battle_fsm_action_targets_party(battle);
        Md08BattleRect *target = party_target
            ? &hero_by_slot[battle->target_cursor]
            : &enemy_by_slot[battle->target_cursor];
        if (target->width) {
            s16 cx = (s16)(target->x + (target->width - 16) / 2 + rt->resources.md09_screen_shake_position);
            s16 cy = (s16)(target->y - 18);
            if (cy < 1) cy = 1;
            u16 ct = rt->resources.system2_vram_tile;
            Md09SpriteTile cparts[4] = {
                { cx, cy, (u16)(ct + 0), 1, 1, PAL3, 0, 0, 0, 0 },
                { (s16)(cx + 8), cy, (u16)(ct + 1), 1, 1, PAL3, 0, 0, 0, 0 },
                { cx, (s16)(cy + 8), (u16)(ct + 10), 1, 1, PAL3, 0, 0, 0, 0 },
                { (s16)(cx + 8), (s16)(cy + 8), (u16)(ct + 11), 1, 1, PAL3, 0, 0, 0, 0 }
            };
            for (u8 p = 0; p < 4u; p++) {
                if (!battle_scene_md09_queue_sprite_tile(vdp_list, &vdp_count, MD09_SPRITE_TILE_LIMIT, &cparts[p])) {
                    base_overflow = 1;
                }
            }
        }
    }

    u8 base_count = vdp_count;
#ifdef QA_OVERLAY
    md09_qa_base_sprite_count = base_count;
    md09_qa_composed_sprite_count = base_count;
#endif
    if (rt->resources.md09_frame_rendered && md09_animation_sprite_count > 0u) {
        u8 eff_overflow = base_overflow;
        for (u8 i = 0; i < md09_animation_sprite_count; i++) {
            Md09SpriteTile eff = md09_animation_sprite_tiles[i];
            if (!battle_scene_md09_transparency_visible(
                    eff.transparency, rt->resources.md09_vblank_tick, eff.cell_phase)) {
                continue;
            }
            eff.x = (s16)(eff.x + rt->resources.md09_screen_shake_position);
            if (!battle_scene_md09_queue_sprite_tile(vdp_list, &vdp_count, MD09_SPRITE_TILE_LIMIT, &eff)) {
                eff_overflow = 1;
#ifdef QA_OVERLAY
                md09_qa_composed_sprite_count = (u8)(vdp_count + 1u);
#endif
                break;
            }
#ifdef QA_OVERLAY
            md09_qa_composed_sprite_count = vdp_count;
#endif
        }
        u8 comp_err = MD09_ERR_NONE;
        if (!battle_scene_validate_composition_budget(vdp_list, vdp_count, eff_overflow, &comp_err)) {
            vdp_count = base_count;
            rt->resources.telemetry.md09_sprite_budget_exceeded = 1;
            rt->resources.telemetry.md09_last_error = comp_err;
            rt->resources.md09_animation_finished = 1;
#if defined(QA_PIXEL_PLANE)
            if (rt->resources.md09_frame_rendered) battle_scene_md09_clear_composite_plane();
#endif
            rt->resources.md09_frame_rendered = 0;
            md09_animation_sprite_count = 0;
        }
    }
    /* Always validate global SAT & scanline budgets even when no animation effect is active,
     * and block VDP sprite emission completely if the composition violates hardware limits. */
    {
        u8 base_err = MD09_ERR_NONE;
        u8 emit_count = 0u;
        if (!battle_scene_finalize_vdp_composition(
                vdp_list, vdp_count, base_overflow, &emit_count, &base_err)) {
            rt->resources.telemetry.md09_sprite_budget_exceeded = 1;
            rt->resources.telemetry.md09_last_error = base_err;
#if defined(QA_PIXEL_PLANE)
            if (rt->resources.md09_frame_rendered) battle_scene_md09_clear_composite_plane();
#endif
            rt->resources.md09_frame_rendered = 0;
            md09_animation_sprite_count = 0u;
            VDP_clearSprites();
            resource_telemetry_record_sprites(&rt->resources.telemetry, 0);
            VDP_updateSprites(0, DMA);
            resource_telemetry_record_dma(&rt->resources.telemetry, MD_SAT_ENTRY_BYTES);
            return;
        }
        vdp_count = emit_count;
    }

    for (u8 i = 0; i < vdp_count; i++) {
        const Md09SpriteTile *sp = &vdp_list[i];
        VDP_setSpriteFull(
            i,
            sp->x,
            sp->y,
            SPRITE_SIZE(sp->width_tiles, sp->height_tiles),
            TILE_ATTR_FULL(
                sp->palette_index,
                sp->priority ? TRUE : FALSE,
                (sp->flip_flags & 2u) != 0,
                (sp->flip_flags & 1u) != 0,
                sp->vram_tile
            ),
            (u8)(i + 1u)
        );
    }
    spr_idx = vdp_count;
    resource_telemetry_record_sprites(&rt->resources.telemetry, spr_idx);
    if (spr_idx > 0) VDP_setSpriteLink(spr_idx - 1, 0);
    VDP_updateSprites(spr_idx, DMA);
    resource_telemetry_record_dma(
        &rt->resources.telemetry,
        (u16)((spr_idx > 0 ? (u16)spr_idx : 1u) * MD_SAT_ENTRY_BYTES)
    );
}

static void draw_battle_ui_frame(u16 ui_tile) {
    /* RM2K3-oriented battle HUD (320x224):
     * - Top bar (y=19..21): battle log / skill description (38 chars)
     * - Bottom-left (x=0..11, y=22..27): actor commands / skills / items / target
     * - Bottom-right (x=12..39, y=22..27): party status (Name, numeric HP, numeric MP, ATB, State)
     * Enemies HP/ATB are intentionally NOT exposed in the player HUD (RM2K3 parity). */
    ui_draw_box(ui_tile, 0, 19, 40, 3);
    ui_draw_box(ui_tile, 0, 22, 12, 6);
    ui_draw_box(ui_tile, 12, 22, 28, 6);
    VDP_drawTextBG(WINDOW, "NAME", 14, 22);
    VDP_drawTextBG(WINDOW, md08_terms.hp_short, 24, 22);
    VDP_drawTextBG(WINDOW, md08_terms.sp_short, 31, 22);
    VDP_drawTextBG(WINDOW, "ATB", 35, 22);
}

static void render_battle_ui(RuntimeState *rt) {
    BattleContext *battle = &rt->battle;
    u16 ui_tile = rt->resources.ui_vram_tile;

    if (battle->pending_sfx != BSFX_NONE) {
        if (battle->pending_sfx == BSFX_VICTORY) {
            audio_play_victory_bgm(&rt->audio);
        } else {
            audio_play_sfx((BattleSfxEvent)battle->pending_sfx);
        }
        battle->pending_sfx = BSFX_NONE;
    }

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        if (!battle->party[i].active || battle->party[i].asset_index >= MD08_BATTLE_ACTOR_COUNT) continue;
        u8 desired_pose = battle_scene_select_hero_pose(battle, i);
        if (desired_pose != rt->resources.last_battle_pose[i]) {
            u16 actor_index = battle->party[i].asset_index;
            VDP_loadTileData(
                (const u32 *)md08_battle_hero_poses[actor_index][desired_pose],
                rt->resources.battle_hero_vram_tile[i],
                36,
                DMA
            );
            resource_telemetry_record_dma(&rt->resources.telemetry, (u16)(36u * MD_VRAM_TILE_BYTES));
            rt->resources.last_battle_pose[i] = desired_pose;
        }
    }

    render_battle_sprites(rt);

    if (!battle->ui_dirty) return;
    battle->ui_dirty = 0;

    char line[40];
    sprintf(line, "%-38.38s", battle->log_line);
    VDP_drawTextBG(WINDOW, line, 1, 20);

    /* Right panel (x=12..39, y=23..26): 1-4 active party members with numeric HP/MP and ATB. */
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        BattlerSlot *actor = &battle->party[i];
        u8 y = (u8)(23 + i);
        if (!actor->active) {
            VDP_drawTextBG(WINDOW, "                          ", 13, y);
            continue;
        }
        u8 party_target = (u8)(battle->state == BATTLE_TARGET_SELECT
            && battle_fsm_action_targets_party(battle)
            && battle->target_cursor == i);
        u8 is_active_actor = (u8)((battle->state == BATTLE_PLAYER_MENU
            || battle->state == BATTLE_SKILL_SELECT
            || battle->state == BATTLE_ITEM_SELECT) && battle->active_slot == i);
        char marker = party_target ? '>' : (is_active_actor ? '*' : ' ');
        u16 hp_val = (u16)(actor->hp > 0 ? actor->hp : 0);
        u16 max_hp_val = actor->max_hp > 9999u ? 9999u : actor->max_hp;
        if (hp_val > 9999u) hp_val = 9999u;
        u16 mp_val = (u16)(actor->mp > 0 ? actor->mp : 0);
        if (mp_val > 999u) mp_val = 999u;
        sprintf(line, "%c%-7.7s%4u/%4u %3u", marker, actor->name,
            (unsigned)hp_val, (unsigned)max_hp_val, (unsigned)mp_val);
        VDP_drawTextBG(WINDOW, line, 13, y);
        ui_draw_bar(ui_tile, 35, y, 2, actor->atb_gauge, 1000, UI_TILE_BAR_ATB);
        VDP_drawTextBG(WINDOW, ui_battle_state_code(actor), 37, y);
    }

    /* Left panel (x=0..11, y=22..27): contextual — only drawn when a command/submenu/result is active. */
    if (battle->state == BATTLE_GLOBAL_MENU) {
        ui_draw_box(ui_tile, 0, 22, 12, 6);
        VDP_drawTextBG(WINDOW, "BATTLE   ", 1, 22);
        for (u8 c = 0; c < 3; c++) {
            u8 y = (u8)(23 + c);
            VDP_drawTextBG(WINDOW, " ", 1, y);
            sprintf(line, "%-9.9s", md08_terms.global_battle_cmds[c]);
            VDP_drawTextBG(WINDOW, line, 2, y);
            if (battle->global_cursor == c) ui_draw_cursor(ui_tile, 1, y);
        }
        VDP_drawTextBG(WINDOW, "          ", 1, 26);
    } else if (battle->state == BATTLE_PLAYER_MENU) {
        ui_draw_box(ui_tile, 0, 22, 12, 6);
        VDP_drawTextBG(WINDOW, "COMMAND  ", 1, 22);
        u8 cmd_n = (battle->actor_cmd_count > 0 && battle->actor_cmd_count <= 6u)
            ? battle->actor_cmd_count : 4u;
        u8 first = (battle->menu_cursor >= 4u) ? (u8)(battle->menu_cursor - 3u) : 0u;
        for (u8 row = 0; row < 4u; row++) {
            u8 y = (u8)(23 + row);
            VDP_drawTextBG(WINDOW, " ", 1, y);
            if (first + row < cmd_n) {
                u8 idx = (u8)(first + row);
                u8 kind = battle->actor_cmd_kinds[idx];
                const char *lbl = (battle->actor_cmd_labels[idx] && battle->actor_cmd_labels[idx][0] != '\0')
                    ? battle->actor_cmd_labels[idx]
                    : md08_terms.battle_cmds[kind < 4u ? kind : 0u];
                sprintf(line, "%-9.9s", lbl);
                VDP_drawTextBG(WINDOW, line, 2, y);
                if (battle->menu_cursor == idx) ui_draw_cursor(ui_tile, 1, y);
            } else {
                VDP_drawTextBG(WINDOW, "         ", 2, y);
            }
        }
    } else if (battle->state == BATTLE_SKILL_SELECT) {
        ui_draw_box(ui_tile, 0, 22, 12, 6);
        u8 filtered_count = battle_fsm_filtered_skill_count(battle);
        VDP_drawTextBG(WINDOW, "SKILLS   ", 1, 22);
        u8 first = (battle->skill_cursor >= 4) ? (u8)(battle->skill_cursor - 3) : 0;
        for (u8 row = 0; row < 4; row++) {
            u8 y = (u8)(23 + row);
            VDP_drawTextBG(WINDOW, " ", 1, y);
            if (first + row < filtered_count) {
                u8 idx = (u8)(first + row);
                u16 skill_id = battle_fsm_filtered_skill_at(battle, idx);
                sprintf(line, "%-9.9s", (skill_id < MD05_SKILL_COUNT) ? md05_skills[skill_id].name : "");
                VDP_drawTextBG(WINDOW, line, 2, y);
                if (battle->skill_cursor == idx) ui_draw_cursor(ui_tile, 1, y);
            } else {
                VDP_drawTextBG(WINDOW, "         ", 2, y);
            }
        }
    } else if (battle->state == BATTLE_ITEM_SELECT) {
        ui_draw_box(ui_tile, 0, 22, 12, 6);
        u8 items[MD07_ITEM_COUNT];
        u8 item_count = 0;
        for (u8 i = 0; i < MD07_ITEM_COUNT; i++) {
            u8 idx = (u8)((battle->item_cursor + i) % MD07_ITEM_COUNT);
            if (rt->party.inv_qty[idx] > 0 && md07_items[idx].kind == ITEM_KIND_MEDICINE) {
                items[item_count++] = idx;
            }
        }
        VDP_drawTextBG(WINDOW, "ITEMS    ", 1, 22);
        for (u8 row = 0; row < 4; row++) {
            u8 y = (u8)(23 + row);
            VDP_drawTextBG(WINDOW, " ", 1, y);
            if (row < item_count) {
                u8 idx = items[row];
                sprintf(line, "%-6.6sx%-2u", md07_items[idx].name, (unsigned)rt->party.inv_qty[idx]);
                VDP_drawTextBG(WINDOW, line, 2, y);
                if (battle->item_cursor == idx) ui_draw_cursor(ui_tile, 1, y);
            } else {
                VDP_drawTextBG(WINDOW, "         ", 2, y);
            }
        }
    } else if (battle->state == BATTLE_TARGET_SELECT) {
        ui_draw_box(ui_tile, 0, 22, 12, 6);
        u8 party_target = battle_fsm_action_targets_party(battle);
        const BattlerSlot *target = party_target
            ? &battle->party[battle->target_cursor]
            : &battle->enemies[battle->target_cursor];
        VDP_drawTextBG(WINDOW, "TARGET   ", 1, 22);
        sprintf(line, "%-10.10s", target->name);
        VDP_drawTextBG(WINDOW, line, 1, 23);
        VDP_drawTextBG(WINDOW, party_target ? "Ally      " : "Enemy     ", 1, 24);
        VDP_drawTextBG(WINDOW, "A: Confirm", 1, 25);
        VDP_drawTextBG(WINDOW, "B: Cancel ", 1, 26);
    } else if (battle->state == BATTLE_VICTORY) {
        ui_draw_box(ui_tile, 0, 22, 12, 6);
        VDP_drawTextBG(WINDOW, "VICTORY  ", 1, 22);
        sprintf(line, "+%-6luEXP", (unsigned long)battle->total_exp);
        VDP_drawTextBG(WINDOW, line, 1, 23);
        sprintf(line, "+%-6lu%-3.3s", (unsigned long)battle->total_gold, md08_terms.gold);
        VDP_drawTextBG(WINDOW, line, 1, 24);
        VDP_drawTextBG(WINDOW, "          ", 1, 25);
        VDP_drawTextBG(WINDOW, "          ", 1, 26);
    } else if (battle->state == BATTLE_DEFEAT) {
        ui_draw_box(ui_tile, 0, 22, 12, 6);
        VDP_drawTextBG(WINDOW, "DEFEAT   ", 1, 22);
        VDP_drawTextBG(WINDOW, "Press A   ", 1, 23);
        VDP_drawTextBG(WINDOW, "Return    ", 1, 24);
        VDP_drawTextBG(WINDOW, "          ", 1, 25);
        VDP_drawTextBG(WINDOW, "          ", 1, 26);
    } else {
        /* Clear left command area when no menu is active and show active actor's 48x48 FaceSet portrait. */
        for (u8 ty = 22; ty < 28; ty++) {
            VDP_fillTileMapRect(WINDOW, 0, 0, ty, 12, 1);
        }
#if MD08_HAS_BATTLE_FACES
        u8 face_actor_slot = 0xFFu;
        if (battle->active_slot < MD05_MAX_PARTY && battle->party[battle->active_slot].active) {
            face_actor_slot = battle->party[battle->active_slot].asset_index;
        } else {
            for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
                if (battle->party[i].active && !battle->party[i].dead
                    && battle->party[i].asset_index < MD08_BATTLE_ACTOR_COUNT) {
                    face_actor_slot = battle->party[i].asset_index;
                    break;
                }
            }
        }
        if (face_actor_slot < MD08_BATTLE_ACTOR_COUNT
            && resource_ensure_battle_face_vram(&rt->resources, face_actor_slot)) {
            u16 fbase = rt->resources.battle_face_vram_tile;
            for (u8 dy = 0; dy < 6u; dy++) {
                for (u8 dx = 0; dx < 6u; dx++) {
                    u16 tile = (u16)(fbase + (u16)dy * 6u + dx);
                    VDP_setTileMapXY(
                        WINDOW,
                        TILE_ATTR_FULL(PAL1, TRUE, FALSE, FALSE, tile),
                        (u8)(3u + dx),
                        (u8)(22u + dy)
                    );
                }
            }
        }
#endif
    }
}

u8 battle_scene_enter(RuntimeState *rt) {
    /* Fail-closed BEFORE touching SCENE_BATTLE, VRAM, BGM, or BattleContext! */
    u8 troop_idx = 0;
    u16 req_troop = rt->vm.pending_battle_troop_id;
    rt->vm.pending_battle_troop_id = 0;
    if (!battle_scene_resolve_troop_index(req_troop, md05_troops, MD05_TROOP_COUNT, &troop_idx)) {
        sprintf(rt->battle.log_line, "Troop #%u not compiled", (unsigned)req_troop);
        return 0;
    }

    /* Blank display during VRAM/plane/palette swap to prevent mid-transition corruption. */
    SYS_doVBlankProcess();
    VDP_setEnable(FALSE);
    VDP_clearSprites();
    VDP_updateSprites(0, DMA);
    rt->explore.dialog_open = 0;
    rt->menu.page = MENU_NONE;
    rt->menu.dirty = 0;
    VDP_setWindowVPos(FALSE, 0);
    VDP_clearPlane(WINDOW, TRUE);
    rt->resources.md09_screen_shake_ticks_left = 0;
    rt->resources.md09_screen_shake_position = 0;
    VDP_setHorizontalScroll(BG_A, 0);
    VDP_setHorizontalScroll(BG_B, 0);
    VDP_setVerticalScroll(BG_A, 0);
    VDP_setVerticalScroll(BG_B, 0);

    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_setWindowHPos(FALSE, 0);
    VDP_setHorizontalScroll(BG_B, 0);
    VDP_setVerticalScroll(BG_B, 0);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(TRUE, 18);
    VDP_setTextPalette(PAL3);
    VDP_setTextPriority(TRUE);

    if (!resource_load_battle_vram(&rt->resources, troop_idx)) {
        SYS_doVBlankProcess();
        VDP_setEnable(TRUE);
        return 0;
    }

    rt->scene = SCENE_BATTLE;
    audio_play_scene_bgm(&rt->audio, SCENE_BATTLE);

    for (u16 ty = 0; ty < MD08_BG_MAP_HEIGHT; ty++) {
        for (u16 tx = 0; tx < MD08_BG_MAP_WIDTH; tx++) {
            u16 w = md08_bg_map[ty * MD08_BG_MAP_WIDTH + tx];
            u16 attr = (w & 0xF800) | ((w & 0x07FF) + TILE_USER_INDEX);
            VDP_setTileMapXY(BG_B, attr, tx, ty);
        }
    }
    u16 live_party_specs[MD05_MAX_PARTY];
    u8 live_party_count = 0;
    for (u8 i = 0; i < rt->party.member_count && i < MD05_MAX_PARTY; i++) {
        u16 actor_spec = rt->party.members[i].actor_spec_index;
        /* Never silently remap an out-of-range actor identity to actor 0. */
        if (actor_spec >= MD05_ACTOR_COUNT) continue;
        live_party_specs[live_party_count++] = actor_spec;
    }
    if (live_party_count == 0) {
        if (rt->party.member_count > 0) return 0;
        for (u8 i = 0; i < MD08_BATTLE_ACTOR_COUNT && i < MD05_MAX_PARTY; i++) {
            live_party_specs[live_party_count++] = md08_start_party_actor_spec_indices[i];
        }
    }
    battle_start_with_party(
        &rt->battle, troop_idx, live_party_specs, live_party_count, 0x20260701u,
        rt->party.hp, rt->party.max_hp, rt->party.mp, rt->party.max_mp,
        runtime_party_atk_bonus(&rt->party), runtime_party_def_bonus(&rt->party), rt->party.inv_qty
    );
    rt->battle.wait_mode = rt->party.wait_mode;
    /* P2.22: Sync all active party members (up to 4) with their individual HP/MP and 5-slot gear bonuses. */
    for (u8 i = 0; i < rt->party.member_count && i < MD05_MAX_PARTY; i++) {
        if (!rt->battle.party[i].active) continue;
        const PartyMemberRuntime *m = &rt->party.members[i];
        BattlerSlot *bs = &rt->battle.party[i];
        bs->hp = m->hp;
        bs->max_hp = m->max_hp;
        bs->mp = m->mp;
        bs->max_mp = m->max_mp;
        bs->atk = (u16)(m->atk_base + runtime_member_atk_bonus(m));
        bs->def = (u16)(m->def_base + runtime_member_def_bonus(m));
        bs->spi = (u16)(m->spi_base + runtime_member_spi_bonus(m));
        bs->agi = (u16)(m->agi_base + runtime_member_agi_bonus(m));
        bs->dead = (u8)(m->hp <= 0 || (m->status_flags & MD08_MEMBER_STATUS_KO) != 0);
        if (m->status_flags & MD08_MEMBER_STATUS_POISON) bs->poison_turns = 3;
        /* Resolve battle sprite asset_index by actor identity (spec_index); explicitly invalidate to 0xFF if absent. */
        bs->asset_index = 0xFFu;
        for (u8 a = 0; a < MD08_BATTLE_ACTOR_COUNT; a++) {
            if (md08_start_party_actor_spec_indices[a] == bs->spec_index) {
                bs->asset_index = a;
                break;
            }
        }
    }
    draw_battle_ui_frame(rt->resources.ui_vram_tile);
    rt->battle.ui_dirty = 1;
    render_battle_ui(rt);
    SYS_doVBlankProcess();
    VDP_setEnable(TRUE);
    return 1;
}

u8 battle_scene_step_frame(RuntimeState *rt, u16 joy) {
    rt->resources.md09_vblank_tick++;
    battle_step_frame(&rt->battle, joy, rt->prev_joy);
    u16 animation_id;
    u8 has_animation = battle_scene_requested_animation(&rt->battle, &animation_id);
    if (!has_animation) {
        if (rt->resources.md09_playing_animation_id != 0xFFFFu) {
            battle_scene_stop_md09_animation(rt);
        }
    } else {
        if (rt->resources.md09_playing_animation_id != animation_id) {
            battle_scene_stop_md09_animation(rt);
            rt->resources.md09_playing_animation_id = animation_id;
            rt->resources.md09_timing_dispatched_tick = 0xFFFFu;
            rt->resources.telemetry.md09_sprite_budget_exceeded = 0;
            rt->resources.telemetry.md09_last_error = MD09_ERR_NONE;
            Md09AnimationInfo animation;
            if (resource_md09_animation_info(animation_id, &animation)) {
                rt->battle.timer_frames = battle_scene_animation_action_ticks(
                    rt->battle.timer_frames, animation.duration_ticks);
            }
        }
        if (!rt->resources.md09_animation_finished
            && !rt->resources.telemetry.md09_atlas_load_failed) {
            Md09AnimationInfo animation;
            u16 frame_offset;
            u8 finished;
            if (!resource_md09_animation_info(animation_id, &animation)
                || !resource_md09_timeline_frame(
                    &animation,
                    rt->resources.md09_animation_elapsed_tick,
                    &frame_offset,
                    &finished
                )) {
                rt->resources.telemetry.md09_atlas_load_failed = 1;
                battle_scene_stop_md09_animation(rt);
                rt->resources.md09_playing_animation_id = animation_id;
                rt->resources.md09_animation_finished = 1;
            } else if (finished) {
#if defined(QA_PIXEL_PLANE)
                if (rt->resources.md09_frame_rendered) battle_scene_md09_clear_composite_plane();
#endif
                rt->resources.md09_frame_rendered = 0;
                rt->resources.md09_rendered_animation_id = 0xFFFFu;
                rt->resources.md09_rendered_frame_offset = 0xFFFFu;
                rt->resources.md09_animation_finished = 1;
            } else {
                if (rt->resources.md09_timing_dispatched_tick
                    != rt->resources.md09_animation_elapsed_tick) {
                    rt->resources.md09_timing_dispatched_tick =
                        rt->resources.md09_animation_elapsed_tick;
                    for (u16 i = 0; i < animation.timing_count; i++) {
                        Md09TimingInfo timing;
                        if (!resource_md09_timing_info(animation_id, i, &timing)
                            || !battle_scene_md09_timing_due(
                                timing.frame, rt->resources.md09_animation_elapsed_tick)) continue;
                        if ((timing.presence & 1u) != 0 && timing.se_name) {
                            (void)audio_play_md09_animation_se(
                                timing.se_name,
                                timing.se_volume,
                                timing.se_tempo,
                                timing.se_balance
                            );
                        }
                        if ((timing.presence & ((1u << 4) | (1u << 8)))
                                == ((1u << 4) | (1u << 8))
                            && (timing.flash_scope == 1 || timing.flash_scope == 2)
                            && timing.flash_power > 0
                            && timing.flash_red >= 0 && timing.flash_green >= 0
                            && timing.flash_blue >= 0) {
                            rt->resources.md09_screen_flash_active = 1;
                            rt->resources.md09_screen_flash_age = 0;
                            if (timing.flash_scope == 2) {
                                rt->resources.md09_screen_flash_pal_mask = 0x0Fu;
                            } else {
                                u8 party_target = battle_fsm_action_targets_party(&rt->battle);
                                rt->resources.md09_screen_flash_pal_mask =
                                    party_target ? (u8)(1u << PAL1) : (u8)(1u << PAL2);
                            }
                            rt->resources.md09_screen_flash_red =
                                timing.flash_red > 31 ? 31 : timing.flash_red;
                            rt->resources.md09_screen_flash_green =
                                timing.flash_green > 31 ? 31 : timing.flash_green;
                            rt->resources.md09_screen_flash_blue =
                                timing.flash_blue > 31 ? 31 : timing.flash_blue;
                            rt->resources.md09_screen_flash_power =
                                timing.flash_power > 31 ? 31 : timing.flash_power;
                        }
                        if (timing.screen_shake == 2) {
                            rt->resources.md09_screen_shake_ticks_left = 32;
                        }
                    }
                }
                u8 load_status = resource_load_md09_frame_tiles(
                    &rt->resources, animation_id, frame_offset);
                if (load_status == 0u) {
                    rt->resources.telemetry.md09_atlas_load_failed = 1;
                    rt->resources.telemetry.md09_last_error = MD09_ERR_ATLAS_VRAM;
                    battle_scene_stop_md09_animation(rt);
                    rt->resources.md09_playing_animation_id = animation_id;
                    rt->resources.md09_animation_finished = 1;
                } else if (load_status == 2u) {
                    /* Keep the action window open while an over-budget frame is uploading. */
                    if (rt->battle.timer_frames < 0xFFFFu) rt->battle.timer_frames++;
                } else if (load_status == 1u) {
                    if (!rt->resources.md09_frame_rendered
                        || rt->resources.md09_rendered_animation_id != animation_id
                        || rt->resources.md09_rendered_frame_offset != frame_offset) {
                        if (battle_scene_render_md09_frame(rt, animation_id, frame_offset)) {
                            rt->resources.md09_rendered_animation_id = animation_id;
                            rt->resources.md09_rendered_frame_offset = frame_offset;
                            rt->resources.md09_frame_rendered = 1;
#ifdef QA_AUTODEMO
                            resource_md09_debug_record_frame(frame_offset);
#endif
                        } else {
                            battle_scene_stop_md09_animation(rt);
                            rt->resources.md09_playing_animation_id = animation_id;
                            rt->resources.md09_animation_finished = 1;
                        }
                    }
                    if (!rt->resources.md09_animation_finished
                        && rt->resources.md09_animation_elapsed_tick < 0xFFFFu) {
                        rt->resources.md09_animation_elapsed_tick++;
                    }
                }
            }
        }
    }
    battle_scene_update_md09_screen_flash(rt);
    battle_scene_update_md09_screen_shake(rt);
    if (rt->battle.state == BATTLE_EXIT) {
        u8 any_alive = 0;
        for (u8 i = 0; i < rt->party.member_count && i < MD05_MAX_PARTY; i++) {
            if (rt->battle.party[i].active && rt->battle.party[i].hp > 0) any_alive = 1;
        }
        runtime_party_commit_battle_rewards(&rt->party, &rt->battle);
        return any_alive ? 1u : 2u; /* 1=explore, 2=SCENE_GAMEOVER */
    }
    render_battle_ui(rt);
#ifdef QA_OVERLAY
    char qa_probe[40];
    u8 qa_probe_len = md09_qa_append_text(qa_probe, 0u, sizeof(qa_probe), "QA L");
    qa_probe_len = md09_qa_append_u16(qa_probe, qa_probe_len, sizeof(qa_probe), resource_md09_debug_layout_end());
    qa_probe_len = md09_qa_append_text(qa_probe, qa_probe_len, sizeof(qa_probe), "/");
    qa_probe_len = md09_qa_append_u16(qa_probe, qa_probe_len, sizeof(qa_probe), resource_md09_debug_layout_limit());
    qa_probe_len = md09_qa_append_text(qa_probe, qa_probe_len, sizeof(qa_probe), " FIT");
    qa_probe_len = md09_qa_append_u16(qa_probe, qa_probe_len, sizeof(qa_probe), resource_md09_debug_layout_fits());
    qa_probe_len = md09_qa_append_text(qa_probe, qa_probe_len, sizeof(qa_probe), " C");
    (void)md09_qa_append_u16(qa_probe, qa_probe_len, sizeof(qa_probe), rt->resources.md09_animation_vram_capacity);
    VDP_drawTextBG(WINDOW, qa_probe, 1, 21);
    char qa_budget_probe[40];
    u8 qa_budget_len = md09_qa_append_text(qa_budget_probe, 0u, sizeof(qa_budget_probe), "VDP B");
    qa_budget_len = md09_qa_append_u16(qa_budget_probe, qa_budget_len, sizeof(qa_budget_probe), md09_qa_base_sprite_count);
    qa_budget_len = md09_qa_append_text(qa_budget_probe, qa_budget_len, sizeof(qa_budget_probe), " E");
    (void)md09_qa_append_u16(qa_budget_probe, qa_budget_len, sizeof(qa_budget_probe), md09_qa_effect_sprite_count);
    VDP_drawTextBG(WINDOW, qa_budget_probe, 1, 22);
#endif
    return 0;
}
#endif
