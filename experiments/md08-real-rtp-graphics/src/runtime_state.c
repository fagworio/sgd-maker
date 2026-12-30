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
    if (slot < MD07_EQUIP_SLOT_COUNT && md08_terms.slot_labels[slot][0] != '\0') {
        return md08_terms.slot_labels[slot];
    }
    switch (slot) {
        case EQUIP_SLOT_WEAPON:    return "WPN";
        case EQUIP_SLOT_SHIELD:    return "SHD";
        case EQUIP_SLOT_ARMOR:     return "ARM";
        case EQUIP_SLOT_HELMET:    return "HLM";
        case EQUIP_SLOT_ACCESSORY: return "ACC";
        default:                   return "???";
    }
}

void runtime_party_sync_lead(PartyRuntime *party) {
    if (party->member_count == 0) return;
    const PartyMemberRuntime *lead = &party->members[0];
    party->hp = lead->hp;
    party->max_hp = lead->max_hp;
    party->mp = lead->mp;
    party->max_mp = lead->max_mp;
    party->atk_base = lead->atk_base;
    party->def_base = lead->def_base;
    party->spi_base = lead->spi_base;
    party->agi_base = lead->agi_base;
    party->level = lead->level;
    party->exp = lead->exp;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        party->equipped_slots[s] = lead->equipped_slots[s];
    }
    party->equipped_weapon_idx = lead->equipped_slots[EQUIP_SLOT_WEAPON];
    party->equipped_shield_idx = lead->equipped_slots[EQUIP_SLOT_SHIELD];
}

const Md08ActorDbEntry *runtime_actor_db_for(const PartyMemberRuntime *m) {
    if (!m || MD08_ACTOR_DB_COUNT == 0) return &md08_actors_db[0];
    u16 idx = (m->actor_spec_index < MD08_ACTOR_DB_COUNT) ? m->actor_spec_index : 0u;
    return &md08_actors_db[idx];
}

u8 runtime_member_has_two_weapon(const PartyMemberRuntime *m) {
    const Md08ActorDbEntry *db = runtime_actor_db_for(m);
    return db ? db->two_weapon : 0u;
}

void runtime_party_init_from_ldb(PartyRuntime *party) {
    memset(party, 0, sizeof(*party));
    u8 count = (u8)MD08_STARTING_PARTY_COUNT;
    if (count == 0) count = 1;
    if (count > MD05_MAX_PARTY) count = MD05_MAX_PARTY;
    party->member_count = count;
    party->gold = 0; /* Real RM2K3 initial state: gold comes from LDB/events, never hardcoded. */
    party->wait_mode = 1;

    for (u8 i = 0; i < count; i++) {
        const Md08PartyInitSpec *init = &md08_starting_party[i];
        u16 spec_idx = (init->actor_spec_index < MD08_ACTOR_DB_COUNT) ? init->actor_spec_index : 0u;
        const Md08ActorDbEntry *db = &md08_actors_db[spec_idx];
        PartyMemberRuntime *m = &party->members[i];
        m->actor_spec_index = spec_idx;
        m->class_id = db->class_id;
        m->face_slot = db->face_slot;
        m->row = 0;
        m->status_flags = 0;
        m->max_hp = db->base_hp;
        m->hp = (s16)db->base_hp;
        m->max_mp = db->base_mp;
        m->mp = (s16)db->base_mp;
        m->atk_base = db->base_atk;
        m->def_base = db->base_def;
        m->spi_base = db->base_spi;
        m->agi_base = db->base_agi;
        m->level = (db->initial_level > 0) ? db->initial_level : 1u;
        m->exp = 0;
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            u8 eq_idx = db->initial_equip_idx[s];
            m->equipped_slots[s] = (eq_idx < MD08_LDB_ITEM_COUNT) ? eq_idx : 0xFFu;
        }
    }
    runtime_party_sync_lead(party);
}

u8 runtime_party_add_item_by_id(PartyRuntime *party, u16 ldb_item_id, s16 delta) {
    if (!party || ldb_item_id == 0 || delta == 0) return 0;
    for (u8 i = 0; i < MD08_LDB_ITEM_COUNT && i < MD08_MAX_RUNTIME_INV; i++) {
        if (md08_ldb_items[i].id == ldb_item_id) {
            s16 next = (s16)party->inv_qty[i] + delta;
            if (next < 0) next = 0;
            if (next > 99) next = 99;
            party->inv_qty[i] = (u8)next;
            return 1;
        }
    }
    return 0;
}

