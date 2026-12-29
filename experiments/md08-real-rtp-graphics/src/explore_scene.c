#include "explore_scene.h"
#include "audio_mgr.h"
#include "event_sprite.h"
#include "persistence_mgr.h"
#include "resource_mgr.h"
#include "ui_renderer.h"

u8 explore_opposite_dir_bit(u8 dir_bit) {
    if (dir_bit == PASS_DOWN) return PASS_UP;
    if (dir_bit == PASS_UP) return PASS_DOWN;
    if (dir_bit == PASS_LEFT) return PASS_RIGHT;
    if (dir_bit == PASS_RIGHT) return PASS_LEFT;
    return 0;
}

u8 explore_can_step_collision(
    const u8 *collision,
    u16 map_logical_w,
    u16 map_logical_h,
    u16 lx,
    u16 ly,
    s8 dx,
    s8 dy,
    u8 out_bit
) {
    if (lx >= map_logical_w || ly >= map_logical_h) return 0;
    s16 nx = (s16)lx + dx;
    s16 ny = (s16)ly + dy;
    if (nx < 0 || ny < 0 || nx >= (s16)map_logical_w || ny >= (s16)map_logical_h) return 0;
    u8 in_bit = explore_opposite_dir_bit(out_bit);
    if (in_bit == 0) return 0;
    /* RM2K3 bidirectional rule: origin must allow leaving (out_bit) AND destination must allow entering (in_bit). */
    u8 src_mask = collision[ly * map_logical_w + lx];
    u8 dst_mask = collision[(u16)ny * map_logical_w + (u16)nx];
    return (u8)(((src_mask & out_bit) != 0) && ((dst_mask & in_bit) != 0));
}

void explore_calc_camera(
    s16 pixel_x,
    s16 pixel_y,
    u16 map_logical_w,
    u16 map_logical_h,
    s16 *out_cam_x,
    s16 *out_cam_y
) {
    s16 max_cx = (s16)(map_logical_w * MD_METATILE_PX) - MD_VIEW_W_PX;
    s16 max_cy = (s16)(map_logical_h * MD_METATILE_PX) - MD_VIEW_H_PX;
    if (max_cx < 0) max_cx = 0;
    if (max_cy < 0) max_cy = 0;

    s16 cx = pixel_x + 8 - (MD_VIEW_W_PX / 2);
    s16 cy = pixel_y + 8 - (MD_VIEW_H_PX / 2);
    if (cx < 0) cx = 0;
    if (cy < 0) cy = 0;
    if (cx > max_cx) cx = max_cx;
    if (cy > max_cy) cy = max_cy;
    *out_cam_x = cx;
    *out_cam_y = cy;
}

u8 explore_event_layer_is_in_front(u8 page_layer, u16 event_y, s16 hero_pixel_y) {
    if (page_layer == 2) return 1;
    if (page_layer == 0) return 0;
    return (u16)(event_y * MD_METATILE_PX) > (u16)hero_pixel_y;
}

u8 explore_step_tile_movement(ExploreState *explore) {
    if (!explore->moving) return 0;
    explore->pixel_x += explore->dir_x * MD_MOVE_SPEED_PX;
    explore->pixel_y += explore->dir_y * MD_MOVE_SPEED_PX;
    explore->walk_tick++;
    explore->move_px_rem -= MD_MOVE_SPEED_PX;
    if (explore->move_px_rem == 0) {
        explore->logical_x = (u16)((s16)explore->logical_x + explore->dir_x);
        explore->logical_y = (u16)((s16)explore->logical_y + explore->dir_y);
        explore->moving = 0;
    }
    return 1;
}

#if !defined(MD08_RUNTIME_HOST_TEST)
static u8 explore_can_move(const RuntimeState *rt, u16 lx, u16 ly, s8 dx, s8 dy, u8 dir_bit) {
    const Md03MapAsset *m = &md03_maps[rt->explore.map_index];
    s16 nx = (s16)lx + dx;
    s16 ny = (s16)ly + dy;
    if (nx < 0 || ny < 0 || nx >= (s16)m->logical_w || ny >= (s16)m->logical_h) return 0;
    if (vm_npc_blocks_tile(&rt->vm, (u16)nx, (u16)ny)) return 0;
    return explore_can_step_collision(m->collision, m->logical_w, m->logical_h, lx, ly, dx, dy, dir_bit);
}

static void apply_map_water_animation_frame(const RuntimeState *rt) {
    const Md03MapAsset *m = &md03_maps[rt->explore.map_index];
    for (u16 i = 0; i < m->water_anim_count; i++) {
        const Md03WaterAnimCell *cell = &m->water_anim[i];
        u16 px = cell->x * 2;
        u16 py = cell->y * 2;
        for (u16 q = 0; q < 4; q++) {
            u16 word = cell->frames[rt->resources.map_water_anim_frame][q];
            u16 attr = (word & 0xF800) | ((word & 0x07FF) + TILE_USER_INDEX);
            VDP_setTileMapXY(BG_B, attr, px + (q & 1), py + (q >> 1));
        }
    }
}

void explore_scene_update_camera(RuntimeState *rt) {
    const Md03MapAsset *m = &md03_maps[rt->explore.map_index];
    explore_calc_camera(
        rt->explore.pixel_x,
        rt->explore.pixel_y,
        m->logical_w,
        m->logical_h,
        &rt->explore.cam_x,
        &rt->explore.cam_y
    );

    VDP_setHorizontalScroll(BG_B, -rt->explore.cam_x);
    VDP_setVerticalScroll(BG_B, rt->explore.cam_y);
    VDP_setHorizontalScroll(BG_A, -rt->explore.cam_x);
    VDP_setVerticalScroll(BG_A, rt->explore.cam_y);
}

