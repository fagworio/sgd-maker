use sgd_maker_md_event::{
    CompiledEventSet, MAX_ACTIVE_NPCS, NO_EVENT_GRAPHIC, OP_END, OP_NOP, UnsupportedOpcodePolicy,
    compile_events, emit_sgdk_events_header,
};
use sgd_maker_md_ir::{
    IrChoiceCancelMode, IrCompareOp, IrConditionKind, IrEventCommand, IrEventLayer, IrEventPage,
    IrEventTrigger, IrMap, IrMapEvent, IrMapKind, IrNpcGraphic, IrPageCondition, IrSwitchOp,
    IrVariableOp, IrVariableOperand,
};

fn sample_maps() -> Vec<IrMap> {
    let ev1 = IrMapEvent {
        id: 1,
        name: "Guide".to_owned(),
        x: 5,
        y: 6,
        pages: vec![
            IrEventPage {
                id: 1,
                condition: IrPageCondition::default(),
                graphic: IrNpcGraphic {
                    character_name: "Npc1".to_owned(),
                    character_index: 0,
                    direction: 2,
                    pattern: 1,
                    translucent: false,
                },
                trigger: IrEventTrigger::ActionKey,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                move_route: None,
                commands: vec![
                    IrEventCommand::ShowMessage {
                        lines: vec![
                            "Greetings traveler!".to_owned(),
                            "Ready to cross?".to_owned(),
                        ],
                    },
                    IrEventCommand::ShowChoices {
                        options: vec!["Yes".to_owned(), "Not yet".to_owned()],
                        cancel_mode: IrChoiceCancelMode::Disallow,
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 0,
                        label: "Yes".to_owned(),
                    },
                    IrEventCommand::ControlSwitch {
                        switch_id: 1,
                        op: IrSwitchOp::SetOn,
                    },
                    IrEventCommand::ControlVariable {
                        variable_id: 1,
                        op: IrVariableOp::Add,
                        operand: IrVariableOperand::Constant(1),
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 1,
                        label: "Not yet".to_owned(),
                    },
                    IrEventCommand::Wait { frames: 18 },
                    IrEventCommand::ChoiceEnd,
                    IrEventCommand::ConditionalBranch {
                        condition: IrConditionKind::Switch {
                            switch_id: 1,
                            expected_on: true,
                        },
                        has_else: true,
                    },
                    IrEventCommand::TransferPlayer {
                        map_id: 2,
                        x: 3,
                        y: 4,
                        direction: 2,
                    },
                    IrEventCommand::ElseBranch,
                    IrEventCommand::ShowMessage {
                        lines: vec!["Come back soon.".to_owned()],
                    },
                    IrEventCommand::EndBranch,
                ],
            },
            IrEventPage {
                id: 2,
                condition: IrPageCondition {
                    switch_a_id: Some(1),
                    variable_id: Some(1),
                    variable_value: 1,
                    compare_op: Some(IrCompareOp::GreaterEqual),
                    ..Default::default()
                },
                graphic: IrNpcGraphic::default(),
                trigger: IrEventTrigger::ActionKey,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                move_route: None,
                commands: vec![IrEventCommand::ShowMessage {
                    lines: vec!["Safe travels!".to_owned()],
                }],
            },
        ],
    };

    vec![
        IrMap {
            id: 1,
            name: "Village".to_owned(),
            parent_id: None,
            kind: IrMapKind::Map,
            width: Some(20),
            height: Some(15),
            chipset_id: None,
            scroll_type: None,
            lower_layer: Vec::new(),
            upper_layer: Vec::new(),
            events: vec![ev1],
        },
        IrMap {
            id: 2,
            name: "Shrine".to_owned(),
            parent_id: None,
            kind: IrMapKind::Map,
            width: Some(20),
            height: Some(15),
            chipset_id: None,
            scroll_type: None,
            lower_layer: Vec::new(),
            upper_layer: Vec::new(),
            events: Vec::new(),
        },
    ]
}

