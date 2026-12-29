#include "event_vm.h"
#include <string.h>

static u16 read_u16_be(const u8 *p) {
    return ((u16)p[0] << 8) | (u16)p[1];
}

static s16 read_i16_be(const u8 *p) {
    u16 u = ((u16)p[0] << 8) | (u16)p[1];
    return (s16)u;
}

static s32 read_i32_be(const u8 *p) {
    u32 u = ((u32)p[0] << 24) | ((u32)p[1] << 16) | ((u32)p[2] << 8) | (u32)p[3];
    return (s32)u;
}

void vm_init(EventVm *vm) {
    memset(vm, 0, sizeof(EventVm));
    vm->state = VM_STATE_IDLE;
    vm->tint_r = 100;
    vm->tint_g = 100;
    vm->tint_b = 100;
    vm->tint_sat = 100;
    vm->menu_allowed = 1;
}

u8 vm_get_switch(const EventVm *vm, u16 switch_id_1based) {
    if (switch_id_1based == 0 || switch_id_1based > MD04_MAX_SWITCHES) return 0;
    u16 idx = switch_id_1based - 1;
    return (vm->switches[idx >> 3] >> (idx & 7)) & 1;
}

void vm_set_switch(EventVm *vm, u16 switch_id_1based, u8 on) {
    if (switch_id_1based == 0 || switch_id_1based > MD04_MAX_SWITCHES) return;
    u16 idx = switch_id_1based - 1;
    if (on) {
        vm->switches[idx >> 3] |= (u8)(1u << (idx & 7));
    } else {
        vm->switches[idx >> 3] &= (u8)~(1u << (idx & 7));
    }
    vm->state_dirty = 1;
}

s32 vm_get_variable(const EventVm *vm, u16 var_id_1based) {
    if (var_id_1based == 0 || var_id_1based > MD04_MAX_VARIABLES) return 0;
    return vm->variables[var_id_1based - 1];
}

void vm_set_variable(EventVm *vm, u16 var_id_1based, s32 val) {
    if (var_id_1based == 0 || var_id_1based > MD04_MAX_VARIABLES) return;
    vm->variables[var_id_1based - 1] = val;
    vm->state_dirty = 1;
}

static u8 eval_compare(s32 lhs, u8 op, s32 rhs) {
    switch (op) {
        case 0: return lhs == rhs;
        case 1: return lhs >= rhs;
        case 2: return lhs <= rhs;
        case 3: return lhs > rhs;
        case 4: return lhs < rhs;
        default: return lhs != rhs;
    }
}

static u8 page_matches_conditions(const EventVm *vm, const Md04PageSpec *p) {
    if (p->switch_a_id != 0 && !vm_get_switch(vm, p->switch_a_id)) return 0;
    if (p->switch_b_id != 0 && !vm_get_switch(vm, p->switch_b_id)) return 0;
    if (p->variable_id != 0) {
        s32 val = vm_get_variable(vm, p->variable_id);
        if (!eval_compare(val, p->variable_compare_op, p->variable_value)) return 0;
    }
    return 1;
}

void vm_refresh_map_npcs(EventVm *vm, u8 map_index) {
    if (vm->erased_map_index != map_index) {
        vm->erased_map_index = map_index;
        vm->erased_npc_mask = 0;
    }
    vm->active_npc_count = 0;
    for (u16 i = 0; i < MD04_EVENT_COUNT && vm->active_npc_count < MAX_ACTIVE_NPCS; i++) {
        const Md04EventSpec *ev = &md04_events[i];
        if (ev->map_index != map_index) continue;

        // RM2K3 descending page priority: highest matching page wins, unless erased on this map visit.
        s16 matched_page = -1;
        if ((vm->erased_npc_mask & (1u << vm->active_npc_count)) == 0u) {
            for (s16 offset = (s16)ev->page_count - 1; offset >= 0; offset--) {
                u16 p_idx = ev->first_page_index + (u16)offset;
                if (page_matches_conditions(vm, &md04_pages[p_idx])) {
                    matched_page = (s16)p_idx;
                    break;
                }
            }
        }
        vm->npcs[vm->active_npc_count].event_index = i;
        vm->npcs[vm->active_npc_count].active_page_index = matched_page;
        vm->active_npc_count++;
    }
    vm->state_dirty = 0;
}