static void append_event_sprites(RuntimeState *rt, u8 in_front, u8 *sprite_index) {
    for (u8 i = 0; i < rt->vm.active_npc_count; i++) {
        s16 page_index = rt->vm.npcs[i].active_page_index;
        if (page_index < 0 || (u16)page_index >= MD04_PAGE_COUNT) continue;

        const Md04EventSpec *event = &md04_events[rt->vm.npcs[i].event_index];
        const Md04PageSpec *page = &md04_pages[page_index];
        EventSpriteSelection selection;
        if (event_sprite_resolve(
                page, md04_event_graphics, MD04_EVENT_GRAPHIC_COUNT, &selection
            )) {
            if (explore_event_layer_is_in_front(page->layer, event->y, rt->explore.pixel_y) != in_front) {
                continue;
            }
            const u8 sprite_slot = event->sprite_vram_slot;
            if (sprite_slot >= MD08_EVENT_SPRITE_SLOT_COUNT) continue;

            const s16 screen_x = (s16)(event->x * MD_METATILE_PX) - rt->explore.cam_x - 4;
            const s16 screen_y = (s16)(event->y * MD_METATILE_PX) - rt->explore.cam_y - 16;
            if (screen_x < -24 || screen_x >= MD_VIEW_W_PX || screen_y < -32 || screen_y >= MD_VIEW_H_PX) {
                continue;
            }
            if (rt->menu.page != MENU_NONE && screen_y + 32 > MENU_WINDOW_TOP_PX) {
                continue;
            }

            if (rt->resources.last_event_graphic_asset[sprite_slot] != selection.asset_id
                || rt->resources.last_event_graphic_frame[sprite_slot] != selection.frame_index) {
                const u16 tile = (u16)(rt->resources.event_sprite_vram_tile + (u16)sprite_slot * 12);
                /* Translucency is baked as deterministic checkerboard pixels; VDP sprites have no alpha. */
                VDP_loadTileData(
                    (const u32 *)md08_event_graphic_tiles[selection.asset_id][selection.frame_index],
                    tile, 12, DMA
                );
                resource_telemetry_record_dma(&rt->resources.telemetry, (u16)(12u * MD_VRAM_TILE_BYTES));
                rt->resources.last_event_graphic_asset[sprite_slot] = selection.asset_id;
                rt->resources.last_event_graphic_frame[sprite_slot] = selection.frame_index;
            }

            if (*sprite_index >= MD_MAX_HARDWARE_SPRITES) continue;

            u8 spr_prio = selection.vdp_priority;
            if (rt->explore.dialog_open && screen_y + 32 > 152) {
                spr_prio = 0;
            }
            const u16 attr = TILE_ATTR_FULL(
                PAL2, spr_prio, FALSE, FALSE,
                (u16)(rt->resources.event_sprite_vram_tile + (u16)sprite_slot * 12)
            );
            VDP_setSpriteFull(
                *sprite_index, screen_x, screen_y, SPRITE_SIZE(3, 4), attr,
                (u8)(*sprite_index + 1)
            );
            (*sprite_index)++;
            continue;
        }

        EventTileSpriteSelection tile_sel;
        if (!event_tile_sprite_resolve(
                page, md04_event_tile_graphics, MD04_EVENT_TILE_GRAPHIC_COUNT, &tile_sel
            )) {
            continue;
        }
        if (explore_event_layer_is_in_front(page->layer, event->y, rt->explore.pixel_y) != in_front) {
            continue;
        }

        const s16 screen_x = (s16)(event->x * MD_METATILE_PX) - rt->explore.cam_x;
        const s16 screen_y = (s16)(event->y * MD_METATILE_PX) - rt->explore.cam_y;
        if (screen_x < -16 || screen_x >= MD_VIEW_W_PX || screen_y < -16 || screen_y >= MD_VIEW_H_PX) {
            continue;
        }
        if (rt->menu.page != MENU_NONE && screen_y + 16 > MENU_WINDOW_TOP_PX) {
            continue;
        }
        if (*sprite_index >= MD_MAX_HARDWARE_SPRITES) continue;

        const u8 tile_pal = md08_event_tile_palettes[tile_sel.tile_asset_id] & 0x03;
        u8 tile_prio = tile_sel.vdp_priority;
        if (rt->explore.dialog_open && screen_y + 16 > 152) {
            tile_prio = 0;
        }
        const u16 attr = TILE_ATTR_FULL(
            tile_pal, tile_prio, FALSE, FALSE,
            (u16)(rt->resources.event_tile_vram_tile + (u16)tile_sel.tile_asset_id * 4)
        );
        VDP_setSpriteFull(
            *sprite_index, screen_x, screen_y, SPRITE_SIZE(2, 2), attr,
            (u8)(*sprite_index + 1)
        );
        (*sprite_index)++;
    }
}

static void append_event_pictures(RuntimeState *rt, u8 *sprite_index) {
#if MD08_PICTURE_COUNT > 0
    if (rt->resources.picture_vram_tile == 0 || rt->menu.page != MENU_NONE) return;
    /* In RM2K3 higher picture_id renders in front; on MD VDP lower sprite_index is in front. */
    u8 order[MD04_MAX_PICTURES];
    u8 count = 0;
    for (u8 i = 0; i < MD04_MAX_PICTURES; i++) {
        if (rt->vm.pictures[i].active) order[count++] = i;
    }
    for (u8 a = 0; a < count; a++) {
        for (u8 b = (u8)(a + 1u); b < count; b++) {
            if (rt->vm.pictures[order[b]].pic_id > rt->vm.pictures[order[a]].pic_id) {
                u8 tmp = order[a]; order[a] = order[b]; order[b] = tmp;
            }
        }
    }
    for (u8 oi = 0; oi < count; oi++) {
        const Md04PictureSlot *ps = &rt->vm.pictures[order[oi]];
        if (ps->str_id >= MD04_STRING_COUNT) continue;
        const char *pname = (const char *)&md04_string_blob[md04_string_offsets[ps->str_id]];
        for (u16 ai = 0; ai < MD08_PICTURE_COUNT; ai++) {
            const Md08PictureAssetDef *pa = &md08_picture_assets[ai];
            if (strcmp(pa->name, pname) != 0) continue;
            u16 first_t = md08_picture_chunks[pa->first_chunk].tile_offset;
            u16 total_t = 0u;
            for (u8 ci = 0; ci < pa->chunk_count; ci++) {
                const Md08PictureChunkDef *ch = &md08_picture_chunks[pa->first_chunk + ci];
                total_t = (u16)(total_t + (u16)ch->width_tiles * (u16)ch->height_tiles);
            }
            u8 vram_slot = (total_t <= 16u) ? 1u : 0u;
            u16 base_vram = resource_ensure_picture_vram(&rt->resources, vram_slot, ai, first_t, total_t);
            if (base_vram == 0u) break;
            s16 base_x = (s16)(ps->x - (s16)(pa->width_px / 2u));
            s16 base_y = (s16)(ps->y - (s16)(pa->height_px / 2u));
            for (u8 ci = 0; ci < pa->chunk_count && *sprite_index < MD_MAX_HARDWARE_SPRITES; ci++) {
                const Md08PictureChunkDef *ch = &md08_picture_chunks[pa->first_chunk + ci];
                u16 rel_t = (u16)(ch->tile_offset - first_t);
                VDP_setSpriteFull(
                    *sprite_index,
                    (s16)(base_x + ch->x_px),
                    (s16)(base_y + ch->y_px),
                    SPRITE_SIZE(ch->width_tiles, ch->height_tiles),
                    TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, (u16)(base_vram + rel_t)),
                    (u8)(*sprite_index + 1u)
                );
                (*sprite_index)++;
            }
            break;
        }
    }
