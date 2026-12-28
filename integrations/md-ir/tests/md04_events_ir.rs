use sgd_maker_md_ir::{
    IR_SCHEMA_VERSION, IrChoiceCancelMode, IrCompareOp, IrConditionKind, IrDocument,
    IrEventCommand, IrEventLayer, IrEventPage, IrEventTrigger, IrMap, IrMapEvent, IrMapKind,
    IrNpcGraphic, IrPageCondition, IrProjectMetadata, IrSwitchOp, IrVariableOp, IrVariableOperand,
    evaluate_compatibility, parse_lmu_events,
};

fn push_varint(out: &mut Vec<u8>, mut v: u32) {
    let mut parts = [0u8; 5];
    let mut n = 0usize;
    loop {
        parts[n] = (v & 0x7f) as u8;
        n += 1;
        v >>= 7;
        if v == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        let mut b = parts[i];
        if i > 0 {
            b |= 0x80;
        }
        out.push(b);
    }
}

fn push_chunk(out: &mut Vec<u8>, tag: u32, payload: &[u8]) {
    push_varint(out, tag);
    push_varint(out, payload.len() as u32);
    out.extend_from_slice(payload);
}

fn encode_u32(v: u32) -> Vec<u8> {
    let mut out = Vec::new();
    push_varint(&mut out, v);
    out
}

fn push_cmd(out: &mut Vec<u8>, code: u32, indent: u32, text: &str, params: &[u32]) {
    push_varint(out, code);
    push_varint(out, indent);
    push_varint(out, text.len() as u32);
    out.extend_from_slice(text.as_bytes());
    push_varint(out, params.len() as u32);
    for &p in params {
        push_varint(out, p);
    }
}

