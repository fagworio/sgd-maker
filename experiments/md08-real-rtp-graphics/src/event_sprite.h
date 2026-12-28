#ifndef MD08_EVENT_SPRITE_H
#define MD08_EVENT_SPRITE_H

#include "event_vm.h"

typedef struct {
    u8 asset_id;
    u8 frame_index;
    u8 vdp_priority;
    u8 translucent;
} EventSpriteSelection;

u8 event_sprite_resolve(
    const Md04PageSpec *page,
    const Md04EventGraphicSpec *assets,
    u16 asset_count,
    EventSpriteSelection *selection
);

#endif