void runtime_party_full_heal(PartyRuntime *party) {
    if (!party) return;
    for (u8 i = 0; i < party->member_count; i++) {
        PartyMemberRuntime *m = &party->members[i];
        m->hp = (s16)m->max_hp;
        m->mp = (s16)m->max_mp;
        m->status_flags = 0;
    }
    runtime_party_sync_lead(party);
}

void runtime_party_init(PartyRuntime *party, const Md05ActorSpec *lead_actor) {
    runtime_party_init_from_ldb(party);
    if (lead_actor && party->member_count > 0) {
        party->members[0].max_hp = lead_actor->max_hp;
        party->members[0].hp = (s16)lead_actor->max_hp;
        party->members[0].max_mp = lead_actor->max_mp;
        party->members[0].mp = (s16)lead_actor->max_mp;
        party->members[0].atk_base = lead_actor->atk;
        party->members[0].def_base = lead_actor->def;
        party->members[0].spi_base = lead_actor->spi;
        party->members[0].agi_base = lead_actor->agi;
        runtime_party_sync_lead(party);
    }
}

static u8 bitset_test(const u8 *mask, u16 byte_len, u16 bit_index) {
    u16 byte_idx = (u16)(bit_index >> 3);
    if (byte_idx >= byte_len) return 0;
    return (u8)((mask[byte_idx] >> (bit_index & 7u)) & 1u);
}

u8 runtime_member_can_equip_item(const PartyMemberRuntime *m, u8 item_idx) {
    if (!m || item_idx >= MD08_LDB_ITEM_COUNT) return 0;
    const Md08LdbItemSpec *it = &md08_ldb_items[item_idx];
    if (runtime_item_kind_to_equip_slot(it->kind) == 0xFFu) return 0;
    const Md08ActorDbEntry *db = runtime_actor_db_for(m);
    if (it->has_actor_mask) {
        u16 a_bit = (db && db->actor_id > 0) ? (u16)(db->actor_id - 1u) : m->actor_spec_index;
        if (!bitset_test(it->actor_mask, MD08_ACTOR_MASK_BYTES, a_bit)) return 0;
    }
    if (it->has_class_mask && m->class_id > 0) {
        u16 c_bit = (u16)(m->class_id - 1u);
        if (!bitset_test(it->class_mask, MD08_CLASS_MASK_BYTES, c_bit)) return 0;
    }
    return 1;
}

u16 runtime_member_atk_bonus(const PartyMemberRuntime *m) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = m->equipped_slots[s];
        if (idx < MD08_LDB_ITEM_COUNT) sum += md08_ldb_items[idx].atk_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u16 runtime_member_def_bonus(const PartyMemberRuntime *m) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = m->equipped_slots[s];
        if (idx < MD08_LDB_ITEM_COUNT) sum += md08_ldb_items[idx].def_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u16 runtime_member_spi_bonus(const PartyMemberRuntime *m) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = m->equipped_slots[s];
        if (idx < MD08_LDB_ITEM_COUNT) sum += md08_ldb_items[idx].spi_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u16 runtime_member_agi_bonus(const PartyMemberRuntime *m) {
    s16 sum = 0;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        u8 idx = m->equipped_slots[s];
        if (idx < MD08_LDB_ITEM_COUNT) sum += md08_ldb_items[idx].agi_bonus;
    }
    return (sum > 0) ? (u16)sum : 0u;
}

u16 runtime_party_atk_bonus(const PartyRuntime *party) {
    return (party->member_count > 0) ? runtime_member_atk_bonus(&party->members[0]) : 0u;
}

u16 runtime_party_def_bonus(const PartyRuntime *party) {
    return (party->member_count > 0) ? runtime_member_def_bonus(&party->members[0]) : 0u;
}

u16 runtime_party_spi_bonus(const PartyRuntime *party) {
    return (party->member_count > 0) ? runtime_member_spi_bonus(&party->members[0]) : 0u;
}

u16 runtime_party_agi_bonus(const PartyRuntime *party) {
    return (party->member_count > 0) ? runtime_member_agi_bonus(&party->members[0]) : 0u;
}

u32 runtime_member_next_level_exp(const PartyMemberRuntime *m) {
    if (!m || m->level == 0 || m->level >= 99u) return 0u;
    const Md08ActorDbEntry *db = runtime_actor_db_for(m);
    s32 base = db ? db->exp_base : 300;
    s32 infl = db ? db->exp_inflation : 300;
    s32 corr = db ? db->exp_correction : 0;
    s32 delta = base + (s32)m->level * infl + corr;
    return (delta > 0) ? (u32)delta : 1u;
}

