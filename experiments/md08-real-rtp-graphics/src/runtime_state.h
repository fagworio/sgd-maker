#ifndef MD08_RUNTIME_STATE_H
#define MD08_RUNTIME_STATE_H

#include <genesis.h>
#include "../build/md07_inventory.h"
#if !defined(MD08_RUNTIME_HOST_TEST) && !defined(MD08_TEST_MD06_ASSETS_H)
#include "../build/md06_assets.h"
#include "event_vm.h"
#include "battle_fsm.h"
#else
#include "event_vm.h"
#include "battle_fsm.h"
#ifndef MD08_EVENT_SPRITE_STORAGE_SLOT_COUNT
#define MD08_EVENT_SPRITE_STORAGE_SLOT_COUNT 2
#endif
#ifndef MD08_START_LOGICAL_X
#define MD08_START_LOGICAL_X 10
#endif
#ifndef MD08_START_LOGICAL_Y
#define MD08_START_LOGICAL_Y 6
#endif
#endif

/* Compiler <-> Runtime ABI version (P2.17). */
#define MD08_RUNTIME_ABI_VERSION 3u

/* Mega Drive VDP / gameplay physical constants. */
#define MD_VIEW_W_PX 320
#define MD_VIEW_H_PX 224
#define MD_METATILE_PX 16
#define MD_MOVE_SPEED_PX 2
#define MD_BATTLE_FIELD_H_PX 144
#define MD_BATTLE_HERO_W_PX 48
#define MD_BATTLE_HERO_H_PX 48

/* Mega Drive hardware budgets enforced at runtime. */
#define MD_VRAM_TILE_BYTES 32u
#define MD_VRAM_MAX_BYTES 65536u
#define MD_VRAM_MAX_TILES (MD_VRAM_MAX_BYTES / MD_VRAM_TILE_BYTES)
#define MD_VRAM_RESERVED_VDP_TABLES_TILES 512u
#define MD_VRAM_FONT_TILES 96u
#define MD_VRAM_USER_TILE_LIMIT (MD_VRAM_MAX_TILES - MD_VRAM_RESERVED_VDP_TABLES_TILES - MD_VRAM_FONT_TILES)
/* Default BG_B name table starts at 0xC000; packed tile data must end before it. */
#define MD_VRAM_BATTLE_TILE_DATA_LIMIT (0xC000u / MD_VRAM_TILE_BYTES)
#define MD_CRAM_PALETTE_BYTES 32u
#define MD_SAT_ENTRY_BYTES 8u
#define MD_DMA_MAX_BYTES_PER_FRAME 7680u
#define MD_ASSET_DMA_TILES_PER_FRAME 220u
#define MD_MAX_HARDWARE_SPRITES 80u
#define MD_CRAM_BANK_COUNT 4u

/* Collision bitmask matching compiler output (md-map). */
#define PASS_DOWN  0x01u
#define PASS_LEFT  0x02u
#define PASS_RIGHT 0x04u
#define PASS_UP    0x08u

#define MENU_WINDOW_TOP_TILE 0
#define MENU_WINDOW_TOP_PX   (MENU_WINDOW_TOP_TILE * 8)

/* Runtime inventory capacity covering full RM2K3 LDB item catalogs (up to 96 items). */
#define MD08_MAX_RUNTIME_INV 96u
#define MD08_MEMBER_STATUS_POISON 0x01u
#define MD08_MEMBER_STATUS_KO     0x02u

typedef enum {
    SCENE_EXPLORE = 0,
    SCENE_BATTLE = 1,
    SCENE_TITLE = 2,
    SCENE_GAMEOVER = 3
} AdvScene;

typedef enum {
    MENU_NONE = 0,
    MENU_ROOT = 1,
    MENU_ITEM = 2,
    MENU_EQUIP = 3,
    MENU_SKILL = 4,
    MENU_SAVE = 5,
    MENU_LOAD = 6,
    MENU_STATUS = 7,
    MENU_EQUIP_PICK = 8,
    MENU_PICK_ACTOR = 9,
    MENU_ITEM_TARGET = 10,
    MENU_SKILL_TARGET = 11,
    MENU_ORDER = 12,
    MENU_SHOP = 13,
    MENU_SHOP_BUY = 14,
    MENU_SHOP_SELL = 15,
    MENU_INN = 16,
    MENU_ENTER_NAME = 17
} MenuPage;

typedef struct {
    u16 actor_spec_index;
    u16 class_id;
    u8 face_slot;
    u8 row;          /* 0 = Front, 1 = Back */
    u8 status_flags; /* bit 0 = Poison, bit 1 = KO */
    s16 hp;
    u16 max_hp;
    s16 mp;
    u16 max_mp;
    u16 atk_base;
    u16 def_base;
    u16 spi_base;
    u16 agi_base;
    u16 level;
    u32 exp;
    u8 equipped_slots[MD07_EQUIP_SLOT_COUNT]; /* indices into md08_ldb_items[], 0xFF = none */
} PartyMemberRuntime;

