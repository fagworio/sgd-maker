#include "runtime_state.h"
#include <string.h>

u8 runtime_item_kind_to_equip_slot(u8 kind) {
    switch (kind) {
        case ITEM_KIND_WEAPON:    return EQUIP_SLOT_WEAPON;
        case ITEM_KIND_SHIELD:    return EQUIP_SLOT_SHIELD;
        case ITEM_KIND_ARMOR:     return EQUIP_SLOT_ARMOR;
        case ITEM_KIND_HELMET:    return EQUIP_SLOT_HELMET;
        case ITEM_KIND_ACCESSORY: return EQUIP_SLOT_ACCESSORY;
        default:                  return 0xFF;
    }
}

const char *runtime_equip_slot_label(u8 slot) {
    switch (slot) {
        case EQUIP_SLOT_WEAPON:    return "WPN";
        case EQUIP_SLOT_SHIELD:    return "SHD";
        case EQUIP_SLOT_ARMOR:     return "ARM";
        case EQUIP_SLOT_HELMET:    return "HLM";
        case EQUIP_SLOT_ACCESSORY: return "ACC";
        default:                   return "???";
    }
}

static void sync_legacy_equip_mirrors(PartyRuntime *party) {
    party->equipped_weapon_idx = party->equipped_slots[EQUIP_SLOT_WEAPON];
    party->equipped_shield_idx = party->equipped_slots[EQUIP_SLOT_SHIELD];
}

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
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        party->equipped_slots[s] = 0xFF;
    }
    for (u8 i = 0; i < MD07_ITEM_COUNT && i < MD07_MAX_INV_SLOTS; i++) {
        party->inv_qty[i] = md07_items[i].initial_qty;
        /* Auto-equip first available weapon from compiled database (no hardcoded index). */
        if (party->equipped_slots[EQUIP_SLOT_WEAPON] == 0xFF
            && md07_items[i].kind == ITEM_KIND_WEAPON
            && md07_items[i].initial_qty > 0) {
            party->equipped_slots[EQUIP_SLOT_WEAPON] = i;
        }
    }
    sync_legacy_equip_mirrors(party);
}

u16 runtime_party_atk_bonus(const PartyRuntime *party) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = party->equipped_slots[s];
        if (idx < MD07_ITEM_COUNT) sum += md07_items[idx].atk_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u16 runtime_party_def_bonus(const PartyRuntime *party) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = party->equipped_slots[s];
        if (idx < MD07_ITEM_COUNT) sum += md07_items[idx].def_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u16 runtime_party_spi_bonus(const PartyRuntime *party) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = party->equipped_slots[s];
        if (idx < MD07_ITEM_COUNT) sum += md07_items[idx].spi_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u16 runtime_party_agi_bonus(const PartyRuntime *party) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = party->equipped_slots[s];
        if (idx < MD07_ITEM_COUNT) sum += md07_items[idx].agi_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u32 runtime_party_next_level_exp(const PartyRuntime *party) {
    return (u32)(party->level * 50u);
}

u8 runtime_party_collect_inventory_items(const PartyRuntime *party, u8 *out_indices, u8 max_out) {
    u8 count = 0;
    for (u8 i = 0; i < MD07_ITEM_COUNT && i < MD07_MAX_INV_SLOTS && count < max_out; i++) {
        if (party->inv_qty[i] > 0) {
            out_indices[count++] = i;
        }
    }
    return count;
}

u8 runtime_party_collect_slot_items(const PartyRuntime *party, u8 slot, u8 *out_indices, u8 max_out) {
    u8 count = 0;
    if (slot >= MD07_EQUIP_SLOT_COUNT) return 0;
    for (u8 i = 0; i < MD07_ITEM_COUNT && i < MD07_MAX_INV_SLOTS && count < max_out; i++) {
        if (runtime_item_kind_to_equip_slot(md07_items[i].kind) == slot && party->inv_qty[i] > 0) {
            out_indices[count++] = i;
        }
    }
    return count;
}

