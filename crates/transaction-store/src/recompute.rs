use super::journal::*;
use super::{StagingError, StagingReceipt, TransactionAuthorization};
use std::path::Path;

pub(super) struct VerifiedAppliedEncodingTransaction {
    pub(super) receipt: StagingReceipt,
    pub(super) before_bytes: Vec<u8>,
}

pub(super) fn verify_applied_encoding_transaction(
    project_root: &Path,
    project_id: &str,
    directory: &Path,
    transaction_id: &str,
    journal: &TransactionJournal,
    evidence_sha256: &str,
    encoding: &str,
) -> Result<VerifiedAppliedEncodingTransaction, StagingError> {
    let manifest = read_manifest(&directory.join(MANIFEST_FILE), "staging_manifest_invalid")?;
    validate_manifest_identity(&manifest, project_id, transaction_id, "staged")?;
    let receipt = receipt(&manifest);
    validate_receipt(&receipt)?;
    ensure_supported_operation(&receipt.operation)?;
    let proof = receipt
        .operation
        .get("encoding_serialization")
        .filter(|_| {
            receipt
                .operation
                .get("operation")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|operation| {
                    matches!(
                        operation,
                        "event.message_line.replace"
                            | "event.npc.create"
                            | "database.actor_name.replace"
                    )
                })
        })
        .ok_or_else(|| {
            error(
                "encoding_lineage_gap",
                "An applied transaction in the revision chain has no encoding serialization proof.",
            )
        })?;
    let source = proof.get("source").and_then(serde_json::Value::as_str);
    let validation = proof.get("validation").and_then(serde_json::Value::as_str);
    let source_and_validation_match = matches!(
        (source, validation),
        (
            Some("editor_runtime_evidence"),
            Some("editor_runtime_evidence_matched")
        ) | (
            Some("editor_runtime_evidence_continuity"),
            Some("editor_runtime_evidence_continuity_verified")
        )
    );
    if !source_and_validation_match
        || proof
            .get("evidence_sha256")
            .and_then(serde_json::Value::as_str)
            != Some(evidence_sha256)
        || proof
            .get("effective_encoding")
            .and_then(serde_json::Value::as_str)
            != Some(encoding)
        || proof
            .get("requested_encoding")
            .and_then(serde_json::Value::as_str)
            != Some(encoding)
    {
        return Err(error(
            "encoding_lineage_proof_mismatch",
            "An applied transaction does not carry the exact editor/runtime encoding evidence being resolved.",
        ));
    }
    let before_bytes = read_regular_file(&directory.join(BEFORE_FILE), "staging_file_invalid")?;
    let after_bytes = read_regular_file(&directory.join(AFTER_FILE), "staging_file_invalid")?;
    if sha256(&before_bytes) != receipt.before_sha256
        || sha256(&after_bytes) != receipt.after_sha256
    {
        return Err(error(
            "staging_hash_mismatch",
            "A transaction bundle no longer matches its recorded before/after hashes.",
        ));
    }
    let contents = transaction_contents(directory)?;
    let mode = authorization_mode_from_contents(&contents)?.ok_or_else(|| {
        error(
            "transaction_authorization_missing",
            "An applied transaction has no valid approval or QA authorization record.",
        )
    })?;
    let authorization = read_transaction_authorization(directory, mode)?;
    let connection_name = match &authorization {
        TransactionAuthorization::Human(receipt) => receipt.connection_name.as_str(),
        TransactionAuthorization::QaAutomatic(receipt) => receipt.connection_name.as_str(),
    };
    verify_transaction_authorization(
        &receipt,
        &authorization,
        authorization.digest(),
        project_root,
        connection_name,
    )?;
    validate_journal(journal, &receipt, &authorization)?;
    let last_event = journal.events.last().ok_or_else(|| {
        error(
            "transaction_journal_mismatch",
            "An applied transaction journal has no committed applied event.",
        )
    })?;
    if journal.state != "applied"
        || journal.applied_revision != journal.planned_applied_revision
        || last_event.state != "applied"
        || last_event.project_revision.as_deref() != journal.applied_revision.as_deref()
        || last_event.source_sha256 != receipt.after_sha256
    {
        return Err(error(
            "transaction_journal_mismatch",
            "The applied journal event does not match the authorized transaction and output hash.",
        ));
    }
    Ok(VerifiedAppliedEncodingTransaction {
        receipt,
        before_bytes,
    })
}

