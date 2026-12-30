#ifndef MD07_BATTLE_FSM_H
#define MD07_BATTLE_FSM_H

#include <genesis.h>
#if defined(MD08_BATTLE_FSM_TEST_DB)
#include "../tests/md05_fsm_fixture.h"
#else
#include "../build/md06_assets.h"
#endif
#include "../build/md07_inventory.h"

#define MD05_MAX_BATTLE_TARGETS \
    ((MD05_MAX_PARTY > MD05_MAX_ENEMIES) ? MD05_MAX_PARTY : MD05_MAX_ENEMIES)

typedef enum {
    BATTLE_INIT = 0,
    BATTLE_ATB_TICK = 1,
    BATTLE_PLAYER_MENU = 2,
    BATTLE_TARGET_SELECT = 3,
    BATTLE_EXECUTE_ACTION = 4,
    BATTLE_TURN_TICK = 5,
    BATTLE_VICTORY = 6,
    BATTLE_DEFEAT = 7,
    BATTLE_EXIT = 8,
    BATTLE_SKILL_SELECT = 9,
    BATTLE_ITEM_SELECT = 10,
    BATTLE_GLOBAL_MENU = 11
} BattleFsmState;

typedef enum {
    ACT_ATTACK = 0,
    ACT_SKILL = 1,
    ACT_ITEM = 2,
    ACT_DEFEND = 3
} BattleActionKind;

typedef enum {
    SKILL_SCOPE_ONE_ENEMY = 0,
    SKILL_SCOPE_ALL_ENEMIES = 1,
    SKILL_SCOPE_SELF = 2,
    SKILL_SCOPE_ONE_ALLY = 3,
    SKILL_SCOPE_ALL_ALLIES = 4
} BattleSkillScope;

typedef enum {
    BSFX_NONE = 0,
    BSFX_CURSOR = 1,
    BSFX_CONFIRM = 2,
    BSFX_CANCEL = 3,
    BSFX_ATTACK = 4,
    BSFX_SKILL = 5,
    BSFX_HEAL = 6,
    BSFX_ERROR = 7,
    BSFX_VICTORY = 8
} BattleSfxEvent;

typedef struct {
    u8 active;
    u8 is_enemy;
    u16 spec_index;
    u8 asset_index;
    const char *name;
    s16 hp;
    u16 max_hp;
    s16 mp;
    u16 max_mp;
    u16 atk;
    u16 def;
    u16 spi;
    u16 agi;
    u8 hit_rate;
    u8 crit_rate;
    u8 super_guard;
    u8 defending;
    u8 dead;
    u8 poison_turns;
    u16 atb_gauge;
} BattlerSlot;

typedef struct {
    BattleFsmState state;
    u8 troop_index;
    u8 active_slot;
    u8 menu_cursor; // 0=Attack, 1=Skill, 2=Item, 3=Defend
    u8 target_cursor;
    u8 skill_cursor;
    u8 item_cursor;
    BattleActionKind chosen_action;
    u16 chosen_skill_idx;
    u8 chosen_item_idx;
    u16 timer_frames;
    u32 rng_state;
    u32 total_exp;
    u32 total_gold;
    u8 ui_dirty;
    u8 pending_sfx;
    u8 wait_mode; /* 1 = Wait ON (ATB pauses in menus), 0 = Active (ATB ticks in menus) */
    u8 global_cursor; /* 0=Fight, 1=Auto, 2=Escape */
    u8 auto_battle;
    u8 can_escape;
    u8 escaped;
    u8 actor_cmd_count;
    u16 actor_cmd_ids[6]; /* Original LDB BattleCommand IDs per actor/class */
    u8 actor_cmd_kinds[6]; /* Dynamic LDB BattleCommand kinds (ACT_ATTACK/SKILL/ITEM/DEFEND) */
    u8 actor_cmd_is_subskill[6]; /* 1 if BattleCommand is Type_subskill (filtered by actor_cmd_ids[i]) */
    const char *actor_cmd_labels[6]; /* Real LDB BattleCommand labels per actor/class */
    u16 active_skill_filter_id; /* 0 = Normal skills (Type_skill), >0 = BattleCommand.id (Type_subskill) */
    u8 *inv_qty_ptr;
    char log_line[36];
    BattlerSlot party[MD05_MAX_PARTY];
    BattlerSlot enemies[MD05_MAX_ENEMIES];
} BattleContext;

void battle_start_with_party(
    BattleContext *bc,
    u8 troop_index,
    const u16 *party_actor_spec_indices,
    u8 party_count,
    u32 rng_seed,
    s16 hero_hp,
    u16 hero_max_hp,
    s16 hero_mp,
    u16 hero_max_mp,
    u16 atk_bonus,
    u16 def_bonus,
    u8 *inv_qty
);
void battle_step_frame(BattleContext *bc, u16 joy, u16 prev_joy);
/* Single source of truth for whether the current battle action targets the party (by RM2K3 scope, not is_heal). */
u8 battle_fsm_action_targets_party(const BattleContext *bc);
/* Filtered skill list for active actor and active_skill_filter_id (0=Normal, >0=SubSkill BattleCommand ID). */
u8 battle_fsm_filtered_skill_count(const BattleContext *bc);
u16 battle_fsm_filtered_skill_at(const BattleContext *bc, u8 pos);
u16 battle_calc_attack_damage(const BattlerSlot *atk, const BattlerSlot *def, u32 *rng, u8 *out_crit);
u16 battle_calc_skill_amount(const BattlerSlot *caster, const BattlerSlot *target, const Md05SkillSpec *sk, u32 *rng);

#endif