#else
    (void)rt;
    (void)sprite_index;
#endif
}

void explore_scene_update_sprites_and_hud(RuntimeState *rt) {
    /* P2.27.1: In Shop Buy/Sell, display the 1..4 real CharSet 24x32 party thumbnails inside shop_party_box. */
    if (rt->menu.page == MENU_SHOP_BUY || rt->menu.page == MENU_SHOP_SELL) {
#if MD08_SHOP_THUMB_COUNT > 0
        u8 spr_idx = 0;
        Md08UiBox pbx = md08_ui_layout.shop_party_box;
        for (u8 m = 0; m < rt->party.member_count && m < MD05_MAX_PARTY; m++) {
            const Md08ActorDbEntry *mdb = runtime_actor_db_for(&rt->party.members[m]);
            if (!mdb || mdb->char_thumb_slot >= MD08_SHOP_THUMB_COUNT) continue;
            u16 base_vram = (u16)(rt->resources.face_vram_tile + (u16)m * MD08_SHOP_THUMB_TILES);
            u8 cache_tag = (u8)(0x80u | mdb->char_thumb_slot);
            if (rt->resources.loaded_face_rom_slot[m] != cache_tag) {
                VDP_loadTileData(
                    (const u32 *)md08_shop_thumb_tiles[mdb->char_thumb_slot],
                    base_vram,
                    MD08_SHOP_THUMB_TILES,
                    DMA
                );
                resource_telemetry_record_dma(&rt->resources.telemetry, (u16)(MD08_SHOP_THUMB_TILES * MD_VRAM_TILE_BYTES));
                rt->resources.loaded_face_rom_slot[m] = cache_tag;
            }
            s16 sx = (s16)((pbx.x + 1u) * 8u + m * 28u);
            s16 sy = (s16)((pbx.y + 1u) * 8u);
            VDP_setSpriteFull(
                spr_idx,
                sx,
                sy,
                SPRITE_SIZE(3, 4),
                TILE_ATTR_FULL(PAL2, TRUE, FALSE, FALSE, base_vram),
                (u8)(spr_idx + 1u)
            );
            spr_idx++;
        }
        resource_telemetry_record_sprites(&rt->resources.telemetry, spr_idx);
        if (spr_idx > 0) {
            VDP_setSpriteLink((u8)(spr_idx - 1u), 0);
            VDP_updateSprites(spr_idx, DMA);
            resource_telemetry_record_dma(&rt->resources.telemetry, (u16)((u16)spr_idx * MD_SAT_ENTRY_BYTES));
        } else {
            VDP_clearSprites();
            VDP_updateSprites(0, DMA);
        }
#else
        VDP_clearSprites();
        VDP_updateSprites(0, DMA);
#endif
        return;
    }

    static const u8 walk_seq[4] = { 0, 1, 2, 1 };
    u8 pat = rt->explore.moving ? walk_seq[(rt->explore.walk_tick >> 2) & 3] : 1;
    u8 frame_idx = (u8)(rt->explore.facing_dir * 3 + pat);
    if (frame_idx != rt->resources.last_hero_frame) {
        VDP_loadTileData((const u32 *)md08_hero_anim_tiles[frame_idx], rt->resources.hero_vram_tile, 12, DMA);
        resource_telemetry_record_dma(&rt->resources.telemetry, (u16)(12u * MD_VRAM_TILE_BYTES));
        rt->resources.last_hero_frame = frame_idx;
    }

    u8 spr_idx = 0;
    append_event_pictures(rt, &spr_idx);
    append_event_sprites(rt, 1, &spr_idx);
    s16 hero_sy = rt->explore.pixel_y - rt->explore.cam_y - 16;
    if (rt->menu.page == MENU_NONE || hero_sy + 32 <= MENU_WINDOW_TOP_PX) {
        VDP_setSpriteFull(
            spr_idx,
            rt->explore.pixel_x - rt->explore.cam_x - 4,
            hero_sy,
            SPRITE_SIZE(3, 4),
            TILE_ATTR_FULL(PAL2, 0, FALSE, FALSE, rt->resources.hero_vram_tile),
            (u8)(spr_idx + 1)
        );
        spr_idx++;
    }
    append_event_sprites(rt, 0, &spr_idx);
    resource_telemetry_record_sprites(&rt->resources.telemetry, spr_idx);
    if (spr_idx > 0) {
        VDP_setSpriteLink(spr_idx - 1, 0);
        VDP_updateSprites(spr_idx, DMA);
        resource_telemetry_record_dma(&rt->resources.telemetry, (u16)((u16)spr_idx * MD_SAT_ENTRY_BYTES));
    } else {
        VDP_clearSprites();
        VDP_updateSprites(0, DMA);
        resource_telemetry_record_dma(&rt->resources.telemetry, MD_SAT_ENTRY_BYTES);
    }

    ui_render_explore_hud(rt);
}

