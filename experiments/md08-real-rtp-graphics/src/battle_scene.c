#include "battle_scene.h"
#include "audio_mgr.h"
#include "battle_layout.h"
#include "resource_mgr.h"
#include "ui_renderer.h"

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

#if !defined(MD08_RUNTIME_HOST_TEST)
static u8 append_battle_monster(
    const RuntimeState *rt,
    u8 spr_idx,
    u8 asset_index,
    s16 x,
    s16 y
) {
    const Md08EnemyAssetSpec *asset = &md08_enemy_assets[asset_index];
    for (u8 i = 0; i < asset->chunk_count; i++) {
        const Md08SpriteChunkSpec *chunk = &md08_enemy_sprite_chunks[asset->first_chunk + i];
        VDP_setSpriteFull(
            spr_idx,
            (s16)(x + chunk->x_px),
            (s16)(y + chunk->y_px),
            SPRITE_SIZE(chunk->width_tiles, chunk->height_tiles),
            TILE_ATTR_FULL(PAL2, 0, FALSE, FALSE, rt->resources.battle_enemy_vram_tile + chunk->tile_offset),
            (u8)(spr_idx + 1)
        );
        spr_idx++;
    }
    return spr_idx;
}

static u8 append_battle_hero(u8 spr_idx, s16 x, s16 y, u16 hero_tile) {
    /* RM2K3 BattleCharSet poses already face left toward the enemies; do not H-flip them. */
    VDP_setSpriteFull(spr_idx, x,      y,      SPRITE_SIZE(4, 4), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 0),  (u8)(spr_idx + 1)); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 32, y,      SPRITE_SIZE(2, 4), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 16), (u8)(spr_idx + 1)); spr_idx++;
    VDP_setSpriteFull(spr_idx, x,      y + 32, SPRITE_SIZE(4, 2), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 24), (u8)(spr_idx + 1)); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 32, y + 32, SPRITE_SIZE(2, 2), TILE_ATTR_FULL(PAL1, 0, FALSE, FALSE, hero_tile + 32), (u8)(spr_idx + 1)); spr_idx++;
    return spr_idx;
}

static u8 append_battle_target_cursor(u16 system2_vram_tile, u8 spr_idx, s16 x, s16 y) {
    if (y < 1) y = 1;
    VDP_setSpriteFull(spr_idx, x, y, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 0), (u8)(spr_idx + 1)); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 8, y, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 1), (u8)(spr_idx + 1)); spr_idx++;
    VDP_setSpriteFull(spr_idx, x, y + 8, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 10), (u8)(spr_idx + 1)); spr_idx++;
    VDP_setSpriteFull(spr_idx, x + 8, y + 8, SPRITE_SIZE(1, 1), TILE_ATTR_FULL(PAL3, 0, FALSE, FALSE, system2_vram_tile + 11), (u8)(spr_idx + 1)); spr_idx++;
    return spr_idx;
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

    for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
        Md08BattleRect *r = &enemy_by_slot[i];
        if (r->width == 0) continue;
        s16 lunge = 0;
        if (battle->state == BATTLE_EXECUTE_ACTION && battle->active_slot == MD05_MAX_PARTY + i
            && battle->chosen_action == ACT_ATTACK && battle->timer_frames > 30
            && battle->target_cursor < MD05_MAX_PARTY && hero_by_slot[battle->target_cursor].width) {
            lunge = md08_battle_attack_lunge_x(r, &hero_by_slot[battle->target_cursor], 16);
        }
        spr_idx = append_battle_monster(
            rt,
            spr_idx,
            enemy_asset_by_slot[i],
            (s16)(r->x + lunge),
            r->y
        );
    }
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        Md08BattleRect *r = &hero_by_slot[i];
        if (r->width == 0) continue;
        s16 lunge = 0;
        if (battle->state == BATTLE_EXECUTE_ACTION && battle->active_slot == i && battle->timer_frames > 30) {
            u8 attack_target = (u8)(battle->chosen_action == ACT_ATTACK);
            u8 damaging_skill = (u8)(battle->chosen_action == ACT_SKILL
                && battle->chosen_skill_idx < MD05_SKILL_COUNT
                && !md05_skills[battle->chosen_skill_idx].is_heal);
            if ((attack_target || damaging_skill) && battle->target_cursor < MD05_MAX_ENEMIES
                && enemy_by_slot[battle->target_cursor].width) {
                lunge = md08_battle_attack_lunge_x(
                    r,
                    &enemy_by_slot[battle->target_cursor],
                    attack_target ? 16 : 8
                );
            }
        }
        spr_idx = append_battle_hero(
            spr_idx,
            (s16)(r->x + lunge),
            r->y,
            rt->resources.battle_hero_vram_tile[i]
        );
    }

    if (battle->state == BATTLE_TARGET_SELECT) {
        u8 party_target = (u8)(battle->chosen_action == ACT_ITEM
            || (battle->chosen_action == ACT_SKILL && md05_skills[battle->chosen_skill_idx].is_heal));
        Md08BattleRect *target = party_target
            ? &hero_by_slot[battle->target_cursor]
            : &enemy_by_slot[battle->target_cursor];
        if (target->width) {
            s16 cx = (s16)(target->x + (target->width - 16) / 2);
            s16 cy = (s16)(target->y - 18);
            spr_idx = append_battle_target_cursor(rt->resources.system2_vram_tile, spr_idx, cx, cy);
        }
    }
    resource_telemetry_record_sprites(&rt->resources.telemetry, spr_idx);
    if (spr_idx > 0) VDP_setSpriteLink(spr_idx - 1, 0);
    VDP_updateSprites(spr_idx, DMA);
    resource_telemetry_record_dma(
        &rt->resources.telemetry,
        (u16)((spr_idx > 0 ? (u16)spr_idx : 1u) * MD_SAT_ENTRY_BYTES)
    );
}

