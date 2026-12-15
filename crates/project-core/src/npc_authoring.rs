//! In-memory contract for planning a minimal NPC candidate and its static route.
//!
//! This module deliberately produces semantic data only. It does not encode or
//! write LCF, stage a transaction, or authorize an editor operation.

use crate::lcf_lossless::{NpcMovement, NpcMovementRoute, NpcRouteCommand};
use crate::passability::{MoveDirection, Position, RuntimeState};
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
    pub movement: NpcMovement,
    #[serde(default)]
    pub movement_route: Option<NpcMovementRoute>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movement_route: Option<NpcMovementRoute>,
    pub trigger: &'static str,
    pub layer: NpcLayer,
    pub graphic: Option<NpcGraphicReference>,
    /// Candidate planning describes no executable interaction commands.
    /// Typed ChangeSet profiles add only the reviewed commands they support.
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<NpcRoutePassabilityEvidence>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct NpcRoutePassabilityEvidence {
    pub static_status: &'static str,
    pub runtime_status: &'static str,
    pub repeat: bool,
    pub skippable: bool,
    pub segments: Vec<NpcRouteSegmentEvidence>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct NpcRouteSegmentEvidence {
    pub from: Position,
    pub to: Position,
    pub direction: &'static str,
    pub status: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcRouteStep {
    pub from: Position,
    pub to: Position,
    pub direction: MoveDirection,
}

pub(crate) struct NpcCandidatePassabilityInput<'a> {
    candidate: &'a Value,
    route_edges: &'a [Value],
}

impl<'a> NpcCandidatePassabilityInput<'a> {
    pub(crate) fn new(candidate: &'a Value, route_edges: &'a [Value]) -> Self {
        Self {
            candidate,
            route_edges,
        }
    }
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
    passability_input: NpcCandidatePassabilityInput<'_>,
    graphic_reference_exists: impl FnOnce(&str) -> bool,
) -> Result<NpcCandidatePlan, NpcAuthoringError> {
    let NpcCandidatePassabilityInput {
        candidate: passability,
        route_edges: route_passability,
    } = passability_input;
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
    let route_steps = npc_route_steps(
        request.position,
        request.movement,
        request.movement_route.as_ref(),
        width,
        height,
    )?;
    let route_evidence = validate_route_passability(
        project_id,
        project_revision,
        request.map_id,
        request.movement_route.as_ref(),
        &route_steps,
        route_passability,
    )?;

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
        contract_version: "1.1",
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
                movement: movement_name(request.movement),
                movement_route: request.movement_route,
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
            route: route_evidence,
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

pub fn npc_route_steps(
    start: Position,
    movement: NpcMovement,
    route: Option<&NpcMovementRoute>,
    width: u32,
    height: u32,
) -> Result<Vec<NpcRouteStep>, NpcAuthoringError> {
    let (NpcMovement::CustomRoute, Some(route)) = (movement, route) else {
        return match (movement, route) {
            (NpcMovement::Stationary, None) => Ok(Vec::new()),
            _ => Err(error(
                "npc_movement_route_mismatch",
                "Stationary movement must omit a route, and custom_route must include one.",
            )),
        };
    };
    if !(1..=6).contains(&route.speed)
        || !(1..=8).contains(&route.frequency)
        || route.commands.is_empty()
        || route.commands.len() > 64
        || !route.commands.iter().any(is_move_command)
    {
        return Err(error(
            "npc_movement_route_invalid",
            "A custom route requires 1–64 commands, at least one cardinal move, speed 1–6 and frequency 1–8.",
        ));
    }
    let mut position = start;
    let mut steps = Vec::new();
    for command in &route.commands {
        let (direction, x, y) = match command {
            NpcRouteCommand::MoveUp => (
                MoveDirection::Up,
                Some(position.x),
                position.y.checked_sub(1),
            ),
            NpcRouteCommand::MoveRight => (
                MoveDirection::Right,
                position.x.checked_add(1),
                Some(position.y),
            ),
            NpcRouteCommand::MoveDown => (
                MoveDirection::Down,
                Some(position.x),
                position.y.checked_add(1),
            ),
            NpcRouteCommand::MoveLeft => (
                MoveDirection::Left,
                position.x.checked_sub(1),
                Some(position.y),
            ),
            NpcRouteCommand::FaceUp
            | NpcRouteCommand::FaceRight
            | NpcRouteCommand::FaceDown
            | NpcRouteCommand::FaceLeft => continue,
        };
        let (Some(x), Some(y)) = (x, y) else {
            return Err(error(
                "npc_route_out_of_bounds",
                "A cardinal movement step leaves the map bounds.",
            ));
        };
        if x >= width || y >= height {
            return Err(error(
                "npc_route_out_of_bounds",
                "A cardinal movement step leaves the map bounds.",
            ));
        }
        let next = Position { x, y };
        steps.push(NpcRouteStep {
            from: position,
            to: next,
            direction,
        });
        position = next;
    }
    if steps.is_empty() {
        return Err(error(
            "npc_movement_route_invalid",
            "A custom route must include at least one cardinal movement step.",
        ));
    }
    if route.repeat && position != start {
        return Err(error(
            "npc_route_repeat_not_closed",
            "A repeated route must return to its starting tile so each cycle has a stable path.",
        ));
    }
    Ok(steps)
}

fn is_move_command(command: &NpcRouteCommand) -> bool {
    matches!(
        command,
        NpcRouteCommand::MoveUp
            | NpcRouteCommand::MoveRight
            | NpcRouteCommand::MoveDown
            | NpcRouteCommand::MoveLeft
    )
}

fn movement_name(movement: NpcMovement) -> &'static str {
    match movement {
        NpcMovement::Stationary => "stationary",
        NpcMovement::CustomRoute => "custom_route",
    }
}

fn validate_route_passability(
    project_id: &str,
    project_revision: &str,
    map_id: u32,
    route: Option<&NpcMovementRoute>,
    steps: &[NpcRouteStep],
    results: &[Value],
) -> Result<Option<NpcRoutePassabilityEvidence>, NpcAuthoringError> {
    if route.is_none() {
        if results.is_empty() {
            return Ok(None);
        }
        return Err(error(
            "npc_route_passability_mismatch",
            "A stationary candidate cannot include movement route evidence.",
        ));
    }
    if results.len() != steps.len() {
        return Err(error(
            "npc_route_passability_unavailable",
            "Every cardinal movement step needs same-revision passability evidence.",
        ));
    }
    let mut segments = Vec::with_capacity(steps.len());
    for (step, result) in steps.iter().zip(results) {
        let data = result.get("data").unwrap_or(&Value::Null);
        let direction = direction_name(step.direction);
        let position_matches = |value: Option<&Value>, expected: Position| {
            value
                .and_then(|value| value.get("x"))
                .and_then(Value::as_u64)
                == Some(u64::from(expected.x))
                && value
                    .and_then(|value| value.get("y"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(expected.y))
        };
        if result.get("project_id").and_then(Value::as_str) != Some(project_id)
            || result.get("project_revision").and_then(Value::as_str) != Some(project_revision)
            || data.get("map_id").and_then(Value::as_u64) != Some(u64::from(map_id))
            || data.get("mode").and_then(Value::as_str) != Some("move")
            || data
                .get("details")
                .and_then(|details| details.get("direction"))
                .and_then(Value::as_str)
                != Some(direction)
            || !position_matches(data.get("from"), step.from)
            || !position_matches(data.get("to"), step.to)
        {
            return Err(error(
                "npc_route_passability_mismatch",
                "A route edge result belongs to another project, revision, map, direction or coordinate.",
            ));
        }
        if data.get("analysis_complete").and_then(Value::as_bool) != Some(true)
            || data.get("status").and_then(Value::as_str) != Some("PASSABLE")
        {
            return Err(error(
                "npc_route_not_verified",
                "Every route edge must be conclusively PASSABLE; BLOCKED and UNKNOWN are not accepted.",
            ));
        }
        segments.push(NpcRouteSegmentEvidence {
            from: step.from,
            to: step.to,
            direction,
            status: "PASSABLE",
        });
    }
    let route = route.expect("route checked above");
    Ok(Some(NpcRoutePassabilityEvidence {
        static_status: "PASSABLE",
        runtime_status: "not_simulated",
        repeat: route.repeat,
        skippable: route.skippable,
        segments,
    }))
}

fn direction_name(direction: MoveDirection) -> &'static str {
    match direction {
        MoveDirection::Up => "up",
        MoveDirection::Right => "right",
        MoveDirection::Down => "down",
        MoveDirection::Left => "left",
    }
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
            movement: NpcMovement::Stationary,
            movement_route: None,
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

    fn route_result(from: Position, to: Position, direction: &str, status: &str) -> Value {
        json!({
            "project_id": "project-a",
            "project_revision": "revision-a",
            "data": {
                "analysis_complete": true,
                "map_id": 2,
                "mode": "move",
                "details": {"direction": direction},
                "from": {"x": from.x, "y": from.y},
                "to": {"x": to.x, "y": to.y},
                "status": status
            }
        })
    }

    fn patrol_route() -> NpcMovementRoute {
        NpcMovementRoute {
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
        }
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
            NpcCandidatePassabilityInput::new(passability, &[]),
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
    fn validates_every_edge_of_a_repeating_route_in_the_same_snapshot() {
        let mut request = request();
        request.movement = NpcMovement::CustomRoute;
        request.movement_route = Some(patrol_route());
        let route_results = vec![
            route_result(
                Position { x: 8, y: 6 },
                Position { x: 9, y: 6 },
                "right",
                "PASSABLE",
            ),
            route_result(
                Position { x: 9, y: 6 },
                Position { x: 10, y: 6 },
                "right",
                "PASSABLE",
            ),
            route_result(
                Position { x: 10, y: 6 },
                Position { x: 11, y: 6 },
                "right",
                "PASSABLE",
            ),
            route_result(
                Position { x: 11, y: 6 },
                Position { x: 10, y: 6 },
                "left",
                "PASSABLE",
            ),
            route_result(
                Position { x: 10, y: 6 },
                Position { x: 9, y: 6 },
                "left",
                "PASSABLE",
            ),
            route_result(
                Position { x: 9, y: 6 },
                Position { x: 8, y: 6 },
                "left",
                "PASSABLE",
            ),
        ];
        let plan = build_candidate(
            request,
            "project-a",
            "revision-a",
            &map(),
            &events(),
            NpcCandidatePassabilityInput::new(
                &passability("PASSABLE", Position { x: 8, y: 6 }),
                &route_results,
            ),
            |_| false,
        )
        .unwrap();

        let page = &plan.candidate.pages[0];
        assert_eq!(page.movement, "custom_route");
        assert_eq!(page.movement_route.as_ref().unwrap(), &patrol_route());
        let route = plan.passability.route.as_ref().unwrap();
        assert_eq!(route.static_status, "PASSABLE");
        assert_eq!(route.runtime_status, "not_simulated");
        assert_eq!(route.segments.len(), 6);
        assert!(
            route
                .segments
                .iter()
                .all(|segment| segment.status == "PASSABLE")
        );
        assert!(plan.preservation.preservation_verified);
        assert!(!plan.write_applied);
    }

    #[test]
    fn rejects_unknown_or_mismatched_route_edges_and_non_closed_repeats() {
        let mut request = request();
        request.movement = NpcMovement::CustomRoute;
        request.movement_route = Some(patrol_route());
        let mut route_results = vec![
            route_result(
                Position { x: 8, y: 6 },
                Position { x: 9, y: 6 },
                "right",
                "PASSABLE",
            ),
            route_result(
                Position { x: 9, y: 6 },
                Position { x: 10, y: 6 },
                "right",
                "PASSABLE",
            ),
            route_result(
                Position { x: 10, y: 6 },
                Position { x: 11, y: 6 },
                "right",
                "PASSABLE",
            ),
            route_result(
                Position { x: 11, y: 6 },
                Position { x: 10, y: 6 },
                "left",
                "PASSABLE",
            ),
            route_result(
                Position { x: 10, y: 6 },
                Position { x: 9, y: 6 },
                "left",
                "PASSABLE",
            ),
            route_result(
                Position { x: 9, y: 6 },
                Position { x: 8, y: 6 },
                "left",
                "PASSABLE",
            ),
        ];
        route_results[4]["data"]["status"] = json!("UNKNOWN");
        assert_eq!(
            build_candidate(
                request.clone(),
                "project-a",
                "revision-a",
                &map(),
                &events(),
                NpcCandidatePassabilityInput::new(
                    &passability("PASSABLE", Position { x: 8, y: 6 }),
                    &route_results,
                ),
                |_| false,
            )
            .unwrap_err()
            .code,
            "npc_route_not_verified"
        );
        route_results[4]["data"]["status"] = json!("BLOCKED");
        assert_eq!(
            build_candidate(
                request.clone(),
                "project-a",
                "revision-a",
                &map(),
                &events(),
                NpcCandidatePassabilityInput::new(
                    &passability("PASSABLE", Position { x: 8, y: 6 }),
                    &route_results,
                ),
                |_| false,
            )
            .unwrap_err()
            .code,
            "npc_route_not_verified"
        );
        route_results[4]["data"]["status"] = json!("PASSABLE");
        route_results[0]["project_revision"] = json!("revision-old");
        assert_eq!(
            build_candidate(
                request.clone(),
                "project-a",
                "revision-a",
                &map(),
                &events(),
                NpcCandidatePassabilityInput::new(
                    &passability("PASSABLE", Position { x: 8, y: 6 }),
                    &route_results,
                ),
                |_| false,
            )
            .unwrap_err()
            .code,
            "npc_route_passability_mismatch"
        );
        request.movement_route.as_mut().unwrap().commands.pop();
        assert_eq!(
            npc_route_steps(
                request.position,
                request.movement,
                request.movement_route.as_ref(),
                20,
                15,
            )
            .unwrap_err()
            .code,
            "npc_route_repeat_not_closed"
        );
        request.movement_route = Some(NpcMovementRoute {
            commands: vec![NpcRouteCommand::MoveRight, NpcRouteCommand::MoveLeft],
            speed: 3,
            frequency: 3,
            repeat: true,
            skippable: false,
        });
        request.position = Position { x: 19, y: 6 };
        assert_eq!(
            npc_route_steps(
                request.position,
                request.movement,
                request.movement_route.as_ref(),
                20,
                15,
            )
            .unwrap_err()
            .code,
            "npc_route_out_of_bounds"
        );
        assert_eq!(
            npc_route_steps(
                Position { x: 8, y: 6 },
                NpcMovement::Stationary,
                request.movement_route.as_ref(),
                20,
                15,
            )
            .unwrap_err()
            .code,
            "npc_movement_route_mismatch"
        );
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
            NpcCandidatePassabilityInput::new(
                &passability("PASSABLE", Position { x: 8, y: 6 }),
                &[],
            ),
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