static void apply_explore_screen_tint(RuntimeState *rt) {
    if (!rt->vm.tint_dirty) return;
    rt->vm.tint_dirty = 0;
    if (rt->vm.tint_r == 100 && rt->vm.tint_g == 100 && rt->vm.tint_b == 100) {
        PAL_setPalette(PAL0, md08_explore_pal0, DMA);
        PAL_setPalette(PAL1, md08_explore_pal1, DMA);
        PAL_setPalette(PAL2, md08_explore_pal2, DMA);
        resource_telemetry_record_dma(&rt->resources.telemetry, (u16)(3u * MD_CRAM_PALETTE_BYTES));
        return;
    }
    const u16 *src_pals[3] = { md08_explore_pal0, md08_explore_pal1, md08_explore_pal2 };
    u16 tinted[16];
    for (u8 p = 0; p < 3; p++) {
        tinted[0] = src_pals[p][0];
        for (u8 i = 1; i < 16; i++) {
            tinted[i] = vm_apply_bgr9_tint(src_pals[p][i], rt->vm.tint_r, rt->vm.tint_g, rt->vm.tint_b);
        }
        PAL_setPalette(p, tinted, DMA);
    }
    resource_telemetry_record_dma(&rt->resources.telemetry, (u16)(3u * MD_CRAM_PALETTE_BYTES));
}

static void set_menu_backdrop(const RuntimeState *rt, u8 enable) {
    const Md03MapAsset *m = &md03_maps[rt->explore.map_index];
    const u16 *bg_b_src = m->bg_b;
    u16 sx = (u16)(rt->explore.cam_x >> 3);
    u16 sy = (u16)(rt->explore.cam_y >> 3);
    u16 bg_attr = TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, rt->resources.ui_vram_tile + UI_TILE_BG);
    for (u16 row = MENU_WINDOW_TOP_TILE; row < 28; row++) {
        u16 py = sy + row;
        if (py >= m->phys_h) break;
        for (u16 col = 0; col < 41; col++) {
            u16 px = sx + col;
            if (px >= m->phys_w) break;
            if (enable) {
                VDP_setTileMapXY(BG_B, bg_attr, px, py);
            } else {
                u16 wb = bg_b_src[py * m->phys_w + px];
                u16 attr = (wb != 0) ? ((wb & 0xF800) | ((wb & 0x07FF) + TILE_USER_INDEX)) : 0;
                VDP_setTileMapXY(BG_B, attr, px, py);
            }
        }
    }
}

static void open_menu_page(RuntimeState *rt, MenuPage initial_page, u8 from_event) {
    if (rt->explore.dialog_open) {
        rt->explore.dialog_open = 0;
#ifdef QA_SHOW_EXPLORE_HUD
        VDP_setWindowVPos(FALSE, 6);
#else
        VDP_setWindowVPos(FALSE, 0);
#endif
    }
    rt->menu.page = initial_page;
    rt->menu.cursor = 0;
    rt->menu.msg[0] = '\0';
    rt->menu.dirty = 1;
    rt->menu.event_menu_active = from_event;
    set_menu_backdrop(rt, 1);
    VDP_setWindowVPos(TRUE, MENU_WINDOW_TOP_TILE);
    explore_scene_update_sprites_and_hud(rt);
    audio_play_sfx(BSFX_CONFIRM);
    ui_render_menu_window(rt);
}

static void close_menu(RuntimeState *rt) {
    rt->menu.page = MENU_NONE;
    if (rt->menu.event_menu_active) {
        rt->menu.event_menu_active = 0;
        vm_resume_after_menu(&rt->vm);
    }
    ui_set_face_palette(rt, 0);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    set_menu_backdrop(rt, 0);
    apply_map_water_animation_frame(rt);
#ifdef QA_SHOW_EXPLORE_HUD
    VDP_setWindowVPos(FALSE, 6);
#else
    VDP_setWindowVPos(FALSE, 0);
#endif
    explore_scene_update_sprites_and_hud(rt);
}

static u8 find_cmd_cursor(u8 kind) {
    for (u8 i = 0; i < MD08_MENU_CMD_COUNT; i++) {
        if (md08_menu_commands[i].kind == kind) return i;
    }
    return 0;
}

static void return_to_root(RuntimeState *rt, u8 cmd_kind) {
    rt->menu.page = MENU_ROOT;
    rt->menu.cursor = find_cmd_cursor(cmd_kind);
    rt->menu.scroll = 0;
    rt->menu.order_first_slot = 0xFF;
    rt->menu.msg[0] = '\0';
    rt->menu.dirty = 1;
}