/// Restricts the opt-in write process to the exact disposable project passed at
/// startup. This prevents any MCP argument from widening its write boundary.
///
pub(super) fn ensure_supported_operation(
    operation: &serde_json::Value,
) -> Result<(), StagingError> {
    match operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
    {
        Some("event.message_line.replace" | "event.npc.create") => Ok(()),
        Some(
            "database.animation.cell.scalar.replace" | "database.animation.timing.scalar.replace",
        ) => {
            let is_cell = operation["operation"] == "database.animation.cell.scalar.replace";
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    let shared = matches!(
                        key.as_str(),
                        "operation"
                            | "animation_id"
                            | "field"
                            | "expected_value"
                            | "replacement_value"
                            | "preservation_verified"
                            | "readback_verified"
                    );
                    shared
                        || (is_cell && matches!(key.as_str(), "frame_id" | "cell_id"))
                        || (!is_cell && key == "timing_id")
                })
            });
            let id_valid = |name: &str| {
                operation
                    .get(name)
                    .and_then(serde_json::Value::as_u64)
                    .is_some_and(|id| id > 0 && id <= u64::from(u32::MAX))
            };
            let field_valid = operation
                .get("field")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|field| {
                    if is_cell {
                        matches!(
                            field,
                            "cell_id"
                                | "x"
                                | "y"
                                | "zoom"
                                | "tone_red"
                                | "tone_green"
                                | "tone_blue"
                                | "tone_gray"
                                | "transparency"
                        )
                    } else {
                        matches!(
                            field,
                            "frame"
                                | "flash_scope"
                                | "flash_red"
                                | "flash_green"
                                | "flash_blue"
                                | "flash_power"
                                | "screen_shake"
                                | "sound_volume"
                                | "sound_tempo"
                                | "sound_balance"
                        )
                    }
                });
            if !keys_valid
                || !id_valid("animation_id")
                || (is_cell && (!id_valid("frame_id") || !id_valid("cell_id")))
                || (!is_cell && !id_valid("timing_id"))
                || !field_valid
                || operation
                    .get("expected_value")
                    .and_then(serde_json::Value::as_i64)
                    .is_none_or(|value| i32::try_from(value).is_err())
                || operation
                    .get("replacement_value")
                    .and_then(serde_json::Value::as_i64)
                    .is_none_or(|value| i32::try_from(value).is_err())
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The animation cell replacement operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.animation.frame.sequence.replace") => {
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "animation_id"
                            | "expected_frame_ids"
                            | "replacement_frame_ids"
                            | "preservation_verified"
                            | "readback_verified"
                    )
                })
            });
            let ids = |name: &str| {
                operation
                    .get(name)
                    .and_then(serde_json::Value::as_array)
                    .filter(|ids| !ids.is_empty() && ids.len() <= 1000)?
                    .iter()
                    .map(|id| {
                        id.as_u64()
                            .and_then(|value| u32::try_from(value).ok())
                            .filter(|value| *value > 0)
                    })
                    .collect::<Option<Vec<_>>>()
            };
            let expected_ids = ids("expected_frame_ids");
            let replacement_ids = ids("replacement_frame_ids");
            let sequence_valid = expected_ids
                .as_ref()
                .zip(replacement_ids.as_ref())
                .is_some_and(|(expected, replacement)| {
                    expected.windows(2).all(|pair| pair[0] < pair[1]) && {
                        let mut expected_sorted = expected.clone();
                        let mut replacement_sorted = replacement.clone();
                        expected_sorted.sort_unstable();
                        replacement_sorted.sort_unstable();
                        expected_sorted == replacement_sorted
                    }
                });
            if !keys_valid
                || !operation
                    .get("animation_id")
                    .and_then(serde_json::Value::as_u64)
                    .is_some_and(|id| id > 0 && id <= u64::from(u32::MAX))
                || !sequence_valid
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The animation frame sequence operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.enemy.battler_hue.replace") => {
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "enemy_id"
                            | "expected_hue"
                            | "replacement_hue"
                            | "preservation_verified"
                            | "readback_verified"
                    )
                })
            });
            let enemy_id = operation
                .get("enemy_id")
                .and_then(serde_json::Value::as_u64);
            let hue_valid = |name: &str| {
                operation
                    .get(name)
                    .and_then(serde_json::Value::as_u64)
                    .is_some_and(|value| value <= 360)
            };
            if !keys_valid
                || enemy_id.is_none_or(|id| !(1..=5000).contains(&id))
                || !hue_valid("expected_hue")
                || !hue_valid("replacement_hue")
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The typed enemy battler hue operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.battler_animation.speed.replace") => {
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "battler_animation_id"
                            | "expected_speed"
                            | "replacement_speed"
                            | "preservation_verified"
                            | "readback_verified"
                    )
                })
            });
            let speed_valid = |name: &str| {
                operation
                    .get(name)
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|value| i32::try_from(value).ok())
                    .is_some_and(|speed| matches!(speed, 8 | 14 | 20))
            };
            let battler_animation_id = operation
                .get("battler_animation_id")
                .and_then(serde_json::Value::as_u64);
            if !keys_valid
                || battler_animation_id.is_none_or(|id| !(1..=5000).contains(&id))
                || !speed_valid("expected_speed")
                || !speed_valid("replacement_speed")
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The typed battler animation speed operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.actor.battler_graphic.replace") => {
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "actor_id"
                            | "expected_character_graphic"
                            | "replacement_character_graphic"
                            | "preservation_verified"
                            | "readback_verified"
                    )
                })
            });
            let graphic_valid = |name: &str| {
                operation.get(name).is_some_and(|graphic| {
                    let fields_valid = graphic.as_object().is_some_and(|fields| {
                        fields.len() == 2
                            && fields.contains_key("name")
                            && fields.contains_key("index")
                    });
                    let filename = graphic.get("name").and_then(serde_json::Value::as_str);
                    let index = graphic.get("index").and_then(serde_json::Value::as_u64);
                    fields_valid
                        && filename.is_some_and(|filename| {
                            !filename.is_empty()
                                && filename.len() <= 255
                                && filename.is_ascii()
                                && !filename.bytes().any(|byte| {
                                    byte.is_ascii_control() || matches!(byte, b'/' | b'\\')
                                })
                        })
                        && index.is_some_and(|index| index <= 7)
                })
            };
            let actor_id = operation
                .get("actor_id")
                .and_then(serde_json::Value::as_u64);
            if !keys_valid
                || actor_id.is_none_or(|id| !(1..=5000).contains(&id))
                || !graphic_valid("expected_character_graphic")
                || !graphic_valid("replacement_character_graphic")
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The actor BattleCharSet operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.actor.battler_animation.replace") => {
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "actor_id"
                            | "expected_battler_animation_id"
                            | "replacement_battler_animation_id"
                            | "preservation_verified"
                            | "readback_verified"
                    )
                })
            });
            let id_valid = |name: &str| {
                operation
                    .get(name)
                    .and_then(serde_json::Value::as_u64)
                    .is_some_and(|id| (1..=5000).contains(&id))
            };
            if !keys_valid
                || !id_valid("actor_id")
                || !id_valid("expected_battler_animation_id")
                || !id_valid("replacement_battler_animation_id")
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The actor battler-animation operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.item.weapon_animation.replace") => {
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "item_id"
                            | "expected_weapon_animation_id"
                            | "replacement_weapon_animation_id"
                            | "preservation_verified"
                            | "readback_verified"
                    )
                })
            });
            let animation_id_valid = |name: &str| {
                operation
                    .get(name)
                    .and_then(serde_json::Value::as_i64)
                    .is_some_and(|id| (1..=32).contains(&id))
            };
            if !keys_valid
                || !operation
                    .get("item_id")
                    .and_then(serde_json::Value::as_u64)
                    .is_some_and(|id| (1..=5000).contains(&id))
                || !animation_id_valid("expected_weapon_animation_id")
                || !animation_id_valid("replacement_weapon_animation_id")
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The item weapon-animation operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.battler_animation.pose.graphic.replace") => {
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "battler_animation_id"
                            | "pose_id"
                            | "expected_battler_graphic"
                            | "replacement_battler_graphic"
                            | "preservation_verified"
                            | "readback_verified"
                    )
                })
            });
            let graphic_valid = |name: &str| {
                operation.get(name).is_some_and(|graphic| {
                    let fields_valid = graphic.as_object().is_some_and(|fields| {
                        fields.len() == 2
                            && fields.contains_key("name")
                            && fields.contains_key("index")
                    });
                    let filename = graphic.get("name").and_then(serde_json::Value::as_str);
                    let index = graphic.get("index").and_then(serde_json::Value::as_u64);
                    fields_valid
                        && filename.is_some_and(|filename| {
                            !filename.is_empty()
                                && filename.len() <= 255
                                && filename.is_ascii()
                                && !filename.bytes().any(|byte| {
                                    byte.is_ascii_control() || matches!(byte, b'/' | b'\\')
                                })
                        })
                        && index.is_some_and(|index| index <= 7)
                })
            };
            let id_valid = |name: &str| {
                operation
                    .get(name)
                    .and_then(serde_json::Value::as_u64)
                    .is_some_and(|id| (1..=5000).contains(&id))
            };
            if !keys_valid
                || !id_valid("battler_animation_id")
                || !id_valid("pose_id")
                || !graphic_valid("expected_battler_graphic")
                || !graphic_valid("replacement_battler_graphic")
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || operation
                    .get("readback_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The battler pose graphic operation is malformed or missing readback metadata.",
                ));
            }
            Ok(())
        }
        Some("database.actor.create") => {
            let actor_id = operation
                .get("new_actor_id")
                .and_then(serde_json::Value::as_u64);
            let name = operation.get("name").and_then(serde_json::Value::as_str);
            let title = operation.get("title").and_then(serde_json::Value::as_str);
            let encoding = operation
                .get("encoding")
                .and_then(serde_json::Value::as_str);
            let existing_actor_count = operation
                .get("existing_actor_count")
                .and_then(serde_json::Value::as_u64);
            let class_id_valid = operation.get("class_id").is_none_or(|value| {
                value
                    .as_u64()
                    .is_some_and(|id| id > 0 && id <= u64::from(u32::MAX))
            });
            let initial_level = operation
                .get("initial_level")
                .and_then(serde_json::Value::as_u64);
            let final_level = operation
                .get("final_level")
                .and_then(serde_json::Value::as_u64);
            let level_bounds_valid =
                match (operation.get("initial_level"), operation.get("final_level")) {
                    (None, None) => true,
                    (Some(_), Some(_)) => {
                        initial_level
                            .zip(final_level)
                            .is_some_and(|(initial, final_level)| {
                                (1..=99).contains(&initial)
                                    && (1..=99).contains(&final_level)
                                    && initial <= final_level
                            })
                    }
                    _ => false,
                };
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "new_actor_id"
                            | "name"
                            | "title"
                            | "class_id"
                            | "initial_level"
                            | "final_level"
                            | "parameter_curves"
                            | "initial_equipment"
                            | "skill_learnings"
                            | "battler_animation_id"
                            | "encoding"
                            | "default_profile"
                            | "created_from_blank_defaults"
                            | "character_graphic"
                            | "face_graphic"
                            | "existing_actor_count"
                            | "preservation_verified"
                    )
                })
            });
            if actor_id.is_none_or(|id| id == 0 || id > u64::from(u32::MAX))
                || name.is_none_or(|value| !valid_actor_creation_text(value, false))
                || title.is_none_or(|value| !valid_actor_creation_text(value, true))
                || encoding != Some("ascii")
                || operation
                    .get("default_profile")
                    .and_then(serde_json::Value::as_str)
                    != Some("rpgmaker2003-steam-1.1.2.1-blank-actor-v1")
                || operation
                    .get("created_from_blank_defaults")
                    .and_then(serde_json::Value::as_bool)
                    != Some(
                        operation.get("parameter_curves").is_none()
                            && operation.get("initial_equipment").is_none()
                            && operation.get("skill_learnings").is_none()
                            && operation.get("battler_animation_id").is_none(),
                    )
                || existing_actor_count.is_none()
                || !class_id_valid
                || !level_bounds_valid
                || !valid_actor_parameter_curves_operation(operation.get("parameter_curves"))
                || !valid_actor_initial_equipment_operation(operation.get("initial_equipment"))
                || !valid_actor_skill_learnings_operation(operation.get("skill_learnings"))
                || !valid_actor_battler_animation_operation(operation.get("battler_animation_id"))
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || !valid_actor_graphic_operation(operation.get("character_graphic"), 7)
                || !valid_actor_graphic_operation(operation.get("face_graphic"), 8)
                || !keys_valid
            {
                return Err(error(
                    "operation_invalid",
                    "The actor creation operation is malformed or outside its typed ASCII actor-creation contract.",
                ));
            }
            Ok(())
        }
        Some("database.skill.create") => {
            let skill_id = operation
                .get("new_skill_id")
                .and_then(serde_json::Value::as_u64);
            let name = operation.get("name").and_then(serde_json::Value::as_str);
            let encoding = operation
                .get("encoding")
                .and_then(serde_json::Value::as_str);
            let existing_skill_count = operation
                .get("existing_skill_count")
                .and_then(serde_json::Value::as_u64);
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "new_skill_id"
                            | "name"
                            | "description"
                            | "using_message1"
                            | "using_message2"
                            | "failure_message"
                            | "skill_type"
                            | "sp_type"
                            | "sp_percent"
                            | "sp_cost"
                            | "scope"
                            | "switch_id"
                            | "animation_id"
                            | "occasion_field"
                            | "occasion_battle"
                            | "physical_rate"
                            | "magical_rate"
                            | "variance"
                            | "power"
                            | "hit"
                            | "affect_hp"
                            | "affect_sp"
                            | "affect_attack"
                            | "affect_defense"
                            | "affect_spirit"
                            | "affect_agility"
                            | "absorb_damage"
                            | "ignore_defense"
                            | "state_effects"
                            | "attribute_effects"
                            | "battler_animation_id"
                            | "encoding"
                            | "default_profile"
                            | "existing_skill_count"
                            | "preservation_verified"
                    )
                })
            });
            if skill_id.is_none_or(|id| id == 0 || id > u64::from(u32::MAX))
                || name.is_none_or(|value| {
                    value.trim().is_empty()
                        || value.len() > 20
                        || !value.is_ascii()
                        || value.bytes().any(|byte| byte.is_ascii_control())
                })
                || encoding != Some("ascii")
                || operation
                    .get("default_profile")
                    .and_then(serde_json::Value::as_str)
                    != Some("rpgmaker2003-steam-1.1.2.1-skill-v1")
                || existing_skill_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
                || !keys_valid
            {
                return Err(error(
                    "operation_invalid",
                    "The skill creation operation is malformed or outside its typed ASCII skill-creation contract.",
                ));
            }
            Ok(())
        }
        Some("database.item.create") => {
            sgd_maker_project_core::change_set::database::item::parse_item_create_operation_value(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
            let existing_item_count = operation
                .get("existing_item_count")
                .and_then(serde_json::Value::as_u64);
            if operation
                .get("default_profile")
                .and_then(serde_json::Value::as_str)
                != Some(sgd_maker_project_core::change_set::database::item::ITEM_DEFAULT_PROFILE)
                || existing_item_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The item creation operation is malformed or missing preservation metadata.",
                ));
            }
            Ok(())
        }
        Some("database.state.create") => {
            sgd_maker_project_core::change_set::database::state::parse_create_state_operation(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
            let existing_state_count = operation
                .get("existing_state_count")
                .and_then(serde_json::Value::as_u64);
            if operation
                .get("default_profile")
                .and_then(serde_json::Value::as_str)
                != Some(sgd_maker_project_core::lcf_lossless::STATE_DEFAULT_PROFILE)
                || existing_state_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The state creation operation is malformed or missing preservation metadata.",
                ));
            }
            Ok(())
        }
        Some("database.attribute.create") => {
            sgd_maker_project_core::change_set::database::attribute::parse_create_attribute_operation(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
            let existing_attribute_count = operation
                .get("existing_attribute_count")
                .and_then(serde_json::Value::as_u64);
            if operation
                .get("default_profile")
                .and_then(serde_json::Value::as_str)
                != Some(sgd_maker_project_core::lcf_lossless::ATTRIBUTE_DEFAULT_PROFILE)
                || existing_attribute_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The attribute creation operation is malformed or missing preservation metadata.",
                ));
            }
            Ok(())
        }
        Some("database.class.create") => {
            sgd_maker_project_core::change_set::database::class::parse_create_class_operation(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
            let existing_class_count = operation
                .get("existing_class_count")
                .and_then(serde_json::Value::as_u64);
            if operation
                .get("default_profile")
                .and_then(serde_json::Value::as_str)
                != Some(sgd_maker_project_core::lcf_lossless::CLASS_DEFAULT_PROFILE)
                || existing_class_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The class creation operation is malformed or missing preservation metadata.",
                ));
            }
            Ok(())
        }
        Some("database.enemy.create") => {
            sgd_maker_project_core::change_set::database::enemy::parse_create_enemy_operation(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
            let existing_enemy_count = operation
                .get("existing_enemy_count")
                .and_then(serde_json::Value::as_u64);
            if operation
                .get("default_profile")
                .and_then(serde_json::Value::as_str)
                != Some(sgd_maker_project_core::lcf_lossless::ENEMY_DEFAULT_PROFILE)
                || existing_enemy_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The enemy creation operation is malformed or missing preservation metadata.",
                ));
            }
            Ok(())
        }
        Some("database.troop.create") => {
            sgd_maker_project_core::change_set::database::troop::parse_create_troop_operation(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
            let existing_troop_count = operation
                .get("existing_troop_count")
                .and_then(serde_json::Value::as_u64);
            if operation
                .get("default_profile")
                .and_then(serde_json::Value::as_str)
                != Some(sgd_maker_project_core::lcf_lossless::TROOP_DEFAULT_PROFILE)
                || existing_troop_count.is_none()
                || operation
                    .get("preservation_verified")
                    .and_then(serde_json::Value::as_bool)
                    != Some(true)
            {
                return Err(error(
                    "operation_invalid",
                    "The troop creation operation is malformed or missing preservation metadata.",
                ));
            }
            Ok(())
        }
        Some("database.actor_name.replace") => {
            let actor_id = operation
                .get("actor_id")
                .and_then(serde_json::Value::as_u64);
            let expected_name = operation
                .get("expected_name")
                .and_then(serde_json::Value::as_str);
            let name = operation.get("name").and_then(serde_json::Value::as_str);
            let encoding = operation
                .get("encoding")
                .and_then(serde_json::Value::as_str);
            let keys_valid = operation.as_object().is_some_and(|fields| {
                fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "operation"
                            | "actor_id"
                            | "expected_name"
                            | "name"
                            | "encoding"
                            | "encoding_validation"
                            | "encoding_serialization"
                    )
                })
            });
            if actor_id.is_none_or(|id| id == 0)
                || expected_name.is_none_or(|value| !valid_actor_name(value))
                || name.is_none_or(|value| !valid_actor_name(value))
                || encoding != Some("windows-1252")
                || !keys_valid
            {
                return Err(error(
                    "operation_invalid",
                    "The actor name operation is malformed or outside its bounded Windows-1252 contract.",
                ));
            }
            Ok(())
        }
        _ => Err(error(
            "operation_unsupported_for_apply",
            "Only reviewed dialogue replacement, fresh NPC creation, actor name replacement, or blank-default actor creation can be transacted.",
        )),
    }
}