u8 vm_npc_blocks_tile(const EventVm *vm, u16 tx, u16 ty) {
    for (u8 i = 0; i < vm->active_npc_count; i++) {
        s16 p_idx = vm->npcs[i].active_page_index;
        if (p_idx < 0) continue;
        const Md04EventSpec *ev = &md04_events[vm->npcs[i].event_index];
        const Md04PageSpec *pg = &md04_pages[p_idx];
        if (ev->x == tx && ev->y == ty && pg->layer == 1) {
            return 1;
        }
    }
    return 0;
}

s16 vm_find_triggered_event(const EventVm *vm, u16 tx, u16 ty, u8 trigger_type) {
    for (u8 i = 0; i < vm->active_npc_count; i++) {
        s16 p_idx = vm->npcs[i].active_page_index;
        if (p_idx < 0) continue;
        const Md04EventSpec *ev = &md04_events[vm->npcs[i].event_index];
        const Md04PageSpec *pg = &md04_pages[p_idx];
        if (ev->x == tx && ev->y == ty && pg->trigger == trigger_type) {
            return p_idx;
        }
    }
    return -1;
}

void vm_start_page(EventVm *vm, u16 page_index) {
    if (page_index >= MD04_PAGE_COUNT) return;
    vm->state = VM_STATE_RUNNING;
    vm->active_page_index = page_index;
    vm->pc = 0;
    vm->wait_frames_rem = 0;
    vm->dialog_text = NULL;
    vm->dialog_offset = 0;
    vm->dialog_needs_redraw = 0;
}

void vm_resume_after_menu(EventVm *vm) {
    if (vm->state == VM_STATE_WAIT_MENU) {
        vm->state = VM_STATE_RUNNING;
    }
}

u16 vm_apply_bgr9_tint(u16 bgr9, u8 tint_r, u8 tint_g, u8 tint_b) {
    if (tint_r == 100 && tint_g == 100 && tint_b == 100) {
        return bgr9;
    }
    u16 r = (bgr9 >> 1) & 7u;
    u16 g = (bgr9 >> 5) & 7u;
    u16 b = (bgr9 >> 9) & 7u;
    u16 nr = (u16)((r * (u16)tint_r + 50u) / 100u);
    u16 ng = (u16)((g * (u16)tint_g + 50u) / 100u);
    u16 nb = (u16)((b * (u16)tint_b + 50u) / 100u);
    if (nr > 7u) nr = 7u;
    if (ng > 7u) ng = 7u;
    if (nb > 7u) nb = 7u;
    return (u16)((nb << 9) | (ng << 5) | (nr << 1));
}

static const char *get_str_by_id(u16 str_id) {
    if (str_id >= MD04_STRING_COUNT) return "";
    return (const char *)&md04_string_blob[md04_string_offsets[str_id]];
}

