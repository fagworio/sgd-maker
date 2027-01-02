use super::proposal::proposal_contract_schema;
use super::proposal::validate_proposal;
use crate::*;
use crate::{
    ApplyArgs, ApprovalArgs, ChangeSetPreviewArgs, MAX_CHANGESET_BYTES, MAX_STAGING_REPORT_ITEMS,
    RecoveryArgs, TransactionArgs, cancelled_tool_result, core_error_result, error_result,
    error_result_with_data, parse, success_result,
};
use rmcp::model::{CallToolResult, JsonObject};
use serde_json::{Value, json};
use sgd_maker_project_core::ProjectSession;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

pub(crate) fn transaction_args_schema(qa_automatic: bool) -> Arc<JsonObject> {
    let authorization_field = if qa_automatic {
        "authorization_sha256"
    } else {
        "approval_sha256"
    };
    let authorization_description = if qa_automatic {
        "Hash do registro de autorização QA_AUTOMATIC; não representa aprovação humana."
    } else {
        "Hash do recibo de aprovação humana."
    };
    let mut schema = json!({
        "type": "object",
        "properties": {
            "transaction_id": {
                "type": "string",
                "description": "ID da transação staged e aprovada."
            },
            "confirmation_context": confirmation_context_schema(),
            "current_project_revision": {
                "type": "string",
                "description": "Revisão completa observada para o undo, vinculada ao journal da aplicação."
            }
        },
        "required": [
            "transaction_id",
            "confirmation_context",
            "current_project_revision"
        ],
        "additionalProperties": false
    });
    let object = schema
        .as_object_mut()
        .expect("transaction schema is an object");
    object
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .expect("transaction properties are an object")
        .insert(
            authorization_field.to_owned(),
            json!({"type":"string","description":authorization_description}),
        );
    object
        .get_mut("required")
        .and_then(Value::as_array_mut)
        .expect("transaction required fields are an array")
        .push(json!(authorization_field));
    Arc::new(schema.as_object().unwrap().clone())
}

pub(crate) fn recovery_args_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "confirmation_context": confirmation_context_schema()
            },
            "required": ["confirmation_context"],
            "additionalProperties": false
        })
        .as_object()
        .expect("recovery arguments are an object schema")
        .clone(),
    )
}

pub(crate) fn confirmation_context_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "connection_name": { "type": "string", "description": "Nome da conexão MCP configurado com --connection-name." },
            "canonical_project_root": { "type": "string", "description": "Raiz canônica autorizada pelo startup do servidor." },
            "project_name": { "type": "string", "description": "Título do projeto lido do Project Core nesta revisão." },
            "transaction_id": { "type": "string" },
            "project_id": { "type": "string" },
            "project_revision": { "type": "string" },
            "proposal_sha256": { "type": "string" },
            "operation": { "type": "object" },
            "source_file": { "type": "string" },
            "before_sha256": { "type": "string" },
            "after_sha256": { "type": "string" }
        },
        "required": [
            "connection_name", "canonical_project_root", "project_name", "transaction_id", "project_id",
            "project_revision", "proposal_sha256", "operation", "source_file",
            "before_sha256", "after_sha256"
        ],
        "additionalProperties": false
    })
}

pub(crate) fn approval_args_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "transaction_id": { "type": "string", "description": "ID do bundle staged revisado." },
                "confirmation_context": confirmation_context_schema(),
                "proposal": proposal_contract_schema(),
                "change_set": change_set_contract_schema(),
            },
            "required": ["transaction_id", "confirmation_context", "proposal", "change_set"],
            "additionalProperties": false
        })
        .as_object()
        .expect("approval arguments are an object schema")
        .clone(),
    )
}

