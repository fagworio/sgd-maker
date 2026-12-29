#ifndef MD07_SAVE_SRAM_H
#define MD07_SAVE_SRAM_H

#include <genesis.h>
#include "../build/md07_inventory.h"

#define MD07_SAVE_VERSION 3
#define MD08_SRAM_SLOTS 3
#define MD08_SRAM_SLOT_BYTES 320
#define MD08_SRAM_MAX_PARTY 4
#define MD08_SRAM_INV_SLOTS 96

typedef enum {
    SRAM_OK = 0,
    SRAM_EMPTY = 1,
    SRAM_CORRUPT = 2,
    SRAM_BAD_SLOT = 3
} SramStatus;

typedef struct {
    u16 actor_spec_index;
    u8 face_slot;
    u8 row;
    u8 status_flags;
    u8 equipped_slots[5];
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
} Md08SaveMember;

typedef struct {
    u8 magic[4];        /* "SGD7" */
    u8 version;         /* MD07_SAVE_VERSION (3) */
    u8 slot_index;
    u16 save_seq;
    u16 logical_x;
    u16 logical_y;
    u8 facing_dir;
    u8 member_count;    /* 1..4 */
    u8 wait_mode;
    u8 switches_mask;
    s16 var1;
    u32 gold;
    Md08SaveMember members[MD08_SRAM_MAX_PARTY];
    u8 inv_qty[MD08_SRAM_INV_SLOTS];
    u16 crc16;
} Md07SaveData;

typedef struct {
    SramStatus status;
    u8 member_count;
    u8 face_slots[MD08_SRAM_MAX_PARTY];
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
u8 md07_sram_has_any_valid_save(void);

#endif