static void draw_battle_ui_frame(u16 ui_tile) {
    ui_draw_box(ui_tile, 1, 18, 38, 4);
    ui_draw_box(ui_tile, 1, 22, 13, 6);
    ui_draw_box(ui_tile, 14, 22, 16, 6);
    ui_draw_box(ui_tile, 30, 22, 9, 6);
    VDP_drawTextBG(WINDOW, "ENEMY", 2, 22);
    VDP_drawTextBG(WINDOW, "HP", 9, 22);
    VDP_drawTextBG(WINDOW, "T", 11, 22);
    VDP_drawTextBG(WINDOW, "S", 12, 22);
    VDP_drawTextBG(WINDOW, "GROUP", 15, 22);
    VDP_drawTextBG(WINDOW, "HP", 21, 22);
    VDP_drawTextBG(WINDOW, "MP", 24, 22);
    VDP_drawTextBG(WINDOW, "T", 27, 22);
    VDP_drawTextBG(WINDOW, "S", 28, 22);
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
    sprintf(line, "%-36.36s", battle->log_line);
    VDP_drawTextBG(WINDOW, line, 2, 20);

    for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
        BattlerSlot *enemy = &battle->enemies[i];
        u8 y = (u8)(23 + i);
        if (!enemy->active) continue;
        u8 is_enemy_target = (u8)(battle->state == BATTLE_TARGET_SELECT
            && battle->chosen_action != ACT_ITEM
            && !(battle->chosen_action == ACT_SKILL && md05_skills[battle->chosen_skill_idx].is_heal)
            && battle->target_cursor == i);
        sprintf(line, is_enemy_target ? ">%-6.6s" : " %-6.6s", enemy->name);
        VDP_drawTextBG(WINDOW, line, 2, y);
        ui_draw_bar(ui_tile, 9, y, 2, (u16)(enemy->hp > 0 ? enemy->hp : 0), enemy->max_hp, UI_TILE_BAR_HP);
        ui_draw_bar(ui_tile, 11, y, 1, enemy->atb_gauge, 1000, UI_TILE_BAR_ATB);
        VDP_drawTextBG(WINDOW, ui_battle_state_code(enemy), 12, y);
    }

    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        BattlerSlot *actor = &battle->party[i];
        u8 y = (u8)(23 + i);
        if (!actor->active) continue;
        u8 party_target = (u8)(battle->state == BATTLE_TARGET_SELECT
            && (battle->chosen_action == ACT_ITEM
                || (battle->chosen_action == ACT_SKILL && md05_skills[battle->chosen_skill_idx].is_heal))
            && battle->target_cursor == i);
        sprintf(line, party_target ? ">%-5.5s" : " %-5.5s", actor->name);
        VDP_drawTextBG(WINDOW, line, 15, y);
        ui_draw_bar(ui_tile, 21, y, 2, (u16)(actor->hp > 0 ? actor->hp : 0), actor->max_hp, UI_TILE_BAR_HP);
        ui_draw_bar(ui_tile, 24, y, 2, (u16)(actor->mp > 0 ? actor->mp : 0), actor->max_mp, UI_TILE_BAR_MP);
        ui_draw_bar(ui_tile, 27, y, 1, actor->atb_gauge, 1000, UI_TILE_BAR_ATB);
        VDP_drawTextBG(WINDOW, ui_battle_state_code(actor), 28, y);
    }

    if (battle->state == BATTLE_PLAYER_MENU) {
        const char *cmds[4] = { "ATK   ", "SKILL ", "ITEM  ", "DEFEND" };
        VDP_drawTextBG(WINDOW, "COMMAND", 31, 22);
        for (u8 c = 0; c < 4; c++) {
            u8 y = (u8)(23 + c);
            VDP_drawTextBG(WINDOW, " ", 31, y);
            VDP_drawTextBG(WINDOW, cmds[c], 32, y);
            if (battle->menu_cursor == c) ui_draw_cursor(ui_tile, 31, y);
        }
    } else if (battle->state == BATTLE_SKILL_SELECT) {
        const Md05ActorSpec *actor = &md05_actors[battle->party[battle->active_slot].spec_index];
        VDP_drawTextBG(WINDOW, "SKILLS ", 31, 22);
        u8 first = (battle->skill_cursor >= 4) ? (u8)(battle->skill_cursor - 3) : 0;
        for (u8 row = 0; row < 4; row++) {
            u8 y = (u8)(23 + row);
            VDP_drawTextBG(WINDOW, " ", 31, y);
            if (first + row < actor->skill_count) {
                u8 idx = (u8)(first + row);
                u16 skill_id = actor->skill_indices[idx];
                sprintf(line, "%-6.6s", md05_skills[skill_id].name);
                VDP_drawTextBG(WINDOW, line, 32, y);
                if (battle->skill_cursor == idx) ui_draw_cursor(ui_tile, 31, y);
            } else {
                VDP_drawTextBG(WINDOW, "      ", 32, y);
            }
        }
    } else if (battle->state == BATTLE_ITEM_SELECT) {
        u8 items[MD07_ITEM_COUNT];
        u8 item_count = 0;
        for (u8 i = 0; i < MD07_ITEM_COUNT; i++) {
            u8 idx = (u8)((battle->item_cursor + i) % MD07_ITEM_COUNT);
            if (rt->party.inv_qty[idx] > 0 && md07_items[idx].kind == ITEM_KIND_MEDICINE) {
                items[item_count++] = idx;
            }
        }
        VDP_drawTextBG(WINDOW, "ITEMS  ", 31, 22);
        for (u8 row = 0; row < 4; row++) {
            u8 y = (u8)(23 + row);
            VDP_drawTextBG(WINDOW, " ", 31, y);
            if (row < item_count) {
                u8 idx = items[row];
                sprintf(line, "%-3.3sx%-2u", md07_items[idx].name, (unsigned)rt->party.inv_qty[idx]);
                VDP_drawTextBG(WINDOW, line, 32, y);
                if (battle->item_cursor == idx) ui_draw_cursor(ui_tile, 31, y);
            } else {
                VDP_drawTextBG(WINDOW, "      ", 32, y);
            }
        }
    } else if (battle->state == BATTLE_TARGET_SELECT) {
        u8 party_target = (u8)(battle->chosen_action == ACT_ITEM
            || (battle->chosen_action == ACT_SKILL && md05_skills[battle->chosen_skill_idx].is_heal));
        const BattlerSlot *target = party_target
            ? &battle->party[battle->target_cursor]
            : &battle->enemies[battle->target_cursor];
        VDP_drawTextBG(WINDOW, "TARGET ", 31, 22);
        sprintf(line, "%-7.7s", target->name);
        VDP_drawTextBG(WINDOW, line, 31, 23);
        VDP_drawTextBG(WINDOW, party_target ? "ALLY   " : "ENEMY  ", 31, 24);
        VDP_drawTextBG(WINDOW, "A: OK  ", 31, 25);
        VDP_drawTextBG(WINDOW, "B: BACK", 31, 26);
    } else if (battle->state == BATTLE_VICTORY) {
        VDP_drawTextBG(WINDOW, "VICTORY", 31, 22);
        sprintf(line, "+%-5luE", (unsigned long)battle->total_exp);
        VDP_drawTextBG(WINDOW, line, 31, 23);
        sprintf(line, "+%-5luG", (unsigned long)battle->total_gold);
        VDP_drawTextBG(WINDOW, line, 31, 24);
        VDP_drawTextBG(WINDOW, "       ", 31, 25);
        VDP_drawTextBG(WINDOW, "       ", 31, 26);
    } else if (battle->state == BATTLE_DEFEAT) {
        VDP_drawTextBG(WINDOW, "DEFEAT ", 31, 22);
        VDP_drawTextBG(WINDOW, "PRESS A", 31, 23);
        VDP_drawTextBG(WINDOW, "RETURN ", 31, 24);
        VDP_drawTextBG(WINDOW, "       ", 31, 25);
        VDP_drawTextBG(WINDOW, "       ", 31, 26);
    } else {
        VDP_drawTextBG(WINDOW, "       ", 31, 22);
        VDP_drawTextBG(WINDOW, "       ", 31, 23);
        VDP_drawTextBG(WINDOW, "       ", 31, 24);
        VDP_drawTextBG(WINDOW, "       ", 31, 25);
        VDP_drawTextBG(WINDOW, "       ", 31, 26);
    }
}