#[test]
fn md04_03_compiles_deterministic_bytecode_strings_jumps_and_budget() {
    let maps = sample_maps();
    let refs: Vec<&IrMap> = maps.iter().collect();
    let c1 = compile_events(&refs, UnsupportedOpcodePolicy::Reject).expect("compile 1");
    let c2 = compile_events(&refs, UnsupportedOpcodePolicy::Reject).expect("compile 2");
    assert_eq!(c1, c2);
    let serialized = serde_json::to_vec(&c1).expect("compiled event set serializes");
    let roundtrip: CompiledEventSet =
        serde_json::from_slice(&serialized).expect("compiled graphic metadata validates");
    assert_eq!(roundtrip, c1);
    assert_eq!(c1.events.len(), 1);
    assert_eq!(c1.pages.len(), 2);
    assert!(c1.budget.rom_fits);
    assert!(c1.budget.ram_fits);
    assert_eq!(c1.bytecode.last().copied(), Some(OP_END));

    let hdr = emit_sgdk_events_header(&c1);
    assert!(hdr.contains("MD04_EVENTS_ASSETS_H"));
    assert!(hdr.contains("md04_bytecode"));
    assert!(hdr.contains("md04_string_blob"));
}

#[test]
fn md04_03_rejects_unsupported_opcode_by_default_and_logs_under_explicit_policy() {
    let mut maps = sample_maps();
    maps[0].events[0].pages[0]
        .commands
        .push(IrEventCommand::Unsupported {
            opcode: 12345,
            indent: 0,
            text: "bad".to_owned(),
            parameters: vec![],
        });
    let refs: Vec<&IrMap> = maps.iter().collect();

    let err = compile_events(&refs, UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err.contains("map_id=1"));
    assert!(err.contains("event_id=1"));
    assert!(err.contains("(5,6)"));
    assert!(err.contains("page_id=1"));
    assert!(err.contains("12345"));

    let skipped =
        compile_events(&refs, UnsupportedOpcodePolicy::SkipWithDiagnostic).expect("skip policy");
    assert_eq!(skipped.diagnostics.len(), 1);
    assert_eq!(skipped.diagnostics[0].opcode, 12345);
    assert!(skipped.bytecode.contains(&OP_NOP));
}

#[test]
fn md04_03_rejects_unbalanced_jumps_and_invalid_references() {
    let mut bad_jump_maps = sample_maps();
    bad_jump_maps[0].events[0].pages[0].commands = vec![IrEventCommand::EndBranch];
    let refs: Vec<&IrMap> = bad_jump_maps.iter().collect();
    let err = compile_events(&refs, UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err.contains("EndBranch without matching ConditionalBranch"));

    let mut bad_transfer_maps = sample_maps();
    bad_transfer_maps[0].events[0].pages[0].commands = vec![IrEventCommand::TransferPlayer {
        map_id: 99,
        x: 0,
        y: 0,
        direction: 0,
    }];
    let refs2: Vec<&IrMap> = bad_transfer_maps.iter().collect();
    let err2 = compile_events(&refs2, UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err2.contains("unknown target map_id=99"));

    let mut bad_switch_maps = sample_maps();
    bad_switch_maps[0].events[0].pages[0].commands = vec![IrEventCommand::ControlSwitch {
        switch_id: 999,
        op: IrSwitchOp::SetOn,
    }];
    let refs3: Vec<&IrMap> = bad_switch_maps.iter().collect();
    let err3 = compile_events(&refs3, UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err3.contains("switch_id 999 out of supported range"));
}

#[test]
fn md04_compiles_project_variable_100_and_budgets_its_ram() {
    let mut maps = sample_maps();
    maps[0].events[0].pages[0].commands = vec![IrEventCommand::ControlVariable {
        variable_id: 100,
        op: IrVariableOp::Set,
        operand: IrVariableOperand::Constant(42),
    }];
    let refs: Vec<&IrMap> = maps.iter().collect();

    let compiled = compile_events(&refs, UnsupportedOpcodePolicy::Reject)
        .expect("project variable 100 is in the supported range");

    assert_eq!(compiled.budget.variable_ram_bytes, 128 * 4);
}

#[test]
fn md04_03_compiles_open_save_menu_to_nonblocking_vm_opcode() {
    let mut maps = sample_maps();
    maps[0].events[0].pages[0]
        .commands
        .insert(0, IrEventCommand::OpenSaveMenu);
    let refs: Vec<&IrMap> = maps.iter().collect();

    let compiled = compile_events(&refs, UnsupportedOpcodePolicy::Reject)
        .expect("Open Save Menu is supported");
    let page = &compiled.pages[0];

    assert_eq!(compiled.bytecode[page.bytecode_offset as usize], 0x60);
}

