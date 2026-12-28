#ifndef MD07_SAVE_SRAM_H
#define MD07_SAVE_SRAM_H

#include <genesis.h>
#include "../build/md07_inventory.h"

#define MD07_SAVE_VERSION 2

typedef enum {
    SRAM_OK = 0,
    SRAM_EMPTY = 1,
    SRAM_CORRUPT = 2,
    SRAM_BAD_SLOT = 3
} SramStatus;

typedef struct {
    u8 magic[4];        // "SGD7"
    u8 version;         // MD07_SAVE_VERSION
    u8 slot_index;
    u16 save_seq;
    u16 logical_x;
    u16 logical_y;
    u8 facing_dir;
    s16 hp;
    u16 max_hp;
    s16 mp;
    u16 max_mp;
    u16 atk_base;
    u16 def_base;
    u16 spi_base;
    u16 agi_base;
    u16 level;
    u32 exp;
    u32 gold;
    u8 equipped_weapon_idx;    // 0xFF = none, else index in md07_items
    u8 equipped_shield_idx;    // 0xFF = none
    u8 equipped_armor_idx;     // 0xFF = none (v2: full 5-slot persistence)
    u8 equipped_helmet_idx;    // 0xFF = none
    u8 equipped_accessory_idx; // 0xFF = none
    u8 inv_qty[MD07_MAX_INV_SLOTS];
    u8 switches_mask;
    s16 var1;
    u16 crc16;
} Md07SaveData;

typedef struct {
    SramStatus status;
    u16 level;
    s16 hp;
    u16 max_hp;
    u32 gold;
    u16 save_seq;
} SramSlotSummary;

u16 md07_crc16(const u8 *data, u16 len);
SramStatus md07_sram_save(u8 slot, const Md07SaveData *in_data);
SramStatus md07_sram_load(u8 slot, Md07SaveData *out_data);
SramSlotSummary md07_sram_peek(u8 slot);

#endif
