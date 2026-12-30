#include "../src/battle_fsm.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

static void press(BattleContext *bc, u16 button) {
    battle_step_frame(bc, button, 0);
}

static void start_test_battle(BattleContext *bc, u8 *inventory) {
    static const u16 first_actor[] = { 0 };
    battle_start_with_party(bc, 0, first_actor, 1, 12345, 40, 100, 20, 30, 0, 0, inventory);
    bc->state = BATTLE_PLAYER_MENU;
    bc->active_slot = 0;
    bc->party[0].atb_gauge = MD05_ATB_MAX;
}

static void test_project_party_order_and_actor_mapping(void) {
    BattleContext bc;
    u8 inventory[MD07_MAX_INV_SLOTS] = { 0 };
    static const u16 authored_party[] = { 3, 1, 2, 0 };

    battle_start_with_party(&bc, 0, authored_party, 4, 12345, 40, 100, 20, 30, 0, 0, inventory);

    assert(bc.party[0].active && bc.party[0].spec_index == 3 && bc.party[0].asset_index == 0);
    assert(bc.party[1].active && bc.party[1].spec_index == 1 && bc.party[1].asset_index == 1);
    assert(bc.party[2].active && bc.party[2].spec_index == 2 && bc.party[2].asset_index == 2);
    assert(bc.party[3].active && bc.party[3].spec_index == 0 && bc.party[3].asset_index == 3);
    assert(bc.party[0].hp == 40);
    assert(bc.party[1].hp == 110);
    assert(bc.party[2].hp == 120);
}

static void test_atb_ready_and_skill_path(void) {
    BattleContext bc;
    u8 inventory[MD07_MAX_INV_SLOTS] = { 0 };
    start_test_battle(&bc, inventory);

    bc.state = BATTLE_ATB_TICK;
    bc.party[0].atb_gauge = (u16)(MD05_ATB_MAX - 1);
    battle_step_frame(&bc, 0, 0);
    assert(bc.state == BATTLE_PLAYER_MENU);
    assert(bc.active_slot == 0);

    bc.menu_cursor = 1;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_SKILL_SELECT);
    assert(bc.skill_cursor == 0);
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_TARGET_SELECT);
    assert(bc.chosen_action == ACT_SKILL);
    assert(bc.target_cursor == 0);
    assert(strcmp(bc.log_line, md05_skills[bc.chosen_skill_idx].is_heal
        ? "Choose ally target" : "Choose enemy target") == 0);
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_EXECUTE_ACTION);
    press(&bc, 0);
    assert(bc.party[0].mp < 20);
}

static void test_skill_scope_target_selection(void) {
    BattleContext bc;
    u8 inventory[MD07_MAX_INV_SLOTS] = { 0 };
    start_test_battle(&bc, inventory);

    bc.state = BATTLE_SKILL_SELECT;
    bc.skill_cursor = 1;
    press(&bc, BUTTON_A);
    assert(bc.chosen_skill_idx == 1);
    assert(bc.state == BATTLE_EXECUTE_ACTION);
    assert(bc.target_cursor == 0);

    start_test_battle(&bc, inventory);
    bc.state = BATTLE_SKILL_SELECT;
    bc.skill_cursor = 2;
    press(&bc, BUTTON_A);
    assert(bc.chosen_skill_idx == 2);
    assert(bc.state == BATTLE_EXECUTE_ACTION);
    assert(bc.target_cursor == bc.active_slot);

    start_test_battle(&bc, inventory);
    bc.party[1] = bc.party[0];
    bc.party[1].spec_index = 1;
    bc.party[1].hp = 20;
    bc.state = BATTLE_SKILL_SELECT;
    bc.skill_cursor = 3;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_TARGET_SELECT);
    assert(bc.target_cursor == 0);
    assert(strcmp(bc.log_line, "Choose ally target") == 0);
    press(&bc, BUTTON_RIGHT);
    assert(bc.target_cursor == 1);
    press(&bc, BUTTON_A);
    press(&bc, 0);
    assert(bc.party[1].hp > 20);
    assert(bc.party[0].hp == 40);
}

