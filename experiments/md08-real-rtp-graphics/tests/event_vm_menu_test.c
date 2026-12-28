#include <assert.h>

#include "event_vm.h"
#include "event_sprite.h"

const Md04EventSpec md04_events[MD04_EVENT_COUNT] = {
    {.map_index = 0, .event_id = 1, .first_page_index = 0, .page_count = 4},
};

const Md04PageSpec md04_pages[MD04_PAGE_COUNT] = {
    {.page_id = 1, .bytecode_offset = 0, .bytecode_len = 1},
    {.page_id = 2, .bytecode_offset = 1, .bytecode_len = 1},
    {.page_id = 3, .bytecode_offset = 2, .bytecode_len = 23},
    {.page_id = 4, .bytecode_offset = 25, .bytecode_len = 41},
};

const Md04EventGraphicSpec md04_event_graphics[MD04_EVENT_GRAPHIC_STORAGE_COUNT] = {
    {.asset_id = 0, .character_index = 2, .translucent = 1},
};

const Md04EventTileGraphicSpec md04_event_tile_graphics[MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT] = {
    {.tile_asset_id = 0, .upper_tile_index = 46, .translucent = 0},
};

const u8 md04_bytecode[MD04_BYTECODE_LEN] = {
    OP_OPEN_SAVE_MENU,
    OP_OPEN_LOAD_MENU,
    OP_SHOW_CHOICES, 5, 0xFF,
    0x00, 0x00, 0x00, 0x10,
    0x00, 0x00, 0x00, 0x20,
    0x00, 0x00, 0x00, 0x30,
    0x00, 0x00, 0x00, 0x40,
    0x00, 0x00, 0x00, 0x50,
    // Page 4 (offset 25, len 41): extended strict opcodes
    OP_SET_FACE, 0x00, 0x00, 2, 1, 1,
    OP_TINT_SCREEN, 80, 90, 110, 100, 0x00, 0x00, 0,
    OP_PICTURE_OP, 0, 3, 0x00, 0x00, 0x00, 0x20, 0x00, 0x10,
    OP_MOVE_EVENT, 0x00, 0x05, 4,
    OP_SET_MENU_ACCESS, 0,
    OP_CALL_COMMON_EVENT, 0x00, 0x14,
    OP_INPUT_NUMBER, 2, 0x00, 0x01,
    OP_PICTURE_OP, 2, 3,
    OP_END,
};

const u16 md04_string_offsets[MD04_STRING_COUNT] = {0};
const u8 md04_string_blob[MD04_STRING_BLOB_LEN] = {0};

static EventVmState run_page(u16 page_index) {
    EventVm vm;
    vm_init(&vm);
    vm_start_page(&vm, page_index);
    vm_step_frame(&vm, 0, 0);
    return vm.state;
}

static void test_menu_close_resumes_only_waiting_event_vm(void) {
    EventVm vm;
    vm_init(&vm);
    vm.state = VM_STATE_WAIT_MENU;
    vm_resume_after_menu(&vm);
    assert(vm.state == VM_STATE_RUNNING);

    vm.state = VM_STATE_IDLE;
    vm_resume_after_menu(&vm);
    assert(vm.state == VM_STATE_IDLE);
}

static void test_five_choice_entries_are_not_truncated(void) {
    EventVm vm;
    vm_init(&vm);
    vm_start_page(&vm, 2);
    vm_step_frame(&vm, 0, 0);
    assert(vm.state == VM_STATE_WAIT_CHOICE);
    assert(vm.choice_count == 5);
#if MD04_MAX_CHOICES_PER_PROMPT >= 5
    assert(vm.choice_targets[4] == 0x50);
#endif
}