void runtime_party_preview_equip_delta(
    const PartyRuntime *party,
    u8 slot,
    u8 candidate_item_idx,
    s16 *d_atk,
    s16 *d_def,
    s16 *d_spi,
    s16 *d_agi
) {
    s16 cur_atk = 0, cur_def = 0, cur_spi = 0, cur_agi = 0;
    s16 new_atk = 0, new_def = 0, new_spi = 0, new_agi = 0;
    if (slot < MD07_EQUIP_SLOT_COUNT) {
        u8 cur = party->equipped_slots[slot];
        if (cur < MD07_ITEM_COUNT) {
            cur_atk = md07_items[cur].atk_bonus;
            cur_def = md07_items[cur].def_bonus;
            cur_spi = md07_items[cur].spi_bonus;
            cur_agi = md07_items[cur].agi_bonus;
        }
        if (candidate_item_idx < MD07_ITEM_COUNT
            && runtime_item_kind_to_equip_slot(md07_items[candidate_item_idx].kind) == slot) {
            new_atk = md07_items[candidate_item_idx].atk_bonus;
            new_def = md07_items[candidate_item_idx].def_bonus;
            new_spi = md07_items[candidate_item_idx].spi_bonus;
            new_agi = md07_items[candidate_item_idx].agi_bonus;
        }
    }
    if (d_atk) *d_atk = (s16)(new_atk - cur_atk);
    if (d_def) *d_def = (s16)(new_def - cur_def);
    if (d_spi) *d_spi = (s16)(new_spi - cur_spi);
    if (d_agi) *d_agi = (s16)(new_agi - cur_agi);
}

u8 runtime_party_use_item(PartyRuntime *party, u8 item_idx, char *out_msg) {
    if (item_idx >= MD07_ITEM_COUNT || item_idx >= MD07_MAX_INV_SLOTS) {
        if (out_msg) sprintf(out_msg, "Invalid item!");
        return 0;
    }
    const Md07ItemDef *it = &md07_items[item_idx];
    if (it->kind != ITEM_KIND_MEDICINE) {
        if (out_msg) sprintf(out_msg, "Use EQUIP for %s", it->name);
        return 0;
    }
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

u8 runtime_party_equip_in_slot(PartyRuntime *party, u8 slot, u8 item_idx, char *out_msg) {
    if (slot >= MD07_EQUIP_SLOT_COUNT) return 0;
    if (item_idx == 0xFF) {
        party->equipped_slots[slot] = 0xFF;
        sync_legacy_equip_mirrors(party);
        if (out_msg) sprintf(out_msg, "Unequipped %s", runtime_equip_slot_label(slot));
        return 1;
    }
    if (item_idx >= MD07_ITEM_COUNT || item_idx >= MD07_MAX_INV_SLOTS) return 0;
    if (runtime_item_kind_to_equip_slot(md07_items[item_idx].kind) != slot) {
        if (out_msg) sprintf(out_msg, "Wrong slot for item!");
        return 0;
    }
    if (party->inv_qty[item_idx] == 0) {
        if (out_msg) sprintf(out_msg, "Item not in bag!");
        return 0;
    }
    party->equipped_slots[slot] = item_idx;
    sync_legacy_equip_mirrors(party);
    if (out_msg) sprintf(out_msg, "Equipped %s", md07_items[item_idx].name);
    return 1;
}

u8 runtime_party_cast_field_skill(PartyRuntime *party, const Md05SkillSpec *sk, char *out_msg) {
    if (!sk) return 0;
    if (!sk->is_heal) {
        if (out_msg) sprintf(out_msg, "%s: battle only!", sk->name);
        return 0;
    }
    if (party->mp < (s16)sk->mp_cost) {
        if (out_msg) sprintf(out_msg, "Need %u MP!", (unsigned)sk->mp_cost);
        return 0;
    }
    party->mp -= (s16)sk->mp_cost;
    u16 heal = (u16)(sk->power + (party->spi_base + runtime_party_spi_bonus(party)) / 4u);
    party->hp += (s16)heal;
    if (party->hp > (s16)party->max_hp) party->hp = (s16)party->max_hp;
    if (out_msg) sprintf(out_msg, "%s +%u HP!", sk->name, (unsigned)heal);
    return 1;
}

void runtime_party_commit_battle_rewards(PartyRuntime *party, const BattleContext *battle) {
    if (battle->party[0].hp > 0) {
        party->hp = battle->party[0].hp;
        party->mp = battle->party[0].mp;
        party->exp += battle->total_exp;
        party->gold += battle->total_gold;
        while (party->exp >= runtime_party_next_level_exp(party)) {
            party->exp -= runtime_party_next_level_exp(party);
            party->level++;
            party->max_hp += 15;
            party->max_mp += 5;
            party->atk_base += 2;
            party->def_base += 1;
            party->spi_base += 1;
            party->agi_base += 1;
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
