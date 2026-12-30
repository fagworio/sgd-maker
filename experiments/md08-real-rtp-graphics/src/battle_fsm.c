#include "battle_fsm.h"
#include <string.h>

static u32 next_rng(u32 *state) {
    u32 x = *state;
    if (x == 0) x = 0x12345678u;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    return x;
}

static u16 eff_atk(const BattlerSlot *b) {
    return b->atk;
}

static u16 eff_def(const BattlerSlot *b) {
    u16 d = b->def;
    if (b->poison_turns > 0) {
        d = (d > 1) ? (d / 2) : 1;
    }
    return d;
}

static u16 eff_agi(const BattlerSlot *b) {
    return b->agi;
}

u16 battle_calc_attack_damage(const BattlerSlot *atk, const BattlerSlot *def, u32 *rng, u8 *out_crit) {
    s32 base = (s32)(eff_atk(atk) / 2) - (s32)(eff_def(def) / 4);
    if (base < 1) base = 1;

    s32 delta = (base * 10) / 100;
    if (delta > 0) {
        u32 span = (u32)(delta * 2 + 1);
        s32 offset = (s32)(next_rng(rng) % span) - delta;
        base += offset;
        if (base < 1) base = 1;
    }

    u8 crit = 0;
    if ((next_rng(rng) % 100) < atk->crit_rate) {
        base *= 3;
        crit = 1;
    }
    if (out_crit) *out_crit = crit;

    if (def->defending) {
        base = def->super_guard ? (base / 4) : (base / 2);
        if (base < 1) base = 1;
    }
    return (u16)base;
}

u16 battle_calc_skill_amount(const BattlerSlot *caster, const BattlerSlot *target, const Md05SkillSpec *sk, u32 *rng) {
    s32 base;
    if (sk->is_heal) {
        base = (s32)sk->power + ((s32)caster->spi * (s32)sk->magical_rate) / 40;
    } else {
        s32 atk_term = ((s32)eff_atk(caster) * (s32)sk->physical_rate) / 20;
        s32 mag_term = ((s32)caster->spi * (s32)sk->magical_rate) / 40;
        s32 def_term = ((s32)eff_def(target) * (s32)sk->physical_rate) / 40
                     + ((s32)target->spi * (s32)sk->magical_rate) / 80;
        base = (s32)sk->power + atk_term + mag_term - def_term;
    }
    if (base < 1) base = 1;

    if (sk->variance > 0) {
        s32 delta = (base * (s32)(sk->variance * 5)) / 100;
        if (delta > 0) {
            u32 span = (u32)(delta * 2 + 1);
            s32 offset = (s32)(next_rng(rng) % span) - delta;
            base += offset;
            if (base < 1) base = 1;
        }
    }
    if (!sk->is_heal && target->defending) {
        base = target->super_guard ? (base / 4) : (base / 2);
        if (base < 1) base = 1;
    }
    return (u16)base;
}

u8 battle_fsm_filtered_skill_count(const BattleContext *bc) {
    if (!bc || bc->active_slot >= MD05_MAX_PARTY || !bc->party[bc->active_slot].active) return 0;
    u16 spec_idx = bc->party[bc->active_slot].spec_index;
    if (spec_idx >= MD05_ACTOR_COUNT) return 0;
    const Md05ActorSpec *a = &md05_actors[spec_idx];
    u8 count = 0;
    for (u8 i = 0; i < a->skill_count && i < MD05_MAX_ACTOR_SKILLS; i++) {
        u16 sk_idx = a->skill_indices[i];
        if (sk_idx < MD05_SKILL_COUNT && md05_skills[sk_idx].command_id == bc->active_skill_filter_id) {
            count++;
        }
    }
    return count;
}

u16 battle_fsm_filtered_skill_at(const BattleContext *bc, u8 pos) {
    if (!bc || bc->active_slot >= MD05_MAX_PARTY || !bc->party[bc->active_slot].active) return 0xFFFFu;
    u16 spec_idx = bc->party[bc->active_slot].spec_index;
    if (spec_idx >= MD05_ACTOR_COUNT) return 0xFFFFu;
    const Md05ActorSpec *a = &md05_actors[spec_idx];
    u8 seen = 0;
    for (u8 i = 0; i < a->skill_count && i < MD05_MAX_ACTOR_SKILLS; i++) {
        u16 sk_idx = a->skill_indices[i];
        if (sk_idx < MD05_SKILL_COUNT && md05_skills[sk_idx].command_id == bc->active_skill_filter_id) {
            if (seen == pos) return sk_idx;
            seen++;
        }
    }
    return 0xFFFFu;
}