fn valid_actor_name(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= 12
        && value.len() <= 12
        && !value.chars().any(char::is_control)
}

fn valid_actor_creation_text(value: &str, allow_empty: bool) -> bool {
    (allow_empty || !value.is_empty())
        && value.len() <= 12
        && value.is_ascii()
        && value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

fn valid_actor_graphic_operation(graphic: Option<&serde_json::Value>, maximum_index: u64) -> bool {
    let Some(graphic) = graphic else {
        return true;
    };
    let valid_keys = graphic.as_object().is_some_and(|fields| {
        fields
            .keys()
            .all(|key| matches!(key.as_str(), "name" | "index"))
            && fields.len() == 2
    });
    let name = graphic.get("name").and_then(serde_json::Value::as_str);
    let index = graphic.get("index").and_then(serde_json::Value::as_u64);
    valid_keys
        && name.is_some_and(valid_actor_graphic_name)
        && index.is_some_and(|value| value <= maximum_index)
}

pub(super) fn valid_actor_parameter_curves_operation(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    let Ok(curves) = serde_json::from_value::<
        sgd_maker_project_core::lcf_lossless::ActorParameterCurves,
    >(value.clone()) else {
        return false;
    };
    [
        curves.max_hp,
        curves.max_sp,
        curves.attack,
        curves.defense,
        curves.spirit,
        curves.agility,
    ]
    .iter()
    .all(|values| {
        values.len() == sgd_maker_project_core::lcf_lossless::ActorParameterCurves::LEVEL_COUNT
            && values.iter().all(|value| {
                (sgd_maker_project_core::lcf_lossless::ActorParameterCurves::MIN_VALUE
                    ..=sgd_maker_project_core::lcf_lossless::ActorParameterCurves::MAX_VALUE)
                    .contains(value)
            })
    })
}

fn valid_actor_initial_equipment_operation(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    let Ok(equipment) = serde_json::from_value::<
        sgd_maker_project_core::lcf_lossless::ActorInitialEquipment,
    >(value.clone()) else {
        return false;
    };
    let ids = [
        equipment.weapon_id,
        equipment.shield_id,
        equipment.armor_id,
        equipment.helmet_id,
        equipment.accessory_id,
    ];
    ids.into_iter()
        .flatten()
        .all(|id| id > 0 && id <= i16::MAX as u32)
        && ids.into_iter().flatten().count() > 0
}

fn valid_actor_skill_learnings_operation(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    serde_json::from_value::<Vec<sgd_maker_project_core::lcf_lossless::ActorSkillLearning>>(
        value.clone(),
    )
    .is_ok_and(|learnings| {
        sgd_maker_project_core::lcf_lossless::ActorSkillLearning::validate_all(&learnings).is_ok()
    })
}

fn valid_actor_battler_animation_operation(value: Option<&serde_json::Value>) -> bool {
    value.is_none_or(|value| {
        value
            .as_u64()
            .is_some_and(|id| (1..=i32::MAX as u64).contains(&id))
    })
}

fn valid_actor_graphic_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 255
        && value.is_ascii()
        && value
            .bytes()
            .all(|byte| !byte.is_ascii_control() && !matches!(byte, b'/' | b'\\'))
}

