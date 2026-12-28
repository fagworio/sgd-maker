#ifndef MD08_TEST_MD06_ASSETS_H
#define MD08_TEST_MD06_ASSETS_H

#include <genesis.h>

#define MD06_ASSETS_H
#define MD04_MAX_SWITCHES 256
#define MD04_MAX_VARIABLES 128
#define MD04_MAX_ACTIVE_NPCS 32
#define MD04_MAX_CHOICES_PER_PROMPT 5
#define MD04_EVENT_COUNT 1
#define MD04_EVENT_GRAPHIC_COUNT 1
#define MD04_EVENT_GRAPHIC_STORAGE_COUNT 1
#define MD04_EVENT_TILE_GRAPHIC_COUNT 1
#define MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT 1
#define MD04_NO_EVENT_GRAPHIC 255
#define MD04_PAGE_COUNT 4
#define MD04_STRING_COUNT 1
#define MD04_BYTECODE_LEN 66
#define MD04_STRING_BLOB_LEN 1

#define OP_END 0x00
#define OP_NOP 0x01
#define OP_SHOW_MSG 0x10
#define OP_SHOW_CHOICES 0x11
#define OP_JUMP 0x12
#define OP_CTRL_SWITCH 0x20
#define OP_CTRL_VAR 0x21
#define OP_JUMP_IF_NOT 0x30
#define OP_WAIT 0x40
#define OP_TRANSFER 0x50
#define OP_OPEN_SAVE_MENU 0x60
#define OP_OPEN_LOAD_MENU 0x61
#define OP_ERASE_EVENT 0x70
#define OP_SET_FACE 0x71
#define OP_INPUT_NUMBER 0x72
#define OP_TINT_SCREEN 0x73
#define OP_PICTURE_OP 0x74
#define OP_MOVE_EVENT 0x75
#define OP_SET_MENU_ACCESS 0x76
#define OP_CALL_COMMON_EVENT 0x77

typedef struct {
    u8 map_index;
    u16 event_id;
    u16 x;
    u16 y;
    u16 first_page_index;
    u8 page_count;
    u8 sprite_vram_slot;
} Md04EventSpec;

typedef struct {
    u16 page_id;
    u16 switch_a_id;
    u16 switch_b_id;
    u16 variable_id;
    s32 variable_value;
    u8 variable_compare_op;
    u8 trigger;
    u8 layer;
    u8 overlap_forbidden;
    u8 has_graphic;
    u8 graphic_asset_id;
    u8 graphic_index;
    u8 tile_graphic_asset_id;
    u8 direction;
    u8 pattern;
    u8 translucent;
    u32 bytecode_offset;
    u16 bytecode_len;
} Md04PageSpec;

typedef struct {
    u8 asset_id;
    u8 character_index;
    u8 translucent;
} Md04EventGraphicSpec;

typedef struct {
    u8 tile_asset_id;
    u8 upper_tile_index;
    u8 translucent;
} Md04EventTileGraphicSpec;

extern const Md04EventSpec md04_events[MD04_EVENT_COUNT];
extern const Md04PageSpec md04_pages[MD04_PAGE_COUNT];
extern const Md04EventGraphicSpec md04_event_graphics[MD04_EVENT_GRAPHIC_STORAGE_COUNT];
extern const Md04EventTileGraphicSpec md04_event_tile_graphics[MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT];
extern const u8 md04_bytecode[MD04_BYTECODE_LEN];
extern const u16 md04_string_offsets[MD04_STRING_COUNT];
extern const u8 md04_string_blob[MD04_STRING_BLOB_LEN];

#endif
