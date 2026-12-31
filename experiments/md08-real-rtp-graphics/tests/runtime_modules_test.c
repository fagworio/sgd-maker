#include <assert.h>
#include <stdio.h>
#include <string.h>

#include "audio_mgr.h"
#include "battle_scene.h"
#include "explore_scene.h"
#include "persistence_mgr.h"
#include "resource_mgr.h"
#include "runtime_state.h"
#include "save_sram.h"
#include "ui_renderer.h"

/* Minimal symbol stubs for event_vm.c when linking persistence/event_vm in host tests. */
const Md04EventSpec md04_events[MD04_EVENT_COUNT] = {
    { 0, 1, 5, 5, 0, 1, 0 }
};
const Md04PageSpec md04_pages[MD04_PAGE_COUNT] = {
    { 1, 0, 0, 0, 0, 0, 0, 1, 0, 0, MD04_NO_EVENT_GRAPHIC, 0, MD04_NO_EVENT_GRAPHIC, 2, 1, 0, 0, 1 },
    { 2, 0, 0, 0, 0, 0, 0, 1, 0, 0, MD04_NO_EVENT_GRAPHIC, 0, MD04_NO_EVENT_GRAPHIC, 2, 1, 0, 0, 1 },
    { 3, 0, 0, 0, 0, 0, 0, 1, 0, 0, MD04_NO_EVENT_GRAPHIC, 0, MD04_NO_EVENT_GRAPHIC, 2, 1, 0, 0, 1 },
    { 4, 0, 0, 0, 0, 0, 0, 1, 0, 0, MD04_NO_EVENT_GRAPHIC, 0, MD04_NO_EVENT_GRAPHIC, 2, 1, 0, 0, 1 }
};
const Md04EventGraphicSpec md04_event_graphics[MD04_EVENT_GRAPHIC_STORAGE_COUNT] = {
    { 0, 0, 0 }
};
const Md04EventTileGraphicSpec md04_event_tile_graphics[MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT] = {
    { 0, 0, 0 }
};
const u8 md04_bytecode[MD04_BYTECODE_LEN] = { OP_END };
const u16 md04_string_offsets[MD04_STRING_COUNT] = { 0 };
const u8 md04_string_blob[MD04_STRING_BLOB_LEN] = { 0 };

static void test_party_domain(void) {
    PartyRuntime party;
    char msg[34] = "";
    runtime_party_init(&party, &md05_actors[0]);

    assert(party.level == 1);
    assert(party.hp == (s16)md05_actors[0].max_hp);
    assert(party.mp == (s16)md05_actors[0].max_mp);
    assert(party.gold == 0); /* Real RM2K3 initial state: gold is never hardcoded. */
    assert(runtime_member_next_level_exp(&party.members[0]) == 718u); /* RM2K3 curve (1, 677, 40) */
    assert(runtime_party_atk_bonus(&party) == 4); /* BronzeSword */
    assert(runtime_party_def_bonus(&party) == 0);

    /* Populate inventory through event-driven helper (same path as OP_CHANGE_ITEMS). */
    for (u16 id = 1; id <= MD07_ITEM_COUNT; id++) {
        assert(runtime_party_add_item_by_id(&party, id, 2) == 1);
    }

    /* Use potion to recover HP without exceeding max_hp. */
    party.members[0].hp = 50;
    runtime_party_sync_lead(&party);
    u8 pot_before = party.inv_qty[0];
    assert(runtime_party_use_item(&party, 0, msg) == 1);
    assert(party.hp == 95);
    assert(party.inv_qty[0] == (u8)(pot_before - 1u));

    /* Exhaust potions and verify error path. */
    party.inv_qty[0] = 0;
    assert(runtime_party_use_item(&party, 0, msg) == 0);
    assert(strstr(msg, "empty") != NULL);

    /* Non-medicine item cannot be used via ITEM screen. */
    assert(runtime_party_use_item(&party, 3, msg) == 0);

    /* Generic inventory collection returns all items with qty > 0. */
    u8 inv_list[MD07_MAX_INV_SLOTS];
    u8 inv_n = runtime_party_collect_inventory_items(&party, inv_list, MD07_MAX_INV_SLOTS);
    assert(inv_n == MD07_ITEM_COUNT - 1); /* Potion qty is 0 */

    /* All 5 RM2K3 equipment slots driven strictly by item.kind (zero hardcoded indices). */
    assert(runtime_item_kind_to_equip_slot(ITEM_KIND_WEAPON) == EQUIP_SLOT_WEAPON);
    assert(runtime_item_kind_to_equip_slot(ITEM_KIND_SHIELD) == EQUIP_SLOT_SHIELD);
    assert(runtime_item_kind_to_equip_slot(ITEM_KIND_ARMOR) == EQUIP_SLOT_ARMOR);
    assert(runtime_item_kind_to_equip_slot(ITEM_KIND_HELMET) == EQUIP_SLOT_HELMET);
    assert(runtime_item_kind_to_equip_slot(ITEM_KIND_ACCESSORY) == EQUIP_SLOT_ACCESSORY);
    assert(runtime_item_kind_to_equip_slot(ITEM_KIND_MEDICINE) == 0xFF);

    /* Preview equip delta before equipping SteelBlade (+10 ATK vs BronzeSword +4 ATK => dA=+6). */
    s16 da = 0, dd = 0, ds = 0, dg = 0;
    runtime_party_preview_equip_delta(&party, EQUIP_SLOT_WEAPON, 4, &da, &dd, &ds, &dg);
    assert(da == 6 && dd == 0 && ds == 0 && dg == 0);

    /* Equip across all 5 slots (including two_weapon off-hand Weapon!) and verify bonuses. */
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_WEAPON, 4, msg) == 1);    /* SteelBlade +10 ATK */
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_SHIELD, 3, msg) == 1);    /* Two-weapon: BronzeSword +4 ATK in slot 2 */
    assert(runtime_party_atk_bonus(&party) == 14);
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_SHIELD, 5, msg) == 1);    /* OakShield +5 DEF */
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_ARMOR, 6, msg) == 1);     /* LeatherArmor +6 DEF */
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_HELMET, 7, msg) == 1);    /* IronHelm +3 DEF +2 SPI */
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_ACCESSORY, 8, msg) == 1); /* SpeedRing +2 SPI +4 AGI */
    assert(runtime_party_atk_bonus(&party) == 10);
    assert(runtime_party_def_bonus(&party) == 14);
    assert(runtime_party_spi_bonus(&party) == 4);
    assert(runtime_party_agi_bonus(&party) == 4);

    /* Wrong slot must be rejected fail-closed. */
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_HELMET, 4, msg) == 0);

    /* Unequip shield (0xFF) updates DEF bonus cleanly. */
    assert(runtime_party_equip_in_slot(&party, EQUIP_SLOT_SHIELD, 0xFF, msg) == 1);
    assert(runtime_party_def_bonus(&party) == 9);

    /* Database-driven field skill casting (zero hardcoded MP/HP constants). */
    Md05SkillSpec heal_sk = { .name = "Cure", .mp_cost = 6, .power = 40, .is_heal = 1 };
    Md05SkillSpec atk_sk = { .name = "Slash", .mp_cost = 4, .power = 25, .is_heal = 0 };
    party.members[0].hp = 30;
    party.members[0].mp = 6;
    runtime_party_sync_lead(&party);
    assert(runtime_party_cast_field_skill(&party, &atk_sk, msg) == 0);
    assert(runtime_party_cast_field_skill(&party, &heal_sk, msg) == 1);
    assert(party.mp == 0);
    assert(party.hp > 70);
    assert(runtime_party_cast_field_skill(&party, &heal_sk, msg) == 0);

    /* Battle rewards + level up using real RM2K3 EXP curve (718 -> level 2 with 10 remainder). */
    BattleContext bc;
    memset(&bc, 0, sizeof(bc));
    bc.party[0].active = 1;
    bc.party[0].hp = 70;
    bc.party[0].mp = 10;
    bc.total_exp = 728;
    bc.total_gold = 35;
    runtime_party_commit_battle_rewards(&party, &bc);
    assert(party.level == 2);
    assert(party.exp == 10);
    assert(party.gold == 35);
    assert(party.hp == 70); /* RM2K3 level-up does not auto-heal HP/MP */

    /* Escape preserves HP/MP and never grants EXP or gold. */
    bc.escaped = 1;
    bc.total_exp = 500;
    bc.total_gold = 200;
    bc.party[0].hp = 55;
    runtime_party_commit_battle_rewards(&party, &bc);
    assert(party.hp == 55 && party.gold == 35 && party.exp == 10);
    bc.escaped = 0;

    /* Level 99 cap must not infinite-loop when runtime_member_next_level_exp returns 0. */
    party.members[0].level = 99;
    bc.party[0].hp = 55;
    bc.total_exp = 9999;
    bc.total_gold = 0;
    runtime_party_commit_battle_rewards(&party, &bc);
    assert(party.level == 99);

    /* Defeat preserves KO state (hp == 0, KO flag) without auto-healing or granting rewards. */
    bc.party[0].hp = 0;
    bc.total_gold = 500;
    runtime_party_commit_battle_rewards(&party, &bc);
    assert(party.hp == 0 && (party.members[0].status_flags & MD08_MEMBER_STATUS_KO) != 0);
    assert(party.gold == 35);
}

