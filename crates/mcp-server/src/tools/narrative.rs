use crate::error_result;
use crate::*;
use rmcp::model::{CallToolResult, JsonObject};
use serde_json::{Value, json};
use sgd_maker_narrative_memory::*;
use sgd_maker_project_core::ProjectSession;
use std::path::Path;
use std::sync::Arc;

pub(crate) fn narrative_memory_tool(
    project: &ProjectSession,
    name: &str,
    arguments: Value,
    memory_store_path: Option<&Path>,
) -> CallToolResult {
    let Some(path) = memory_store_path else {
        return error_result(
            "narrative_memory_unavailable",
            "As ferramentas de memória exigem --memory-store configurado no startup.",
        );
    };
    if matches!(name, "narrative_memory_search" | "narrative_memory_export") && !path.is_file() {
        return error_result(
            "narrative_memory_not_initialized",
            "O SQLite local ainda não existe; execute narrative_memory_sync antes da busca.",
        );
    }
    match name {
        "narrative_memory_search" => {
            let args = match parse::<NarrativeMemorySearchArgs>(arguments) {
                Ok(args) => args,
                Err(message) => return error_result("invalid_arguments", &message),
            };
            if args.contract_version != "1.0" {
                return error_result(
                    "narrative_memory_contract_unsupported",
                    "narrative_memory_search aceita somente o contrato 1.0.",
                );
            }
            let mut store = match MemoryStore::open_read_only(path) {
                Ok(store) => store,
                Err(error) => return error_result(error.code, error.message),
            };
            let query = MemorySearchQuery {
                text: args.text.as_deref(),
                exact_id: args.exact_id.as_deref(),
                memory_record_id: args.memory_record_id,
                entity_kind: args.entity_kind,
                state: args.state,
                current_project_revision: project.project_revision(),
                after_id: args.after_id,
                limit: args.limit.unwrap_or(20),
                max_context_bytes: args.max_context_bytes.unwrap_or(8 * 1024),
            };
            let mut memory = match store.for_project(project.project_id()) {
                Ok(memory) => memory,
                Err(error) => return error_result(error.code, error.message),
            };
            match memory.search(query) {
                Ok(page) => match serde_json::to_value(page) {
                    Ok(data) => success_result(json!({
                        "contract_version": "1.0",
                        "project_id": project.project_id(),
                        "project_revision": project.project_revision(),
                        "snapshot_consistent": true,
                        "data": data
                    })),
                    Err(_) => error_result(
                        "narrative_memory_serialize_failed",
                        "A página de memória não pôde ser serializada.",
                    ),
                },
                Err(error) => error_result(error.code, error.message),
            }
        }
        "narrative_memory_sync" => {
            let args = match parse::<NarrativeMemorySyncArgs>(arguments) {
                Ok(args) => args,
                Err(message) => return error_result("invalid_arguments", &message),
            };
            if args.contract_version != "1.0" {
                return error_result(
                    "narrative_memory_contract_unsupported",
                    "narrative_memory_sync aceita somente o contrato 1.0.",
                );
            }
            let mut store = match MemoryStore::open(path) {
                Ok(store) => store,
                Err(error) => return error_result(error.code, error.message),
            };
            let facts = match derive_project_facts(project) {
                Ok(facts) => facts,
                Err(error) => return error_result(error.code, &error.message),
            };
            let coverage = json!({
                "maps": facts.coverage().maps,
                "events": facts.coverage().events,
                "actors": facts.coverage().actors,
                "event_commands_with_text": facts.coverage().event_commands_with_text,
                "page_condition_switch_references": facts.coverage().page_condition_switch_references,
                "page_condition_variable_references": facts.coverage().page_condition_variable_references,
                "page_condition_actor_references": facts.coverage().page_condition_actor_references,
            });
            let mut memory = match store.for_project(project.project_id()) {
                Ok(memory) => memory,
                Err(error) => return error_result(error.code, error.message),
            };
            let summary =
                if let Some(previous_revision) = args.expected_previous_revision.as_deref() {
                    match memory.reconcile_project_facts(Some(previous_revision), &facts) {
                        Ok(summary) => json!({
                            "operation": "reconciled",
                            "previous_revision": summary.previous_revision,
                            "invalidated_records": summary.invalidated_records,
                            "unchanged_sources": summary.unchanged_sources,
                            "changed_sources": summary.changed_sources,
                            "added_sources": summary.added_sources,
                            "removed_sources": summary.removed_sources,
                        }),
                        Err(error) => return error_result(error.code, error.message),
                    }
                } else {
                    match memory.import_project_facts(&facts) {
                        Ok(summary) => json!({
                            "operation": "imported_or_refreshed",
                            "inserted": summary.inserted,
                            "unchanged": summary.unchanged,
                        }),
                        Err(error) => return error_result(error.code, error.message),
                    }
                };
            success_result(json!({
                "contract_version": "1.0",
                "project_id": project.project_id(),
                "project_revision": project.project_revision(),
                "snapshot_consistent": true,
                "coverage": coverage,
                "record_count": facts.records().len(),
                "summary": summary,
            }))
        }
        "narrative_memory_propose" => {
            let args = match parse::<NarrativeMemoryProposeArgs>(arguments) {
                Ok(args) => args,
                Err(message) => return error_result("invalid_arguments", &message),
            };
            if args.contract_version != "1.0" {
                return error_result(
                    "narrative_memory_contract_unsupported",
                    "A proposta de memória aceita somente o contrato 1.0.",
                );
            }
            let mut store = match MemoryStore::open(path) {
                Ok(store) => store,
                Err(error) => return error_result(error.code, error.message),
            };
            let mut memory = match store.for_project(project.project_id()) {
                Ok(memory) => memory,
                Err(error) => return error_result(error.code, error.message),
            };
            let draft = MemoryDraft {
                entity_kind: args.entity_kind,
                title: args.title,
                content: args.content,
                state: MemoryState::AiSuggestion,
                origin: MemoryOrigin::Agent,
                origin_reference: format!("agent:mcp:{}", project.project_revision()),
                project_revision: project.project_revision().to_owned(),
                evidence_sha256: None,
                references: args.references,
            };
            match memory.insert(&draft) {
                Ok(record) => match memory_record_sha256(&record) {
                    Ok(digest) => success_result(json!({
                        "contract_version":"1.0",
                        "project_id": project.project_id(),
                        "project_revision": project.project_revision(),
                        "snapshot_consistent": true,
                        "record": record,
                        "record_sha256": digest,
                        "state": "ai_suggestion",
                        "requires_explicit_user_decision": true
                    })),
                    Err(error) => error_result(error.code, error.message),
                },
                Err(error) => error_result(error.code, error.message),
            }
        }
        "narrative_memory_decide" => {
            let args = match parse::<NarrativeMemoryDecisionArgs>(arguments) {
                Ok(args) => args,
                Err(message) => return error_result("invalid_arguments", &message),
            };
            if args.contract_version != "1.0" {
                return error_result(
                    "narrative_memory_contract_unsupported",
                    "A decisão de memória aceita somente o contrato 1.0.",
                );
            }
            let mut store = match MemoryStore::open(path) {
                Ok(store) => store,
                Err(error) => return error_result(error.code, error.message),
            };
            let mut memory = match store.for_project(project.project_id()) {
                Ok(memory) => memory,
                Err(error) => return error_result(error.code, error.message),
            };
            match memory.decide(
                args.memory_record_id,
                &args.expected_record_sha256,
                args.decision,
            ) {
                Ok(record) => match memory_record_sha256(&record) {
                    Ok(digest) => success_result(json!({
                        "contract_version":"1.0",
                        "project_id": project.project_id(),
                        "project_revision": project.project_revision(),
                        "record": record,
                        "record_sha256": digest,
                        "decision_recorded": true,
                        "decision_history": memory.decisions(args.memory_record_id).unwrap_or_default()
                    })),
                    Err(error) => error_result(error.code, error.message),
                },
                Err(error) => error_result(error.code, error.message),
            }
        }
        "narrative_memory_export" => {
            let args = match parse::<NarrativeMemoryExportArgs>(arguments) {
                Ok(args) => args,
                Err(message) => return error_result("invalid_arguments", &message),
            };
            if args.contract_version != "1.0" {
                return error_result(
                    "narrative_memory_contract_unsupported",
                    "A exportação de memória aceita somente o contrato 1.0.",
                );
            }
            let limit = args.limit.unwrap_or(20);
            let budget = args.max_context_bytes.unwrap_or(8 * 1024);
            if !(1..=99).contains(&limit)
                || budget == 0
                || budget > 32 * 1024
                || args.after_id.is_some_and(|id| id < 0)
            {
                return error_result(
                    "invalid_memory_export_page",
                    "A exportação exige limit entre 1 e 99, cursor não negativo e max_context_bytes entre 1 e 32768.",
                );
            }
            let mut store = match MemoryStore::open_read_only(path) {
                Ok(store) => store,
                Err(error) => return error_result(error.code, error.message),
            };
            let mut memory = match store.for_project(project.project_id()) {
                Ok(memory) => memory,
                Err(error) => return error_result(error.code, error.message),
            };
            let records = match memory.list(sgd_maker_narrative_memory::MemoryFilter {
                entity_kind: None,
                state: args.state,
                after_id: args.after_id,
                limit: limit + 1,
            }) {
                Ok(records) => records,
                Err(error) => return error_result(error.code, error.message),
            };
            let mut page = Vec::new();
            let mut has_more = false;
            for (index, record) in records.iter().enumerate() {
                if index >= limit {
                    has_more = true;
                    break;
                }
                page.push(record.clone());
                let size = match serde_json::to_vec(&page) {
                    Ok(bytes) => bytes.len(),
                    Err(_) => {
                        return error_result(
                            "narrative_memory_serialize_failed",
                            "A página de exportação não pôde ser serializada.",
                        );
                    }
                };
                if size > budget {
                    page.pop();
                    if page.is_empty() {
                        return error_result(
                            "memory_export_record_exceeds_context",
                            "O primeiro registro excede o orçamento da página de exportação; aumente max_context_bytes.",
                        );
                    }
                    has_more = true;
                    break;
                }
            }
            let next_after_id = if has_more {
                page.last().map(|record| record.id)
            } else {
                None
            };
            let context_bytes = serde_json::to_vec(&page)
                .map(|bytes| bytes.len())
                .unwrap_or(0);
            success_result(json!({
                "contract_version":"1.0",
                "project_id": project.project_id(),
                "project_revision": project.project_revision(),
                "records": page,
                "next_after_id": next_after_id,
                "has_more": has_more,
                "context_bytes": context_bytes
            }))
        }
        "narrative_memory_delete" => {
            let args = match parse::<NarrativeMemoryDeleteArgs>(arguments) {
                Ok(args) => args,
                Err(message) => return error_result("invalid_arguments", &message),
            };
            if args.contract_version != "1.0" {
                return error_result(
                    "narrative_memory_contract_unsupported",
                    "A exclusão de memória aceita somente o contrato 1.0.",
                );
            }
            let mut store = match MemoryStore::open(path) {
                Ok(store) => store,
                Err(error) => return error_result(error.code, error.message),
            };
            let mut memory = match store.for_project(project.project_id()) {
                Ok(memory) => memory,
                Err(error) => return error_result(error.code, error.message),
            };
            match memory.delete(args.memory_record_id, &args.expected_record_sha256) {
                Ok(()) => success_result(json!({
                    "contract_version":"1.0",
                    "project_id": project.project_id(),
                    "memory_record_id": args.memory_record_id,
                    "deleted": true,
                    "project_files_changed": false
                })),
                Err(error) => error_result(error.code, error.message),
            }
        }
        _ => error_result(
            "tool_not_available",
            "A ferramenta de memória narrativa solicitada não está disponível.",
        ),
    }
}

