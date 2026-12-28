#include "runtime_state.h"
#include <string.h>

void runtime_party_init(PartyRuntime *party, const Md05ActorSpec *lead_actor) {
    memset(party, 0, sizeof(*party));
    party->max_hp = lead_actor->max_hp;
    party->hp = (s16)lead_actor->max_hp;
    party->max_mp = lead_actor->max_mp;
    party->mp = (s16)lead_actor->max_mp;
    party->atk_base = lead_actor->atk;
    party->def_base = lead_actor->def;
    party->spi_base = lead_actor->spi;
    party->agi_base = lead_actor->agi;
    party->level = 1;
    party->exp = 0;
    party->gold = 50;
    party->equipped_weapon_idx = 3; /* BronzeSword */
    party->equipped_shield_idx = 0xFF;
    for (u8 i = 0; i < MD07_ITEM_COUNT && i < MD07_MAX_INV_SLOTS; i++) {
        party->inv_qty[i] = md07_items[i].initial_qty;
    }
}

u16 runtime_party_atk_bonus(const PartyRuntime *party) {
    if (party->equipped_weapon_idx < MD07_ITEM_COUNT) {
        return (u16)md07_items[party->equipped_weapon_idx].atk_bonus;
    }
    return 0;
}

u16 runtime_party_def_bonus(const PartyRuntime *party) {
    if (party->equipped_shield_idx < MD07_ITEM_COUNT) {
        return (u16)md07_items[party->equipped_shield_idx].def_bonus;
    }
    return 0;
}

u8 runtime_party_use_item(PartyRuntime *party, u8 item_idx, char *out_msg) {
    if (item_idx >= MD07_ITEM_COUNT || item_idx >= MD07_MAX_INV_SLOTS) {
        if (out_msg) sprintf(out_msg, "Invalid item!");
        return 0;
    }
    const Md07ItemDef *it = &md07_items[item_idx];
    if (party->inv_qty[item_idx] == 0) {
        if (out_msg) sprintf(out_msg, "%s empty!", it->name);
        return 0;
    }
    party->inv_qty[item_idx]--;
    if (it->hp_restore > 0) {
        party->hp += (s16)it->hp_restore;
        if (party->hp > (s16)party->max_hp) party->hp = (s16)party->max_hp;
    }
    if (it->mp_restore > 0) {
        party->mp += (s16)it->mp_restore;
        if (party->mp > (s16)party->max_mp) party->mp = (s16)party->max_mp;
    }
    if (out_msg) sprintf(out_msg, "Used %s!", it->name);
    return 1;
}

u8 runtime_party_toggle_equip(PartyRuntime *party, u8 item_idx, char *out_msg) {
    if (item_idx >= MD07_ITEM_COUNT) return 0;
    if (item_idx == 3 || item_idx == 4) {
        party->equipped_weapon_idx = item_idx;
        if (out_msg) sprintf(out_msg, "Equipped %s", md07_items[item_idx].name);
        return 1;
    }
    party->equipped_shield_idx = (party->equipped_shield_idx == item_idx) ? 0xFF : item_idx;
    if (out_msg) {
        sprintf(
            out_msg,
            (party->equipped_shield_idx == item_idx) ? "Equipped %s" : "Removed Shield",
            md07_items[item_idx].name
        );
    }
    return 1;
}

u8 runtime_party_cast_field_heal(PartyRuntime *party, char *out_msg) {
    if (party->mp < 5) {
        if (out_msg) sprintf(out_msg, "Not enough MP!");
        return 0;
    }
    party->mp -= 5;
    party->hp += 50;
    if (party->hp > (s16)party->max_hp) party->hp = (s16)party->max_hp;
    if (out_msg) sprintf(out_msg, "Cast Heal +50 HP!");
    return 1;
}

void runtime_party_commit_battle_rewards(PartyRuntime *party, const BattleContext *battle) {
    if (battle->party[0].hp > 0) {
        party->hp = battle->party[0].hp;
        party->mp = battle->party[0].mp;
        party->exp += battle->total_exp;
        party->gold += battle->total_gold;
        while (party->exp >= (u32)(party->level * 50u)) {
            party->exp -= (u32)(party->level * 50u);
            party->level++;
            party->max_hp += 15;
            party->max_mp += 5;
            party->atk_base += 2;
            party->def_base += 1;
            party->hp = (s16)party->max_hp;
            party->mp = (s16)party->max_mp;
        }
    } else {
        /* Recover cleanly in town on defeat. */
        party->hp = (s16)party->max_hp;
        party->mp = (s16)party->max_mp;
    }
}

void runtime_explore_init(ExploreState *explore, u16 start_x, u16 start_y) {
    memset(explore, 0, sizeof(*explore));
    explore->map_index = 0;
    explore->logical_x = start_x;
    explore->logical_y = start_y;
    explore->pixel_x = (s16)(start_x * MD_METATILE_PX);
    explore->pixel_y = (s16)(start_y * MD_METATILE_PX);
    explore->facing_dx = 0;
    explore->facing_dy = 1;
    explore->facing_dir = 2;
}

void runtime_menu_init(MenuState *menu) {
    memset(menu, 0, sizeof(*menu));
    menu->page = MENU_NONE;
}

void runtime_state_init(RuntimeState *rt) {
    memset(rt, 0, sizeof(*rt));
    rt->scene = SCENE_EXPLORE;
    rt->audio.current_bgm = 255;
    rt->audio.victory_bgm_started = 0;
    rt->resources.last_hero_frame = 255;
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        rt->resources.last_battle_pose[i] = 255;
    }
    runtime_explore_init(&rt->explore, MD08_START_LOGICAL_X, MD08_START_LOGICAL_Y);
    runtime_menu_init(&rt->menu);
#if !defined(MD08_RUNTIME_HOST_TEST)
    runtime_party_init(&rt->party, &md05_actors[0]);
    vm_init(&rt->vm);
#endif
}
