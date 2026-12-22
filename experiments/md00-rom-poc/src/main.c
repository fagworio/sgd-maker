#include <genesis.h>

int main(bool hardReset)
{
    (void)hardReset;

    VDP_setScreenWidth320();
    VDP_setTextPlane(BG_A);
    VDP_setTextPalette(PAL0);

    /* Deep blue backdrop (BGR9: 0x0600) and crisp white font color (index 15) */
    PAL_setColor(0, 0x0600);
    PAL_setColor(15, 0x0EEE);

    VDP_drawText("SGD MAKER - MD00 OK", 10, 11);
    VDP_drawText("MEGA DRIVE / SGDK 2.09 POC", 7, 13);
    VDP_drawText("TRILHA B - ISOLATED BUILD", 7, 15);

    while (1)
    {
        SYS_doVBlankProcess();
    }

    return 0;
}
