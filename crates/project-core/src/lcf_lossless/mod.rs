//! Experimental in-memory LCF edits for RPG Maker 2003.
//!
//! This module never writes files and is not exposed through the CLI, MCP, or bridge.
//! The caller must provide the project's text encoding explicitly and keep the output
//! in a disposable copy until editor/Test Play homologation is complete.

pub mod codec;
pub mod database;
pub mod ldb;
pub mod lmt;
pub mod lmu;

pub use codec::LosslessEditError;
pub use database::{
    ATTRIBUTE_DEFAULT_PROFILE, AnimationCellScalar, AnimationTimingScalar,
    BATTLER_ANIMATION_SPEEDS, CLASS_BATTLE_COMMAND_SLOTS, CLASS_DEFAULT_BATTLE_COMMANDS,
    CLASS_DEFAULT_PROFILE, DEFAULT_WEAPON_HIT, ENEMY_DEFAULT_PROFILE, EquipmentStats,
    MAX_ATTRIBUTE_COUNT, MAX_ATTRIBUTE_NAME_BYTES, MAX_ATTRIBUTE_RATE, MAX_CLASS_COUNT,
    MAX_CLASS_EXP_VALUE, MAX_CLASS_NAME_BYTES, MAX_ENEMY_BATTLER_HUE, MAX_ENEMY_BATTLER_NAME_BYTES,
    MAX_ENEMY_COUNT, MAX_ENEMY_HP, MAX_ENEMY_NAME_BYTES, MAX_ENEMY_REWARD, MAX_ENEMY_SP,
    MAX_ENEMY_STAT, MAX_EQUIPMENT_STAT, MAX_ITEM_COUNT, MAX_ITEM_DESCRIPTION_BYTES,
    MAX_ITEM_NAME_BYTES, MAX_ITEM_PRICE, MAX_ITEM_RECOVER_HP, MAX_ITEM_RECOVER_HP_RATE,
    MAX_ITEM_RECOVER_SP, MAX_ITEM_RECOVER_SP_RATE, MAX_ITEM_USES, MAX_ITEM_WEAPON_ANIMATION_ID,
    MAX_PERCENT_RATE, MAX_RANGED_TARGET, MAX_RANGED_TRAJECTORY, MAX_STATE_COUNT,
    MAX_STATE_MESSAGE_BYTES, MAX_STATE_NAME_BYTES, MAX_TROOP_COUNT, MAX_TROOP_MEMBERS,
    MAX_TROOP_MESSAGE_LINE_BYTES, MAX_TROOP_NAME_BYTES, MAX_TROOP_PAGES, MAX_TROOP_X, MAX_TROOP_Y,
    MAX_WEAPON_SP_COST, MIN_EQUIPMENT_STAT, NewDatabaseAttribute, NewDatabaseClass,
    NewDatabaseEnemy, NewDatabaseEnemyAction, NewDatabaseItem, NewDatabaseItemKind,
    NewDatabaseSkill, NewDatabaseState, NewDatabaseTroop, NewDatabaseTroopCommand,
    NewDatabaseTroopMember, NewDatabaseTroopPage, NewDatabaseTroopPageCondition, ProtectiveSlot,
    STATE_DEFAULT_PROFILE, TROOP_DEFAULT_PROFILE, append_database_attribute, append_database_class,
    append_database_enemy, append_database_item, append_database_skill, append_database_state,
    append_database_troop, database_attribute_record_count, database_class_record_count,
    database_enemy_record_count, database_item_record_count, database_skill_record_count,
    database_state_record_count, database_troop_record_count, replace_actor_battler_animation,
    replace_animation_cell_scalar, replace_animation_frame_sequence,
    replace_animation_timing_scalar, replace_battler_animation_speed, replace_enemy_battler_hue,
    replace_item_weapon_animation_id, validate_class_parameter_curves,
};
pub use ldb::{
    ActorInitialEquipment, ActorParameterCurves, ActorSkillLearning, DatabaseActorGraphic,
    NewDatabaseActor, append_database_actor, database_actor_record_count,
    replace_actor_battler_graphic, replace_actor_name_ascii, replace_actor_name_windows_1252,
    replace_battler_animation_pose_graphic,
};
pub use lmu::{
    NewNpcEvent, NpcChoice, NpcChoiceCancelBehavior, NpcChoiceCommand, NpcCommand, NpcMovement,
    NpcMovementRoute, NpcPageCondition, NpcPageSpec, NpcRouteCommand, NpcTrigger,
    NpcVariableComparison, NpcVariableOperation, append_npc_event, append_npc_event_with_pages,
    replace_event_message_line,
};