static u8 step_menu_input(RuntimeState *rt, u16 edge) {
    u8 up = (edge & BUTTON_UP) != 0;
    u8 down = (edge & BUTTON_DOWN) != 0;
    u8 left = (edge & BUTTON_LEFT) != 0;
    u8 right = (edge & BUTTON_RIGHT) != 0;
    u8 confirm = (edge & (BUTTON_A | BUTTON_C)) != 0;
    u8 cancel = (edge & BUTTON_B) != 0;
    u8 start_btn = (edge & BUTTON_START) != 0;

    if (start_btn && !rt->menu.event_menu_active) {
        audio_play_sfx(BSFX_CANCEL);
        close_menu(rt);
        return 0;
    }

    /* === MENU_ROOT (Data-Driven RM2K3 Commands) === */
    if (rt->menu.page == MENU_ROOT) {
        u8 max_cmd = (MD08_MENU_CMD_COUNT > 0) ? (u8)(MD08_MENU_CMD_COUNT - 1u) : 0u;
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            close_menu(rt);
            return 0;
        }
        if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_cmd) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm && rt->menu.cursor < MD08_MENU_CMD_COUNT) {
            u8 kind = md08_menu_commands[rt->menu.cursor].kind;
            rt->menu.msg[0] = '\0';
            if (kind == MD_MENU_CMD_ITEM) {
                rt->menu.page = MENU_ITEM;
                rt->menu.cursor = 0;
                rt->menu.scroll = 0;
                audio_play_sfx(BSFX_CONFIRM);
            } else if (kind == MD_MENU_CMD_SAVE) {
                rt->menu.page = MENU_SAVE;
                rt->menu.cursor = 0;
                audio_play_sfx(BSFX_CONFIRM);
            } else if (kind == MD_MENU_CMD_WAIT) {
                rt->party.wait_mode ^= 1u;
                audio_play_sfx(BSFX_CONFIRM);
            } else if (kind == MD_MENU_CMD_ORDER) {
                rt->menu.page = MENU_ORDER;
                rt->menu.cursor = 0;
                rt->menu.order_first_slot = 0xFF;
                audio_play_sfx(BSFX_CONFIRM);
            } else if (kind == MD_MENU_CMD_QUIT) {
                audio_play_sfx(BSFX_CONFIRM);
                close_menu(rt);
                return 2; /* Transition to SCENE_TITLE */
            } else if (kind == MD_MENU_CMD_SKILL || kind == MD_MENU_CMD_EQUIP
                       || kind == MD_MENU_CMD_STATUS || kind == MD_MENU_CMD_ROW) {
                rt->menu.pending_cmd_kind = kind;
                if (rt->party.member_count <= 1u && kind != MD_MENU_CMD_ROW) {
                    rt->menu.selected_member = 0;
                    rt->menu.cursor = 0;
                    rt->menu.scroll = 0;
                    rt->menu.page = (kind == MD_MENU_CMD_SKILL) ? MENU_SKILL
                        : (kind == MD_MENU_CMD_EQUIP) ? MENU_EQUIP : MENU_STATUS;
                } else {
                    rt->menu.page = MENU_PICK_ACTOR;
                    rt->menu.cursor = rt->menu.selected_member < rt->party.member_count ? rt->menu.selected_member : 0u;
                }
                audio_play_sfx(BSFX_CONFIRM);
            }
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_PICK_ACTOR) {
        u8 max_m = (rt->party.member_count > 0) ? (u8)(rt->party.member_count - 1u) : 0u;
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            return_to_root(rt, rt->menu.pending_cmd_kind);
        } else if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_m) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            rt->menu.selected_member = rt->menu.cursor;
            audio_play_sfx(BSFX_CONFIRM);
            if (rt->menu.pending_cmd_kind == MD_MENU_CMD_ROW) {
                runtime_party_toggle_row(&rt->party, rt->menu.selected_member);
                rt->menu.dirty = 1;
            } else {
                rt->menu.cursor = 0;
                rt->menu.scroll = 0;
                rt->menu.msg[0] = '\0';
                rt->menu.page = (rt->menu.pending_cmd_kind == MD_MENU_CMD_SKILL) ? MENU_SKILL
                    : (rt->menu.pending_cmd_kind == MD_MENU_CMD_EQUIP) ? MENU_EQUIP : MENU_STATUS;
                rt->menu.dirty = 1;
            }
        }
    } else if (rt->menu.page == MENU_ORDER) {
        u8 max_m = (rt->party.member_count > 0) ? (u8)(rt->party.member_count - 1u) : 0u;
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            if (rt->menu.order_first_slot != 0xFF) {
                rt->menu.order_first_slot = 0xFF;
                rt->menu.dirty = 1;
            } else {
                return_to_root(rt, MD_MENU_CMD_ORDER);
            }
        } else if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_m) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            if (rt->menu.order_first_slot == 0xFF) {
                rt->menu.order_first_slot = rt->menu.cursor;
                audio_play_sfx(BSFX_CONFIRM);
            } else {
                runtime_party_swap_order(&rt->party, rt->menu.order_first_slot, rt->menu.cursor);
                rt->menu.order_first_slot = 0xFF;
                audio_play_sfx(BSFX_CONFIRM);
            }
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_ITEM_TARGET) {
        u8 max_m = (rt->party.member_count > 0) ? (u8)(rt->party.member_count - 1u) : 0u;
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            rt->menu.page = MENU_ITEM;
            rt->menu.cursor = 0;
            rt->menu.scroll = 0;
            rt->menu.msg[0] = '\0';
            rt->menu.dirty = 1;
        } else if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_m) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            if (runtime_party_use_item_on(&rt->party, rt->menu.pending_item_idx, rt->menu.cursor, rt->menu.msg)) {
                audio_play_sfx(BSFX_HEAL);
            } else {
                audio_play_sfx(BSFX_ERROR);
            }
            if (rt->party.inv_qty[rt->menu.pending_item_idx] == 0) {
                rt->menu.page = MENU_ITEM;
                rt->menu.cursor = 0;
                rt->menu.scroll = 0;
            }
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_SKILL_TARGET) {
        u8 max_m = (rt->party.member_count > 0) ? (u8)(rt->party.member_count - 1u) : 0u;
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            rt->menu.page = MENU_SKILL;
            rt->menu.cursor = 0;
            rt->menu.scroll = 0;
            rt->menu.msg[0] = '\0';
            rt->menu.dirty = 1;
        } else if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_m) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            if (runtime_party_cast_field_skill_on(
                    &rt->party, rt->menu.selected_member, &md05_skills[rt->menu.pending_skill_id], rt->menu.cursor, rt->menu.msg)) {
                audio_play_sfx(BSFX_HEAL);
            } else {
                audio_play_sfx(BSFX_ERROR);
            }
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_STATUS) {
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            return_to_root(rt, MD_MENU_CMD_STATUS);
        } else if (left && rt->party.member_count > 1u) {
            rt->menu.selected_member = (u8)((rt->menu.selected_member + rt->party.member_count - 1u) % rt->party.member_count);
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (right && rt->party.member_count > 1u) {
            rt->menu.selected_member = (u8)((rt->menu.selected_member + 1u) % rt->party.member_count);
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_EQUIP_PICK) {
        u8 cand[MD08_MAX_RUNTIME_INV];
        u8 count = runtime_party_collect_member_slot_items(
            &rt->party, rt->menu.selected_member, rt->menu.equip_slot, cand, (u8)MD08_MAX_RUNTIME_INV
        );
        u8 max_cur = count;
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            rt->menu.page = MENU_EQUIP;
            rt->menu.cursor = rt->menu.equip_slot;
            rt->menu.scroll = 0;
            rt->menu.msg[0] = '\0';
            rt->menu.dirty = 1;
        } else if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_cur) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            u8 item_idx = (rt->menu.cursor == 0) ? 0xFF : cand[rt->menu.cursor - 1u];
            if (runtime_party_equip_member_slot(&rt->party, rt->menu.selected_member, rt->menu.equip_slot, item_idx, rt->menu.msg)) {
                audio_play_sfx(BSFX_CONFIRM);
            } else {
                audio_play_sfx(BSFX_ERROR);
            }
            rt->menu.page = MENU_EQUIP;
            rt->menu.cursor = rt->menu.equip_slot;
            rt->menu.scroll = 0;
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_SHOP) {
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            close_menu(rt);
            return 0;
        } else if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < 2u) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            if (rt->menu.cursor == 0) {
                rt->menu.page = MENU_SHOP_BUY;
                rt->menu.cursor = 0;
                rt->menu.scroll = 0;
                audio_play_sfx(BSFX_CONFIRM);
            } else if (rt->menu.cursor == 1) {
                rt->menu.page = MENU_SHOP_SELL;
                rt->menu.cursor = 0;
                rt->menu.scroll = 0;
                audio_play_sfx(BSFX_CONFIRM);
            } else {
                audio_play_sfx(BSFX_CANCEL);
                close_menu(rt);
                return 0;
            }
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_SHOP_BUY || rt->menu.page == MENU_SHOP_SELL) {
        u8 list[MD08_MAX_RUNTIME_INV];
        u8 count = (rt->menu.page == MENU_SHOP_BUY)
            ? rt->menu.shop_goods_count
            : runtime_party_collect_inventory_items(&rt->party, list, (u8)MD08_MAX_RUNTIME_INV);
        if (rt->menu.page == MENU_SHOP_BUY) {
            for (u8 i = 0; i < count; i++) list[i] = rt->menu.shop_goods[i];
        }
        u8 max_cur = (count > 0) ? (u8)(count - 1u) : 0u;
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            rt->menu.page = MENU_SHOP;
            rt->menu.cursor = 0;
            rt->menu.scroll = 0;
            rt->menu.msg[0] = '\0';
            rt->menu.dirty = 1;
        } else if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_cur) {
            rt->menu.cursor++;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm && count > 0 && rt->menu.cursor < count) {
            u8 ok = (rt->menu.page == MENU_SHOP_BUY)
                ? runtime_shop_buy(&rt->party, list[rt->menu.cursor], rt->menu.msg)
                : runtime_shop_sell(&rt->party, list[rt->menu.cursor], rt->menu.msg);
            audio_play_sfx(ok ? BSFX_CONFIRM : BSFX_ERROR);
            rt->menu.dirty = 1;
        }
    } else if (rt->menu.page == MENU_INN) {
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            close_menu(rt);
            return 0;
        } else if ((up && rt->menu.cursor > 0) || (down && rt->menu.cursor == 0)) {
            rt->menu.cursor ^= 1u;
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            if (rt->menu.cursor == 0) {
                u8 ok = runtime_inn_rest(&rt->party, rt->menu.inn_price, rt->menu.msg);
                audio_play_sfx(ok ? BSFX_HEAL : BSFX_ERROR);
                rt->menu.dirty = 1;
            } else {
                audio_play_sfx(BSFX_CANCEL);
                close_menu(rt);
                return 0;
            }
        }
    } else {
        if (cancel) {
            audio_play_sfx(BSFX_CANCEL);
            if (rt->menu.event_menu_active) {
                close_menu(rt);
            } else {
                u8 ret_kind = MD_MENU_CMD_ITEM;
                if (rt->menu.page == MENU_SKILL) ret_kind = MD_MENU_CMD_SKILL;
                else if (rt->menu.page == MENU_EQUIP) ret_kind = MD_MENU_CMD_EQUIP;
                else if (rt->menu.page == MENU_SAVE) ret_kind = MD_MENU_CMD_SAVE;
                return_to_root(rt, ret_kind);
            }
            return 0;
        }
        u8 max_cur = 0;
        u8 items[MD08_MAX_RUNTIME_INV];
        u8 inv_count = 0;
        u8 sel_m = (rt->menu.selected_member < rt->party.member_count) ? rt->menu.selected_member : 0u;
        const Md05ActorSpec *actor = &md05_actors[
            rt->party.members[sel_m].actor_spec_index < MD05_ACTOR_COUNT
                ? rt->party.members[sel_m].actor_spec_index : 0u
        ];
        if (rt->menu.page == MENU_ITEM) {
            inv_count = runtime_party_collect_inventory_items(&rt->party, items, (u8)MD08_MAX_RUNTIME_INV);
            max_cur = (inv_count > 0) ? (u8)(inv_count - 1u) : 0u;
        } else if (rt->menu.page == MENU_SKILL) {
            max_cur = (actor->skill_count > 0) ? (u8)(actor->skill_count - 1u) : 0u;
        } else if (rt->menu.page == MENU_EQUIP) {
            max_cur = MD07_EQUIP_SLOT_COUNT - 1u;
        } else if (rt->menu.page == MENU_SAVE || rt->menu.page == MENU_LOAD) {
            max_cur = MD08_SRAM_SLOTS - 1u;
        }

        u8 left = (u8)((edge & BUTTON_LEFT) != 0);
        u8 right = (u8)((edge & BUTTON_RIGHT) != 0);
        if (rt->menu.page == MENU_ITEM) {
            if (left && rt->menu.cursor > 0) {
                rt->menu.cursor--;
                rt->menu.msg[0] = '\0';
                audio_play_sfx(BSFX_CURSOR);
                rt->menu.dirty = 1;
            } else if (right && rt->menu.cursor < max_cur) {
                rt->menu.cursor++;
                rt->menu.msg[0] = '\0';
                audio_play_sfx(BSFX_CURSOR);
                rt->menu.dirty = 1;
            } else if (up && rt->menu.cursor >= 2u) {
                rt->menu.cursor -= 2u;
                rt->menu.msg[0] = '\0';
                audio_play_sfx(BSFX_CURSOR);
                rt->menu.dirty = 1;
            } else if (down && (u8)(rt->menu.cursor + 2u) <= max_cur) {
                rt->menu.cursor += 2u;
                rt->menu.msg[0] = '\0';
                audio_play_sfx(BSFX_CURSOR);
                rt->menu.dirty = 1;
            } else if (confirm) {
                if (inv_count > 0 && rt->menu.cursor < inv_count) {
                    u8 it_idx = items[rt->menu.cursor];
                    if (md08_ldb_items[it_idx].kind == ITEM_KIND_MEDICINE) {
                        rt->menu.pending_item_idx = it_idx;
                        rt->menu.page = MENU_ITEM_TARGET;
                        rt->menu.cursor = 0;
                        rt->menu.msg[0] = '\0';
                        audio_play_sfx(BSFX_CONFIRM);
                    } else {
                        sprintf(rt->menu.msg, "Use EQUIP for %.16s", md08_ldb_items[it_idx].name);
                        audio_play_sfx(BSFX_ERROR);
                    }
                }
                rt->menu.dirty = 1;
            }
            if (rt->menu.dirty) ui_render_menu_window(rt);
            return 0;
        }
        if (up && rt->menu.cursor > 0) {
            rt->menu.cursor--;
            rt->menu.msg[0] = '\0';
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (down && rt->menu.cursor < max_cur) {
            rt->menu.cursor++;
            rt->menu.msg[0] = '\0';
            audio_play_sfx(BSFX_CURSOR);
            rt->menu.dirty = 1;
        } else if (confirm) {
            if (rt->menu.page == MENU_ITEM) {
                if (inv_count > 0 && rt->menu.cursor < inv_count) {
                    u8 it_idx = items[rt->menu.cursor];
                    if (md08_ldb_items[it_idx].kind == ITEM_KIND_MEDICINE) {
                        rt->menu.pending_item_idx = it_idx;
                        rt->menu.page = MENU_ITEM_TARGET;
                        rt->menu.cursor = 0;
                        rt->menu.msg[0] = '\0';
                        audio_play_sfx(BSFX_CONFIRM);
                    } else {
                        sprintf(rt->menu.msg, "Use EQUIP for %.16s", md08_ldb_items[it_idx].name);
                        audio_play_sfx(BSFX_ERROR);
                    }
                }
            } else if (rt->menu.page == MENU_EQUIP) {
                rt->menu.equip_slot = rt->menu.cursor;
                rt->menu.page = MENU_EQUIP_PICK;
                rt->menu.cursor = 0;
                rt->menu.scroll = 0;
                rt->menu.msg[0] = '\0';
                audio_play_sfx(BSFX_CONFIRM);
            } else if (rt->menu.page == MENU_SKILL) {
                if (rt->menu.cursor < actor->skill_count) {
                    u16 sk_id = actor->skill_indices[rt->menu.cursor];
                    if (md05_skills[sk_id].is_heal) {
                        rt->menu.pending_skill_id = sk_id;
                        rt->menu.page = MENU_SKILL_TARGET;
                        rt->menu.cursor = 0;
                        rt->menu.msg[0] = '\0';
                        audio_play_sfx(BSFX_CONFIRM);
                    } else {
                        sprintf(rt->menu.msg, "%.14s: battle only!", md05_skills[sk_id].name);
                        audio_play_sfx(BSFX_ERROR);
                    }
                }
            } else if (rt->menu.page == MENU_SAVE) {
                persistence_save_slot(rt, rt->menu.cursor);
            } else if (rt->menu.page == MENU_LOAD) {
                if (persistence_load_slot(rt, rt->menu.cursor) == SRAM_OK) {
                    explore_scene_update_camera(rt);
                    explore_scene_update_sprites_and_hud(rt);
                }
            }
            rt->menu.dirty = 1;
        }
    }
    ui_render_menu_window(rt);
    return 0;
}