u32 runtime_party_next_level_exp(const PartyRuntime *party) {
    return (party->member_count > 0) ? runtime_member_next_level_exp(&party->members[0]) : 50u;
}

u8 runtime_party_collect_inventory_items(const PartyRuntime *party, u8 *out_indices, u8 max_out) {
    u8 count = 0;
    for (u8 i = 0; i < MD08_LDB_ITEM_COUNT && i < MD08_MAX_RUNTIME_INV && count < max_out; i++) {
        if (party->inv_qty[i] > 0) {
            out_indices[count++] = i;
        }
    }
    return count;
}

u8 runtime_party_collect_member_slot_items(const PartyRuntime *party, u8 member_slot, u8 slot, u8 *out_indices, u8 max_out) {
    u8 count = 0;
    if (member_slot >= party->member_count || slot >= MD07_EQUIP_SLOT_COUNT) return 0;
    const PartyMemberRuntime *m = &party->members[member_slot];
    u8 two_w = runtime_member_has_two_weapon(m);
    for (u8 i = 0; i < MD08_LDB_ITEM_COUNT && i < MD08_MAX_RUNTIME_INV && count < max_out; i++) {
        if (party->inv_qty[i] == 0) continue;
        u8 item_slot = runtime_item_kind_to_equip_slot(md08_ldb_items[i].kind);
        u8 slot_ok = (item_slot == slot) || (slot == EQUIP_SLOT_SHIELD && two_w && md08_ldb_items[i].kind == ITEM_KIND_WEAPON);
        if (slot_ok && runtime_member_can_equip_item(m, i)) {
            out_indices[count++] = i;
        }
    }
    return count;
}

u8 runtime_party_collect_slot_items(const PartyRuntime *party, u8 slot, u8 *out_indices, u8 max_out) {
    return runtime_party_collect_member_slot_items(party, 0, slot, out_indices, max_out);
}

void runtime_party_preview_member_equip_delta(
    const PartyRuntime *party,
    u8 member_slot,
    u8 slot,
    u8 candidate_item_idx,
    s16 *d_atk,
    s16 *d_def,
    s16 *d_spi,
    s16 *d_agi
) {
    s16 cur_atk = 0, cur_def = 0, cur_spi = 0, cur_agi = 0;
    s16 new_atk = 0, new_def = 0, new_spi = 0, new_agi = 0;
    if (member_slot < party->member_count && slot < MD07_EQUIP_SLOT_COUNT) {
        u8 cur = party->members[member_slot].equipped_slots[slot];
        if (cur < MD08_LDB_ITEM_COUNT) {
            cur_atk = md08_ldb_items[cur].atk_bonus;
            cur_def = md08_ldb_items[cur].def_bonus;
            cur_spi = md08_ldb_items[cur].spi_bonus;
            cur_agi = md08_ldb_items[cur].agi_bonus;
        }
        if (candidate_item_idx < MD08_LDB_ITEM_COUNT) {
            u8 item_slot = runtime_item_kind_to_equip_slot(md08_ldb_items[candidate_item_idx].kind);
            u8 two_w = runtime_member_has_two_weapon(&party->members[member_slot]);
            if (item_slot == slot || (slot == EQUIP_SLOT_SHIELD && two_w && md08_ldb_items[candidate_item_idx].kind == ITEM_KIND_WEAPON)) {
                new_atk = md08_ldb_items[candidate_item_idx].atk_bonus;
                new_def = md08_ldb_items[candidate_item_idx].def_bonus;
                new_spi = md08_ldb_items[candidate_item_idx].spi_bonus;
                new_agi = md08_ldb_items[candidate_item_idx].agi_bonus;
            }
        }
    }
    if (d_atk) *d_atk = (s16)(new_atk - cur_atk);
    if (d_def) *d_def = (s16)(new_def - cur_def);
    if (d_spi) *d_spi = (s16)(new_spi - cur_spi);
    if (d_agi) *d_agi = (s16)(new_agi - cur_agi);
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
    runtime_party_preview_member_equip_delta(party, 0, slot, candidate_item_idx, d_atk, d_def, d_spi, d_agi);
}

