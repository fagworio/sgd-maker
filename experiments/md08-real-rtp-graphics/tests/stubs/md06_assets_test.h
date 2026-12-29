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

/* P2.16/P2.18 UI/Menu/Item/Party/FaceSet test stubs */
#define MD_MENU_CMD_ITEM   1u
#define MD_MENU_CMD_SKILL  2u
#define MD_MENU_CMD_EQUIP  3u
#define MD_MENU_CMD_SAVE   4u
#define MD_MENU_CMD_STATUS 5u
#define MD_MENU_CMD_ROW    6u
#define MD_MENU_CMD_ORDER  7u
#define MD_MENU_CMD_WAIT   8u
#define MD_MENU_CMD_QUIT   9u

#define MD08_MENU_CMD_COUNT 6u
typedef struct {
    u8 kind;
    const char *label;
} Md08MenuCmdSpec;
static const Md08MenuCmdSpec md08_menu_commands[MD08_MENU_CMD_COUNT] = {
    { MD_MENU_CMD_ITEM,   "Items" },
    { MD_MENU_CMD_SKILL,  "Skills" },
    { MD_MENU_CMD_EQUIP,  "Equipment" },
    { MD_MENU_CMD_SAVE,   "Save" },
    { MD_MENU_CMD_STATUS, "Status" },
    { MD_MENU_CMD_QUIT,   "To Title" },
};

#define MD08_ACTOR_DB_COUNT 2u
typedef struct {
    u16 actor_id;
    u16 actor_spec_index;
    const char *name;
    const char *title;
    u16 class_id;
    const char *class_name;
    u8 two_weapon;
    u16 initial_level;
    s32 exp_base;
    s32 exp_inflation;
    s32 exp_correction;
    u8 face_slot;
    u8 char_thumb_slot;
    u16 base_hp;
    u16 base_mp;
    u16 base_atk;
    u16 base_def;
    u16 base_spi;
    u16 base_agi;
    u8 initial_equip_idx[5];
} Md08ActorDbEntry;
static const Md08ActorDbEntry md08_actors_db[MD08_ACTOR_DB_COUNT] = {
    { 1u, 0u, "Brian", "Survivor", 1u, "Hero",   1u, 1u, 1, 677, 40, 0u, 0u, 514u, 43u, 64u, 53u, 45u, 43u, { 3u, 0xFFu, 0xFFu, 0xFFu, 0xFFu } },
    { 2u, 1u, "Elena", "",         2u, "Cleric", 0u, 1u, 1, 677, 40, 1u, 1u, 228u, 51u, 31u, 36u, 57u, 50u, { 0xFFu, 0xFFu, 0xFFu, 0xFFu, 0xFFu } },
};

#define MD08_STARTING_PARTY_COUNT 2u
typedef struct {
    u16 actor_id;
    u16 actor_spec_index;
    u16 class_id;
    const char *class_name;
    u16 initial_level;
    u8 face_slot;
    u8 initial_equip_idx[5];
} Md08PartyInitSpec;
static const Md08PartyInitSpec md08_starting_party[2] = {
    { 1u, 0u, 1u, "Hero",   1u, 0u, { 3u, 0xFFu, 0xFFu, 0xFFu, 0xFFu } },
    { 2u, 1u, 2u, "Cleric", 1u, 1u, { 0xFFu, 0xFFu, 0xFFu, 0xFFu, 0xFFu } },
};

