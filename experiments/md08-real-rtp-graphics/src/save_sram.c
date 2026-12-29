#include "save_sram.h"
#include <sram.h>
#include <string.h>

u16 md07_crc16(const u8 *data, u16 len) {
    u16 crc = 0xFFFFu;
    for (u16 i = 0; i < len; i++) {
        crc ^= (u16)data[i] << 8;
        for (u8 b = 0; b < 8; b++) {
            if (crc & 0x8000u) crc = (crc << 1) ^ 0x1021u;
            else crc <<= 1;
        }
    }
    return crc;
}

static u32 slot_base_offset(u8 slot) {
    return (u32)slot * (u32)MD08_SRAM_SLOT_BYTES;
}

SramStatus md07_sram_save(u8 slot, const Md07SaveData *in_data) {
    if (slot >= MD08_SRAM_SLOTS || !in_data) return SRAM_BAD_SLOT;
    Md07SaveData buf;
    memcpy(&buf, in_data, sizeof(Md07SaveData));
    buf.magic[0] = 'S';
    buf.magic[1] = 'G';
    buf.magic[2] = 'D';
    buf.magic[3] = '7';
    buf.version = MD07_SAVE_VERSION;
    buf.slot_index = slot;
    buf.crc16 = md07_crc16((const u8 *)&buf, (u16)(sizeof(Md07SaveData) - sizeof(u16)));

    u32 base = slot_base_offset(slot);
    const u8 *raw = (const u8 *)&buf;
    SRAM_enable();
    for (u16 i = 0; i < sizeof(Md07SaveData); i++) {
        SRAM_writeByte(base + i, raw[i]);
    }
    SRAM_disable();
    return SRAM_OK;
}

SramStatus md07_sram_load(u8 slot, Md07SaveData *out_data) {
    if (slot >= MD08_SRAM_SLOTS || !out_data) return SRAM_BAD_SLOT;
    Md07SaveData buf;
    u8 *raw = (u8 *)&buf;
    u32 base = slot_base_offset(slot);

    SRAM_enableRO();
    for (u16 i = 0; i < sizeof(Md07SaveData); i++) {
        raw[i] = SRAM_readByte(base + i);
    }
    SRAM_disable();

    if (buf.magic[0] != 'S' || buf.magic[1] != 'G' || buf.magic[2] != 'D' || buf.magic[3] != '7') {
        return SRAM_EMPTY;
    }
    if (buf.version != MD07_SAVE_VERSION) {
        return SRAM_CORRUPT;
    }
    u16 expected = md07_crc16((const u8 *)&buf, (u16)(sizeof(Md07SaveData) - sizeof(u16)));
    if (buf.crc16 != expected) {
        return SRAM_CORRUPT;
    }

    memcpy(out_data, &buf, sizeof(Md07SaveData));
    return SRAM_OK;
}

SramSlotSummary md07_sram_peek(u8 slot) {
    SramSlotSummary sum;
    memset(&sum, 0, sizeof(sum));
    Md07SaveData tmp;
    sum.status = md07_sram_load(slot, &tmp);
    if (sum.status == SRAM_OK) {
        sum.member_count = tmp.member_count;
        for (u8 i = 0; i < MD08_SRAM_MAX_PARTY; i++) {
            sum.face_slots[i] = tmp.members[i].face_slot;
        }
        sum.level = tmp.members[0].level;
        sum.hp = tmp.members[0].hp;
        sum.max_hp = tmp.members[0].max_hp;
        sum.gold = tmp.gold;
        sum.save_seq = tmp.save_seq;
    }
    return sum;
}

u8 md07_sram_has_any_valid_save(void) {
    for (u8 s = 0; s < MD08_SRAM_SLOTS; s++) {
        if (md07_sram_peek(s).status == SRAM_OK) return 1;
    }
    return 0;
}
