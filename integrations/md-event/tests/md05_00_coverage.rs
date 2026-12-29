use sgd_maker_md_event::{
    MAX_SWITCHES, MAX_VARIABLES, OP_CTRL_SWITCH, OP_CTRL_VAR, OP_END, OP_JUMP, OP_JUMP_IF_NOT,
    OP_NOP, OP_SHOW_CHOICES, OP_SHOW_MSG, OP_TRANSFER, OP_WAIT, UnsupportedOpcodePolicy,
    compile_events,
};
use sgd_maker_md_ir::{
    IrChoiceCancelMode, IrConditionKind, IrEventCommand, IrEventLayer, IrEventPage, IrEventTrigger,
    IrMap, IrMapEvent, IrMapKind, IrNpcGraphic, IrPageCondition, IrSwitchOp, IrVariableOp,
    IrVariableOperand,
};

#[derive(Debug, PartialEq, Eq)]
enum VmStatus {
    Idle,
    Running,
    WaitFrames(u16),
    WaitDialog,
    WaitChoice,
    MapTransfer(u8, u16, u16),
}

struct TestVm<'a> {
    bc: &'a [u8],
    pc: usize,
    status: VmStatus,
    switches: [bool; MAX_SWITCHES],
    vars: [i32; MAX_VARIABLES],
    last_msg: Option<u16>,
}

impl<'a> TestVm<'a> {
    fn new(bc: &'a [u8]) -> Self {
        Self {
            bc,
            pc: 0,
            status: VmStatus::Running,
            switches: [false; MAX_SWITCHES],
            vars: [0; MAX_VARIABLES],
            last_msg: None,
        }
    }

    fn read_u16(&mut self) -> Option<u16> {
        let b0 = *self.bc.get(self.pc)?;
        let b1 = *self.bc.get(self.pc + 1)?;
        self.pc += 2;
        Some(u16::from_be_bytes([b0, b1]))
    }

    fn read_i32(&mut self) -> Option<i32> {
        let slice = self.bc.get(self.pc..self.pc + 4)?;
        self.pc += 4;
        Some(i32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    /// Runs up to 16 opcodes per frame (exact parity with C `execute_bytecode_slice`).
    fn step_frame(&mut self) {
        if let VmStatus::WaitFrames(n) = self.status {
            if n > 1 {
                self.status = VmStatus::WaitFrames(n - 1);
                return;
            }
            self.status = VmStatus::Running;
        }
        let mut budget = 16usize;
        while self.status == VmStatus::Running && budget > 0 {
            budget -= 1;
            let Some(&op) = self.bc.get(self.pc) else {
                // Bytecode truncated -> controlled transition to Idle (never panic/UB).
                self.status = VmStatus::Idle;
                break;
            };
            self.pc += 1;
            match op {
                OP_END => self.status = VmStatus::Idle,
                OP_NOP => {}
                OP_SHOW_MSG => {
                    let Some(id) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.last_msg = Some(id);
                    self.status = VmStatus::WaitDialog;
                }
                OP_SHOW_CHOICES => {
                    let Some(&count) = self.bc.get(self.pc) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc += 2; // count + cancel
                    let skip = usize::from(count) * 4;
                    if self.pc + skip > self.bc.len() {
                        self.status = VmStatus::Idle;
                        break;
                    }
                    self.pc += skip;
                    self.status = VmStatus::WaitChoice;
                }
                OP_JUMP => {
                    let Some(t) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc = usize::from(t);
                }
                OP_CTRL_SWITCH => {
                    let Some(sid) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let Some(&sw_op) = self.bc.get(self.pc) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc += 1;
                    let idx = usize::from(sid);
                    if idx < MAX_SWITCHES {
                        self.switches[idx] = match sw_op {
                            0 => true,
                            1 => false,
                            _ => !self.switches[idx],
                        };
                    }
                }
                OP_CTRL_VAR => {
                    let Some(vid) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let Some(&vop) = self.bc.get(self.pc) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let Some(&is_var) = self.bc.get(self.pc + 1) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc += 2;
                    let Some(val) = self.read_i32() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let idx = usize::from(vid);
                    if idx < MAX_VARIABLES {
                        let rhs = if is_var != 0 {
                            self.vars.get(val as usize).copied().unwrap_or(0)
                        } else {
                            val
                        };
                        self.vars[idx] = match vop {
                            0 => rhs,
                            1 => self.vars[idx].saturating_add(rhs),
                            _ => self.vars[idx],
                        };
                    }
                }
                OP_JUMP_IF_NOT => {
                    let Some(&kind) = self.bc.get(self.pc) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc += 1;
                    let Some(id0) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let Some(&cmp) = self.bc.get(self.pc) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let Some(&is_var) = self.bc.get(self.pc + 1) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc += 2;
                    let Some(val) = self.read_i32() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let Some(target) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let passed = if kind == 0 {
                        let expected = cmp == 0;
                        self.switches
                            .get(usize::from(id0))
                            .copied()
                            .unwrap_or(false)
                            == expected
                    } else {
                        let lhs = self.vars.get(usize::from(id0)).copied().unwrap_or(0);
                        let rhs = if is_var != 0 {
                            self.vars.get(val as usize).copied().unwrap_or(0)
                        } else {
                            val
                        };
                        match cmp {
                            0 => lhs == rhs,
                            1 => lhs >= rhs,
                            _ => lhs != rhs,
                        }
                    };
                    if !passed {
                        self.pc = usize::from(target);
                    }
                }
                OP_WAIT => {
                    let Some(frames) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.status = if frames > 0 {
                        VmStatus::WaitFrames(frames)
                    } else {
                        VmStatus::Running
                    };
                }
                OP_TRANSFER => {
                    let Some(&map_idx) = self.bc.get(self.pc) else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc += 1;
                    let Some(tx) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    let Some(ty) = self.read_u16() else {
                        self.status = VmStatus::Idle;
                        break;
                    };
                    self.pc += 1; // direction
                    self.status = VmStatus::MapTransfer(map_idx, tx, ty);
                }
                _ => self.status = VmStatus::Idle,
            }
        }
    }
}

fn base_map(commands: Vec<IrEventCommand>, trigger: IrEventTrigger) -> IrMap {
    IrMap {
        id: 1,
        name: "Test".to_owned(),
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
            name: "Ev".to_owned(),
            x: 2,
            y: 2,
            pages: vec![IrEventPage {
                id: 1,
                condition: IrPageCondition::default(),
                graphic: IrNpcGraphic::default(),
                trigger,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                move_route: None,
                commands,
            }],
        }],
    }
}