void explore_scene_enter(RuntimeState *rt) {
    rt->scene = SCENE_EXPLORE;
    audio_play_scene_bgm(&rt->audio, SCENE_EXPLORE);

    SYS_doVBlankProcess();
    VDP_setEnable(FALSE);
    VDP_clearSprites();
    VDP_updateSprites(0, DMA);
    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
#ifdef QA_SHOW_EXPLORE_HUD
    VDP_setWindowVPos(FALSE, 6);
#else
    VDP_setWindowVPos(FALSE, 0);
#endif
    VDP_setTextPalette(PAL3);
    VDP_setTextPriority(TRUE);

    if (!resource_load_explore_vram(&rt->resources)) {
        SYS_doVBlankProcess();
        VDP_setEnable(TRUE);
        return;
    }

    const Md03MapAsset *m = &md03_maps[rt->explore.map_index];
    const u16 *bg_b_src = m->bg_b;
    const u16 *bg_a_src = m->bg_a;
    for (u16 py = 0; py < m->phys_h; py++) {
        for (u16 px = 0; px < m->phys_w; px++) {
            u16 off = py * m->phys_w + px;
            u16 wb = bg_b_src[off];
            if (wb != 0) {
                VDP_setTileMapXY(BG_B, (wb & 0xF800) | ((wb & 0x07FF) + TILE_USER_INDEX), px, py);
            }
            u16 wa = bg_a_src[off];
            if (wa != 0) {
                VDP_setTileMapXY(BG_A, (wa & 0xF800) | ((wa & 0x07FF) + TILE_USER_INDEX), px, py);
            }
        }
    }
    for (u16 i = 0; i < MD08_MAP_ANIM_CELL_COUNT; i++) {
        const Md08MapAnimCell *cell = &md08_map_anim_cells[i];
        u16 px = cell->x * 2;
        u16 py = cell->y * 2;
        u16 tile = rt->resources.map_c_anim_vram_tile + cell->block * 4;
        for (u8 quadrant = 0; quadrant < 4; quadrant++) {
            u16 qx = px + (quadrant & 1);
            u16 qy = py + (quadrant >> 1);
            u16 attributes = cell->attributes[quadrant] & 0xF800;
            u16 tile_index = (tile + quadrant) & 0x07FF;
            VDP_setTileMapXY(BG_B, attributes | tile_index, qx, qy);
        }
    }
    apply_map_water_animation_frame(rt);

    rt->explore.dialog_open = 0;
    rt->menu.page = MENU_NONE;
    vm_refresh_map_npcs(&rt->vm, rt->explore.map_index);
    explore_scene_update_camera(rt);
    explore_scene_update_sprites_and_hud(rt);
    SYS_doVBlankProcess();
    VDP_setEnable(TRUE);
}