pub(crate) fn apply_args_schema(qa_automatic: bool) -> Arc<JsonObject> {
    let authorization_field = if qa_automatic {
        "authorization_sha256"
    } else {
        "approval_sha256"
    };
    let authorization_description = if qa_automatic {
        "Hash do registro de autorização QA_AUTOMATIC; não representa aprovação humana."
    } else {
        "Hash do recibo de aprovação humana."
    };
    let mut schema = json!({
        "type": "object",
        "properties": {
            "transaction_id": { "type": "string", "description": "ID da transação staged." },
            "confirmation_context": confirmation_context_schema(),
            "proposal": proposal_contract_schema(),
            "change_set": change_set_contract_schema(),
        },
        "required": ["transaction_id", "confirmation_context", "proposal", "change_set"],
        "additionalProperties": false
    });
    let object = schema.as_object_mut().expect("apply schema is an object");
    object
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .expect("apply properties are an object")
        .insert(
            authorization_field.to_owned(),
            json!({"type":"string","description":authorization_description}),
        );
    object
        .get_mut("required")
        .and_then(Value::as_array_mut)
        .expect("apply required fields are an array")
        .push(json!(authorization_field));
    Arc::new(schema.as_object().unwrap().clone())
}

pub(crate) fn change_set_preview_args_schema() -> Arc<JsonObject> {
    Arc::new(
        json!({
            "type": "object",
            "properties": {
                "proposal": proposal_contract_schema(),
                "change_set": change_set_contract_schema(),
            },
            "required": ["proposal", "change_set"],
            "additionalProperties": false
        })
        .as_object()
        .expect("ChangeSet preview arguments are an object schema")
        .clone(),
    )
}

pub(crate) fn change_set_contract_schema() -> &'static Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../plugins/sgd-maker-ai-studio/schemas/changeset-v1.schema.json"
        ))
        .expect("the canonical ChangeSet schema must be valid JSON")
    })
}

pub(crate) fn change_set_validator() -> &'static jsonschema::Validator {
    static VALIDATOR: OnceLock<jsonschema::Validator> = OnceLock::new();
    VALIDATOR.get_or_init(|| {
        jsonschema::draft202012::new(change_set_contract_schema())
            .expect("the canonical ChangeSet schema must be valid Draft 2020-12")
    })
}