static void load_actor_commands(BattleContext *bc, u8 party_slot) {
    if (!bc || party_slot >= MD05_MAX_PARTY || !bc->party[party_slot].active) return;
    u16 spec_idx = bc->party[party_slot].spec_index;
    if (spec_idx >= MD05_ACTOR_COUNT) return;
    const Md05ActorSpec *a = &md05_actors[spec_idx];
    u8 n = (a->cmd_count <= 6u) ? a->cmd_count : 6u;
    bc->actor_cmd_count = n;
    for (u8 c = 0; c < n; c++) {
        bc->actor_cmd_ids[c] = a->cmd_ids[c];
        bc->actor_cmd_kinds[c] = a->cmd_kinds[c];
        bc->actor_cmd_is_subskill[c] = a->cmd_is_subskill[c];
        bc->actor_cmd_labels[c] = a->cmd_labels[c];
    }
}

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
) {
    memset(bc, 0, sizeof(BattleContext));
    bc->state = BATTLE_INIT;
    bc->troop_index = (troop_index < MD05_TROOP_COUNT) ? troop_index : 0;
    bc->rng_state = rng_seed ? rng_seed : 0xCAFEBABEu;
    bc->can_escape = 1;
    bc->auto_battle = 0;
    bc->escaped = 0;
    bc->global_cursor = 0;
    bc->actor_cmd_count = 4;
    bc->actor_cmd_kinds[0] = ACT_ATTACK;
    bc->actor_cmd_kinds[1] = ACT_SKILL;
    bc->actor_cmd_kinds[2] = ACT_ITEM;
    bc->actor_cmd_kinds[3] = ACT_DEFEND;
    bc->timer_frames = 30;
    bc->ui_dirty = 1;
    bc->wait_mode = 1;
    bc->inv_qty_ptr = inv_qty;

    for (u8 i = 0; i < party_count && i < MD05_MAX_PARTY; i++) {
        if (!party_actor_spec_indices) break;
        u16 actor_spec_index = party_actor_spec_indices[i];
        if (actor_spec_index >= MD05_ACTOR_COUNT) continue;
        const Md05ActorSpec *a = &md05_actors[actor_spec_index];
        BattlerSlot *s = &bc->party[i];
        s->active = 1;
        s->is_enemy = 0;
        s->spec_index = actor_spec_index;
        s->asset_index = i;
        s->name = a->name;
        if (i == 0) {
            s->max_hp = hero_max_hp ? hero_max_hp : a->max_hp;
            s->hp = (hero_hp > 0) ? hero_hp : (s16)s->max_hp;
            s->max_mp = hero_max_mp ? hero_max_mp : a->max_mp;
            s->mp = hero_mp;
            s->atk = a->atk + atk_bonus;
            s->def = a->def + def_bonus;
        } else {
            s->max_hp = a->max_hp;
            s->hp = (s16)a->max_hp;
            s->max_mp = a->max_mp;
            s->mp = (s16)a->max_mp;
            s->atk = a->atk;
            s->def = a->def;
        }
        s->spi = a->spi;
        s->agi = a->agi;
        s->hit_rate = a->hit_rate;
        s->crit_rate = a->crit_rate;
        s->super_guard = a->super_guard;
        s->atb_gauge = 0;
    }
    load_actor_commands(bc, 0);

    const Md05TroopSpec *tr = &md05_troops[bc->troop_index];
    for (u8 i = 0; i < tr->member_count && i < MD05_MAX_ENEMIES; i++) {
        u16 eidx = tr->members[i].enemy_index;
        const Md05EnemySpec *e = &md05_enemies[eidx];
        BattlerSlot *s = &bc->enemies[i];
        s->active = 1;
        s->is_enemy = 1;
        s->spec_index = eidx;
        s->name = e->name;
        s->max_hp = e->max_hp;
        s->hp = (s16)e->max_hp;
        s->max_mp = e->max_mp;
        s->mp = (s16)e->max_mp;
        s->atk = e->atk;
        s->def = e->def;
        s->spi = e->spi;
        s->agi = e->agi;
        s->hit_rate = 90;
        s->crit_rate = 5;
        s->atb_gauge = 0;
        bc->total_exp += e->exp;
        bc->total_gold += e->gold;
    }

    sprintf(bc->log_line, "%s appears!", tr->name);
}