#define MD08_LDB_ITEM_COUNT 10u
#define MD08_ACTOR_MASK_BYTES 1u
#define MD08_CLASS_MASK_BYTES 1u
typedef struct {
    u16 id;
    const char *name;
    const char *description;
    u8 kind;
    u16 price;
    u16 hp_restore;
    u16 mp_restore;
    u8 cures_poison;
    s16 atk_bonus;
    s16 def_bonus;
    s16 spi_bonus;
    s16 agi_bonus;
    u8 occasion_field;
    u8 occasion_battle;
    u8 has_actor_mask;
    u8 has_class_mask;
    u8 actor_mask[MD08_ACTOR_MASK_BYTES];
    u8 class_mask[MD08_CLASS_MASK_BYTES];
} Md08LdbItemSpec;
static const Md08LdbItemSpec md08_ldb_items[MD08_LDB_ITEM_COUNT] = {
    { 1u, "Potion",      "Restores 45 HP",       6u,  20u, 45u,  0u, 0u,  0,  0, 0, 0, 1u, 1u, 0u, 0u, { 0x00u }, { 0x00u } },
    { 2u, "Ether",       "Restores 12 MP",       6u,  45u,  0u, 12u, 0u,  0,  0, 0, 0, 1u, 1u, 0u, 0u, { 0x00u }, { 0x00u } },
    { 3u, "Antidote",    "Cures Poison state",   6u,  15u,  0u,  0u, 1u,  0,  0, 0, 0, 1u, 1u, 0u, 0u, { 0x00u }, { 0x00u } },
    { 4u, "BronzeSword", "Weapon ATK+4",         1u,  60u,  0u,  0u, 0u,  4,  0, 0, 0, 0u, 0u, 1u, 1u, { 0x03u }, { 0x03u } },
    { 5u, "SteelBlade",  "Weapon ATK+10",        1u, 140u,  0u,  0u, 0u, 10,  0, 0, 0, 0u, 0u, 1u, 1u, { 0x03u }, { 0x03u } },
    { 6u, "OakShield",   "Shield DEF+5",         2u,  55u,  0u,  0u, 0u,  0,  5, 0, 0, 0u, 0u, 1u, 1u, { 0x03u }, { 0x03u } },
    { 7u, "LeatherArm",  "Armor DEF+6",          3u,  80u,  0u,  0u, 0u,  0,  6, 0, 0, 0u, 0u, 1u, 1u, { 0x03u }, { 0x03u } },
    { 8u, "IronHelm",    "Helmet DEF+3 SPI+2",   4u,  70u,  0u,  0u, 0u,  0,  3, 2, 0, 0u, 0u, 1u, 1u, { 0x03u }, { 0x03u } },
    { 9u, "WindRing",    "Accessory AGI+4",      5u, 110u,  0u,  0u, 0u,  0,  0, 2, 4, 0u, 0u, 1u, 1u, { 0x03u }, { 0x03u } },
    { 10u,"CursedBlade", "Weapon ATK+10 DEF-10", 1u, 200u,  0u,  0u, 0u, 10,-10, 0, 0, 0u, 0u, 1u, 1u, { 0x03u }, { 0x03u } },
};

typedef struct {
    const char *gold;
    const char *status;
    const char *normal_status;
    const char *new_game;
    const char *load_game;
    const char *exit_game;
    const char *save_msg;
    const char *load_msg;
    const char *file_label;
    const char *yes_label;
    const char *no_label;
    const char *row_label;
    const char *order_label;
    const char *wait_on_label;
    const char *wait_off_label;
    const char *shop_greeting;
    const char *shop_buy;
    const char *shop_sell;
    const char *shop_leave;
    const char *shop_buy_select;
    const char *shop_sell_select;
    const char *owned_label;
    const char *equipped_label;
    const char *level_label;
    const char *inn_greeting_1;
    const char *inn_greeting_2;
    const char *inn_accept;
    const char *inn_cancel;
    const char *slot_labels[5];
    const char *stat_labels[4];
} Md08TermsSpec;
static const Md08TermsSpec md08_terms = {
    "G", "Status", "Normal", "New Game", "Continue", "Shut Down",
    "Save to which file?", "Load which file?", "File", "Yes", "No",
    "Row", "Formation", "Wait ON", "Wait OFF",
    "Welcome!", "Buy", "Sell", "Leave",
    "What will you be buying?", "What will you be selling?",
    "Owned", "Equipped", "Level",
    "Rest for", "for one night?", "Stay", "Leave",
    { "Weapon", "Shield", "Armor", "Helmet", "Accessory" },
    { "ATK", "DEF", "INT", "AGI" }
};

