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
    out_sd->hp = rt->party.hp;
    out_sd->max_hp = rt->party.max_hp;
    out_sd->mp = rt->party.mp;
    out_sd->max_mp = rt->party.max_mp;
    out_sd->atk_base = rt->party.atk_base;
    out_sd->def_base = rt->party.def_base;
    out_sd->spi_base = rt->party.spi_base;
    out_sd->agi_base = rt->party.agi_base;
    out_sd->level = rt->party.level;
    out_sd->exp = rt->party.exp;
    out_sd->gold = rt->party.gold;
    out_sd->equipped_weapon_idx = rt->party.equipped_slots[EQUIP_SLOT_WEAPON];
    out_sd->equipped_shield_idx = rt->party.equipped_slots[EQUIP_SLOT_SHIELD];
    out_sd->equipped_armor_idx = rt->party.equipped_slots[EQUIP_SLOT_ARMOR];
    out_sd->equipped_helmet_idx = rt->party.equipped_slots[EQUIP_SLOT_HELMET];
    out_sd->equipped_accessory_idx = rt->party.equipped_slots[EQUIP_SLOT_ACCESSORY];
    for (u8 i = 0; i < MD07_MAX_INV_SLOTS; i++) {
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
    rt->party.hp = in_sd->hp;
    rt->party.max_hp = in_sd->max_hp;
    rt->party.mp = in_sd->mp;
    rt->party.max_mp = in_sd->max_mp;
    rt->party.atk_base = in_sd->atk_base;
    rt->party.def_base = in_sd->def_base;
    rt->party.spi_base = in_sd->spi_base;
    rt->party.agi_base = in_sd->agi_base;
    rt->party.level = in_sd->level;
    rt->party.exp = in_sd->exp;
    rt->party.gold = in_sd->gold;
    rt->party.equipped_weapon_idx = in_sd->equipped_weapon_idx;
    rt->party.equipped_shield_idx = in_sd->equipped_shield_idx;
    rt->party.equipped_slots[EQUIP_SLOT_WEAPON] = in_sd->equipped_weapon_idx;
    rt->party.equipped_slots[EQUIP_SLOT_SHIELD] = in_sd->equipped_shield_idx;
    rt->party.equipped_slots[EQUIP_SLOT_ARMOR] = in_sd->equipped_armor_idx;
    rt->party.equipped_slots[EQUIP_SLOT_HELMET] = in_sd->equipped_helmet_idx;
    rt->party.equipped_slots[EQUIP_SLOT_ACCESSORY] = in_sd->equipped_accessory_idx;
    rt->party.save_seq = in_sd->save_seq;
    for (u8 i = 0; i < MD07_MAX_INV_SLOTS; i++) {
        rt->party.inv_qty[i] = in_sd->inv_qty[i];
    }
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
        sprintf(rt->menu.msg, "SAVED SLOT %u (SEQ #%u)", (unsigned)(slot + 1), (unsigned)rt->party.save_seq);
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
            "LOADED SLOT %u (LV%u %ldG)",
            (unsigned)(slot + 1),
            (unsigned)rt->party.level,
            (long)rt->party.gold
        );
    } else if (st == SRAM_EMPTY) {
        audio_play_sfx(BSFX_ERROR);
        sprintf(rt->menu.msg, "SLOT %u IS EMPTY!", (unsigned)(slot + 1));
    } else {
        audio_play_sfx(BSFX_ERROR);
        sprintf(rt->menu.msg, "SLOT %u CRC ERROR!", (unsigned)(slot + 1));
    }
    return st;
}
#endif
