#ifndef MD08_EVENT_SPRITE_H
#define MD08_EVENT_SPRITE_H

#include "event_vm.h"

typedef struct {
    u8 asset_id;
    u8 frame_index;
    u8 vdp_priority;
    u8 translucent;
} EventSpriteSelection;

typedef struct {
    u8 tile_asset_id;
    u8 upper_tile_index;
    u8 vdp_priority;
    u8 translucent;
} EventTileSpriteSelection;

u8 event_sprite_resolve(
    const Md04PageSpec *page,
    const Md04EventGraphicSpec *assets,
    u16 asset_count,
    EventSpriteSelection *selection
);

u8 event_tile_sprite_resolve(
    const Md04PageSpec *page,
    const Md04EventTileGraphicSpec *tile_assets,
    u16 tile_asset_count,
    EventTileSpriteSelection *selection
);

#endif