static u8 all_enemies_dead(const BattleContext *bc) {
    for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
        if (bc->enemies[i].active && !bc->enemies[i].dead) return 0;
    }
    return 1;
}

static u8 all_party_dead(const BattleContext *bc) {
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        if (bc->party[i].active && !bc->party[i].dead) return 0;
    }
    return 1;
}

static u8 first_living_enemy(const BattleContext *bc) {
    for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
        if (bc->enemies[i].active && !bc->enemies[i].dead) return i;
    }
    return 0;
}

static u8 first_living_party(const BattleContext *bc) {
    for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
        if (bc->party[i].active && !bc->party[i].dead) return i;
    }
    return 0;
}

static u8 battle_skill_scope_targets_party(u8 scope) {
    return (u8)(scope == SKILL_SCOPE_SELF || scope == SKILL_SCOPE_ONE_ALLY
        || scope == SKILL_SCOPE_ALL_ALLIES);
}

u8 battle_fsm_action_targets_party(const BattleContext *bc) {
    if (!bc) return 0;
    if (bc->chosen_action == ACT_ITEM) return 1;
    if (bc->chosen_action == ACT_SKILL && bc->chosen_skill_idx < MD05_SKILL_COUNT) {
        return battle_skill_scope_targets_party(md05_skills[bc->chosen_skill_idx].scope);
    }
    return 0;
}

static u8 battle_skill_scope_uses_all_targets(u8 scope) {
    return (u8)(scope == SKILL_SCOPE_ALL_ENEMIES || scope == SKILL_SCOPE_ALL_ALLIES);
}

static u8 battle_skill_scope_requires_target_choice(u8 scope) {
    return (u8)(scope == SKILL_SCOPE_ONE_ENEMY || scope == SKILL_SCOPE_ONE_ALLY);
}

static u8 battle_skill_scope_first_target(const BattleContext *bc, u8 scope) {
    if (scope == SKILL_SCOPE_SELF) return bc->active_slot;
    return battle_skill_scope_targets_party(scope)
        ? first_living_party(bc)
        : first_living_enemy(bc);
}

static u8 step_living_target(const BattlerSlot *slots, u8 count, u8 cursor, s8 direction) {
    if (count == 0) return 0;
    for (u8 step = 0; step < count; step++) {
        cursor = (direction < 0)
            ? (u8)((cursor == 0) ? count - 1 : cursor - 1)
            : (u8)((cursor + 1 == count) ? 0 : cursor + 1);
        if (slots[cursor].active && !slots[cursor].dead) return cursor;
    }
    return cursor;
}

static u8 first_available_battle_item(const BattleContext *bc, u8 start, s8 direction) {
    if (!bc->inv_qty_ptr) return 0xFF;
    for (u8 step = 0; step < MD07_ITEM_COUNT; step++) {
        u8 idx = (direction < 0)
            ? (u8)((start + MD07_ITEM_COUNT - step) % MD07_ITEM_COUNT)
            : (u8)((start + step) % MD07_ITEM_COUNT);
        if (md07_items[idx].kind == ITEM_KIND_MEDICINE && bc->inv_qty_ptr[idx] > 0) return idx;
    }
    return 0xFF;
}

static u8 move_battle_item(const BattleContext *bc, u8 current, s8 direction) {
    if (current >= MD07_ITEM_COUNT) current = 0;
    for (u8 step = 1; step <= MD07_ITEM_COUNT; step++) {
        u8 idx = (direction < 0)
            ? (u8)((current + MD07_ITEM_COUNT - step) % MD07_ITEM_COUNT)
            : (u8)((current + step) % MD07_ITEM_COUNT);
        if (bc->inv_qty_ptr && md07_items[idx].kind == ITEM_KIND_MEDICINE && bc->inv_qty_ptr[idx] > 0) return idx;
    }
    return current;
}

static void apply_damage(BattlerSlot *target, u16 dmg) {
    target->hp -= (s16)dmg;
    if (target->hp <= 0) {
        target->hp = 0;
        target->dead = 1;
        target->atb_gauge = 0;
        target->poison_turns = 0;
    }
}