typedef struct {
    u8 member_count; /* 1..MD05_MAX_PARTY */
    PartyMemberRuntime members[MD05_MAX_PARTY];
    u8 wait_mode;    /* 0 = Active ATB, 1 = Wait ATB */
    /* Lead actor mirrors preserved for compatibility with existing HUD/tests. */
    s16 hp;
    u16 max_hp;
    s16 mp;
    u16 max_mp;
    u16 atk_base;
    u16 def_base;
    u16 spi_base;
    u16 agi_base;
    u16 level;
    u32 exp;
    u32 gold;
    u8 equipped_weapon_idx;
    u8 equipped_shield_idx;
    u8 equipped_slots[MD07_EQUIP_SLOT_COUNT];
    u8 inv_qty[MD08_MAX_RUNTIME_INV];
    u16 save_seq;
} PartyRuntime;

typedef struct {
    u8 map_index;
    u16 logical_x;
    u16 logical_y;
    s16 pixel_x;
    s16 pixel_y;
    s16 cam_x;
    s16 cam_y;
    s8 facing_dx;
    s8 facing_dy;
    u8 facing_dir;
    u8 walk_tick;
    u8 moving;
    s8 dir_x;
    s8 dir_y;
    u8 move_px_rem;
    u8 dialog_open;
} ExploreState;

typedef struct {
    MenuPage page;
    u8 cursor;
    u8 scroll;
    u8 equip_slot;
    u8 selected_member;   /* 0..party.member_count-1 */
    u8 pending_cmd_kind;  /* MD_MENU_CMD_* when in MENU_PICK_ACTOR */
    u8 pending_item_idx;  /* item index when in MENU_ITEM_TARGET */
    u16 pending_skill_id; /* skill index when in MENU_SKILL_TARGET */
    u8 order_first_slot;  /* 0xFF = none selected yet in MENU_ORDER */
    u16 inn_price;
    u8 shop_goods[12];
    u8 shop_goods_count;
    u8 dirty;
    u8 event_menu_active;
    char msg[36];
} MenuState;

typedef struct {
    u8 current_bgm;
    u8 victory_bgm_started;
} AudioState;

typedef struct {
    u16 vram_tiles_used;
    u16 vram_tiles_peak;
    u16 dma_bytes_this_frame;
    u16 dma_bytes_peak_frame;
    u32 dma_bytes_load_scene;
    u16 dma_bytes_load_peak_chunk;
    u8 sprites_this_frame;
    u8 sprites_peak_frame;
    u8 vram_budget_exceeded;
    u8 dma_budget_exceeded;
    u8 vram_load_aborted_count;
    u16 md09_atlas_load_count;
    u8 md09_atlas_load_failed;
    u8 md09_sprite_budget_exceeded;
    u8 md09_last_error; /* 0=none, 1=metadata, 2=transform, 3=atlas_vram, 4=sat, 5=scanline */
} ResourceTelemetry;

typedef struct {
    u16 hero_vram_tile;
    u16 map_c_anim_vram_tile;
    u8 map_c_anim_frame;
    u8 map_c_anim_tick;
    u8 map_water_anim_frame;
    u16 event_sprite_vram_tile;
    u16 event_tile_vram_tile;
    u8 last_event_graphic_asset[MD08_EVENT_SPRITE_STORAGE_SLOT_COUNT];
    u8 last_event_graphic_frame[MD08_EVENT_SPRITE_STORAGE_SLOT_COUNT];
    u16 ui_vram_tile;
    u16 system2_vram_tile;
    u16 font_ext_vram_tile;
    u16 picture_vram_tile;
    u16 picture_vram_capacity;
    u16 loaded_picture_asset[2];
    u16 loaded_picture_vram_off[2];
    u16 face_vram_tile;
    u8 face_vram_capacity;
    u8 loaded_face_rom_slot[4];
    u8 face_pal_active;
    u16 title_vram_tile;
    u16 battle_hero_vram_tile[MD05_MAX_PARTY];
    u16 battle_enemy_vram_tile;
    u16 battle_enemy_asset_vram_tile[32];
    u16 battle_composite_vram_tile;
    u16 battle_face_vram_tile;
    u8 loaded_battle_face_actor;
    u16 md09_animation_vram_tile;
    u16 md09_animation_vram_capacity;
    u16 md09_rendered_animation_id;
    u16 md09_rendered_frame_offset;
    u16 md09_playing_animation_id;
    u16 md09_animation_elapsed_tick;
    u16 md09_timing_dispatched_tick;
    u8 md09_screen_flash_active;
    u8 md09_screen_flash_age;
    u8 md09_screen_flash_pal_mask;
    s16 md09_screen_flash_red;
    s16 md09_screen_flash_green;
    s16 md09_screen_flash_blue;
    s16 md09_screen_flash_power;
    u8 md09_screen_shake_ticks_left;
    s16 md09_screen_shake_position;
    u8 md09_frame_rendered;
    u8 md09_animation_finished;
    u8 md09_vblank_tick;
    u8 last_hero_frame;
    u8 last_battle_pose[MD05_MAX_PARTY];
    ResourceTelemetry telemetry;
} VdpResourceState;

