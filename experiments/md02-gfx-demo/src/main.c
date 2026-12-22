#include <genesis.h>
#include "build/md02_gfx_assets.h"

int main(bool hardReset)
{
    (void)hardReset;

    VDP_setScreenWidth320();
    VDP_setTextPlane(BG_A);
    VDP_setTextPalette(PAL1);

    /* Deep navy backdrop + white text in PAL1 */
    PAL_setPalette(PAL0, md02_palettes[0], CPU);
    PAL_setColor(0, 0x0400);
    PAL_setColor(16 + 15, 0x0EEE);

    VDP_loadTileData(md02_tiles, TILE_USER_INDEX, MD02_TILE_COUNT, CPU);

    /* Draw the 4x2 metatiles (each 2x2 of 8x8 sub-tiles) centered on screen */
    u16 idx = 0;
    for (u16 my = 0; my < MD02_METATILE_ROWS; my++)
    {
        for (u16 mx = 0; mx < MD02_METATILE_COLS; mx++)
        {
            u16 base_x = 16 + mx * 2;
            u16 base_y = 8 + my * 2;
            for (u16 sy = 0; sy < 2; sy++)
            {
                for (u16 sx = 0; sx < 2; sx++)
                {
                    Md02SubtileRef ref = md02_subtiles[idx++];
                    VDP_setTileMapXY(
                        BG_A,
                        TILE_ATTR_FULL(
                            ref.palette_index,
                            0,
                            ref.v_flip,
                            ref.h_flip,
                            TILE_USER_INDEX + ref.tile_index
                        ),
                        base_x + sx,
                        base_y + sy
                    );
                }
            }
        }
    }

    VDP_drawText("SGD MAKER - MD02 GFX OK", 8, 15);
    VDP_drawText("8X8 4BPP + BGR9 + FLIP DEDUP", 6, 17);

    while (1)
    {
        SYS_doVBlankProcess();
    }

    return 0;
}