pub(crate) fn narrative_memory_search_schema() -> Arc<JsonObject> {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    let schema = SCHEMA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../plugins/sgd-maker-ai-studio/schemas/narrative-memory-search-v1.schema.json"
        ))
        .expect("narrative memory search schema must be valid JSON")
    });
    Arc::new(
        schema
            .as_object()
            .expect("narrative memory search schema is an object")
            .clone(),
    )
}

pub(crate) fn narrative_memory_sync_schema() -> Arc<JsonObject> {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    let schema = SCHEMA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../plugins/sgd-maker-ai-studio/schemas/narrative-memory-sync-v1.schema.json"
        ))
        .expect("narrative memory sync schema must be valid JSON")
    });
    Arc::new(
        schema
            .as_object()
            .expect("narrative memory sync schema is an object")
            .clone(),
    )
}

pub(crate) fn plugin_memory_schema(source: &'static str) -> Arc<JsonObject> {
    static PROPOSE: OnceLock<Value> = OnceLock::new();
    static DECIDE: OnceLock<Value> = OnceLock::new();
    static EXPORT: OnceLock<Value> = OnceLock::new();
    static DELETE: OnceLock<Value> = OnceLock::new();
    let cache = match source {
        "propose" => &PROPOSE,
        "decide" => &DECIDE,
        "export" => &EXPORT,
        "delete" => &DELETE,
        _ => unreachable!("known narrative memory schema"),
    };
    let schema = cache.get_or_init(|| {
        let raw = match source {
            "propose" => include_str!("../../../../plugins/sgd-maker-ai-studio/schemas/narrative-memory-propose-v1.schema.json"),
            "decide" => include_str!("../../../../plugins/sgd-maker-ai-studio/schemas/narrative-memory-decide-v1.schema.json"),
            "export" => include_str!("../../../../plugins/sgd-maker-ai-studio/schemas/narrative-memory-export-v1.schema.json"),
            "delete" => include_str!("../../../../plugins/sgd-maker-ai-studio/schemas/narrative-memory-delete-v1.schema.json"),
            _ => unreachable!("known narrative memory schema"),
        };
        serde_json::from_str(raw).expect("narrative memory schemas must be valid JSON")
    });
    Arc::new(
        schema
            .as_object()
            .expect("narrative memory schema is an object")
            .clone(),
    )
}

pub(crate) fn narrative_memory_propose_schema() -> Arc<JsonObject> {
    plugin_memory_schema("propose")
}

pub(crate) fn narrative_memory_decide_schema() -> Arc<JsonObject> {
    plugin_memory_schema("decide")
}

pub(crate) fn narrative_memory_export_schema() -> Arc<JsonObject> {
    plugin_memory_schema("export")
}

pub(crate) fn narrative_memory_delete_schema() -> Arc<JsonObject> {
    plugin_memory_schema("delete")
}