typedef struct {
    AdvScene scene;
    PartyRuntime party;
    ExploreState explore;
    MenuState menu;
    AudioState audio;
    VdpResourceState resources;
    EventVm vm;
    BattleContext battle;
    u16 prev_joy;
    u8 title_cursor;
} RuntimeState;

/* Pure party & database-driven menu domain helpers (host-testable, zero VDP dependency). */
void runtime_party_sync_lead(PartyRuntime *party);
u8 runtime_party_add_item_by_id(PartyRuntime *party, u16 ldb_item_id, s16 delta);
void runtime_party_full_heal(PartyRuntime *party);
const Md08ActorDbEntry *runtime_actor_db_for(const PartyMemberRuntime *m);
u8 runtime_member_has_two_weapon(const PartyMemberRuntime *m);
void runtime_party_init(PartyRuntime *party, const Md05ActorSpec *lead_actor);
void runtime_party_init_from_ldb(PartyRuntime *party);
u8 runtime_item_kind_to_equip_slot(u8 kind);
const char *runtime_equip_slot_label(u8 slot);
u8 runtime_member_can_equip_item(const PartyMemberRuntime *m, u8 item_idx);
u16 runtime_member_atk_bonus(const PartyMemberRuntime *m);
u16 runtime_member_def_bonus(const PartyMemberRuntime *m);
u16 runtime_member_spi_bonus(const PartyMemberRuntime *m);
u16 runtime_member_agi_bonus(const PartyMemberRuntime *m);
u16 runtime_party_atk_bonus(const PartyRuntime *party);
u16 runtime_party_def_bonus(const PartyRuntime *party);
u16 runtime_party_spi_bonus(const PartyRuntime *party);
u16 runtime_party_agi_bonus(const PartyRuntime *party);
u32 runtime_member_next_level_exp(const PartyMemberRuntime *m);
u32 runtime_party_next_level_exp(const PartyRuntime *party);
u8 runtime_party_collect_inventory_items(const PartyRuntime *party, u8 *out_indices, u8 max_out);
u8 runtime_party_collect_member_slot_items(const PartyRuntime *party, u8 member_slot, u8 slot, u8 *out_indices, u8 max_out);
u8 runtime_party_collect_slot_items(const PartyRuntime *party, u8 slot, u8 *out_indices, u8 max_out);
void runtime_party_preview_member_equip_delta(
    const PartyRuntime *party,
    u8 member_slot,
    u8 slot,
    u8 candidate_item_idx,
    s16 *d_atk,
    s16 *d_def,
    s16 *d_spi,
    s16 *d_agi
);
void runtime_party_preview_equip_delta(
    const PartyRuntime *party,
    u8 slot,
    u8 candidate_item_idx,
    s16 *d_atk,
    s16 *d_def,
    s16 *d_spi,
    s16 *d_agi
);
u8 runtime_party_use_item_on(PartyRuntime *party, u8 item_idx, u8 member_slot, char *out_msg);
u8 runtime_party_use_item(PartyRuntime *party, u8 item_idx, char *out_msg);
u8 runtime_party_equip_member_slot(PartyRuntime *party, u8 member_slot, u8 slot, u8 item_idx, char *out_msg);
u8 runtime_party_equip_in_slot(PartyRuntime *party, u8 slot, u8 item_idx, char *out_msg);
u8 runtime_party_cast_field_skill_on(PartyRuntime *party, u8 caster_slot, const Md05SkillSpec *sk, u8 target_slot, char *out_msg);
u8 runtime_party_cast_field_skill(PartyRuntime *party, const Md05SkillSpec *sk, char *out_msg);
void runtime_party_toggle_row(PartyRuntime *party, u8 member_slot);
u8 runtime_party_swap_order(PartyRuntime *party, u8 slot_a, u8 slot_b);
u8 runtime_shop_buy(PartyRuntime *party, u8 item_idx, char *out_msg);
u8 runtime_shop_sell(PartyRuntime *party, u8 item_idx, char *out_msg);
u8 runtime_party_count_equipped_item(const PartyRuntime *party, u8 item_idx);
s8 runtime_member_shop_equip_compare(const PartyRuntime *party, u8 member_slot, u8 item_idx);
u8 runtime_inn_rest(PartyRuntime *party, u16 price, char *out_msg);
void runtime_party_commit_battle_rewards(PartyRuntime *party, const BattleContext *battle);

/* Central runtime state initialization. */
void runtime_explore_init(ExploreState *explore, u16 start_x, u16 start_y);
void runtime_menu_init(MenuState *menu);
void runtime_state_init(RuntimeState *rt);

#endif