static void test_resource_budgets_and_telemetry(void) {
    ExploreVramLayout exp_layout;
    /* Baseline Map0002 explore VRAM fits safely within user tile space (<= 1,440 tiles before font/VDP tables). */
    assert(resource_plan_explore_vram(16, MD_VRAM_USER_TILE_LIMIT, 594, 24, 15, 17, 20, &exp_layout) == 1);
    assert(exp_layout.map_vram_tile == 16);
    assert(exp_layout.map_c_anim_vram_tile == 610);
    assert(exp_layout.hero_vram_tile == 622);
    assert(exp_layout.event_sprite_vram_tile == 634);
    assert(exp_layout.event_tile_vram_tile == 658);
    assert(exp_layout.ui_vram_tile == 718);
    assert(exp_layout.system2_vram_tile == 735);
    assert(exp_layout.end_vram_tile == 755);
    assert(exp_layout.end_vram_tile <= MD_VRAM_USER_TILE_LIMIT);

    /* Negative test: encroaching into SGDK reserved font/VDP table region (>= 1,440 tiles) must fail closed. */
    ExploreVramLayout vdp_table_overlap;
    assert(resource_plan_explore_vram(16, MD_VRAM_USER_TILE_LIMIT, 1380, 24, 15, 17, 20, &vdp_table_overlap) == 0);
    assert(vdp_table_overlap.fits_vram == 0);
    assert(vdp_table_overlap.end_vram_tile > MD_VRAM_USER_TILE_LIMIT);

    /* Negative test: fail-closed gate must reject invalid layout before any VDP write and increment abort counter. */
    ResourceTelemetry t;
    resource_telemetry_reset(&t);
    assert(resource_gate_vram_layout(&t, vdp_table_overlap.fits_vram, vdp_table_overlap.end_vram_tile) == 0);
    assert(t.vram_budget_exceeded == 1);
    assert(t.vram_load_aborted_count == 1);
    assert(t.vram_tiles_used == 0);
    assert(t.dma_bytes_load_scene == 0);

    BattleVramLayout bat_layout;
    /* Battle base plus a small MD09 frame pool fits before the BG_B name table. */
    assert(resource_plan_battle_vram(16, MD_VRAM_BATTLE_TILE_DATA_LIMIT, 720, MD05_MAX_PARTY, 480, 17, 20, 40, &bat_layout) == 1);
    assert(bat_layout.battle_hero_vram_tile[0] == 736);
    assert(bat_layout.battle_hero_vram_tile[1] == 772);
    assert(bat_layout.battle_enemy_vram_tile == 880);
    assert(bat_layout.md09_vram_tile == bat_layout.system2_vram_tile + 20);
    assert(bat_layout.end_vram_tile == bat_layout.md09_vram_tile + 40);
    assert(bat_layout.fits_vram == 1);

    /* Real QA battle footprint plus the measured 253-tile MD09 frame cache ends at tile 1530. */
    BattleVramLayout md09_peak_frame;
    assert(resource_plan_battle_vram(16, MD_VRAM_BATTLE_TILE_DATA_LIMIT, 778, MD05_MAX_PARTY, 202, 17, 120, 253, &md09_peak_frame) == 1);
    assert(md09_peak_frame.md09_vram_tile == 1277);
    assert(md09_peak_frame.md09_vram_capacity == 253);
    assert(md09_peak_frame.end_vram_tile == 1530);
    BattleVramLayout constrained_md09_frame;
    assert(resource_plan_battle_vram(16, 1441, 778, MD05_MAX_PARTY, 202, 17, 120, 253,
        &constrained_md09_frame) == 1);
    assert(constrained_md09_frame.md09_vram_tile == 1277);
    assert(constrained_md09_frame.md09_vram_capacity == 164);
    assert(constrained_md09_frame.end_vram_tile == 1441);
    BattleVramLayout active_party_md09_frame;
    assert(resource_plan_battle_vram(16, 1441, 778, 1, 202, 17, 120, 253,
        &active_party_md09_frame) == 1);
    assert(active_party_md09_frame.md09_vram_tile == 1169);
    assert(active_party_md09_frame.md09_vram_capacity == 253);
    assert(active_party_md09_frame.end_vram_tile == 1422);
    assert(md09_peak_frame.end_vram_tile < MD_VRAM_BATTLE_TILE_DATA_LIMIT);

    /* MD09 frame sets omit transparent tiles, deduplicate repeats, and fail closed at capacity. */
    u16 frame_tile_ids[2] = { 0 };
    u16 frame_tile_count = 0;
    assert(resource_md09_add_frame_tile(12, 1, frame_tile_ids, &frame_tile_count, 2) == 1);
    assert(frame_tile_count == 1 && frame_tile_ids[0] == 12);
    assert(resource_md09_add_frame_tile(12, 1, frame_tile_ids, &frame_tile_count, 2) == 1);
    assert(frame_tile_count == 1);
    assert(resource_md09_add_frame_tile(99, 0, frame_tile_ids, &frame_tile_count, 2) == 1);
    assert(frame_tile_count == 1);
    assert(resource_md09_add_frame_tile(7, 1, frame_tile_ids, &frame_tile_count, 2) == 1);
    assert(frame_tile_count == 2 && frame_tile_ids[1] == 7);
    assert(resource_md09_add_frame_tile(5, 1, frame_tile_ids, &frame_tile_count, 2) == 0);
    u8 frame_tile_seen[8] = {0};
    u16 fast_frame_tile_ids[2] = {0};
    u16 fast_frame_tile_count = 0;
    assert(resource_md09_add_frame_tile_seen(3, 1, fast_frame_tile_ids,
        &fast_frame_tile_count, 2, frame_tile_seen, 8) == 1);
    assert(resource_md09_add_frame_tile_seen(3, 1, fast_frame_tile_ids,
        &fast_frame_tile_count, 2, frame_tile_seen, 8) == 1);
    assert(fast_frame_tile_count == 1 && fast_frame_tile_ids[0] == 3);
    assert(resource_md09_add_frame_tile_seen(5, 1, fast_frame_tile_ids,
        &fast_frame_tile_count, 2, frame_tile_seen, 8) == 1);
    assert(resource_md09_add_frame_tile_seen(6, 1, fast_frame_tile_ids,
        &fast_frame_tile_count, 2, frame_tile_seen, 8) == 0);
    assert(resource_md09_add_frame_tile_seen(8, 1, fast_frame_tile_ids,
        &fast_frame_tile_count, 2, frame_tile_seen, 8) == 0);
    assert(frame_tile_count == 2);
    u16 vram_tile = 0;
    assert(resource_md09_find_frame_tile(7, frame_tile_ids, frame_tile_count, 1277, &vram_tile) == 1);
    assert(vram_tile == 1278);
    assert(resource_md09_find_frame_tile(99, frame_tile_ids, frame_tile_count, 1277, &vram_tile) == 0);
    assert(vram_tile == 1278);
    assert(resource_md09_find_frame_tile(7, frame_tile_ids, frame_tile_count, 0xFFFFu, &vram_tile) == 0);

    Md09CellInfo cell = {
        .first_tile = 720,
        .valid = 1,
        .tile_columns = 12,
        .row_stride = 60,
        .rows = 12,
    };
    u16 source_tile = 0;
    assert(resource_md09_cell_source_tile(&cell, 11, 1, &source_tile) == 1);
    assert(source_tile == 791);
    assert(resource_md09_cell_source_tile(&cell, 12, 1, &source_tile) == 0);
    assert(source_tile == 791);
    cell.first_tile = 0xFFFFu;
    assert(resource_md09_cell_source_tile(&cell, 0, 1, &source_tile) == 0);
    cell.first_tile = 0;
    cell.row_stride = 11;
    assert(resource_md09_cell_source_tile(&cell, 0, 0, &source_tile) == 0);

    Md09AnimationInfo animation = { .frame_count = 2, .duration_ticks = 3 };
    u8 finished = 9;
    u16 frame_offset = 99;
    assert(resource_md09_timeline_frame(&animation, 0, &frame_offset, &finished) == 1);
    assert(frame_offset == 0 && finished == 0);
    assert(resource_md09_timeline_frame(&animation, 1, &frame_offset, &finished) == 1);
    assert(frame_offset == 1 && finished == 0);
    assert(resource_md09_timeline_frame(&animation, 2, &frame_offset, &finished) == 1);
    assert(frame_offset == 1 && finished == 0);
    assert(resource_md09_timeline_frame(&animation, 3, &frame_offset, &finished) == 1);
    assert(frame_offset == 1 && finished == 1);
    animation.frame_count = 0;
    assert(resource_md09_timeline_frame(&animation, 0, &frame_offset, &finished) == 0);

    /* Negative test: battle overflow into reserved VDP tables fails closed. */
    BattleVramLayout overflow_bat;
    assert(resource_plan_battle_vram(16, MD_VRAM_BATTLE_TILE_DATA_LIMIT, 950, MD05_MAX_PARTY, 400, 17, 20, 260, &overflow_bat) == 0);
    assert(resource_gate_vram_layout(&t, overflow_bat.fits_vram, overflow_bat.end_vram_tile) == 0);
    assert(t.vram_load_aborted_count == 2);

    /* Telemetry distinguishes blanked scene-load DMA from active-display/VBlank frame DMA. */
    resource_telemetry_reset(&t);
    assert(resource_gate_vram_layout(&t, bat_layout.fits_vram, bat_layout.end_vram_tile) == 1);
    assert(t.vram_tiles_peak == bat_layout.end_vram_tile);
    assert(t.vram_budget_exceeded == 0);

    resource_telemetry_load_begin(&t);
    resource_telemetry_record_load_dma(&t, 4 * MD_CRAM_PALETTE_BYTES);
    resource_telemetry_record_load_dma(&t, 7040);
    assert(t.dma_bytes_load_scene == 7168);
    assert(t.dma_bytes_load_peak_chunk == 7040);
    assert(t.dma_bytes_this_frame == 0);
    assert(t.dma_budget_exceeded == 0);

    resource_telemetry_frame_begin(&t);
    resource_telemetry_record_dma(&t, 1152); /* hero pose 36 tiles */
    resource_telemetry_record_dma(&t, 28 * MD_SAT_ENTRY_BYTES); /* SAT 28 sprites */
    resource_telemetry_record_sprites(&t, 28);
    assert(t.dma_bytes_peak_frame == 1376);
    assert(t.sprites_peak_frame == 28);
    assert(t.dma_budget_exceeded == 0);

    resource_telemetry_record_dma(&t, 7000);
    assert(t.dma_budget_exceeded == 1);
}

