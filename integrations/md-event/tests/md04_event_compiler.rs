use sgd_maker_md_event::{
    OP_END, OP_NOP, UnsupportedOpcodePolicy, compile_events, emit_sgdk_events_header,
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
            events: vec![ev1],
        },
        IrMap {
            id: 2,
            name: "Shrine".to_owned(),
            parent_id: None,
            kind: IrMapKind::Map,
            width: Some(20),
            height: Some(15),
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