#[test]
fn md04_02_parses_lmu_events_pages_preconditions_triggers_and_commands() {
    let mut cmds = Vec::new();
    push_cmd(&mut cmds, 10110, 0, "Hello Hero!", &[]);
    push_cmd(&mut cmds, 20110, 0, "Welcome to MD04.", &[]);
    push_cmd(&mut cmds, 10140, 0, "Yes/No", &[0]);
    push_cmd(&mut cmds, 20140, 0, "Yes", &[0]);
    push_cmd(&mut cmds, 10210, 1, "", &[0, 3, 3, 0]);
    push_cmd(&mut cmds, 10220, 1, "", &[0, 2, 2, 1, 0, 5]);
    push_cmd(&mut cmds, 20140, 0, "No", &[1]);
    push_cmd(&mut cmds, 11410, 1, "", &[5, 0]); // 5 tenths = 30 frames
    push_cmd(&mut cmds, 20141, 0, "", &[]);
    push_cmd(&mut cmds, 12010, 0, "", &[0, 3, 0, 0, 0, 1]);
    push_cmd(&mut cmds, 10810, 1, "", &[2, 4, 8, 2]);
    push_cmd(&mut cmds, 22010, 0, "", &[]);
    push_cmd(&mut cmds, 22011, 0, "", &[]);
    push_cmd(&mut cmds, 99999, 0, "mystery", &[42]);
    push_cmd(&mut cmds, 0, 0, "", &[]);

    let mut cond = Vec::new();
    push_chunk(&mut cond, 0x01, &encode_u32(0x07)); // switch_a + switch_b + variable
    push_chunk(&mut cond, 0x02, &encode_u32(3));
    push_chunk(&mut cond, 0x03, &encode_u32(4));
    push_chunk(&mut cond, 0x04, &encode_u32(2));
    push_chunk(&mut cond, 0x05, &encode_u32(10));
    push_chunk(&mut cond, 0x0a, &encode_u32(1)); // >=
    cond.push(0);

    let mut page = Vec::new();
    push_chunk(&mut page, 0x02, &cond);
    push_chunk(&mut page, 0x15, b"NpcSage");
    push_chunk(&mut page, 0x16, &encode_u32(1));
    push_chunk(&mut page, 0x17, &encode_u32(2));
    push_chunk(&mut page, 0x21, &encode_u32(1)); // PlayerTouch
    push_chunk(&mut page, 0x22, &encode_u32(1)); // SameLevel
    push_chunk(&mut page, 0x23, &encode_u32(1)); // overlap_forbidden
    push_chunk(&mut page, 0x34, &cmds);
    page.push(0);

    let mut pages = Vec::new();
    push_varint(&mut pages, 1); // 1 page
    push_varint(&mut pages, 2); // page_id = 2
    pages.extend_from_slice(&page);

    let mut ev = Vec::new();
    push_chunk(&mut ev, 0x01, b"Elder");
    push_chunk(&mut ev, 0x02, &encode_u32(6));
    push_chunk(&mut ev, 0x03, &encode_u32(9));
    push_chunk(&mut ev, 0x05, &pages);
    ev.push(0);

    let mut events_arr = Vec::new();
    push_varint(&mut events_arr, 1);
    push_varint(&mut events_arr, 7); // event id 7
    events_arr.extend_from_slice(&ev);

    let mut lmu = Vec::new();
    let hdr = b"LcfMapUnit";
    push_varint(&mut lmu, hdr.len() as u32);
    lmu.extend_from_slice(hdr);
    push_chunk(&mut lmu, 0x51, &events_arr);
    lmu.push(0);

    let parsed = parse_lmu_events(&lmu).expect("parse_lmu_events");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, 7);
    assert_eq!(parsed[0].x, 6);
    assert_eq!(parsed[0].y, 9);
    let p = &parsed[0].pages[0];
    assert_eq!(p.condition.switch_a_id, Some(3));
    assert_eq!(p.condition.switch_b_id, Some(4));
    assert_eq!(p.condition.variable_id, Some(2));
    assert_eq!(p.condition.compare_op, Some(IrCompareOp::GreaterEqual));
    assert_eq!(p.trigger, IrEventTrigger::PlayerTouch);
    assert_eq!(p.layer, IrEventLayer::SameLevel);
    assert!(p.overlap_forbidden);
    assert_eq!(p.graphic.character_name, "NpcSage");

    assert_eq!(
        p.commands[0],
        IrEventCommand::ShowMessage {
            lines: vec!["Hello Hero!".to_owned(), "Welcome to MD04.".to_owned()]
        }
    );
    assert_eq!(
        p.commands[1],
        IrEventCommand::ShowChoices {
            options: vec!["Yes".to_owned(), "No".to_owned()],
            cancel_mode: IrChoiceCancelMode::Disallow,
        }
    );
    assert_eq!(
        p.commands[3],
        IrEventCommand::ControlSwitch {
            switch_id: 3,
            op: IrSwitchOp::SetOn
        }
    );
    assert_eq!(
        p.commands[4],
        IrEventCommand::ControlVariable {
            variable_id: 2,
            op: IrVariableOp::Add,
            operand: IrVariableOperand::Constant(5)
        }
    );
    assert_eq!(p.commands[6], IrEventCommand::Wait { frames: 30 });
    assert_eq!(
        p.commands[9],
        IrEventCommand::TransferPlayer {
            map_id: 2,
            x: 4,
            y: 8,
            direction: 2
        }
    );
    assert!(matches!(
        p.commands[12],
        IrEventCommand::Unsupported { opcode: 99999, .. }
    ));

    let doc = IrDocument {
        ir_version: IR_SCHEMA_VERSION.to_owned(),
        source: IrProjectMetadata {
            project_id: "p".to_owned(),
            project_revision: "1".to_owned(),
            project_name: None,
            source_engine: "rpg_maker_2003".to_owned(),
            player_start: None,
            starting_party_actor_ids: vec![1],
        },
        maps: vec![IrMap {
            id: 1,
            name: "Map1".to_owned(),
            parent_id: None,
            kind: IrMapKind::Map,
            width: Some(20),
            height: Some(15),
            chipset_id: None,
            scroll_type: None,
            lower_layer: Vec::new(),
            upper_layer: Vec::new(),
            events: parsed,
        }],
        actors: Vec::new(),
        classes: Vec::new(),
        skills: Vec::new(),
        items: Vec::new(),
        states: Vec::new(),
        attributes: Vec::new(),
        animations: Vec::new(),
        enemies: Vec::new(),
        troops: Vec::new(),
        battler_animations: Vec::new(),
        chipsets: Vec::new(),
        common_events: Vec::new(),
        system: None,
        terrains: Vec::new(),
        vehicles: Vec::new(),
        terms: None,
        unknown_chunks: Vec::new(),
    };
    let diags = evaluate_compatibility(&doc);
    let unsupported_diag = diags
        .iter()
        .find(|d| d.code == "compat_unsupported_event_opcode")
        .expect("unsupported opcode diagnostic");
    assert!(unsupported_diag.message.contains("map_id=1"));
    assert!(unsupported_diag.message.contains("event_id=7"));
    assert!(unsupported_diag.message.contains("99999"));
}