#[test]
fn md04_03_compiles_open_load_menu_to_nonblocking_vm_opcode() {
    let mut maps = sample_maps();
    maps[0].events[0].pages[0]
        .commands
        .insert(0, IrEventCommand::OpenLoadMenu);
    let refs: Vec<&IrMap> = maps.iter().collect();

    let compiled = compile_events(&refs, UnsupportedOpcodePolicy::Reject)
        .expect("Open Load Menu is supported");
    let page = &compiled.pages[0];

    assert_eq!(compiled.bytecode[page.bytecode_offset as usize], 0x61);
}

#[test]
fn md04_diagnostic_mode_reports_transfer_to_uncompiled_map() {
    let mut maps = sample_maps();
    maps[0].events[0].pages[0].commands = vec![IrEventCommand::TransferPlayer {
        map_id: 99,
        x: 0,
        y: 0,
        direction: 2,
    }];
    let refs: Vec<&IrMap> = maps.iter().collect();

    let compiled = compile_events(&refs, UnsupportedOpcodePolicy::SkipWithDiagnostic)
        .expect("diagnostic mode skips unavailable transfer targets");

    assert_eq!(compiled.diagnostics.len(), 1);
    assert_eq!(compiled.diagnostics[0].opcode, 10810);
    assert!(
        compiled.diagnostics[0]
            .message
            .contains("unknown target map_id=99")
    );
    let page = &compiled.pages[0];
    assert_eq!(compiled.bytecode[page.bytecode_offset as usize], OP_NOP);
}

#[test]
fn md04_supports_five_choice_options_used_by_project_events() {
    let mut maps = sample_maps();
    let options = ["One", "Two", "Three", "Four", "Five"];
    let commands = &mut maps[0].events[0].pages[0].commands;
    commands.clear();
    commands.push(IrEventCommand::ShowChoices {
        options: options.iter().map(|option| (*option).to_owned()).collect(),
        cancel_mode: IrChoiceCancelMode::Disallow,
    });
    for (option_index, label) in options.iter().enumerate() {
        commands.push(IrEventCommand::ChoiceOption {
            option_index: option_index as u8,
            label: (*label).to_owned(),
        });
    }
    commands.push(IrEventCommand::ChoiceEnd);

    let refs: Vec<&IrMap> = maps.iter().collect();
    let compiled = compile_events(&refs, UnsupportedOpcodePolicy::Reject)
        .expect("five-option RM2K3 choice is supported");

    assert!(compiled.pages[0].bytecode_len > 0);
    let header = emit_sgdk_events_header(&compiled);
    assert!(header.contains("#define MD04_MAX_CHOICES_PER_PROMPT 5"));
}

#[test]
fn md04_emits_stable_graphic_asset_ids_and_page_render_metadata() {
    let mut maps = sample_maps();
    maps[0].events[0].pages[0].graphic = IrNpcGraphic {
        character_name: "NpcB".to_owned(),
        character_index: 3,
        direction: 1,
        pattern: 2,
        translucent: true,
    };
    maps[0].events[0].pages[1].graphic = IrNpcGraphic {
        character_name: "NpcA".to_owned(),
        character_index: 1,
        direction: 2,
        pattern: 0,
        translucent: false,
    };
    let refs = maps.iter().collect::<Vec<_>>();
    let compiled = compile_events(&refs, UnsupportedOpcodePolicy::Reject)
        .expect("event graphics compile to stable MD04 asset identities");

    let header = emit_sgdk_events_header(&compiled);
    assert!(header.contains("#define MD04_EVENT_GRAPHIC_COUNT 2"));
    assert!(header.contains("#define MD04_EVENT_GRAPHIC_STORAGE_COUNT 2"));
    assert!(header.contains("u8 graphic_asset_id;"));
    assert!(header.contains("u8 pattern;"));
    assert!(header.contains("u8 translucent;"));
    assert!(header.contains("{ 0, 1, 0 },"));
    assert!(header.contains("{ 1, 3, 1 },"));
    assert!(header.contains("u8 sprite_vram_slot;"));
    assert_eq!(compiled.events[0].sprite_vram_slot, 0);
}

#[test]
fn md04_events_without_any_graphic_page_do_not_reserve_sprite_vram() {
    let mut maps = sample_maps();
    for page in &mut maps[0].events[0].pages {
        page.graphic.character_name.clear();
    }
    let refs = maps.iter().collect::<Vec<_>>();

    let compiled = compile_events(&refs, UnsupportedOpcodePolicy::Reject)
        .expect("graphic-free event still compiles as logic only");

    assert_eq!(compiled.events[0].sprite_vram_slot, NO_EVENT_GRAPHIC);
}