static void test_audio_state_transitions(void) {
    AudioState audio;
    audio_state_init(&audio);
    assert(audio_transition_scene_bgm(&audio, SCENE_EXPLORE) == 1);
    assert(audio_transition_scene_bgm(&audio, SCENE_EXPLORE) == 0);
    assert(audio_transition_scene_bgm(&audio, SCENE_BATTLE) == 1);
    assert(audio_transition_victory_bgm(&audio) == 1);
    assert(audio_transition_victory_bgm(&audio) == 0);
    /* Returning to explore after victory restarts explore BGM. */
    assert(audio_transition_scene_bgm(&audio, SCENE_EXPLORE) == 1);
}

static void test_persistence_pack_unpack_abi(void) {
    assert(sizeof(Md07SaveData) <= MD08_SRAM_SLOT_BYTES);

    RuntimeState src;
    RuntimeState dst;
    runtime_state_init(&src);
    runtime_state_init(&dst);
    runtime_party_init(&src.party, &md05_actors[0]);
    vm_init(&src.vm);
    vm_init(&dst.vm);

    src.explore.logical_x = 12;
    src.explore.logical_y = 8;
    src.explore.facing_dir = 3;
    src.party.members[0].hp = 88;
    src.party.members[0].mp = 14;
    src.party.members[0].level = 3;
    src.party.members[0].exp = 42;
    src.party.gold = 321;
    src.party.members[0].equipped_slots[EQUIP_SLOT_WEAPON] = 4;
    src.party.members[0].equipped_slots[EQUIP_SLOT_SHIELD] = 5;
    src.party.members[0].equipped_slots[EQUIP_SLOT_ARMOR] = 6;
    src.party.members[0].equipped_slots[EQUIP_SLOT_HELMET] = 7;
    src.party.members[0].equipped_slots[EQUIP_SLOT_ACCESSORY] = 8;
    if (src.party.member_count > 1) {
        src.party.members[1].hp = 55;
        src.party.members[1].row = 1;
        src.party.members[1].equipped_slots[EQUIP_SLOT_ACCESSORY] = 8;
    }
    runtime_party_sync_lead(&src.party);
    src.party.inv_qty[0] = 7;
    vm_set_switch(&src.vm, 1, 1);
    vm_set_variable(&src.vm, 1, 777);

    Md07SaveData sd;
    persistence_pack_save_data(&src, &sd);
    assert(sd.save_seq == 1);

    persistence_unpack_save_data(&dst, &sd);
    assert(dst.explore.logical_x == 12);
    assert(dst.explore.logical_y == 8);
    assert(dst.explore.pixel_x == 192);
    assert(dst.explore.pixel_y == 128);
    assert(dst.explore.facing_dir == 3);
    assert(dst.party.hp == 88);
    assert(dst.party.mp == 14);
    assert(dst.party.level == 3);
    if (dst.party.member_count > 1) {
        assert(dst.party.members[1].hp == 55);
        assert(dst.party.members[1].row == 1);
        assert(dst.party.members[1].equipped_slots[EQUIP_SLOT_ACCESSORY] == 8);
    }
    assert(dst.party.exp == 42);
    assert(dst.party.gold == 321);
    assert(dst.party.equipped_weapon_idx == 4);
    assert(dst.party.equipped_shield_idx == 5);
    assert(dst.party.equipped_slots[EQUIP_SLOT_WEAPON] == 4);
    assert(dst.party.equipped_slots[EQUIP_SLOT_SHIELD] == 5);
    assert(dst.party.equipped_slots[EQUIP_SLOT_ARMOR] == 6);
    assert(dst.party.equipped_slots[EQUIP_SLOT_HELMET] == 7);
    assert(dst.party.equipped_slots[EQUIP_SLOT_ACCESSORY] == 8);
    assert(runtime_party_atk_bonus(&dst.party) == 10);
    assert(runtime_party_def_bonus(&dst.party) == 14);
    assert(runtime_party_spi_bonus(&dst.party) == 4);
    assert(runtime_party_agi_bonus(&dst.party) == 4);
    assert(dst.party.inv_qty[0] == 7);
    assert(dst.party.save_seq == 1);
    assert(vm_get_switch(&dst.vm, 1) == 1);
    assert(vm_get_variable(&dst.vm, 1) == 777);

    /* P2.17/P2.21/P2.27.1 domain checks: Row, Order, Shop Buy/Sell, Equip Compare, Inn Rest. */
    char msg[36];
    u32 gold_before = dst.party.gold;
    assert(runtime_shop_buy(&dst.party, 0, msg) == 1);
    assert(dst.party.gold == gold_before - md08_ldb_items[0].price);
    assert(runtime_shop_sell(&dst.party, 0, msg) == 1);
    /* P2.27.1 RM2K3 primary-stat shop comparison: +10 ATK / -10 DEF sword must rank UP (+1), not equal (0). */
    assert(runtime_member_shop_equip_compare(&dst.party, 0, 9) == 1);
    /* Elena (non-two_weapon, empty weapon slot) also ranks CursedBlade UP (+1) and LeatherArm UP (+1). */
    assert(runtime_member_shop_equip_compare(&dst.party, 1, 9) == 1);
    assert(runtime_member_shop_equip_compare(&dst.party, 1, 6) == 1);
    /* Consumable returns neutral (0). */
    assert(runtime_member_shop_equip_compare(&dst.party, 0, 0) == 0);
    assert(runtime_inn_rest(&dst.party, 50, msg) == 1);
    assert(dst.party.members[0].hp == (s16)dst.party.members[0].max_hp);
    if (dst.party.member_count > 1) {
        u16 m0_idx = dst.party.members[0].actor_spec_index;
        u16 m1_idx = dst.party.members[1].actor_spec_index;
        runtime_party_toggle_row(&dst.party, 0);
        assert(dst.party.members[0].row == 1);
        assert(runtime_party_swap_order(&dst.party, 0, 1) == 1);
        assert(dst.party.members[0].actor_spec_index == m1_idx);
        assert(dst.party.members[1].actor_spec_index == m0_idx);
    }
}

static void test_explore_camera_priority_and_movement(void) {
    s16 cx = 0, cy = 0;
    /* Map 20x15 (320x240) clamps to [0..0, 0..16]. */
    explore_calc_camera(0, 0, 20, 15, &cx, &cy);
    assert(cx == 0 && cy == 0);
    explore_calc_camera(300, 224, 20, 15, &cx, &cy);
    assert(cx == 0 && cy == 16);

    /* Larger map 40x30 (640x480) centers around hero. */
    explore_calc_camera(320, 240, 40, 30, &cx, &cy);
    assert(cx == 168 && cy == 136);

    /* Layer priority: below=0, above=1, same-as-hero depends on Y. */
    assert(explore_event_layer_is_in_front(0, 10, 64) == 0);
    assert(explore_event_layer_is_in_front(2, 1, 64) == 1);
    assert(explore_event_layer_is_in_front(1, 5, 64) == 1);
    assert(explore_event_layer_is_in_front(1, 4, 64) == 0);

    /* RM2K3 bidirectional passability: origin exit AND destination opposite entry. */
    assert(explore_opposite_dir_bit(PASS_DOWN) == PASS_UP);
    assert(explore_opposite_dir_bit(PASS_UP) == PASS_DOWN);
    assert(explore_opposite_dir_bit(PASS_LEFT) == PASS_RIGHT);
    assert(explore_opposite_dir_bit(PASS_RIGHT) == PASS_LEFT);

    /* 3x2 grid:
     * (0,0)=0x0F (all), (1,0)=PASS_LEFT (can enter from left, cannot leave right), (2,0)=0x00 (solid wall)
     * (0,1)=PASS_DOWN (cannot enter from UP!), (1,1)=PASS_UP (can enter from UP, cannot leave DOWN)
     */
    const u8 grid[6] = {
        0x0F, PASS_LEFT, 0x00,
        PASS_DOWN, PASS_UP, 0x0F
    };
    /* Moving right (0,0)->(1,0): origin has PASS_RIGHT, dest has PASS_LEFT => ALLOWED. */
    assert(explore_can_step_collision(grid, 3, 2, 0, 0, 1, 0, PASS_RIGHT) == 1);
    /* Moving right (1,0)->(2,0): origin lacks PASS_RIGHT and dest is solid wall => BLOCKED. */
    assert(explore_can_step_collision(grid, 3, 2, 1, 0, 1, 0, PASS_RIGHT) == 0);
    /* Moving down (0,0)->(0,1): origin has PASS_DOWN, but dest only has PASS_DOWN (lacks PASS_UP!) => BLOCKED. */
    assert(explore_can_step_collision(grid, 3, 2, 0, 0, 0, 1, PASS_DOWN) == 0);
    /* Moving down (1,0)->(1,1): dest has PASS_UP, but origin (1,0) lacks PASS_DOWN => BLOCKED. */
    assert(explore_can_step_collision(grid, 3, 2, 1, 0, 0, 1, PASS_DOWN) == 0);
    /* Out of bounds => BLOCKED. */
    assert(explore_can_step_collision(grid, 3, 2, 0, 0, -1, 0, PASS_LEFT) == 0);

    /* Step-by-step tile movement (8 frames * 2 px = 16 px). */
    ExploreState exp;
    runtime_explore_init(&exp, 10, 6);
    exp.moving = 1;
    exp.dir_x = 1;
    exp.dir_y = 0;
    exp.move_px_rem = MD_METATILE_PX;
    for (int f = 0; f < 7; f++) {
        assert(explore_step_tile_movement(&exp) == 1);
        assert(exp.moving == 1);
    }
    assert(explore_step_tile_movement(&exp) == 1);
    assert(exp.moving == 0);
    assert(exp.logical_x == 11);
    assert(exp.pixel_x == 11 * MD_METATILE_PX);
}

