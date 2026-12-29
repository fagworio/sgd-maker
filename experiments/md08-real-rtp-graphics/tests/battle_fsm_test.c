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

int main(void) {
    test_project_party_order_and_actor_mapping();
    test_atb_ready_and_skill_path();
    test_item_path_and_dead_target_skipping();
    test_wait_mode_atb_behavior();
    puts("battle FSM: four-member party, ATB, wait mode, skills, items and target skipping passed");
    return 0;
}