pub(crate) fn preview_change_set(
    project: &ProjectSession,
    args: ChangeSetPreviewArgs,
) -> CallToolResult {
    let encoded_change_set = match validate_change_set_request(project, &args) {
        Ok(encoded) => encoded,
        Err(result) => return result,
    };
    match project.change_set_preview(&args.proposal, &encoded_change_set) {
        Ok(value) => success_result(value),
        Err(error) => core_error_result(error),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn stage_change_set(
    project: &ProjectSession,
    project_root: &Path,
    staging_root: &Path,
    write_root: Option<&Path>,
    connection_name: Option<&str>,
    arguments: Value,
    cancellation: &AtomicBool,
    qa_automatic: bool,
) -> CallToolResult {
    if cancellation.load(Ordering::Acquire) {
        return cancelled_tool_result();
    }
    let args = match parse::<ChangeSetPreviewArgs>(arguments) {
        Ok(args) => args,
        Err(message) => return error_result("invalid_arguments", &message),
    };
    let encoded_change_set = match validate_change_set_request(project, &args) {
        Ok(encoded) => encoded,
        Err(result) => return result,
    };
    let preview = match project.change_set_plan(&args.proposal, &encoded_change_set) {
        Ok(preview) => preview,
        Err(error) => return core_error_result(error),
    };
    if !operation_supported_for_staging(&preview.operation) {
        return error_result(
            "operation_unsupported_for_staging",
            "O staging aceita substituição de diálogo, criação tipada de NPC, alteração tipada de nome de ator e criação tipada de ator; operações LDB exigem --write-root na mesma cópia QA descartável marcada, e outras operações permanecem indisponíveis.",
        );
    }
    if operation_requires_disposable_write_root(&preview.operation) {
        let Some(write_root) = write_root else {
            return error_result(
                "qa_disposable_write_root_required",
                "O staging de RPG_RT.ldb exige --write-root apontando para a mesma cópia QA descartável marcada; a edição de banco não é habilitada em conexões de projeto comum.",
            );
        };
        if let Err(message) = canonical_disposable_write_root(project_root, write_root) {
            return error_result("write_root_invalid", &message);
        }
    }
    let receipt = match sgd_maker_transaction_store::stage_preview_cancellable(
        project_root,
        staging_root,
        &preview,
        cancellation,
    ) {
        Ok(receipt) => receipt,
        Err(error) => return error_result(error.code, error.message),
    };
    let verified = match sgd_maker_transaction_store::verify_staged_preview(
        project_root,
        staging_root,
        &receipt,
    ) {
        Ok(verified) => verified,
        Err(error) => {
            return error_result_with_data(
                "staging_readback_failed",
                "O bundle foi criado, mas a verificação imediata falhou; nenhuma alteração foi aplicada ao projeto.",
                json!({
                    "transaction_id": receipt.transaction_id,
                    "state": receipt.state,
                    "verification_error": error.code,
                    "write_applied": false,
                    "project_source_modified": false,
                }),
            );
        }
    };
    let confirmation_context = match connection_name
        .map(|name| approval_review(project, &verified, project_root, name))
        .transpose()
    {
        Ok(context) => context,
        Err(error) => return error,
    };
    success_result(json!({
        "contract_version": "1.0",
        "project_id": verified.project_id,
        "project_revision": verified.project_revision,
        "snapshot_consistent": true,
        "data": {
            "transaction_id": verified.transaction_id,
            "state": verified.state,
            "staging_status": "verified",
            "source_file": verified.source_file,
            "operation": verified.operation,
            "proposal_sha256": verified.proposal_sha256,
            "before_sha256": verified.before_sha256,
            "after_sha256": verified.after_sha256,
            "confirmation_context": confirmation_context,
            "staging_verified": true,
            "write_applied": false,
            "project_source_modified": false,
            "passability_verified": false,
            "authorization_mode": if qa_automatic { "qa_automatic" } else { "human_approval" },
            "human_approval_required": !qa_automatic,
            "human_approval_recorded": false,
            "apply_available": false,
            "undo_available": false,
        }
    }))
}

pub(crate) fn operation_supported_for_staging(operation: &Value) -> bool {
    matches!(
        operation.get("operation").and_then(Value::as_str),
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
                | "event.message_line.replace"
                | "event.npc.create"
                | "database.actor_name.replace"
                | "database.actor.create"
                | "database.skill.create"
                | "database.item.create"
                | "database.state.create"
                | "database.attribute.create"
                | "database.class.create"
                | "database.enemy.create"
                | "database.troop.create"
        )
    )
}

pub(crate) fn operation_requires_disposable_write_root(operation: &Value) -> bool {
    matches!(
        operation.get("operation").and_then(Value::as_str),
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
                | "database.troop.create"
        )
    )
}