static void test_ui_and_battle_pose_helpers(void) {
    assert(ui_calc_bar_filled(8, 0, 100) == 0);
    assert(ui_calc_bar_filled(8, 1, 100) == 1);
    assert(ui_calc_bar_filled(8, 50, 100) == 4);
    assert(ui_calc_bar_filled(8, 100, 100) == 8);
    assert(ui_calc_bar_filled(8, 150, 100) == 8);
    assert(ui_calc_bar_filled(8, 10, 0) == 0);

    BattlerSlot slot;
    memset(&slot, 0, sizeof(slot));
    assert(strcmp(ui_battle_state_code(&slot), " ") == 0);
    slot.defending = 1;
    assert(strcmp(ui_battle_state_code(&slot), "D") == 0);
    slot.poison_turns = 2;
    assert(strcmp(ui_battle_state_code(&slot), "P") == 0);
    slot.dead = 1;
    assert(strcmp(ui_battle_state_code(&slot), "X") == 0);

    BattleContext bc;
    memset(&bc, 0, sizeof(bc));
    bc.state = BATTLE_ATB_TICK;
    assert(battle_scene_select_hero_pose(&bc, 0) == 0);
    bc.state = BATTLE_VICTORY;
    assert(battle_scene_select_hero_pose(&bc, 0) == 3);
    bc.state = BATTLE_EXECUTE_ACTION;
    bc.active_slot = 0;
    bc.chosen_action = ACT_ATTACK;
    bc.timer_frames = 35;
    assert(battle_scene_select_hero_pose(&bc, 0) == 1);
    bc.timer_frames = 25;
    assert(battle_scene_select_hero_pose(&bc, 0) == 2);
    bc.timer_frames = 10;
    assert(battle_scene_select_hero_pose(&bc, 0) == 0);
    bc.chosen_action = ACT_SKILL;
    bc.timer_frames = 15;
    assert(battle_scene_select_hero_pose(&bc, 0) == 2);
    assert(battle_scene_select_hero_pose(&bc, 1) == 0);
}

static void test_battle_md09_animation_request(void) {
    BattleContext battle = { 0 };
    u16 animation_id = 0;
    battle.state = BATTLE_EXECUTE_ACTION;
    battle.chosen_action = ACT_SKILL;
    battle.chosen_skill_idx = 0;
    assert(battle_scene_requested_animation(&battle, &animation_id) == 1);
    assert(animation_id == 7);

    battle.chosen_action = ACT_ATTACK;
    assert(battle_scene_requested_animation(&battle, &animation_id) == 0);
    battle.chosen_action = ACT_SKILL;
    battle.chosen_skill_idx = MD05_SKILL_COUNT;
    assert(battle_scene_requested_animation(&battle, &animation_id) == 0);
    assert(battle_scene_requested_animation(NULL, &animation_id) == 0);
    assert(battle_scene_requested_animation(&battle, NULL) == 0);
}

static void test_battle_md09_skill_scope_targets(void) {
    u8 targets_party = 0;
    u8 target_count = 0;
    u8 slots[MD05_MAX_BATTLE_TARGETS] = { 0 };
    const u8 party_mask = 0x0Fu;
    const u8 enemy_mask = 0x0Du; /* slots 0, 2 and 3 are alive */

    assert(battle_scene_md09_collect_skill_targets(SKILL_SCOPE_ONE_ENEMY, 1, 2,
        party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
        &targets_party, &target_count, slots) == 1);
    assert(targets_party == 0 && target_count == 1 && slots[0] == 2);
    assert(battle_scene_md09_collect_skill_targets(SKILL_SCOPE_ALL_ENEMIES, 1, 0,
        party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
        &targets_party, &target_count, slots) == 1);
    assert(targets_party == 0 && target_count == 3);
    assert(slots[0] == 0 && slots[1] == 2 && slots[2] == 3);
    assert(battle_scene_md09_collect_skill_targets(SKILL_SCOPE_SELF, 2, 0,
        party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
        &targets_party, &target_count, slots) == 1);
    assert(targets_party == 1 && target_count == 1 && slots[0] == 2);
    assert(battle_scene_md09_collect_skill_targets(SKILL_SCOPE_ONE_ALLY, 1, 3,
        party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
        &targets_party, &target_count, slots) == 1);
    assert(targets_party == 1 && target_count == 1 && slots[0] == 3);
    assert(battle_scene_md09_collect_skill_targets(SKILL_SCOPE_ALL_ALLIES, 1, 0,
        party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
        &targets_party, &target_count, slots) == 1);
    assert(targets_party == 1 && target_count == 4);
    assert(battle_scene_md09_collect_skill_targets(SKILL_SCOPE_ONE_ENEMY, 1, 1,
        party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
        &targets_party, &target_count, slots) == 0);
    assert(battle_scene_md09_collect_skill_targets(5, 1, 0,
        party_mask, enemy_mask, MD05_MAX_BATTLE_TARGETS,
        &targets_party, &target_count, slots) == 0);
    assert(battle_scene_md09_collect_skill_targets(SKILL_SCOPE_ALL_ALLIES, 1, 0,
        party_mask, enemy_mask, 2, &targets_party, &target_count, slots) == 0);
}

static void test_battle_md09_anchor(void) {
    s16 anchor_x = -1;
    s16 anchor_y = -1;
    assert(battle_scene_md09_anchor(0, 0, 10, 20, 40, 60, &anchor_x, &anchor_y) == 1);
    assert(anchor_x == 30 && anchor_y == 20);
    assert(battle_scene_md09_anchor(0, 1, 10, 20, 40, 60, &anchor_x, &anchor_y) == 1);
    assert(anchor_x == 30 && anchor_y == 50);
    assert(battle_scene_md09_anchor(0, 2, 10, 20, 40, 60, &anchor_x, &anchor_y) == 1);
    assert(anchor_x == 30 && anchor_y == 80);
    assert(battle_scene_md09_anchor(1, 0, 0, 0, 0, 0, &anchor_x, &anchor_y) == 1);
    assert(anchor_x == 160 && anchor_y == 0);
    assert(battle_scene_md09_anchor(1, 1, 0, 0, 0, 0, &anchor_x, &anchor_y) == 1);
    assert(anchor_x == 160 && anchor_y == 72);
    assert(battle_scene_md09_anchor(1, 2, 0, 0, 0, 0, &anchor_x, &anchor_y) == 1);
    assert(anchor_x == 160 && anchor_y == 144);
    assert(battle_scene_md09_anchor(0, 1, 10, 20, 0, 60, &anchor_x, &anchor_y) == 0);
    assert(battle_scene_md09_anchor(2, 1, 10, 20, 40, 60, &anchor_x, &anchor_y) == 0);
    assert(battle_scene_md09_anchor(0, 3, 10, 20, 40, 60, &anchor_x, &anchor_y) == 0);
    assert(battle_scene_md09_anchor(1, 1, 0, 0, 0, 0, NULL, &anchor_y) == 0);
    assert(battle_scene_animation_action_ticks(45, 99) == 99);
    assert(battle_scene_animation_action_ticks(45, 20) == 45);
    assert(battle_scene_md09_timing_due(1, 0) == 1);
    assert(battle_scene_md09_timing_due(3, 2) == 1);
    assert(battle_scene_md09_timing_due(3, 3) == 0);
    assert(battle_scene_md09_timing_due(0, 0) == 0);
    assert(battle_scene_md09_shake_step(32, 0) == 0);
    assert(battle_scene_md09_shake_step(31, 0) == -4);
    assert(battle_scene_md09_shake_step(30, -4) == -6);
    assert(battle_scene_md09_shake_step(29, -6) == -6);
    assert(battle_scene_md09_shake_step(1, 0) == -4);
    assert(battle_scene_md09_shake_step(0, -4) == 0);
    assert(battle_scene_md09_shake_step(33, 2) == 0);
    s16 shake_position = 0;
    for (u8 ticks_left = 31; ticks_left > 0u; ticks_left--) {
        s16 next_position = battle_scene_md09_shake_step(ticks_left, shake_position);
        s16 delta = (s16)(next_position - shake_position);
        assert(delta >= -5 && delta <= 5);
        assert(next_position >= -7 && next_position <= 7);
        shake_position = next_position;
    }
    assert(battle_scene_md09_shake_step(0, shake_position) == 0);
    assert(battle_scene_md09_flash_power(0, 31) == 31);
    assert(battle_scene_md09_flash_power(3, 31) == 25);
    assert(battle_scene_md09_flash_power(10, 31) == 10);
    assert(battle_scene_md09_flash_power(11, 31) == 0);
    assert(battle_scene_md09_flash_power(0, 0) == 0);
    assert(battle_scene_md09_flash_color(0x0E00u, 31, 0, 0, 31) == 0x000Eu);
    assert(battle_scene_md09_flash_color(0x0E00u, 31, 0, 0, 0) == 0x0E00u);
    u16 base_palettes[4][16] = {{0}};
    u16 flashed_palettes[4][16] = {{0}};
    base_palettes[0][1] = 0x0E00u;
    base_palettes[1][1] = 0x0E00u;
    base_palettes[2][1] = 0x0E00u;
    base_palettes[3][1] = 0x0E00u;
    const u16 *base_palette_refs[4] = {
        base_palettes[0], base_palettes[1], base_palettes[2], base_palettes[3]
    };
    /* A target flash after a screen flash starts again from base on every palette. */
    battle_scene_md09_flash_palettes(base_palette_refs, 0x0Fu, 31, 31, 31, 25, flashed_palettes);
    assert(flashed_palettes[0][1] != base_palettes[0][1]);
    battle_scene_md09_flash_palettes(base_palette_refs, (u8)(1u << 2u), 0, 31, 10, 31, flashed_palettes);
    assert(flashed_palettes[0][1] == base_palettes[0][1]);
    assert(flashed_palettes[1][1] == base_palettes[1][1]);
    assert(flashed_palettes[2][1] != base_palettes[2][1]);
    assert(flashed_palettes[3][1] == base_palettes[3][1]);
}