#[test]
fn md04_graphic_vram_slots_are_reused_per_map() {
    let maps = sample_maps();
    let mut other_map = maps[0].clone();
    other_map.id = 3;
    other_map.name = "Second Village".to_owned();
    let compiled = compile_events(
        &[&maps[0], &maps[1], &other_map],
        UnsupportedOpcodePolicy::Reject,
    )
    .expect("each map has its own bounded resident sprite slots");

    assert_eq!(compiled.events.len(), 2);
    assert_eq!(compiled.events[0].sprite_vram_slot, 0);
    assert_eq!(compiled.events[1].sprite_vram_slot, 0);
}

#[test]
fn md04_rejects_more_events_than_the_runtime_can_activate_per_map() {
    let mut maps = sample_maps();
    let template = maps[0].events[0].clone();
    maps[0].events = (0..=MAX_ACTIVE_NPCS)
        .map(|index| {
            let mut event = template.clone();
            event.id = (index + 1) as u32;
            event
        })
        .collect();

    let error = compile_events(&[&maps[0], &maps[1]], UnsupportedOpcodePolicy::Reject)
        .expect_err("runtime event capacity must fail closed");

    assert!(error.contains("active-event capacity"));
}

#[test]
fn md04_compiled_event_set_deserializes_older_schema_without_graphic_metadata() {
    let legacy_schema = serde_json::json!({
        "events": [{
            "map_index": 0,
            "map_id": 1,
            "event_id": 1,
            "name": "Door",
            "x": 1,
            "y": 2,
            "first_page_index": 0,
            "page_count": 1
        }],
        "pages": [{
            "page_id": 1,
            "switch_a_id": 0,
            "switch_b_id": 0,
            "variable_id": 0,
            "variable_value": 0,
            "variable_compare_op": 0,
            "trigger": 0,
            "layer": 0,
            "overlap_forbidden": false,
            "has_graphic": false,
            "graphic_name": "",
            "graphic_index": 0,
            "direction": 0,
            "bytecode_offset": 0,
            "bytecode_len": 0
        }],
        "bytecode": [],
        "string_blob": [],
        "string_offsets": [],
        "diagnostics": [],
        "budget": {
            "event_count": 1,
            "page_count": 1,
            "string_count": 0,
            "string_blob_bytes": 0,
            "bytecode_bytes": 0,
            "metadata_rom_bytes": 0,
            "total_rom_bytes": 0,
            "switch_ram_bytes": 0,
            "variable_ram_bytes": 0,
            "vm_state_ram_bytes": 0,
            "npc_runtime_ram_bytes": 0,
            "total_ram_bytes": 0,
            "rom_fits": true,
            "ram_fits": true
        }
    });

    let compiled: CompiledEventSet = serde_json::from_value(legacy_schema.clone())
        .expect("legacy compiled-event schema without graphics deserializes");

    assert_eq!(compiled.events[0].sprite_vram_slot, NO_EVENT_GRAPHIC);
    assert_eq!(compiled.pages[0].graphic_asset_id, NO_EVENT_GRAPHIC);
    assert_eq!(compiled.pages[0].pattern, 0);
    assert!(!compiled.pages[0].translucent);
    assert!(compiled.graphic_assets.is_empty());

    let mut legacy_graphic_schema = legacy_schema;
    legacy_graphic_schema["pages"][0]["has_graphic"] = serde_json::json!(true);
    legacy_graphic_schema["pages"][0]["graphic_name"] = serde_json::json!("Door");
    let error = serde_json::from_value::<CompiledEventSet>(legacy_graphic_schema)
        .expect_err("legacy graphic pages must fail closed without resource metadata")
        .to_string();
    assert!(error.contains("missing graphic asset metadata"));
}

#[test]
fn md04_rejects_control_characters_in_event_graphic_names() {
    let mut maps = sample_maps();
    maps[0].events[0].pages[0].graphic.character_name = "Npc\n1".to_owned();
    let refs = maps.iter().collect::<Vec<_>>();

    let error = compile_events(&refs, UnsupportedOpcodePolicy::Reject)
        .expect_err("control characters cannot name a project or RTP asset");

    assert!(error.contains("invalid path-like event graphic name"));
}