static void test_skill_scopes_apply_to_every_battler(void) {
    BattleContext bc;
    u8 inventory[MD07_MAX_INV_SLOTS] = { 0 };
    start_test_battle(&bc, inventory);
    bc.enemies[1] = bc.enemies[0];
    bc.enemies[2] = bc.enemies[0];
    bc.enemies[3].active = 0;
    s16 enemy_hp[3] = { bc.enemies[0].hp, bc.enemies[1].hp, bc.enemies[2].hp };
    bc.state = BATTLE_SKILL_SELECT;
    bc.skill_cursor = 1;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_EXECUTE_ACTION);
    press(&bc, 0);
    assert(bc.enemies[0].hp < enemy_hp[0]);
    assert(bc.enemies[1].hp < enemy_hp[1]);
    assert(bc.enemies[2].hp < enemy_hp[2]);
    assert(bc.enemies[3].active == 0);

    BattleContext party_battle;
    static const u16 party_actors[] = { 0, 1, 2, 3 };
    battle_start_with_party(&party_battle, 0, party_actors, 4, 98765,
        40, 100, 20, 30, 0, 0, inventory);
    party_battle.state = BATTLE_SKILL_SELECT;
    party_battle.active_slot = 0;
    party_battle.skill_cursor = 4;
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) party_battle.party[i].hp = 10;
    press(&party_battle, BUTTON_A);
    assert(party_battle.state == BATTLE_EXECUTE_ACTION);
    press(&party_battle, 0);
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        assert(party_battle.party[i].hp > 10);
    }

    start_test_battle(&bc, inventory);
    bc.party[0].hp = 10;
    bc.state = BATTLE_SKILL_SELECT;
    bc.skill_cursor = 2;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_EXECUTE_ACTION);
    press(&bc, 0);
    assert(bc.party[0].hp > 10);
}

static void test_item_path_and_dead_target_skipping(void) {
    BattleContext bc;
    u8 inventory[MD07_MAX_INV_SLOTS] = { 0 };
    inventory[2] = 1;
    start_test_battle(&bc, inventory);
    bc.party[0].poison_turns = 2;

    bc.menu_cursor = 2;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_ITEM_SELECT);
    assert(bc.item_cursor == 2);
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_TARGET_SELECT);
    assert(bc.chosen_action == ACT_ITEM);
    assert(bc.target_cursor == 0);
    assert(strcmp(bc.log_line, "Choose ally target") == 0);
    press(&bc, BUTTON_A);
    press(&bc, 0);
    assert(bc.party[0].poison_turns == 0);
    assert(inventory[2] == 0);

    start_test_battle(&bc, inventory);
    bc.enemies[1] = bc.enemies[0];
    bc.enemies[1].dead = 1;
    bc.enemies[0].dead = 0;
    bc.menu_cursor = 0;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_TARGET_SELECT);
    assert(bc.target_cursor == 0);
    assert(strcmp(bc.log_line, "Choose enemy target") == 0);
    press(&bc, BUTTON_B);
    assert(bc.state == BATTLE_PLAYER_MENU);
    assert(strstr(bc.log_line, "ready! Choose cmd") != NULL);
    bc.menu_cursor = 0;
    press(&bc, BUTTON_A);
    press(&bc, BUTTON_RIGHT);
    assert(bc.target_cursor == 0);
}