static void test_battle_md09_static_composite_eligibility(void) {
    BattleContext battle;
    memset(&battle, 0, sizeof(battle));
    battle.enemies[0].active = 1u;
    battle.enemies[1].active = 1u;

    assert(battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, 2u));
    assert(!battle_scene_md09_static_composite_eligible(
        NULL, 12u, 12u, 1u, 2u, 2u));
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 0u, 2u, 2u));
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 0u, 12u, 1u, 2u, 2u));
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 13u, 12u, 1u, 2u, 2u));
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 1u, 2u));
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, (u8)(MD05_MAX_ENEMIES + 1u)));

    battle.enemies[1].dead = 1u;
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, 2u));
    battle.enemies[1].dead = 0u;
    battle.enemies[1].active = 0u;
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, 2u));
    battle.enemies[1].active = 1u;

    battle.state = BATTLE_EXECUTE_ACTION;
    battle.active_slot = MD05_MAX_PARTY;
    battle.chosen_action = ACT_ATTACK;
    battle.timer_frames = 30u;
    assert(battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, 2u));
    battle.timer_frames = 31u;
    assert(!battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, 2u));
    battle.active_slot = 0u; /* Party attack lunge does not move the enemy composite. */
    assert(battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, 2u));
    battle.active_slot = MD05_MAX_PARTY;
    battle.chosen_action = ACT_SKILL;
    assert(battle_scene_md09_static_composite_eligible(
        &battle, 12u, 12u, 1u, 2u, 2u));
}

static void test_battle_md09_sprite_composition(void) {
    Md09SpriteTile placements[MD09_SPRITE_TILE_LIMIT];
    u8 count = 0;
    Md09SpriteTile first = { 13, 27, 42, 2, 2, 1, 0, 0, 0, 0 };
    Md09SpriteTile overlapping = { 13, 27, 43, 1, 1, 2, 3, 0, 0, 0 };
    assert(battle_scene_md09_queue_sprite_tile(
        placements, &count, MD09_SPRITE_TILE_LIMIT, &first));
    assert(battle_scene_md09_queue_sprite_tile(
        placements, &count, MD09_SPRITE_TILE_LIMIT, &overlapping));
    assert(count == 2);
    assert(placements[0].x == 13 && placements[0].y == 27 && placements[0].vram_tile == 42);
    assert(placements[1].x == 13 && placements[1].y == 27 && placements[1].vram_tile == 43);
    assert(placements[0].palette_index == 1 && placements[1].palette_index == 2);
    assert(placements[1].flip_flags == 3);

    Md09SpriteTile invalid = { 0, 0, 1, 1, 1, 4, 0, 0, 0, 0 };
    assert(!battle_scene_md09_queue_sprite_tile(
        placements, &count, MD09_SPRITE_TILE_LIMIT, &invalid));
    invalid.palette_index = 0;
    invalid.flip_flags = 4;
    assert(!battle_scene_md09_queue_sprite_tile(
        placements, &count, MD09_SPRITE_TILE_LIMIT, &invalid));
    assert(count == 2);

    while (count < MD09_SPRITE_TILE_LIMIT) {
        Md09SpriteTile tile = { (s16)count, 40, (u16)(100u + count), 1, 1, 0, 0, 0, 0, 0 };
        assert(battle_scene_md09_queue_sprite_tile(
            placements, &count, MD09_SPRITE_TILE_LIMIT, &tile));
    }
    assert(count == MD09_SPRITE_TILE_LIMIT);
    assert(!battle_scene_md09_queue_sprite_tile(
        placements, &count, MD09_SPRITE_TILE_LIMIT, &first));
    assert(!battle_scene_md09_queue_sprite_tile(placements, &count, 81, &first));
    /* Explicit boundary tests: SAT 79/80/81 */
    assert(battle_scene_md09_sprite_budget_fits(79, 0));
    assert(battle_scene_md09_sprite_budget_fits(64, 16));
    assert(battle_scene_md09_sprite_budget_fits(0, 80));
    assert(!battle_scene_md09_sprite_budget_fits(65, 16));
    assert(!battle_scene_md09_sprite_budget_fits(81, 0));

    /* Column-major vertical coalescing (1x1..1x4) preserves palette, flip, cell_phase and VRAM order. */
    Md09SpriteTile strip[6] = {
        { 40, 16, 200, 1, 1, 1, 0, 0, 0, 7 },
        { 40, 24, 201, 1, 1, 1, 0, 0, 0, 7 },
        { 40, 32, 202, 1, 1, 1, 0, 0, 0, 7 },
        { 40, 40, 203, 1, 1, 1, 0, 0, 0, 7 },
        { 40, 48, 204, 1, 1, 1, 0, 0, 0, 7 }, /* starts a new strip (max height 4) */
        { 40, 56, 205, 1, 1, 1, 2, 0, 0, 7 }  /* vflip != 0 must not merge */
    };
    u8 merged = battle_scene_md09_coalesce_sprites(strip, 6);
    assert(merged == 3);
    assert(strip[0].height_tiles == 4 && strip[0].vram_tile == 200 && strip[0].cell_phase == 7);
    assert(strip[1].height_tiles == 1 && strip[1].vram_tile == 204 && strip[1].cell_phase == 7);
    assert(strip[2].height_tiles == 1 && strip[2].flip_flags == 2 && strip[2].cell_phase == 7);

    /* Hardware 19/20/21 sprites-per-scanline and 312/320/328 px-per-scanline boundary checks. */
    Md09SpriteTile line[21];
    for (u8 i = 0; i < 21; i++) {
        line[i] = (Md09SpriteTile){ (s16)(i * 8), 32, (u16)(300u + i), 1, 1, 0, 0, 0, 0, 0 };
    }
    assert(battle_scene_md09_scanline_budget_fits(line, 19, MD09_SPRITES_PER_SCANLINE_LIMIT) == 1);
    assert(battle_scene_md09_scanline_budget_fits(line, 20, MD09_SPRITES_PER_SCANLINE_LIMIT) == 1);
    assert(battle_scene_md09_scanline_budget_fits(line, 21, MD09_SPRITES_PER_SCANLINE_LIMIT) == 0);

    Md09SpriteTile wide[11];
    for (u8 i = 0; i < 9; i++) {
        wide[i] = (Md09SpriteTile){ (s16)(i * 32), 40, (u16)(400u + i), 4, 2, 0, 0, 0, 0, 0 };
    }
    wide[9] = (Md09SpriteTile){ 288, 40, 409, 3, 2, 0, 0, 0, 0, 0 }; /* 9*32 + 24 = 312px */
    assert(battle_scene_md09_global_scanline_budget_fits(
        wide, 10, MD09_SPRITES_PER_SCANLINE_LIMIT, MD09_SPRITE_PIXELS_PER_SCANLINE_LIMIT) == 1);
    wide[9].width_tiles = 4; /* 10*32 = 320px */
    wide[10] = (Md09SpriteTile){ 0, 40, 410, 1, 1, 0, 0, 0, 0, 0 }; /* 320 + 8 = 328px */
    assert(battle_scene_md09_global_scanline_budget_fits(
        wide, 10, MD09_SPRITES_PER_SCANLINE_LIMIT, MD09_SPRITE_PIXELS_PER_SCANLINE_LIMIT) == 1);
    assert(battle_scene_md09_global_scanline_budget_fits(
        wide, 11, MD09_SPRITES_PER_SCANLINE_LIMIT, MD09_SPRITE_PIXELS_PER_SCANLINE_LIMIT) == 0);

    /* Fail-closed troop LDB ID lookup (non-sequential IDs, zero silent fallback). */
    const Md05TroopSpec troops[2] = {
        { 1, "Primary", 1, { { 0, 72, 64 } } },
        { 12, "BossTroop", 1, { { 0, 72, 64 } } }
    };
    u8 resolved = 99;
    assert(battle_scene_resolve_troop_index(12, troops, 2, &resolved) == 1 && resolved == 1);
    assert(battle_scene_resolve_troop_index(0, troops, 2, &resolved) == 1 && resolved == 0);
    assert(battle_scene_resolve_troop_index(25, troops, 2, &resolved) == 0);

    /* Physical 60Hz VBlank proportional transparency over 12 VBlanks. */
    u8 vis0 = 0, vis25 = 0, vis50 = 0, vis75 = 0, vis100 = 0;
    for (u8 vb = 0; vb < 12; vb++) {
        vis0 += battle_scene_md09_transparency_visible(0, vb, 0);
        vis25 += battle_scene_md09_transparency_visible(25, vb, 0);
        vis50 += battle_scene_md09_transparency_visible(50, vb, 0);
        vis75 += battle_scene_md09_transparency_visible(75, vb, 0);
        vis100 += battle_scene_md09_transparency_visible(100, vb, 0);
    }
    assert(vis0 == 12 && vis25 == 9 && vis50 == 6 && vis75 == 3 && vis100 == 0);

    /* Unconditional composition budget validation (even with 0 animation effects). */
    u8 comp_err = MD09_ERR_NONE;
    assert(battle_scene_validate_composition_budget(wide, 10, 0, &comp_err) == 1 && comp_err == MD09_ERR_NONE);
    assert(battle_scene_validate_composition_budget(wide, 10, 1, &comp_err) == 0 && comp_err == MD09_ERR_SAT_BUDGET);
    assert(battle_scene_validate_composition_budget(wide, 11, 0, &comp_err) == 0 && comp_err == MD09_ERR_SCANLINE);

    /* Finalization helper must block VDP emission (emit_count == 0) on budget violations. */
    u8 emit_count = 99;
    assert(battle_scene_finalize_vdp_composition(wide, 10, 0, &emit_count, &comp_err) == 1
        && emit_count == 10 && comp_err == MD09_ERR_NONE);
    assert(battle_scene_finalize_vdp_composition(wide, 10, 1, &emit_count, &comp_err) == 0
        && emit_count == 0 && comp_err == MD09_ERR_SAT_BUDGET);
    assert(battle_scene_finalize_vdp_composition(wide, 11, 0, &emit_count, &comp_err) == 0
        && emit_count == 0 && comp_err == MD09_ERR_SCANLINE);

    /* Coalescence must NOT merge vertically adjacent fragments with different cell_phase. */
    Md09SpriteTile phase_pair[2] = {
        { 40, 40, 200, 1, 1, 3, 0, 1, 50, 0 },
        { 40, 48, 201, 1, 1, 3, 0, 1, 50, 1 }
    };
    u8 merged_diff_phase = battle_scene_md09_coalesce_sprites(phase_pair, 2);
    assert(merged_diff_phase == 2);
    assert(phase_pair[0].height_tiles == 1 && phase_pair[0].cell_phase == 0);
    assert(phase_pair[1].height_tiles == 1 && phase_pair[1].cell_phase == 1);

    /* Distinct target instances (upper 4 bits) on the same cell index must not share identical phase. */
    assert(battle_scene_md09_transparency_visible(50, 0, 0x00)
        != battle_scene_md09_transparency_visible(50, 0, 0x10));

    /* Out-of-range actor identity must return NULL instead of silently remapping to actor 0. */
    PartyMemberRuntime invalid_member;
    memset(&invalid_member, 0, sizeof(invalid_member));
    invalid_member.actor_spec_index = 0xFFFFu;
    assert(runtime_actor_db_for(&invalid_member) == NULL);
}