pub(crate) fn operation_allows_qa_automatic_approval(operation: &Value) -> bool {
    matches!(
        operation.get("operation").and_then(Value::as_str),
        Some(
            "event.message_line.replace"
                | "event.npc.create"
                | "database.actor_name.replace"
                | "database.actor.create"
                | "database.skill.create"
                | "database.item.create"
                | "database.state.create"
                | "database.attribute.create"
                | "database.class.create"
                | "database.enemy.create"
                | "database.troop.create"
                | "database.actor.battler_animation.replace"
                | "database.battler_animation.pose.graphic.replace"
                | "database.item.weapon_animation.replace"
                | "database.animation.frame.sequence.replace"
                | "database.enemy.battler_hue.replace"
                | "database.battler_animation.speed.replace"
        )
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn recover_change_sets(
    project: &ProjectSession,
    project_root: &Path,
    staging_root: &Path,
    write_root: &Path,
    connection_name: &str,
    arguments: Value,
    cancellation: &AtomicBool,
    qa_automatic: bool,
) -> CallToolResult {
    if cancellation.load(Ordering::Acquire) {
        return cancelled_tool_result();
    }
    let args = match parse::<RecoveryArgs>(arguments) {
        Ok(args) => args,
        Err(message) => return error_result("invalid_arguments", &message),
    };
    if let Err(message) = canonical_disposable_write_root(project_root, write_root) {
        return error_result("write_root_invalid", &message);
    }
    let target_receipt = sgd_maker_transaction_store::StagingReceipt {
        manifest_version: "1.0".to_owned(),
        transaction_id: args.confirmation_context.transaction_id.clone(),
        project_id: args.confirmation_context.project_id.clone(),
        project_revision: args.confirmation_context.project_revision.clone(),
        proposal_sha256: args.confirmation_context.proposal_sha256.clone(),
        source_file: args.confirmation_context.source_file.clone(),
        before_sha256: args.confirmation_context.before_sha256.clone(),
        after_sha256: args.confirmation_context.after_sha256.clone(),
        operation: args.confirmation_context.operation.clone(),
        state: "staged".to_owned(),
    };
    let expected = match approval_review(project, &target_receipt, project_root, connection_name) {
        Ok(review) => review,
        Err(error) => return error,
    };
    if args.confirmation_context != expected
        || args.confirmation_context.project_id != project.project_id()
    {
        return error_result(
            "confirmation_target_mismatch",
            "O confirmation_context não corresponde à conexão, raiz, projeto e operação desta sessão.",
        );
    }
    let recovery = if qa_automatic {
        sgd_maker_transaction_store::recover_qa_automatic_transaction_cancellable(
            project_root,
            staging_root,
            &args.confirmation_context,
            cancellation,
        )
    } else {
        sgd_maker_transaction_store::recover_transaction_cancellable(
            project_root,
            staging_root,
            &args.confirmation_context,
            cancellation,
        )
    };
    let report = match recovery {
        Ok(report) => report,
        Err(error) => {
            return error_result_with_data(
                "recovery_indeterminate",
                error.message,
                json!({
                    "effect_indeterminate": true,
                    "failed_tool": "change_set_recover",
                    "project_lcf_files_may_have_changed": false,
                    "project_root_may_have_been_touched": true,
                    "project_files_may_have_changed": true,
                    "staging_files_may_have_changed": true,
                    "recovery_required": true,
                    "recovery_retry_safe": true,
                    "confirmation_context": args.confirmation_context,
                    "automatic_replay": false,
                }),
            );
        }
    };
    let removed_count = report.removed_incomplete.len();
    let retained_count = report.retained_staged.len();
    success_result(json!({
        "contract_version": "1.0",
        "project_id": report.project_id,
        "project_revision": project.project_revision(),
        "snapshot_consistent": true,
        "data": {
            "recovery_status": "complete",
            "confirmation_context": args.confirmation_context,
            "removed_incomplete": report.removed_incomplete.into_iter().take(MAX_STAGING_REPORT_ITEMS).collect::<Vec<_>>(),
            "removed_incomplete_count": removed_count,
            "removed_incomplete_truncated": removed_count > MAX_STAGING_REPORT_ITEMS,
            "retained_staged": report.retained_staged.into_iter().take(MAX_STAGING_REPORT_ITEMS).collect::<Vec<_>>(),
            "retained_staged_count": retained_count,
            "retained_staged_truncated": retained_count > MAX_STAGING_REPORT_ITEMS,
            "recovered_applications": report.recovered_applications,
            "recovered_undos": report.recovered_undos,
            "project_root_touched": report.project_root_touched,
            "project_lcf_files_modified": false,
            "project_files_modified": report.project_files_modified,
            "apply_available": false,
            "undo_available": false,
        }
    }))
}

pub(crate) fn plan_staged_receipt(
    project: &ProjectSession,
    transaction_id: &str,
    args: &ChangeSetPreviewArgs,
) -> Result<sgd_maker_transaction_store::StagingReceipt, CallToolResult> {
    let encoded_change_set = validate_change_set_request(project, args)?;
    let preview = project
        .change_set_plan(&args.proposal, &encoded_change_set)
        .map_err(core_error_result)?;
    Ok(sgd_maker_transaction_store::StagingReceipt {
        manifest_version: "1.0".to_owned(),
        transaction_id: transaction_id.to_owned(),
        project_id: preview.project_id,
        project_revision: preview.project_revision,
        proposal_sha256: preview.proposal_sha256,
        source_file: preview.source_file,
        before_sha256: preview.before_sha256,
        after_sha256: preview.after_sha256,
        operation: preview.operation,
        state: "staged".to_owned(),
    })
}

pub(crate) fn approval_review(
    project: &ProjectSession,
    receipt: &sgd_maker_transaction_store::StagingReceipt,
    project_root: &Path,
    connection_name: &str,
) -> Result<sgd_maker_transaction_store::ApprovalReview, CallToolResult> {
    let project_name = project
        .project_name()
        .map_err(core_error_result)?
        .map(str::to_owned)
        .ok_or_else(|| {
            error_result(
                "project_name_unavailable",
                "O nome do projeto não pôde ser lido para montar o contexto de confirmação.",
            )
        })?;
    Ok(sgd_maker_transaction_store::ApprovalReview {
        connection_name: connection_name.to_owned(),
        canonical_project_root: project_root.to_string_lossy().into_owned(),
        project_name,
        transaction_id: receipt.transaction_id.clone(),
        project_id: receipt.project_id.clone(),
        project_revision: receipt.project_revision.clone(),
        proposal_sha256: receipt.proposal_sha256.clone(),
        operation: receipt.operation.clone(),
        source_file: receipt.source_file.clone(),
        before_sha256: receipt.before_sha256.clone(),
        after_sha256: receipt.after_sha256.clone(),
    })
}

pub(crate) fn approve_change_set(
    project: &ProjectSession,
    project_root: &Path,
    staging_root: &Path,
    connection_name: &str,
    arguments: Value,
    qa_automatic: bool,
) -> CallToolResult {
    let args = match parse::<ApprovalArgs>(arguments) {
        Ok(args) => args,
        Err(message) => return error_result("invalid_arguments", &message),
    };
    let preview_args = ChangeSetPreviewArgs {
        proposal: args.proposal,
        change_set: args.change_set,
    };
    let receipt = match plan_staged_receipt(project, &args.transaction_id, &preview_args) {
        Ok(receipt) => receipt,
        Err(error) => return error,
    };
    let review = match approval_review(project, &receipt, project_root, connection_name) {
        Ok(review) => review,
        Err(error) => return error,
    };
    if args.confirmation_context != review {
        return error_result(
            "confirmation_target_mismatch",
            "O confirmation_context não corresponde ao plano recalculado, à conexão ou à raiz canônica.",
        );
    }
    if qa_automatic {
        if !operation_allows_qa_automatic_approval(&receipt.operation) {
            return error_result(
                "qa_automatic_operation_not_authorized",
                "A operação não pertence ao allowlist QA_AUTOMATIC deste servidor.",
            );
        }
        return match sgd_maker_transaction_store::record_qa_automatic_authorization(
            project_root,
            staging_root,
            &receipt,
            &review,
        ) {
            Ok(authorization) => success_result(json!({
                "contract_version": "1.0",
                "project_id": authorization.project_id,
                "project_revision": authorization.project_revision,
                "data": {
                    "authorization_version": authorization.authorization_version,
                    "authorization_mode": authorization.authorization_mode,
                    "authorization_sha256": authorization.authorization_sha256,
                    "transaction_id": authorization.transaction_id,
                    "proposal_sha256": authorization.proposal_sha256,
                    "operation": authorization.operation,
                    "source_file": authorization.source_file,
                    "before_sha256": authorization.before_sha256,
                    "after_sha256": authorization.after_sha256,
                    "qa_authorization_recorded": true,
                    "human_approval_recorded": false,
                    "confirmation_context": review,
                    "write_applied": false,
                }
            })),
            Err(error) if error.code == "qa_authorization_commit_indeterminate" => {
                error_result_with_data(
                    "qa_authorization_indeterminate",
                    error.message,
                    json!({
                        "effect_indeterminate": true,
                        "failed_tool": "change_set_approve",
                        "project_lcf_files_may_have_changed": false,
                        "project_root_may_have_been_touched": false,
                        "staging_files_may_have_changed": true,
                        "recovery_required": true,
                        "recovery_action": "change_set_recover with the same confirmation_context in QA_AUTOMATIC mode",
                        "automatic_replay": false,
                        "human_approval_recorded": false,
                    }),
                )
            }
            Err(error) => error_result(error.code, error.message),
        };
    }
    match sgd_maker_transaction_store::record_human_approval(
        project_root,
        staging_root,
        &receipt,
        &review,
    ) {
        Ok(approval) => success_result(json!({
            "contract_version": "1.0",
            "project_id": approval.project_id,
            "project_revision": approval.project_revision,
            "data": {
                "approval_version": approval.approval_version,
                "approval_sha256": approval.approval_sha256,
                "transaction_id": approval.transaction_id,
                "proposal_sha256": approval.proposal_sha256,
                "operation": approval.operation,
                "source_file": approval.source_file,
                "before_sha256": approval.before_sha256,
                "after_sha256": approval.after_sha256,
                "approval_recorded": true,
                "approval_channel": approval.approval_channel,
                "confirmation_context": review,
                "write_applied": false,
            }
        })),
        Err(error) => {
            if error.code == "approval_commit_indeterminate" {
                error_result_with_data(
                    "approval_indeterminate",
                    error.message,
                    json!({
                        "effect_indeterminate": true,
                        "failed_tool": "change_set_approve",
                        "project_lcf_files_may_have_changed": false,
                        "project_root_may_have_been_touched": false,
                        "staging_files_may_have_changed": true,
                        "recovery_required": true,
                        "recovery_action": "change_set_recover with the same confirmation_context, or a separately confirmed idempotent approval retry",
                        "automatic_replay": false,
                    }),
                )
            } else {
                error_result(error.code, error.message)
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_change_set(
    project: &ProjectSession,
    project_root: &Path,
    staging_root: &Path,
    write_root: &Path,
    connection_name: &str,
    arguments: Value,
    cancellation: &AtomicBool,
    qa_automatic: bool,
) -> CallToolResult {
    if cancellation.load(Ordering::Acquire) {
        return cancelled_tool_result();
    }
    let args = match parse::<ApplyArgs>(arguments) {
        Ok(args) => args,
        Err(message) => return error_result("invalid_arguments", &message),
    };
    let preview_args = ChangeSetPreviewArgs {
        proposal: args.proposal,
        change_set: args.change_set,
    };
    let expected_receipt = match plan_staged_receipt(project, &args.transaction_id, &preview_args) {
        Ok(receipt) => receipt,
        Err(error) => return error,
    };
    let expected_context =
        match approval_review(project, &expected_receipt, project_root, connection_name) {
            Ok(review) => review,
            Err(error) => return error,
        };
    if args.confirmation_context != expected_context {
        return error_result(
            "confirmation_target_mismatch",
            "O confirmation_context não corresponde ao plano recalculado, à conexão ou à raiz canônica.",
        );
    }
    if qa_automatic && !operation_allows_qa_automatic_approval(&expected_receipt.operation) {
        return error_result(
            "qa_automatic_operation_not_authorized",
            "A operação não pertence ao allowlist QA_AUTOMATIC deste servidor.",
        );
    }
    let applied_result = if qa_automatic {
        sgd_maker_transaction_store::apply_qa_automatic_preview(
            project_root,
            staging_root,
            write_root,
            &expected_receipt,
            &expected_context,
            &args.authorization_sha256,
        )
    } else {
        sgd_maker_transaction_store::apply_staged_preview(
            project_root,
            staging_root,
            write_root,
            &expected_receipt,
            &expected_context,
            &args.authorization_sha256,
        )
    };
    match applied_result {
        Ok(applied) => {
            let mut data = json!({
                "transaction_id": applied.transaction_id,
                "state": applied.state,
                "original_revision": applied.project_revision,
                "applied_revision": applied.applied_revision,
                "proposal_sha256": applied.proposal_sha256,
                "operation": applied.operation,
                "source_file": applied.source_file,
                "before_sha256": applied.before_sha256,
                "after_sha256": applied.after_sha256,
                "authorization_mode": applied.authorization_mode,
                "authorization_sha256": applied.authorization_sha256,
                "human_approval_recorded": applied.approval_sha256.is_some(),
                "backup_verified": true,
                "atomic_replace": true,
                "readback_verified": true,
                "write_applied": true,
                "passability_verified": false,
                "confirmation_context": expected_context,
            });
            if let Some(approval_sha256) = applied.approval_sha256 {
                data.as_object_mut()
                    .expect("application data is an object")
                    .insert("approval_sha256".to_owned(), json!(approval_sha256));
            }
            success_result(json!({
                "contract_version": "1.0",
                "project_id": applied.project_id,
                "project_revision": applied.applied_revision,
                "snapshot_consistent": true,
                "data": data
            }))
        }
        Err(error) if error.code == "transaction_state_indeterminate" => error_result_with_data(
            "apply_state_indeterminate",
            error.message,
            json!({
                "effect_indeterminate": true,
                "failed_tool": "change_set_apply",
                "project_lcf_files_may_have_changed": false,
                "project_root_may_have_been_touched": false,
                "staging_files_may_have_changed": true,
                "recovery_required": true,
                "recovery_action": "change_set_recover with the same confirmation_context",
                "automatic_replay": false,
            }),
        ),
        Err(error) if error.code == "application_indeterminate" => error_result_with_data(
            "application_indeterminate",
            error.message,
            json!({
                "effect_indeterminate": true,
                "failed_tool": "change_set_apply",
                "project_lcf_files_may_have_changed": true,
                "project_root_may_have_been_touched": true,
                "staging_files_may_have_changed": true,
                "recovery_required": true,
                "recovery_action": "change_set_recover with the same confirmation_context",
                "automatic_replay": false,
            }),
        ),
        Err(error) => error_result(error.code, error.message),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn undo_change_set(
    project_root: &Path,
    staging_root: &Path,
    write_root: &Path,
    connection_name: &str,
    expected_project_revision: &str,
    arguments: Value,
    cancellation: &AtomicBool,
    qa_automatic: bool,
) -> CallToolResult {
    if cancellation.load(Ordering::Acquire) {
        return cancelled_tool_result();
    }
    let args = match parse::<TransactionArgs>(arguments) {
        Ok(args) => args,
        Err(message) => return error_result("invalid_arguments", &message),
    };
    if args.confirmation_context.connection_name != connection_name
        || args.confirmation_context.canonical_project_root != project_root.to_string_lossy()
        || args.confirmation_context.transaction_id != args.transaction_id
        || args.current_project_revision != expected_project_revision
    {
        return error_result(
            "confirmation_target_mismatch",
            "O confirmation_context e a revisão atual não correspondem ao alvo autorizado para Undo.",
        );
    }
    let undone_result = if qa_automatic {
        sgd_maker_transaction_store::undo_qa_automatic_preview(
            project_root,
            staging_root,
            write_root,
            &args.confirmation_context,
            &args.authorization_sha256,
            &args.current_project_revision,
            connection_name,
        )
    } else {
        sgd_maker_transaction_store::undo_applied_preview(
            project_root,
            staging_root,
            write_root,
            &args.confirmation_context,
            &args.authorization_sha256,
            &args.current_project_revision,
            connection_name,
        )
    };
    match undone_result {
        Ok(undone) => success_result(json!({
            "contract_version": "1.0",
            "project_id": undone.project_id,
            "project_revision": undone.project_revision,
            "snapshot_consistent": true,
            "data": {
                "transaction_id": undone.transaction_id,
                "state": undone.state,
                "restored_sha256": undone.restored_sha256,
                "authorization_mode": undone.authorization_mode,
                "authorization_sha256": undone.authorization_sha256,
                "write_applied": true,
                "undo_verified": true,
                "confirmation_context": args.confirmation_context,
            }
        })),
        Err(error) if error.code == "transaction_state_indeterminate" => error_result_with_data(
            "undo_state_indeterminate",
            error.message,
            json!({
                "effect_indeterminate": true,
                "failed_tool": "change_set_undo",
                "project_lcf_files_may_have_changed": false,
                "project_root_may_have_been_touched": false,
                "staging_files_may_have_changed": true,
                "recovery_required": true,
                "recovery_action": "change_set_recover with the same confirmation_context",
                "automatic_replay": false,
            }),
        ),
        Err(error) if error.code == "undo_indeterminate" => error_result_with_data(
            "undo_indeterminate",
            error.message,
            json!({
                "effect_indeterminate": true,
                "failed_tool": "change_set_undo",
                "project_lcf_files_may_have_changed": true,
                "project_root_may_have_been_touched": true,
                "staging_files_may_have_changed": true,
                "recovery_required": true,
                "recovery_action": "change_set_recover with the same confirmation_context",
                "automatic_replay": false,
            }),
        ),
        Err(error) => error_result(error.code, error.message),
    }
}

pub(crate) fn validate_change_set_request(
    project: &ProjectSession,
    args: &ChangeSetPreviewArgs,
) -> Result<Vec<u8>, CallToolResult> {
    let encoded_change_set = match serde_json::to_vec(&args.change_set) {
        Ok(encoded) => encoded,
        Err(_) => {
            return Err(error_result(
                "changeset_invalid",
                "O ChangeSet não é JSON válido.",
            ));
        }
    };
    if encoded_change_set.len() > MAX_CHANGESET_BYTES {
        return Err(error_result(
            "changeset_too_large",
            "O ChangeSet excede o limite de 64 KiB para preview.",
        ));
    }
    let mut schema_errors = change_set_validator()
        .iter_errors(&args.change_set)
        .take(MAX_SCHEMA_DIAGNOSTICS + 1)
        .map(|error| {
            json!({
                "instance_path": error.instance_path().as_str().chars().take(500).collect::<String>(),
                "schema_path": error.schema_path().as_str().chars().take(500).collect::<String>(),
                "message": error.to_string().chars().take(500).collect::<String>(),
            })
        })
        .collect::<Vec<_>>();
    if !schema_errors.is_empty() {
        let truncated = schema_errors.len() > MAX_SCHEMA_DIAGNOSTICS;
        schema_errors.truncate(MAX_SCHEMA_DIAGNOSTICS);
        return Err(error_result_with_data(
            "changeset_invalid",
            "O ChangeSet não corresponde ao contrato experimental suportado.",
            json!({ "schema_errors": schema_errors, "truncated": truncated }),
        ));
    }

    let validation = validate_proposal(project, args.proposal.clone());
    if validation
        .structured_content
        .as_ref()
        .and_then(|content| content.pointer("/data/valid"))
        .and_then(Value::as_bool)
        != Some(true)
    {
        return Err(validation);
    }
    Ok(encoded_change_set)
}