u8 runtime_party_use_item_on(PartyRuntime *party, u8 item_idx, u8 member_slot, char *out_msg) {
    if (item_idx >= MD08_LDB_ITEM_COUNT || item_idx >= MD08_MAX_RUNTIME_INV || member_slot >= party->member_count) {
        if (out_msg) sprintf(out_msg, "Invalid item!");
        return 0;
    }
    const Md08LdbItemSpec *it = &md08_ldb_items[item_idx];
    if (it->kind != ITEM_KIND_MEDICINE) {
        if (out_msg) sprintf(out_msg, "Use EQUIP for %.16s", it->name);
        return 0;
    }
    if (party->inv_qty[item_idx] == 0) {
        if (out_msg) sprintf(out_msg, "%.16s empty!", it->name);
        return 0;
    }
    PartyMemberRuntime *m = &party->members[member_slot];
    party->inv_qty[item_idx]--;
    if (it->hp_restore > 0) {
        m->hp += (s16)it->hp_restore;
        if (m->hp > (s16)m->max_hp) m->hp = (s16)m->max_hp;
        if (m->hp > 0) m->status_flags &= (u8)~MD08_MEMBER_STATUS_KO;
    }
    if (it->mp_restore > 0) {
        m->mp += (s16)it->mp_restore;
        if (m->mp > (s16)m->max_mp) m->mp = (s16)m->max_mp;
    }
    if (it->cures_poison) {
        m->status_flags &= (u8)~MD08_MEMBER_STATUS_POISON;
    }
    runtime_party_sync_lead(party);
    if (out_msg) sprintf(out_msg, "Used %.16s!", it->name);
    return 1;
}

u8 runtime_party_use_item(PartyRuntime *party, u8 item_idx, char *out_msg) {
    return runtime_party_use_item_on(party, item_idx, 0, out_msg);
}

u8 runtime_party_equip_member_slot(PartyRuntime *party, u8 member_slot, u8 slot, u8 item_idx, char *out_msg) {
    if (member_slot >= party->member_count || slot >= MD07_EQUIP_SLOT_COUNT) return 0;
    PartyMemberRuntime *m = &party->members[member_slot];
    u8 prev = m->equipped_slots[slot];
    if (item_idx == 0xFF) {
        if (prev < MD08_LDB_ITEM_COUNT && prev < MD08_MAX_RUNTIME_INV && party->inv_qty[prev] < 99) {
            party->inv_qty[prev]++;
        }
        m->equipped_slots[slot] = 0xFF;
        runtime_party_sync_lead(party);
        if (out_msg) sprintf(out_msg, "Unequipped %.10s", runtime_equip_slot_label(slot));
        return 1;
    }
    if (item_idx >= MD08_LDB_ITEM_COUNT || item_idx >= MD08_MAX_RUNTIME_INV) return 0;
    {
        u8 item_slot = runtime_item_kind_to_equip_slot(md08_ldb_items[item_idx].kind);
        u8 two_w = runtime_member_has_two_weapon(m);
        if (item_slot != slot && !(slot == EQUIP_SLOT_SHIELD && two_w && md08_ldb_items[item_idx].kind == ITEM_KIND_WEAPON)) {
            if (out_msg) sprintf(out_msg, "Wrong slot for item!");
            return 0;
        }
    }
    if (!runtime_member_can_equip_item(m, item_idx)) {
        if (out_msg) sprintf(out_msg, "Actor cannot equip!");
        return 0;
    }
    if (party->inv_qty[item_idx] == 0) {
        if (out_msg) sprintf(out_msg, "Item not in bag!");
        return 0;
    }
    if (prev != item_idx) {
        if (prev < MD08_LDB_ITEM_COUNT && prev < MD08_MAX_RUNTIME_INV && party->inv_qty[prev] < 99) {
            party->inv_qty[prev]++;
        }
        party->inv_qty[item_idx]--;
        m->equipped_slots[slot] = item_idx;
    }
    runtime_party_sync_lead(party);
    if (out_msg) sprintf(out_msg, "Equipped %.16s", md08_ldb_items[item_idx].name);
    return 1;
}

u8 runtime_party_equip_in_slot(PartyRuntime *party, u8 slot, u8 item_idx, char *out_msg) {
    return runtime_party_equip_member_slot(party, 0, slot, item_idx, out_msg);
}