static void test_battle_md09_pixel_compositor(void) {
    Md09CompositePlane plane;
    u8 composite_pixels[4u * MD_VRAM_TILE_BYTES];
    u8 first[MD_VRAM_TILE_BYTES] = { 0 };
    u8 second[MD_VRAM_TILE_BYTES] = { 0 };
    first[0] = 0x30;  /* pixel (0,0) = 3 */
    second[0] = 0x57; /* pixel (0,0) = 5, pixel (1,0) = 7 */

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 16, 8, first, 2, 0, 1));
    assert(plane.tile_count == 1u && plane.active_cell_count == 1u);
    assert(plane.palette_tile_counts[2] == 1u);
    assert(plane.cell_tiles[42][0] != 0u && plane.cell_tiles[42][1] == 0u);
    assert(memcmp(composite_pixels, first, MD_VRAM_TILE_BYTES) == 0);

    u8 flip_source[MD_VRAM_TILE_BYTES];
    u8 flip_expected[MD_VRAM_TILE_BYTES];
    memset(flip_source, 0, sizeof(flip_source));
    for (u8 y = 0u; y < 8u; y++) {
        for (u8 x = 0u; x < 8u; x++) {
            u8 color = (u8)((x + y * 3u) & 0x0Fu);
            u16 offset = (u16)y * 4u + x / 2u;
            if (x & 1u) flip_source[offset] = (u8)((flip_source[offset] & 0xF0u) | color);
            else flip_source[offset] = (u8)((flip_source[offset] & 0x0Fu) | (u8)(color << 4));
        }
    }
    for (u8 flags = 1u; flags <= 3u; flags++) {
        assert(resource_md09_transform_tile_4bpp(flip_source, flags, flip_expected));
        assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4u));
        assert(battle_scene_md09_composite_plane_add_tile(
            &plane, 16, 8, flip_source, 1u, flags, 1u));
        assert(plane.tile_count == 1u && plane.active_cell_count == 1u);
        assert(plane.palette_tile_counts[1] == 1u);
        assert(memcmp(composite_pixels, flip_expected, MD_VRAM_TILE_BYTES) == 0);
    }

    u8 empty[MD_VRAM_TILE_BYTES] = { 0 };
    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, empty, 2, 0, 1));
    assert(plane.tile_count == 0u && plane.active_cell_count == 0u);
    assert(plane.palette_tile_counts[2] == 0u);
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, empty, 2u, 3u, 1u));
    assert(plane.tile_count == 0u && plane.active_cell_count == 0u);

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 4, 5, first, 2, 0, 1));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 4, 5, second, 2, 0, 1));
    assert(plane.tile_count == 1);
    assert((composite_pixels[22] >> 4) == 3); /* earlier SAT entry wins */
    assert((composite_pixels[22] & 0x0F) == 7); /* later opaque pixel fills transparency */

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, first, 2, 1, 1));
    assert((composite_pixels[0] >> 4) == 0); /* horizontal flip moves x=0 to x=7 */
    assert((composite_pixels[3] & 0x0F) == 3);

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, first, 2, 0, 1));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, second, 3, 0, 1));
    assert(plane.tile_count == 2);
    assert(plane.palette_tile_counts[2] == 1u && plane.palette_tile_counts[3] == 1u);
    assert((plane.cell_tiles[0][0] & 0x03FFu) == 1u);
    assert(((plane.cell_tiles[0][0] >> 10) & 3u) == 2u);
    assert((plane.cell_tiles[0][1] & 0x03FFu) == 2u);
    assert(((plane.cell_tiles[0][1] >> 10) & 3u) == 3u);
    assert((composite_pixels[0] >> 4) == 3); /* earlier PAL2 owner stays opaque */
    assert((composite_pixels[MD_VRAM_TILE_BYTES] >> 4) == 0); /* later PAL3 overlap masked */
    assert((composite_pixels[MD_VRAM_TILE_BYTES] & 0x0F) == 7); /* disjoint PAL3 pixel retained */

    /* Reusing the first palette must not overwrite an opaque pixel owned by slot 1. */
    u8 later_first_palette[MD_VRAM_TILE_BYTES] = { 0 };
    later_first_palette[0] = 0x09; /* pixel (0,0) transparent, pixel (1,0) = 9 */
    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, first, 2, 0, 1));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, second, 3, 0, 1));
    assert(battle_scene_md09_composite_plane_add_tile(
        &plane, 0, 0, later_first_palette, 2, 0, 1));
    assert((composite_pixels[0] >> 4) == 3); /* PAL2's original pixel remains */
    assert((composite_pixels[0] & 0x0F) == 0); /* PAL2 cannot replace slot 1's owner */
    assert((composite_pixels[MD_VRAM_TILE_BYTES] & 0x0F) == 7); /* PAL3 retains pixel (1,0) */

    u8 third[MD_VRAM_TILE_BYTES] = { 0 };
    third[1] = 0x08; /* an unowned pixel with a third palette */
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, third, 1, 0, 1) == 0);

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, first, 2, 0, 1));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 8, 0, first, 2, 0, 1));
    assert(plane.tile_count == 2);
    assert(plane.palette_tile_counts[2] == 2u);
    assert(battle_scene_md09_composite_plane_compact(&plane));
    assert(plane.tile_count == 1);
    assert(plane.palette_tile_counts[2] == 2u); /* Count cell slots, not unique tile patterns. */
    assert(plane.cell_tiles[0][0] == plane.cell_tiles[1][0]);

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 1));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, first, 2, 0, 0));
    assert(plane.tile_count == 0); /* hidden transparency phase emits nothing */
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, first, 2, 0, 1));
    assert(!battle_scene_md09_composite_plane_add_tile(&plane, 8, 0, first, 2, 0, 1));
}

static void test_battle_md09_sparse_plane_reset(void) {
    Md09CompositePlane plane = { 0 };
    u8 composite_pixels[4u * MD_VRAM_TILE_BYTES];
    u8 source[MD_VRAM_TILE_BYTES] = { 0x30u };

    assert(battle_scene_md09_composite_plane_begin_sparse(&plane, composite_pixels, 4u));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, source, 2u, 0u, 1u));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 8, 0, source, 2u, 0u, 1u));
    assert(plane.active_cell_count == 2u);
    assert(battle_scene_md09_composite_plane_begin_sparse(&plane, composite_pixels, 4u));
    assert(plane.active_cell_count == 0u);
    assert(plane.palette_tile_counts[2] == 0u && plane.palette_tile_counts[3] == 0u);
    assert(plane.cell_tiles[0][0] == 0u && plane.cell_tiles[1][0] == 0u);

    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, source, 3u, 0u, 1u));
    assert(plane.active_cell_count == 1u);
    assert(battle_scene_md09_composite_plane_begin_sparse(&plane, composite_pixels, 4u));
    assert(plane.active_cell_count == 0u && plane.cell_tiles[0][0] == 0u);
}

typedef struct {
    const u8 *pixels;
    s16 x;
    s16 y;
    u8 palette;
    u8 flip;
} Md09TestSourceTile;

static u8 test_md09_source_pixel(const u8 *pixels, u8 x, u8 y) {
    u8 packed = pixels[(u16)y * 4u + (x >> 1)];
    return (u8)((x & 1u) ? (packed & 0x0Fu) : (packed >> 4));
}

static void test_md09_source_set_pixel(u8 *pixels, u8 x, u8 y, u8 color) {
    u16 offset = (u16)y * 4u + (x >> 1);
    if (x & 1u) pixels[offset] = (u8)((pixels[offset] & 0xF0u) | color);
    else pixels[offset] = (u8)((pixels[offset] & 0x0Fu) | (u8)(color << 4));
}

static void test_md09_reference_composite(
    u8 *expected,
    const Md09TestSourceTile *source
) {
    for (u8 sy = 0u; sy < 8u; sy++) {
        for (u8 sx = 0u; sx < 8u; sx++) {
            u8 src_x = (source->flip & 1u) ? (u8)(7u - sx) : sx;
            u8 src_y = (source->flip & 2u) ? (u8)(7u - sy) : sy;
            u8 color = test_md09_source_pixel(source->pixels, src_x, src_y);
            s16 x = (s16)(source->x + sx);
            s16 y = (s16)(source->y + sy);
            if (color == 0u || x < 0 || x >= 16 || y < 0 || y >= 16) continue;
            u16 offset = (u16)y * 16u + (u16)x;
            if (expected[offset] == 0u) {
                expected[offset] = (u8)(((source->palette + 1u) << 4) | color);
            }
        }
    }
}