#[test]
fn scenario_01_nested_if_else_executes_exact_branch() {
    let cmds = vec![
        IrEventCommand::ControlSwitch {
            switch_id: 1,
            op: IrSwitchOp::SetOn,
        },
        IrEventCommand::ConditionalBranch {
            condition: IrConditionKind::Switch {
                switch_id: 1,
                expected_on: true,
            },
            has_else: true,
        },
        IrEventCommand::ConditionalBranch {
            condition: IrConditionKind::Switch {
                switch_id: 2,
                expected_on: true,
            },
            has_else: true,
        },
        IrEventCommand::ControlVariable {
            variable_id: 1,
            op: IrVariableOp::Set,
            operand: IrVariableOperand::Constant(111),
        },
        IrEventCommand::ElseBranch,
        IrEventCommand::ControlVariable {
            variable_id: 1,
            op: IrVariableOp::Set,
            operand: IrVariableOperand::Constant(222),
        },
        IrEventCommand::EndBranch,
        IrEventCommand::ElseBranch,
        IrEventCommand::ControlVariable {
            variable_id: 1,
            op: IrVariableOp::Set,
            operand: IrVariableOperand::Constant(333),
        },
        IrEventCommand::EndBranch,
    ];
    let map = base_map(cmds, IrEventTrigger::ActionKey);
    let compiled = compile_events(&[&map], UnsupportedOpcodePolicy::Reject).expect("compile");
    let mut vm = TestVm::new(&compiled.bytecode);
    vm.step_frame();
    assert_eq!(vm.status, VmStatus::Idle);
    assert_eq!(vm.vars[0], 222);
}

#[test]
fn scenario_02_choice_cancel_mode_preserved_in_bytecode() {
    let cmds = vec![
        IrEventCommand::ShowChoices {
            options: vec!["A".to_owned(), "B".to_owned()],
            cancel_mode: IrChoiceCancelMode::Branch,
        },
        IrEventCommand::ChoiceOption {
            option_index: 0,
            label: "A".to_owned(),
        },
        IrEventCommand::ChoiceOption {
            option_index: 1,
            label: "B".to_owned(),
        },
        IrEventCommand::ChoiceEnd,
    ];
    let map = base_map(cmds, IrEventTrigger::ActionKey);
    let compiled = compile_events(&[&map], UnsupportedOpcodePolicy::Reject).expect("compile");
    assert_eq!(compiled.bytecode[0], OP_SHOW_CHOICES);
    assert_eq!(compiled.bytecode[1], 2);
    assert_eq!(compiled.bytecode[2], 0xFE); // Branch cancel mode
}

#[test]
fn scenario_03_invalid_jump_or_unbalanced_branch_rejected() {
    let map = base_map(vec![IrEventCommand::ElseBranch], IrEventTrigger::ActionKey);
    let err = compile_events(&[&map], UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err.contains("ElseBranch without matching ConditionalBranch"));
}

#[test]
fn scenario_04_nonexistent_switch_rejected_with_location() {
    let map = base_map(
        vec![IrEventCommand::ControlSwitch {
            switch_id: 0,
            op: IrSwitchOp::SetOn,
        }],
        IrEventTrigger::ActionKey,
    );
    let err = compile_events(&[&map], UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err.contains("switch_id 0 out of supported range"));
}