void battle_step_frame(BattleContext *bc, u16 joy, u16 prev_joy) {
    u16 confirm = (joy & ~prev_joy) & (BUTTON_A | BUTTON_C | BUTTON_START);
    u16 cancel = (joy & ~prev_joy) & BUTTON_B;
    u16 up = (joy & ~prev_joy) & BUTTON_UP;
    u16 down = (joy & ~prev_joy) & BUTTON_DOWN;
    u16 left = (joy & ~prev_joy) & BUTTON_LEFT;
    u16 right = (joy & ~prev_joy) & BUTTON_RIGHT;

    switch (bc->state) {
        case BATTLE_INIT:
            if (bc->timer_frames > 0) {
                bc->timer_frames--;
            } else {
                bc->global_cursor = 0;
                bc->state = BATTLE_GLOBAL_MENU;
                sprintf(bc->log_line, "Fight / Auto / Escape");
                bc->ui_dirty = 1;
            }
            break;

        case BATTLE_ATB_TICK: {
            if (bc->auto_battle && cancel) {
                bc->auto_battle = 0;
                bc->pending_sfx = BSFX_CANCEL;
                sprintf(bc->log_line, "Auto battle off");
                bc->ui_dirty = 1;
            }
            for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
                BattlerSlot *s = &bc->party[i];
                if (!s->active || s->dead) continue;
                u16 add = (eff_agi(s) + 20) * 4;
                if ((u32)s->atb_gauge + add >= MD05_ATB_MAX) {
                    s->atb_gauge = MD05_ATB_MAX;
                    s->defending = 0;
                    bc->active_slot = i;
                    bc->menu_cursor = 0;
                    if (bc->auto_battle) {
                        bc->chosen_action = ACT_ATTACK;
                        bc->target_cursor = first_living_enemy(bc);
                        bc->state = BATTLE_EXECUTE_ACTION;
                        bc->timer_frames = 0;
                    } else {
                        load_actor_commands(bc, i);
                        bc->state = BATTLE_PLAYER_MENU;
                        sprintf(bc->log_line, "%s ready! Choose cmd", s->name);
                    }
                    bc->ui_dirty = 1;
                    return;
                }
                s->atb_gauge += add;
            }
            for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
                BattlerSlot *s = &bc->enemies[i];
                if (!s->active || s->dead) continue;
                u16 add = (eff_agi(s) + 20) * 4;
                if ((u32)s->atb_gauge + add >= MD05_ATB_MAX) {
                    s->atb_gauge = MD05_ATB_MAX;
                    s->defending = 0;
                    bc->active_slot = (u8)(MD05_MAX_PARTY + i);
                    bc->chosen_action = ACT_ATTACK;
                    bc->target_cursor = first_living_party(bc);
                    bc->state = BATTLE_EXECUTE_ACTION;
                    bc->timer_frames = 0;
                    bc->ui_dirty = 1;
                    return;
                }
                s->atb_gauge += add;
            }
            bc->ui_dirty = 1;
            break;
        }

        case BATTLE_PLAYER_MENU:
            if (!bc->wait_mode) {
                for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
                    if (i == bc->active_slot) continue;
                    BattlerSlot *s = &bc->party[i];
                    if (!s->active || s->dead || s->atb_gauge >= MD05_ATB_MAX) continue;
                    u16 add = (eff_agi(s) + 20) * 4;
                    s->atb_gauge = ((u32)s->atb_gauge + add >= MD05_ATB_MAX) ? MD05_ATB_MAX : (u16)(s->atb_gauge + add);
                    bc->ui_dirty = 1;
                }
                for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
                    BattlerSlot *s = &bc->enemies[i];
                    if (!s->active || s->dead || s->atb_gauge >= MD05_ATB_MAX) continue;
                    u16 add = (eff_agi(s) + 20) * 4;
                    s->atb_gauge = ((u32)s->atb_gauge + add >= MD05_ATB_MAX) ? MD05_ATB_MAX : (u16)(s->atb_gauge + add);
                    bc->ui_dirty = 1;
                }
            }
            /* 1D vertical navigation driven by actor_cmd_count and actor_cmd_kinds[]. */
            u8 cmd_n = (bc->actor_cmd_count <= 6u) ? bc->actor_cmd_count : 6u;
            if (cmd_n > 0 && bc->menu_cursor >= cmd_n) bc->menu_cursor = 0;
            if (cmd_n > 0 && (up || left)) {
                bc->menu_cursor = (bc->menu_cursor == 0) ? (u8)(cmd_n - 1u) : (u8)(bc->menu_cursor - 1u);
                bc->pending_sfx = BSFX_CURSOR;
                bc->ui_dirty = 1;
            } else if (cmd_n > 0 && (down || right)) {
                bc->menu_cursor = (u8)((bc->menu_cursor + 1u) % cmd_n);
                bc->pending_sfx = BSFX_CURSOR;
                bc->ui_dirty = 1;
            } else if (cancel) {
                bc->global_cursor = 0;
                bc->state = BATTLE_GLOBAL_MENU;
                sprintf(bc->log_line, "Fight / Auto / Escape");
                bc->pending_sfx = BSFX_CANCEL;
                bc->ui_dirty = 1;
            } else if (confirm && cmd_n > 0) {
                u8 cmd_kind = bc->actor_cmd_kinds[bc->menu_cursor];
                if (cmd_kind == ACT_ATTACK) {
                    bc->chosen_action = ACT_ATTACK;
                    bc->target_cursor = first_living_enemy(bc);
                    bc->state = BATTLE_TARGET_SELECT;
                    sprintf(bc->log_line, "Choose enemy target");
                    bc->pending_sfx = BSFX_CONFIRM;
                } else if (cmd_kind == ACT_SKILL) {
                    bc->active_skill_filter_id = bc->actor_cmd_is_subskill[bc->menu_cursor]
                        ? bc->actor_cmd_ids[bc->menu_cursor]
                        : 0u;
                    if (battle_fsm_filtered_skill_count(bc) > 0) {
                        bc->skill_cursor = 0;
                        bc->state = BATTLE_SKILL_SELECT;
                        sprintf(bc->log_line, "Choose a skill");
                        bc->pending_sfx = BSFX_CONFIRM;
                    } else {
                        sprintf(bc->log_line, "No skills known!");
                        bc->pending_sfx = BSFX_ERROR;
                    }
                } else if (cmd_kind == ACT_ITEM) {
                    bc->item_cursor = first_available_battle_item(bc, 0, 1);
                    if (bc->item_cursor != 0xFF) {
                        bc->state = BATTLE_ITEM_SELECT;
                        sprintf(bc->log_line, "Choose an item");
                        bc->pending_sfx = BSFX_CONFIRM;
                    } else {
                        sprintf(bc->log_line, "No battle items left!");
                        bc->pending_sfx = BSFX_ERROR;
                    }
                } else {
                    bc->chosen_action = ACT_DEFEND;
                    bc->state = BATTLE_EXECUTE_ACTION;
                    bc->timer_frames = 0;
                    bc->pending_sfx = BSFX_CONFIRM;
                }
                bc->ui_dirty = 1;
            }
            break;

        case BATTLE_GLOBAL_MENU: {
            u8 actor_ready = (u8)(bc->active_slot < MD05_MAX_PARTY
                && bc->party[bc->active_slot].active
                && !bc->party[bc->active_slot].dead
                && bc->party[bc->active_slot].atb_gauge >= MD05_ATB_MAX);
            if (cancel && actor_ready) {
                bc->state = BATTLE_PLAYER_MENU;
                sprintf(bc->log_line, "%s ready! Choose cmd", bc->party[bc->active_slot].name);
                bc->pending_sfx = BSFX_CANCEL;
                bc->ui_dirty = 1;
            } else if (up || left) {
                bc->global_cursor = (bc->global_cursor == 0) ? 2u : (u8)(bc->global_cursor - 1u);
                bc->pending_sfx = BSFX_CURSOR;
                bc->ui_dirty = 1;
            } else if (down || right) {
                bc->global_cursor = (u8)((bc->global_cursor + 1u) % 3u);
                bc->pending_sfx = BSFX_CURSOR;
                bc->ui_dirty = 1;
            } else if (confirm) {
                if (bc->global_cursor == 0) {
                    bc->auto_battle = 0;
                    if (actor_ready) {
                        bc->state = BATTLE_PLAYER_MENU;
                        sprintf(bc->log_line, "%s ready! Choose cmd", bc->party[bc->active_slot].name);
                    } else {
                        bc->state = BATTLE_ATB_TICK;
                        sprintf(bc->log_line, "Battle start!");
                    }
                    bc->pending_sfx = BSFX_CONFIRM;
                } else if (bc->global_cursor == 1) {
                    bc->auto_battle = 1;
                    if (actor_ready) {
                        bc->chosen_action = ACT_ATTACK;
                        bc->target_cursor = first_living_enemy(bc);
                        bc->state = BATTLE_EXECUTE_ACTION;
                        bc->timer_frames = 0;
                    } else {
                        bc->state = BATTLE_ATB_TICK;
                    }
                    sprintf(bc->log_line, "Auto battle!");
                    bc->pending_sfx = BSFX_CONFIRM;
                } else {
                    if (!bc->can_escape) {
                        sprintf(bc->log_line, "Cannot escape!");
                        bc->pending_sfx = BSFX_ERROR;
                    } else {
                        u32 p_agi = 0, p_cnt = 0, e_agi = 0, e_cnt = 0;
                        for (u8 i = 0; i < MD05_MAX_PARTY; i++) {
                            if (bc->party[i].active && !bc->party[i].dead) { p_agi += bc->party[i].agi; p_cnt++; }
                        }
                        for (u8 i = 0; i < MD05_MAX_ENEMIES; i++) {
                            if (bc->enemies[i].active && !bc->enemies[i].dead) { e_agi += bc->enemies[i].agi; e_cnt++; }
                        }
                        bc->rng_state = bc->rng_state * 1664525u + 1013904223u;
                        u8 ok = (u8)((p_cnt > 0 && e_cnt > 0 && (p_agi / p_cnt) >= (e_agi / e_cnt))
                            || ((bc->rng_state >> 16) & 1u) == 0u);
                        if (ok) {
                            bc->escaped = 1;
                            bc->total_exp = 0;
                            bc->total_gold = 0;
                            bc->state = BATTLE_EXIT;
                            sprintf(bc->log_line, "Escaped safely!");
                            bc->pending_sfx = BSFX_CONFIRM;
                        } else {
                            if (actor_ready) bc->party[bc->active_slot].atb_gauge = 0;
                            bc->state = BATTLE_ATB_TICK;
                            sprintf(bc->log_line, "Escape failed!");
                            bc->pending_sfx = BSFX_ERROR;
                        }
                    }
                }
                bc->ui_dirty = 1;
            }
            break;
        }

        case BATTLE_SKILL_SELECT: {
            u8 filtered_count = battle_fsm_filtered_skill_count(bc);
            if (cancel) {
                bc->state = BATTLE_PLAYER_MENU;
                sprintf(bc->log_line, "%s ready! Choose cmd", bc->party[bc->active_slot].name);
                bc->pending_sfx = BSFX_CANCEL;
                bc->ui_dirty = 1;
            } else if (filtered_count > 0 && (up || left || down || right)) {
                if (up || left) {
                    bc->skill_cursor = (bc->skill_cursor == 0)
                        ? (u8)(filtered_count - 1u) : (u8)(bc->skill_cursor - 1u);
                } else {
                    bc->skill_cursor = (u8)((bc->skill_cursor + 1u) % filtered_count);
                }
                bc->pending_sfx = BSFX_CURSOR;
                bc->ui_dirty = 1;
            } else if (confirm && filtered_count > 0) {
                u16 sk_idx = battle_fsm_filtered_skill_at(bc, (u8)(bc->skill_cursor % filtered_count));
                if (sk_idx >= MD05_SKILL_COUNT) break;
                const Md05SkillSpec *sk = &md05_skills[sk_idx];
                BattlerSlot *caster = &bc->party[bc->active_slot];
                if (caster->mp >= (s16)sk->mp_cost) {
                    bc->chosen_action = ACT_SKILL;
                    bc->chosen_skill_idx = sk_idx;
                    bc->target_cursor = battle_skill_scope_first_target(bc, sk->scope);
                    if (battle_skill_scope_requires_target_choice(sk->scope)) {
                        bc->state = BATTLE_TARGET_SELECT;
                        sprintf(bc->log_line, "%s target",
                            battle_skill_scope_targets_party(sk->scope)
                                ? "Choose ally" : "Choose enemy");
                    } else {
                        bc->state = BATTLE_EXECUTE_ACTION;
                        bc->timer_frames = 0;
                        sprintf(bc->log_line, "%s", sk->name);
                    }
                    bc->pending_sfx = BSFX_CONFIRM;
                } else {
                    sprintf(bc->log_line, "Not enough MP!");
                    bc->pending_sfx = BSFX_ERROR;
                }
                bc->ui_dirty = 1;
            }
            break;
        }

        case BATTLE_ITEM_SELECT:
            if (cancel) {
                bc->state = BATTLE_PLAYER_MENU;
                sprintf(bc->log_line, "%s ready! Choose cmd", bc->party[bc->active_slot].name);
                bc->pending_sfx = BSFX_CANCEL;
                bc->ui_dirty = 1;
            } else if (up || left || down || right) {
                u8 next = move_battle_item(bc, bc->item_cursor, (up || left) ? -1 : 1);
                if (next != bc->item_cursor) {
                    bc->item_cursor = next;
                    bc->pending_sfx = BSFX_CURSOR;
                    bc->ui_dirty = 1;
                }
            } else if (confirm && bc->item_cursor < MD07_ITEM_COUNT
                && bc->inv_qty_ptr && bc->inv_qty_ptr[bc->item_cursor] > 0) {
                bc->chosen_action = ACT_ITEM;
                bc->chosen_item_idx = bc->item_cursor;
                bc->target_cursor = first_living_party(bc);
                bc->state = BATTLE_TARGET_SELECT;
                sprintf(bc->log_line, "Choose ally target");
                bc->pending_sfx = BSFX_CONFIRM;
                bc->ui_dirty = 1;
            }
            break;

        case BATTLE_TARGET_SELECT:
            if (cancel) {
                if (bc->chosen_action == ACT_SKILL) {
                    bc->state = BATTLE_SKILL_SELECT;
                    sprintf(bc->log_line, "Choose a skill");
                } else if (bc->chosen_action == ACT_ITEM) {
                    bc->state = BATTLE_ITEM_SELECT;
                    sprintf(bc->log_line, "Choose an item");
                } else {
                    bc->state = BATTLE_PLAYER_MENU;
                    sprintf(bc->log_line, "%s ready! Choose cmd", bc->party[bc->active_slot].name);
                }
                bc->pending_sfx = BSFX_CANCEL;
                bc->ui_dirty = 1;
            } else if (left || up || right || down) {
                u8 targets_party = (u8)(bc->chosen_action == ACT_ITEM
                    || (bc->chosen_action == ACT_SKILL
                        && battle_skill_scope_targets_party(md05_skills[bc->chosen_skill_idx].scope)));
                const BattlerSlot *slots = targets_party ? bc->party : bc->enemies;
                u8 count = targets_party ? MD05_MAX_PARTY : MD05_MAX_ENEMIES;
                s8 direction = (left || up) ? -1 : 1;
                u8 next = step_living_target(slots, count, bc->target_cursor, direction);
                if (next != bc->target_cursor) {
                    bc->target_cursor = next;
                    bc->pending_sfx = BSFX_CURSOR;
                    bc->ui_dirty = 1;
                }
            } else if (confirm) {
                bc->state = BATTLE_EXECUTE_ACTION;
                bc->timer_frames = 0;
                bc->pending_sfx = BSFX_CONFIRM;
                bc->ui_dirty = 1;
            }
            break;

        case BATTLE_EXECUTE_ACTION: {
            if (bc->timer_frames == 0) {
                BattlerSlot *actor = (bc->active_slot < MD05_MAX_PARTY)
                    ? &bc->party[bc->active_slot]
                    : &bc->enemies[bc->active_slot - MD05_MAX_PARTY];

                if (actor->is_enemy) {
                    BattlerSlot *tgt = &bc->party[bc->target_cursor];
                    u8 crit = 0;
                    u16 dmg = battle_calc_attack_damage(actor, tgt, &bc->rng_state, &crit);
                    apply_damage(tgt, dmg);
                    bc->pending_sfx = BSFX_ATTACK;
                    sprintf(bc->log_line, "%s hits %s %u%s",
                        actor->name, tgt->name, (unsigned)dmg, crit ? " CRIT!" : "");
                } else if (bc->chosen_action == ACT_DEFEND) {
                    actor->defending = 1;
                    sprintf(bc->log_line, "%s defends!", actor->name);
                } else if (bc->chosen_action == ACT_ITEM) {
                    const Md07ItemDef *it = &md07_items[bc->chosen_item_idx];
                    if (bc->inv_qty_ptr && bc->inv_qty_ptr[bc->chosen_item_idx] > 0) {
                        bc->inv_qty_ptr[bc->chosen_item_idx]--;
                    }
                    BattlerSlot *tgt = &bc->party[bc->target_cursor];
                    tgt->hp += (s16)it->hp_restore;
                    if (tgt->hp > (s16)tgt->max_hp) tgt->hp = (s16)tgt->max_hp;
                    tgt->mp += (s16)it->mp_restore;
                    if (tgt->mp > (s16)tgt->max_mp) tgt->mp = (s16)tgt->max_mp;
                    if (it->cures_poison) tgt->poison_turns = 0;
                    bc->pending_sfx = BSFX_HEAL;
                    sprintf(bc->log_line, "%s used %s", actor->name, it->name);
                } else if (bc->chosen_action == ACT_ATTACK) {
                    BattlerSlot *tgt = &bc->enemies[bc->target_cursor];
                    u8 crit = 0;
                    u16 dmg = battle_calc_attack_damage(actor, tgt, &bc->rng_state, &crit);
                    apply_damage(tgt, dmg);
                    bc->pending_sfx = BSFX_ATTACK;
                    sprintf(bc->log_line, "%s hits %s %u%s",
                        actor->name, tgt->name, (unsigned)dmg, crit ? " CRIT!" : "");
                } else if (bc->chosen_action == ACT_SKILL) {
                    const Md05SkillSpec *sk = &md05_skills[bc->chosen_skill_idx];
                    actor->mp -= (s16)sk->mp_cost;
                    if (actor->mp < 0) actor->mp = 0;
                    u8 targets_party = battle_skill_scope_targets_party(sk->scope);
                    BattlerSlot *slots = targets_party ? bc->party : bc->enemies;
                    u8 slot_count = targets_party ? MD05_MAX_PARTY : MD05_MAX_ENEMIES;
                    u8 first = battle_skill_scope_uses_all_targets(sk->scope)
                        ? 0
                        : (sk->scope == SKILL_SCOPE_SELF ? bc->active_slot : bc->target_cursor);
                    u8 end = battle_skill_scope_uses_all_targets(sk->scope)
                        ? slot_count
                        : (u8)(first + 1u);
                    u8 affected = 0;
                    for (u8 i = first; i < end; i++) {
                        BattlerSlot *tgt = &slots[i];
                        if (!tgt->active || tgt->dead) continue;
                        u16 amount = battle_calc_skill_amount(actor, tgt, sk, &bc->rng_state);
                        if (sk->is_heal) {
                            tgt->hp += (s16)amount;
                            if (tgt->hp > (s16)tgt->max_hp) tgt->hp = (s16)tgt->max_hp;
                        } else {
                            apply_damage(tgt, amount);
                            if (sk->state_id == 2 && !tgt->dead) tgt->poison_turns = 3;
                        }
                        affected++;
                    }
                    bc->pending_sfx = sk->is_heal ? BSFX_HEAL : BSFX_SKILL;
                    if (battle_skill_scope_uses_all_targets(sk->scope)) {
                        sprintf(bc->log_line, "%s affects %u", sk->name, (unsigned)affected);
                    } else if (sk->is_heal) {
                        sprintf(bc->log_line, "%s heals", actor->name);
                    } else {
                        sprintf(bc->log_line, "%s used", sk->name);
                    }
                }
                actor->atb_gauge = 0;
                bc->timer_frames = 45;
                bc->ui_dirty = 1;
            } else {
                bc->timer_frames--;
                if (bc->timer_frames == 0) {
                    bc->state = BATTLE_TURN_TICK;
                    bc->ui_dirty = 1;
                }
            }
            break;
        }

        case BATTLE_TURN_TICK: {
            BattlerSlot *actor = (bc->active_slot < MD05_MAX_PARTY)
                ? &bc->party[bc->active_slot]
                : &bc->enemies[bc->active_slot - MD05_MAX_PARTY];
            if (actor->active && !actor->dead && actor->poison_turns > 0) {
                u16 pdmg = (actor->max_hp / 10);
                if (pdmg < 2) pdmg = 2;
                apply_damage(actor, pdmg);
                actor->poison_turns--;
                sprintf(bc->log_line, "%s takes %u PSN!", actor->name, (unsigned)pdmg);
            }
            if (all_enemies_dead(bc)) {
                sprintf(bc->log_line, "WIN! +%lu EXP +%lu G",
                    (unsigned long)bc->total_exp, (unsigned long)bc->total_gold);
                bc->state = BATTLE_VICTORY;
                bc->pending_sfx = BSFX_VICTORY;
                bc->timer_frames = 90;
            } else if (all_party_dead(bc)) {
                sprintf(bc->log_line, "DEFEAT...");
                bc->state = BATTLE_DEFEAT;
                bc->pending_sfx = BSFX_ERROR;
                bc->timer_frames = 75;
            } else {
                bc->state = BATTLE_ATB_TICK;
            }
            bc->ui_dirty = 1;
            break;
        }

        case BATTLE_VICTORY:
        case BATTLE_DEFEAT:
            if (bc->timer_frames > 0) {
                bc->timer_frames--;
            } else if (confirm || bc->timer_frames == 0) {
                bc->state = BATTLE_EXIT;
                bc->ui_dirty = 1;
            }
            break;

        case BATTLE_EXIT:
            break;
    }
}