static void test_battle_md09_composite_frame_parity(void) {
    Md09CompositePlane plane;
    u8 composite_pixels[16u * MD_VRAM_TILE_BYTES];
    u8 source_pixels[3][MD_VRAM_TILE_BYTES] = { { 0 } };
    u8 expected[16u * 16u] = { 0 };
    for (u8 source = 0u; source < 3u; source++) {
        for (u8 y = 0u; y < 8u; y++) {
            for (u8 x = 0u; x < 8u; x++) {
                if (((x + y + source) % 4u) == 0u) continue;
                u8 color = (u8)(((x * 3u + y * 5u + source) % 15u) + 1u);
                test_md09_source_set_pixel(source_pixels[source], x, y, color);
            }
        }
    }

    const Md09TestSourceTile sources[3] = {
        { source_pixels[0], -2, 0, 2, 1 },
        { source_pixels[1], 3, 4, 3, 2 },
        { source_pixels[2], 8, 7, 2, 3 }
    };
    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 16u));
    for (u8 i = 0u; i < 3u; i++) {
        test_md09_reference_composite(expected, &sources[i]);
        assert(battle_scene_md09_composite_plane_add_tile(
            &plane, sources[i].x, sources[i].y, sources[i].pixels,
            sources[i].palette, sources[i].flip, 1u));
    }
    assert(battle_scene_md09_composite_plane_compact(&plane));

    for (u8 y = 0u; y < 16u; y++) {
        for (u8 x = 0u; x < 16u; x++) {
            u16 cell = (u16)((y >> 3) * MD09_COMPOSITE_PLANE_W_TILES + (x >> 3));
            u8 actual = 0u;
            for (u8 slot = 0u; slot < 2u; slot++) {
                u16 ref = plane.cell_tiles[cell][slot];
                if ((ref & 0x1000u) == 0u) continue;
                u16 tile_index = (u16)((ref & 0x03FFu) - 1u);
                u8 palette = (u8)((ref >> 10) & 3u);
                const u8 *tile = &composite_pixels[(u32)tile_index * MD_VRAM_TILE_BYTES];
                u8 color = test_md09_source_pixel(tile, (u8)(x & 7u), (u8)(y & 7u));
                if (color != 0u) {
                    assert(actual == 0u); /* Output palette tiles have disjoint ownership masks. */
                    actual = (u8)(((palette + 1u) << 4) | color);
                }
            }
            assert(actual == expected[(u16)y * 16u + x]);
        }
    }
}

static void test_battle_md09_composite_plane_compaction(void) {
    Md09CompositePlane plane;
    u8 composite_pixels[80u * MD_VRAM_TILE_BYTES];
    u8 source_pixels[64u][MD_VRAM_TILE_BYTES];
    memset(source_pixels, 0, sizeof(source_pixels));
    for (u8 tile = 0u; tile < 64u; tile++) {
        for (u8 byte = 0u; byte < MD_VRAM_TILE_BYTES; byte++) {
            source_pixels[tile][byte] = (u8)((u16)tile * 37u + (u16)byte * 13u);
        }
    }

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 80u));
    for (u8 tile = 0u; tile < 64u; tile++) {
        s16 x = (s16)((tile % 40u) * 8u);
        s16 y = (s16)((tile / 40u) * 8u);
        assert(battle_scene_md09_composite_plane_add_tile(
            &plane, x, y, source_pixels[tile], (u8)(tile & 3u), 0u, 1u));
    }
    /* Same pixels under a different palette must share VRAM tile bytes, not palette refs. */
    assert(battle_scene_md09_composite_plane_add_tile(
        &plane, 0, 16, source_pixels[0], 3u, 0u, 1u));
    assert(plane.tile_count == 65u);
    assert(plane.active_cell_count == 65u);
    assert(battle_scene_md09_composite_plane_compact(&plane));
    assert(plane.tile_count == 64u);
    assert(plane.active_cell_count == 65u);

    u16 first_cell = 0u;
    u16 alias_cell = (u16)(2u * MD09_COMPOSITE_PLANE_W_TILES);
    u16 first_ref = plane.cell_tiles[first_cell][0];
    u16 alias_ref = plane.cell_tiles[alias_cell][0];
    assert((first_ref & 0x1000u) != 0u && (alias_ref & 0x1000u) != 0u);
    u16 first_tile = (u16)((first_ref & 0x03FFu) - 1u);
    u16 alias_tile = (u16)((alias_ref & 0x03FFu) - 1u);
    u8 first_palette = (u8)((first_ref >> 10) & 3u);
    u8 alias_palette = (u8)((alias_ref >> 10) & 3u);
    assert(first_tile == alias_tile);
    assert(first_palette == 0u && alias_palette == 3u);
}

static u8 test_md09_composite_plane_pixel(
    const Md09CompositePlane *plane,
    const u8 *composite_pixels,
    u16 x,
    u16 y
) {
    u16 cell = (u16)((y >> 3) * MD09_COMPOSITE_PLANE_W_TILES + (x >> 3));
    for (u8 slot = 0u; slot < 2u; slot++) {
        u16 ref = plane->cell_tiles[cell][slot];
        if ((ref & 0x1000u) == 0u) continue;
        u16 tile_index = (u16)((ref & 0x03FFu) - 1u);
        u8 palette = (u8)((ref >> 10) & 3u);
        const u8 *tile = &composite_pixels[(u32)tile_index * MD_VRAM_TILE_BYTES];
        u8 color = test_md09_source_pixel(tile, (u8)(x & 7u), (u8)(y & 7u));
        if (color != 0u) return (u8)(((palette + 1u) << 4) | color);
    }
    return 0u;
}

static void test_battle_md09_composite_plane_clipped_edges_match_reference(void) {
    static const s16 positions[][2] = {
        { -7, 32 }, { -1, 32 }, { 312, 32 }, { 319, 32 },
        { 32, -7 }, { 32, -1 }, { 32, 136 }, { 32, 143 },
        { -7, -7 }, { 319, -7 }, { -7, 143 }, { 319, 143 }
    };
    Md09CompositePlane plane = { 0 };
    u8 composite_pixels[4u * MD_VRAM_TILE_BYTES];
    u8 source[MD_VRAM_TILE_BYTES] = { 0 };

    for (u8 y = 0u; y < 8u; y++) {
        for (u8 x = 0u; x < 8u; x++) {
            u8 color = ((x * 3u + y * 5u) % 4u) == 0u
                ? 0u
                : (u8)(((x + y * 2u) % 15u) + 1u);
            test_md09_source_set_pixel(source, x, y, color);
        }
    }

    for (u8 pos = 0u; pos < sizeof(positions) / sizeof(positions[0]); pos++) {
        s16 x = positions[pos][0];
        s16 y = positions[pos][1];
        s16 visible_x0 = x < 0 ? 0 : x;
        s16 visible_y0 = y < 0 ? 0 : y;
        s16 visible_x1 = (s16)(x + 8) > (s16)MD_VIEW_W_PX
            ? (s16)MD_VIEW_W_PX : (s16)(x + 8);
        s16 visible_y1 = (s16)(y + 8) > (s16)MD_BATTLE_FIELD_H_PX
            ? (s16)MD_BATTLE_FIELD_H_PX : (s16)(y + 8);

        for (u8 flip = 0u; flip < 4u; flip++) {
            u8 expected[64] = { 0 };
            assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4u));

            for (u8 sy = 0u; sy < 8u; sy++) {
                for (u8 sx = 0u; sx < 8u; sx++) {
                    u8 src_x = (flip & 1u) ? (u8)(7u - sx) : sx;
                    u8 src_y = (flip & 2u) ? (u8)(7u - sy) : sy;
                    u8 color = test_md09_source_pixel(source, src_x, src_y);
                    s16 dst_x = (s16)(x + sx);
                    s16 dst_y = (s16)(y + sy);
                    if (color == 0u || dst_x < visible_x0 || dst_x >= visible_x1
                        || dst_y < visible_y0 || dst_y >= visible_y1) continue;
                    u16 expected_index = (u16)(dst_y - visible_y0) * 8u
                        + (u16)(dst_x - visible_x0);
                    expected[expected_index] = (u8)((3u << 4) | color);
                }
            }

            assert(battle_scene_md09_composite_plane_add_tile(
                &plane, x, y, source, 2u, flip, 1u));
            for (s16 dst_y = visible_y0; dst_y < visible_y1; dst_y++) {
                for (s16 dst_x = visible_x0; dst_x < visible_x1; dst_x++) {
                    u16 expected_index = (u16)(dst_y - visible_y0) * 8u
                        + (u16)(dst_x - visible_x0);
                    assert(test_md09_composite_plane_pixel(
                        &plane, composite_pixels, (u16)dst_x, (u16)dst_y)
                        == expected[expected_index]);
                }
            }
        }
    }
}

static void test_battle_md09_composite_plane_clipped_edges(void) {
    Md09CompositePlane plane = { 0 };
    u8 composite_pixels[4u * MD_VRAM_TILE_BYTES];
    u8 source[MD_VRAM_TILE_BYTES];
    memset(source, 0x11, sizeof(source));

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4u));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 319, 143, source, 2u, 0u, 1u));
    assert(plane.tile_count == 1u && plane.active_cell_count == 1u);
    u16 bottom_right_cell = (u16)(17u * MD09_COMPOSITE_PLANE_W_TILES + 39u);
    u16 ref = plane.cell_tiles[bottom_right_cell][0];
    assert((ref & 0x1000u) != 0u);
    u16 tile_index = (u16)((ref & 0x03FFu) - 1u);
    const u8 *tile = &composite_pixels[(u32)tile_index * MD_VRAM_TILE_BYTES];
    for (u8 y = 0u; y < 8u; y++) {
        for (u8 x = 0u; x < 8u; x++) {
            assert(test_md09_source_pixel(tile, x, y) == ((x == 7u && y == 7u) ? 1u : 0u));
        }
    }

    assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4u));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 320, 143, source, 2u, 0u, 1u));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 319, 144, source, 2u, 0u, 1u));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, -8, 0, source, 2u, 0u, 1u));
    assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, -8, source, 2u, 0u, 1u));
    assert(plane.tile_count == 0u && plane.active_cell_count == 0u);
}

