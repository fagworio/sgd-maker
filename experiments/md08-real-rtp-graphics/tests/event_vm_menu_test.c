#include <assert.h>

#include "event_vm.h"
#include "event_sprite.h"

const Md04EventSpec md04_events[MD04_EVENT_COUNT] = {
    {.map_index = 0, .event_id = 1, .first_page_index = 0, .page_count = 3},
};

const Md04PageSpec md04_pages[MD04_PAGE_COUNT] = {
    {.page_id = 1, .bytecode_offset = 0, .bytecode_len = 1},
    {.page_id = 2, .bytecode_offset = 1, .bytecode_len = 1},
    {.page_id = 3, .bytecode_offset = 2, .bytecode_len = 23},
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

int main(void) {
    assert(run_page(0) == VM_STATE_OPEN_SAVE_MENU);
    assert(run_page(1) == VM_STATE_OPEN_LOAD_MENU);
    test_menu_close_resumes_only_waiting_event_vm();
    test_five_choice_entries_are_not_truncated();
    test_event_sprite_resolution_consumes_asset_identity_and_frame_metadata();
    test_event_tile_sprite_resolution_validates_asset_and_priority();
    return 0;
}
