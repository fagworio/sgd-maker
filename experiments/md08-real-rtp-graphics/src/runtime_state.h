#ifndef MD08_RUNTIME_STATE_H
#define MD08_RUNTIME_STATE_H

#include <genesis.h>
#include "../build/md07_inventory.h"
#if !defined(MD08_RUNTIME_HOST_TEST)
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

/* Compiler <-> Runtime ABI version (P2). */
#define MD08_RUNTIME_ABI_VERSION 1u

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
/* SGDK reserves VDP tables (BG_A/BG_B/WINDOW/SAT/HScroll = 16 KiB = 512 tiles)
 * and system font (FONT_LEN = 96 tiles) at the top of VRAM. */
#define MD_VRAM_RESERVED_VDP_TABLES_TILES 512u
#define MD_VRAM_FONT_TILES 96u
#define MD_VRAM_USER_TILE_LIMIT (MD_VRAM_MAX_TILES - MD_VRAM_RESERVED_VDP_TABLES_TILES - MD_VRAM_FONT_TILES)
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

#define MENU_WINDOW_TOP_TILE 12
#define MENU_WINDOW_TOP_PX   (MENU_WINDOW_TOP_TILE * 8)

typedef enum {
    SCENE_EXPLORE = 0,
    SCENE_BATTLE = 1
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
    MENU_EQUIP_PICK = 8
} MenuPage;

typedef struct {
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
    u8 equipped_weapon_idx; /* legacy mirror of equipped_slots[EQUIP_SLOT_WEAPON] for SRAM v1 ABI */
    u8 equipped_shield_idx; /* legacy mirror of equipped_slots[EQUIP_SLOT_SHIELD] for SRAM v1 ABI */
    u8 equipped_slots[MD07_EQUIP_SLOT_COUNT]; /* 0=Weapon, 1=Shield, 2=Armor, 3=Helmet, 4=Accessory */
    u8 inv_qty[MD07_MAX_INV_SLOTS];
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
    u8 dirty;
    u8 event_menu_active;
    char msg[34];
} MenuState;

typedef struct {
    u8 current_bgm;
    u8 victory_bgm_started;
} AudioState;

typedef struct {
    u16 vram_tiles_used;
    u16 vram_tiles_peak;
    /* Active-display / VBlank DMA transfers per frame. */
    u16 dma_bytes_this_frame;
    u16 dma_bytes_peak_frame;
    /* Scene-load DMA transfers while display is blanked (VDP_setEnable(FALSE)). */
    u32 dma_bytes_load_scene;
    u16 dma_bytes_load_peak_chunk;
    u8 sprites_this_frame;
    u8 sprites_peak_frame;
    u8 vram_budget_exceeded;
    u8 dma_budget_exceeded;
    u8 vram_load_aborted_count;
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
    u16 battle_hero_vram_tile[MD05_MAX_PARTY];
    u16 battle_enemy_vram_tile;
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
} RuntimeState;

/* Pure party & database-driven menu domain helpers (host-testable, zero VDP dependency). */
void runtime_party_init(PartyRuntime *party, const Md05ActorSpec *lead_actor);
u8 runtime_item_kind_to_equip_slot(u8 kind);
const char *runtime_equip_slot_label(u8 slot);
u16 runtime_party_atk_bonus(const PartyRuntime *party);
u16 runtime_party_def_bonus(const PartyRuntime *party);
u16 runtime_party_spi_bonus(const PartyRuntime *party);
u16 runtime_party_agi_bonus(const PartyRuntime *party);
u32 runtime_party_next_level_exp(const PartyRuntime *party);
u8 runtime_party_collect_inventory_items(const PartyRuntime *party, u8 *out_indices, u8 max_out);
u8 runtime_party_collect_slot_items(const PartyRuntime *party, u8 slot, u8 *out_indices, u8 max_out);
void runtime_party_preview_equip_delta(
    const PartyRuntime *party,
    u8 slot,
    u8 candidate_item_idx,
    s16 *d_atk,
    s16 *d_def,
    s16 *d_spi,
    s16 *d_agi
);
u8 runtime_party_use_item(PartyRuntime *party, u8 item_idx, char *out_msg);
u8 runtime_party_equip_in_slot(PartyRuntime *party, u8 slot, u8 item_idx, char *out_msg);
u8 runtime_party_cast_field_skill(PartyRuntime *party, const Md05SkillSpec *sk, char *out_msg);
void runtime_party_commit_battle_rewards(PartyRuntime *party, const BattleContext *battle);

/* Central runtime state initialization. */
void runtime_explore_init(ExploreState *explore, u16 start_x, u16 start_y);
void runtime_menu_init(MenuState *menu);
void runtime_state_init(RuntimeState *rt);

#endif