static void test_battle_md09_compactor_hash_generation_wrap(void) {
    Md09CompositePlane plane = { 0 };
    u8 composite_pixels[4u * MD_VRAM_TILE_BYTES];
    u8 first[MD_VRAM_TILE_BYTES] = { 0x12u };
    u8 second[MD_VRAM_TILE_BYTES] = { 0x34u };

    /* Reuse the static hash table through more than two 6-bit generation wraps. */
    for (u16 cycle = 0u; cycle < 130u; cycle++) {
        assert(battle_scene_md09_composite_plane_begin(&plane, composite_pixels, 4u));
        assert(battle_scene_md09_composite_plane_add_tile(&plane, 0, 0, first, 0u, 0u, 1u));
        assert(battle_scene_md09_composite_plane_add_tile(&plane, 8, 0, second, 1u, 0u, 1u));
        assert(battle_scene_md09_composite_plane_add_tile(&plane, 16, 0, first, 2u, 0u, 1u));
        assert(plane.tile_count == 3u);
        assert(battle_scene_md09_composite_plane_compact(&plane));
        assert(plane.tile_count == 2u);

        u16 first_ref = plane.cell_tiles[0][0];
        u16 second_ref = plane.cell_tiles[1][0];
        u16 alias_ref = plane.cell_tiles[2][0];
        assert((first_ref & 0x03FFu) == (alias_ref & 0x03FFu));
        assert((first_ref & 0x03FFu) != (second_ref & 0x03FFu));
    }
}

static void test_resource_md09_sprite_block_packing(void) {
    Md09SpriteBlockTileRef row_major[16];
    Md09SpriteBlockTileRef column_major[16];
    u8 offset_x = 0u, offset_y = 0u, width_tiles = 0u, height_tiles = 0u;
    u8 palette = 0xFFu;
    for (u8 y = 0; y < 4u; y++) {
        for (u8 x = 0; x < 4u; x++) {
            row_major[(u16)y * 4u + x] = (Md09SpriteBlockTileRef){
                (u16)(100u + y * 4u + x), 2, 0, 1
            };
        }
    }
    /* Transparent positions do not constrain the block palette/flip and upload as blank tiles. */
    row_major[2u * 4u + 1u] = (Md09SpriteBlockTileRef){ 900, 3, 3, 0 };
    assert(resource_md09_pack_sprite_block(row_major, column_major, &offset_x, &offset_y,
        &width_tiles, &height_tiles, &palette) == 1);
    assert(palette == 2u && offset_x == 0u && offset_y == 0u
        && width_tiles == 4u && height_tiles == 4u);
    for (u8 x = 0; x < 4u; x++) {
        for (u8 y = 0; y < 4u; y++) {
            Md09SpriteBlockTileRef *actual = &column_major[(u16)x * 4u + y];
            Md09SpriteBlockTileRef *expected = &row_major[(u16)y * 4u + x];
            if (x == 1u && y == 2u) {
                assert(actual->opaque == 0u && actual->tile_key == 0u);
            } else {
                assert(actual->opaque == 1u && actual->tile_key == expected->tile_key);
            }
        }
    }

    Md09SpriteBlockTileRef invalid[16];
    memcpy(invalid, row_major, sizeof(invalid));
    invalid[0].palette_index = 1;
    memset(column_major, 0xA5, sizeof(column_major));
    palette = 0xFFu;
    assert(resource_md09_pack_sprite_block(invalid, column_major, &offset_x, &offset_y,
        &width_tiles, &height_tiles, &palette) == 0);
    assert(((const u8 *)column_major)[0] == 0xA5u && palette == 0xFFu);
    memcpy(invalid, row_major, sizeof(invalid));
    invalid[0].flip_flags = 1;
    invalid[1].flip_flags = 2;
    invalid[2].flip_flags = 3;
    assert(resource_md09_pack_sprite_block(invalid, column_major, &offset_x, &offset_y,
        &width_tiles, &height_tiles, &palette) == 1);
    assert(column_major[0].flip_flags == invalid[0].flip_flags
        && column_major[4].flip_flags == invalid[1].flip_flags
        && column_major[8].flip_flags == invalid[2].flip_flags);
    for (u8 i = 0; i < 16u; i++) invalid[i].opaque = 0;
    assert(resource_md09_pack_sprite_block(invalid, column_major, &offset_x, &offset_y,
        &width_tiles, &height_tiles, &palette) == 0);

    u16 tile_indices[20];
    u8 tile_flip_flags[20];
    for (u8 i = 0; i < 20u; i++) {
        tile_indices[i] = 0xAAAAu;
        tile_flip_flags[i] = 0xAAu;
    }
    u16 tile_count = 5;
    assert(resource_md09_append_sprite_block(column_major, 4u, 4u,
        tile_indices, tile_flip_flags, &tile_count, 20) == 0);
    assert(tile_count == 5u && tile_indices[5] == 0xAAAAu && tile_flip_flags[5] == 0xAAu);
    tile_count = 0;
    palette = 0xFFu;
    assert(resource_md09_pack_sprite_block(row_major, column_major, &offset_x, &offset_y,
        &width_tiles, &height_tiles, &palette) == 1);
    assert(resource_md09_append_sprite_block(column_major, width_tiles, height_tiles,
        tile_indices, tile_flip_flags, &tile_count, 16) == 1);
    assert(tile_count == 16u && tile_indices[6] == 0xFFFFu);
    assert(tile_flip_flags[6] == 0u && tile_flip_flags[0] == row_major[0].flip_flags);
    assert(tile_indices[0] == row_major[0].tile_key);
    assert(tile_indices[4] == row_major[1].tile_key);

    memset(row_major, 0, sizeof(row_major));
    row_major[1u * 4u + 3u] = (Md09SpriteBlockTileRef){ 501, 1, 0, 1 };
    row_major[2u * 4u + 3u] = (Md09SpriteBlockTileRef){ 502, 1, 0, 1 };
    assert(resource_md09_pack_sprite_block(row_major, column_major, &offset_x, &offset_y,
        &width_tiles, &height_tiles, &palette) == 1);
    assert(offset_x == 3u && offset_y == 1u && width_tiles == 1u && height_tiles == 2u);
    assert(column_major[0].tile_key == 501u && column_major[1].tile_key == 502u);
    tile_count = 0u;
    assert(resource_md09_append_sprite_block(column_major, width_tiles, height_tiles,
        tile_indices, tile_flip_flags, &tile_count, 2u) == 1);
    assert(tile_count == 2u && tile_indices[0] == 501u && tile_indices[1] == 502u);

    /* A fully opaque, single-palette 12x12 cell can be represented by nine 4x4 blocks.
     * This proves packer capacity only; it does not claim that a runtime animation uses
     * this shape or that the SAT reaches the same entry count. */
    u16 packed_cells = 0u;
    u16 packed_tiles = 0u;
    for (u8 block_y = 0; block_y < 3u; block_y++) {
        for (u8 block_x = 0; block_x < 3u; block_x++) {
            for (u8 y = 0; y < 4u; y++) {
                for (u8 x = 0; x < 4u; x++) {
                    row_major[(u16)y * 4u + x] = (Md09SpriteBlockTileRef){
                        (u16)(block_y * 48u + block_x * 4u + y * 12u + x), 2, 0, 1
                    };
                }
            }
            assert(resource_md09_pack_sprite_block(row_major, column_major, &offset_x, &offset_y,
                &width_tiles, &height_tiles, &palette) == 1);
            assert(offset_x == 0u && offset_y == 0u
                && width_tiles == 4u && height_tiles == 4u && palette == 2u);
            packed_cells++;
            packed_tiles = (u16)(packed_tiles + width_tiles * height_tiles);
        }
    }
    assert(packed_cells == 9u && packed_tiles == 144u);

    /* A 4bpp tile transformed for each source ref must match hardware H/V flips. */
    u8 tile_source[MD_VRAM_TILE_BYTES];
    u8 tile_transformed[MD_VRAM_TILE_BYTES];
    memset(tile_source, 0, sizeof(tile_source));
    for (u8 y = 0u; y < 8u; y++) {
        for (u8 x = 0u; x < 8u; x++) {
            u8 color = (u8)((y * 8u + x) & 0x0Fu);
            u16 byte_index = (u16)y * 4u + x / 2u;
            if (x & 1u) tile_source[byte_index] = (u8)((tile_source[byte_index] & 0xF0u) | color);
            else tile_source[byte_index] = (u8)((tile_source[byte_index] & 0x0Fu) | (u8)(color << 4));
        }
    }
    for (u8 flags = 0u; flags <= 3u; flags++) {
        assert(resource_md09_transform_tile_4bpp(tile_source, flags, tile_transformed) == 1);
        for (u8 y = 0u; y < 8u; y++) {
            for (u8 x = 0u; x < 8u; x++) {
                u8 source_x = (flags & 1u) ? (u8)(7u - x) : x;
                u8 source_y = (flags & 2u) ? (u8)(7u - y) : y;
                u8 source_byte = tile_source[(u16)source_y * 4u + source_x / 2u];
                u8 expected = (source_x & 1u) ? (u8)(source_byte & 0x0Fu) : (u8)(source_byte >> 4);
                u8 actual_byte = tile_transformed[(u16)y * 4u + x / 2u];
                u8 actual = (x & 1u) ? (u8)(actual_byte & 0x0Fu) : (u8)(actual_byte >> 4);
                assert(actual == expected);
            }
        }
    }
    assert(resource_md09_transform_tile_4bpp(tile_source, 4u, tile_transformed) == 0);
}

int main(void) {
    test_party_domain();
    test_resource_budgets_and_telemetry();
    test_audio_state_transitions();
    test_persistence_pack_unpack_abi();
    test_explore_camera_priority_and_movement();
    test_ui_and_battle_pose_helpers();
    test_battle_md09_animation_request();
    test_battle_md09_skill_scope_targets();
    test_battle_md09_anchor();
    test_battle_md09_static_composite_eligibility();
    test_battle_md09_sprite_composition();
    test_battle_md09_pixel_compositor();
    test_battle_md09_composite_frame_parity();
    test_battle_md09_composite_plane_compaction();
    test_battle_md09_composite_plane_clipped_edges_match_reference();
    test_battle_md09_composite_plane_clipped_edges();
    test_battle_md09_compactor_hash_generation_wrap();
    test_battle_md09_sparse_plane_reset();
    test_resource_md09_sprite_block_packing();
    printf("runtime modules: state, resource_mgr, audio_mgr, persistence_mgr, ui_renderer, explore_scene and battle_scene passed\n");
    return 0;
}