void explore_scene_step_animations(RuntimeState *rt) {
    if (MD08_MAP_ANIM_BLOCK_MASK == 0 && md03_maps[rt->explore.map_index].water_anim_count == 0) {
        return;
    }
    if (++rt->resources.map_c_anim_tick >= 6) {
        rt->resources.map_c_anim_tick = 0;
        rt->resources.map_c_anim_frame = (rt->resources.map_c_anim_frame + 1) & 3;
        resource_load_map_c_animation_frame(&rt->resources);
        rt->resources.map_water_anim_frame = (rt->resources.map_water_anim_frame + 1) % 3;
        apply_map_water_animation_frame(rt);
    }
}

u8 explore_scene_step_frame(RuntimeState *rt, u16 joy, u16 edge) {
    if (rt->menu.page != MENU_NONE) {
        return step_menu_input(rt, edge);
    }

    vm_step_frame(&rt->vm, joy, rt->prev_joy);
    /* Drain real RM2K3 event side-effects (ChangeGold, ChangeItems, FullHeal, CallShop, OpenMenu). */
    if (rt->vm.pending_gold_delta != 0) {
        s32 next_g = (s32)rt->party.gold + rt->vm.pending_gold_delta;
        rt->party.gold = (next_g > 0) ? (u32)next_g : 0u;
        rt->vm.pending_gold_delta = 0;
    }
    if (rt->vm.pending_item_op_count > 0) {
        for (u8 i = 0; i < rt->vm.pending_item_op_count; i++) {
            runtime_party_add_item_by_id(&rt->party, rt->vm.pending_item_ids[i], rt->vm.pending_item_deltas[i]);
        }
        rt->vm.pending_item_op_count = 0;
    }
    if (rt->vm.pending_full_heal) {
        runtime_party_full_heal(&rt->party);
        rt->vm.pending_full_heal = 0;
    }
    if (rt->vm.pending_shop_count > 0) {
        u8 gc = 0;
        for (u8 i = 0; i < rt->vm.pending_shop_count && gc < 12u; i++) {
            u16 gid = rt->vm.pending_shop_goods[i];
            for (u8 j = 0; j < MD08_LDB_ITEM_COUNT; j++) {
                if (md08_ldb_items[j].id == gid) {
                    rt->menu.shop_goods[gc++] = j;
                    break;
                }
            }
        }
        rt->menu.shop_goods_count = gc;
        rt->vm.pending_shop_count = 0;
        rt->vm.state = VM_STATE_WAIT_MENU;
        open_menu_page(rt, MENU_SHOP, 1);
        return 0;
    }
    if (rt->vm.pending_inn_active) {
        rt->menu.inn_price = rt->vm.pending_inn_price;
        rt->vm.pending_inn_active = 0;
        rt->vm.state = VM_STATE_WAIT_MENU;
        open_menu_page(rt, MENU_INN, 1);
        return 0;
    }
    if (rt->vm.pending_battle_active) {
        rt->vm.pending_battle_active = 0;
        return 1; /* Enter SCENE_BATTLE triggered by real CallBattle (10710) event */
    }
    if (rt->vm.pending_open_main_menu) {
        rt->vm.pending_open_main_menu = 0;
        rt->vm.state = VM_STATE_WAIT_MENU;
        open_menu_page(rt, MENU_ROOT, 1);
        return 0;
    }
    if (rt->vm.state_dirty) {
        vm_refresh_map_npcs(&rt->vm, rt->explore.map_index);
        explore_scene_update_sprites_and_hud(rt);
    }
    apply_explore_screen_tint(rt);

    if (rt->vm.state == VM_STATE_OPEN_SAVE_MENU) {
        rt->vm.state = VM_STATE_WAIT_MENU;
        open_menu_page(rt, MENU_SAVE, 1);
        return 0;
    }
    if (rt->vm.state == VM_STATE_OPEN_LOAD_MENU) {
        rt->vm.state = VM_STATE_WAIT_MENU;
        open_menu_page(rt, MENU_LOAD, 1);
        return 0;
    }
    if (rt->vm.state == VM_STATE_WAIT_MENU) {
        /* The menu owns input until close_menu resumes the event VM. */
        return 0;
    }
    if (vm_get_switch(&rt->vm, 1)) {
        vm_set_switch(&rt->vm, 1, 0);
        return 1;
    }

    if (rt->vm.state == VM_STATE_IDLE) {
        if (rt->explore.dialog_open) ui_render_dialog_window(rt);

        /* RM2K3 AutoStart (trigger == 3): execute active autostart event page before player input. */
        for (u8 i = 0; i < rt->vm.active_npc_count; i++) {
            s16 p_idx = rt->vm.npcs[i].active_page_index;
            if (p_idx >= 0 && md04_pages[p_idx].trigger == 3u) {
                vm_start_page(&rt->vm, (u16)p_idx);
                return 0;
            }
        }

        if (explore_step_tile_movement(&rt->explore)) {
            explore_scene_update_camera(rt);
            explore_scene_update_sprites_and_hud(rt);
        } else {
            s8 dx = 0, dy = 0;
            u8 bit = 0;
            if (joy & BUTTON_RIGHT) { dx = 1; bit = PASS_RIGHT; rt->explore.facing_dir = 1; }
            else if (joy & BUTTON_LEFT) { dx = -1; bit = PASS_LEFT; rt->explore.facing_dir = 3; }
            else if (joy & BUTTON_DOWN) { dy = 1; bit = PASS_DOWN; rt->explore.facing_dir = 2; }
            else if (joy & BUTTON_UP) { dy = -1; bit = PASS_UP; rt->explore.facing_dir = 0; }

            if (bit != 0) {
                rt->explore.facing_dx = dx;
                rt->explore.facing_dy = dy;
                if (explore_can_move(rt, rt->explore.logical_x, rt->explore.logical_y, dx, dy, bit)) {
                    rt->explore.moving = 1;
                    rt->explore.dir_x = dx;
                    rt->explore.dir_y = dy;
                    rt->explore.move_px_rem = MD_METATILE_PX;
                }
                explore_scene_update_sprites_and_hud(rt);
            } else if (edge & BUTTON_B) {
                if (!rt->vm.menu_allowed) {
                    audio_play_sfx(BSFX_ERROR);
                } else {
                    open_menu_page(rt, MENU_ROOT, 0);
                }
            } else if (edge & (BUTTON_A | BUTTON_C)) {
                s16 tx = (s16)rt->explore.logical_x + rt->explore.facing_dx;
                s16 ty = (s16)rt->explore.logical_y + rt->explore.facing_dy;
                if (tx >= 0 && ty >= 0) {
                    s16 act = vm_find_triggered_event(&rt->vm, (u16)tx, (u16)ty, 0);
                    if (act >= 0) {
                        audio_play_sfx(BSFX_CONFIRM);
                        vm_start_page(&rt->vm, (u16)act);
                    }
                }
            } else if (edge & BUTTON_START) {
                audio_play_sfx(BSFX_CONFIRM);
                return 1;
            }
        }
    } else {
        ui_render_dialog_window(rt);
        explore_scene_update_sprites_and_hud(rt);
    }
    return 0;
}
#endif