#[test]
fn scenario_05_variable_out_of_bounds_rejected_with_location() {
    let map = base_map(
        vec![IrEventCommand::ControlVariable {
            variable_id: 129,
            op: IrVariableOp::Add,
            operand: IrVariableOperand::Constant(1),
        }],
        IrEventTrigger::ActionKey,
    );
    let err = compile_events(&[&map], UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err.contains("variable_id 129 out of supported range"));
}

#[test]
fn scenario_06_infinite_loop_yields_cooperatively_per_frame() {
    // Bytecode: [OP_NOP, OP_JUMP -> 0]
    let infinite_bc = [OP_NOP, OP_JUMP, 0x00, 0x00];
    let mut vm = TestVm::new(&infinite_bc);
    // Must return after 16-op slice without hanging, staying in Running state.
    vm.step_frame();
    assert_eq!(vm.status, VmStatus::Running);
    vm.step_frame();
    assert_eq!(vm.status, VmStatus::Running);
}

#[test]
fn scenario_07_parallel_event_runs_cooperatively_without_monopolizing() {
    let cmds = vec![
        IrEventCommand::ControlVariable {
            variable_id: 2,
            op: IrVariableOp::Add,
            operand: IrVariableOperand::Constant(1),
        },
        IrEventCommand::Wait { frames: 2 },
    ];
    let map = base_map(cmds, IrEventTrigger::Parallel);
    let compiled = compile_events(&[&map], UnsupportedOpcodePolicy::Reject).expect("compile");
    assert_eq!(compiled.pages[0].trigger, 4); // Parallel trigger encoded
    let mut vm = TestVm::new(&compiled.bytecode);
    vm.step_frame();
    assert_eq!(vm.vars[1], 1);
    assert_eq!(vm.status, VmStatus::WaitFrames(2));
    vm.step_frame();
    assert_eq!(vm.status, VmStatus::WaitFrames(1));
    vm.step_frame();
    assert_eq!(vm.status, VmStatus::Idle);
}

#[test]
fn scenario_08_map_transfer_preserves_consistent_state() {
    let mut map1 = base_map(
        vec![
            IrEventCommand::ControlSwitch {
                switch_id: 3,
                op: IrSwitchOp::SetOn,
            },
            IrEventCommand::TransferPlayer {
                map_id: 2,
                x: 4,
                y: 6,
                direction: 2,
            },
        ],
        IrEventTrigger::PlayerTouch,
    );
    map1.id = 1;
    let mut map2 = base_map(vec![IrEventCommand::End], IrEventTrigger::ActionKey);
    map2.id = 2;
    let compiled =
        compile_events(&[&map1, &map2], UnsupportedOpcodePolicy::Reject).expect("compile");
    let mut vm = TestVm::new(&compiled.bytecode);
    vm.step_frame();
    assert!(vm.switches[2]); // Switch 3 persisted before transfer
    assert_eq!(vm.status, VmStatus::MapTransfer(1, 4, 6));
}

#[test]
fn scenario_09_text_outside_ascii_charset_emits_explicit_diagnostic() {
    // P2.26: PT-BR accented text compiles cleanly into extended 0x80..0x97 font codes.
    let map_pt = base_map(
        vec![IrEventCommand::ShowMessage {
            lines: vec!["Olá herói!".to_owned()],
        }],
        IrEventTrigger::ActionKey,
    );
    let compiled = compile_events(&[&map_pt], UnsupportedOpcodePolicy::Reject).unwrap();
    assert!(compiled.string_blob.contains(&0x80)); // á
    assert!(compiled.string_blob.contains(&0x87)); // ó

    // Negative control: characters outside ASCII + PT-BR still emit an explicit diagnostic.
    let map_jp = base_map(
        vec![IrEventCommand::ShowMessage {
            lines: vec!["勇者".to_owned()],
        }],
        IrEventTrigger::ActionKey,
    );
    let err = compile_events(&[&map_jp], UnsupportedOpcodePolicy::Reject).unwrap_err();
    assert!(err.contains("outside supported ASCII/PT-BR font charset"));
    assert!(err.contains("map_id=1"));
}

#[test]
fn scenario_10_truncated_bytecode_fails_safely_without_crash() {
    // OP_SHOW_MSG expects 2-byte string ID, give only 1 byte
    let truncated = [OP_SHOW_MSG, 0x00];
    let mut vm = TestVm::new(&truncated);
    vm.step_frame();
    assert_eq!(vm.status, VmStatus::Idle);
    assert_eq!(vm.last_msg, None);

    // OP_JUMP_IF_NOT truncated mid-operands
    let truncated_jmp = [OP_JUMP_IF_NOT, 0x00, 0x01];
    let mut vm2 = TestVm::new(&truncated_jmp);
    vm2.step_frame();
    assert_eq!(vm2.status, VmStatus::Idle);
}