static void execute_bytecode_slice(EventVm *vm) {
    const Md04PageSpec *pg = &md04_pages[vm->active_page_index];
    const u8 *bc = &md04_bytecode[pg->bytecode_offset];
    u16 limit = pg->bytecode_len;

    // Cooperative slice limit prevents runaway loops inside one frame.
    u8 ops_budget = 16;
    while (vm->state == VM_STATE_RUNNING && ops_budget > 0) {
        ops_budget--;
        if (vm->pc >= limit) {
            vm->state = VM_STATE_IDLE;
            break;
        }
        u8 op = bc[vm->pc++];
        switch (op) {
            case OP_END:
                vm->state = VM_STATE_IDLE;
                break;
            case OP_NOP:
                break;
            case OP_SHOW_MSG: {
                u16 str_id = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->dialog_text = get_str_by_id(str_id);
                vm->dialog_offset = 0;
                vm->dialog_needs_redraw = 1;
                vm->state = VM_STATE_WAIT_DIALOG;
                break;
            }
            case OP_SHOW_CHOICES: {
                u8 count = bc[vm->pc++];
                u8 cancel = bc[vm->pc++];
                if (count == 0 || count > MD04_MAX_CHOICES_PER_PROMPT) {
                    vm->state = VM_STATE_IDLE;
                    break;
                }
                vm->choice_count = count;
                vm->choice_cancel_mode = cancel;
                vm->choice_cursor = 0;
                for (u8 i = 0; i < count; i++) {
                    vm->choice_str_ids[i] = read_u16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    vm->choice_targets[i] = read_u16_be(&bc[vm->pc]);
                    vm->pc += 2;
                }
                vm->dialog_needs_redraw = 1;
                vm->state = VM_STATE_WAIT_CHOICE;
                break;
            }
            case OP_JUMP: {
                u16 target = read_u16_be(&bc[vm->pc]);
                vm->pc = target;
                break;
            }
            case OP_CTRL_SWITCH: {
                u16 sid0 = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                u8 sw_op = bc[vm->pc++];
                u16 sid = sid0 + 1;
                if (sw_op == 0) vm_set_switch(vm, sid, 1);
                else if (sw_op == 1) vm_set_switch(vm, sid, 0);
                else vm_set_switch(vm, sid, vm_get_switch(vm, sid) ? 0 : 1);
                break;
            }
            case OP_CTRL_VAR: {
                u16 vid0 = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                u8 vop = bc[vm->pc++];
                u8 is_var = bc[vm->pc++];
                s32 raw_val = read_i32_be(&bc[vm->pc]);
                vm->pc += 4;
                u16 vid = vid0 + 1;
                s32 rhs = is_var ? vm_get_variable(vm, (u16)(raw_val + 1)) : raw_val;
                s32 cur = vm_get_variable(vm, vid);
                switch (vop) {
                    case 0: cur = rhs; break;
                    case 1: cur += rhs; break;
                    case 2: cur -= rhs; break;
                    case 3: cur *= rhs; break;
                    case 4: if (rhs != 0) cur /= rhs; break;
                    case 5: if (rhs != 0) cur %= rhs; break;
                    default: break;
                }
                vm_set_variable(vm, vid, cur);
                break;
            }
            case OP_JUMP_IF_NOT: {
                u8 kind = bc[vm->pc++];
                u16 id0 = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                u8 cmp_op = bc[vm->pc++];
                u8 is_var = bc[vm->pc++];
                s32 raw_val = read_i32_be(&bc[vm->pc]);
                vm->pc += 4;
                u16 jump_target = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;

                u8 passed = 0;
                if (kind == 0) {
                    u8 expected = (cmp_op == 0) ? 1 : 0;
                    passed = (vm_get_switch(vm, id0 + 1) == expected);
                } else {
                    s32 lhs = vm_get_variable(vm, id0 + 1);
                    s32 rhs = is_var ? vm_get_variable(vm, (u16)(raw_val + 1)) : raw_val;
                    passed = eval_compare(lhs, cmp_op, rhs);
                }
                if (!passed) {
                    vm->pc = jump_target;
                }
                break;
            }
            case OP_WAIT: {
                u16 frames = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->wait_frames_rem = frames;
                vm->state = (frames > 0) ? VM_STATE_WAIT_FRAMES : VM_STATE_RUNNING;
                break;
            }
            case OP_TRANSFER: {
                vm->pending_map_index = bc[vm->pc++];
                vm->pending_spawn_x = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->pending_spawn_y = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->pending_dir = bc[vm->pc++];
                vm->state = VM_STATE_MAP_TRANSFER;
                break;
            }
            case OP_OPEN_SAVE_MENU:
                vm->state = VM_STATE_OPEN_SAVE_MENU;
                break;
            case OP_OPEN_LOAD_MENU:
                vm->state = VM_STATE_OPEN_LOAD_MENU;
                break;
            case OP_ERASE_EVENT:
                for (u8 i = 0; i < vm->active_npc_count; i++) {
                    if (vm->npcs[i].active_page_index == (s16)vm->active_page_index) {
                        vm->npcs[i].active_page_index = -1;
                        vm->erased_npc_mask |= (1u << i);
                        break;
                    }
                }
                vm->state = VM_STATE_IDLE;
                break;
            case OP_SET_FACE: {
                vm->face_str_id = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->face_index = bc[vm->pc++];
                vm->face_position = bc[vm->pc++];
                vm->face_flipped = bc[vm->pc++];
                break;
            }
            case OP_INPUT_NUMBER: {
                u8 digits = bc[vm->pc++];
                u16 vid0 = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->input_number_digits = (digits >= 1 && digits <= 6) ? digits : 1;
                vm->input_number_var_id = vid0 + 1;
                s32 cur = vm_get_variable(vm, vm->input_number_var_id);
                vm->input_number_value = (cur >= 0) ? cur : 0;
                vm->dialog_needs_redraw = 1;
                vm->state = VM_STATE_WAIT_INPUT_NUMBER;
                break;
            }
            case OP_TINT_SCREEN: {
                vm->tint_r = bc[vm->pc++];
                vm->tint_g = bc[vm->pc++];
                vm->tint_b = bc[vm->pc++];
                vm->tint_sat = bc[vm->pc++];
                vm->tint_dirty = 1;
                u16 frames = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                u8 wait = bc[vm->pc++];
                if (wait && frames > 0) {
                    vm->wait_frames_rem = frames;
                    vm->state = VM_STATE_WAIT_FRAMES;
                }
                break;
            }
            case OP_PICTURE_OP: {
                u8 raw_subop = bc[vm->pc++];
                u8 use_vars = (raw_subop & 0x10u) != 0u;
                u8 subop = (u8)(raw_subop & 0x0Fu);
                u8 pic_id = bc[vm->pc++];
                if (subop == 0) {
                    u16 str_id = read_u16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    s16 raw_x = read_i16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    s16 raw_y = read_i16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    s16 px = use_vars ? (s16)vm_get_variable(vm, (u16)raw_x) : raw_x;
                    s16 py = use_vars ? (s16)vm_get_variable(vm, (u16)raw_y) : raw_y;
                    vm->active_picture_id = pic_id;
                    vm->picture_str_id = str_id;
                    vm->picture_x = px;
                    vm->picture_y = py;
                    u8 slot = MD04_MAX_PICTURES;
                    for (u8 i = 0; i < MD04_MAX_PICTURES; i++) {
                        if (vm->pictures[i].active && vm->pictures[i].pic_id == pic_id) { slot = i; break; }
                        if (!vm->pictures[i].active && slot == MD04_MAX_PICTURES) slot = i;
                    }
                    if (slot < MD04_MAX_PICTURES) {
                        vm->pictures[slot].active = 1;
                        vm->pictures[slot].pic_id = pic_id;
                        vm->pictures[slot].str_id = str_id;
                        vm->pictures[slot].x = px;
                        vm->pictures[slot].y = py;
                    }
                } else if (subop == 1) {
                    s16 raw_x = read_i16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    s16 raw_y = read_i16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    u16 frames = read_u16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    u8 wait = bc[vm->pc++];
                    s16 px = use_vars ? (s16)vm_get_variable(vm, (u16)raw_x) : raw_x;
                    s16 py = use_vars ? (s16)vm_get_variable(vm, (u16)raw_y) : raw_y;
                    vm->active_picture_id = pic_id;
                    vm->picture_x = px;
                    vm->picture_y = py;
                    for (u8 i = 0; i < MD04_MAX_PICTURES; i++) {
                        if (vm->pictures[i].active && vm->pictures[i].pic_id == pic_id) {
                            vm->pictures[i].x = px;
                            vm->pictures[i].y = py;
                            break;
                        }
                    }
                    if (wait && frames > 0) {
                        vm->wait_frames_rem = frames;
                        vm->state = VM_STATE_WAIT_FRAMES;
                    }
                } else {
                    if (vm->active_picture_id == pic_id) {
                        vm->active_picture_id = 0;
                    }
                    for (u8 i = 0; i < MD04_MAX_PICTURES; i++) {
                        if (vm->pictures[i].active && vm->pictures[i].pic_id == pic_id) {
                            vm->pictures[i].active = 0;
                        }
                    }
                }
                break;
            }
            case OP_MOVE_EVENT: {
                vm->last_move_event_target = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->last_move_event_steps = bc[vm->pc++];
                break;
            }
            case OP_SET_MENU_ACCESS: {
                vm->menu_allowed = bc[vm->pc++] ? 1 : 0;
                break;
            }
            case OP_CALL_COMMON_EVENT: {
                vm->last_common_event_id = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                break;
            }
#ifdef OP_CHANGE_GOLD
            case OP_CHANGE_GOLD: {
                u8 decrease = bc[vm->pc++];
                u16 amount = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->pending_gold_delta += decrease ? -(s32)amount : (s32)amount;
                break;
            }
#endif
#ifdef OP_CHANGE_ITEMS
            case OP_CHANGE_ITEMS: {
                u8 decrease = bc[vm->pc++];
                u16 item_id = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                u16 amount = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                if (vm->pending_item_op_count < 16) {
                    vm->pending_item_ids[vm->pending_item_op_count] = item_id;
                    vm->pending_item_deltas[vm->pending_item_op_count] =
                        decrease ? -(s16)amount : (s16)amount;
                    vm->pending_item_op_count++;
                }
                break;
            }
#endif
#ifdef OP_FULL_HEAL
            case OP_FULL_HEAL: {
                vm->pending_full_heal = 1;
                break;
            }
#endif
#ifdef OP_CALL_SHOP
            case OP_CALL_SHOP: {
                u8 count = bc[vm->pc++];
                vm->pending_shop_count = (count <= 16) ? count : 16;
                for (u8 si = 0; si < count; si++) {
                    u16 gid = read_u16_be(&bc[vm->pc]);
                    vm->pc += 2;
                    if (si < 16) vm->pending_shop_goods[si] = gid;
                }
                if (vm->pending_shop_count == 0) {
                    vm->pending_shop_count = 1;
                    vm->pending_shop_goods[0] = 1;
                }
                break;
            }
#endif
#ifdef OP_SHOW_INN
            case OP_SHOW_INN: {
                vm->pending_inn_price = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->pending_inn_active = 1;
                break;
            }
#endif
#ifdef OP_KEY_INPUT
            case OP_KEY_INPUT: {
                u16 vid0 = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                u8 wait = bc[vm->pc++];
                vm->key_input_var_id = vid0 + 1u;
                if (wait) {
                    vm->state = VM_STATE_WAIT_KEY_INPUT;
                } else {
                    vm_set_variable(vm, vm->key_input_var_id, 0);
                }
                break;
            }
#endif
#ifdef OP_CALL_BATTLE
            case OP_CALL_BATTLE: {
                vm->pending_battle_troop_id = read_u16_be(&bc[vm->pc]);
                vm->pc += 2;
                vm->pending_battle_active = 1;
                break;
            }
#endif
#ifdef OP_OPEN_MAIN_MENU
            case OP_OPEN_MAIN_MENU: {
                vm->pending_open_main_menu = 1;
                break;
            }
#endif
            default:
                vm->state = VM_STATE_IDLE;
                break;
        }
    }
}