static void test_wait_mode_atb_behavior(void) {
    BattleContext bc;
    u8 inventory[MD07_MAX_INV_SLOTS] = { 0 };
    start_test_battle(&bc, inventory);
    assert(bc.state == BATTLE_PLAYER_MENU);
    u16 enemy_atb_before = bc.enemies[0].atb_gauge;

    /* Wait ON: enemy ATB must stay frozen while player menu is open. */
    bc.wait_mode = 1;
    for (int f = 0; f < 5; f++) {
        press(&bc, 0);
    }
    assert(bc.enemies[0].atb_gauge == enemy_atb_before);

    /* Wait OFF (Active): enemy ATB advances while player menu is open. */
    bc.wait_mode = 0;
    for (int f = 0; f < 5; f++) {
        press(&bc, 0);
    }
    assert(bc.enemies[0].atb_gauge > enemy_atb_before);
}

static void test_global_menu_fight_auto_escape(void) {
    BattleContext bc;
    u8 inventory[MD07_MAX_INV_SLOTS] = { 0 };
    static const u16 first_actor[] = { 0 };

    /* RM2K3 flow: BATTLE_INIT transitions directly into BATTLE_GLOBAL_MENU (Fight/Auto/Escape). */
    battle_start_with_party(&bc, 0, first_actor, 1, 12345, 40, 100, 20, 30, 0, 0, inventory);
    bc.timer_frames = 0;
    press(&bc, 0);
    assert(bc.state == BATTLE_GLOBAL_MENU && bc.global_cursor == 0);

    /* Confirm Fight starts ATB ticks. */
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_ATB_TICK && bc.auto_battle == 0);

    /* Vertical 1D navigation in BATTLE_PLAYER_MENU (0->1->2->3->0, 0->3). */
    start_test_battle(&bc, inventory);
    assert(bc.state == BATTLE_PLAYER_MENU && bc.menu_cursor == 0);
    press(&bc, BUTTON_DOWN); assert(bc.menu_cursor == 1);
    press(&bc, BUTTON_DOWN); assert(bc.menu_cursor == 2);
    press(&bc, BUTTON_DOWN); assert(bc.menu_cursor == 3);
    press(&bc, BUTTON_DOWN); assert(bc.menu_cursor == 0);
    press(&bc, BUTTON_UP);   assert(bc.menu_cursor == 3);

    /* B reopens global menu; block escape and test refusal. */
    press(&bc, BUTTON_B);
    assert(bc.state == BATTLE_GLOBAL_MENU && bc.global_cursor == 0);
    bc.can_escape = 0;
    press(&bc, BUTTON_DOWN); /* Auto */
    press(&bc, BUTTON_DOWN); /* Escape */
    assert(bc.global_cursor == 2);
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_GLOBAL_MENU && bc.escaped == 0 && bc.pending_sfx == BSFX_ERROR);

    /* Allow escape with faster party -> exits cleanly with 0 EXP/Gold. */
    bc.can_escape = 1;
    bc.party[0].agi = 999;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_EXIT && bc.escaped == 1 && bc.total_exp == 0 && bc.total_gold == 0);

    /* Auto mode executes attack automatically. */
    start_test_battle(&bc, inventory);
    press(&bc, BUTTON_B);
    press(&bc, BUTTON_DOWN); /* Auto */
    assert(bc.global_cursor == 1);
    press(&bc, BUTTON_A);
    assert(bc.auto_battle == 1 && bc.state == BATTLE_EXECUTE_ACTION && bc.chosen_action == ACT_ATTACK);

    /* Unified target-side helper uses RM2K3 scope (not is_heal). */
    bc.chosen_action = ACT_ITEM;
    assert(battle_fsm_action_targets_party(&bc) == 1);
    bc.chosen_action = ACT_ATTACK;
    assert(battle_fsm_action_targets_party(&bc) == 0);

    /* Dynamic LDB BattleCommand list loaded automatically from Md05ActorSpec on ATB ready. */
    static const u16 custom_actor[] = { 3 }; /* TestHero4: 3 cmds = Attack, Defend, Item */
    battle_start_with_party(&bc, 0, custom_actor, 1, 12345, 40, 100, 20, 30, 0, 0, inventory);
    bc.state = BATTLE_ATB_TICK;
    bc.party[0].atb_gauge = (u16)(MD05_ATB_MAX - 1);
    battle_step_frame(&bc, 0, 0);
    assert(bc.state == BATTLE_PLAYER_MENU);
    assert(bc.actor_cmd_count == 3);
    assert(bc.actor_cmd_kinds[0] == ACT_ATTACK && bc.actor_cmd_kinds[1] == ACT_DEFEND && bc.actor_cmd_kinds[2] == ACT_ITEM);
    press(&bc, BUTTON_DOWN); /* 1 = Defend */
    assert(bc.menu_cursor == 1);
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_EXECUTE_ACTION && bc.chosen_action == ACT_DEFEND);

    /* Cancel from BATTLE_TARGET_SELECT returns to origin submenu preserving cursor. */
    start_test_battle(&bc, inventory);
    bc.state = BATTLE_SKILL_SELECT;
    bc.skill_cursor = 3; /* ally skill */
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_TARGET_SELECT && bc.chosen_action == ACT_SKILL);
    press(&bc, BUTTON_B);
    assert(bc.state == BATTLE_SKILL_SELECT && bc.skill_cursor == 3);

    inventory[0] = 2;
    bc.state = BATTLE_ITEM_SELECT;
    bc.item_cursor = 0;
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_TARGET_SELECT && bc.chosen_action == ACT_ITEM);
    press(&bc, BUTTON_B);
    assert(bc.state == BATTLE_ITEM_SELECT && bc.item_cursor == 0);

    /* SubSkill filtering: WhiteMag (id=20) and BlackMag (id=25) open disjoint skill lists. */
    static const u16 mage_party[] = { 4 }; /* TestMage: Attack, WhiteMag(20), BlackMag(25), Defend */
    battle_start_with_party(&bc, 0, mage_party, 1, 12345, 80, 100, 50, 50, 0, 0, inventory);
    bc.state = BATTLE_ATB_TICK;
    bc.party[0].atb_gauge = (u16)(MD05_ATB_MAX - 1);
    battle_step_frame(&bc, 0, 0);
    assert(bc.state == BATTLE_PLAYER_MENU);
    assert(bc.actor_cmd_ids[1] == 20 && bc.actor_cmd_is_subskill[1] == 1);
    assert(bc.actor_cmd_ids[2] == 25 && bc.actor_cmd_is_subskill[2] == 1);

    /* Select WhiteMag (cursor=1): must see only WhiteCure (skill index 5). */
    press(&bc, BUTTON_DOWN);
    assert(bc.menu_cursor == 1);
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_SKILL_SELECT && bc.active_skill_filter_id == 20);
    assert(battle_fsm_filtered_skill_count(&bc) == 1);
    assert(battle_fsm_filtered_skill_at(&bc, 0) == 5);
    press(&bc, BUTTON_B);
    assert(bc.state == BATTLE_PLAYER_MENU);

    /* Select BlackMag (cursor=2): must see only BlackFire (skill index 6). */
    press(&bc, BUTTON_DOWN);
    assert(bc.menu_cursor == 2);
    press(&bc, BUTTON_A);
    assert(bc.state == BATTLE_SKILL_SELECT && bc.active_skill_filter_id == 25);
    assert(battle_fsm_filtered_skill_count(&bc) == 1);
    assert(battle_fsm_filtered_skill_at(&bc, 0) == 6);
}

int main(void) {
    test_project_party_order_and_actor_mapping();
    test_atb_ready_and_skill_path();
    test_skill_scope_target_selection();
    test_skill_scopes_apply_to_every_battler();
    test_item_path_and_dead_target_skipping();
    test_wait_mode_atb_behavior();
    test_global_menu_fight_auto_escape();
    puts("battle FSM: four-member party, ATB, wait mode, global Fight/Auto/Escape, skills, items and target skipping passed");
    return 0;
}