pub(super) fn validate_operation_source_binding(
    source_file: &str,
    operation: &serde_json::Value,
) -> Result<(), StagingError> {
    let expected = match operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
    {
        Some("event.message_line.replace" | "event.npc.create") => operation
            .get("map_id")
            .and_then(serde_json::Value::as_u64)
            .map(|map_id| format!("Map{map_id:04}.lmu")),
        Some(
            "database.animation.cell.scalar.replace"
            | "database.animation.timing.scalar.replace"
            | "database.animation.frame.sequence.replace"
            | "database.enemy.battler_hue.replace"
            | "database.battler_animation.speed.replace"
            | "database.actor.battler_graphic.replace"
            | "database.actor.battler_animation.replace"
            | "database.item.weapon_animation.replace"
            | "database.battler_animation.pose.graphic.replace"
            | "database.actor_name.replace"
            | "database.actor.create"
            | "database.skill.create"
            | "database.item.create"
            | "database.state.create"
            | "database.attribute.create"
            | "database.class.create"
            | "database.enemy.create"
            | "database.troop.create",
        ) => Some("RPG_RT.ldb".to_owned()),
        _ => None,
    };
    if expected.as_deref() != Some(source_file) {
        return Err(error(
            "source_operation_mismatch",
            "The transaction operation does not target its explicitly permitted source file.",
        ));
    }
    Ok(())
}

