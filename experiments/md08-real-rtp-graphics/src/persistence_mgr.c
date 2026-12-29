#include "persistence_mgr.h"
#include "audio_mgr.h"
#include <string.h>

void persistence_pack_save_data(RuntimeState *rt, Md07SaveData *out_sd) {
    memset(out_sd, 0, sizeof(*out_sd));
    rt->party.save_seq++;
    out_sd->save_seq = rt->party.save_seq;
    out_sd->logical_x = rt->explore.logical_x;
    out_sd->logical_y = rt->explore.logical_y;
    out_sd->facing_dir = rt->explore.facing_dir;
    out_sd->member_count = rt->party.member_count;
    out_sd->wait_mode = rt->party.wait_mode;
    out_sd->gold = rt->party.gold;
    for (u8 i = 0; i < MD08_SRAM_MAX_PARTY && i < MD05_MAX_PARTY; i++) {
        const PartyMemberRuntime *m = &rt->party.members[i];
        Md08SaveMember *dst = &out_sd->members[i];
        dst->actor_spec_index = m->actor_spec_index;
        dst->face_slot = m->face_slot;
        dst->row = m->row;
        dst->status_flags = m->status_flags;
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            dst->equipped_slots[s] = m->equipped_slots[s];
        }
        dst->hp = m->hp;
        dst->max_hp = m->max_hp;
        dst->mp = m->mp;
        dst->max_mp = m->max_mp;
        dst->atk_base = m->atk_base;
        dst->def_base = m->def_base;
        dst->spi_base = m->spi_base;
        dst->agi_base = m->agi_base;
        dst->level = m->level;
        dst->exp = m->exp;
    }
    for (u8 i = 0; i < MD08_SRAM_INV_SLOTS && i < MD08_MAX_RUNTIME_INV; i++) {
        out_sd->inv_qty[i] = rt->party.inv_qty[i];
    }
    out_sd->switches_mask = vm_get_switch(&rt->vm, 1) ? 1 : 0;
    out_sd->var1 = (s16)vm_get_variable(&rt->vm, 1);
}

void persistence_unpack_save_data(RuntimeState *rt, const Md07SaveData *in_sd) {
    rt->explore.logical_x = in_sd->logical_x;
    rt->explore.logical_y = in_sd->logical_y;
    rt->explore.pixel_x = (s16)(in_sd->logical_x * MD_METATILE_PX);
    rt->explore.pixel_y = (s16)(in_sd->logical_y * MD_METATILE_PX);
    rt->explore.facing_dir = in_sd->facing_dir;
    rt->party.member_count = (in_sd->member_count > 0 && in_sd->member_count <= MD05_MAX_PARTY)
        ? in_sd->member_count
        : 1u;
    rt->party.wait_mode = in_sd->wait_mode;
    rt->party.gold = in_sd->gold;
    rt->party.save_seq = in_sd->save_seq;
    for (u8 i = 0; i < MD08_SRAM_MAX_PARTY && i < MD05_MAX_PARTY; i++) {
        const Md08SaveMember *src = &in_sd->members[i];
        PartyMemberRuntime *m = &rt->party.members[i];
        m->actor_spec_index = src->actor_spec_index;
        m->face_slot = src->face_slot;
        m->row = src->row;
        m->status_flags = src->status_flags;
        for (u8 s = 0; s < MD07_EQUIP_SLOT_COUNT; s++) {
            m->equipped_slots[s] = src->equipped_slots[s];
        }
        m->hp = src->hp;
        m->max_hp = src->max_hp;
        m->mp = src->mp;
        m->max_mp = src->max_mp;
        m->atk_base = src->atk_base;
        m->def_base = src->def_base;
        m->spi_base = src->spi_base;
        m->agi_base = src->agi_base;
        m->level = src->level;
        m->exp = src->exp;
    }
    for (u8 i = 0; i < MD08_SRAM_INV_SLOTS && i < MD08_MAX_RUNTIME_INV; i++) {
        rt->party.inv_qty[i] = in_sd->inv_qty[i];
    }
    runtime_party_sync_lead(&rt->party);
    vm_set_switch(&rt->vm, 1, (in_sd->switches_mask & 1) != 0);
    vm_set_variable(&rt->vm, 1, in_sd->var1);
}

#if !defined(MD08_RUNTIME_HOST_TEST)
SramStatus persistence_save_slot(RuntimeState *rt, u8 slot) {
    Md07SaveData sd;
    persistence_pack_save_data(rt, &sd);
    SramStatus st = md07_sram_save(slot, &sd);
    if (st == SRAM_OK) {
        audio_play_save_sfx();
        sprintf(rt->menu.msg, "SAVED FILE %u (SEQ #%u)", (unsigned)(slot + 1), (unsigned)rt->party.save_seq);
    } else {
        audio_play_sfx(BSFX_ERROR);
        sprintf(rt->menu.msg, "SAVE FAILED!");
    }
    return st;
}

SramStatus persistence_load_slot(RuntimeState *rt, u8 slot) {
    Md07SaveData sd;
    SramStatus st = md07_sram_load(slot, &sd);
    if (st == SRAM_OK) {
        persistence_unpack_save_data(rt, &sd);
        audio_play_load_sfx();
        sprintf(
            rt->menu.msg,
            "LOADED FILE %u (LV%u %ld%s)",
            (unsigned)(slot + 1),
            (unsigned)rt->party.level,
            (long)rt->party.gold,
            md08_terms.gold
        );
    } else if (st == SRAM_EMPTY) {
        audio_play_sfx(BSFX_ERROR);
        sprintf(rt->menu.msg, "FILE %u IS EMPTY!", (unsigned)(slot + 1));
    } else {
        audio_play_sfx(BSFX_ERROR);
        sprintf(rt->menu.msg, "FILE %u CRC ERROR!", (unsigned)(slot + 1));
    }
    return st;
}
#endif