static void test_event_sprite_resolution_consumes_asset_identity_and_frame_metadata(void) {
    Md04PageSpec page = {
        .layer = 2,
        .has_graphic = 1,
        .graphic_asset_id = 0,
        .graphic_index = 2,
        .direction = 3,
        .pattern = 1,
        .translucent = 1,
    };
    EventSpriteSelection selection;
    assert(event_sprite_resolve(&page, md04_event_graphics, MD04_EVENT_GRAPHIC_COUNT, &selection));
    assert(selection.asset_id == 0);
    assert(selection.frame_index == 10);
    assert(selection.vdp_priority == 1);
    assert(selection.translucent == 1);

    page.graphic_index = 1;
    assert(!event_sprite_resolve(&page, md04_event_graphics, MD04_EVENT_GRAPHIC_COUNT, &selection));
    page.graphic_index = 2;
    page.has_graphic = 0;
    page.graphic_asset_id = MD04_NO_EVENT_GRAPHIC;
    assert(!event_sprite_resolve(&page, md04_event_graphics, MD04_EVENT_GRAPHIC_COUNT, &selection));
    page.has_graphic = 1;
    page.graphic_asset_id = 0;
    page.pattern = 3;
    assert(!event_sprite_resolve(&page, md04_event_graphics, MD04_EVENT_GRAPHIC_COUNT, &selection));
}

static void test_event_tile_sprite_resolution_validates_asset_and_priority(void) {
    Md04PageSpec page = {
        .layer = 0,
        .has_graphic = 0,
        .graphic_asset_id = MD04_NO_EVENT_GRAPHIC,
        .tile_graphic_asset_id = 0,
        .translucent = 0,
    };
    EventTileSpriteSelection selection;
    assert(event_tile_sprite_resolve(
        &page, md04_event_tile_graphics, MD04_EVENT_TILE_GRAPHIC_COUNT, &selection
    ));
    assert(selection.tile_asset_id == 0);
    assert(selection.upper_tile_index == 46);
    assert(selection.vdp_priority == 0);
    assert(selection.translucent == 0);

    page.has_graphic = 1;
    assert(!event_tile_sprite_resolve(
        &page, md04_event_tile_graphics, MD04_EVENT_TILE_GRAPHIC_COUNT, &selection
    ));
    page.has_graphic = 0;
    page.translucent = 1;
    assert(!event_tile_sprite_resolve(
        &page, md04_event_tile_graphics, MD04_EVENT_TILE_GRAPHIC_COUNT, &selection
    ));
}

static void test_extended_strict_opcodes_execute_and_input_number_commits(void) {
    EventVm vm;
    vm_init(&vm);
    assert(vm.menu_allowed == 1);
    vm_start_page(&vm, 3);
    vm_step_frame(&vm, 0, 0);
    assert(vm.state == VM_STATE_WAIT_INPUT_NUMBER);
    assert(vm.face_index == 2);
    assert(vm.face_position == 1);
    assert(vm.face_flipped == 1);
    assert(vm.tint_r == 80 && vm.tint_g == 90 && vm.tint_b == 110);
    assert(vm.tint_dirty == 1);
    assert(vm_apply_bgr9_tint(0x0EEE, 100, 100, 100) == 0x0EEE);
    assert(vm_apply_bgr9_tint(0x0EEE, 50, 50, 50) == 0x0888);
    assert(vm_apply_bgr9_tint(0x0EEE, 0, 0, 0) == 0x0000);
    assert(vm.active_picture_id == 3);
    assert(vm.picture_x == 32 && vm.picture_y == 16);
    assert(vm.last_move_event_target == 5 && vm.last_move_event_steps == 4);
    assert(vm.menu_allowed == 0);
    assert(vm.last_common_event_id == 20);
    assert(vm.input_number_digits == 2 && vm.input_number_var_id == 2);

    vm_step_frame(&vm, BUTTON_UP, 0);
    vm_step_frame(&vm, BUTTON_UP, 0);
    assert(vm.input_number_value == 2);
    vm_step_frame(&vm, BUTTON_A, 0);
    assert(vm_get_variable(&vm, 2) == 2);
    assert(vm.active_picture_id == 0);
    assert(vm.state == VM_STATE_IDLE);
}

int main(void) {
    assert(run_page(0) == VM_STATE_OPEN_SAVE_MENU);
    assert(run_page(1) == VM_STATE_OPEN_LOAD_MENU);
    test_menu_close_resumes_only_waiting_event_vm();
    test_five_choice_entries_are_not_truncated();
    test_event_sprite_resolution_consumes_asset_identity_and_frame_metadata();
    test_event_tile_sprite_resolution_validates_asset_and_priority();
    test_extended_strict_opcodes_execute_and_input_number_commits();
    return 0;
}