pub(super) fn validate_planned_operation_bytes(
    source_file: &str,
    operation: &serde_json::Value,
    before_bytes: &[u8],
    after_bytes: &[u8],
) -> Result<(), StagingError> {
    validate_operation_source_binding(source_file, operation)?;
    let operation_name = operation
        .get("operation")
        .and_then(serde_json::Value::as_str);
    if matches!(
        operation_name,
        Some("database.animation.cell.scalar.replace" | "database.animation.timing.scalar.replace")
    ) {
        let is_cell = operation_name == Some("database.animation.cell.scalar.replace");
        let id = |name: &str| {
            operation
                .get(name)
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .filter(|value| *value > 0)
                .ok_or_else(|| error("operation_invalid", "An animation cell ID is invalid."))
        };
        let animation_id = id("animation_id")?;
        let value = |name: &str| {
            operation
                .get(name)
                .and_then(serde_json::Value::as_i64)
                .and_then(|value| i32::try_from(value).ok())
                .ok_or_else(|| error("operation_invalid", "An animation scalar value is invalid."))
        };
        let expected_value = value("expected_value")?;
        let replacement_value = value("replacement_value")?;
        let recomputed = if is_cell {
            let frame_id = id("frame_id")?;
            let cell_id = id("cell_id")?;
            let field = serde_json::from_value::<
                sgd_maker_project_core::lcf_lossless::AnimationCellScalar,
            >(operation["field"].clone())
            .map_err(|_| error("operation_invalid", "The animation cell field is invalid."))?;
            sgd_maker_project_core::lcf_lossless::replace_animation_cell_scalar(
                before_bytes,
                animation_id,
                frame_id,
                cell_id,
                field,
                expected_value,
                replacement_value,
            )
        } else {
            let timing_id = id("timing_id")?;
            let field = serde_json::from_value::<
                sgd_maker_project_core::lcf_lossless::AnimationTimingScalar,
            >(operation["field"].clone())
            .map_err(|_| error("operation_invalid", "The animation timing field is invalid."))?;
            sgd_maker_project_core::lcf_lossless::replace_animation_timing_scalar(
                before_bytes,
                animation_id,
                timing_id,
                field,
                expected_value,
                replacement_value,
            )
        }
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The staged animation scalar could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed animation scalar operation recomputed from the original bytes.",
            ));
        }
    }
    if operation_name == Some("database.animation.frame.sequence.replace") {
        let animation_id = operation
            .get("animation_id")
            .and_then(serde_json::Value::as_u64)
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| *id > 0)
            .ok_or_else(|| error("operation_invalid", "The animation ID is invalid."))?;
        let frame_ids = |name: &str| {
            operation
                .get(name)
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| error("operation_invalid", "A frame sequence is invalid."))?
                .iter()
                .map(|value| {
                    value
                        .as_u64()
                        .and_then(|id| u32::try_from(id).ok())
                        .filter(|id| *id > 0)
                        .ok_or_else(|| error("operation_invalid", "A frame ID is invalid."))
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let expected_frame_ids = frame_ids("expected_frame_ids")?;
        let replacement_frame_ids = frame_ids("replacement_frame_ids")?;
        let recomputed = sgd_maker_project_core::lcf_lossless::replace_animation_frame_sequence(
            before_bytes,
            animation_id,
            &expected_frame_ids,
            &replacement_frame_ids,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The staged animation sequence could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed animation sequence operation recomputed from the original bytes.",
            ));
        }
    }
    if operation_name == Some("database.enemy.battler_hue.replace") {
        let enemy_id = operation["enemy_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| error("operation_invalid", "The enemy ID is invalid."))?;
        let hue = |name: &str| {
            operation[name]
                .as_u64()
                .and_then(|value| u16::try_from(value).ok())
                .filter(|value| *value <= 360)
                .ok_or_else(|| error("operation_invalid", "An enemy hue value is invalid."))
        };
        let expected_hue = hue("expected_hue")?;
        let replacement_hue = hue("replacement_hue")?;
        let recomputed = sgd_maker_project_core::lcf_lossless::replace_enemy_battler_hue(
            before_bytes,
            enemy_id,
            expected_hue,
            replacement_hue,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The staged enemy battler hue could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed enemy battler hue operation recomputed from the original bytes.",
            ));
        }
    }
    if operation_name == Some("database.battler_animation.speed.replace") {
        let battler_animation_id = operation["battler_animation_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| error("operation_invalid", "The battler animation ID is invalid."))?;
        let speed = |name: &str| {
            operation[name]
                .as_i64()
                .and_then(|value| i32::try_from(value).ok())
                .filter(|value| matches!(value, 8 | 14 | 20))
                .ok_or_else(|| error("operation_invalid", "A battler animation speed is invalid."))
        };
        let expected_speed = speed("expected_speed")?;
        let replacement_speed = speed("replacement_speed")?;
        let recomputed =
            sgd_maker_project_core::lcf_lossless::replace_battler_animation_speed(
                before_bytes,
                battler_animation_id,
                expected_speed,
                replacement_speed,
            )
            .map_err(|_| {
                error(
                    "planned_operation_readback_failed",
                    "The staged battler animation speed could not be independently recomputed from the original LDB.",
                )
            })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed battler animation speed operation recomputed from the original bytes.",
            ));
        }
    }
    if operation_name == Some("database.actor.battler_graphic.replace") {
        let actor_id = operation["actor_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| error("operation_invalid", "The actor ID is invalid."))?;
        let graphic = |name: &str| -> Result<(String, u8), StagingError> {
            let value = &operation[name];
            let filename = value
                .get("name")
                .and_then(serde_json::Value::as_str)
                .filter(|filename| {
                    !filename.is_empty()
                        && filename.len() <= 255
                        && filename.is_ascii()
                        && !filename
                            .bytes()
                            .any(|byte| byte.is_ascii_control() || matches!(byte, b'/' | b'\\'))
                })
                .ok_or_else(|| {
                    error(
                        "operation_invalid",
                        "The actor graphic filename is invalid.",
                    )
                })?;
            let index = value
                .get("index")
                .and_then(serde_json::Value::as_u64)
                .and_then(|index| u8::try_from(index).ok())
                .filter(|index| *index <= 7)
                .ok_or_else(|| error("operation_invalid", "The actor graphic index is invalid."))?;
            Ok((filename.to_owned(), index))
        };
        let (expected_name, expected_index) = graphic("expected_character_graphic")?;
        let (replacement_name, replacement_index) = graphic("replacement_character_graphic")?;
        let recomputed = sgd_maker_project_core::lcf_lossless::replace_actor_battler_graphic(
            before_bytes,
            actor_id,
            &expected_name,
            expected_index,
            &replacement_name,
            replacement_index,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                    "The staged actor map character graphic could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed actor map character graphic operation recomputed from the original bytes.",
            ));
        }
    }
    if operation_name == Some("database.actor.battler_animation.replace") {
        let actor_id = operation["actor_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| error("operation_invalid", "The actor ID is invalid."))?;
        let expected_battler_animation_id = operation["expected_battler_animation_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| {
                error(
                    "operation_invalid",
                    "The expected battler-animation ID is invalid.",
                )
            })?;
        let replacement_battler_animation_id = operation["replacement_battler_animation_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| {
                error(
                    "operation_invalid",
                    "The replacement battler-animation ID is invalid.",
                )
            })?;
        let recomputed = sgd_maker_project_core::lcf_lossless::replace_actor_battler_animation(
            before_bytes,
            actor_id,
            expected_battler_animation_id,
            replacement_battler_animation_id,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The actor battler-animation reference could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed actor battler-animation operation recomputed from the original bytes.",
            ));
        }
    }
    if operation_name == Some("database.item.weapon_animation.replace") {
        let item_id = operation["item_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| error("operation_invalid", "The weapon item ID is invalid."))?;
        let animation_id = |name: &str| {
            operation[name]
                .as_i64()
                .and_then(|value| i32::try_from(value).ok())
                .filter(|value| (1..=32).contains(value))
                .ok_or_else(|| error("operation_invalid", "A weapon animation ID is invalid."))
        };
        let expected_weapon_animation_id = animation_id("expected_weapon_animation_id")?;
        let replacement_weapon_animation_id = animation_id("replacement_weapon_animation_id")?;
        let recomputed =
            sgd_maker_project_core::lcf_lossless::replace_item_weapon_animation_id(
                before_bytes,
                item_id,
                expected_weapon_animation_id,
                replacement_weapon_animation_id,
            )
            .map_err(|_| {
                error(
                    "planned_operation_readback_failed",
                    "The staged weapon item animation could not be independently recomputed from the original LDB.",
                )
            })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed weapon item animation operation recomputed from the original bytes.",
            ));
        }
    }
    if operation_name == Some("database.battler_animation.pose.graphic.replace") {
        let battler_animation_id = operation["battler_animation_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| error("operation_invalid", "The battler animation ID is invalid."))?;
        let pose_id = operation["pose_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=5000).contains(id))
            .ok_or_else(|| error("operation_invalid", "The battler pose ID is invalid."))?;
        let graphic = |name: &str| -> Result<(String, u8), StagingError> {
            let value = &operation[name];
            let filename = value
                .get("name")
                .and_then(serde_json::Value::as_str)
                .filter(|filename| {
                    !filename.is_empty()
                        && filename.len() <= 255
                        && filename.is_ascii()
                        && !filename
                            .bytes()
                            .any(|byte| byte.is_ascii_control() || matches!(byte, b'/' | b'\\'))
                })
                .ok_or_else(|| {
                    error(
                        "operation_invalid",
                        "The battler pose graphic filename is invalid.",
                    )
                })?;
            let index = value
                .get("index")
                .and_then(serde_json::Value::as_u64)
                .and_then(|index| u8::try_from(index).ok())
                .filter(|index| *index <= 7)
                .ok_or_else(|| {
                    error(
                        "operation_invalid",
                        "The battler pose graphic index is invalid.",
                    )
                })?;
            Ok((filename.to_owned(), index))
        };
        let (expected_name, expected_index) = graphic("expected_battler_graphic")?;
        let (replacement_name, replacement_index) = graphic("replacement_battler_graphic")?;
        let recomputed = sgd_maker_project_core::lcf_lossless::replace_battler_animation_pose_graphic(
            before_bytes,
            battler_animation_id,
            pose_id,
            &expected_name,
            expected_index,
            &replacement_name,
            replacement_index,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The staged battler pose graphic could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed battler pose operation recomputed from the original bytes.",
            ));
        }
    }
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.actor_name.replace")
    {
        let actor_id = operation["actor_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(|| error("operation_invalid", "The actor ID is invalid."))?;
        let expected_name = operation["expected_name"]
            .as_str()
            .ok_or_else(|| error("operation_invalid", "The expected actor name is invalid."))?;
        let name = operation["name"].as_str().ok_or_else(|| {
            error(
                "operation_invalid",
                "The replacement actor name is invalid.",
            )
        })?;
        let recomputed = sgd_maker_project_core::lcf_lossless::replace_actor_name_windows_1252(
            before_bytes,
            actor_id,
            expected_name,
            name,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The staged actor name bytes could not be independently recomputed from the original LDB.",
            )
        })?;
        if recomputed != after_bytes {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the typed actor name operation recomputed from the original bytes.",
            ));
        }
    }
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.actor.create")
    {
        let actor_id = operation["new_actor_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(|| error("operation_invalid", "The new actor ID is invalid."))?;
        let name = operation["name"]
            .as_str()
            .ok_or_else(|| error("operation_invalid", "The new actor name is invalid."))?;
        let title = operation["title"]
            .as_str()
            .ok_or_else(|| error("operation_invalid", "The new actor title is invalid."))?;
        let parse_graphic = |field: &str, maximum_index: u64| {
            operation
                .get(field)
                .map(|graphic| {
                    let name = graphic
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .ok_or_else(|| {
                            error("operation_invalid", "The actor graphic name is invalid.")
                        })?;
                    let index = graphic
                        .get("index")
                        .and_then(serde_json::Value::as_u64)
                        .filter(|index| *index <= maximum_index && *index <= u64::from(u8::MAX))
                        .ok_or_else(|| {
                            error("operation_invalid", "The actor graphic index is invalid.")
                        })?;
                    Ok::<_, StagingError>(
                        sgd_maker_project_core::lcf_lossless::DatabaseActorGraphic {
                            name,
                            index: u8::try_from(index).map_err(|_| {
                                error("operation_invalid", "The actor graphic index is invalid.")
                            })?,
                        },
                    )
                })
                .transpose()
        };
        let character_graphic = parse_graphic("character_graphic", 7)?;
        let face_graphic = parse_graphic("face_graphic", 8)?;
        let class_id = operation
            .get("class_id")
            .map(|value| {
                value
                    .as_u64()
                    .filter(|id| *id > 0 && *id <= u64::from(u32::MAX))
                    .and_then(|id| u32::try_from(id).ok())
                    .ok_or_else(|| error("operation_invalid", "The actor class ID is invalid."))
            })
            .transpose()?;
        let initial_level = operation
            .get("initial_level")
            .map(|value| {
                value
                    .as_u64()
                    .filter(|level| (1..=99).contains(level))
                    .and_then(|level| u8::try_from(level).ok())
                    .ok_or_else(|| {
                        error("operation_invalid", "The actor initial level is invalid.")
                    })
            })
            .transpose()?;
        let final_level = operation
            .get("final_level")
            .map(|value| {
                value
                    .as_u64()
                    .filter(|level| (1..=99).contains(level))
                    .and_then(|level| u8::try_from(level).ok())
                    .ok_or_else(|| error("operation_invalid", "The actor final level is invalid."))
            })
            .transpose()?;
        let parameter_curves = operation
            .get("parameter_curves")
            .map(|value| {
                serde_json::from_value::<
                    sgd_maker_project_core::lcf_lossless::ActorParameterCurves,
                >(value.clone())
                .map_err(|_| error("operation_invalid", "The actor parameter curves are invalid."))
            })
            .transpose()?;
        let initial_equipment = operation
            .get("initial_equipment")
            .map(|value| {
                serde_json::from_value::<
                    sgd_maker_project_core::lcf_lossless::ActorInitialEquipment,
                >(value.clone())
                .map_err(|_| {
                    error("operation_invalid", "The actor initial equipment is invalid.")
                })
            })
            .transpose()?;
        let skill_learnings = operation
            .get("skill_learnings")
            .map(|value| {
                serde_json::from_value::<
                    Vec<sgd_maker_project_core::lcf_lossless::ActorSkillLearning>,
                >(value.clone())
                .map_err(|_| {
                    error(
                        "operation_invalid",
                        "The actor skill learnings are invalid.",
                    )
                })
            })
            .transpose()?;
        let battler_animation_id = operation
            .get("battler_animation_id")
            .and_then(serde_json::Value::as_u64)
            .and_then(|id| u32::try_from(id).ok());
        let recomputed = sgd_maker_project_core::lcf_lossless::append_database_actor(
            before_bytes,
            &sgd_maker_project_core::lcf_lossless::NewDatabaseActor {
                id: actor_id,
                name,
                title,
                class_id,
                initial_level,
                final_level,
                parameter_curves: parameter_curves.as_ref(),
                initial_equipment: initial_equipment.as_ref(),
                skill_learnings: skill_learnings.as_deref(),
                battler_animation_id,
                character_graphic,
                face_graphic,
            },
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The actor creation bytes could not be independently recomputed from the original LDB.",
            )
        })?;
        let actor_count = sgd_maker_project_core::lcf_lossless::database_actor_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing actor count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_actor_count"].as_u64() != Some(u64::from(actor_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the blank actor operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    }
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.skill.create")
    {
        let skill =
            sgd_maker_project_core::change_set::database::skill::parse_skill_create_operation_value(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let recomputed =
            sgd_maker_project_core::lcf_lossless::append_database_skill(before_bytes, &skill)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The skill creation bytes could not be independently recomputed from the original LDB.",
                    )
                })?;
        let skill_count = sgd_maker_project_core::lcf_lossless::database_skill_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing skill count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_skill_count"].as_u64() != Some(u64::from(skill_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the skill creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    }
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.item.create")
    {
        let op =
            sgd_maker_project_core::change_set::database::item::parse_item_create_operation_value(
                operation,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let name_bytes =
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                &op.name,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let description_bytes =
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                &op.description,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let new_item = sgd_maker_project_core::change_set::database::item::build_new_database_item(
            &op,
            &name_bytes,
            &description_bytes,
        );
        let recomputed =
            sgd_maker_project_core::lcf_lossless::append_database_item(before_bytes, &new_item)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The item creation bytes could not be independently recomputed from the original LDB.",
                    )
                })?;
        let item_count = sgd_maker_project_core::lcf_lossless::database_item_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing item count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_item_count"].as_u64() != Some(u64::from(item_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the item creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    }
    if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.state.create")
    {
        let op = sgd_maker_project_core::change_set::database::state::parse_create_state_operation(
            operation,
        )
        .map_err(|err| StagingError {
            code: err.code,
            message: err.message,
        })?;
        let encode_field = |val: &str| {
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                val,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })
        };
        let name_bytes = encode_field(&op.name)?;
        let msg_actor = encode_field(&op.message_actor)?;
        let msg_enemy = encode_field(&op.message_enemy)?;
        let msg_already = encode_field(&op.message_already)?;
        let msg_affected = encode_field(&op.message_affected)?;
        let msg_recovery = encode_field(&op.message_recovery)?;
        let new_state =
            sgd_maker_project_core::change_set::database::state::build_new_database_state(
                &op,
                &name_bytes,
                &msg_actor,
                &msg_enemy,
                &msg_already,
                &msg_affected,
                &msg_recovery,
            );
        let recomputed =
            sgd_maker_project_core::lcf_lossless::append_database_state(before_bytes, &new_state)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The state creation bytes could not be independently recomputed from the original LDB.",
                    )
                })?;
        let state_count = sgd_maker_project_core::lcf_lossless::database_state_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing state count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_state_count"].as_u64() != Some(u64::from(state_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the state creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    } else if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.attribute.create")
    {
        let op = sgd_maker_project_core::change_set::database::attribute::parse_create_attribute_operation(
            operation,
        )
        .map_err(|err| StagingError {
            code: err.code,
            message: err.message,
        })?;
        let name_bytes =
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                &op.name,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let new_attr =
            sgd_maker_project_core::change_set::database::attribute::build_new_database_attribute(
                &op,
                &name_bytes,
            );
        let recomputed = sgd_maker_project_core::lcf_lossless::append_database_attribute(
            before_bytes,
            &new_attr,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The attribute creation bytes could not be independently recomputed from the original LDB.",
            )
        })?;
        let attr_count =
            sgd_maker_project_core::lcf_lossless::database_attribute_record_count(before_bytes)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The existing attribute count could not be independently read from the original LDB.",
                    )
                })?;
        if operation["existing_attribute_count"].as_u64() != Some(u64::from(attr_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the attribute creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    } else if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.class.create")
    {
        let op = sgd_maker_project_core::change_set::database::class::parse_create_class_operation(
            operation,
        )
        .map_err(|err| StagingError {
            code: err.code,
            message: err.message,
        })?;
        let name_bytes =
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                &op.name,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let new_class =
            sgd_maker_project_core::change_set::database::class::build_new_database_class(
                &op,
                &name_bytes,
            );
        let recomputed =
            sgd_maker_project_core::lcf_lossless::append_database_class(before_bytes, &new_class)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The class creation bytes could not be independently recomputed from the original LDB.",
                    )
                })?;
        let class_count = sgd_maker_project_core::lcf_lossless::database_class_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing class count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_class_count"].as_u64() != Some(u64::from(class_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the class creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    } else if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.enemy.create")
    {
        let op = sgd_maker_project_core::change_set::database::enemy::parse_create_enemy_operation(
            operation,
        )
        .map_err(|err| StagingError {
            code: err.code,
            message: err.message,
        })?;
        let name_bytes =
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                &op.name,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let battler_name_bytes =
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                &op.battler_name,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let mut actions_buf = Vec::new();
        let new_enemy =
            sgd_maker_project_core::change_set::database::enemy::build_new_database_enemy(
                &op,
                &name_bytes,
                &battler_name_bytes,
                &mut actions_buf,
            );
        let recomputed =
            sgd_maker_project_core::lcf_lossless::append_database_enemy(before_bytes, &new_enemy)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The enemy creation bytes could not be independently recomputed from the original LDB.",
                    )
                })?;
        let enemy_count = sgd_maker_project_core::lcf_lossless::database_enemy_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing enemy count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_enemy_count"].as_u64() != Some(u64::from(enemy_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the enemy creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    } else if operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.troop.create")
    {
        let op = sgd_maker_project_core::change_set::database::troop::parse_create_troop_operation(
            operation,
        )
        .map_err(|err| StagingError {
            code: err.code,
            message: err.message,
        })?;
        let name_bytes =
            sgd_maker_project_core::change_set::database::item::encode_item_text_bytes(
                &op.name,
                &op.encoding,
                Some(&op.encoding),
                "editor_runtime_evidence",
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let mut members_buf = Vec::new();
        let mut pages_buf = Vec::new();
        let new_troop =
            sgd_maker_project_core::change_set::database::troop::build_new_database_troop(
                &op,
                &name_bytes,
                Some(&op.encoding),
                "editor_runtime_evidence",
                &mut members_buf,
                &mut pages_buf,
            )
            .map_err(|err| StagingError {
                code: err.code,
                message: err.message,
            })?;
        let recomputed =
            sgd_maker_project_core::lcf_lossless::append_database_troop(before_bytes, &new_troop)
                .map_err(|_| {
                    error(
                        "planned_operation_readback_failed",
                        "The troop creation bytes could not be independently recomputed from the original LDB.",
                    )
                })?;
        let troop_count = sgd_maker_project_core::lcf_lossless::database_troop_record_count(
            before_bytes,
        )
        .map_err(|_| {
            error(
                "planned_operation_readback_failed",
                "The existing troop count could not be independently read from the original LDB.",
            )
        })?;
        if operation["existing_troop_count"].as_u64() != Some(u64::from(troop_count))
            || recomputed != after_bytes
        {
            return Err(error(
                "planned_operation_mismatch",
                "The staged LDB differs from the troop creation operation recomputed from the original bytes or reports an incorrect preservation count.",
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_encoding_serialization_proof(
    operation: &serde_json::Value,
) -> Result<(), StagingError> {
    let is_actor_name_operation = operation
        .get("operation")
        .and_then(serde_json::Value::as_str)
        == Some("database.actor_name.replace");
    let validation = operation
        .get("encoding_validation")
        .and_then(serde_json::Value::as_str);
    let Some(proof) = operation.get("encoding_serialization") else {
        if is_actor_name_operation {
            return Err(error(
                "encoding_serialization_proof_missing",
                "An actor name transaction requires revision-bound editor/runtime encoding evidence.",
            ));
        }
        if matches!(
            validation,
            Some("editor_runtime_evidence_matched" | "editor_runtime_evidence_continuity_verified")
        ) {
            return Err(error(
                "encoding_serialization_proof_missing",
                "An editor/runtime encoding validation must be bound to the staged serialization.",
            ));
        }
        return Ok(());
    };
    let requested = proof
        .get("requested_encoding")
        .and_then(serde_json::Value::as_str);
    let contract_version = proof
        .get("contract_version")
        .and_then(serde_json::Value::as_str);
    let effective = proof
        .get("effective_encoding")
        .and_then(serde_json::Value::as_str);
    let source = proof.get("source").and_then(serde_json::Value::as_str);
    let proof_validation = proof.get("validation").and_then(serde_json::Value::as_str);
    let evidence_sha256 = proof
        .get("evidence_sha256")
        .and_then(serde_json::Value::as_str);
    let operation_encoding = operation
        .get("encoding")
        .and_then(serde_json::Value::as_str);
    if contract_version != Some("1.0")
        || requested.is_none()
        || requested != operation_encoding
        || proof_validation != validation
        || source.is_none()
        || (is_actor_name_operation && requested != Some("windows-1252"))
    {
        return Err(error(
            "encoding_serialization_proof_invalid",
            "The encoding proof does not match the reviewed operation and validation result.",
        ));
    }
    let valid = match source {
        Some("editor_runtime_evidence") => {
            evidence_sha256.is_some_and(|value| {
                value.strip_prefix("sha256:").is_some_and(|digest| {
                    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            }) && effective == requested
                && validation == Some("editor_runtime_evidence_matched")
        }
        Some("editor_runtime_evidence_continuity") => {
            evidence_sha256.is_some_and(|value| {
                value.strip_prefix("sha256:").is_some_and(|digest| {
                    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            }) && effective == requested
                && validation == Some("editor_runtime_evidence_continuity_verified")
        }
        Some("rpg_rt_ini") => {
            evidence_sha256.is_none()
                && effective == requested
                && validation == Some("rpg_rt_ini_declared_and_matched")
        }
        Some("unverified") => {
            evidence_sha256.is_none()
                && effective.is_none()
                && validation == Some("ascii_safe_encoding_unverified")
        }
        _ => false,
    };
    let actor_evidence_source_valid = !is_actor_name_operation
        || matches!(
            source,
            Some("editor_runtime_evidence" | "editor_runtime_evidence_continuity")
        );
    if !valid || !actor_evidence_source_valid {
        return Err(error(
            "encoding_serialization_proof_invalid",
            "The encoding source, profile hash, effective encoding and validation marker are inconsistent.",
        ));
    }
    Ok(())
}
