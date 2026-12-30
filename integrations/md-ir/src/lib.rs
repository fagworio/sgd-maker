pub mod compatibility;
pub mod lmu_events;
pub mod model;
pub mod reader;

pub use compatibility::evaluate_compatibility;
pub use lmu_events::parse_lmu_events;
pub use model::{
    IR_SCHEMA_VERSION, IrActor, IrAnimation, IrAnimationCellData, IrAnimationFrame,
    IrAnimationTiming, IrAttribute, IrAttributeKind, IrBattleCommand, IrBattlerAnimation,
    IrBattlerAnimationPose, IrBattlerAnimationWeapon, IrBundle, IrChipset, IrChoiceCancelMode,
    IrClass, IrCommonEvent, IrCompareOp, IrConditionKind, IrDiagnostic, IrDiagnosticSeverity,
    IrDocument, IrEnemy, IrEquipmentStats, IrEventCommand, IrEventLayer, IrEventPage,
    IrEventTrigger, IrInitialEquipment, IrItem, IrItemKind, IrLearnedSkill, IrMap, IrMapEvent,
    IrMapKind, IrMoveCommand, IrMoveRoute, IrMusic, IrNpcGraphic, IrPageCondition, IrPlayerStart,
    IrProjectMetadata, IrSkill, IrSound, IrStatCurves, IrState, IrSwitchOp, IrSystemConfig,
    IrTerms, IrTerrain, IrTroop, IrTroopMember, IrUnknownChunk, IrVariableOp, IrVariableOperand,
    IrVehicle, IrVehicleKind, rm2k3_exp_to_next_level,
};
pub use reader::{IrError, load_ir_from_project};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn minimal_fixture_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ci/minimal-lcf")
            .canonicalize()
            .expect("minimal-lcf fixture must exist")
    }

    fn snapshot_file_bytes(dir: &PathBuf) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(dir).expect("read fixture dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if path.is_file() {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .expect("utf8 filename")
                    .to_string();
                files.insert(name, fs::read(&path).expect("read file"));
            }
        }
        files
    }

    #[test]
    fn ir_serialization_is_deterministic_and_read_only() {
        let fixture = minimal_fixture_path();
        let before = snapshot_file_bytes(&fixture);

        let bundle_a = load_ir_from_project(&fixture).expect("first IR load");
        let bundle_b = load_ir_from_project(&fixture).expect("second IR load");

        let after = snapshot_file_bytes(&fixture);
        assert_eq!(before, after, "IR reader must never write to RM2K3 files");

        assert_eq!(bundle_a.document, bundle_b.document);
        let json_a = bundle_a
            .document
            .to_deterministic_json()
            .expect("serialize A");
        let json_b = bundle_b
            .document
            .to_deterministic_json()
            .expect("serialize B");
        assert_eq!(json_a, json_b, "IR JSON output must be byte-deterministic");

        assert_eq!(bundle_a.document.ir_version, IR_SCHEMA_VERSION);
        assert_eq!(bundle_a.document.source.source_engine, "rpg_maker_2003");
        assert_eq!(bundle_a.document.source.starting_party_actor_ids, vec![1]);
        assert!(!bundle_a.document.actors.is_empty());
        assert!(!bundle_a.document.items.is_empty());
        let sword = &bundle_a.document.items[0];
        assert_eq!(sword.name, "Iron Sword");
        assert_eq!(sword.kind, IrItemKind::Weapon);
        let stats = sword
            .equipment_stats
            .as_ref()
            .expect("weapon must populate equipment_stats");
        assert_eq!(stats.atk, 12);
        assert_eq!(stats.def, -2);
        assert!(stats.two_handed);
    }

    #[test]
    fn old_ir_metadata_uses_the_rm2k3_default_starting_party() {
        let metadata: IrProjectMetadata = serde_json::from_value(serde_json::json!({
            "project_id": "old-ir",
            "project_revision": "r1",
            "project_name": null,
            "source_engine": "rpg_maker_2003",
            "player_start": null
        }))
        .expect("backward-compatible metadata");

        assert_eq!(metadata.starting_party_actor_ids, vec![1]);
    }

    #[test]
    fn ir_model_is_decoupled_from_megadrive_hardware_terms() {
        let fixture = minimal_fixture_path();
        let bundle = load_ir_from_project(&fixture).expect("IR load");
        let json = bundle
            .document
            .to_deterministic_json()
            .expect("serialize IR")
            .to_lowercase();

        for forbidden in [
            "vram",
            "cram",
            "palette",
            "plane_a",
            "tileplane",
            "m68k",
            "sgdk",
        ] {
            assert!(
                !json.contains(forbidden),
                "hardware-specific term '{forbidden}' leaked into neutral IR"
            );
        }
    }

    #[test]
    fn compatibility_diagnostics_are_non_blocking() {
        let temp_dir = std::env::temp_dir().join(format!(
            "sgd-maker-md01-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(&temp_dir).expect("create temp dir");
        for entry in fs::read_dir(minimal_fixture_path()).expect("read minimal fixture") {
            let entry = entry.expect("entry");
            if entry.path().is_file() {
                fs::copy(entry.path(), temp_dir.join(entry.file_name())).expect("copy fixture");
            }
        }

        let mut bundle = load_ir_from_project(&temp_dir).expect("IR load");
        // Simulate a large roster and long item name; compatibility pass must emit diagnostics without failing.
        for extra_id in 2..=12 {
            bundle.document.actors.push(IrActor {
                id: extra_id,
                name: format!("Hero {extra_id}"),
                title: None,
                class_id: None,
                initial_level: Some(1),
                final_level: Some(99),
                character: None,
                character_index: None,
                face: None,
                battle_x: None,
                battle_y: None,
                battler_animation_id: None,
                initial_equipment: None,
                learned_skills: Vec::new(),
                face_index: None,
                ..Default::default()
            });
        }
        bundle.document.items.push(IrItem {
            id: 99,
            name: "VeryLongLegendaryBladeName".to_string(),
            description: None,
            kind: IrItemKind::Weapon,
            price: Some(100),
            uses: None,
            equipment_stats: None,
            occasion_field: None,
            occasion_battle: None,
            recover_hp: None,
            recover_hp_rate: None,
            recover_sp: None,
            recover_sp_rate: None,
            actor_set: Vec::new(),
            class_set: Vec::new(),
            state_set: Vec::new(),
        });
        let diags = evaluate_compatibility(&bundle.document);
        assert!(diags.iter().any(|d| d.code == "compat_actor_roster_large"));
        assert!(diags.iter().any(|d| d.code == "compat_item_name_length"));
        assert!(
            bundle.document.to_deterministic_json().is_ok(),
            "diagnostics must remain non-blocking"
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn ir_covers_all_five_equipment_slots_from_minimal_fixture() {
        let fixture = minimal_fixture_path();
        let bundle = load_ir_from_project(&fixture).expect("IR load");
        let expected = [
            (1, "Iron Sword", IrItemKind::Weapon, 12, -2, 0, 3, true),
            (2, "Oak Shield", IrItemKind::Shield, 0, 8, 0, -1, false),
            (3, "Chain Mail", IrItemKind::Armor, 0, 15, 4, -2, false),
            (4, "Iron Helm", IrItemKind::Helmet, 0, 6, 2, 0, false),
            (5, "Lucky Ring", IrItemKind::Accessory, 3, -1, 5, 7, false),
        ];
        for (id, name, kind, atk, def, spi, agi, two_handed) in expected {
            let item = bundle
                .document
                .items
                .iter()
                .find(|it| it.id == id)
                .unwrap_or_else(|| panic!("missing item id {id}"));
            assert_eq!(item.name, name);
            assert_eq!(item.kind, kind);
            let stats = item
                .equipment_stats
                .as_ref()
                .expect("equipment_stats must be present");
            assert_eq!(stats.atk, atk);
            assert_eq!(stats.def, def);
            assert_eq!(stats.spi, spi);
            assert_eq!(stats.agi, agi);
            assert_eq!(stats.two_handed, two_handed);
        }
    }

    #[test]
    fn ir_rejects_missing_project_and_loads_qa_fixture_read_only() {
        let missing = PathBuf::from("/tmp/sgd-maker-nonexistent-project-md02");
        assert!(load_ir_from_project(&missing).is_err());

        if let Ok(home) = std::env::var("HOME") {
            let qa_fixture =
                PathBuf::from(home).join(".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture");
            if qa_fixture.is_dir() {
                let before = snapshot_file_bytes(&qa_fixture);
                let bundle = load_ir_from_project(&qa_fixture).expect("QA fixture IR load");
                let after = snapshot_file_bytes(&qa_fixture);
                assert_eq!(before, after, "QA fixture must remain untouched");
                assert!(
                    !bundle.document.chipsets.is_empty(),
                    "QA fixture IR must expose parsed ChipSet records"
                );
                assert!(
                    bundle.document.common_events.iter().any(|ce| ce.id == 20),
                    "QA fixture IR must expose CommonEvent id=20"
                );
                assert!(
                    bundle.document.system.is_some(),
                    "QA fixture IR must expose System config"
                );
                assert!(
                    !bundle.document.terrains.is_empty(),
                    "QA fixture IR must expose Terrain records"
                );
                assert_eq!(
                    bundle.document.vehicles.len(),
                    3,
                    "QA fixture IR must expose Boat, Ship and Airship vehicles"
                );
                assert!(
                    bundle.document.terms.is_some(),
                    "QA fixture IR must expose Terms vocabulary"
                );
                let map2 = bundle
                    .document
                    .maps
                    .iter()
                    .find(|m| m.id == 2)
                    .expect("QA fixture Map0002");
                assert_eq!(
                    map2.lower_layer.len(),
                    (map2.width.unwrap_or(0) * map2.height.unwrap_or(0)) as usize
                );
                assert_eq!(
                    map2.upper_layer.len(),
                    (map2.width.unwrap_or(0) * map2.height.unwrap_or(0)) as usize
                );
                assert!(
                    !bundle.document.animations.is_empty(),
                    "QA fixture IR must retain common battle-animation records"
                );
                assert!(
                    bundle.document.animations.iter().any(|animation| animation
                        .frames
                        .iter()
                        .any(|frame| !frame.cells.is_empty())),
                    "QA fixture IR must retain animation cells for at least one frame"
                );
                for kind in [
                    IrItemKind::Weapon,
                    IrItemKind::Shield,
                    IrItemKind::Armor,
                    IrItemKind::Helmet,
                    IrItemKind::Accessory,
                ] {
                    assert!(
                        bundle.document.items.iter().any(|i| i.kind == kind),
                        "QA fixture IR missing equipment kind {kind:?}"
                    );
                }
            }
        }
    }
}
