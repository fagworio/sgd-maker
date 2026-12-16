use crate::{
    MemoryDraft, MemoryEntityKind, MemoryOrigin, MemoryReference, MemoryReferenceKind, MemoryState,
    ProjectId,
};
use serde::Serialize;
use serde_json::Value;
use sgd_maker_project_core::{CoreError, ProjectSession};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const PAGE_SIZE: usize = 100;
const MAX_DERIVED_FACTS: usize = 10_000;
const MAX_CONTENT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DerivedProjectFacts {
    project_id: ProjectId,
    project_revision: String,
    coverage: ProjectFactCoverage,
    diagnostics: Vec<DerivationDiagnostic>,
    records: Vec<MemoryDraft>,
}

impl DerivedProjectFacts {
    pub fn project_id(&self) -> &ProjectId {
        &self.project_id
    }

    pub fn project_revision(&self) -> &str {
        &self.project_revision
    }

    pub fn coverage(&self) -> &ProjectFactCoverage {
        &self.coverage
    }

    pub fn diagnostics(&self) -> &[DerivationDiagnostic] {
        &self.diagnostics
    }

    pub fn records(&self) -> &[MemoryDraft] {
        &self.records
    }

    pub(crate) fn project_records(
        &self,
    ) -> (&ProjectId, &str, &[MemoryDraft], &[DerivationDiagnostic]) {
        (
            &self.project_id,
            &self.project_revision,
            &self.records,
            &self.diagnostics,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectFactCoverage {
    pub maps: usize,
    pub events: usize,
    pub actors: usize,
    pub event_commands_with_text: usize,
    pub page_condition_switch_references: usize,
    pub page_condition_variable_references: usize,
    pub page_condition_actor_references: usize,
    /// These sources are outside the current Project Core semantic contract.
    pub unavailable_sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DerivationDiagnostic {
    pub code: String,
    pub message: String,
    pub source_reference: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivationError {
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for DerivationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for DerivationError {}

/// Derives a revision-bound, read-only fact batch from the Project Core snapshot.
/// It does not persist records, access the filesystem directly, or modify the project.
pub fn derive_project_facts(
    project: &ProjectSession,
) -> Result<DerivedProjectFacts, DerivationError> {
    let inspected = project.project_inspect().map_err(core_error)?;
    verify_snapshot_envelope(&inspected, project)?;
    let project_id = ProjectId::parse(project.project_id()).map_err(|_| DerivationError {
        code: "project_id_invalid",
        message: "O Project Core retornou uma identidade de projeto inválida.".into(),
    })?;
    let context = project.proposal_context_index().map_err(core_error)?;
    if context.status != "ok" {
        return Err(DerivationError {
            code: "project_index_unavailable",
            message: "O índice semântico do Project Core não está completo.".to_owned(),
        });
    }

    let indexed_map_ids = context.maps.keys().copied().collect::<BTreeSet<_>>();
    let indexed_actor_ids = context.actor_ids.clone();
    let indexed_switch_ids = context.switch_ids.clone();
    let indexed_variable_ids = context.variable_ids.clone();
    let indexed_events = context
        .events
        .iter()
        .map(|event| (event.map_id, event.id, event.x, event.y))
        .collect::<Vec<_>>();
    let semantic_counts = inspected.get("data").and_then(|data| data.get("counts"));

    let map_summaries = collect_pages(|offset| project.map_list(offset, Some(PAGE_SIZE)))?;
    let mut diagnostics = core_diagnostics(&inspected);
    if semantic_counts
        .and_then(|counts| counts.get("maps"))
        .and_then(Value::as_u64)
        != Some(map_summaries.len() as u64)
    {
        diagnostics.push(diagnostic(
            "map_count_mismatch",
            "A quantidade de mapas paginada difere do resumo do Project Core.",
            None,
        ));
    }
    if semantic_counts
        .and_then(|counts| counts.get("actors"))
        .and_then(Value::as_u64)
        != Some(indexed_actor_ids.len() as u64)
    {
        diagnostics.push(diagnostic(
            "actor_count_mismatch",
            "O índice de IDs de atores difere do resumo do Project Core.",
            None,
        ));
    }
    if semantic_counts
        .and_then(|counts| counts.get("events"))
        .and_then(Value::as_u64)
        != Some(indexed_events.len() as u64)
    {
        diagnostics.push(diagnostic(
            "event_count_mismatch",
            "O índice de eventos difere do resumo do Project Core.",
            None,
        ));
    }
    if indexed_events.len() + indexed_actor_ids.len() + map_summaries.len() > MAX_DERIVED_FACTS {
        return Err(DerivationError {
            code: "project_index_limit_exceeded",
            message: "O projeto excede o limite de 10.000 registros semânticos para extração."
                .into(),
        });
    }
    let mut records = Vec::new();
    let mut included_map_ids = BTreeSet::new();

    for summary in map_summaries {
        let Some(map_id) = number(&summary, "id") else {
            diagnostics.push(diagnostic(
                "map_record_invalid",
                "Um registro de mapa sem ID válido foi omitido.",
                None,
            ));
            continue;
        };
        let node_type = summary
            .get("node_type")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if !matches!(node_type, "map" | "area") {
            continue;
        }
        if !indexed_map_ids.contains(&map_id) {
            diagnostics.push(diagnostic(
                "map_missing_from_core_index",
                "O mapa retornado não consta no índice semântico da mesma sessão.",
                Some(format!("map:{map_id}")),
            ));
            continue;
        }
        let response = project.map_read(map_id).map_err(core_error)?;
        let map = data_field(&response, "map")?.clone();
        if number(&map, "id") != Some(map_id) {
            return Err(DerivationError {
                code: "project_index_identity_mismatch",
                message: "A leitura do mapa não corresponde ao ID listado pelo Project Core."
                    .into(),
            });
        }
        let source_reference = format!("map:{map_id}");
        if let Some(record) = make_record(
            project.project_revision(),
            MemoryEntityKind::Place,
            map_title(&map, map_id),
            &source_reference,
            &map,
            map_parent_reference(&map, &indexed_map_ids),
        )? {
            records.push(record);
            included_map_ids.insert(map_id);
        } else {
            diagnostics.push(diagnostic(
                "map_record_too_large",
                "O registro do mapa excede o limite de conteúdo e foi omitido.",
                Some(source_reference),
            ));
        }
    }

    let mut condition_switch_references = 0;
    let mut condition_variable_references = 0;
    let mut condition_actor_references = 0;
    let mut event_commands_with_text = 0;
    let mut event_ids = indexed_events;
    event_ids.sort_unstable_by_key(|(map_id, event_id, _, _)| (*map_id, *event_id));
    for (map_id, event_id, indexed_x, indexed_y) in event_ids {
        if !included_map_ids.contains(&map_id) {
            diagnostics.push(diagnostic(
                "event_map_not_indexed",
                "O evento pertence a um mapa que não pôde ser incluído na extração.",
                Some(format!("map:{map_id}/event:{event_id}")),
            ));
            continue;
        }
        let response = project.event_read(map_id, event_id).map_err(core_error)?;
        let event = data_field(&response, "event")?.clone();
        if number(&event, "map_id") != Some(map_id)
            || number(&event, "id") != Some(event_id)
            || signed_number(&event, "x") != indexed_x
            || signed_number(&event, "y") != indexed_y
        {
            return Err(DerivationError {
                code: "project_index_identity_mismatch",
                message: "O evento lido difere do índice vinculado à revisão do Project Core."
                    .into(),
            });
        }
        let source_reference = format!("map:{map_id}/event:{event_id}");
        event_commands_with_text += event
            .get("page_details")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|page| page.get("commands").and_then(Value::as_array))
            .flatten()
            .filter(|command| {
                command
                    .get("text")
                    .and_then(Value::as_str)
                    .is_some_and(|text| !text.is_empty())
            })
            .count();
        let (references, switch_refs, variable_refs, actor_refs) = condition_references(
            &event,
            map_id,
            &indexed_switch_ids,
            &indexed_variable_ids,
            &indexed_actor_ids,
            &mut diagnostics,
            &source_reference,
        );
        condition_switch_references += switch_refs;
        condition_variable_references += variable_refs;
        condition_actor_references += actor_refs;
        if let Some(record) = make_record(
            project.project_revision(),
            MemoryEntityKind::Event,
            event_title(&event, event_id),
            &source_reference,
            &event,
            references,
        )? {
            records.push(record);
        } else {
            diagnostics.push(diagnostic(
                "event_record_too_large",
                "O evento excede o limite de conteúdo e foi omitido da extração.",
                Some(source_reference),
            ));
        }
    }

    for actor_id in indexed_actor_ids {
        let response = project.actor_read(actor_id).map_err(core_error)?;
        let actor = data_field(&response, "actor")?.clone();
        if number(&actor, "id") != Some(actor_id) {
            return Err(DerivationError {
                code: "project_index_identity_mismatch",
                message: "O ator lido não corresponde ao ID do índice semântico.".into(),
            });
        }
        let source_reference = format!("actor:{actor_id}");
        if let Some(record) = make_record(
            project.project_revision(),
            MemoryEntityKind::Character,
            actor_title(&actor, actor_id),
            &source_reference,
            &actor,
            Vec::new(),
        )? {
            records.push(record);
        } else {
            diagnostics.push(diagnostic(
                "actor_record_too_large",
                "O ator excede o limite de conteúdo e foi omitido da extração.",
                Some(source_reference),
            ));
        }
    }

    if records.len() > MAX_DERIVED_FACTS {
        return Err(DerivationError {
            code: "project_index_limit_exceeded",
            message: "A extração excede o limite de 10.000 fatos por lote.".into(),
        });
    }
    Ok(DerivedProjectFacts {
        project_id,
        project_revision: project.project_revision().to_owned(),
        coverage: ProjectFactCoverage {
            maps: included_map_ids.len(),
            events: records
                .iter()
                .filter(|record| record.entity_kind == MemoryEntityKind::Event)
                .count(),
            actors: records
                .iter()
                .filter(|record| record.entity_kind == MemoryEntityKind::Character)
                .count(),
            event_commands_with_text,
            page_condition_switch_references: condition_switch_references,
            page_condition_variable_references: condition_variable_references,
            page_condition_actor_references: condition_actor_references,
            unavailable_sources: vec![
                "command-level switch/variable usage links".to_owned(),
                "quests not represented in the current Project Core contract".to_owned(),
                "authorized narrative documents".to_owned(),
            ],
        },
        diagnostics,
        records,
    })
}

pub(super) fn verify_snapshot_envelope(
    response: &Value,
    project: &ProjectSession,
) -> Result<(), DerivationError> {
    if response.get("snapshot_consistent").and_then(Value::as_bool) != Some(true)
        || response.get("project_id").and_then(Value::as_str) != Some(project.project_id())
        || response.get("project_revision").and_then(Value::as_str)
            != Some(project.project_revision())
    {
        return Err(DerivationError {
            code: "project_snapshot_mismatch",
            message:
                "O relatório do Project Core não corresponde à identidade e revisão da sessão."
                    .into(),
        });
    }
    Ok(())
}

fn collect_pages(
    mut request: impl FnMut(usize) -> Result<Value, CoreError>,
) -> Result<Vec<Value>, DerivationError> {
    let mut offset = 0usize;
    let mut all = Vec::new();
    loop {
        let response = request(offset).map_err(core_error)?;
        let data = response.get("data").ok_or_else(contract_error)?;
        let items = data
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(contract_error)?;
        let pagination = data.get("pagination").ok_or_else(contract_error)?;
        if pagination.get("offset").and_then(Value::as_u64) != Some(offset as u64)
            || pagination.get("limit").and_then(Value::as_u64) != Some(PAGE_SIZE as u64)
        {
            return Err(contract_error());
        }
        let has_more = pagination
            .get("has_more")
            .and_then(Value::as_bool)
            .ok_or_else(contract_error)?;
        if items.is_empty() && has_more {
            return Err(contract_error());
        }
        all.extend(items.iter().cloned());
        if all.len() > MAX_DERIVED_FACTS {
            return Err(DerivationError {
                code: "project_index_limit_exceeded",
                message: "O projeto excede o limite de 10.000 registros semânticos.".into(),
            });
        }
        if !has_more {
            return Ok(all);
        }
        offset = offset.checked_add(items.len()).ok_or_else(contract_error)?;
    }
}

fn make_record(
    revision: &str,
    entity_kind: MemoryEntityKind,
    title: String,
    origin_reference: &str,
    source: &Value,
    references: Vec<MemoryReference>,
) -> Result<Option<MemoryDraft>, DerivationError> {
    let content = serde_json::to_string(source).map_err(|_| DerivationError {
        code: "project_record_serialize_failed",
        message: "Um registro do Project Core não pôde ser serializado.".into(),
    })?;
    if content.len() > MAX_CONTENT_BYTES {
        return Ok(None);
    }
    let evidence_sha256 = format!("sha256:{:x}", Sha256::digest(content.as_bytes()));
    let draft = MemoryDraft {
        entity_kind,
        title,
        content,
        state: MemoryState::InGameFact,
        origin: MemoryOrigin::ProjectLcf,
        origin_reference: origin_reference.to_owned(),
        project_revision: revision.to_owned(),
        evidence_sha256: Some(evidence_sha256),
        references,
    };
    // Reuse the persistence model's validation before exposing a derived batch.
    if draft.validate().is_err() {
        return Ok(None);
    }
    Ok(Some(draft))
}

fn condition_references(
    event: &Value,
    map_id: u32,
    switch_ids: &BTreeSet<u32>,
    variable_ids: &BTreeSet<u32>,
    actor_ids: &BTreeSet<u32>,
    diagnostics: &mut Vec<DerivationDiagnostic>,
    source_reference: &str,
) -> (Vec<MemoryReference>, usize, usize, usize) {
    let mut references = vec![reference(
        MemoryReferenceKind::ProjectMap,
        map_id.to_string(),
    )];
    let mut switch_count = 0;
    let mut variable_count = 0;
    let mut actor_count = 0;
    for page in event
        .get("page_details")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(condition) = page.get("condition") else {
            continue;
        };
        for (field, kind, valid_ids) in [
            (
                "switch_a_id",
                MemoryReferenceKind::ProjectSwitch,
                switch_ids,
            ),
            (
                "switch_b_id",
                MemoryReferenceKind::ProjectSwitch,
                switch_ids,
            ),
            (
                "variable_id",
                MemoryReferenceKind::ProjectVariable,
                variable_ids,
            ),
            ("actor_id", MemoryReferenceKind::Actor, actor_ids),
        ] {
            let Some(id) = number(condition, field) else {
                continue;
            };
            if !valid_ids.contains(&id) {
                diagnostics.push(diagnostic(
                    "page_condition_reference_missing",
                    "A condição de página referencia um ID ausente no índice semântico do Project Core.",
                    Some(source_reference.to_owned()),
                ));
                continue;
            }
            let item = reference(kind, id.to_string());
            if !references.contains(&item) {
                references.push(item);
                match kind {
                    MemoryReferenceKind::ProjectSwitch => switch_count += 1,
                    MemoryReferenceKind::ProjectVariable => variable_count += 1,
                    MemoryReferenceKind::Actor => actor_count += 1,
                    _ => {}
                }
            }
        }
    }
    (references, switch_count, variable_count, actor_count)
}

fn core_diagnostics(response: &Value) -> Vec<DerivationDiagnostic> {
    response
        .get("data")
        .and_then(|data| data.get("diagnostics"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|item| DerivationDiagnostic {
            code: item
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("project_core_diagnostic")
                .to_owned(),
            message: item
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("O Project Core reportou um diagnóstico.")
                .to_owned(),
            source_reference: item
                .get("source")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
        .collect()
}

fn map_parent_reference(map: &Value, map_ids: &BTreeSet<u32>) -> Vec<MemoryReference> {
    let Some(parent_id) = number(map, "parent_id").filter(|id| map_ids.contains(id)) else {
        return Vec::new();
    };
    vec![reference(
        MemoryReferenceKind::ProjectMap,
        parent_id.to_string(),
    )]
}

fn map_title(map: &Value, id: u32) -> String {
    nonempty_string(map, "name").unwrap_or_else(|| format!("Map {id}"))
}

fn actor_title(actor: &Value, id: u32) -> String {
    nonempty_string(actor, "name").unwrap_or_else(|| format!("Actor {id}"))
}

fn event_title(event: &Value, id: u32) -> String {
    nonempty_string(event, "name").unwrap_or_else(|| format!("Event {id}"))
}

fn data_field<'a>(response: &'a Value, field: &str) -> Result<&'a Value, DerivationError> {
    response
        .get("data")
        .and_then(|data| data.get(field))
        .ok_or_else(contract_error)
}

fn number(value: &Value, field: &str) -> Option<u32> {
    value
        .get(field)
        .and_then(Value::as_u64)
        .and_then(|number| u32::try_from(number).ok())
}

fn signed_number(value: &Value, field: &str) -> Option<i32> {
    value
        .get(field)
        .and_then(Value::as_i64)
        .and_then(|number| i32::try_from(number).ok())
}

fn nonempty_string(value: &Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn reference(kind: MemoryReferenceKind, target_id: String) -> MemoryReference {
    MemoryReference { kind, target_id }
}

fn diagnostic(code: &str, message: &str, source_reference: Option<String>) -> DerivationDiagnostic {
    DerivationDiagnostic {
        code: code.to_owned(),
        message: message.to_owned(),
        source_reference,
    }
}

fn core_error(error: CoreError) -> DerivationError {
    DerivationError {
        code: error.code,
        message: error.message,
    }
}

fn contract_error() -> DerivationError {
    DerivationError {
        code: "project_core_contract_invalid",
        message: "A resposta do Project Core não corresponde ao contrato esperado.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemoryFilter, MemoryStore, ProjectFactCoverage};
    use std::sync::atomic::{AtomicU64, Ordering};

    const REVISION: &str =
        "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const PROJECT: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    static NEXT_IMPORT_DIR: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn map_fact_keeps_revision_origin_parent_and_evidence_hash() {
        let map = serde_json::json!({
            "id": 2,
            "name": "Brian's House",
            "parent_id": 1,
            "node_type": "map",
            "width": 30,
            "height": 20
        });
        let record = make_record(
            REVISION,
            MemoryEntityKind::Place,
            map_title(&map, 2),
            "map:2",
            &map,
            map_parent_reference(&map, &BTreeSet::from([1, 2])),
        )
        .unwrap()
        .unwrap();
        assert_eq!(record.title, "Brian's House");
        assert_eq!(record.origin_reference, "map:2");
        assert_eq!(record.project_revision, REVISION);
        assert!(
            record
                .evidence_sha256
                .as_deref()
                .is_some_and(|hash| hash.len() == 71)
        );
        assert_eq!(record.references[0].target_id, "1");
    }

    #[test]
    fn event_conditions_become_only_verified_project_references() {
        let event = serde_json::json!({
            "map_id": 2,
            "id": 11,
            "name": "Guardião",
            "page_details": [{
                "condition": {
                    "switch_a_id": 7,
                    "switch_b_id": null,
                    "variable_id": 3,
                    "actor_id": 4
                }
            }]
        });
        let mut diagnostics = Vec::new();
        let (references, switches, variables, actors) = condition_references(
            &event,
            2,
            &BTreeSet::from([7]),
            &BTreeSet::from([3]),
            &BTreeSet::from([4]),
            &mut diagnostics,
            "map:2/event:11",
        );
        assert_eq!((switches, variables, actors), (1, 1, 1));
        assert!(diagnostics.is_empty());
        assert_eq!(references.len(), 4);
        assert!(references.contains(&reference(MemoryReferenceKind::ProjectSwitch, "7".into())));
        assert!(references.contains(&reference(MemoryReferenceKind::ProjectVariable, "3".into())));
        assert!(references.contains(&reference(MemoryReferenceKind::Actor, "4".into())));
    }

    #[test]
    fn event_condition_with_missing_id_is_diagnostic_and_not_linked() {
        let event = serde_json::json!({
            "page_details": [{"condition": {"switch_a_id": 9}}]
        });
        let mut diagnostics = Vec::new();
        let (references, switches, _, _) = condition_references(
            &event,
            2,
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &mut diagnostics,
            "map:2/event:11",
        );
        assert_eq!(switches, 0);
        assert_eq!(references.len(), 1);
        assert_eq!(diagnostics[0].code, "page_condition_reference_missing");
    }

    #[test]
    fn source_content_over_limit_is_omitted_without_truncation() {
        let source = serde_json::json!({"text": "é".repeat(MAX_CONTENT_BYTES)});
        assert!(
            make_record(
                REVISION,
                MemoryEntityKind::Event,
                "Long event".into(),
                "map:2/event:11",
                &source,
                Vec::new(),
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    #[cfg(unix)]
    fn project_fact_import_is_idempotent_and_blocks_stale_revision_replacement() {
        use std::os::unix::fs::PermissionsExt;

        let id = NEXT_IMPORT_DIR.fetch_add(1, Ordering::Relaxed);
        let directory =
            std::env::temp_dir().join(format!("sgd-maker-fact-import-{}-{id}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut store = MemoryStore::open(directory.join("memory.sqlite3")).unwrap();
        let batch = DerivedProjectFacts {
            project_id: ProjectId::parse(PROJECT).unwrap(),
            project_revision: REVISION.into(),
            coverage: ProjectFactCoverage {
                maps: 1,
                events: 0,
                actors: 0,
                event_commands_with_text: 0,
                page_condition_switch_references: 0,
                page_condition_variable_references: 0,
                page_condition_actor_references: 0,
                unavailable_sources: vec!["quests".into()],
            },
            diagnostics: vec![],
            records: vec![MemoryDraft {
                entity_kind: MemoryEntityKind::Place,
                title: "Brian's House".into(),
                content: "{\"id\":2,\"name\":\"Brian's House\"}".into(),
                state: MemoryState::InGameFact,
                origin: MemoryOrigin::ProjectLcf,
                origin_reference: "map:2".into(),
                project_revision: REVISION.into(),
                evidence_sha256: Some(format!("sha256:{}", "c".repeat(64))),
                references: vec![],
            }],
        };
        let mut project = store.for_project(PROJECT).unwrap();
        let first = project.import_project_facts(&batch).unwrap();
        assert_eq!((first.inserted, first.unchanged), (1, 0));
        let repeated = project.import_project_facts(&batch).unwrap();
        assert_eq!((repeated.inserted, repeated.unchanged), (0, 1));
        assert_eq!(
            project.list(crate::MemoryFilter::default()).unwrap().len(),
            1
        );

        let mut changed_references = batch.clone();
        changed_references.records[0].references =
            vec![reference(MemoryReferenceKind::ProjectMap, "1".into())];
        assert_eq!(
            project
                .import_project_facts(&changed_references)
                .unwrap_err()
                .code,
            "project_fact_source_conflict"
        );

        let mut newer_revision = batch.clone();
        newer_revision.project_revision =
            "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".into();
        for record in &mut newer_revision.records {
            record.project_revision = newer_revision.project_revision.clone();
        }
        assert_eq!(
            project
                .import_project_facts(&newer_revision)
                .unwrap_err()
                .code,
            "project_fact_revision_conflict"
        );
        drop(project);
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn reconciliation_preserves_history_and_reconciles_a_project_undo() {
        use std::os::unix::fs::PermissionsExt;

        let revision_2 = "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
        let id = NEXT_IMPORT_DIR.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "sgd-maker-fact-reconcile-{}-{id}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut store = MemoryStore::open(directory.join("memory.sqlite3")).unwrap();
        let mut project = store.for_project(PROJECT).unwrap();

        let initial = reconciliation_batch(
            REVISION,
            &[
                (MemoryEntityKind::Place, "map:2", "Brian's House"),
                (MemoryEntityKind::Event, "map:2/event:11", "First dialogue"),
                (
                    MemoryEntityKind::Event,
                    "map:2/event:12",
                    "Removed dialogue",
                ),
            ],
        );
        let first = project.reconcile_project_facts(None, &initial).unwrap();
        assert_eq!(first.invalidated_records, 0);
        assert_eq!(first.added_sources, 3);
        assert_eq!(first.unchanged_sources, 0);

        let user_decision = MemoryDraft {
            entity_kind: MemoryEntityKind::UserDecision,
            title: "Keep the northern route".into(),
            content: "The route is part of the approved story.".into(),
            state: MemoryState::Hypothesis,
            origin: MemoryOrigin::User,
            origin_reference: "user:decision-1".into(),
            project_revision: REVISION.into(),
            evidence_sha256: None,
            references: vec![],
        };
        let decision = project.insert(&user_decision).unwrap();

        let changed = reconciliation_batch(
            revision_2,
            &[
                (MemoryEntityKind::Place, "map:2", "Brian's House"),
                (
                    MemoryEntityKind::Event,
                    "map:2/event:11",
                    "Updated dialogue",
                ),
                (MemoryEntityKind::Character, "actor:1", "Brian"),
            ],
        );
        let mut invalid_refresh = changed.clone();
        invalid_refresh.records[0].references = vec![MemoryReference {
            kind: MemoryReferenceKind::MemoryRecord,
            target_id: "999999".into(),
        }];
        assert_eq!(
            project
                .reconcile_project_facts(Some(REVISION), &invalid_refresh)
                .unwrap_err()
                .code,
            "memory_reference_cross_project_or_missing"
        );
        assert_eq!(
            project
                .list(MemoryFilter {
                    state: Some(MemoryState::InGameFact),
                    limit: 100,
                    ..MemoryFilter::default()
                })
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            project
                .list(MemoryFilter {
                    state: Some(MemoryState::Stale),
                    limit: 100,
                    ..MemoryFilter::default()
                })
                .unwrap()
                .len(),
            0
        );

        let reconciled = project
            .reconcile_project_facts(Some(REVISION), &changed)
            .unwrap();
        assert_eq!(reconciled.invalidated_records, 3);
        assert_eq!(reconciled.unchanged_sources, 1);
        assert_eq!(reconciled.changed_sources, 1);
        assert_eq!(reconciled.added_sources, 1);
        assert_eq!(reconciled.removed_sources, 1);
        assert_eq!(
            project
                .list(MemoryFilter {
                    state: Some(MemoryState::InGameFact),
                    limit: 100,
                    ..MemoryFilter::default()
                })
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            project
                .list(MemoryFilter {
                    state: Some(MemoryState::Stale),
                    limit: 100,
                    ..MemoryFilter::default()
                })
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            project.get(decision.id).unwrap().unwrap().state,
            MemoryState::Hypothesis
        );

        let failure = project
            .reconcile_project_facts(Some(REVISION), &changed)
            .unwrap_err();
        assert_eq!(failure.code, "project_fact_previous_revision_mismatch");
        assert_eq!(
            project
                .list(MemoryFilter {
                    state: Some(MemoryState::InGameFact),
                    limit: 100,
                    ..MemoryFilter::default()
                })
                .unwrap()
                .len(),
            3
        );

        // Reconcile a Project Core refresh back to the exact prior snapshot, as after Undo.
        let undone = project
            .reconcile_project_facts(Some(revision_2), &initial)
            .unwrap();
        assert_eq!(undone.project_revision, REVISION);
        assert_eq!(undone.invalidated_records, 3);
        assert_eq!(undone.unchanged_sources, 1);
        assert_eq!(undone.changed_sources, 1);
        assert_eq!(undone.added_sources, 1);
        assert_eq!(undone.removed_sources, 1);
        assert_eq!(
            project
                .list(MemoryFilter {
                    state: Some(MemoryState::InGameFact),
                    limit: 100,
                    ..MemoryFilter::default()
                })
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            project
                .list(MemoryFilter {
                    state: Some(MemoryState::Stale),
                    limit: 100,
                    ..MemoryFilter::default()
                })
                .unwrap()
                .len(),
            6
        );
        assert_eq!(
            project.get(decision.id).unwrap().unwrap().state,
            MemoryState::Hypothesis
        );

        drop(project);
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    fn reconciliation_batch(
        revision: &str,
        facts: &[(MemoryEntityKind, &str, &str)],
    ) -> DerivedProjectFacts {
        DerivedProjectFacts {
            project_id: ProjectId::parse(PROJECT).unwrap(),
            project_revision: revision.into(),
            coverage: ProjectFactCoverage {
                maps: facts
                    .iter()
                    .filter(|(kind, _, _)| *kind == MemoryEntityKind::Place)
                    .count(),
                events: facts
                    .iter()
                    .filter(|(kind, _, _)| *kind == MemoryEntityKind::Event)
                    .count(),
                actors: facts
                    .iter()
                    .filter(|(kind, _, _)| *kind == MemoryEntityKind::Character)
                    .count(),
                event_commands_with_text: 0,
                page_condition_switch_references: 0,
                page_condition_variable_references: 0,
                page_condition_actor_references: 0,
                unavailable_sources: vec![],
            },
            diagnostics: vec![],
            records: facts
                .iter()
                .map(|(entity_kind, source, text)| MemoryDraft {
                    entity_kind: *entity_kind,
                    title: (*text).into(),
                    content: serde_json::json!({"text": text}).to_string(),
                    state: MemoryState::InGameFact,
                    origin: MemoryOrigin::ProjectLcf,
                    origin_reference: (*source).into(),
                    project_revision: revision.into(),
                    evidence_sha256: Some(format!(
                        "sha256:{:x}",
                        Sha256::digest(serde_json::json!({"text": text}).to_string().as_bytes())
                    )),
                    references: vec![],
                })
                .collect(),
        }
    }

    #[test]
    #[cfg(unix)]
    fn ambiguous_legacy_lcf_sources_are_preserved_and_rejected() {
        use std::os::unix::fs::PermissionsExt;

        let id = NEXT_IMPORT_DIR.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "sgd-maker-ambiguous-fact-import-{}-{id}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut store = MemoryStore::open(directory.join("memory.sqlite3")).unwrap();
        let batch = DerivedProjectFacts {
            project_id: ProjectId::parse(PROJECT).unwrap(),
            project_revision: REVISION.into(),
            coverage: ProjectFactCoverage {
                maps: 1,
                events: 0,
                actors: 0,
                event_commands_with_text: 0,
                page_condition_switch_references: 0,
                page_condition_variable_references: 0,
                page_condition_actor_references: 0,
                unavailable_sources: vec![],
            },
            diagnostics: vec![],
            records: vec![MemoryDraft {
                entity_kind: MemoryEntityKind::Place,
                title: "Brian's House".into(),
                content: "{\"id\":2}".into(),
                state: MemoryState::InGameFact,
                origin: MemoryOrigin::ProjectLcf,
                origin_reference: "map:2".into(),
                project_revision: REVISION.into(),
                evidence_sha256: Some(format!("sha256:{}", "c".repeat(64))),
                references: vec![],
            }],
        };
        let mut project = store.for_project(PROJECT).unwrap();
        project.insert(&batch.records[0]).unwrap();
        project.insert(&batch.records[0]).unwrap();

        assert_eq!(
            project.import_project_facts(&batch).unwrap_err().code,
            "project_fact_source_ambiguous"
        );
        assert_eq!(
            project.list(crate::MemoryFilter::default()).unwrap().len(),
            2
        );

        drop(project);
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    #[ignore = "fixture local QA; define SGD_MAKER_R09_QA_PROJECT to run read-only derivation"]
    fn derives_revision_bound_facts_from_local_qa_project() {
        let path = std::env::var_os("SGD_MAKER_R09_QA_PROJECT")
            .expect("SGD_MAKER_R09_QA_PROJECT deve apontar à fixture QA existente");
        let path = std::fs::canonicalize(path).unwrap();
        let home = std::env::var_os("HOME").expect("HOME disponível");
        let approved_root = std::fs::canonicalize(
            std::path::PathBuf::from(home).join(".local/share/sgd-maker/qa-fixtures"),
        )
        .unwrap();
        assert!(
            path.starts_with(&approved_root),
            "fixture fora da raiz QA autorizada"
        );

        let project = ProjectSession::open(&path).unwrap();
        let derived = derive_project_facts(&project).unwrap();
        assert!(!derived.records.is_empty());
        assert!(derived.coverage.maps > 0);
        assert!(derived.coverage.events > 0);
        assert!(derived.coverage.actors > 0);
        assert!(derived.coverage.event_commands_with_text > 0);
        assert!(derived.records.iter().all(|record| {
            record.project_revision == project.project_revision()
                && record.state == MemoryState::InGameFact
                && record.origin == MemoryOrigin::ProjectLcf
                && record.evidence_sha256.is_some()
        }));
        let refreshed = project.refresh().unwrap();
        assert_eq!(refreshed.project_revision(), derived.project_revision);
        use std::os::unix::fs::PermissionsExt;
        let import_dir = std::env::temp_dir().join(format!(
            "sgd-maker-r09-live-import-{}-{}",
            std::process::id(),
            NEXT_IMPORT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&import_dir).unwrap();
        std::fs::set_permissions(&import_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let database = import_dir.join("memory.sqlite3");
        let mut store = MemoryStore::open(&database).unwrap();
        let mut memory = store.for_project(derived.project_id.as_str()).unwrap();
        let imported = memory.import_project_facts(&derived).unwrap();
        assert_eq!(imported.inserted, derived.records.len());
        assert_eq!(imported.unchanged, 0);
        let repeated = memory.import_project_facts(&derived).unwrap();
        assert_eq!(repeated.inserted, 0);
        assert_eq!(repeated.unchanged, derived.records.len());
        drop(memory);
        drop(store);
        let mut store = MemoryStore::open(&database).unwrap();
        let persisted = store
            .for_project(derived.project_id.as_str())
            .unwrap()
            .list(crate::MemoryFilter {
                limit: crate::MAX_PAGE_SIZE,
                ..crate::MemoryFilter::default()
            })
            .unwrap();
        assert_eq!(persisted.len(), derived.records.len());
        drop(store);
        std::fs::remove_dir_all(import_dir).unwrap();
        println!(
            "R09 QA index: revision={}, maps={}, events={}, actors={}, command_texts={}, records={}, diagnostics={}, persisted={}",
            derived.project_revision,
            derived.coverage.maps,
            derived.coverage.events,
            derived.coverage.actors,
            derived.coverage.event_commands_with_text,
            derived.records.len(),
            derived.diagnostics.len(),
            persisted.len(),
        );
    }
}