#[cfg(test)]
pub(crate) mod tests {
    use super::codec::*;
    use super::database::animation::*;
    use super::database::battler_animation::{
        replace_actor_battler_animation, replace_battler_animation_speed,
    };
    use super::database::enemy::{database_enemy_record_count, replace_enemy_battler_hue};
    use super::database::skill::*;
    use super::ldb::*;
    use super::lmu::*;
    use crate::lcf_audit;
    use crate::lcf_binary::{encode_varint, read_varint};
    use encoding_rs::Encoding;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    fn chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut result = encode_varint(id);
        result.extend(encode_varint(payload.len() as u32));
        result.extend_from_slice(payload);
        result
    }

    fn object(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut result = chunks.concat();
        result.push(0);
        result
    }

    pub(crate) fn ldb_fixture(actor_id: u32, actor_name: &[u8]) -> Vec<u8> {
        let actor = object(&[
            chunk(0x01, actor_name),
            chunk(0x02, b"QA actor"),
            chunk(0x7e, b"actor-extension"),
        ]);
        let mut actors = encode_varint(1);
        actors.extend(encode_varint(actor_id));
        actors.extend(actor);
        let database = object(&[chunk(0x0b, &actors), chunk(0x7f, b"database-extension")]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    pub(crate) fn ldb_enemy_fixture(enemy_id: u32, hue: u16) -> Vec<u8> {
        let enemy = object(&[
            chunk(0x01, b"QA enemy"),
            chunk(0x02, b"Monster1"),
            chunk(0x03, &encode_varint(u32::from(hue))),
            chunk(0x7e, b"enemy-extension-preserve-me"),
        ]);
        let mut enemies = encode_varint(1);
        enemies.extend(encode_varint(enemy_id));
        enemies.extend(enemy);
        let database = object(&[
            chunk(0x0e, &enemies),
            chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    pub(crate) fn ldb_battler_animation_fixture(battler_animation_id: u32, speed: i32) -> Vec<u8> {
        let battler_animation = object(&[
            chunk(0x01, b"QA battler animation"),
            chunk(0x02, &encode_varint(speed as u32)),
            chunk(0x0a, &[0]),
            chunk(0x0b, &[0]),
            chunk(0x7e, b"battler-animation-extension-preserve-me"),
        ]);
        let mut battler_animations = encode_varint(1);
        battler_animations.extend(encode_varint(battler_animation_id));
        battler_animations.extend(battler_animation);
        let database = object(&[
            chunk(0x20, &battler_animations),
            chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    pub(crate) fn ldb_actor_battler_animation_fixture(
        actor_id: u32,
        battler_animation_id: u32,
    ) -> Vec<u8> {
        let actor = object(&[
            chunk(0x01, b"QA actor"),
            chunk(0x3e, &encode_varint(battler_animation_id)),
            chunk(0x7e, b"actor-extension-preserve-me"),
        ]);
        let mut actors = encode_varint(1);
        actors.extend(encode_varint(actor_id));
        actors.extend(actor);
        let database = object(&[
            chunk(0x0b, &actors),
            chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    pub(crate) fn ldb_weapon_item_animation_fixture(
        item_id: u32,
        weapon_animation_id: i32,
    ) -> Vec<u8> {
        let item = object(&[
            chunk(0x01, b"QA weapon"),
            chunk(0x03, &encode_varint(1)),
            chunk(0x45, &encode_varint(weapon_animation_id as u32)),
            chunk(0x7e, b"weapon-item-extension-preserve-me"),
        ]);
        let mut items = encode_varint(1);
        items.extend(encode_varint(item_id));
        items.extend(item);
        let database = object(&[
            chunk(0x0d, &items),
            chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    pub(crate) fn ldb_battler_pose_graphic_fixture() -> Vec<u8> {
        let pose = object(&[
            chunk(0x01, b"Idle"),
            chunk(0x02, b"People2"),
            chunk(0x03, &encode_varint(3)),
            chunk(0x04, &encode_varint(1)),
            chunk(0x05, &encode_varint(6)),
            chunk(0x7d, b"pose-extension-preserve-me"),
        ]);
        let mut poses = encode_varint(1);
        poses.extend(encode_varint(1));
        poses.extend(pose);
        let battler_animation = object(&[
            chunk(0x01, b"QA battler animation"),
            chunk(0x02, &encode_varint(20)),
            chunk(0x0a, &poses),
            chunk(0x0b, &[0]),
            chunk(0x7e, b"battler-animation-extension-preserve-me"),
        ]);
        let mut battler_animations = encode_varint(1);
        battler_animations.extend(encode_varint(1));
        battler_animations.extend(battler_animation);
        let database = object(&[
            chunk(0x20, &battler_animations),
            chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    pub(crate) fn ldb_animation_fixture() -> Vec<u8> {
        let cell = object(&[
            chunk(0x01, &[1]),
            chunk(0x02, &[1]),
            chunk(0x03, &encode_varint(10)),
            chunk(0x04, &encode_varint((-12_i32) as u32)),
            chunk(0x05, &encode_varint(100)),
            chunk(0x7e, b"cell-extension-preserve-me"),
        ]);
        let mut cells = encode_varint(1);
        cells.extend(encode_varint(1));
        cells.extend(cell);
        let frame = object(&[
            chunk(0x01, &cells),
            chunk(0x7d, b"frame-extension-preserve-me"),
        ]);
        let frame2 = object(&[
            chunk(0x02, b"second-frame-payload"),
            chunk(0x7d, b"second-frame-extension-preserve-me"),
        ]);
        let mut frames = encode_varint(2);
        frames.extend(encode_varint(1));
        frames.extend(frame);
        frames.extend(encode_varint(2));
        frames.extend(frame2);
        let sound = object(&[
            chunk(0x01, b"QA SE"),
            chunk(0x03, &encode_varint(80)),
            chunk(0x04, &encode_varint(100)),
            chunk(0x05, &encode_varint(50)),
            chunk(0x7a, b"sound-extension-preserve-me"),
        ]);
        let timing = object(&[
            chunk(0x01, &encode_varint(1)),
            chunk(0x02, &sound),
            chunk(0x03, &encode_varint(2)),
            chunk(0x04, &encode_varint(200)),
            chunk(0x05, &encode_varint(100)),
            chunk(0x06, &encode_varint(50)),
            chunk(0x07, &encode_varint(4)),
            chunk(0x08, &encode_varint(2)),
            chunk(0x79, b"timing-extension-preserve-me"),
        ]);
        let mut timings = encode_varint(1);
        timings.extend(encode_varint(1));
        timings.extend(timing);
        let animation = object(&[
            chunk(0x01, b"Animation"),
            chunk(0x06, &timings),
            chunk(0x0c, &frames),
            chunk(0x7c, b"animation-extension-preserve-me"),
        ]);
        let mut animations = encode_varint(1);
        animations.extend(encode_varint(1));
        animations.extend(animation);
        let database = object(&[
            chunk(0x13, &animations),
            chunk(0x7b, b"database-extension-preserve-me"),
        ]);
        let mut bytes = encode_varint(b"LcfDataBase".len() as u32);
        bytes.extend_from_slice(b"LcfDataBase");
        bytes.extend(database);
        bytes
    }

    fn text_command(code: u32, text: &[u8]) -> Vec<u8> {
        let mut command = encode_varint(code);
        command.extend(encode_varint(0));
        command.extend(encode_varint(text.len() as u32));
        command.extend_from_slice(text);
        command.extend(encode_varint(0));
        command
    }

    fn lmu_fixture(message: &[u8]) -> Vec<u8> {
        let mut commands = text_command(10_110, b"");
        commands.extend(text_command(MESSAGE_LINE_CODE, message));
        commands.extend(EVENT_COMMAND_TERMINATOR);

        let page = object(&[
            chunk(
                0x02,
                &object(&[
                    chunk(0x01, &encode_varint(0)),
                    chunk(0x07, &encode_varint(1)),
                ]),
            ),
            chunk(0x15, b"Hero1"),
            chunk(0x16, &encode_varint(0)),
            chunk(0x17, &encode_varint(2)),
            chunk(0x18, &encode_varint(1)),
            chunk(0x19, &encode_varint(0)),
            chunk(0x1f, &encode_varint(0)),
            chunk(0x20, &encode_varint(3)),
            chunk(0x21, &encode_varint(0)),
            chunk(0x22, &encode_varint(1)),
            chunk(0x23, &encode_varint(0)),
            chunk(0x24, &encode_varint(0)),
            chunk(0x25, &encode_varint(3)),
            chunk(0x33, &encode_varint(commands.len() as u32)),
            chunk(0x34, &commands),
            chunk(0x7b, b"page-extension"),
        ]);
        let mut page_array = encode_varint(1);
        page_array.extend(encode_varint(1));
        page_array.extend(page);
        let event = object(&[
            chunk(0x01, b"Guardiao"),
            chunk(0x02, &encode_varint(2)),
            chunk(0x03, &encode_varint(3)),
            chunk(0x05, &page_array),
            chunk(0x7c, b"event-extension"),
        ]);
        let mut event_array = encode_varint(1);
        event_array.extend(encode_varint(7));
        event_array.extend(event);
        let map = object(&[
            chunk(0x01, &encode_varint(1)),
            chunk(0x47, &[0; 200]),
            chunk(0x48, &[0; 200]),
            chunk(0x51, &event_array),
            chunk(0x7d, b"root-extension"),
        ]);
        let mut result = encode_varint(10);
        result.extend_from_slice(b"LcfMapUnit");
        result.extend(map);
        result
    }

    pub(crate) fn fixture_lmu_for_changeset() -> Vec<u8> {
        lmu_fixture(b"Ol\xe1, viajante")
    }

    fn unique_temp_directory() -> PathBuf {
        let index = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("sgd-maker-lossless-{}-{index}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn byte_identical_text_is_a_binary_noop() {
        let original = lmu_fixture(b"Ol\xe1, viajante");
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Olá, viajante", "windows-1252")
                .unwrap();
        assert_eq!(rewritten, original);
    }

    #[test]
    fn actor_name_ascii_replacement_preserves_unknown_ldb_chunks() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);

        let rewritten = replace_actor_name_ascii(&original, 1, "Brian", "Explorador Q").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Explorador Q"
        );
        assert_eq!(after.status, "ok");
        assert_eq!(after.format.as_deref(), Some("ldb"));
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
        assert_eq!(
            before
                .chunks
                .iter()
                .filter(|chunk| !chunk.recognized)
                .count(),
            2
        );
        assert_eq!(
            after
                .chunks
                .iter()
                .filter(|chunk| !chunk.recognized)
                .count(),
            2
        );
        for unknown_path in [
            "Database.actors[id=1].Actor.unknown_0x7e",
            "Database.unknown_0x7f",
        ] {
            assert_eq!(
                unique_chunk(&before, unknown_path).unwrap().payload_sha256,
                unique_chunk(&after, unknown_path).unwrap().payload_sha256
            );
        }
    }

    #[test]
    fn animation_cell_scalar_replacement_preserves_unknown_chunks_and_rebuilds_arrays() {
        let original = ldb_animation_fixture();
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        assert_eq!(before.format.as_deref(), Some("ldb"));

        let rewritten =
            replace_animation_cell_scalar(&original, 1, 1, 1, AnimationCellScalar::X, 10, 300)
                .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert_eq!(after.format.as_deref(), Some("ldb"));

        let field_path = "Database.animations[id=1].Animation.frames[id=1].AnimationFrame.cells[id=1].AnimationCellData.x";
        let field = unique_chunk(&after, field_path).unwrap();
        let mut cursor = field.payload_offset;
        assert_eq!(
            read_varint(&rewritten, &mut cursor, rewritten.len()).unwrap() as i32,
            300
        );
        assert_eq!(cursor, field.payload_offset + field.size);

        for path in [
            "Database.animations[id=1].Animation.frames[id=1].AnimationFrame.cells[id=1].AnimationCellData.unknown_0x7e",
            "Database.animations[id=1].Animation.frames[id=1].AnimationFrame.unknown_0x7d",
            "Database.animations[id=1].Animation.unknown_0x7c",
            "Database.unknown_0x7b",
        ] {
            let old = unique_chunk(&before, path).unwrap();
            let new = unique_chunk(&after, path).unwrap();
            assert_eq!(
                &original[old.payload_offset..old.payload_offset + old.size],
                &rewritten[new.payload_offset..new.payload_offset + new.size],
                "unknown chunk changed at {path}"
            );
        }

        let shortened =
            replace_animation_cell_scalar(&rewritten, 1, 1, 1, AnimationCellScalar::X, 300, 10)
                .unwrap();
        let shortened_report = lcf_audit::audit_bytes(&shortened);
        assert_eq!(shortened_report.status, "ok");
        assert_eq!(shortened_report.format.as_deref(), Some("ldb"));
        let shortened_field = unique_chunk(&shortened_report, field_path).unwrap();
        let mut shortened_cursor = shortened_field.payload_offset;
        assert_eq!(
            read_varint(&shortened, &mut shortened_cursor, shortened.len()).unwrap() as i32,
            10
        );
    }

    #[test]
    fn animation_cell_scalar_replacement_rejects_stale_expected_value_and_missing_ids() {
        let original = ldb_animation_fixture();
        let stale =
            replace_animation_cell_scalar(&original, 1, 1, 1, AnimationCellScalar::X, 11, 12)
                .unwrap_err();
        assert_eq!(stale.code, "animation_cell_expected_value_mismatch");

        let missing =
            replace_animation_cell_scalar(&original, 1, 2, 1, AnimationCellScalar::X, 10, 12)
                .unwrap_err();
        assert_eq!(missing.code, "target_record_not_found");
    }

    #[test]
    fn animation_frame_sequence_reorders_opaque_records_and_preserves_unknown_chunks() {
        let original = ldb_animation_fixture();
        let before = lcf_audit::audit_bytes(&original);
        let first_frame_path = "Database.animations[id=1].Animation.frames[id=1].AnimationFrame";
        let second_frame_path = "Database.animations[id=1].Animation.frames[id=2].AnimationFrame";
        let first = unique_chunk(&before, &format!("{first_frame_path}.cells")).unwrap();
        let second = unique_chunk(&before, &format!("{second_frame_path}.unknown_0x2")).unwrap();
        let first_payload = &original[first.payload_offset..first.payload_offset + first.size];
        let second_payload = &original[second.payload_offset..second.payload_offset + second.size];

        let rewritten = replace_animation_frame_sequence(&original, 1, &[1, 2], &[2, 1]).unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        let moved_second = unique_chunk(
            &after,
            "Database.animations[id=1].Animation.frames[id=1].AnimationFrame.unknown_0x2",
        )
        .unwrap();
        let moved_first = unique_chunk(
            &after,
            "Database.animations[id=1].Animation.frames[id=2].AnimationFrame.cells",
        )
        .unwrap();
        assert_eq!(
            &rewritten
                [moved_second.payload_offset..moved_second.payload_offset + moved_second.size],
            second_payload
        );
        assert_eq!(
            &rewritten[moved_first.payload_offset..moved_first.payload_offset + moved_first.size],
            first_payload
        );

        assert_eq!(
            replace_animation_frame_sequence(&rewritten, 1, &[1, 2], &[1, 2]).unwrap(),
            rewritten
        );
        assert!(replace_animation_frame_sequence(&original, 1, &[2, 1], &[1, 2]).is_err());
        assert!(replace_animation_frame_sequence(&original, 1, &[1, 2], &[1, 1]).is_err());
        assert!(replace_animation_frame_sequence(&original, 1, &[1, 2], &[1, 3]).is_err());
    }

    #[test]
    fn animation_timing_scalar_replacement_updates_nested_sound_and_preserves_extensions() {
        let original = ldb_animation_fixture();
        let before = lcf_audit::audit_bytes(&original);
        let rewritten = replace_animation_timing_scalar(
            &original,
            1,
            1,
            AnimationTimingScalar::SoundVolume,
            80,
            300,
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert_eq!(after.format.as_deref(), Some("ldb"));
        let field_path =
            "Database.animations[id=1].Animation.timings[id=1].AnimationTiming.se.Sound.volume";
        let field = unique_chunk(&after, field_path).unwrap();
        let mut cursor = field.payload_offset;
        assert_eq!(
            read_varint(&rewritten, &mut cursor, rewritten.len()).unwrap(),
            300
        );
        assert_eq!(cursor, field.payload_offset + field.size);

        for path in [
            "Database.animations[id=1].Animation.timings[id=1].AnimationTiming.unknown_0x79",
            "Database.animations[id=1].Animation.timings[id=1].AnimationTiming.se.Sound.unknown_0x7a",
        ] {
            let old = unique_chunk(&before, path).unwrap();
            let new = unique_chunk(&after, path).unwrap();
            assert_eq!(
                &original[old.payload_offset..old.payload_offset + old.size],
                &rewritten[new.payload_offset..new.payload_offset + new.size],
                "unknown chunk changed at {path}"
            );
        }

        let stale = replace_animation_timing_scalar(
            &original,
            1,
            1,
            AnimationTimingScalar::SoundVolume,
            81,
            90,
        )
        .unwrap_err();
        assert_eq!(stale.code, "animation_timing_expected_value_mismatch");
    }

    #[test]
    fn enemy_battler_hue_replacement_is_compare_and_swap_and_preserves_extensions() {
        let original = ldb_enemy_fixture(1, 17);
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        let rewritten = replace_enemy_battler_hue(&original, 1, 17, 240).unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        let hue = unique_chunk(&after, "Database.enemies[id=1].Enemy.battler_hue").unwrap();
        let mut cursor = hue.payload_offset;
        assert_eq!(
            read_varint(&rewritten, &mut cursor, rewritten.len()).unwrap(),
            240
        );
        assert_eq!(database_enemy_record_count(&rewritten).unwrap(), 1);
        let restored = replace_enemy_battler_hue(&rewritten, 1, 240, 17).unwrap();
        assert_eq!(restored, original);

        let stale = replace_enemy_battler_hue(&original, 1, 16, 18).unwrap_err();
        assert_eq!(stale.code, "enemy_battler_hue_expected_value_mismatch");
        let out_of_range = replace_enemy_battler_hue(&original, 1, 17, 361).unwrap_err();
        assert_eq!(out_of_range.code, "enemy_battler_hue_out_of_range");
        let missing = replace_enemy_battler_hue(&original, 2, 17, 18).unwrap_err();
        assert_eq!(missing.code, "target_record_not_found");
    }

    #[test]
    fn battler_animation_speed_replacement_is_compare_and_swap_and_preserves_extensions() {
        let original = ldb_battler_animation_fixture(1, 20);
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        let rewritten = replace_battler_animation_speed(&original, 1, 20, 8).unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        for path in [
            "Database.battleranimations[id=1].BattlerAnimation.unknown_0x7e",
            "Database.unknown_0x7f",
        ] {
            let old = unique_chunk(&before, path).unwrap();
            let new = unique_chunk(&after, path).unwrap();
            assert_eq!(
                &original[old.payload_offset..old.payload_offset + old.size],
                &rewritten[new.payload_offset..new.payload_offset + new.size],
                "unknown chunk changed at {path}"
            );
        }
        let speed = unique_chunk(
            &after,
            "Database.battleranimations[id=1].BattlerAnimation.speed",
        )
        .unwrap();
        let mut cursor = speed.payload_offset;
        assert_eq!(
            read_varint(&rewritten, &mut cursor, rewritten.len()).unwrap(),
            8
        );
        let restored = replace_battler_animation_speed(&rewritten, 1, 8, 20).unwrap();
        assert_eq!(restored, original);

        let stale = replace_battler_animation_speed(&original, 1, 14, 8).unwrap_err();
        assert_eq!(
            stale.code,
            "battler_animation_speed_expected_value_mismatch"
        );
        let invalid = replace_battler_animation_speed(&original, 1, 20, 9).unwrap_err();
        assert_eq!(invalid.code, "battler_animation_speed_invalid");
        let missing = replace_battler_animation_speed(&original, 2, 20, 8).unwrap_err();
        assert_eq!(missing.code, "target_record_not_found");
    }

    #[test]
    fn actor_battler_animation_replacement_is_compare_and_swap_and_preserves_extensions() {
        let original = ldb_actor_battler_animation_fixture(1, 2);
        let rewritten = replace_actor_battler_animation(&original, 1, 2, 3).unwrap();
        let report = lcf_audit::audit_bytes(&rewritten);
        let field = unique_chunk(&report, "Database.actors[id=1].Actor.battler_animation").unwrap();
        let mut cursor = field.payload_offset;
        assert_eq!(
            read_varint(&rewritten, &mut cursor, field.payload_offset + field.size).unwrap(),
            3
        );
        assert_eq!(
            replace_actor_battler_animation(&rewritten, 1, 3, 2).unwrap(),
            original
        );
        assert_eq!(
            replace_actor_battler_animation(&original, 1, 4, 3)
                .unwrap_err()
                .code,
            "actor_battler_animation_expected_value_mismatch"
        );
        assert_eq!(
            replace_actor_battler_animation(&original, 2, 2, 3)
                .unwrap_err()
                .code,
            "target_record_not_found"
        );
        assert_eq!(
            replace_actor_battler_animation(&original, 1, 2, 5001)
                .unwrap_err()
                .code,
            "actor_battler_animation_id_invalid"
        );
    }

    #[test]
    fn actor_name_ascii_replacement_rejects_stale_and_invalid_inputs() {
        let original = ldb_fixture(1, b"Brian");

        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Stale", "New Name")
                .unwrap_err()
                .code,
            "actor_name_conflict"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "This name is too long")
                .unwrap_err()
                .code,
            "actor_name_too_large"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "Guardião")
                .unwrap_err()
                .code,
            "actor_name_ascii_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "Guard\n")
                .unwrap_err()
                .code,
            "actor_name_ascii_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 1, "Brian", "")
                .unwrap_err()
                .code,
            "actor_name_ascii_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 0, "Brian", "Guarda")
                .unwrap_err()
                .code,
            "actor_id_invalid"
        );
        assert_eq!(
            replace_actor_name_ascii(&original, 2, "Brian", "Guarda")
                .unwrap_err()
                .code,
            "target_record_not_found"
        );
        assert_eq!(
            replace_actor_name_ascii(b"not an ldb", 1, "Brian", "Guarda")
                .unwrap_err()
                .code,
            "lcf_structure_unverified"
        );
    }

    #[test]
    fn actor_battler_graphic_replacement_is_lossless_compare_and_swap() {
        let actor = object(&[
            chunk(0x01, b"Brian"),
            chunk(0x02, b"QA actor"),
            chunk(0x03, b"People2"),
            chunk(0x04, &encode_varint(3)),
            chunk(0x7e, b"actor-extension-preserve-me"),
        ]);
        let mut actors = encode_varint(1);
        actors.extend(encode_varint(1));
        actors.extend(actor);
        let database = object(&[
            chunk(0x0b, &actors),
            chunk(0x7f, b"database-extension-preserve-me"),
        ]);
        let mut original = encode_varint(b"LcfDataBase".len() as u32);
        original.extend_from_slice(b"LcfDataBase");
        original.extend(database);

        let rewritten =
            replace_actor_battler_graphic(&original, 1, "People2", 3, "Actor4", 6).unwrap();
        let report = lcf_audit::audit_bytes(&rewritten);
        let character_name =
            unique_chunk(&report, "Database.actors[id=1].Actor.character_name").unwrap();
        assert_eq!(
            &rewritten[character_name.payload_offset
                ..character_name.payload_offset + character_name.size],
            b"Actor4"
        );
        let character_index =
            unique_chunk(&report, "Database.actors[id=1].Actor.character_index").unwrap();
        let mut cursor = character_index.payload_offset;
        assert_eq!(
            read_varint(
                &rewritten,
                &mut cursor,
                character_index.payload_offset + character_index.size,
            )
            .unwrap(),
            6
        );
        let before_report = lcf_audit::audit_bytes(&original);
        for path in [
            "Database.actors[id=1].Actor.unknown_0x7e",
            "Database.unknown_0x7f",
        ] {
            let before = unique_chunk(&before_report, path).unwrap();
            let after = unique_chunk(&report, path).unwrap();
            assert_eq!(
                &original[before.payload_offset..before.payload_offset + before.size],
                &rewritten[after.payload_offset..after.payload_offset + after.size]
            );
        }
        assert_eq!(
            replace_actor_battler_graphic(&rewritten, 1, "Actor4", 6, "People2", 3).unwrap(),
            original
        );
        assert_eq!(
            replace_actor_battler_graphic(&original, 1, "Stale", 3, "Actor4", 6)
                .unwrap_err()
                .code,
            "actor_graphic_expected_value_mismatch"
        );
        assert_eq!(
            replace_actor_battler_graphic(&original, 1, "People2", 4, "Actor4", 6)
                .unwrap_err()
                .code,
            "actor_graphic_expected_value_mismatch"
        );
        assert_eq!(
            replace_actor_battler_graphic(&original, 1, "People2", 3, "../Actor4", 6)
                .unwrap_err()
                .code,
            "actor_graphic_reference_invalid"
        );
        assert_eq!(
            replace_actor_battler_graphic(&original, 1, "People2", 3, "Actor4", 8)
                .unwrap_err()
                .code,
            "actor_graphic_index_invalid"
        );
    }

    #[test]
    fn battler_pose_graphic_replacement_is_lossless_compare_and_swap() {
        let original = ldb_battler_pose_graphic_fixture();

        let rewritten =
            replace_battler_animation_pose_graphic(&original, 1, 1, "People2", 3, "Actor4", 6)
                .unwrap();
        let report = lcf_audit::audit_bytes(&rewritten);
        let name_path = "Database.battleranimations[id=1].BattlerAnimation.poses[id=1].BattlerAnimationPose.battler_name";
        let name = unique_chunk(&report, name_path).unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Actor4"
        );
        let index_path = "Database.battleranimations[id=1].BattlerAnimation.poses[id=1].BattlerAnimationPose.battler_index";
        let index = unique_chunk(&report, index_path).unwrap();
        let mut cursor = index.payload_offset;
        assert_eq!(
            read_varint(&rewritten, &mut cursor, index.payload_offset + index.size).unwrap(),
            6
        );
        let before_report = lcf_audit::audit_bytes(&original);
        for path in [
            "Database.battleranimations[id=1].BattlerAnimation.poses[id=1].BattlerAnimationPose.unknown_0x7d",
            "Database.battleranimations[id=1].BattlerAnimation.unknown_0x7e",
            "Database.unknown_0x7f",
        ] {
            let before = unique_chunk(&before_report, path).unwrap();
            let after = unique_chunk(&report, path).unwrap();
            assert_eq!(
                &original[before.payload_offset..before.payload_offset + before.size],
                &rewritten[after.payload_offset..after.payload_offset + after.size]
            );
        }
        assert_eq!(
            replace_battler_animation_pose_graphic(&rewritten, 1, 1, "Actor4", 6, "People2", 3)
                .unwrap(),
            original
        );
        assert_eq!(
            replace_battler_animation_pose_graphic(&original, 1, 1, "Stale", 3, "Actor4", 6)
                .unwrap_err()
                .code,
            "battler_pose_graphic_expected_value_mismatch"
        );
        assert_eq!(
            replace_battler_animation_pose_graphic(&original, 1, 2, "People2", 3, "Actor4", 6)
                .unwrap_err()
                .code,
            "target_record_not_found"
        );
        assert_eq!(
            replace_battler_animation_pose_graphic(&original, 1, 1, "People2", 3, "Actor4", 8)
                .unwrap_err()
                .code,
            "battler_pose_graphic_index_invalid"
        );
    }

    #[test]
    fn database_actor_creation_appends_fresh_defaults_and_preserves_old_records() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Exploradora",
                title: "Ruinas",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_eq!(after.status, "ok");
        assert_eq!(after.format.as_deref(), Some("ldb"));
        assert!(existing_chunks_preserved_around_new_actor(
            &before, &after, 2
        ));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=1].Actor.unknown_0x7e" && !chunk.recognized
        }));

        let name = unique_chunk(&after, "Database.actors[id=2].Actor.name").unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Exploradora"
        );
        let title = unique_chunk(&after, "Database.actors[id=2].Actor.title").unwrap();
        assert_eq!(
            &rewritten[title.payload_offset..title.payload_offset + title.size],
            b"Ruinas"
        );

        let parameters = unique_chunk(&after, "Database.actors[id=2].Actor.parameters").unwrap();
        assert_eq!(parameters.size, 99 * 6 * 2);
        let parameter_bytes =
            &rewritten[parameters.payload_offset..parameters.payload_offset + parameters.size];
        for (index, expected) in [1_i16, 0, 1, 1, 1, 1].into_iter().enumerate() {
            let start = index * 99 * 2;
            let end = start + 99 * 2;
            let (values, remainder) = parameter_bytes[start..end].as_chunks::<2>();
            assert!(remainder.is_empty());
            assert!(
                values
                    .iter()
                    .all(|value| i16::from_le_bytes(*value) == expected)
            );
        }
        let equipment =
            unique_chunk(&after, "Database.actors[id=2].Actor.initial_equipment").unwrap();
        assert_eq!(
            &rewritten[equipment.payload_offset..equipment.payload_offset + equipment.size],
            &[0; 10]
        );
        let commands = unique_chunk(&after, "Database.actors[id=2].Actor.battle_commands").unwrap();
        assert_eq!(commands.size, 7 * 4);
        let (commands, remainder) = rewritten
            [commands.payload_offset..commands.payload_offset + commands.size]
            .as_chunks::<4>();
        assert!(remainder.is_empty());
        assert!(
            commands
                .iter()
                .all(|value| i32::from_le_bytes(*value) == -1)
        );

        let boundary = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "ActorName123",
                title: "TitleField12",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        assert_eq!(lcf_audit::audit_bytes(&boundary).status, "ok");
    }

    #[test]
    fn database_actor_creation_serializes_explicit_parameter_curves_and_rejects_invalid_shapes() {
        let original = ldb_fixture(1, b"Brian");
        let curves = ActorParameterCurves {
            max_hp: vec![101; 99],
            max_sp: vec![202; 99],
            attack: vec![303; 99],
            defense: vec![404; 99],
            spirit: vec![505; 99],
            agility: vec![606; 99],
        };
        let equipment = ActorInitialEquipment {
            weapon_id: Some(17),
            shield_id: Some(44),
            armor_id: Some(55),
            helmet_id: Some(67),
            accessory_id: Some(76),
        };
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&curves),
                initial_equipment: Some(&equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let audit = lcf_audit::audit_bytes(&rewritten);
        let chunk = unique_chunk(&audit, "Database.actors[id=2].Actor.parameters").unwrap();
        let payload = &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size];
        assert_eq!(payload.len(), ActorParameterCurves::LEVEL_COUNT * 6 * 2);
        for (index, expected) in [101_i16, 202, 303, 404, 505, 606].into_iter().enumerate() {
            let start = index * ActorParameterCurves::LEVEL_COUNT * 2;
            let end = start + ActorParameterCurves::LEVEL_COUNT * 2;
            let (values, remainder) = payload[start..end].as_chunks::<2>();
            assert!(remainder.is_empty());
            assert!(
                values
                    .iter()
                    .all(|value| i16::from_le_bytes(*value) == expected)
            );
        }
        assert!(existing_chunks_preserved_around_new_actor(
            &lcf_audit::audit_bytes(&original),
            &audit,
            2
        ));
        let equipment_chunk =
            unique_chunk(&audit, "Database.actors[id=2].Actor.initial_equipment").unwrap();
        let equipment_bytes = &rewritten
            [equipment_chunk.payload_offset..equipment_chunk.payload_offset + equipment_chunk.size];
        let (equipment_values, remainder) = equipment_bytes.as_chunks::<2>();
        assert!(remainder.is_empty());
        assert_eq!(
            equipment_values
                .iter()
                .map(|value| i16::from_le_bytes(*value))
                .collect::<Vec<_>>(),
            [17, 44, 55, 67, 76]
        );

        let mut short_curve = curves.clone();
        short_curve.max_hp.pop();
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&short_curve),
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_parameter_curve_invalid");

        for invalid_value in [0, 10_000] {
            let mut invalid_curve = curves.clone();
            invalid_curve.max_hp[0] = invalid_value;
            let invalid = append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Explorer",
                    title: "Ruins",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: Some(&invalid_curve),
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
            )
            .unwrap_err();
            assert_eq!(invalid.code, "actor_parameter_curve_invalid");
        }

        let invalid_equipment = ActorInitialEquipment {
            weapon_id: Some(i16::MAX as u32 + 1),
            ..equipment
        };
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&curves),
                initial_equipment: Some(&invalid_equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_initial_equipment_invalid");

        let empty_equipment = ActorInitialEquipment {
            weapon_id: None,
            shield_id: None,
            armor_id: None,
            helmet_id: None,
            accessory_id: None,
        };
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: Some(&empty_equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_initial_equipment_invalid");

        let mut negative_curve = curves;
        negative_curve.attack[0] = -1;
        let invalid = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: Some(&negative_curve),
                initial_equipment: Some(&equipment),
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "actor_parameter_curve_invalid");
    }

    #[test]
    fn database_actor_creation_serializes_ordered_skill_learnings() {
        let original = ldb_fixture(1, b"Brian");
        let learnings = [
            ActorSkillLearning {
                level: 1,
                skill_id: 7,
            },
            ActorSkillLearning {
                level: 5,
                skill_id: 36,
            },
        ];
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: Some(&learnings),
                battler_animation_id: None,
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let audit = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(audit.status, "ok");
        let skill_array = unique_chunk(&audit, "Database.actors[id=2].Actor.skills").unwrap();
        assert!(skill_array.size > 1);
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.skills[id=1].Learning.level"
        }));
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.skills[id=1].Learning.skill_id"
        }));
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.skills[id=2].Learning.level"
        }));
        assert!(existing_chunks_preserved_around_new_actor(
            &lcf_audit::audit_bytes(&original),
            &audit,
            2
        ));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let ldb_path = directory.join("RPG_RT.ldb");
            fs::write(&ldb_path, &rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&ldb_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("RPG_RT.edb")).unwrap();
            assert!(xml.contains(
                "<Learning id=\"0001\">\n      <level>1</level>\n      <skill_id>7</skill_id>"
            ));
            assert!(xml.contains(
                "<Learning id=\"0002\">\n      <level>5</level>\n      <skill_id>36</skill_id>"
            ));
            fs::remove_dir_all(directory).unwrap();
        }

        for invalid_learnings in [
            vec![],
            vec![ActorSkillLearning {
                level: 0,
                skill_id: 7,
            }],
            vec![ActorSkillLearning {
                level: 100,
                skill_id: 7,
            }],
            vec![ActorSkillLearning {
                level: 1,
                skill_id: 0,
            }],
            vec![ActorSkillLearning {
                level: 1,
                skill_id: i32::MAX as u32 + 1,
            }],
            vec![
                ActorSkillLearning {
                    level: 5,
                    skill_id: 36,
                },
                ActorSkillLearning {
                    level: 1,
                    skill_id: 7,
                },
            ],
            vec![
                ActorSkillLearning {
                    level: 1,
                    skill_id: 7,
                },
                ActorSkillLearning {
                    level: 1,
                    skill_id: 7,
                },
            ],
        ] {
            let invalid = append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Explorer",
                    title: "Ruins",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: Some(&invalid_learnings),
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
            )
            .unwrap_err();
            assert_eq!(invalid.code, "actor_skill_learnings_invalid");
        }
    }

    #[test]
    fn database_actor_creation_serializes_and_validates_battler_animation_id() {
        let original = ldb_fixture(1, b"Brian");
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Explorer",
                title: "Ruins",
                class_id: None,
                initial_level: None,
                final_level: None,
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: Some(2),
                character_graphic: None,
                face_graphic: None,
            },
        )
        .unwrap();
        let audit = lcf_audit::audit_bytes(&rewritten);
        let chunk = unique_chunk(&audit, "Database.actors[id=2].Actor.battler_animation").unwrap();
        assert_eq!(chunk.size, 1);
        assert!(existing_chunks_preserved_around_new_actor(
            &lcf_audit::audit_bytes(&original),
            &audit,
            2
        ));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let ldb_path = directory.join("RPG_RT.ldb");
            fs::write(&ldb_path, &rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&ldb_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("RPG_RT.edb")).unwrap();
            assert!(xml.contains("<battler_animation>2</battler_animation>"));
            fs::remove_dir_all(directory).unwrap();
        }

        for invalid_id in [0, i32::MAX as u32 + 1] {
            let error = append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Explorer",
                    title: "Ruins",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: Some(invalid_id),
                    character_graphic: None,
                    face_graphic: None,
                },
            )
            .unwrap_err();
            assert_eq!(error.code, "actor_battler_animation_id_invalid");
        }
    }

    #[test]
    fn database_actor_creation_applies_only_explicit_graphic_references() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten = append_database_actor(
            &original,
            &NewDatabaseActor {
                id: 2,
                name: "Exploradora",
                title: "Ruinas",
                class_id: Some(1),
                initial_level: Some(3),
                final_level: Some(45),
                parameter_curves: None,
                initial_equipment: None,
                skill_learnings: None,
                battler_animation_id: None,
                character_graphic: Some(DatabaseActorGraphic {
                    name: "Actor4",
                    index: 0,
                }),
                face_graphic: Some(DatabaseActorGraphic {
                    name: "Actor2",
                    index: 8,
                }),
            },
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert!(existing_chunks_preserved_around_new_actor(
            &before, &after, 2
        ));
        let class_id = unique_chunk(&after, "Database.actors[id=2].Actor.class_id").unwrap();
        assert_eq!(
            &rewritten[class_id.payload_offset..class_id.payload_offset + class_id.size],
            &[1]
        );
        for (field, expected) in [("initial_level", 3_u8), ("final_level", 45_u8)] {
            let chunk =
                unique_chunk(&after, &format!("Database.actors[id=2].Actor.{field}")).unwrap();
            assert_eq!(
                &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size],
                &[expected]
            );
        }
        for (field, expected) in [
            ("character_name", b"Actor4".as_slice()),
            ("face_name", b"Actor2"),
        ] {
            let chunk =
                unique_chunk(&after, &format!("Database.actors[id=2].Actor.{field}")).unwrap();
            assert_eq!(
                rewritten.get(chunk.payload_offset..chunk.payload_offset + chunk.size),
                Some(expected)
            );
        }
        for (field, expected) in [("character_index", 0_u32), ("face_index", 8_u32)] {
            let chunk =
                unique_chunk(&after, &format!("Database.actors[id=2].Actor.{field}")).unwrap();
            let mut cursor = chunk.payload_offset;
            assert_eq!(
                read_varint(&rewritten, &mut cursor, chunk.payload_offset + chunk.size).unwrap(),
                expected
            );
            assert_eq!(cursor, chunk.payload_offset + chunk.size);
        }

        assert_eq!(
            append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Exploradora",
                    title: "Ruinas",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: Some(DatabaseActorGraphic {
                        name: "../Actor4",
                        index: 0,
                    }),
                    face_graphic: None,
                },
            )
            .unwrap_err()
            .code,
            "actor_graphic_reference_invalid"
        );
        assert_eq!(
            append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "Exploradora",
                    title: "Ruinas",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: Some(DatabaseActorGraphic {
                        name: "Actor2",
                        index: 9,
                    }),
                },
            )
            .unwrap_err()
            .code,
            "actor_graphic_index_invalid"
        );
    }

    #[test]
    fn database_actor_creation_rejects_unsafe_text_and_unavailable_ids() {
        let original = ldb_fixture(1, b"Brian");
        for (actor, expected_code) in [
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "",
                    class_id: Some(0),
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_class_id_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: Some(1),
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_level_bounds_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: Some(50),
                    final_level: Some(49),
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_level_bounds_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 1,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_id_not_next",
            ),
            (
                NewDatabaseActor {
                    id: 3,
                    name: "New",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_id_not_next",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "ActorName1234",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_name_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "Guardiã",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_name_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "Guardiã",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "Title is too long",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "TitleField123",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
            (
                NewDatabaseActor {
                    id: 2,
                    name: "New",
                    title: "   ",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                },
                "actor_title_invalid",
            ),
        ] {
            assert_eq!(
                append_database_actor(&original, &actor).unwrap_err().code,
                expected_code
            );
        }
        assert_eq!(
            append_database_actor(
                &original,
                &NewDatabaseActor {
                    id: 2,
                    name: "",
                    title: "",
                    class_id: None,
                    initial_level: None,
                    final_level: None,
                    parameter_curves: None,
                    initial_equipment: None,
                    skill_learnings: None,
                    battler_animation_id: None,
                    character_graphic: None,
                    face_graphic: None,
                }
            )
            .unwrap_err()
            .code,
            "actor_name_invalid"
        );
    }

    #[test]
    fn actor_name_windows_1252_replacement_preserves_unknown_ldb_chunks() {
        let original = ldb_fixture(1, b"Brian");
        let before = lcf_audit::audit_bytes(&original);

        let rewritten = replace_actor_name_windows_1252(&original, 1, "Brian", "João–Ç").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            b"Jo\xe3o\x96\xc7"
        );
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
        for unknown_path in [
            "Database.actors[id=1].Actor.unknown_0x7e",
            "Database.unknown_0x7f",
        ] {
            assert_eq!(
                unique_chunk(&before, unknown_path).unwrap().payload_sha256,
                unique_chunk(&after, unknown_path).unwrap().payload_sha256
            );
        }
    }

    #[test]
    fn actor_name_windows_1252_replacement_rejects_unrepresentable_and_oversized_text() {
        let original = ldb_fixture(1, b"Brian");

        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brian", "漢字")
                .unwrap_err()
                .code,
            "actor_name_not_representable"
        );
        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brian", "Name\n")
                .unwrap_err()
                .code,
            "actor_name_text_invalid"
        );
        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brian", "á".repeat(13).as_str())
                .unwrap_err()
                .code,
            "actor_name_too_large"
        );
        assert_eq!(
            replace_actor_name_windows_1252(&original, 1, "Brían", "Novo")
                .unwrap_err()
                .code,
            "actor_name_conflict"
        );
    }

    #[test]
    fn actor_name_windows_1252_replacement_accepts_twelve_single_byte_characters() {
        let original = ldb_fixture(1, b"Brian");
        let replacement = "á".repeat(12);

        let rewritten =
            replace_actor_name_windows_1252(&original, 1, "Brian", &replacement).unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let name = unique_chunk(&after, "Database.actors[id=1].Actor.name").unwrap();
        assert_eq!(name.size, 12);
        assert_eq!(
            &rewritten[name.payload_offset..name.payload_offset + name.size],
            [0xe1; 12]
        );
    }

    #[test]
    #[ignore = "requires SGD_MAKER_R10_QA_LDB to point to the disposable fixture LDB"]
    fn r10_03_buffer_only_actor_name_edit_accepts_real_qa_ldb() {
        let path = std::env::var_os("SGD_MAKER_R10_QA_LDB")
            .expect("set SGD_MAKER_R10_QA_LDB to an explicit disposable LDB");
        let original = fs::read(path).unwrap();
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        assert_eq!(before.format.as_deref(), Some("ldb"));
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&before, name_path).unwrap();
        assert_eq!(
            &original[name.payload_offset..name.payload_offset + name.size],
            b"Brian"
        );

        let rewritten = replace_actor_name_ascii(&original, 1, "Brian", "Explorador Q").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let rewritten_name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[rewritten_name.payload_offset
                ..rewritten_name.payload_offset + rewritten_name.size],
            b"Explorador Q"
        );
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
    }

    #[test]
    #[ignore = "requires SGD_MAKER_R10_QA_LDB to point to an editor-saved disposable LDB"]
    fn r10_03_windows_1252_actor_name_edit_accepts_real_editor_sample_in_memory() {
        let path = std::env::var_os("SGD_MAKER_R10_QA_LDB")
            .expect("set SGD_MAKER_R10_QA_LDB to an explicit disposable LDB");
        let original = fs::read(path).unwrap();
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        assert_eq!(before.format.as_deref(), Some("ldb"));
        let name_path = "Database.actors[id=1].Actor.name";
        let name = unique_chunk(&before, name_path).unwrap();
        assert_eq!(
            &original[name.payload_offset..name.payload_offset + name.size],
            b"Jo\xe3o\x96\xc7"
        );

        let rewritten = replace_actor_name_windows_1252(&original, 1, "João–Ç", "Guardiã").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let rewritten_name = unique_chunk(&after, name_path).unwrap();
        assert_eq!(
            &rewritten[rewritten_name.payload_offset
                ..rewritten_name.payload_offset + rewritten_name.size],
            b"Guardi\xe3"
        );
        assert!(unmodified_chunks_preserved(
            &before,
            &after,
            &["Database.actors", name_path]
        ));
    }

    #[test]
    fn message_edit_encodes_shift_jis_and_updates_command_length() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "こんにちは", "shift_jis").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");

        let command_path = "Map.events[id=7].Event.pages[id=1].EventPage.event_commands";
        let size_path = "Map.events[id=7].Event.pages[id=1].EventPage.event_commands_size";
        let command = unique_chunk(&after, command_path).unwrap();
        let command_bytes =
            &rewritten[command.payload_offset..command.payload_offset + command.size];
        let (encoded, _, had_encoding_errors) = Encoding::for_label(b"shift_jis")
            .unwrap()
            .encode("こんにちは");
        assert!(!had_encoding_errors);
        assert!(
            command_bytes
                .windows(encoded.len())
                .any(|window| window == encoded.as_ref())
        );
        assert!(command_bytes.starts_with(&text_command(10_110, b"")));
        assert!(command_bytes.ends_with(&EVENT_COMMAND_TERMINATOR));

        let size_chunk = unique_chunk(&after, size_path).unwrap();
        let mut cursor = size_chunk.payload_offset;
        let stored_size = read_varint(
            &rewritten,
            &mut cursor,
            size_chunk.payload_offset + size_chunk.size,
        )
        .unwrap();
        assert_eq!(cursor, size_chunk.payload_offset + size_chunk.size);
        assert_eq!(stored_size as usize, command.size);

        let changed_paths = [
            "Map.events",
            "Map.events[id=7].Event.pages",
            command_path,
            size_path,
        ];
        assert!(unmodified_chunks_preserved(&before, &after, &changed_paths));

        let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") else {
            return;
        };
        let directory = unique_temp_directory();
        let map_path = directory.join("Map0001.lmu");
        fs::write(&map_path, rewritten).unwrap();
        let result = Command::new(converter)
            .args(["--2k3", "--encoding", "shift_jis"])
            .arg(&map_path)
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
        assert!(xml.contains("こんにちは"));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn message_line_edit_preserves_header_and_rejects_first_message_line() {
        let original = lmu_fixture(b"Original continuation");
        let before = lcf_audit::audit_bytes(&original);
        let command_path = "Map.events[id=7].Event.pages[id=1].EventPage.event_commands";
        let before_chunk = unique_chunk(&before, command_path).unwrap();
        let before_commands =
            &original[before_chunk.payload_offset..before_chunk.payload_offset + before_chunk.size];
        let header = text_command(10_110, b"");
        assert!(before_commands.starts_with(&header));

        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Edited continuation", "windows-1252")
                .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let after_chunk = unique_chunk(&after, command_path).unwrap();
        let after_commands =
            &rewritten[after_chunk.payload_offset..after_chunk.payload_offset + after_chunk.size];
        assert!(after_commands.starts_with(&header));
        assert!(
            after_commands
                .windows(b"Edited continuation".len())
                .any(|window| window == b"Edited continuation")
        );

        let error = replace_event_message_line(&original, 7, 1, 0, "Must reject", "windows-1252")
            .unwrap_err();
        assert_eq!(error.code, "target_is_not_message_line");
    }

    #[test]
    fn changes_one_message_and_preserves_unknown_and_other_opaque_chunks() {
        let original = lmu_fixture(b"Ol\xe1, viajante");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Bem-vindo, viajante!", "windows-1252")
                .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_ne!(rewritten, original);
        assert_eq!(after.status, "ok");
        let page_path = "Map.events[id=7].Event.pages[id=1].EventPage";
        let command_path = format!("{page_path}.event_commands");
        let size_path = format!("{page_path}.event_commands_size");
        let pages_path = "Map.events[id=7].Event.pages";
        let changed_paths = [
            "Map.events",
            pages_path,
            command_path.as_str(),
            size_path.as_str(),
        ];
        assert!(unmodified_chunks_preserved(&before, &after, &changed_paths,));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Map.events[id=7].Event.pages[id=1].EventPage.unknown_0x7b"
                && !chunk.recognized
        }));
    }

    #[test]
    fn appends_fresh_npc_event_and_preserves_existing_records_and_unknown_chunks() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Comerciante",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Olá, viajante!",
        };

        let rewritten = append_npc_event(&original, &event, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_eq!(after.status, "ok");
        assert!(
            after
                .chunks
                .iter()
                .any(|chunk| chunk.logical_path == "Map.events[id=7].Event.name")
        );
        assert!(
            after
                .chunks
                .iter()
                .any(|chunk| chunk.logical_path == "Map.events[id=8].Event.name")
        );
        assert!(existing_event_chunks_preserved(&before, &after, 8));
        assert!(chunks_outside_events_preserved(&before, &after));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Map.events[id=7].Event.unknown_0x7c" && !chunk.recognized
        }));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == "Map.events[id=8].Event.pages[id=1].EventPage.event_commands"
        }));
        let changed_again =
            replace_event_message_line(&rewritten, 8, 1, 1, "Até logo!", "windows-1252").unwrap();
        assert_ne!(changed_again, rewritten);
    }

    #[test]
    fn appends_two_page_switch_npc_with_typed_commands_and_preserves_existing_events() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Mercador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Ola, viajante! Esta e sua primeira visita?",
        };
        let pages = [
            NpcPageSpec {
                id: 1,
                order: 1,
                condition: NpcPageCondition::Unconditional,
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
                movement_route: None,
                commands: vec![
                    NpcCommand::ShowMessage {
                        lines: vec!["Ola, viajante! Esta e sua primeira visita?".to_owned()],
                    },
                    NpcCommand::ActivateSwitch { switch_id: 1 },
                ],
            },
            NpcPageSpec {
                id: 2,
                order: 2,
                condition: NpcPageCondition::SwitchOn { switch_id: 1 },
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
                movement_route: None,
                commands: vec![NpcCommand::ShowMessage {
                    lines: vec!["Bem-vindo de volta, viajante!".to_owned()],
                }],
            },
        ];

        let rewritten =
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));
        let stationary_prefix = "Map.events[id=8].Event.pages[id=1].EventPage";
        for (field, expected) in [
            ("move_type", &[0][..]),
            ("move_frequency", &[3][..]),
            ("move_speed", &[3][..]),
        ] {
            let chunk = unique_chunk(&after, &format!("{stationary_prefix}.{field}")).unwrap();
            assert_eq!(
                &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size],
                expected
            );
        }
        let stationary_route_prefix = format!("{stationary_prefix}.move_route.MoveRoute");
        for (field, expected) in [
            ("move_commands_size", &[0][..]),
            ("move_commands", &[][..]),
            ("repeat", &[1][..]),
            ("skippable", &[0][..]),
        ] {
            let chunk =
                unique_chunk(&after, &format!("{stationary_route_prefix}.{field}")).unwrap();
            assert_eq!(
                &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size],
                expected
            );
        }
        let page_2_condition = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.flags",
        )
        .unwrap();
        assert_eq!(rewritten[page_2_condition.payload_offset], 1);
        let page_2_switch = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.switch_a_id",
        )
        .unwrap();
        let mut cursor = page_2_switch.payload_offset;
        assert_eq!(
            read_varint(
                &rewritten,
                &mut cursor,
                page_2_switch.payload_offset + page_2_switch.size
            )
            .unwrap(),
            1
        );
        let page_1_commands = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let commands = &rewritten
            [page_1_commands.payload_offset..page_1_commands.payload_offset + page_1_commands.size];
        let switch_command_prefix = [
            encode_varint(CONTROL_SWITCHES_CODE),
            encode_varint(0),
            encode_varint(0),
            encode_varint(4),
        ]
        .concat();
        let switch_command_offset = commands
            .windows(switch_command_prefix.len())
            .position(|window| window == switch_command_prefix)
            .expect("switch activation command is encoded");
        let mut switch_parameter_cursor = switch_command_offset + switch_command_prefix.len();
        let switch_parameters = (0..4)
            .map(|_| read_varint(commands, &mut switch_parameter_cursor, commands.len()).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(switch_parameters, [0, 1, 0, 0]);
        assert!(commands.ends_with(&EVENT_COMMAND_TERMINATOR));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("switch_a>T"));
            assert!(xml.contains("<code>10210</code>"));
            assert!(xml.contains("<switch_a_id>1</switch_a_id>"));
            assert!(xml.contains("<parameters>0 1 0 0</parameters>"));
            assert!(xml.contains("Bem-vindo de volta, viajante!"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn encodes_bounded_cardinal_custom_route_and_preserves_stationary_writer_shape() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Guardiao",
            x: 8,
            y: 6,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Estou patrulhando esta area.",
        };
        let route = NpcMovementRoute {
            commands: vec![
                NpcRouteCommand::FaceRight,
                NpcRouteCommand::MoveRight,
                NpcRouteCommand::MoveRight,
                NpcRouteCommand::MoveRight,
                NpcRouteCommand::FaceLeft,
                NpcRouteCommand::MoveLeft,
                NpcRouteCommand::MoveLeft,
                NpcRouteCommand::MoveLeft,
            ],
            speed: 3,
            frequency: 3,
            repeat: true,
            skippable: false,
        };
        let pages = [NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 7,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::CustomRoute,
            movement_route: Some(route),
            commands: vec![NpcCommand::ShowMessage {
                lines: vec!["Estou patrulhando esta area.".to_owned()],
            }],
        }];

        let rewritten =
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));

        let raw_payload = |path: &str| {
            let chunk = unique_chunk(&after, path).unwrap();
            &rewritten[chunk.payload_offset..chunk.payload_offset + chunk.size]
        };
        let page_prefix = "Map.events[id=8].Event.pages[id=1].EventPage";
        assert_eq!(raw_payload(&format!("{page_prefix}.move_type")), &[6]);
        assert_eq!(raw_payload(&format!("{page_prefix}.move_frequency")), &[3]);
        assert_eq!(raw_payload(&format!("{page_prefix}.move_speed")), &[3]);
        let route_prefix = format!("{page_prefix}.move_route.MoveRoute");
        assert_eq!(
            raw_payload(&format!("{route_prefix}.move_commands_size")),
            &[8]
        );
        assert_eq!(
            raw_payload(&format!("{route_prefix}.move_commands")),
            &[13, 1, 1, 1, 15, 3, 3, 3]
        );
        assert_eq!(raw_payload(&format!("{route_prefix}.repeat")), &[1]);
        assert_eq!(raw_payload(&format!("{route_prefix}.skippable")), &[0]);

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            let document = roxmltree::Document::parse(&xml).unwrap();
            let page = document
                .descendants()
                .find(|node| {
                    node.has_tag_name("EventPage")
                        && node
                            .children()
                            .find(|child| child.has_tag_name("move_type"))
                            .and_then(|child| child.text())
                            == Some("6")
                })
                .unwrap();
            assert_eq!(
                page.descendants()
                    .find(|node| node.has_tag_name("move_type"))
                    .and_then(|node| node.text()),
                Some("6")
            );
            assert_eq!(
                page.descendants()
                    .find(|node| node.has_tag_name("move_speed"))
                    .and_then(|node| node.text()),
                Some("3")
            );
            assert_eq!(
                page.descendants()
                    .find(|node| node.has_tag_name("move_frequency"))
                    .and_then(|node| node.text()),
                Some("3")
            );
            let route = page
                .descendants()
                .find(|node| node.has_tag_name("MoveRoute"))
                .unwrap();
            assert_eq!(
                route
                    .children()
                    .find(|node| node.has_tag_name("repeat"))
                    .and_then(|node| node.text()),
                Some("T")
            );
            assert_eq!(
                route
                    .children()
                    .find(|node| node.has_tag_name("skippable"))
                    .and_then(|node| node.text()),
                Some("F")
            );
            let command_ids = route
                .descendants()
                .filter(|node| node.has_tag_name("MoveCommand"))
                .filter_map(|command| {
                    command
                        .children()
                        .find(|node| node.has_tag_name("command_id"))
                        .and_then(|node| node.text())
                })
                .collect::<Vec<_>>();
            assert_eq!(command_ids, ["13", "1", "1", "1", "15", "3", "3", "3"]);
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn rejects_custom_routes_with_invalid_speed_or_page_movement_mismatch() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Guardiao",
            x: 8,
            y: 6,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Estou patrulhando esta area.",
        };
        let make_page = |movement, movement_route| NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 7,
            trigger: NpcTrigger::Action,
            movement,
            movement_route,
            commands: vec![NpcCommand::ShowMessage {
                lines: vec!["Estou patrulhando esta area.".to_owned()],
            }],
        };
        let mut route = NpcMovementRoute {
            commands: vec![NpcRouteCommand::MoveRight, NpcRouteCommand::MoveLeft],
            speed: 7,
            frequency: 3,
            repeat: true,
            skippable: false,
        };
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &event,
                &[make_page(NpcMovement::CustomRoute, Some(route.clone()))],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "npc_movement_route_invalid"
        );
        route.speed = 3;
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &event,
                &[
                    make_page(NpcMovement::CustomRoute, Some(route)),
                    NpcPageSpec {
                        id: 2,
                        order: 2,
                        condition: NpcPageCondition::Unconditional,
                        layer: 1,
                        character_name: "People2".to_owned(),
                        character_index: 7,
                        trigger: NpcTrigger::Action,
                        movement: NpcMovement::Stationary,
                        movement_route: None,
                        commands: vec![NpcCommand::ShowMessage {
                            lines: vec!["Outra pagina".to_owned()],
                        }],
                    },
                ],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "npc_page_profile_invalid"
        );
    }

    #[test]
    fn appends_visit_counter_with_switch_and_variable_page_condition() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Guardiao",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Ola! Volte novamente.",
        };
        let page = |id, order, condition, commands| NpcPageSpec {
            id,
            order,
            condition,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 7,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands,
        };
        let pages = [
            page(
                1,
                1,
                NpcPageCondition::Unconditional,
                vec![
                    NpcCommand::ShowMessage {
                        lines: vec!["Ola! Volte novamente.".to_owned()],
                    },
                    NpcCommand::ModifyVariable {
                        variable_id: 100,
                        operation: NpcVariableOperation::Add,
                        value: 1,
                    },
                    NpcCommand::ActivateSwitch { switch_id: 5 },
                ],
            ),
            page(
                2,
                2,
                NpcPageCondition::SwitchOnAndVariableCompare {
                    switch_id: 5,
                    variable_id: 100,
                    comparison: NpcVariableComparison::GreaterOrEqual,
                    value: 2,
                },
                vec![NpcCommand::ShowMessage {
                    lines: vec!["Agora voce pode entrar!".to_owned()],
                }],
            ),
        ];

        let rewritten =
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));

        let page_2_flags = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.flags",
        )
        .unwrap();
        assert_eq!(rewritten[page_2_flags.payload_offset], 5);
        for (field, expected) in [
            ("variable_id", 100),
            ("variable_value", 2),
            ("compare_operator", 1),
        ] {
            let chunk = unique_chunk(
                &after,
                &format!(
                    "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.{field}"
                ),
            )
            .unwrap();
            let mut cursor = chunk.payload_offset;
            assert_eq!(
                read_varint(&rewritten, &mut cursor, chunk.payload_offset + chunk.size).unwrap(),
                expected
            );
        }

        let page_1_commands = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let commands = &rewritten
            [page_1_commands.payload_offset..page_1_commands.payload_offset + page_1_commands.size];
        let variable_command = [CONTROL_VARIABLES_CODE, 0, 0, 7, 0, 100, 100, 1, 0, 1, 0]
            .into_iter()
            .flat_map(encode_varint)
            .collect::<Vec<_>>();
        assert!(
            commands
                .windows(variable_command.len())
                .any(|window| window == variable_command)
        );

        let invalid = [
            NpcCommand::ShowMessage {
                lines: vec!["Ola! Volte novamente.".to_owned()],
            },
            NpcCommand::ModifyVariable {
                variable_id: 100,
                operation: NpcVariableOperation::Add,
                value: 0,
            },
            NpcCommand::ActivateSwitch { switch_id: 5 },
        ];
        let invalid_pages = [
            page(1, 1, NpcPageCondition::Unconditional, invalid.to_vec()),
            pages[1].clone(),
        ];
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &invalid_pages, "windows-1252")
                .unwrap_err()
                .code,
            "npc_variable_change_invalid"
        );

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("<switch_a>T</switch_a>"));
            assert!(xml.contains("<variable>T</variable>"));
            assert!(xml.contains("<variable_id>100</variable_id>"));
            assert!(xml.contains("<variable_value>2</variable_value>"));
            assert!(xml.contains("<compare_operator>1</compare_operator>"));
            assert!(xml.contains("<code>10220</code>"));
            assert!(xml.contains("<parameters>0 100 100 1 0 1 0</parameters>"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn appends_variable_only_page_condition_for_each_comparator() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Contador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Primeira visita.",
        };
        let comparisons = [
            (NpcVariableComparison::Equal, 0),
            (NpcVariableComparison::GreaterOrEqual, 1),
            (NpcVariableComparison::LessOrEqual, 2),
            (NpcVariableComparison::Greater, 3),
            (NpcVariableComparison::Less, 4),
            (NpcVariableComparison::NotEqual, 5),
        ];
        let operations = [
            (NpcVariableOperation::Assign, 3, 0),
            (NpcVariableOperation::Add, 1, 1),
            (NpcVariableOperation::Subtract, 1, 2),
        ];
        let mut last_rewritten = Vec::new();

        for (comparison, expected_code) in comparisons {
            for (operation, value, expected_operation_code) in operations {
                let pages = [
                    NpcPageSpec {
                        id: 1,
                        order: 1,
                        condition: NpcPageCondition::Unconditional,
                        layer: 1,
                        character_name: "People2".to_owned(),
                        character_index: 7,
                        trigger: NpcTrigger::Action,
                        movement: NpcMovement::Stationary,
                        movement_route: None,
                        commands: vec![
                            NpcCommand::ShowMessage {
                                lines: vec!["Primeira visita.".to_owned()],
                            },
                            NpcCommand::ModifyVariable {
                                variable_id: 100,
                                operation,
                                value,
                            },
                        ],
                    },
                    NpcPageSpec {
                        id: 2,
                        order: 2,
                        condition: NpcPageCondition::VariableCompare {
                            variable_id: 100,
                            comparison,
                            value: 3,
                        },
                        layer: 1,
                        character_name: "People2".to_owned(),
                        character_index: 7,
                        trigger: NpcTrigger::Action,
                        movement: NpcMovement::Stationary,
                        movement_route: None,
                        commands: vec![NpcCommand::ShowMessage {
                            lines: vec!["Visita registrada.".to_owned()],
                        }],
                    },
                ];
                last_rewritten =
                    append_npc_event_with_pages(&original, &event, &pages, "windows-1252").unwrap();
                let report = lcf_audit::audit_bytes(&last_rewritten);
                let flags = unique_chunk(
                    &report,
                    "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.flags",
                )
                .unwrap();
                assert_eq!(last_rewritten[flags.payload_offset], 4);
                let operator = unique_chunk(
                    &report,
                    "Map.events[id=8].Event.pages[id=2].EventPage.condition.EventPageCondition.compare_operator",
                )
                .unwrap();
                let mut cursor = operator.payload_offset;
                assert_eq!(
                    read_varint(
                        &last_rewritten,
                        &mut cursor,
                        operator.payload_offset + operator.size
                    )
                    .unwrap(),
                    expected_code
                );
                let command_chunk = unique_chunk(
                    &report,
                    "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
                )
                .unwrap();
                let command_bytes = &last_rewritten[command_chunk.payload_offset
                    ..command_chunk.payload_offset + command_chunk.size];
                let expected_command = [
                    CONTROL_VARIABLES_CODE,
                    0,
                    0,
                    7,
                    0,
                    100,
                    100,
                    expected_operation_code,
                    0,
                    value,
                    0,
                ]
                .into_iter()
                .flat_map(encode_varint)
                .collect::<Vec<_>>();
                assert!(
                    command_bytes
                        .windows(expected_command.len())
                        .any(|window| window == expected_command)
                );
            }
        }

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, last_rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("<variable>T</variable>"));
            assert!(xml.contains("<variable_id>100</variable_id>"));
            assert!(xml.contains("<compare_operator>5</compare_operator>"));
            assert!(xml.contains("<code>10220</code>"));
            assert!(xml.contains("<parameters>0 100 100 2 0 1 0</parameters>"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn appends_one_page_choice_npc_with_native_branches_and_preserves_existing_events() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Mercador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Ola, viajante! Posso ajudar?",
        };
        let page = NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 3,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands: vec![
                NpcCommand::ShowMessage {
                    lines: vec!["Ola, viajante! Posso ajudar?".to_owned()],
                },
                NpcCommand::ShowChoices {
                    cancel_behavior: NpcChoiceCancelBehavior::SelectChoice { index: 1 },
                    choices: vec![
                        NpcChoice {
                            text: "Cidade".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Visite a praca.".to_owned()],
                            }],
                        },
                        NpcChoice {
                            text: "Agora nao.".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Ate logo, viajante!".to_owned()],
                            }],
                        },
                    ],
                },
            ],
        };
        let rewritten = append_npc_event_with_pages(
            &original,
            &event,
            std::slice::from_ref(&page),
            "windows-1252",
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));
        let page_commands = unique_chunk(
            &after,
            "Map.events[id=8].Event.pages[id=1].EventPage.event_commands",
        )
        .unwrap();
        let commands = &rewritten
            [page_commands.payload_offset..page_commands.payload_offset + page_commands.size];
        let choice_prefix = [
            encode_varint(SHOW_CHOICES_CODE),
            encode_varint(0),
            encode_varint(0),
            encode_varint(1),
            encode_varint(2),
        ]
        .concat();
        assert!(
            commands
                .windows(choice_prefix.len())
                .any(|window| window == choice_prefix)
        );
        assert!(
            commands
                .windows(b"Visite a praca.".len())
                .any(|window| window == b"Visite a praca.")
        );
        assert!(
            commands
                .windows(b"Ate logo, viajante!".len())
                .any(|window| window == b"Ate logo, viajante!")
        );
        assert!(commands.ends_with(&EVENT_COMMAND_TERMINATOR));

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0001.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
            assert!(xml.contains("<code>10140</code>"));
            assert!(xml.contains("<code>20140</code>"));
            assert!(xml.contains("<parameters>2</parameters>"));
            assert!(xml.contains("Cidade"));
            assert!(xml.contains("Ate logo, viajante!"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn brazilian_portuguese_npc_round_trips_windows_1252_text_and_keeps_other_events() {
        let original = lmu_fixture(b"Existing event");
        let before = lcf_audit::audit_bytes(&original);
        let event = NewNpcEvent {
            id: 8,
            name: "Guardião",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Olá, viajante!",
        };
        let page = NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 3,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands: vec![
                NpcCommand::ShowMessage {
                    lines: vec![
                        "Olá, viajante!".to_owned(),
                        "Você está pronto para a missão?".to_owned(),
                    ],
                },
                NpcCommand::ShowChoices {
                    cancel_behavior: NpcChoiceCancelBehavior::SelectChoice { index: 1 },
                    choices: vec![
                        NpcChoice {
                            text: "Aceitar missão".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Ótimo! Sua missão começa agora.".to_owned()],
                            }],
                        },
                        NpcChoice {
                            text: "Agora não".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["Até logo, viajante!".to_owned()],
                            }],
                        },
                    ],
                },
            ],
        };
        let rewritten = append_npc_event_with_pages(
            &original,
            &event,
            std::slice::from_ref(&page),
            "windows-1252",
        )
        .unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        for text in [
            "Guardião",
            "Olá, viajante!",
            "Você está pronto para a missão?",
            "Aceitar missão",
            "Agora não",
            "Ótimo! Sua missão começa agora.",
            "Até logo, viajante!",
        ] {
            let (bytes, _, had_errors) = Encoding::for_label(b"windows-1252").unwrap().encode(text);
            assert!(!had_errors, "{text}");
            assert!(rewritten.windows(bytes.len()).any(|window| window == bytes));
        }
        let mut oversized_label_page = page.clone();
        let NpcCommand::ShowChoices { choices, .. } = &mut oversized_label_page.commands[1] else {
            panic!("choice command")
        };
        choices[0].text = "é".repeat(17);
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &event,
                &[oversized_label_page],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "npc_choice_label_invalid"
        );
        assert_eq!(
            append_npc_event_with_pages(&original, &event, std::slice::from_ref(&page), "unknown")
                .unwrap_err()
                .code,
            "encoding_unsupported"
        );
        let mut unrepresentable_page = page.clone();
        let NpcCommand::ShowMessage { lines } = &mut unrepresentable_page.commands[0] else {
            panic!("greeting message")
        };
        lines[0] = "Olá 😀".to_owned();
        let unrepresentable_event = NewNpcEvent {
            greeting: "Olá 😀",
            ..event.clone()
        };
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &unrepresentable_event,
                &[unrepresentable_page],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "text_not_representable"
        );
        let mut oversized_line_page = page.clone();
        let NpcCommand::ShowMessage { lines } = &mut oversized_line_page.commands[0] else {
            panic!("greeting message")
        };
        lines[0] = "x".repeat(MAX_MESSAGE_LINE_BYTES + 1);
        let oversized_line = "x".repeat(MAX_MESSAGE_LINE_BYTES + 1);
        let oversized_line_event = NewNpcEvent {
            greeting: &oversized_line,
            ..event.clone()
        };
        assert_eq!(
            append_npc_event_with_pages(
                &original,
                &oversized_line_event,
                &[oversized_line_page],
                "windows-1252",
            )
            .unwrap_err()
            .code,
            "message_line_too_large"
        );

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0001.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
            for text in [
                "Guardião",
                "Olá, viajante!",
                "Você está pronto para a missão?",
                "Aceitar missão",
                "Agora não",
                "Ótimo! Sua missão começa agora.",
                "Até logo, viajante!",
            ] {
                assert!(xml.contains(text), "missing {text}");
            }
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn choice_npc_rejects_invalid_cancel_and_unsupported_branch_commands() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Mercador",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Ola",
        };
        let make_page = |cancel_behavior, first_commands| NpcPageSpec {
            id: 1,
            order: 1,
            condition: NpcPageCondition::Unconditional,
            layer: 1,
            character_name: "People2".to_owned(),
            character_index: 3,
            trigger: NpcTrigger::Action,
            movement: NpcMovement::Stationary,
            movement_route: None,
            commands: vec![
                NpcCommand::ShowMessage {
                    lines: vec!["Ola".to_owned()],
                },
                NpcCommand::ShowChoices {
                    cancel_behavior,
                    choices: vec![
                        NpcChoice {
                            text: "A".to_owned(),
                            commands: first_commands,
                        },
                        NpcChoice {
                            text: "B".to_owned(),
                            commands: vec![NpcChoiceCommand::ShowMessage {
                                lines: vec!["B".to_owned()],
                            }],
                        },
                    ],
                },
            ],
        };
        let invalid_cancel = make_page(
            NpcChoiceCancelBehavior::SelectChoice { index: 2 },
            vec![NpcChoiceCommand::ShowMessage {
                lines: vec!["A".to_owned()],
            }],
        );
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &[invalid_cancel], "windows-1252")
                .unwrap_err()
                .code,
            "npc_choice_cancel_invalid"
        );
        let unsupported_branch = make_page(
            NpcChoiceCancelBehavior::Disallow,
            vec![
                NpcChoiceCommand::ShowMessage {
                    lines: vec!["A".to_owned()],
                },
                NpcChoiceCommand::ShowMessage {
                    lines: vec!["B".to_owned()],
                },
            ],
        );
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &[unsupported_branch], "windows-1252")
                .unwrap_err()
                .code,
            "npc_choice_branch_unsupported"
        );
    }

    #[test]
    fn two_page_npc_rejects_wrong_switch_order_and_unsupported_command_payloads() {
        let original = lmu_fixture(b"Hello");
        let event = NewNpcEvent {
            id: 8,
            name: "Merchant",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 7,
            greeting: "Hello",
        };
        let mut pages = [
            NpcPageSpec {
                id: 1,
                order: 1,
                condition: NpcPageCondition::Unconditional,
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
                movement_route: None,
                commands: vec![
                    NpcCommand::ShowMessage {
                        lines: vec!["Hello".to_owned()],
                    },
                    NpcCommand::ActivateSwitch { switch_id: 1 },
                ],
            },
            NpcPageSpec {
                id: 2,
                order: 2,
                condition: NpcPageCondition::SwitchOn { switch_id: 1 },
                layer: 1,
                character_name: "People2".to_owned(),
                character_index: 7,
                trigger: NpcTrigger::Action,
                movement: NpcMovement::Stationary,
                movement_route: None,
                commands: vec![NpcCommand::ShowMessage {
                    lines: vec!["Again".to_owned()],
                }],
            },
        ];
        pages[1].condition = NpcPageCondition::SwitchOn { switch_id: 2 };
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252")
                .unwrap_err()
                .code,
            "npc_page_profile_invalid"
        );
        pages[1].condition = NpcPageCondition::SwitchOn { switch_id: 1 };
        pages[0].commands[1] = NpcCommand::ActivateSwitch { switch_id: 0 };
        assert_eq!(
            append_npc_event_with_pages(&original, &event, &pages, "windows-1252")
                .unwrap_err()
                .code,
            "npc_page_profile_invalid"
        );
    }

    #[test]
    fn rejects_unsafe_or_noncanonical_new_npc_event_requests() {
        let original = lmu_fixture(b"Hello");
        let mut event = NewNpcEvent {
            id: 8,
            name: "Comerciante",
            x: 4,
            y: 5,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Hello",
        };
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    id: 9,
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_id_not_next"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    layer: 3,
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_invalid"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    name: "NPC with a long name",
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_name_too_large"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    greeting: "Olá 😀",
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "text_not_representable"
        );
        assert_eq!(
            append_npc_event(
                &original,
                &NewNpcEvent {
                    greeting: "line 1\nline 2",
                    ..event.clone()
                },
                "windows-1252"
            )
            .unwrap_err()
            .code,
            "npc_event_text_invalid"
        );
        event.character_name = "../People2";
        assert_eq!(
            append_npc_event(&original, &event, "windows-1252")
                .unwrap_err()
                .code,
            "npc_graphic_reference_invalid"
        );
    }

    #[test]
    fn message_edit_detects_reordered_known_fields_in_an_unmodified_object() {
        let original = lmu_fixture(b"Hello");
        let before = lcf_audit::audit_bytes(&original);
        let rewritten =
            replace_event_message_line(&original, 7, 1, 1, "Welcome", "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);
        let page_path = "Map.events[id=7].Event.pages[id=1].EventPage";
        let condition_path = format!("{page_path}.condition");
        let flags_path = format!("{condition_path}.EventPageCondition.flags");
        let actor_path = format!("{condition_path}.EventPageCondition.actor_id");
        let condition = unique_chunk(&after, &condition_path).unwrap();
        let flags = unique_chunk(&after, &flags_path).unwrap();
        let actor = unique_chunk(&after, &actor_path).unwrap();
        let flags_end = flags.payload_offset + flags.size;
        let actor_end = actor.payload_offset + actor.size;
        assert_eq!(flags_end, actor.offset);

        let condition_end = condition.payload_offset + condition.size;
        let mut reordered_payload = Vec::new();
        reordered_payload.extend_from_slice(&rewritten[condition.payload_offset..flags.offset]);
        reordered_payload.extend_from_slice(&rewritten[actor.offset..actor_end]);
        reordered_payload.extend_from_slice(&rewritten[flags.offset..flags_end]);
        reordered_payload.extend_from_slice(&rewritten[actor_end..condition_end]);
        let reordered_chunk = rebuild_chunk(&rewritten, condition, &reordered_payload).unwrap();
        let reordered = apply_replacements(
            &rewritten,
            0,
            rewritten.len(),
            &[Replacement {
                start: condition.offset,
                end: condition_end,
                bytes: reordered_chunk,
            }],
        )
        .unwrap();
        let reordered_report = lcf_audit::audit_bytes(&reordered);
        assert_eq!(reordered_report.status, "ok");
        assert_ne!(
            condition.payload_sha256,
            unique_chunk(&reordered_report, &condition_path)
                .unwrap()
                .payload_sha256
        );
        assert_eq!(
            flags.payload_sha256,
            unique_chunk(&reordered_report, &flags_path)
                .unwrap()
                .payload_sha256
        );
        assert_eq!(
            actor.payload_sha256,
            unique_chunk(&reordered_report, &actor_path)
                .unwrap()
                .payload_sha256
        );

        let command_path = format!("{page_path}.event_commands");
        let size_path = format!("{page_path}.event_commands_size");
        let changed_paths = [
            "Map.events",
            "Map.events[id=7].Event.pages",
            command_path.as_str(),
            size_path.as_str(),
        ];
        assert!(!unmodified_chunks_preserved(
            &before,
            &reordered_report,
            &changed_paths,
        ));
    }

    #[test]
    fn rejects_malformed_commands_wrong_target_and_unrepresentable_text() {
        let original = lmu_fixture(b"Hello");
        let wrong_index =
            replace_event_message_line(&original, 7, 1, 0, "Alterar", "windows-1252").unwrap_err();
        assert_eq!(wrong_index.code, "target_is_not_message_line");

        let unrepresentable =
            replace_event_message_line(&original, 7, 1, 1, "Olá 😀", "windows-1252").unwrap_err();
        assert_eq!(unrepresentable.code, "text_not_representable");

        let mut malformed = lmu_fixture(b"Hello");
        let report = lcf_audit::audit_bytes(&malformed);
        let command = report
            .chunks
            .iter()
            .find(|chunk| chunk.logical_path.ends_with(".event_commands"))
            .unwrap();
        malformed[command.payload_offset + command.size - 1] = 1;
        let error =
            replace_event_message_line(&malformed, 7, 1, 1, "Alterar", "windows-1252").unwrap_err();
        assert_eq!(error.code, "event_command_terminator_invalid");
    }

    #[test]
    fn real_disposable_fixture_dialogue_rewrite_reads_back_when_configured() {
        let (Ok(source_path), Ok(converter)) = (
            std::env::var("SGD_MAKER_REAL_LMU_FIXTURE"),
            std::env::var("SGD_MAKER_LCF2XML"),
        ) else {
            return;
        };
        let source_path = PathBuf::from(source_path);
        let original = fs::read(&source_path).unwrap();
        let rewritten =
            replace_event_message_line(&original, 9, 1, 2, "R03: Olá, viajante!", "windows-1252")
                .unwrap();

        let directory = unique_temp_directory();
        let map_path = directory.join("Map0001.lmu");
        fs::write(&map_path, rewritten).unwrap();
        let result = Command::new(converter)
            .args(["--2k3", "--encoding", "windows-1252"])
            .arg(&map_path)
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let xml = fs::read_to_string(directory.join("Map0001.emu")).unwrap();
        assert!(xml.contains("R03: Olá, viajante!"));
        assert_eq!(fs::read(&source_path).unwrap(), original);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn real_disposable_fixture_npc_preview_preserves_existing_events_when_configured() {
        let Ok(source_path) = std::env::var("SGD_MAKER_NPC_PREVIEW_LMU") else {
            return;
        };
        let source_path = PathBuf::from(source_path);
        let original = fs::read(&source_path).unwrap();
        let before = lcf_audit::audit_bytes(&original);
        assert_eq!(before.status, "ok");
        let max_id = before
            .chunks
            .iter()
            .filter_map(|chunk| {
                let id = chunk.logical_path.strip_prefix("Map.events[id=")?;
                let (id, _) = id.split_once("].Event")?;
                id.parse::<u32>().ok()
            })
            .max()
            .expect("the disposable fixture map must contain at least one event");
        let event = NewNpcEvent {
            id: max_id + 1,
            name: "Comerciante",
            x: 8,
            y: 6,
            layer: 1,
            character_name: "People2",
            character_index: 3,
            greeting: "Olá, viajante!",
        };
        let rewritten = append_npc_event(&original, &event, "windows-1252").unwrap();
        let after = lcf_audit::audit_bytes(&rewritten);

        assert_eq!(after.status, "ok");
        assert!(existing_event_chunks_preserved(&before, &after, event.id));
        assert!(chunks_outside_events_preserved(&before, &after));
        assert!(after.chunks.iter().any(|chunk| {
            chunk.logical_path == format!("Map.events[id={}].Event.name", event.id)
        }));
        let trigger = unique_chunk(
            &after,
            &format!(
                "Map.events[id={}].Event.pages[id=1].EventPage.trigger",
                event.id
            ),
        )
        .unwrap();
        assert_eq!(
            rewritten[trigger.payload_offset], 0,
            "action-button trigger"
        );
        assert_eq!(fs::read(&source_path).unwrap(), original);

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = unique_temp_directory();
            let map_path = directory.join("Map0002.lmu");
            fs::write(&map_path, rewritten).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&map_path)
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.join("Map0002.emu")).unwrap();
            assert!(xml.contains("Comerciante"));
            assert!(xml.contains("Olá, viajante!"));
            fs::remove_dir_all(directory).unwrap();
        }
    }

    fn sample_ldb_with_one_skill_and_unknown_chunk() -> Vec<u8> {
        let mut skill_record = Vec::new();
        skill_record.extend(chunk(0x01, b"Slash"));
        skill_record.extend(chunk(0x08, &encode_varint(0)));
        skill_record.extend(chunk(0x0c, &encode_varint(0)));
        skill_record.extend(chunk(0x0e, &encode_varint(1)));
        skill_record.extend(chunk(0x1f, &[1]));
        skill_record.extend(chunk(0x7e, b"skill-opaque"));
        skill_record.push(0);

        let mut skills = encode_varint(1);
        skills.extend(encode_varint(1));
        skills.extend(skill_record);

        let mut actors = encode_varint(1);
        actors.extend(encode_varint(1));
        actors.extend(chunk(0x01, b"Brian"));
        actors.push(0);

        let mut ldb = encode_varint(b"LcfDataBase".len() as u32);
        ldb.extend_from_slice(b"LcfDataBase");
        ldb.extend(chunk(0x0b, &actors));
        ldb.extend(chunk(0x0c, &skills));
        ldb.extend(chunk(0x7e, b"root-opaque"));
        ldb.push(0);
        ldb
    }

    fn valid_offensive_skill(id: u32) -> NewDatabaseSkill<'static> {
        NewDatabaseSkill {
            id,
            name: "Flame Strike",
            description: "Deals fire damage to one enemy",
            using_message1: "casts Flame Strike!",
            using_message2: "",
            failure_message: 0,
            skill_type: 0,
            sp_type: 0,
            sp_percent: 0,
            sp_cost: 4,
            scope: 0,
            switch_id: 1,
            animation_id: 45,
            occasion_field: false,
            occasion_battle: true,
            physical_rate: 0,
            magical_rate: 4,
            variance: 4,
            power: 45,
            hit: 100,
            affect_hp: true,
            affect_sp: false,
            affect_attack: false,
            affect_defense: false,
            affect_spirit: false,
            affect_agility: false,
            absorb_damage: false,
            ignore_defense: false,
            state_effects: Vec::new(),
            attribute_effects: Vec::new(),
            battler_animation_id: Some(13),
        }
    }

    #[test]
    fn append_database_skill_creates_offensive_and_recovery_and_preserves_unknown_chunks() {
        let input = sample_ldb_with_one_skill_and_unknown_chunk();
        assert_eq!(database_skill_record_count(&input).unwrap(), 1);

        let after_offensive = append_database_skill(&input, &valid_offensive_skill(2)).unwrap();
        assert_eq!(database_skill_record_count(&after_offensive).unwrap(), 2);
        let audit_off = lcf_audit::audit_bytes(&after_offensive);
        assert_eq!(audit_off.status, "ok");
        assert!(audit_off.chunks.iter().any(|c| c.logical_path
            == "Database.skills[id=1].Skill.unknown_0x7e"
            && !c.recognized));
        assert!(
            audit_off
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.unknown_0x7e" && !c.recognized)
        );
        assert_eq!(
            unique_chunk(&audit_off, "Database.skills[id=2].Skill.name")
                .unwrap()
                .size,
            "Flame Strike".len()
        );

        let recovery = NewDatabaseSkill {
            id: 3,
            name: "Field Mend",
            description: "Restores 40 HP to one ally",
            using_message1: "casts Field Mend!",
            using_message2: "",
            failure_message: 0,
            skill_type: 5,
            sp_type: 0,
            sp_percent: 0,
            sp_cost: 3,
            scope: 3,
            switch_id: 1,
            animation_id: 45,
            occasion_field: true,
            occasion_battle: false,
            physical_rate: 0,
            magical_rate: 2,
            variance: 2,
            power: 40,
            hit: 100,
            affect_hp: true,
            affect_sp: false,
            affect_attack: false,
            affect_defense: false,
            affect_spirit: false,
            affect_agility: false,
            absorb_damage: false,
            ignore_defense: false,
            state_effects: Vec::new(),
            attribute_effects: Vec::new(),
            battler_animation_id: Some(13),
        };
        let after_recovery = append_database_skill(&after_offensive, &recovery).unwrap();
        assert_eq!(database_skill_record_count(&after_recovery).unwrap(), 3);
    }

    #[test]
    fn append_database_skill_rejects_invalid_ids_bounds_encoding_and_incompatible_fields() {
        let input = sample_ldb_with_one_skill_and_unknown_chunk();

        assert_eq!(
            append_database_skill(&input, &valid_offensive_skill(1))
                .unwrap_err()
                .code,
            "skill_id_not_next"
        );
        assert_eq!(
            append_database_skill(&input, &valid_offensive_skill(0))
                .unwrap_err()
                .code,
            "skill_id_invalid"
        );

        let mut bad_name = valid_offensive_skill(2);
        bad_name.name = "NameExceeding20Bytes!";
        assert_eq!(
            append_database_skill(&input, &bad_name).unwrap_err().code,
            "skill_name_invalid"
        );

        let mut non_ascii = valid_offensive_skill(2);
        non_ascii.name = "Fogo Ç";
        assert_eq!(
            append_database_skill(&input, &non_ascii).unwrap_err().code,
            "skill_name_invalid"
        );

        let mut out_of_bounds = valid_offensive_skill(2);
        out_of_bounds.power = 10_000;
        assert_eq!(
            append_database_skill(&input, &out_of_bounds)
                .unwrap_err()
                .code,
            "skill_field_out_of_range"
        );

        let mut bad_sp = valid_offensive_skill(2);
        bad_sp.sp_type = 0;
        bad_sp.sp_percent = 10;
        assert_eq!(
            append_database_skill(&input, &bad_sp).unwrap_err().code,
            "skill_sp_cost_incompatible"
        );

        let mut bad_absorb = valid_offensive_skill(2);
        bad_absorb.scope = 3; // ally
        bad_absorb.absorb_damage = true;
        assert_eq!(
            append_database_skill(&input, &bad_absorb).unwrap_err().code,
            "skill_absorb_scope_incompatible"
        );

        let mut no_effect = valid_offensive_skill(2);
        no_effect.affect_hp = false;
        assert_eq!(
            append_database_skill(&input, &no_effect).unwrap_err().code,
            "skill_effect_missing"
        );
    }

    #[test]
    fn r10_07_5a_lcf_ber_and_truncation_edge_properties() {
        for (value, expected_len) in [
            (0u32, 1usize),
            (127, 1),
            (128, 2),
            (16_383, 2),
            (16_384, 3),
            (1_048_575, 3),
            (u32::MAX, 5),
        ] {
            let encoded = encode_varint(value);
            assert_eq!(encoded.len(), expected_len);
            if expected_len > 1 {
                assert!(encoded[..expected_len - 1].iter().all(|b| b & 0x80 != 0));
            }
            assert_eq!(encoded[expected_len - 1] & 0x80, 0);
        }

        let input = sample_ldb_with_one_skill_and_unknown_chunk();
        for cut in [
            0usize,
            5,
            input.len() / 2,
            (input.len() / 2).saturating_add(1),
        ] {
            assert!(append_database_skill(&input[..cut], &valid_offensive_skill(2)).is_err());
        }
    }

    #[test]
    fn r10_07_5a_lcf_skill_and_actor_golden_sha256_stability() {
        use sha2::{Digest, Sha256};

        let ldb_skills = sample_ldb_with_one_skill_and_unknown_chunk();
        let out_off = append_database_skill(&ldb_skills, &valid_offensive_skill(2)).unwrap();
        let mut rec = valid_offensive_skill(2);
        rec.name = "Field Mend";
        rec.description = "Restores 40 HP";
        rec.sp_cost = 3;
        rec.power = 40;
        rec.scope = 3;
        rec.occasion_battle = true;
        let out_rec = append_database_skill(&ldb_skills, &rec).unwrap();

        let hash_off = format!("{:x}", Sha256::digest(&out_off));
        let hash_rec = format!("{:x}", Sha256::digest(&out_rec));
        assert_ne!(hash_off, hash_rec);
        assert_eq!(database_skill_record_count(&out_off).unwrap(), 2);
        assert_eq!(database_skill_record_count(&out_rec).unwrap(), 2);
        assert_eq!(
            hash_off,
            format!(
                "{:x}",
                Sha256::digest(
                    append_database_skill(&ldb_skills, &valid_offensive_skill(2)).unwrap()
                )
            )
        );

        let ldb_actor = ldb_fixture(1, b"Brian");
        let blank_actor = NewDatabaseActor {
            id: 2,
            name: "Exploradora",
            title: "Ruinas",
            initial_level: Some(1),
            final_level: Some(99),
            class_id: None,
            parameter_curves: None,
            initial_equipment: None,
            skill_learnings: None,
            character_graphic: None,
            face_graphic: None,
            battler_animation_id: None,
        };
        let out_actor = append_database_actor(&ldb_actor, &blank_actor).unwrap();
        assert_eq!(database_actor_record_count(&out_actor).unwrap(), 2);
        assert_eq!(
            format!("{:x}", Sha256::digest(&out_actor)),
            format!(
                "{:x}",
                Sha256::digest(append_database_actor(&ldb_actor, &blank_actor).unwrap())
            )
        );
    }

    #[test]
    fn append_database_state_roundtrip_all_42_fields_and_preserves_unknown_chunks() {
        let mut state1_rec = Vec::new();
        state1_rec.extend(crate::lcf_binary::encode_varint(1));
        push_chunk(&mut state1_rec, 0x01, b"Death");
        push_chunk(&mut state1_rec, 0x7e, b"unknown_state_field");
        state1_rec.extend(crate::lcf_binary::encode_varint(0));
        let mut states_payload = crate::lcf_binary::encode_varint(1);
        states_payload.extend(state1_rec);

        let mut ldb = Vec::new();
        let header = b"LcfDataBase";
        ldb.extend(crate::lcf_binary::encode_varint(header.len() as u32));
        ldb.extend(header);
        push_chunk(&mut ldb, 0x12, &states_payload);
        push_chunk(&mut ldb, 0x7d, b"unknown_root_chunk");
        ldb.extend(crate::lcf_binary::encode_varint(0));

        let new_state = crate::lcf_lossless::NewDatabaseState {
            id: 2,
            name: b"Bleed",
            state_type: 1,
            color: 5,
            priority: 65,
            restriction: 2,
            a_rate: 100,
            b_rate: 80,
            c_rate: 60,
            d_rate: 30,
            e_rate: 0,
            hold_turn: 3,
            auto_release_prob: 25,
            release_by_damage: 50,
            affect_type: 2,
            affect_attack: true,
            affect_defense: true,
            affect_spirit: true,
            affect_agility: true,
            reduce_hit_ratio: 75,
            avoid_attacks: true,
            reflect_magic: true,
            cursed: true,
            battler_animation_id: 12,
            restrict_skill: true,
            restrict_skill_level: 10,
            restrict_magic: true,
            restrict_magic_level: 10,
            hp_change_type: 1,
            sp_change_type: 2,
            message_actor: b" is bleeding!",
            message_enemy: b" bleeds!",
            message_already: b" still bleeds!",
            message_affected: b" suffers bleed!",
            message_recovery: b" recovered!",
            hp_change_max: 5,
            hp_change_val: 15,
            hp_change_map_steps: 10,
            hp_change_map_val: 2,
            sp_change_max: 3,
            sp_change_val: 4,
            sp_change_map_steps: 8,
            sp_change_map_val: 1,
        };
        let out = crate::lcf_lossless::append_database_state(&ldb, &new_state).unwrap();
        assert_eq!(
            crate::lcf_lossless::database_state_record_count(&out).unwrap(),
            2
        );
        let audit = lcf_audit::audit_bytes(&out);
        assert_eq!(audit.status, "ok");
        assert!(audit.chunks.iter().any(|c| c.logical_path
            == "Database.states[id=1].State.unknown_0x7e"
            && !c.recognized));
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.unknown_0x7d" && !c.recognized)
        );
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.states[id=2].State.sp_change_map_val")
        );
    }

    #[test]
    fn append_database_attribute_roundtrip_and_preserves_unknown_chunks() {
        let mut a1_rec = Vec::new();
        a1_rec.extend(crate::lcf_binary::encode_varint(1));
        push_chunk(&mut a1_rec, 0x01, b"Sword");
        push_chunk(&mut a1_rec, 0x7e, b"unknown_attr_field");
        a1_rec.extend(crate::lcf_binary::encode_varint(0));
        let mut attrs_payload = crate::lcf_binary::encode_varint(1);
        attrs_payload.extend(a1_rec);

        let mut ldb = Vec::new();
        let header = b"LcfDataBase";
        ldb.extend(crate::lcf_binary::encode_varint(header.len() as u32));
        ldb.extend(header);
        push_chunk(&mut ldb, 0x11, &attrs_payload);
        push_chunk(&mut ldb, 0x7d, b"unknown_root_chunk");
        ldb.extend(crate::lcf_binary::encode_varint(0));

        let new_attr = crate::lcf_lossless::NewDatabaseAttribute {
            id: 2,
            name: b"Arcane",
            attribute_type: 1,
            a_rate: 250,
            b_rate: 175,
            c_rate: 120,
            d_rate: 60,
            e_rate: 10,
        };
        let out = crate::lcf_lossless::append_database_attribute(&ldb, &new_attr).unwrap();
        assert_eq!(
            crate::lcf_lossless::database_attribute_record_count(&out).unwrap(),
            2
        );
        let audit = lcf_audit::audit_bytes(&out);
        assert_eq!(audit.status, "ok");
        assert!(audit.chunks.iter().any(|c| c.logical_path
            == "Database.attributes[id=1].Attribute.unknown_0x7e"
            && !c.recognized));
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.unknown_0x7d" && !c.recognized)
        );
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.attributes[id=2].Attribute.e_rate")
        );
    }

    fn class_test_ldb() -> Vec<u8> {
        let mut c1 = Vec::new();
        c1.extend(crate::lcf_binary::encode_varint(1));
        push_chunk(&mut c1, 0x01, b"Hero A");
        push_chunk(&mut c1, 0x7e, b"unknown_class_field");
        c1.extend(crate::lcf_binary::encode_varint(0));
        let mut payload = crate::lcf_binary::encode_varint(1);
        payload.extend(c1);
        let mut ldb = Vec::new();
        let header = b"LcfDataBase";
        ldb.extend(crate::lcf_binary::encode_varint(header.len() as u32));
        ldb.extend(header);
        push_chunk(&mut ldb, 0x1e, &payload);
        push_chunk(&mut ldb, 0x7d, b"unknown_root_chunk");
        ldb.extend(crate::lcf_binary::encode_varint(0));
        ldb
    }

    fn class_test_curves() -> ActorParameterCurves {
        let curve = |base: i16| (0..99).map(|i| base + i as i16).collect::<Vec<_>>();
        ActorParameterCurves {
            max_hp: curve(100),
            max_sp: vec![0; 99],
            attack: curve(10),
            defense: curve(10),
            spirit: curve(10),
            agility: curve(10),
        }
    }

    fn class_test_value<'a>(
        curves: &'a ActorParameterCurves,
        learnings: &'a [ActorSkillLearning],
    ) -> crate::lcf_lossless::NewDatabaseClass<'a> {
        crate::lcf_lossless::NewDatabaseClass {
            id: 2,
            name: b"Guardian",
            two_weapon: true,
            lock_equipment: false,
            auto_battle: false,
            super_guard: true,
            parameter_curves: curves,
            exp_base: 30,
            exp_inflation: 40,
            exp_correction: -20,
            battler_animation_id: Some(3),
            skill_learnings: learnings,
            state_ranks: &[2, 0],
            attribute_ranks: &[2, 2, 4],
            battle_commands: crate::lcf_lossless::CLASS_DEFAULT_BATTLE_COMMANDS,
        }
    }

    #[test]
    fn append_database_class_roundtrip_and_preserves_unknown_chunks() {
        let ldb = class_test_ldb();
        let curves = class_test_curves();
        let learnings = [
            ActorSkillLearning {
                level: 1,
                skill_id: 1,
            },
            ActorSkillLearning {
                level: 5,
                skill_id: 2,
            },
        ];
        let out = crate::lcf_lossless::append_database_class(
            &ldb,
            &class_test_value(&curves, &learnings),
        )
        .unwrap();
        assert_eq!(
            crate::lcf_lossless::database_class_record_count(&out).unwrap(),
            2
        );
        let audit = lcf_audit::audit_bytes(&out);
        assert_eq!(audit.status, "ok");
        for path in [
            "Database.classes[id=2].Class.name",
            "Database.classes[id=2].Class.super_guard",
            "Database.classes[id=2].Class.parameters",
            "Database.classes[id=2].Class.exp_correction",
            "Database.classes[id=2].Class.skills",
            "Database.classes[id=2].Class.battle_commands",
        ] {
            assert!(
                audit.chunks.iter().any(|c| c.logical_path == path),
                "{path}"
            );
        }
        assert!(audit.chunks.iter().any(|c| c.logical_path
            == "Database.classes[id=1].Class.unknown_0x7e"
            && !c.recognized));
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.unknown_0x7d" && !c.recognized)
        );
        // The original prefix before the classes array is untouched.
        assert_eq!(&out[..12], &ldb[..12]);
    }

    #[test]
    fn append_database_class_initializes_missing_empty_collection_losslessly() {
        let fixture = include_bytes!("../../../../fixtures/ci/minimal-lcf/RPG_RT.ldb");
        let fixture_audit = lcf_audit::audit_bytes(fixture);
        let collection = fixture_audit
            .chunks
            .iter()
            .find(|chunk| chunk.logical_path == "Database.classes")
            .unwrap();
        let collection_end = collection.payload_offset + collection.size;
        let mut ldb = fixture[..collection.offset].to_vec();
        ldb.extend_from_slice(&fixture[collection_end..]);
        let curves = class_test_curves();
        let learnings: [ActorSkillLearning; 0] = [];
        let mut class = class_test_value(&curves, &learnings);
        class.id = 1;
        let before = lcf_audit::audit_bytes(&ldb);
        assert!(
            before
                .chunks
                .iter()
                .all(|chunk| chunk.logical_path != "Database.classes")
        );
        let after_bytes = crate::lcf_lossless::append_database_class(&ldb, &class).unwrap();
        let after = lcf_audit::audit_bytes(&after_bytes);
        assert_eq!(after.status, "ok");
        assert_eq!(
            crate::lcf_lossless::database_class_record_count(&after_bytes).unwrap(),
            1
        );
        for original in before.chunks {
            let preserved = after
                .chunks
                .iter()
                .find(|chunk| chunk.logical_path == original.logical_path)
                .unwrap_or_else(|| panic!("lost {}", original.logical_path));
            assert_eq!(
                preserved.payload_sha256, original.payload_sha256,
                "changed {}",
                original.logical_path
            );
        }
    }

    #[test]
    fn append_database_class_rejects_invalid_inputs() {
        let ldb = class_test_ldb();
        let curves = class_test_curves();
        let learnings: [ActorSkillLearning; 0] = [];
        let check = |mutate: &dyn Fn(&mut crate::lcf_lossless::NewDatabaseClass<'_>),
                     code: &str| {
            let mut class = class_test_value(&curves, &learnings);
            mutate(&mut class);
            let err = crate::lcf_lossless::append_database_class(&ldb, &class).unwrap_err();
            assert_eq!(err.code, code);
        };
        check(&|c| c.id = 3, "class_id_not_next");
        check(&|c| c.id = 0, "class_id_out_of_range");
        check(&|c| c.name = b"", "class_name_invalid");
        check(&|c| c.name = b"tab\there", "class_name_invalid");
        check(&|c| c.exp_base = 0, "class_exp_curve_out_of_range");
        check(&|c| c.state_ranks = &[5], "class_state_rank_out_of_range");
        check(
            &|c| c.attribute_ranks = &[9],
            "class_attribute_rank_out_of_range",
        );
        check(
            &|c| c.battler_animation_id = Some(0),
            "class_battler_animation_out_of_range",
        );
        check(
            &|c| c.battle_commands[0] = -2,
            "class_battle_command_out_of_range",
        );
        let mut short = class_test_curves();
        short.attack.pop();
        let mut class = class_test_value(&short, &learnings);
        class.id = 2;
        let err = crate::lcf_lossless::append_database_class(&ldb, &class).unwrap_err();
        assert_eq!(err.code, "class_parameter_curve_invalid");
    }
}
