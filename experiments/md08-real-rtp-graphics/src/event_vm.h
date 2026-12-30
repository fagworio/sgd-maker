#ifndef MD04_EVENT_VM_H
#define MD04_EVENT_VM_H

#include <genesis.h>
#if !defined(MD08_TEST_MD06_ASSETS_H)
#include "../build/md06_assets.h"
#endif

typedef enum {
    VM_STATE_IDLE = 0,
    VM_STATE_RUNNING = 1,
    VM_STATE_WAIT_FRAMES = 2,
    VM_STATE_WAIT_DIALOG = 3,
    VM_STATE_WAIT_CHOICE = 4,
    VM_STATE_MAP_TRANSFER = 5,
    VM_STATE_OPEN_SAVE_MENU = 6,
    VM_STATE_OPEN_LOAD_MENU = 7,
    VM_STATE_WAIT_MENU = 8,
    VM_STATE_WAIT_INPUT_NUMBER = 9,
    VM_STATE_WAIT_KEY_INPUT = 10
} EventVmState;

#define MD04_MAX_PICTURES 4u

typedef struct {
    u8 active;
    u8 pic_id;
    u16 str_id;
    s16 x;
    s16 y;
} Md04PictureSlot;

#define MAX_ACTIVE_NPCS MD04_MAX_ACTIVE_NPCS
#define DIALOG_MAX_LINES 3
#define DIALOG_MAX_COLS  34

typedef struct {
    u16 event_index;
    s16 active_page_index; // -1 if no page matches preconditions
} NpcRuntimeSlot;

typedef struct {
    EventVmState state;
    u16 active_page_index;
    u16 pc;
    u16 wait_frames_rem;

    // Dialog / Choice non-blocking state
    const char *dialog_text;
    u16 dialog_offset;
    u8 dialog_needs_redraw;
    u8 choice_count;
    u8 choice_cancel_mode;
    u8 choice_cursor;
    u16 choice_str_ids[MD04_MAX_CHOICES_PER_PROMPT];
    u16 choice_targets[MD04_MAX_CHOICES_PER_PROMPT];

    // Map transfer deferred payload (applied cleanly outside opcode loop)
    u8 pending_map_index;
    u16 pending_spawn_x;
    u16 pending_spawn_y;
    u8 pending_dir;

    // Extended RM2K3 event state (strict bytecode support)
    u16 face_str_id;
    u8 face_index;
    u8 face_position;
    u8 face_flipped;
    u8 input_number_digits;
    u16 input_number_var_id;
    s32 input_number_value;
    u8 tint_r;
    u8 tint_g;
    u8 tint_b;
    u8 tint_sat;
    u8 tint_dirty;
    u8 active_picture_id;
    u16 picture_str_id;
    s16 picture_x;
    s16 picture_y;
    Md04PictureSlot pictures[MD04_MAX_PICTURES];
    u16 key_input_var_id;
    u16 last_move_event_target;
    u8 last_move_event_steps;
    u8 menu_allowed;
    u16 last_common_event_id;

    // Pending party/shop/menu side effects drained by explore_scene
    s32 pending_gold_delta;
    u8 pending_item_op_count;
    u16 pending_item_ids[16];
    s16 pending_item_deltas[16];
    u8 pending_full_heal;
    u8 pending_shop_count;
    u16 pending_shop_goods[16];
    u8 pending_inn_active;
    u16 pending_inn_price;
    u8 pending_battle_active;
    u16 pending_battle_troop_id;
    u8 pending_open_main_menu;

    // RM2K3 Switches & Variables in Mega Drive Work RAM
    u8 switches[MD04_MAX_SWITCHES / 8];
    s32 variables[MD04_MAX_VARIABLES];

    // Active map NPCs (descending RM2K3 page resolution)
    u8 active_npc_count;
    NpcRuntimeSlot npcs[MAX_ACTIVE_NPCS];
    u8 erased_map_index;
    u32 erased_npc_mask;
    u8 state_dirty;
} EventVm;

void vm_init(EventVm *vm);
u8 vm_get_switch(const EventVm *vm, u16 switch_id_1based);
void vm_set_switch(EventVm *vm, u16 switch_id_1based, u8 on);
s32 vm_get_variable(const EventVm *vm, u16 var_id_1based);
void vm_set_variable(EventVm *vm, u16 var_id_1based, s32 val);

void vm_refresh_map_npcs(EventVm *vm, u8 map_index);
u8 vm_npc_blocks_tile(const EventVm *vm, u16 tx, u16 ty);
s16 vm_find_triggered_event(const EventVm *vm, u16 tx, u16 ty, u8 trigger_type);
void vm_start_page(EventVm *vm, u16 page_index);
void vm_resume_after_menu(EventVm *vm);
u16 vm_apply_bgr9_tint(u16 bgr9, u8 tint_r, u8 tint_g, u8 tint_b);

// Executes at most 1 non-blocking cooperative tick per frame.
void vm_step_frame(EventVm *vm, u16 joy_pressed, u16 joy_prev);

#endif