void battle_scene_enter(RuntimeState *rt) {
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
    rt->scene = SCENE_BATTLE;
    audio_play_scene_bgm(&rt->audio, SCENE_BATTLE);

    VDP_clearPlane(BG_B, TRUE);
    VDP_clearPlane(BG_A, TRUE);
    VDP_setWindowHPos(FALSE, 0);
    VDP_setHorizontalScroll(BG_B, 0);
    VDP_setVerticalScroll(BG_B, 0);
    VDP_clearTextAreaBG(WINDOW, 0, 0, 40, 28);
    VDP_setWindowVPos(TRUE, 18);
    VDP_setTextPalette(PAL3);
    VDP_setTextPriority(TRUE);

    if (!resource_load_battle_vram(&rt->resources)) {
        SYS_doVBlankProcess();
        VDP_setEnable(TRUE);
        return;
    }

    for (u16 ty = 0; ty < MD08_BG_MAP_HEIGHT; ty++) {
        for (u16 tx = 0; tx < MD08_BG_MAP_WIDTH; tx++) {
            u16 w = md08_bg_map[ty * MD08_BG_MAP_WIDTH + tx];
            u16 attr = (w & 0xF800) | ((w & 0x07FF) + TILE_USER_INDEX);
            VDP_setTileMapXY(BG_B, attr, tx, ty);
        }
    }

    battle_start_with_party(
        &rt->battle, 0, md08_start_party_actor_spec_indices, MD08_BATTLE_ACTOR_COUNT, 0x20260701u,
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
    }
    draw_battle_ui_frame(rt->resources.ui_vram_tile);
    rt->battle.ui_dirty = 1;
    render_battle_ui(rt);
    SYS_doVBlankProcess();
    VDP_setEnable(TRUE);
}

u8 battle_scene_step_frame(RuntimeState *rt, u16 joy) {
    battle_step_frame(&rt->battle, joy, rt->prev_joy);
    u16 animation_id;
    if (battle_scene_requested_animation(&rt->battle, &animation_id)
        && !rt->resources.telemetry.md09_atlas_load_failed) {
        /* First-frame DMA is staged during the action; frame rendering is a separate MD09 step. */
        if (resource_load_md09_frame_tiles(
            &rt->resources,
            animation_id,
            0
        ) == 0u) {
            rt->resources.telemetry.md09_atlas_load_failed = 1;
        }
    }
    if (rt->battle.state == BATTLE_EXIT) {
        u8 any_alive = 0;
        for (u8 i = 0; i < rt->party.member_count && i < MD05_MAX_PARTY; i++) {
            if (rt->battle.party[i].active && rt->battle.party[i].hp > 0) any_alive = 1;
        }
        runtime_party_commit_battle_rewards(&rt->party, &rt->battle);
        return any_alive ? 1u : 2u; /* 1=explore, 2=SCENE_GAMEOVER */
    }
    render_battle_ui(rt);
    return 0;
}
#endif