void vm_step_frame(EventVm *vm, u16 joy_pressed, u16 joy_prev) {
    u16 confirm_edge = (joy_pressed & ~joy_prev) & (BUTTON_A | BUTTON_C | BUTTON_START);
    u16 up_edge = (joy_pressed & ~joy_prev) & BUTTON_UP;
    u16 down_edge = (joy_pressed & ~joy_prev) & BUTTON_DOWN;

    switch (vm->state) {
        case VM_STATE_IDLE:
        case VM_STATE_MAP_TRANSFER:
        case VM_STATE_OPEN_SAVE_MENU:
        case VM_STATE_OPEN_LOAD_MENU:
        case VM_STATE_WAIT_MENU:
            return;

        case VM_STATE_WAIT_FRAMES:
            if (vm->wait_frames_rem > 0) {
                vm->wait_frames_rem--;
            }
            if (vm->wait_frames_rem == 0) {
                vm->state = VM_STATE_RUNNING;
            }
            break;

        case VM_STATE_WAIT_DIALOG:
            if (confirm_edge) {
                // Advance paging or finish message
                const char *txt = vm->dialog_text ? vm->dialog_text : "";
                u16 len = (u16)strlen(txt);
                // Simple 3-line paging check
                u16 pos = vm->dialog_offset;
                u8 lines_seen = 0;
                while (pos < len && lines_seen < DIALOG_MAX_LINES) {
                    if (txt[pos] == '\n') lines_seen++;
                    pos++;
                }
                if (pos < len) {
                    vm->dialog_offset = pos;
                    vm->dialog_needs_redraw = 1;
                } else {
                    vm->dialog_text = NULL;
                    vm->state = VM_STATE_RUNNING;
                }
            }
            break;

        case VM_STATE_WAIT_CHOICE:
            if (up_edge && vm->choice_cursor > 0) {
                vm->choice_cursor--;
                vm->dialog_needs_redraw = 1;
            } else if (down_edge && vm->choice_cursor + 1 < vm->choice_count) {
                vm->choice_cursor++;
                vm->dialog_needs_redraw = 1;
            } else if (confirm_edge) {
                vm->pc = vm->choice_targets[vm->choice_cursor];
                vm->state = VM_STATE_RUNNING;
            }
            break;

        case VM_STATE_WAIT_INPUT_NUMBER: {
            s32 max_val = 1;
            for (u8 i = 0; i < vm->input_number_digits && i < 6; i++) {
                max_val *= 10;
            }
            max_val -= 1;
            if (up_edge && vm->input_number_value < max_val) {
                vm->input_number_value++;
                vm->dialog_needs_redraw = 1;
            } else if (down_edge && vm->input_number_value > 0) {
                vm->input_number_value--;
                vm->dialog_needs_redraw = 1;
            } else if (confirm_edge) {
                vm_set_variable(vm, vm->input_number_var_id, vm->input_number_value);
                vm->state = VM_STATE_RUNNING;
            }
            break;
        }

        case VM_STATE_WAIT_KEY_INPUT: {
            u16 edge = (u16)(joy_pressed & ~joy_prev);
            s32 key_code = 0;
            if (edge & BUTTON_DOWN) key_code = 1;
            else if (edge & BUTTON_LEFT) key_code = 2;
            else if (edge & BUTTON_RIGHT) key_code = 3;
            else if (edge & BUTTON_UP) key_code = 4;
            else if (edge & (BUTTON_A | BUTTON_C | BUTTON_START)) key_code = 5;
            else if (edge & BUTTON_B) key_code = 6;
            if (key_code != 0) {
                vm_set_variable(vm, vm->key_input_var_id, key_code);
                vm->state = VM_STATE_RUNNING;
            }
            break;
        }

        case VM_STATE_RUNNING:
            break;
    }

    if (vm->state == VM_STATE_RUNNING) {
        execute_bytecode_slice(vm);
    }
}
