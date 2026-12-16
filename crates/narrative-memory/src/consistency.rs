use crate::project_index::{DerivationError, verify_snapshot_envelope};
use crate::{MemoryEntityKind, MemoryOrigin, MemoryRecord, MemoryReferenceKind, MemoryState};
use serde::Serialize;
use sgd_maker_project_core::ProjectSession;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsistencySeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConsistencyDiagnostic {
    pub code: String,
    pub severity: ConsistencySeverity,
    pub record_id: Option<i64>,
    pub origin_reference: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryConsistencyReport {
    pub project_id: String,
    pub project_revision: String,
    pub scanned_records: usize,
    pub current_project_facts: usize,
    pub older_project_facts: usize,
    pub diagnostics: Vec<ConsistencyDiagnostic>,
}

/// Checks stored memory against one consistent Project Core snapshot.
/// It reports deterministic reference and duplicate-claim issues only; it does
/// not mutate memory or infer contradictions from free-form prose.
pub fn check_memory_consistency(
    project: &ProjectSession,
    records: &[MemoryRecord],
) -> Result<MemoryConsistencyReport, DerivationError> {
    let inspected = project.project_inspect().map_err(|error| DerivationError {
        code: error.code,
        message: error.message,
    })?;
    verify_snapshot_envelope(&inspected, project)?;
    let context = project
        .proposal_context_index()
        .map_err(|error| DerivationError {
            code: error.code,
            message: error.message,
        })?;
    if context.status != "ok" {
        return Err(DerivationError {
            code: "project_index_unavailable",
            message: "O índice semântico do Project Core não está completo.".to_owned(),
        });
    }
    if records
        .iter()
        .any(|record| record.project_id.as_str() != project.project_id())
    {
        return Err(DerivationError {
            code: "memory_project_mismatch",
            message: "A memória contém registros de outro projeto.".to_owned(),
        });
    }

    let maps = context.maps.keys().copied().collect::<BTreeSet<_>>();
    let actors = context.actor_ids.iter().copied().collect::<BTreeSet<_>>();
    let switches = context.switch_ids.iter().copied().collect::<BTreeSet<_>>();
    let variables = context
        .variable_ids
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let events = context
        .events
        .iter()
        .map(|event| (event.map_id, event.id))
        .collect::<BTreeSet<_>>();
    let report = analyze_records(
        project.project_id(),
        project.project_revision(),
        records,
        &maps,
        &events,
        &actors,
        &switches,
        &variables,
    );
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn analyze_records(
    project_id: &str,
    project_revision: &str,
    records: &[MemoryRecord],
    maps: &BTreeSet<u32>,
    events: &BTreeSet<(u32, u32)>,
    actors: &BTreeSet<u32>,
    switches: &BTreeSet<u32>,
    variables: &BTreeSet<u32>,
) -> MemoryConsistencyReport {
    let ids = records
        .iter()
        .map(|record| record.id)
        .collect::<BTreeSet<_>>();
    let quest_ids = records
        .iter()
        .filter(|record| record.entity_kind == MemoryEntityKind::Quest)
        .flat_map(|record| [record.id.to_string(), record.origin_reference.clone()])
        .collect::<BTreeSet<_>>();
    let mut diagnostics = Vec::new();
    let mut current_project_facts = 0;
    let mut older_project_facts = 0;
    let mut source_claims = BTreeMap::<(String, String, String), (i64, String)>::new();
    let mut narrative_claims =
        BTreeMap::<(String, String, String, String), (i64, String, String)>::new();

    for record in records {
        if record.origin == MemoryOrigin::ProjectLcf && record.state == MemoryState::InGameFact {
            if record.project_revision == project_revision {
                current_project_facts += 1;
            } else {
                older_project_facts += 1;
                diagnostics.push(ConsistencyDiagnostic {
                    code: "project_fact_revision_mismatch".into(),
                    severity: ConsistencySeverity::Warning,
                    record_id: Some(record.id),
                    origin_reference: Some(record.origin_reference.clone()),
                    message: "Fato derivado de uma revisão anterior; reconciliação explícita é necessária.".into(),
                });
            }
            check_lcf_source(record, maps, events, actors, &mut diagnostics);
        }

        for reference in &record.references {
            if record.origin == MemoryOrigin::ProjectLcf && record.state == MemoryState::Stale {
                continue;
            }
            let resolved = match reference.kind {
                MemoryReferenceKind::MemoryRecord => reference
                    .target_id
                    .parse::<i64>()
                    .is_ok_and(|id| ids.contains(&id)),
                MemoryReferenceKind::ProjectMap => reference
                    .target_id
                    .parse::<u32>()
                    .is_ok_and(|id| maps.contains(&id)),
                MemoryReferenceKind::ProjectEvent => parse_event_reference(&reference.target_id)
                    .is_some_and(|id| events.contains(&id)),
                MemoryReferenceKind::ProjectSwitch => reference
                    .target_id
                    .parse::<u32>()
                    .is_ok_and(|id| switches.contains(&id)),
                MemoryReferenceKind::ProjectVariable => reference
                    .target_id
                    .parse::<u32>()
                    .is_ok_and(|id| variables.contains(&id)),
                MemoryReferenceKind::Actor => reference
                    .target_id
                    .parse::<u32>()
                    .is_ok_and(|id| actors.contains(&id)),
                MemoryReferenceKind::Quest => quest_ids.contains(&reference.target_id),
            };
            if !resolved {
                diagnostics.push(ConsistencyDiagnostic {
                    code: "memory_reference_unresolved".into(),
                    severity: ConsistencySeverity::Error,
                    record_id: Some(record.id),
                    origin_reference: Some(record.origin_reference.clone()),
                    message: format!(
                        "A referência {:?} para '{}' não existe no snapshot/projeto de memória.",
                        reference.kind, reference.target_id
                    ),
                });
            }
        }

        if record.state == MemoryState::Stale || record.state == MemoryState::Rejected {
            continue;
        }
        let source_key = (
            record.entity_kind.as_db().to_owned(),
            record.origin_reference.clone(),
            record.project_revision.clone(),
        );
        if let Some((prior_id, prior_content)) = source_claims.get(&source_key) {
            if prior_content != &record.content {
                diagnostics.push(ConsistencyDiagnostic {
                    code: "conflicting_source_claims".into(),
                    severity: ConsistencySeverity::Warning,
                    record_id: Some(record.id),
                    origin_reference: Some(record.origin_reference.clone()),
                    message: format!(
                        "Registros ativos {prior_id} e {} atribuem conteúdos diferentes à mesma fonte e revisão.",
                        record.id
                    ),
                });
            }
        } else {
            source_claims.insert(source_key, (record.id, record.content.clone()));
        }

        if matches!(
            record.entity_kind,
            MemoryEntityKind::WorldHistory | MemoryEntityKind::Relationship
        ) {
            let mut refs = record
                .references
                .iter()
                .map(|reference| format!("{}:{}", reference.kind.as_db(), reference.target_id))
                .collect::<Vec<_>>();
            refs.sort();
            let key = (
                record.entity_kind.as_db().to_owned(),
                record.title.trim().to_lowercase(),
                refs.join("|"),
                record.project_revision.clone(),
            );
            if let Some((prior_id, prior_content, prior_origin)) = narrative_claims.get(&key) {
                if prior_content != &record.content && prior_origin != &record.origin_reference {
                    diagnostics.push(ConsistencyDiagnostic {
                        code: "potential_narrative_conflict".into(),
                        severity: ConsistencySeverity::Warning,
                        record_id: Some(record.id),
                        origin_reference: Some(record.origin_reference.clone()),
                        message: format!(
                            "Registros ativos {prior_id} e {} descrevem o mesmo histórico/relacionamento com conteúdos diferentes; revisão humana necessária.",
                            record.id
                        ),
                    });
                }
            } else {
                narrative_claims.insert(
                    key,
                    (
                        record.id,
                        record.content.clone(),
                        record.origin_reference.clone(),
                    ),
                );
            }
        }
    }

    MemoryConsistencyReport {
        project_id: project_id.to_owned(),
        project_revision: project_revision.to_owned(),
        scanned_records: records.len(),
        current_project_facts,
        older_project_facts,
        diagnostics,
    }
}

fn check_lcf_source(
    record: &MemoryRecord,
    maps: &BTreeSet<u32>,
    events: &BTreeSet<(u32, u32)>,
    actors: &BTreeSet<u32>,
    diagnostics: &mut Vec<ConsistencyDiagnostic>,
) {
    let resolved = match record.entity_kind {
        MemoryEntityKind::Place => record
            .origin_reference
            .strip_prefix("map:")
            .and_then(|id| id.parse::<u32>().ok())
            .is_some_and(|id| maps.contains(&id)),
        MemoryEntityKind::Event => {
            parse_event_reference(&record.origin_reference).is_some_and(|id| events.contains(&id))
        }
        MemoryEntityKind::Character => record
            .origin_reference
            .strip_prefix("actor:")
            .and_then(|id| id.parse::<u32>().ok())
            .is_some_and(|id| actors.contains(&id)),
        _ => true,
    };
    if !resolved {
        diagnostics.push(ConsistencyDiagnostic {
            code: "project_lcf_source_unresolved".into(),
            severity: ConsistencySeverity::Error,
            record_id: Some(record.id),
            origin_reference: Some(record.origin_reference.clone()),
            message: "A fonte LCF não existe no índice semântico da revisão atual.".into(),
        });
    }
}

fn parse_event_reference(value: &str) -> Option<(u32, u32)> {
    let (map, event) = if let Some(value) = value.strip_prefix("map:") {
        value
            .split_once("/event:")
            .or_else(|| value.split_once(":event:"))?
    } else {
        value
            .split_once(":event:")
            .or_else(|| value.split_once(':'))?
    };
    Some((map.parse().ok()?, event.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemoryReference, ProjectId};

    const PROJECT: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const REVISION: &str =
        "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn record(id: i64, kind: MemoryEntityKind, source: &str, content: &str) -> MemoryRecord {
        MemoryRecord {
            id,
            project_id: ProjectId::parse(PROJECT).unwrap(),
            entity_kind: kind,
            title: "A claim".into(),
            content: content.into(),
            state: MemoryState::InGameFact,
            origin: MemoryOrigin::ProjectLcf,
            origin_reference: source.into(),
            project_revision: REVISION.into(),
            evidence_sha256: None,
            references: Vec::new(),
            created_at_unix_ms: 1,
            updated_at_unix_ms: 1,
        }
    }

    #[test]
    fn detects_missing_locations_events_and_quest_links() {
        let mut place = record(1, MemoryEntityKind::Place, "map:99", "{}");
        place.references.push(MemoryReference {
            kind: MemoryReferenceKind::ProjectEvent,
            target_id: "2:77".into(),
        });
        place.references.push(MemoryReference {
            kind: MemoryReferenceKind::Quest,
            target_id: "quest-404".into(),
        });
        let report = analyze_records(
            PROJECT,
            REVISION,
            &[place],
            &BTreeSet::from([2]),
            &BTreeSet::from([(2, 11)]),
            &BTreeSet::from([1]),
            &BTreeSet::from([3]),
            &BTreeSet::from([4]),
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "project_lcf_source_unresolved" })
        );
        assert_eq!(
            report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.code == "memory_reference_unresolved")
                .count(),
            2
        );
    }

    #[test]
    fn detects_old_facts_and_explicit_same_source_conflicts() {
        let current = record(
            1,
            MemoryEntityKind::Event,
            "map:2/event:11",
            "{\"text\":\"A\"}",
        );
        let conflicting = record(
            3,
            MemoryEntityKind::Event,
            "map:2/event:11",
            "{\"text\":\"C\"}",
        );
        let mut old = current.clone();
        old.id = 2;
        old.content = "{\"text\":\"B\"}".into();
        old.project_revision =
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".into();
        let report = analyze_records(
            PROJECT,
            REVISION,
            &[current, old, conflicting],
            &BTreeSet::from([2]),
            &BTreeSet::from([(2, 11)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert_eq!(report.current_project_facts, 2);
        assert_eq!(report.older_project_facts, 1);
        assert_eq!(
            report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.code == "project_fact_revision_mismatch")
                .count(),
            1
        );
        assert_eq!(
            report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.code == "conflicting_source_claims")
                .count(),
            1
        );
    }

    #[test]
    fn explicitly_stale_project_facts_do_not_conflict_with_current_snapshot() {
        let mut stale = record(
            1,
            MemoryEntityKind::Event,
            "map:99/event:404",
            "{\"text\":\"historical\"}",
        );
        stale.state = MemoryState::Stale;
        stale.project_revision =
            "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".into();
        stale.references.push(MemoryReference {
            kind: MemoryReferenceKind::ProjectMap,
            target_id: "99".into(),
        });

        let report = analyze_records(
            PROJECT,
            REVISION,
            &[stale],
            &BTreeSet::from([2]),
            &BTreeSet::from([(2, 11)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );

        assert_eq!(report.current_project_facts, 0);
        assert_eq!(report.older_project_facts, 0);
        assert!(report.diagnostics.is_empty());
    }

    #[test]
    fn reports_potential_relationship_conflicts_without_mutating_records() {
        let mut first = record(1, MemoryEntityKind::Relationship, "notes:1", "friends");
        first.title = "Brian and Mara".into();
        first.origin = MemoryOrigin::User;
        first.references = vec![MemoryReference {
            kind: MemoryReferenceKind::Actor,
            target_id: "1".into(),
        }];
        let mut second = first.clone();
        second.id = 2;
        second.origin_reference = "notes:2".into();
        second.content = "rivals".into();
        let before = vec![first.clone(), second.clone()];
        let report = analyze_records(
            PROJECT,
            REVISION,
            &[first.clone(), second.clone()],
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::from([1]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "potential_narrative_conflict")
        );
        assert_eq!(before, [first, second]);
    }
}