u8 runtime_party_cast_field_skill_on(PartyRuntime *party, u8 caster_slot, const Md05SkillSpec *sk, u8 target_slot, char *out_msg) {
    if (!sk || caster_slot >= party->member_count || target_slot >= party->member_count) return 0;
    if (!sk->is_heal) {
        if (out_msg) sprintf(out_msg, "%.14s: battle only!", sk->name);
        return 0;
    }
    PartyMemberRuntime *caster = &party->members[caster_slot];
    PartyMemberRuntime *target = &party->members[target_slot];
    if (caster->mp < (s16)sk->mp_cost) {
        if (out_msg) sprintf(out_msg, "Need %u MP!", (unsigned)sk->mp_cost);
        return 0;
    }
    caster->mp -= (s16)sk->mp_cost;
    u16 heal = (u16)(sk->power + (caster->spi_base + runtime_member_spi_bonus(caster)) / 4u);
    target->hp += (s16)heal;
    if (target->hp > (s16)target->max_hp) target->hp = (s16)target->max_hp;
    runtime_party_sync_lead(party);
    if (out_msg) sprintf(out_msg, "%.14s +%u HP!", sk->name, (unsigned)heal);
    return 1;
}

u8 runtime_party_cast_field_skill(PartyRuntime *party, const Md05SkillSpec *sk, char *out_msg) {
    return runtime_party_cast_field_skill_on(party, 0, sk, 0, out_msg);
}

void runtime_party_toggle_row(PartyRuntime *party, u8 member_slot) {
    if (member_slot < party->member_count) {
        party->members[member_slot].row ^= 1u;
    }
}

u8 runtime_party_swap_order(PartyRuntime *party, u8 slot_a, u8 slot_b) {
    if (slot_a >= party->member_count || slot_b >= party->member_count || slot_a == slot_b) return 0;
    PartyMemberRuntime tmp = party->members[slot_a];
    party->members[slot_a] = party->members[slot_b];
    party->members[slot_b] = tmp;
    runtime_party_sync_lead(party);
    return 1;
}

u8 runtime_shop_buy(PartyRuntime *party, u8 item_idx, char *out_msg) {
    if (item_idx >= MD08_LDB_ITEM_COUNT || item_idx >= MD08_MAX_RUNTIME_INV) return 0;
    const Md08LdbItemSpec *it = &md08_ldb_items[item_idx];
    if (party->gold < it->price) {
        if (out_msg) sprintf(out_msg, "Not enough %s!", md08_terms.gold);
        return 0;
    }
    if (party->inv_qty[item_idx] >= 99) {
        if (out_msg) sprintf(out_msg, "Cannot carry more!");
        return 0;
    }
    party->gold -= it->price;
    party->inv_qty[item_idx]++;
    if (out_msg) sprintf(out_msg, "Bought %.16s!", it->name);
    return 1;
}

u8 runtime_shop_sell(PartyRuntime *party, u8 item_idx, char *out_msg) {
    if (item_idx >= MD08_LDB_ITEM_COUNT || item_idx >= MD08_MAX_RUNTIME_INV) return 0;
    const Md08LdbItemSpec *it = &md08_ldb_items[item_idx];
    if (party->inv_qty[item_idx] == 0) {
        if (out_msg) sprintf(out_msg, "None owned!");
        return 0;
    }
    u16 sell_price = (u16)(it->price / 2u);
    party->inv_qty[item_idx]--;
    party->gold += sell_price;
    if (out_msg) sprintf(out_msg, "Sold %.14s +%u%s", it->name, (unsigned)sell_price, md08_terms.gold);
    return 1;
}

u8 runtime_party_count_equipped_item(const PartyRuntime *party, u8 item_idx) {
    u8 total = 0;
    for (u8 i = 0; i < party->member_count && i < MD05_MAX_PARTY; i++) {
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            if (party->members[i].equipped_slots[s] == item_idx) {
                total++;
            }
        }
    }
    return total;
}