#[test]
fn md04_compiles_opaque_tile_event_graphics_and_skips_transparent_tiles() {
    use sgd_maker_md_event::compile_events_with_options;
    use std::collections::BTreeSet;

    let mut maps = sample_maps();
    maps[0].events[0].pages[0].graphic.character_name = String::new();
    maps[0].events[0].pages[0].graphic.character_index = 46;
    maps[0].events[0].pages[1].graphic.character_name = String::new();
    maps[0].events[0].pages[1].graphic.character_index = 2;
    let refs = maps.iter().collect::<Vec<_>>();
    let opaque = BTreeSet::from([46u8]);

    let compiled =
        compile_events_with_options(&refs, UnsupportedOpcodePolicy::Reject, Some(&opaque))
            .expect("opaque upper tile event compiles");
    assert_eq!(compiled.tile_graphic_assets.len(), 1);
    assert_eq!(compiled.tile_graphic_assets[0].upper_tile_index, 46);
    assert_eq!(compiled.pages[0].tile_graphic_asset_id, 0);
    assert_eq!(compiled.pages[0].tile_graphic_index, 46);
    assert!(!compiled.pages[0].has_graphic);
    assert_eq!(compiled.pages[1].tile_graphic_asset_id, NO_EVENT_GRAPHIC);

    let header = emit_sgdk_events_header(&compiled);
    assert!(header.contains("#define MD04_EVENT_TILE_GRAPHIC_COUNT 1"));
    assert!(header.contains("md04_event_tile_graphics[1]"));
}

#[test]
fn md04_compiles_extended_strict_opcodes_and_extra_transfer_targets() {
    use sgd_maker_md_event::{
        OP_CALL_COMMON_EVENT, OP_INPUT_NUMBER, OP_MOVE_EVENT, OP_PICTURE_OP, OP_SET_FACE,
        OP_SET_MENU_ACCESS, OP_TINT_SCREEN, OP_TRANSFER, compile_events_with_transfer_targets,
    };

    let mut maps = sample_maps();
    maps[0].events[0].pages[0].commands = vec![
        IrEventCommand::ChangeFaceGraphic {
            face_name: "Face1".to_owned(),
            face_index: 2,
            position: 1,
            flipped: true,
        },
        IrEventCommand::InputNumber {
            digits: 3,
            variable_id: 2,
        },
        IrEventCommand::TintScreen {
            red: 80,
            green: 90,
            blue: 100,
            saturation: 100,
            frames: 12,
            wait: true,
        },
        IrEventCommand::ShowPicture {
            picture_id: 1,
            name: "Pic1".to_owned(),
            use_vars: false,
            x: 160,
            y: 120,
        },
        IrEventCommand::MovePicture {
            picture_id: 1,
            use_vars: false,
            x: 180,
            y: 120,
            frames: 6,
            wait: false,
        },
        IrEventCommand::ErasePicture { picture_id: 1 },
        IrEventCommand::KeyInputProcessing {
            variable_id: 3,
            wait: true,
        },
        IrEventCommand::MoveEvent {
            target_id: 10001,
            step_count: 2,
        },
        IrEventCommand::ChangeMenuAccess { allow: false },
        IrEventCommand::CallCommonEvent {
            common_event_id: 20,
        },
        IrEventCommand::TransferPlayer {
            map_id: 99,
            x: 5,
            y: 6,
            direction: 2,
        },
        IrEventCommand::End,
    ];

    let compiled = compile_events_with_transfer_targets(
        &[&maps[0]],
        UnsupportedOpcodePolicy::Reject,
        None,
        &[(99, 20, 15)],
    )
    .expect("strict mode compiles extended opcodes and project transfer target");

    assert!(compiled.diagnostics.is_empty());
    let bc = &compiled.bytecode[compiled.pages[0].bytecode_offset as usize
        ..(compiled.pages[0].bytecode_offset as usize + compiled.pages[0].bytecode_len as usize)];
    for op in [
        OP_SET_FACE,
        OP_INPUT_NUMBER,
        OP_TINT_SCREEN,
        OP_PICTURE_OP,
        OP_MOVE_EVENT,
        OP_SET_MENU_ACCESS,
        OP_CALL_COMMON_EVENT,
        OP_TRANSFER,
    ] {
        assert!(bc.contains(&op), "missing opcode 0x{op:02X}");
    }

    let err = compile_events_with_transfer_targets(
        &[&maps[0]],
        UnsupportedOpcodePolicy::Reject,
        None,
        &[(99, 4, 4)],
    )
    .expect_err("out-of-bounds extra transfer target must still fail closed");
    assert!(err.contains("out of bounds"));
}
