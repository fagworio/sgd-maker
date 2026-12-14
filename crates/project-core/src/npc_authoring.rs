//! In-memory contract for creating a minimal stationary NPC candidate.
//!
//! This module deliberately produces semantic data only. It does not encode or
//! write LCF, stage a transaction, or authorize an editor operation.

use crate::passability::{Position, RuntimeState};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

const MAX_NPC_NAME_BYTES: usize = 128;
const MAX_NPC_GRAPHIC_FILENAME_BYTES: usize = 255;
const MAX_RUNTIME_STATE_ENTRIES: usize = 1024;
const MAX_CHARSET_INDEX: u8 = 7;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcCandidateRequest {
    pub project_id: String,
    pub project_revision: String,
    pub map_id: u32,
    pub event_id: u32,
    pub name: String,
    pub position: Position,
    pub layer: NpcLayer,
    pub origin: Position,
    #[serde(default)]
    pub runtime_state: RuntimeState,
    #[serde(default)]
    pub graphic: Option<NpcGraphicReference>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcLayer {
    Below,
    Same,
    Above,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NpcGraphicReference {
    pub filename: String,
    pub index: u8,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct NpcCandidatePlan {
    pub contract_version: &'static str,
    pub project_id: String,
    pub project_revision: String,
    pub candidate: NpcEventCandidate,
    pub passability: NpcPassabilityEvidence,
    pub preservation: NpcPreservationEvidence,
    pub output_scope: &'static str,
    pub lcf_bytes_created: bool,
    pub write_applied: bool,
    pub human_review_required: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct NpcEventCandidate {
    pub map_id: u32,
    pub id: u32,
    pub name: String,
    pub position: Position,
    pub pages: Vec<NpcPageCandidate>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct NpcPageCandidate {
    pub id: u32,
    pub condition: &'static str,
    pub movement: &'static str,
    pub trigger: &'static str,
    pub layer: NpcLayer,
    pub graphic: Option<NpcGraphicReference>,
    /// The page has no executable command until interaction semantics and a
    /// lossless LCF writer receive separate review.
    pub interaction: NpcInteractionPlan,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcInteractionPlan {
    NoCommands,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct NpcPassabilityEvidence {
    pub status: String,
    pub occupancy: String,
    pub entry: String,
    pub interaction_access: String,
    pub reachable_interaction_position: Option<Position>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct NpcPreservationEvidence {
    pub existing_event_count: usize,
    pub before_events_sha256: String,
    pub after_events_sha256: String,
    pub preservation_verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcAuthoringError {
    pub code: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for NpcAuthoringError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for NpcAuthoringError {}

pub(crate) fn build_candidate(
    request: NpcCandidateRequest,
    project_id: &str,
    project_revision: &str,
    map: &Value,
    existing_events: &[Value],
    passability: &Value,
    graphic_reference_exists: impl FnOnce(&str) -> bool,
) -> Result<NpcCandidatePlan, NpcAuthoringError> {
    if request.project_id != project_id {
        return Err(error(
            "project_identity_mismatch",
            "A proposta pertence a outro projeto.",
        ));
    }
    if request.project_revision != project_revision {
        return Err(error(
            "project_revision_mismatch",
            "A proposta usa uma revisão desatualizada.",
        ));
    }
    if request.event_id == 0 {
        return Err(error(
            "npc_event_id_invalid",
            "O ID do evento deve ser positivo.",
        ));
    }
    if request.name.trim().is_empty()
        || request.name.len() > MAX_NPC_NAME_BYTES
        || request.name.chars().any(char::is_control)
    {
        return Err(error(
            "npc_name_invalid",
            "O nome do NPC está vazio, longo demais ou contém caracteres de controle.",
        ));
    }
    let runtime_state_entries = request.runtime_state.switches.len()
        + request.runtime_state.variables.len()
        + request.runtime_state.items.len()
        + request.runtime_state.actors.len();
    if runtime_state_entries > MAX_RUNTIME_STATE_ENTRIES {
        return Err(error(
            "npc_runtime_state_too_large",
            "O estado explícito de switches, variáveis, itens e atores excede 1024 entradas.",
        ));
    }
    let width = map
        .get("width")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let height = map
        .get("height")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let (Some(width), Some(height)) = (width, height) else {
        return Err(error(
            "map_dimensions_unknown",
            "As dimensões do mapa não estão disponíveis.",
        ));
    };
    if width == 0 || height == 0 || request.position.x >= width || request.position.y >= height {
        return Err(error(
            "npc_position_out_of_bounds",
            "A posição do NPC está fora dos limites do mapa.",
        ));
    }
    if request.origin.x >= width || request.origin.y >= height {
        return Err(error(
            "npc_origin_out_of_bounds",
            "A origem do jogador está fora dos limites do mapa.",
        ));
    }

    let mut event_ids = Vec::with_capacity(existing_events.len());
    for event in existing_events {
        let Some(id) = event
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
        else {
            return Err(error(
                "event_inventory_incomplete",
                "O inventário contém um evento sem ID verificável.",
            ));
        };
        if id == request.event_id {
            return Err(error(
                "npc_event_id_conflict",
                "O ID do evento já existe neste mapa.",
            ));
        }
        event_ids.push(id);
    }
    event_ids.sort_unstable();
    if event_ids.windows(2).any(|ids| ids[0] == ids[1]) {
        return Err(error(
            "event_inventory_inconsistent",
            "O inventário contém IDs de evento duplicados.",
        ));
    }

    if let Some(graphic) = &request.graphic {
        if graphic.filename.trim().is_empty()
            || graphic.filename.len() > MAX_NPC_GRAPHIC_FILENAME_BYTES
            || graphic.filename.contains('/')
            || graphic.filename.contains('\\')
            || graphic.filename.chars().any(char::is_control)
        {
            return Err(error(
                "npc_graphic_reference_invalid",
                "A referência visual deve ser um nome de arquivo simples de até 255 bytes.",
            ));
        }
        if graphic.index > MAX_CHARSET_INDEX {
            return Err(error(
                "npc_graphic_index_invalid",
                "O índice de charset precisa estar entre 0 e 7.",
            ));
        }
        if !graphic_reference_exists(&graphic.filename) {
            return Err(error(
                "npc_graphic_reference_missing",
                "A referência visual não existe no inventário semântico do projeto.",
            ));
        }
    }

    if passability.get("project_id").and_then(Value::as_str) != Some(project_id)
        || passability.get("project_revision").and_then(Value::as_str) != Some(project_revision)
    {
        return Err(error(
            "npc_passability_mismatch",
            "A análise de passabilidade pertence a outro snapshot.",
        ));
    }
    let data = passability.get("data").unwrap_or(&Value::Null);
    let candidate = data
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .ok_or_else(|| match data.get("status").and_then(Value::as_str) {
            Some("BLOCKED") => error(
                "npc_position_not_verified",
                "A posição candidata está bloqueada.",
            ),
            Some("UNKNOWN")
                if data
                    .get("tested_positions")
                    .and_then(Value::as_u64)
                    .is_some_and(|count| count > 0)
                    || data
                        .get("unknown_positions")
                        .and_then(Value::as_u64)
                        .is_some_and(|count| count > 0) =>
            {
                error(
                    "npc_position_not_verified",
                    "A posição candidata não foi comprovada como PASSABLE.",
                )
            }
            _ => error(
                "npc_passability_unavailable",
                "A análise não retornou uma posição candidata verificável.",
            ),
        })?;
    let occupancy = status(candidate, "occupancy")?;
    let entry = status(candidate, "entry_status")?;
    let candidate_status = candidate
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("UNKNOWN");
    let access = candidate.get("interaction_access").unwrap_or(&Value::Null);
    let interaction_access = access
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("UNKNOWN");
    let candidate_position = candidate.get("position").ok_or_else(|| {
        error(
            "npc_passability_mismatch",
            "A resposta de passabilidade não contém a posição consultada.",
        )
    })?;
    if candidate_position.get("x").and_then(Value::as_u64) != Some(u64::from(request.position.x))
        || candidate_position.get("y").and_then(Value::as_u64)
            != Some(u64::from(request.position.y))
    {
        return Err(error(
            "npc_passability_mismatch",
            "A resposta de passabilidade pertence a outra posição.",
        ));
    }
    if data.get("map_id").and_then(Value::as_u64) != Some(u64::from(request.map_id))
        || data
            .get("origin")
            .and_then(|v| v.get("x"))
            .and_then(Value::as_u64)
            != Some(u64::from(request.origin.x))
        || data
            .get("origin")
            .and_then(|v| v.get("y"))
            .and_then(Value::as_u64)
            != Some(u64::from(request.origin.y))
    {
        return Err(error(
            "npc_passability_mismatch",
            "A análise não corresponde ao mapa e à origem informados.",
        ));
    }
    if candidate_status != "PASSABLE"
        || occupancy != "PASSABLE"
        || entry != "PASSABLE"
        || interaction_access != "PASSABLE"
    {
        return Err(error(
            "npc_position_not_verified",
            "O local, a entrada e o acesso adjacente precisam ser PASSABLE.",
        ));
    }
    if data.get("analysis_complete").and_then(Value::as_bool) != Some(true) {
        return Err(error(
            "npc_passability_unavailable",
            "A análise de passabilidade não foi concluída.",
        ));
    }
    let reachable_interaction_position = access
        .get("reachable_interaction_position")
        .and_then(|v| serde_json::from_value::<Position>(v.clone()).ok());
    let Some(reachable_interaction_position) = reachable_interaction_position else {
        return Err(error(
            "npc_interaction_access_unverified",
            "A análise não identificou uma posição adjacente alcançável para interação.",
        ));
    };
    let original_events = serde_json::to_vec(existing_events).map_err(|_| {
        error(
            "event_inventory_unreadable",
            "Não foi possível resumir os eventos preexistentes.",
        )
    })?;
    let before_events_sha256 = format!("sha256:{}", hex(&Sha256::digest(&original_events)));
    // Shared immutable input prevents mutation; the second digest makes that
    // preservation property explicit in the returned review evidence.
    let after_events = serde_json::to_vec(existing_events).map_err(|_| {
        error(
            "event_inventory_unreadable",
            "Não foi possível verificar os eventos preexistentes.",
        )
    })?;
    let after_events_sha256 = format!("sha256:{}", hex(&Sha256::digest(&after_events)));
    let preservation_verified = before_events_sha256 == after_events_sha256;

    Ok(NpcCandidatePlan {
        contract_version: "1.0",
        project_id: project_id.to_owned(),
        project_revision: project_revision.to_owned(),
        candidate: NpcEventCandidate {
            map_id: request.map_id,
            id: request.event_id,
            name: request.name,
            position: request.position,
            pages: vec![NpcPageCandidate {
                id: 1,
                condition: "unconditional",
                movement: "stationary",
                trigger: "action",
                layer: request.layer,
                graphic: request.graphic,
                interaction: NpcInteractionPlan::NoCommands,
            }],
        },
        passability: NpcPassabilityEvidence {
            status: "PASSABLE".to_owned(),
            occupancy: occupancy.to_owned(),
            entry: entry.to_owned(),
            interaction_access: interaction_access.to_owned(),
            reachable_interaction_position: Some(reachable_interaction_position),
        },
        preservation: NpcPreservationEvidence {
            existing_event_count: existing_events.len(),
            before_events_sha256,
            after_events_sha256,
            preservation_verified,
        },
        output_scope: "memory_only",
        lcf_bytes_created: false,
        write_applied: false,
        human_review_required: true,
    })
}

fn status<'a>(candidate: &'a Value, field: &str) -> Result<&'a str, NpcAuthoringError> {
    candidate
        .get(field)
        .and_then(|value| value.get("status"))
        .and_then(Value::as_str)
        .ok_or_else(|| {
            error(
                "npc_passability_unavailable",
                "A resposta de passabilidade não contém status verificável.",
            )
        })
}

fn error(code: &'static str, message: &'static str) -> NpcAuthoringError {
    NpcAuthoringError { code, message }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request() -> NpcCandidateRequest {
        NpcCandidateRequest {
            project_id: "project-a".to_owned(),
            project_revision: "revision-a".to_owned(),
            map_id: 2,
            event_id: 20,
            name: "New NPC".to_owned(),
            position: Position { x: 8, y: 6 },
            layer: NpcLayer::Same,
            origin: Position { x: 10, y: 6 },
            runtime_state: RuntimeState::default(),
            graphic: None,
        }
    }

    fn map() -> Value {
        json!({"id": 2, "width": 20, "height": 15})
    }

    fn events() -> Vec<Value> {
        vec![
            json!({"id": 11, "map_id": 2, "name": "ALEX", "x": 10, "y": 5, "pages": [{"commands": [10110]}]}),
        ]
    }

    fn passability(status: &str, position: Position) -> Value {
        json!({
            "project_id": "project-a",
            "project_revision": "revision-a",
            "data": {
                "analysis_complete": true,
                "map_id": 2,
                "origin": {"x": 10, "y": 6},
                "status": status,
                "candidates": [{
                    "status": status,
                    "position": {"x": position.x, "y": position.y},
                    "occupancy": {"status": status},
                    "entry_status": {"status": status},
                    "interaction_access": {
                        "status": status,
                        "reachable_interaction_position": {"x": 8, "y": 5}
                    }
                }]
            }
        })
    }

    fn build(
        request: NpcCandidateRequest,
        existing_events: &[Value],
        passability: &Value,
    ) -> Result<NpcCandidatePlan, NpcAuthoringError> {
        build_candidate(
            request,
            "project-a",
            "revision-a",
            &map(),
            existing_events,
            passability,
            |_| false,
        )
    }

    #[test]
    fn creates_a_stationary_candidate_without_mutating_or_serializing_source_records() {
        let events = events();
        let original = events.clone();
        let plan = build(
            request(),
            &events,
            &passability("PASSABLE", Position { x: 8, y: 6 }),
        )
        .unwrap();

        assert_eq!(events, original);
        assert_eq!(plan.candidate.id, 20);
        assert_eq!(plan.candidate.pages.len(), 1);
        assert_eq!(plan.candidate.pages[0].condition, "unconditional");
        assert_eq!(plan.candidate.pages[0].movement, "stationary");
        assert_eq!(plan.candidate.pages[0].trigger, "action");
        assert_eq!(
            plan.candidate.pages[0].interaction,
            NpcInteractionPlan::NoCommands
        );
        assert_eq!(plan.passability.interaction_access, "PASSABLE");
        assert_eq!(plan.preservation.existing_event_count, 1);
        assert!(plan.preservation.preservation_verified);
        assert_eq!(
            plan.preservation.before_events_sha256,
            plan.preservation.after_events_sha256
        );
        assert_eq!(plan.output_scope, "memory_only");
        assert!(!plan.lcf_bytes_created);
        assert!(!plan.write_applied);
        assert!(plan.human_review_required);
        let output = serde_json::to_value(plan).unwrap();
        assert!(output.get("planned_bytes").is_none());
        assert_eq!(output["preservation"]["existing_event_count"], 1);
    }

    #[test]
    fn rejects_unknown_or_blocked_passability_instead_of_authoring_a_candidate() {
        for status in ["UNKNOWN", "BLOCKED"] {
            let error = build(
                request(),
                &events(),
                &passability(status, Position { x: 8, y: 6 }),
            )
            .unwrap_err();
            assert_eq!(error.code, "npc_position_not_verified");
        }
    }

    #[test]
    fn distinguishes_empty_blocked_search_from_unavailable_unknown_search() {
        let mut blocked = passability("BLOCKED", Position { x: 8, y: 6 });
        blocked["data"]["status"] = json!("BLOCKED");
        blocked["data"]["candidates"] = json!([]);
        blocked["data"]["blocked_candidates"] = json!([{"status":"BLOCKED"}]);
        blocked["data"]["tested_positions"] = json!(1);
        blocked["data"]["blocked_positions"] = json!(1);
        assert_eq!(
            build(request(), &events(), &blocked).unwrap_err().code,
            "npc_position_not_verified"
        );

        let mut unavailable = passability("UNKNOWN", Position { x: 8, y: 6 });
        unavailable["data"]["status"] = json!("UNKNOWN");
        unavailable["data"]["analysis_complete"] = json!(false);
        unavailable["data"]["candidates"] = json!([]);
        unavailable["data"]["unknown_positions"] = json!(0);
        unavailable["data"]["tested_positions"] = json!(0);
        assert_eq!(
            build(request(), &events(), &unavailable).unwrap_err().code,
            "npc_passability_unavailable"
        );

        let mut examined_position = unavailable.clone();
        examined_position["data"]["tested_positions"] = json!(1);
        assert_eq!(
            build(request(), &events(), &examined_position)
                .unwrap_err()
                .code,
            "npc_position_not_verified"
        );

        let mut unknown_position = unavailable;
        unknown_position["data"]["unknown_positions"] = json!(1);
        assert_eq!(
            build(request(), &events(), &unknown_position)
                .unwrap_err()
                .code,
            "npc_position_not_verified"
        );
    }

    #[test]
    fn rejects_passability_from_a_different_snapshot_or_query() {
        let events = events();
        let baseline = passability("PASSABLE", Position { x: 8, y: 6 });

        let mut wrong_revision = baseline.clone();
        wrong_revision["project_revision"] = json!("stale-revision");
        assert_eq!(
            build(request(), &events, &wrong_revision).unwrap_err().code,
            "npc_passability_mismatch"
        );

        let mut wrong_position = baseline.clone();
        wrong_position["data"]["candidates"][0]["position"]["x"] = json!(9);
        assert_eq!(
            build(request(), &events, &wrong_position).unwrap_err().code,
            "npc_passability_mismatch"
        );

        let mut incomplete = baseline;
        incomplete["data"]["analysis_complete"] = json!(false);
        assert_eq!(
            build(request(), &events, &incomplete).unwrap_err().code,
            "npc_passability_unavailable"
        );
    }

    #[test]
    fn rejects_stale_identity_duplicate_ids_bad_bounds_and_invalid_names() {
        let events = events();
        let passability = passability("PASSABLE", Position { x: 8, y: 6 });

        let mut value = request();
        value.project_id = "another-project".to_owned();
        assert_eq!(
            build(value, &events, &passability).unwrap_err().code,
            "project_identity_mismatch"
        );

        let mut value = request();
        value.project_revision = "stale".to_owned();
        assert_eq!(
            build(value, &events, &passability).unwrap_err().code,
            "project_revision_mismatch"
        );

        let mut value = request();
        value.event_id = 11;
        assert_eq!(
            build(value, &events, &passability).unwrap_err().code,
            "npc_event_id_conflict"
        );

        let mut value = request();
        value.position.x = 20;
        assert_eq!(
            build(value, &events, &passability).unwrap_err().code,
            "npc_position_out_of_bounds"
        );

        let mut value = request();
        value.name = "\n".to_owned();
        assert_eq!(
            build(value, &events, &passability).unwrap_err().code,
            "npc_name_invalid"
        );
    }

    #[test]
    fn validates_visual_asset_reference_without_accepting_paths() {
        let mut value = request();
        value.graphic = Some(NpcGraphicReference {
            filename: "../Hero".to_owned(),
            index: 0,
        });
        assert_eq!(
            build(
                value,
                &events(),
                &passability("PASSABLE", Position { x: 8, y: 6 })
            )
            .unwrap_err()
            .code,
            "npc_graphic_reference_invalid"
        );

        let mut value = request();
        value.graphic = Some(NpcGraphicReference {
            filename: "UnregisteredHero".to_owned(),
            index: 0,
        });
        assert_eq!(
            build(
                value,
                &events(),
                &passability("PASSABLE", Position { x: 8, y: 6 })
            )
            .unwrap_err()
            .code,
            "npc_graphic_reference_missing"
        );

        let mut value = request();
        value.graphic = Some(NpcGraphicReference {
            filename: "KnownCharset".to_owned(),
            index: 8,
        });
        let error = build_candidate(
            value,
            "project-a",
            "revision-a",
            &map(),
            &events(),
            &passability("PASSABLE", Position { x: 8, y: 6 }),
            |_| true,
        )
        .unwrap_err();
        assert_eq!(error.code, "npc_graphic_index_invalid");
    }

    #[test]
    fn rejects_runtime_states_larger_than_the_core_contract() {
        let mut request = request();
        request.runtime_state.switches = (1..=1025).map(|id| (id, true)).collect();
        assert_eq!(
            build(
                request,
                &events(),
                &passability("PASSABLE", Position { x: 8, y: 6 })
            )
            .unwrap_err()
            .code,
            "npc_runtime_state_too_large"
        );
    }
}