#[test]
fn md04_02_events_ir_json_is_deterministic_and_hardware_agnostic() {
    let make_doc = |rev_pages: bool| {
        let p1 = IrEventPage {
            id: 1,
            condition: IrPageCondition::default(),
            graphic: IrNpcGraphic {
                character_name: "Guard".to_owned(),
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
                    lines: vec!["Pass the gate?".to_owned()],
                },
                IrEventCommand::ConditionalBranch {
                    condition: IrConditionKind::Switch {
                        switch_id: 1,
                        expected_on: true,
                    },
                    has_else: false,
                },
                IrEventCommand::EndBranch,
            ],
        };
        let p2 = IrEventPage {
            id: 2,
            condition: IrPageCondition {
                switch_a_id: Some(1),
                ..Default::default()
            },
            graphic: IrNpcGraphic::default(),
            trigger: IrEventTrigger::Autorun,
            layer: IrEventLayer::BelowPlayer,
            overlap_forbidden: false,
            move_route: None,
            commands: vec![IrEventCommand::End],
        };
        let pages = if rev_pages {
            vec![p2, p1]
        } else {
            vec![p1, p2]
        };
        IrDocument {
            ir_version: IR_SCHEMA_VERSION.to_owned(),
            source: IrProjectMetadata {
                project_id: "synth".to_owned(),
                project_revision: "1".to_owned(),
                project_name: Some("Quest".to_owned()),
                source_engine: "rpg_maker_2003".to_owned(),
                player_start: None,
                starting_party_actor_ids: vec![1],
            },
            maps: vec![IrMap {
                id: 1,
                name: "Town".to_owned(),
                parent_id: None,
                kind: IrMapKind::Map,
                width: Some(20),
                height: Some(15),
                chipset_id: None,
                scroll_type: None,
                lower_layer: Vec::new(),
                upper_layer: Vec::new(),
                events: vec![IrMapEvent {
                    id: 1,
                    name: "GateGuard".to_owned(),
                    x: 5,
                    y: 5,
                    pages,
                }],
            }],
            actors: Vec::new(),
            classes: Vec::new(),
            skills: Vec::new(),
            items: Vec::new(),
            states: Vec::new(),
            attributes: Vec::new(),
            animations: Vec::new(),
            enemies: Vec::new(),
            troops: Vec::new(),
            battler_animations: Vec::new(),
            chipsets: Vec::new(),
            common_events: Vec::new(),
            system: None,
            terrains: Vec::new(),
            vehicles: Vec::new(),
            terms: None,
            unknown_chunks: Vec::new(),
        }
    };

    let json_a = make_doc(false).to_deterministic_json().expect("json_a");
    let json_b = make_doc(true).to_deterministic_json().expect("json_b");
    assert_eq!(json_a, json_b);

    let lower = json_a.to_ascii_lowercase();
    for forbidden in [
        "vram",
        "vdp",
        "bg_a",
        "bg_b",
        "m68k",
        "z80",
        "sgdk",
        "cram",
        "dma",
        "mega drive",
    ] {
        assert!(
            !lower.contains(forbidden),
            "IR JSON must be hardware-agnostic, found '{forbidden}'"
        );
    }
}
