#ifndef MD08_PERSISTENCE_MGR_H
#define MD08_PERSISTENCE_MGR_H

#include "runtime_state.h"
#include "save_sram.h"

/* Pure serialization between RuntimeState and SRAM ABI (Md07SaveData v1). */
void persistence_pack_save_data(RuntimeState *rt, Md07SaveData *out_sd);
void persistence_unpack_save_data(RuntimeState *rt, const Md07SaveData *in_sd);

#if !defined(MD08_RUNTIME_HOST_TEST)
SramStatus persistence_save_slot(RuntimeState *rt, u8 slot);
SramStatus persistence_load_slot(RuntimeState *rt, u8 slot);
#endif

#endif
