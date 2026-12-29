#ifndef MD08_UI_RENDERER_H
#define MD08_UI_RENDERER_H

#include "runtime_state.h"

#define UI_TILE_BG0     0
#define UI_TILE_TL      4
#define UI_TILE_T       5
#define UI_TILE_TR      6
#define UI_TILE_L       7
#define UI_TILE_R       8
#define UI_TILE_BL      9
#define UI_TILE_B       10
#define UI_TILE_BR      11
#define UI_TILE_CURSOR  12
#define UI_TILE_BAR_BG  13
#define UI_TILE_BAR_HP  14
#define UI_TILE_BAR_MP  15
#define UI_TILE_BAR_ATB 16
#define UI_TILE_BG      UI_TILE_BG0

/* Pure UI helpers (host-testable). */
u8 ui_calc_bar_filled(u8 width, u16 cur, u16 max_val);
const char *ui_battle_state_code(const BattlerSlot *slot);

#if !defined(MD08_RUNTIME_HOST_TEST)
void ui_draw_box(u16 ui_vram_tile, u8 x, u8 y, u8 w, u8 h);
void ui_draw_bar(u16 ui_vram_tile, u8 x, u8 y, u8 w, u16 cur, u16 max_val, u8 fill_tile);
void ui_draw_cursor(u16 ui_vram_tile, u8 x, u8 y);
void ui_draw_system2_menu_cursor(u16 system2_vram_tile, u8 x, u8 y);
void ui_set_face_palette(RuntimeState *rt, u8 enable);
void ui_draw_face(u16 face_vram_tile, u8 face_slot, u8 tx, u8 ty);
void ui_render_explore_hud(const RuntimeState *rt);
void ui_render_dialog_window(RuntimeState *rt);
void ui_render_menu_window(RuntimeState *rt);
void ui_render_title_screen(RuntimeState *rt);
void ui_render_gameover_screen(RuntimeState *rt);
#endif

#endif
