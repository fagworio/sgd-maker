#include "../src/battle_fsm.h"

#include <assert.h>
#include <stdio.h>

static void press(BattleContext *bc, u16 button) {
    battle_step_frame(bc, button, 0);
}

static void start_test_battle(BattleContext *bc, u8 *inventory) {
    battle_start_with_party(bc, 0, 12345, 40, 100, 20, 30, 0, 0, inventory);
    bc->state = BATTLE_PLAYER_MENU;
    bc->active_slot = 0;
    bc->party[0].atb_gauge = MD05_ATB_MAX;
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
    press(&bc, BUTTON_RIGHT);
    assert(bc.target_cursor == 0);
}

int main(void) {
    test_atb_ready_and_skill_path();
    test_item_path_and_dead_target_skipping();
    puts("battle FSM: ATB, skills, items and target skipping passed");
    return 0;
}