typedef struct { u8 x; u8 y; u8 w; u8 h; } Md08UiBox;
typedef struct {
    u8 bg_tiled;
    Md08UiBox root_cmd_box;
    Md08UiBox root_gold_box;
    Md08UiBox root_party_box;
    u8 root_cmd_row_step;
    u8 root_face_x;
    u8 root_face_back_x;
    u8 root_text_x;
    Md08UiBox item_desc_box;
    Md08UiBox item_list_box;
    u8 item_cols;
    u8 item_rows_per_page;
    Md08UiBox skill_header_box;
    Md08UiBox skill_list_box;
    u8 skill_rows_per_page;
    Md08UiBox equip_desc_box;
    Md08UiBox equip_stats_box;
    Md08UiBox equip_slots_box;
    Md08UiBox equip_pick_box;
    Md08UiBox status_left_box;
    Md08UiBox status_gold_box;
    Md08UiBox status_top_box;
    Md08UiBox status_stats_box;
    Md08UiBox status_equip_box;
    Md08UiBox save_header_box;
    u8 save_slot_h;
    u8 save_face_x;
    u8 save_face_step;
    Md08UiBox shop_header_box;
    Md08UiBox shop_cmd_box;
    Md08UiBox shop_gold_box;
    Md08UiBox shop_desc_box;
    Md08UiBox shop_list_box;
    Md08UiBox shop_party_box;
    Md08UiBox shop_owned_box;
    Md08UiBox shop_buy_gold_box;
    Md08UiBox shop_msg_box;
    Md08UiBox inn_msg_box;
    Md08UiBox inn_choice_box;
    Md08UiBox title_cmd_box;
    Md08UiBox gameover_box;
    Md08UiBox dialog_box;
} Md08UiLayoutConfig;
static const Md08UiLayoutConfig md08_ui_layout = {
    0, { 0, 0, 12, 22 }, { 0, 22, 12, 6 }, { 12, 0, 28, 28 }, 2, 14, 15, 21,
    { 0, 0, 40, 4 }, { 0, 4, 40, 24 }, 2, 10,
    { 0, 0, 40, 4 }, { 0, 4, 40, 24 }, 10,
    { 0, 0, 40, 4 }, { 0, 4, 15, 12 }, { 15, 4, 25, 12 }, { 0, 16, 40, 12 },
    { 0, 0, 15, 22 }, { 0, 22, 15, 6 }, { 15, 0, 25, 9 }, { 15, 9, 25, 8 }, { 15, 17, 25, 11 },
    { 0, 0, 40, 3 }, 8, 14, 6,
    { 0, 0, 40, 4 }, { 0, 4, 16, 16 }, { 16, 4, 24, 16 },
    { 0, 0, 40, 3 }, { 0, 3, 24, 17 }, { 24, 3, 16, 7 }, { 24, 10, 16, 6 }, { 24, 16, 16, 4 }, { 0, 20, 40, 8 },
    { 0, 0, 40, 8 }, { 0, 8, 16, 10 },
    { 12, 17, 16, 9 }, { 8, 10, 24, 7 }, { 0, 19, 40, 9 }
};

static const u16 md08_menu_system_pal[16] = { 0 };
#define MD08_FACE_COUNT 0u
#define MD08_FACE_TILES_PER_PORTRAIT 36u
static const u16 md08_face_pal[16] = { 0 };
typedef struct {
    const char *face_name;
    u8 face_index;
    u8 slot;
} Md08FaceLookupDef;
static const Md08FaceLookupDef md08_face_lookup[1] = { { "", 0u, 0xFFu } };
static const u32 md08_face_tiles[1][36][8] = { { { 0 } } };
#define MD08_SHOP_THUMB_COUNT 0u
#define MD08_SHOP_THUMB_TILES 12u
static const u32 md08_shop_thumb_tiles[1][12][8] = { { { 0 } } };
#define MD08_HAS_TITLE_GFX 0
#define MD08_TITLE_TILE_COUNT 0
#define MD08_FONT_ASCII_TILE_COUNT 96
static const u32 md08_font_ascii_tiles[96][8] = { { 0 } };
#define MD08_FONT_EXT_TILE_COUNT 24
static const u32 md08_font_ext_tiles[24][8] = { { 0 } };
#define MD08_SKILL_DESC_COUNT 1
static const char * const md08_skill_descs[1] = { "Test skill description" };
#define MD08_PICTURE_COUNT 0
#define MD08_PICTURE_TILE_COUNT 0
typedef struct {
    const char *name;
    u16 width_px;
    u16 height_px;
    u16 first_chunk;
    u8 chunk_count;
} Md08PictureAssetDef;
typedef struct {
    s16 x_px;
    s16 y_px;
    u8 width_tiles;
    u8 height_tiles;
    u16 tile_offset;
} Md08PictureChunkDef;
static const Md08PictureAssetDef md08_picture_assets[1] = { { "", 0, 0, 0, 0 } };
static const Md08PictureChunkDef md08_picture_chunks[1] = { { 0, 0, 1, 1, 0 } };
static const u32 md08_picture_tiles[1][8] = { { 0 } };

#endif