s8 runtime_member_shop_equip_compare(const PartyRuntime *party, u8 member_slot, u8 item_idx) {
    if (member_slot >= party->member_count || item_idx >= MD08_LDB_ITEM_COUNT) return -2;
    const PartyMemberRuntime *m = &party->members[member_slot];
    const Md08LdbItemSpec *it = &md08_ldb_items[item_idx];
    u8 slot = runtime_item_kind_to_equip_slot(it->kind);
    if (slot == 0xFFu) return 0; /* consumable/non-equipment */
    if (!runtime_member_can_equip_item(m, item_idx)) return -2;
    for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
        if (m->equipped_slots[s] == item_idx) return 2; /* already equipped */
    }
    /* RM2K3 two_weapon rule: compare against empty off-hand or the weaker weapon slot. */
    if (slot == EQUIP_SLOT_WEAPON && runtime_member_has_two_weapon(m)) {
        u8 w0 = m->equipped_slots[EQUIP_SLOT_WEAPON];
        u8 w1 = m->equipped_slots[EQUIP_SLOT_SHIELD];
        if (w1 >= MD08_LDB_ITEM_COUNT) {
            slot = EQUIP_SLOT_SHIELD;
        } else if (w0 < MD08_LDB_ITEM_COUNT && md08_ldb_items[w1].atk_bonus < md08_ldb_items[w0].atk_bonus) {
            slot = EQUIP_SLOT_SHIELD;
        }
    }
    s16 da = 0, dd = 0, ds = 0, dg = 0;
    runtime_party_preview_member_equip_delta(party, member_slot, slot, item_idx, &da, &dd, &ds, &dg);
    /* RM2K3 category primary stat rule: Weapon(1) -> ATK, Shield/Armor/Helmet(2..4) -> DEF, Accessory(5) -> net sum. */
    s32 primary = 0;
    if (it->kind == 1u) {
        primary = da;
        if (primary == 0) primary = dd;
        if (primary == 0) primary = ds;
        if (primary == 0) primary = dg;
    } else if (it->kind >= 2u && it->kind <= 4u) {
        primary = dd;
        if (primary == 0) primary = da;
        if (primary == 0) primary = ds;
        if (primary == 0) primary = dg;
    } else {
        primary = (s32)da + (s32)dd + (s32)ds + (s32)dg;
    }
    if (primary > 0) return 1;
    if (primary < 0) return -1;
    return 0;
}

u8 runtime_inn_rest(PartyRuntime *party, u16 price, char *out_msg) {
    if (party->gold < price) {
        if (out_msg) sprintf(out_msg, "Need %u %s to rest!", (unsigned)price, md08_terms.gold);
        return 0;
    }
    party->gold -= price;
    for (u8 i = 0; i < party->member_count; i++) {
        party->members[i].hp = (s16)party->members[i].max_hp;
        party->members[i].mp = (s16)party->members[i].max_mp;
        party->members[i].status_flags = 0;
    }
    runtime_party_sync_lead(party);
    if (out_msg) sprintf(out_msg, "Party HP/MP restored!");
    return 1;
}

void runtime_party_commit_battle_rewards(PartyRuntime *party, const BattleContext *battle) {
    u8 any_alive = 0;
    for (u8 i = 0; i < party->member_count && i < MD05_MAX_PARTY; i++) {
        if (battle->party[i].active && battle->party[i].hp > 0) any_alive = 1;
    }
    if (any_alive) {
        if (!battle->escaped) {
            party->gold += battle->total_gold;
        }
        for (u8 i = 0; i < party->member_count && i < MD05_MAX_PARTY; i++) {
            if (!battle->party[i].active) continue;
            PartyMemberRuntime *m = &party->members[i];
            m->hp = battle->party[i].hp;
            m->mp = battle->party[i].mp;
            if (m->hp <= 0) {
                m->hp = 0;
                m->status_flags |= MD08_MEMBER_STATUS_KO;
            } else {
                m->status_flags &= (u8)~MD08_MEMBER_STATUS_KO;
                if (!battle->escaped) {
                    m->exp += battle->total_exp;
                    u32 need = runtime_member_next_level_exp(m);
                    while (need > 0u && m->exp >= need && m->level < 99u) {
                        m->exp -= need;
                        m->level++;
                        m->max_hp += 15;
                        m->max_mp += 5;
                        m->atk_base += 2;
                        m->def_base += 1;
                        m->spi_base += 1;
                        m->agi_base += 1;
                        need = runtime_member_next_level_exp(m);
                    }
                }
            }
        }
    } else {
        /* Defeat: preserve KO state without granting rewards or auto-healing (transitions to SCENE_GAMEOVER). */
        for (u8 i = 0; i < party->member_count && i < MD05_MAX_PARTY; i++) {
            if (!battle->party[i].active) continue;
            party->members[i].hp = 0;
            party->members[i].mp = battle->party[i].mp;
            party->members[i].status_flags |= MD08_MEMBER_STATUS_KO;
        }
    }
    runtime_party_sync_lead(party);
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
    menu->order_first_slot = 0xFF;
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
    runtime_party_init_from_ldb(&rt->party);
    vm_init(&rt->vm);
#endif
}
