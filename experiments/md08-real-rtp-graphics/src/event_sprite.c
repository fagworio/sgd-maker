#include "event_sprite.h"

u8 event_sprite_resolve(
    const Md04PageSpec *page,
    const Md04EventGraphicSpec *assets,
    u16 asset_count,
    EventSpriteSelection *selection
) {
    if (page == 0 || assets == 0 || selection == 0 || !page->has_graphic
        || page->graphic_asset_id >= asset_count || page->direction > 3 || page->pattern > 2
        || page->layer > 2) {
        return 0;
    }

    const Md04EventGraphicSpec *asset = &assets[page->graphic_asset_id];
    if (asset->asset_id != page->graphic_asset_id
        || asset->character_index != page->graphic_index
        || asset->translucent != page->translucent) {
        return 0;
    }

    selection->asset_id = page->graphic_asset_id;
    selection->frame_index = (u8)(page->direction * 3 + page->pattern);
    selection->vdp_priority = page->layer == 2;
    selection->translucent = page->translucent;
    return 1;
}
