use serde::de::{DeserializeOwned, Deserializer, Error as DeError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAP_TILE_LIMIT: usize = 1_000_000;
const MAX_ROUTE_NODES: usize = 10_000;
const MAX_CANDIDATE_RADIUS: u32 = 4;
const MAX_CANDIDATES: usize = 20;
const MAX_HYPOTHETICAL_BLOCKED_POSITIONS: usize = 32;
const MAX_RUNTIME_STATE_ENTRIES: usize = 10_000;
const MAX_ROUTE_UNKNOWN_EDGE_EXAMPLES: usize = 16;
const PASS_DOWN: u8 = 0x01;
const PASS_LEFT: u8 = 0x02;
const PASS_RIGHT: u8 = 0x04;
const PASS_UP: u8 = 0x08;
const PASS_ABOVE: u8 = 0x10;
const PASS_WALL: u8 = 0x20;

#[derive(Clone, Debug, Default)]
pub(crate) struct PassabilityProjectData {
    pub maps: BTreeMap<u32, MapGeometry>,
    pub chipsets: BTreeMap<u32, ChipsetPassability>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MapGeometry {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub chipset_id: Option<u32>,
    pub scroll_type: Option<i32>,
    pub lower_layer: Option<Vec<u32>>,
    pub upper_layer: Option<Vec<u32>>,
    pub events_incomplete: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ChipsetPassability {
    pub name: Option<String>,
    pub lower: Option<Vec<u8>>,
    pub upper: Option<Vec<u8>>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QueryMode {
    Move,
    Route,
    Candidates,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MoveDirection {
    Up,
    Right,
    Down,
    Left,
}

impl MoveDirection {
    fn parts(self) -> (&'static str, i64, i64) {
        match self {
            Self::Up => ("up", 0, -1),
            Self::Right => ("right", 1, 0),
            Self::Down => ("down", 0, 1),
            Self::Left => ("left", -1, 0),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeState {
    #[serde(default, deserialize_with = "deserialize_numeric_key_map")]
    pub switches: BTreeMap<u32, bool>,
    #[serde(default, deserialize_with = "deserialize_numeric_key_map")]
    pub variables: BTreeMap<u32, i32>,
    #[serde(default, deserialize_with = "deserialize_numeric_key_map")]
    pub items: BTreeMap<u32, bool>,
    #[serde(default, deserialize_with = "deserialize_numeric_key_map")]
    pub actors: BTreeMap<u32, bool>,
}

fn deserialize_numeric_key_map<'de, D, V>(deserializer: D) -> Result<BTreeMap<u32, V>, D::Error>
where
    D: Deserializer<'de>,
    V: DeserializeOwned,
{
    let entries = BTreeMap::<String, V>::deserialize(deserializer)?;
    let mut parsed = BTreeMap::new();
    for (raw_id, value) in entries {
        let id = raw_id
            .parse::<u32>()
            .map_err(|_| D::Error::custom("runtime state keys must be positive integer IDs"))?;
        if id == 0 || raw_id != id.to_string() || parsed.insert(id, value).is_some() {
            return Err(D::Error::custom(
                "runtime state keys must be unique positive integer IDs",
            ));
        }
    }
    Ok(parsed)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPassabilityQuery {
    pub map_id: u32,
    pub mode: QueryMode,
    #[serde(default)]
    pub direction: Option<MoveDirection>,
    pub from: Option<Position>,
    pub to: Option<Position>,
    pub start: Option<Position>,
    pub goal: Option<Position>,
    #[serde(default)]
    pub center: Option<Position>,
    #[serde(default)]
    pub origin: Option<Position>,
    #[serde(default)]
    pub radius: Option<u32>,
    #[serde(default)]
    pub candidate_limit: Option<usize>,
    #[serde(default)]
    pub hypothetical_blocked_positions: Vec<Position>,
    #[serde(default)]
    pub runtime_state: RuntimeState,
    pub max_nodes: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Passable,
    Blocked,
    Unknown,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Self::Passable => "PASSABLE",
            Self::Blocked => "BLOCKED",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Debug)]
struct TileCheck {
    verdict: Verdict,
    detail: Value,
}

#[derive(Debug)]
struct MoveCheck {
    verdict: Verdict,
    detail: Value,
}

#[derive(Debug, PartialEq, Eq)]
enum ConditionResult {
    True,
    False,
    Unknown(String),
}

#[derive(Default)]
struct EventCollisionIndex {
    available: bool,
    unknown_event_records: bool,
    unknown_locations: bool,
    by_position: BTreeMap<(u32, u32), Vec<IndexedEvent>>,
    occupied_positions: BTreeSet<(u32, u32)>,
}

struct IndexedEvent {
    id: Option<u64>,
    page: IndexedEventPage,
}

enum IndexedEventPage {
    Active {
        layer: Option<i64>,
        trigger: Option<i64>,
        tile_graphic_id: Option<i64>,
        tile_graphic_index: Option<i64>,
    },
    Unknown(String),
}

#[derive(Clone, Copy)]
struct MapDimensions {
    width: u32,
    height: u32,
    cell_count: usize,
}

#[derive(Clone, Copy)]
struct RouteEndpoints {
    start: Position,
    goal: Position,
}

#[derive(Clone, Copy)]
struct RouteUnknownEdges<'a> {
    seen: usize,
    examples: &'a [Value],
    truncated: bool,
}

struct AnalysisContext<'a> {
    map: &'a MapGeometry,
    chipset: &'a ChipsetPassability,
    event_index: &'a EventCollisionIndex,
    query: &'a MapPassabilityQuery,
    dimensions: MapDimensions,
}

pub(crate) fn analyze(
    data: &PassabilityProjectData,
    report: &Value,
    query: &MapPassabilityQuery,
) -> Result<Value, (&'static str, String)> {
    let shape_error = match query.mode {
        QueryMode::Move => {
            if query.from.is_none()
                || query.to.is_none()
                || query.start.is_some()
                || query.goal.is_some()
                || query.center.is_some()
                || query.origin.is_some()
                || query.radius.is_some()
                || query.candidate_limit.is_some()
                || !query.hypothetical_blocked_positions.is_empty()
                || query.max_nodes.is_some()
            {
                Some(
                    "mode=move exige from/to e não aceita campos de rota, busca de candidatos ou ocupação hipotética.",
                )
            } else {
                None
            }
        }
        QueryMode::Route => {
            if query.start.is_none()
                || query.goal.is_none()
                || query.direction.is_some()
                || query.from.is_some()
                || query.to.is_some()
                || query.center.is_some()
                || query.origin.is_some()
                || query.radius.is_some()
                || query.candidate_limit.is_some()
            {
                Some(
                    "mode=route exige start/goal e não aceita campos de movimento ou busca de candidatos.",
                )
            } else {
                None
            }
        }
        QueryMode::Candidates => {
            if query.center.is_none()
                || query.direction.is_some()
                || query.from.is_some()
                || query.to.is_some()
                || query.start.is_some()
                || query.goal.is_some()
                || !query.hypothetical_blocked_positions.is_empty()
            {
                Some(
                    "mode=candidates exige center e não aceita campos de movimento, rota ou ocupação hipotética.",
                )
            } else {
                None
            }
        }
    };
    if let Some(message) = shape_error {
        return Err(("invalid_arguments", message.to_owned()));
    }
    if query.runtime_state.switches.len() > MAX_RUNTIME_STATE_ENTRIES
        || query.runtime_state.variables.len() > MAX_RUNTIME_STATE_ENTRIES
        || query.runtime_state.items.len() > MAX_RUNTIME_STATE_ENTRIES
        || query.runtime_state.actors.len() > MAX_RUNTIME_STATE_ENTRIES
    {
        return Err((
            "runtime_state_too_large",
            format!(
                "runtime_state aceita no máximo {MAX_RUNTIME_STATE_ENTRIES} switches, variáveis, itens e personagens por categoria."
            ),
        ));
    }
    if query.hypothetical_blocked_positions.len() > MAX_HYPOTHETICAL_BLOCKED_POSITIONS {
        return Err((
            "too_many_hypothetical_positions",
            format!(
                "hypothetical_blocked_positions aceita no máximo {MAX_HYPOTHETICAL_BLOCKED_POSITIONS} posições."
            ),
        ));
    }
    let mut unique_blocked_positions = BTreeSet::new();
    if query
        .hypothetical_blocked_positions
        .iter()
        .any(|position| !unique_blocked_positions.insert(*position))
    {
        return Err((
            "duplicate_hypothetical_position",
            "hypothetical_blocked_positions não pode conter coordenadas duplicadas.".to_owned(),
        ));
    }

    let map = data.maps.get(&query.map_id);
    let (Some(map), Some(width), Some(height)) = (
        map,
        map.and_then(|map| map.width),
        map.and_then(|map| map.height),
    ) else {
        return Ok(unknown_result(
            query,
            "map_geometry_unavailable",
            "O LMU não forneceu dimensões e camadas válidas para este mapa.",
        ));
    };
    let cell_count = match usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
    {
        Some(count) if count > 0 && count <= MAP_TILE_LIMIT => count,
        _ => {
            return Ok(unknown_result(
                query,
                "map_dimensions_unsupported",
                "As dimensões do mapa excedem o limite seguro de células.",
            ));
        }
    };
    let Some(chipset_id) = map.chipset_id else {
        return Ok(unknown_result(
            query,
            "chipset_id_unavailable",
            "O LMU não contém um ID de ChipSet válido.",
        ));
    };
    if chipset_id == 0 {
        return Ok(unknown_result(
            query,
            "default_chipset_unresolved",
            "O mapa usa o ChipSet padrão (ID 0); a seleção efetiva não é resolvida por este snapshot.",
        ));
    }
    let Some(chipset) = data.chipsets.get(&chipset_id) else {
        return Ok(unknown_result(
            query,
            "chipset_unavailable",
            &format!("O ChipSet {chipset_id} não está disponível no banco convertido."),
        ));
    };
    if chipset.lower.is_none() || chipset.upper.is_none() {
        let details = chipset.diagnostics.join("; ");
        return Ok(unknown_result(
            query,
            "chipset_masks_unavailable",
            &if details.is_empty() {
                format!("As máscaras de passagem do ChipSet {chipset_id} estão incompletas.")
            } else {
                details
            },
        ));
    }
    let (Some(lower_layer), Some(upper_layer)) = (&map.lower_layer, &map.upper_layer) else {
        let details = map.diagnostics.join("; ");
        return Ok(unknown_result(
            query,
            "map_layers_unavailable",
            &if details.is_empty() {
                "As camadas do LMU estão incompletas.".to_owned()
            } else {
                details
            },
        ));
    };
    if lower_layer.len() != cell_count || upper_layer.len() != cell_count {
        return Ok(unknown_result(
            query,
            "map_layer_length_mismatch",
            "O comprimento das camadas não corresponde a largura × altura.",
        ));
    }
    for position in &query.hypothetical_blocked_positions {
        validate_position(*position, width, height)?;
    }
    if let Some((code, reason)) =
        unsupported_map_runtime(report, query.map_id, &query.runtime_state)
    {
        return Ok(runtime_unknown_result(query, map, chipset, code, &reason));
    }
    let mut event_index = event_collision_index(report, query.map_id, &query.runtime_state);
    event_index.unknown_event_records = map.events_incomplete;
    let context = AnalysisContext {
        map,
        chipset,
        event_index: &event_index,
        query,
        dimensions: MapDimensions {
            width,
            height,
            cell_count,
        },
    };

    match query.mode {
        QueryMode::Move => {
            let from = query.from.expect("validated move query");
            let to = query.to.expect("validated move query");
            validate_position(from, width, height)?;
            let check = if let Some(direction) = query.direction {
                check_explicit_move(&context, from, to, direction)?
            } else if (width == 2
                && from.y == to.y
                && from.x != to.x
                && to.x < width
                && check_map_edge(map.scroll_type, "left").verdict == Verdict::Unknown)
                || (height == 2
                    && from.x == to.x
                    && from.y != to.y
                    && to.y < height
                    && check_map_edge(map.scroll_type, "up").verdict == Verdict::Unknown)
            {
                MoveCheck {
                    verdict: Verdict::Unknown,
                    detail: json!({"reason": "direction_required_for_ambiguous_loop"}),
                }
            } else {
                check_move(
                    context.map,
                    context.chipset,
                    context.event_index,
                    from,
                    to,
                    &[],
                )
            };
            Ok(json!({
                "map_id": query.map_id,
                "mode": "move",
                "from": {"x": from.x, "y": from.y},
                "to": {"x": to.x, "y": to.y},
                "status": check.verdict.as_str(),
                "analysis_complete": check.verdict != Verdict::Unknown,
                "runtime_state": runtime_state_summary(&query.runtime_state),
                "chipset": {"id": chipset_id, "name": chipset.name},
                "details": check.detail,
                "diagnostics": data_diagnostics(context.map, context.chipset),
            }))
        }
        QueryMode::Route => {
            let start = query.start.expect("validated route query");
            let goal = query.goal.expect("validated route query");
            validate_position(start, width, height)?;
            validate_position(goal, width, height)?;
            let requested_nodes = query.max_nodes.unwrap_or(2_500);
            if requested_nodes == 0 || requested_nodes > MAX_ROUTE_NODES {
                return Err((
                    "invalid_max_nodes",
                    format!("max_nodes deve estar entre 1 e {MAX_ROUTE_NODES}."),
                ));
            }
            Ok(analyze_route(
                &context,
                &query.hypothetical_blocked_positions,
                RouteEndpoints { start, goal },
                requested_nodes,
            ))
        }
        QueryMode::Candidates => {
            let center = query.center.expect("validated candidate query");
            validate_position(center, width, height)?;
            if let Some(origin) = query.origin {
                validate_position(origin, width, height)?;
            }
            let radius = query.radius.unwrap_or(2);
            if radius > MAX_CANDIDATE_RADIUS {
                return Err((
                    "invalid_candidate_radius",
                    format!("radius deve estar entre 0 e {MAX_CANDIDATE_RADIUS}."),
                ));
            }
            let candidate_limit = query.candidate_limit.unwrap_or(MAX_CANDIDATES);
            if candidate_limit == 0 || candidate_limit > MAX_CANDIDATES {
                return Err((
                    "invalid_candidate_limit",
                    format!("candidate_limit deve estar entre 1 e {MAX_CANDIDATES}."),
                ));
            }
            let requested_nodes = query.max_nodes.unwrap_or(2_500);
            if requested_nodes == 0 || requested_nodes > MAX_ROUTE_NODES {
                return Err((
                    "invalid_max_nodes",
                    format!("max_nodes deve estar entre 1 e {MAX_ROUTE_NODES}."),
                ));
            }
            Ok(analyze_candidates(
                &context,
                center,
                radius,
                candidate_limit,
                requested_nodes,
            ))
        }
    }
}

fn validate_position(
    position: Position,
    width: u32,
    height: u32,
) -> Result<(), (&'static str, String)> {
    if position.x >= width || position.y >= height {
        return Err((
            "coordinate_out_of_bounds",
            format!(
                "A coordenada ({}, {}) está fora do mapa de {width}×{height}.",
                position.x, position.y
            ),
        ));
    }
    Ok(())
}

fn analyze_route(
    context: &AnalysisContext<'_>,
    hypothetical_blocked_positions: &[Position],
    endpoints: RouteEndpoints,
    max_nodes: usize,
) -> Value {
    let AnalysisContext {
        map,
        chipset,
        event_index,
        query,
        dimensions,
    } = context;
    let RouteEndpoints { start, goal } = endpoints;
    let MapDimensions {
        width,
        height,
        cell_count,
    } = *dimensions;
    if hypothetical_blocked_positions.contains(&start)
        || hypothetical_blocked_positions.contains(&goal)
    {
        return json!({
            "map_id": query.map_id,
            "mode": "route",
            "start": {"x": start.x, "y": start.y},
            "goal": {"x": goal.x, "y": goal.y},
            "status": "BLOCKED",
            "reachable": false,
            "analysis_complete": true,
            "nodes_visited": 0,
            "max_nodes": max_nodes,
            "path": [],
            "hypothetical_blocked_positions": hypothetical_blocked_positions,
            "unknown_edges_seen": 0,
            "unknown_edge_examples": [],
            "unknown_edge_examples_truncated": false,
            "reason": "route_endpoint_occupied_by_hypothetical_event",
            "diagnostics": data_diagnostics(map, chipset),
        });
    }
    if start.x == goal.x && start.y == goal.y {
        return json!({
            "map_id": query.map_id,
            "mode": "route",
            "start": {"x": start.x, "y": start.y},
            "goal": {"x": goal.x, "y": goal.y},
            "status": "PASSABLE",
            "reachable": true,
            "analysis_complete": true,
            "nodes_visited": 1,
            "max_nodes": max_nodes,
            "path": [{"x": start.x, "y": start.y}],
            "step_directions": [],
            "hypothetical_blocked_positions": hypothetical_blocked_positions,
            "unknown_edges_seen": 0,
            "unknown_edge_examples": [],
            "unknown_edge_examples_truncated": false,
            "runtime_state": runtime_state_summary(&query.runtime_state),
            "diagnostics": data_diagnostics(map, chipset),
        });
    }

    let start_index = index(start, width);
    let goal_index = index(goal, width);
    let mut parents = vec![usize::MAX; cell_count];
    let mut parent_directions = vec![None; cell_count];
    parents[start_index] = start_index;
    let mut queue = VecDeque::from([start_index]);
    let mut nodes_visited = 0usize;
    let mut unknown_edges = 0usize;
    let mut unknown_edge_examples = Vec::new();
    let mut unknown_edge_examples_truncated = false;
    let mut reached = false;

    while let Some(current_index) = queue.pop_front() {
        if nodes_visited >= max_nodes {
            break;
        }
        nodes_visited += 1;
        if current_index == goal_index {
            reached = true;
            break;
        }
        let current = position_from_index(current_index, width);
        for (dx, dy) in [(0_i32, -1_i32), (1, 0), (0, 1), (-1, 0)] {
            let direction = direction_name(dx, dy);
            let next_x = i64::from(current.x) + i64::from(dx);
            let next_y = i64::from(current.y) + i64::from(dy);
            let horizontal_wrap = (next_x < 0 || next_x >= i64::from(width))
                && supports_wrapping(map.scroll_type, direction, width);
            let vertical_wrap = (next_y < 0 || next_y >= i64::from(height))
                && supports_wrapping(map.scroll_type, direction, height);
            if horizontal_wrap || vertical_wrap {
                let next = Position {
                    x: if horizontal_wrap {
                        if next_x < 0 { width - 1 } else { 0 }
                    } else {
                        current.x
                    },
                    y: if vertical_wrap {
                        if next_y < 0 { height - 1 } else { 0 }
                    } else {
                        current.y
                    },
                };
                let next_index = index(next, width);
                if parents[next_index] != usize::MAX {
                    continue;
                }
                let movement = check_move_directed(
                    map,
                    chipset,
                    event_index,
                    current,
                    next,
                    hypothetical_blocked_positions,
                    direction,
                );
                match movement.verdict {
                    Verdict::Passable => {
                        parents[next_index] = current_index;
                        parent_directions[next_index] = Some(direction);
                        queue.push_back(next_index);
                    }
                    Verdict::Blocked => {}
                    Verdict::Unknown => {
                        unknown_edges = unknown_edges.saturating_add(1);
                        record_route_unknown_edge(
                            &mut unknown_edge_examples,
                            &mut unknown_edge_examples_truncated,
                            route_unknown_edge_example(current, next, direction, &movement.detail),
                        );
                    }
                }
                continue;
            }
            if next_x < 0 || next_y < 0 || next_x >= i64::from(width) || next_y >= i64::from(height)
            {
                let edge = check_map_edge(map.scroll_type, direction);
                if edge.verdict == Verdict::Unknown {
                    unknown_edges = unknown_edges.saturating_add(1);
                    record_route_unknown_edge(
                        &mut unknown_edge_examples,
                        &mut unknown_edge_examples_truncated,
                        json!({
                            "from": {"x": current.x, "y": current.y},
                            "to": null,
                            "direction": direction,
                            "reason": edge.reason,
                            "scroll_type": map.scroll_type,
                        }),
                    );
                }
                continue;
            }
            let next = Position {
                x: next_x as u32,
                y: next_y as u32,
            };
            let next_index = index(next, width);
            if parents[next_index] != usize::MAX {
                continue;
            }
            let movement = check_move(
                map,
                chipset,
                event_index,
                current,
                next,
                hypothetical_blocked_positions,
            );
            match movement.verdict {
                Verdict::Passable => {
                    parents[next_index] = current_index;
                    parent_directions[next_index] = Some(direction);
                    queue.push_back(next_index);
                }
                Verdict::Blocked => {}
                Verdict::Unknown => {
                    unknown_edges = unknown_edges.saturating_add(1);
                    record_route_unknown_edge(
                        &mut unknown_edge_examples,
                        &mut unknown_edge_examples_truncated,
                        route_unknown_edge_example(current, next, direction, &movement.detail),
                    );
                }
            }
        }
    }

    if reached || parents[goal_index] != usize::MAX {
        let mut path = vec![goal_index];
        let mut cursor = goal_index;
        while cursor != start_index {
            cursor = parents[cursor];
            if cursor == usize::MAX || path.len() > max_nodes {
                return route_unknown(
                    query,
                    RouteEndpoints { start, goal },
                    nodes_visited,
                    max_nodes,
                    hypothetical_blocked_positions,
                    RouteUnknownEdges {
                        seen: unknown_edges,
                        examples: &unknown_edge_examples,
                        truncated: unknown_edge_examples_truncated,
                    },
                    "route_reconstruction_failed",
                );
            }
            path.push(cursor);
        }
        path.reverse();
        let steps = path
            .iter()
            .skip(1)
            .map(|index| parent_directions[*index])
            .collect::<Vec<_>>();
        let path = path
            .into_iter()
            .map(|index| {
                let position = position_from_index(index, width);
                json!({"x": position.x, "y": position.y})
            })
            .collect::<Vec<_>>();
        return json!({
            "map_id": query.map_id,
            "mode": "route",
            "start": {"x": start.x, "y": start.y},
            "goal": {"x": goal.x, "y": goal.y},
            "status": "PASSABLE",
            "reachable": true,
            "analysis_complete": true,
            "nodes_visited": nodes_visited,
            "max_nodes": max_nodes,
            "path": path,
            "step_directions": steps,
            "hypothetical_blocked_positions": hypothetical_blocked_positions,
            "unknown_edges_seen": unknown_edges,
            "unknown_edge_examples": unknown_edge_examples,
            "unknown_edge_examples_truncated": unknown_edge_examples_truncated,
            "runtime_state": runtime_state_summary(&query.runtime_state),
            "diagnostics": data_diagnostics(map, chipset),
        });
    }

    let truncated = nodes_visited >= max_nodes && !queue.is_empty();
    let unresolved = truncated || unknown_edges > 0;
    json!({
        "map_id": query.map_id,
        "mode": "route",
        "start": {"x": start.x, "y": start.y},
        "goal": {"x": goal.x, "y": goal.y},
        "status": if unresolved { "UNKNOWN" } else { "BLOCKED" },
        "reachable": if unresolved { Value::Null } else { json!(false) },
        "analysis_complete": !unresolved,
        "nodes_visited": nodes_visited,
        "max_nodes": max_nodes,
        "unknown_edges_seen": unknown_edges,
        "unknown_edge_examples": unknown_edge_examples,
        "unknown_edge_examples_truncated": unknown_edge_examples_truncated,
        "runtime_state": runtime_state_summary(&query.runtime_state),
        "path": [],
        "hypothetical_blocked_positions": hypothetical_blocked_positions,
        "diagnostics": data_diagnostics(map, chipset),
        "reason": if truncated { "node_limit_reached" } else if unknown_edges > 0 { "unknown_edges_prevented_conclusion" } else { "all_reachable_edges_blocked" },
    })
}

fn direction_name(dx: i32, dy: i32) -> &'static str {
    match (dx, dy) {
        (0, -1) => "up",
        (1, 0) => "right",
        (0, 1) => "down",
        (-1, 0) => "left",
        _ => "unknown",
    }
}

fn route_unknown_edge_example(
    from: Position,
    to: Position,
    direction: &str,
    detail: &Value,
) -> Value {
    let event_collision = detail.get("event_collision");
    let diagnostics = event_collision
        .and_then(|collision| collision.get("diagnostics"))
        .and_then(Value::as_array);
    let event_diagnostics = diagnostics
        .into_iter()
        .flatten()
        .take(4)
        .map(|diagnostic| {
            json!({
                "event_id": diagnostic.get("event_id"),
                "reason": diagnostic.get("reason"),
                "status": diagnostic.get("status"),
                "trigger": diagnostic.get("trigger"),
                "tile_id": diagnostic.get("tile_id"),
                "tile_index": diagnostic.get("tile_index"),
            })
        })
        .collect::<Vec<_>>();
    let source = detail.get("source").cloned().unwrap_or(Value::Null);
    let destination = detail.get("destination").cloned().unwrap_or(Value::Null);
    let reason = event_diagnostics
        .first()
        .and_then(|item| item.get("reason"))
        .or_else(|| source.get("reason"))
        .or_else(|| destination.get("reason"))
        .cloned()
        .unwrap_or_else(|| json!("unknown_move_semantics"));

    json!({
        "from": {"x": from.x, "y": from.y},
        "to": {"x": to.x, "y": to.y},
        "direction": direction,
        "reason": reason,
        "source": source,
        "destination": destination,
        "event_collision": {
            "status": event_collision.and_then(|collision| collision.get("status")),
            "diagnostics": event_diagnostics,
            "diagnostics_truncated": diagnostics.is_some_and(|items| items.len() > 4),
        },
    })
}

fn record_route_unknown_edge(examples: &mut Vec<Value>, truncated: &mut bool, example: Value) {
    if examples.len() < MAX_ROUTE_UNKNOWN_EDGE_EXAMPLES {
        examples.push(example);
    } else {
        *truncated = true;
    }
}

fn analyze_candidates(
    context: &AnalysisContext<'_>,
    center: Position,
    radius: u32,
    candidate_limit: usize,
    max_nodes: usize,
) -> Value {
    let positions = candidate_positions(context.map, center, radius, context.dimensions);

    let mut candidates = Vec::new();
    let mut blocked_candidates = Vec::new();
    let mut tested_positions = 0usize;
    let mut blocked_positions = 0usize;
    let mut unknown_positions = 0usize;
    let mut truncated = false;
    for (index, (_, position)) in positions.iter().enumerate() {
        tested_positions += 1;
        let candidate = analyze_candidate(context, *position, max_nodes);
        match candidate["status"].as_str() {
            Some("BLOCKED") => {
                blocked_positions += 1;
                if blocked_candidates.len() < MAX_CANDIDATES {
                    blocked_candidates.push(candidate);
                }
            }
            Some("UNKNOWN") => {
                unknown_positions += 1;
                candidates.push(candidate);
            }
            Some("PASSABLE") => candidates.push(candidate),
            _ => unknown_positions += 1,
        }
        if candidates.len() >= candidate_limit {
            truncated = index + 1 < positions.len();
            break;
        }
    }

    let passable_candidates = candidates
        .iter()
        .filter(|candidate| candidate["status"] == "PASSABLE")
        .count();
    let has_unknown = unknown_positions > 0
        || candidates
            .iter()
            .any(|candidate| candidate["status"] == "UNKNOWN");
    let status = if passable_candidates > 0 {
        "PASSABLE"
    } else if has_unknown || truncated {
        "UNKNOWN"
    } else {
        "BLOCKED"
    };
    json!({
        "map_id": context.query.map_id,
        "mode": "candidates",
        "center": {"x": center.x, "y": center.y},
        "origin": context
            .query
            .origin
            .map(|position| json!({"x": position.x, "y": position.y})),
        "radius": radius,
        "candidate_limit": candidate_limit,
        "status": status,
        "analysis_complete": !truncated && !has_unknown,
        "search_truncated": truncated,
        "tested_positions": tested_positions,
        "blocked_positions": blocked_positions,
        "blocked_candidates": blocked_candidates,
        "blocked_candidates_truncated": blocked_positions > MAX_CANDIDATES,
        "unknown_positions": unknown_positions,
        "runtime_state": runtime_state_summary(&context.query.runtime_state),
        "candidates": candidates,
        "diagnostics": data_diagnostics(context.map, context.chipset),
    })
}

fn candidate_positions(
    map: &MapGeometry,
    center: Position,
    radius: u32,
    dimensions: MapDimensions,
) -> Vec<(u32, Position)> {
    let radius = i64::from(radius);
    let width = i64::from(dimensions.width);
    let height = i64::from(dimensions.height);
    let mut positions = BTreeMap::<Position, u32>::new();

    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let distance = dx.unsigned_abs() + dy.unsigned_abs();
            if distance > radius as u64 {
                continue;
            }

            let mut x = i64::from(center.x) + dx;
            if x < 0 {
                if !supports_wrapping(map.scroll_type, "left", dimensions.width) {
                    continue;
                }
                x = x.rem_euclid(width);
            } else if x >= width {
                if !supports_wrapping(map.scroll_type, "right", dimensions.width) {
                    continue;
                }
                x = x.rem_euclid(width);
            }

            let mut y = i64::from(center.y) + dy;
            if y < 0 {
                if !supports_wrapping(map.scroll_type, "up", dimensions.height) {
                    continue;
                }
                y = y.rem_euclid(height);
            } else if y >= height {
                if !supports_wrapping(map.scroll_type, "down", dimensions.height) {
                    continue;
                }
                y = y.rem_euclid(height);
            }

            let position = Position {
                x: x as u32,
                y: y as u32,
            };
            let distance = distance as u32;
            positions
                .entry(position)
                .and_modify(|known_distance| *known_distance = (*known_distance).min(distance))
                .or_insert(distance);
        }
    }

    let mut positions = positions
        .into_iter()
        .map(|(position, distance)| (distance, position))
        .collect::<Vec<_>>();
    positions.sort_by_key(|(distance, position)| (*distance, position.y, position.x));
    positions
}

fn analyze_candidate(context: &AnalysisContext<'_>, position: Position, max_nodes: usize) -> Value {
    let event_index = context.event_index;
    let occupancy = candidate_occupancy_status(event_index, position);

    let entry = if occupancy["status"] == "PASSABLE" {
        candidate_entry_status(
            context.map,
            context.chipset,
            event_index,
            position,
            context.dimensions,
        )
    } else {
        json!({"status": "UNKNOWN", "reason": "candidate_occupancy_not_clear"})
    };

    let interaction = match (occupancy["status"].as_str(), context.query.origin) {
        (Some("BLOCKED"), _) => {
            json!({"status": "BLOCKED", "reason": "candidate_position_occupied"})
        }
        (Some("UNKNOWN"), _) => {
            json!({"status": "UNKNOWN", "reason": "candidate_occupancy_unknown"})
        }
        (_, None) => json!({"status": "UNKNOWN", "reason": "player_origin_required"}),
        (_, Some(origin)) => interaction_access(context, origin, position, max_nodes),
    };

    let component_statuses = [
        occupancy["status"].as_str(),
        entry["status"].as_str(),
        interaction["status"].as_str(),
    ];
    let status = if component_statuses.contains(&Some("BLOCKED")) {
        "BLOCKED"
    } else if component_statuses.contains(&Some("UNKNOWN")) {
        "UNKNOWN"
    } else {
        "PASSABLE"
    };
    json!({
        "position": {"x": position.x, "y": position.y},
        "status": status,
        "occupancy": occupancy,
        "entry_status": entry,
        "interaction_access": interaction,
        "occupies_player_tile_after_creation": true,
    })
}

fn candidate_occupancy_status(event_index: &EventCollisionIndex, position: Position) -> Value {
    let coordinates = (position.x, position.y);
    if !event_index.available {
        json!({"status": "UNKNOWN", "reason": "event_index_unavailable"})
    } else if event_index.occupied_positions.contains(&coordinates) {
        json!({"status": "BLOCKED", "reason": "event_occupies_candidate_position"})
    } else if event_index.unknown_event_records {
        json!({"status": "UNKNOWN", "reason": "event_record_unavailable"})
    } else if event_index.unknown_locations {
        json!({"status": "UNKNOWN", "reason": "event_position_unavailable"})
    } else if event_index
        .by_position
        .get(&coordinates)
        .is_some_and(|events| {
            events
                .iter()
                .any(|event| matches!(event.page, IndexedEventPage::Unknown(_)))
        })
    {
        json!({"status": "UNKNOWN", "reason": "event_page_state_unknown"})
    } else {
        json!({"status": "PASSABLE", "reason": "no_active_event_at_position"})
    }
}

fn candidate_entry_status(
    map: &MapGeometry,
    chipset: &ChipsetPassability,
    event_index: &EventCollisionIndex,
    position: Position,
    dimensions: MapDimensions,
) -> Value {
    let adjacent = adjacent_positions(map, position, dimensions);
    let mut unknown = has_unmodeled_adjacent_edge(map, position, dimensions);
    for (neighbor, from_candidate_direction) in adjacent {
        match check_events(event_index, neighbor, "entry_origin")["status"].as_str() {
            Some("BLOCKED") => continue,
            Some("UNKNOWN") => {
                unknown = true;
                continue;
            }
            _ => {}
        }
        let movement = check_move_directed(
            map,
            chipset,
            event_index,
            neighbor,
            position,
            &[],
            opposite_direction(from_candidate_direction),
        );
        match movement.verdict {
            Verdict::Passable => {
                return json!({"status": "PASSABLE", "from": {"x": neighbor.x, "y": neighbor.y}});
            }
            Verdict::Unknown => unknown = true,
            Verdict::Blocked => {}
        }
    }
    if unknown {
        json!({"status": "UNKNOWN", "reason": "entry_edges_incomplete"})
    } else {
        json!({"status": "BLOCKED", "reason": "no_passable_incoming_edge"})
    }
}

fn interaction_access(
    context: &AnalysisContext<'_>,
    origin: Position,
    candidate: Position,
    max_nodes: usize,
) -> Value {
    if origin == candidate {
        return json!({"status": "BLOCKED", "reason": "origin_would_be_occupied_by_candidate"});
    }
    let mut unknown = has_unmodeled_adjacent_edge(context.map, candidate, context.dimensions);
    let mut nodes_visited = 0usize;
    for (interaction_position, _) in adjacent_positions(context.map, candidate, context.dimensions)
    {
        match check_events(context.event_index, interaction_position, "interaction")["status"]
            .as_str()
        {
            Some("BLOCKED") => continue,
            Some("UNKNOWN") => {
                unknown = true;
                continue;
            }
            _ => {}
        }
        let route = analyze_route(
            context,
            &[candidate],
            RouteEndpoints {
                start: origin,
                goal: interaction_position,
            },
            max_nodes,
        );
        nodes_visited = nodes_visited.saturating_add(
            route["nodes_visited"]
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or(0),
        );
        match route["status"].as_str() {
            Some("PASSABLE") => {
                return json!({
                    "status": "PASSABLE",
                    "reachable_interaction_position": {"x": interaction_position.x, "y": interaction_position.y},
                    "nodes_visited": nodes_visited,
                    "candidate_blocked_during_route": true,
                });
            }
            Some("UNKNOWN") => unknown = true,
            _ => {}
        }
    }
    if unknown {
        json!({
            "status": "UNKNOWN",
            "reason": "adjacent_routes_incomplete",
            "nodes_visited": nodes_visited,
            "candidate_blocked_during_route": true,
        })
    } else {
        json!({
            "status": "BLOCKED",
            "reason": "no_reachable_adjacent_interaction_position",
            "nodes_visited": nodes_visited,
            "candidate_blocked_during_route": true,
        })
    }
}

fn has_unmodeled_adjacent_edge(
    map: &MapGeometry,
    position: Position,
    dimensions: MapDimensions,
) -> bool {
    [
        (position.x == 0, "left", dimensions.width),
        (
            position.x + 1 == dimensions.width,
            "right",
            dimensions.width,
        ),
        (position.y == 0, "up", dimensions.height),
        (
            position.y + 1 == dimensions.height,
            "down",
            dimensions.height,
        ),
    ]
    .into_iter()
    .any(|(at_edge, direction, axis_length)| {
        at_edge
            && !supports_wrapping(map.scroll_type, direction, axis_length)
            && check_map_edge(map.scroll_type, direction).verdict == Verdict::Unknown
    })
}

fn adjacent_positions(
    map: &MapGeometry,
    position: Position,
    dimensions: MapDimensions,
) -> Vec<(Position, &'static str)> {
    let mut adjacent = Vec::with_capacity(4);
    if position.y > 0 {
        adjacent.push((
            Position {
                x: position.x,
                y: position.y - 1,
            },
            "up",
        ));
    } else if supports_wrapping(map.scroll_type, "up", dimensions.height) {
        adjacent.push((
            Position {
                x: position.x,
                y: dimensions.height - 1,
            },
            "up",
        ));
    }
    if position.x + 1 < dimensions.width {
        adjacent.push((
            Position {
                x: position.x + 1,
                y: position.y,
            },
            "right",
        ));
    } else if supports_wrapping(map.scroll_type, "right", dimensions.width) {
        adjacent.push((
            Position {
                x: 0,
                y: position.y,
            },
            "right",
        ));
    }
    if position.y + 1 < dimensions.height {
        adjacent.push((
            Position {
                x: position.x,
                y: position.y + 1,
            },
            "down",
        ));
    } else if supports_wrapping(map.scroll_type, "down", dimensions.height) {
        adjacent.push((
            Position {
                x: position.x,
                y: 0,
            },
            "down",
        ));
    }
    if position.x > 0 {
        adjacent.push((
            Position {
                x: position.x - 1,
                y: position.y,
            },
            "left",
        ));
    } else if supports_wrapping(map.scroll_type, "left", dimensions.width) {
        adjacent.push((
            Position {
                x: dimensions.width - 1,
                y: position.y,
            },
            "left",
        ));
    }
    adjacent
}

fn supports_wrapping(scroll_type: Option<i32>, direction: &str, axis_length: u32) -> bool {
    axis_length > 1
        && matches!(
            (scroll_type, direction),
            (Some(1), "up" | "down")
                | (Some(2), "left" | "right")
                | (Some(3), "up" | "right" | "down" | "left")
        )
}

fn opposite_direction(direction: &str) -> &'static str {
    match direction {
        "up" => "down",
        "right" => "left",
        "down" => "up",
        "left" => "right",
        _ => "unknown",
    }
}

fn check_explicit_move(
    context: &AnalysisContext<'_>,
    from: Position,
    to: Position,
    direction: MoveDirection,
) -> Result<MoveCheck, (&'static str, String)> {
    let (name, dx, dy) = direction.parts();
    let width = i64::from(context.dimensions.width);
    let height = i64::from(context.dimensions.height);
    let x = i64::from(from.x) + dx;
    let y = i64::from(from.y) + dy;
    if (0..width).contains(&x) && (0..height).contains(&y) {
        if i64::from(to.x) != x || i64::from(to.y) != y {
            return Err((
                "direction_destination_mismatch",
                "A direção não leva à coordenada de destino informada.".to_owned(),
            ));
        }
        return Ok(check_move_directed(
            context.map,
            context.chipset,
            context.event_index,
            from,
            to,
            &[],
            name,
        ));
    }
    let wrapped_x = x.rem_euclid(width);
    let wrapped_y = y.rem_euclid(height);
    let is_wrapped_target = i64::from(to.x) == wrapped_x && i64::from(to.y) == wrapped_y;
    let is_unwrapped_target = i64::from(to.x) == x && i64::from(to.y) == y;
    if !is_wrapped_target && !is_unwrapped_target {
        return Err((
            "direction_destination_mismatch",
            "A direção não leva à coordenada de destino informada.".to_owned(),
        ));
    }
    let horizontal_wrap =
        dy == 0 && supports_wrapping(context.map.scroll_type, name, context.dimensions.width);
    let vertical_wrap =
        dx == 0 && supports_wrapping(context.map.scroll_type, name, context.dimensions.height);
    if (horizontal_wrap || vertical_wrap) && is_wrapped_target {
        return Ok(check_move_directed(
            context.map,
            context.chipset,
            context.event_index,
            from,
            to,
            &[],
            name,
        ));
    }
    let edge = check_map_edge(context.map.scroll_type, name);
    Ok(MoveCheck {
        verdict: edge.verdict,
        detail: json!({"direction": name, "reason": edge.reason, "scroll_type": context.map.scroll_type}),
    })
}

fn check_move(
    map: &MapGeometry,
    chipset: &ChipsetPassability,
    event_index: &EventCollisionIndex,
    from: Position,
    to: Position,
    hypothetical_blocked_positions: &[Position],
) -> MoveCheck {
    let direction = match (to.x as i64 - from.x as i64, to.y as i64 - from.y as i64) {
        (0, -1) => "up",
        (1, 0) => "right",
        (0, 1) => "down",
        (-1, 0) => "left",
        _ => {
            return MoveCheck {
                verdict: Verdict::Unknown,
                detail: json!({"reason": "movement_must_be_one_cardinal_tile", "direction": null}),
            };
        }
    };
    check_move_directed(
        map,
        chipset,
        event_index,
        from,
        to,
        hypothetical_blocked_positions,
        direction,
    )
}

fn check_move_directed(
    map: &MapGeometry,
    chipset: &ChipsetPassability,
    event_index: &EventCollisionIndex,
    from: Position,
    to: Position,
    hypothetical_blocked_positions: &[Position],
    direction: &str,
) -> MoveCheck {
    let (from_bit, to_bit) = match direction {
        "up" => (PASS_UP, PASS_DOWN),
        "right" => (PASS_RIGHT, PASS_LEFT),
        "down" => (PASS_DOWN, PASS_UP),
        "left" => (PASS_LEFT, PASS_RIGHT),
        _ => {
            return MoveCheck {
                verdict: Verdict::Unknown,
                detail: json!({"reason": "invalid_direction"}),
            };
        }
    };
    let (Some(width), Some(height), Some(lower), Some(upper), Some(lower_masks), Some(upper_masks)) = (
        map.width,
        map.height,
        map.lower_layer.as_ref(),
        map.upper_layer.as_ref(),
        chipset.lower.as_ref(),
        chipset.upper.as_ref(),
    ) else {
        return MoveCheck {
            verdict: Verdict::Unknown,
            detail: json!({"reason": "passability_data_incomplete"}),
        };
    };
    if from.x >= width || from.y >= height {
        return MoveCheck {
            verdict: Verdict::Unknown,
            detail: json!({"direction": direction, "reason": "origin_out_of_bounds"}),
        };
    }
    let out_of_bounds = to.x >= width || to.y >= height;
    if out_of_bounds {
        let edge = check_map_edge(map.scroll_type, direction);
        return MoveCheck {
            verdict: edge.verdict,
            detail: json!({
                "direction": direction,
                "reason": edge.reason,
                "from": {"x": from.x, "y": from.y},
                "to": {"x": to.x, "y": to.y},
                "scroll_type": map.scroll_type,
            }),
        };
    }
    if hypothetical_blocked_positions.contains(&to) {
        return MoveCheck {
            verdict: Verdict::Blocked,
            detail: json!({
                "direction": direction,
                "reason": "hypothetical_event_occupancy",
                "to": {"x": to.x, "y": to.y},
                "event_collision": {"status": "BLOCKED", "reason": "hypothetical_stationary_event"},
            }),
        };
    }
    let source = check_cell_with_event_override(
        event_index,
        from,
        check_cell(map, lower, upper, lower_masks, upper_masks, from, from_bit),
    );
    let destination = check_cell_with_event_override(
        event_index,
        to,
        check_cell(map, lower, upper, lower_masks, upper_masks, to, to_bit),
    );
    if source.verdict == Verdict::Blocked || destination.verdict == Verdict::Blocked {
        return MoveCheck {
            verdict: Verdict::Blocked,
            detail: json!({
                "direction": direction,
                "source": source.detail,
                "destination": destination.detail,
                "event_collision": {"status": "NOT_NEEDED", "reason": "terrain_already_blocks_movement"},
            }),
        };
    }
    if source.verdict == Verdict::Unknown || destination.verdict == Verdict::Unknown {
        return MoveCheck {
            verdict: Verdict::Unknown,
            detail: json!({
                "direction": direction,
                "source": source.detail,
                "destination": destination.detail,
                "reason": "terrain_data_incomplete",
                "event_collision": check_events(event_index, to, direction),
            }),
        };
    }

    let events = check_events(event_index, to, direction);
    let verdict = match events.get("status").and_then(Value::as_str) {
        Some("BLOCKED") => Verdict::Blocked,
        Some("UNKNOWN") => Verdict::Unknown,
        _ => Verdict::Passable,
    };
    MoveCheck {
        verdict,
        detail: json!({
            "direction": direction,
            "source": source.detail,
            "destination": destination.detail,
            "event_collision": events,
        }),
    }
}

// A below-layer event with a tile graphic can override the map's terrain
// passage on either end of a movement. Its priority and tile flags are not
// modeled yet, so neither a terrain allow nor block proves that cell's result.
fn check_cell_with_event_override(
    event_index: &EventCollisionIndex,
    position: Position,
    mut terrain: TileCheck,
) -> TileCheck {
    let uncertain = !event_index.available
        || event_index.unknown_event_records
        || event_index.unknown_locations
        || event_index
            .by_position
            .get(&(position.x, position.y))
            .is_some_and(|events| {
                events.iter().any(|event| match &event.page {
                    IndexedEventPage::Unknown(_) => true,
                    IndexedEventPage::Active {
                        layer,
                        tile_graphic_id,
                        tile_graphic_index,
                        ..
                    } => {
                        !matches!(layer, Some(0..=2))
                            || (*layer == Some(0)
                                && (tile_graphic_id.is_some_and(|id| id != 0)
                                    || tile_graphic_index.is_some_and(|id| id != 0)))
                    }
                })
            });
    if uncertain {
        terrain.verdict = Verdict::Unknown;
        terrain.detail = json!({
            "x": position.x,
            "y": position.y,
            "reason": "event_tile_override_unmodeled",
            "terrain_without_event_override": terrain.detail,
        });
    }
    terrain
}

struct MapEdgeCheck {
    verdict: Verdict,
    reason: &'static str,
}

fn check_map_edge(scroll_type: Option<i32>, direction: &str) -> MapEdgeCheck {
    let horizontal = matches!(direction, "left" | "right");
    let (looping, unknown_reason) = match (scroll_type, horizontal) {
        (Some(0), _) => (Some(false), None),
        (Some(1), true) => (Some(false), None), // Vertical loop only.
        (Some(1), false) => (Some(true), None),
        (Some(2), true) => (Some(true), None), // Horizontal loop only.
        (Some(2), false) => (Some(false), None),
        (Some(3), _) => (Some(true), None), // Both axes loop.
        (None, _) => (None, Some("map_scroll_type_unavailable")),
        (Some(_), _) => (None, Some("map_scroll_type_unsupported")),
    };
    match looping {
        Some(false) => MapEdgeCheck {
            verdict: Verdict::Blocked,
            reason: "map_edge_no_loop",
        },
        Some(true) => MapEdgeCheck {
            verdict: Verdict::Unknown,
            reason: "map_loop_semantics_unavailable",
        },
        None => MapEdgeCheck {
            verdict: Verdict::Unknown,
            reason: unknown_reason.expect("unknown scroll type has a diagnostic"),
        },
    }
}

fn check_cell(
    map: &MapGeometry,
    lower: &[u32],
    upper: &[u32],
    lower_masks: &[u8],
    upper_masks: &[u8],
    position: Position,
    direction_bit: u8,
) -> TileCheck {
    let Some(width) = map.width else {
        return unknown_cell(position, "map_width_unavailable");
    };
    let index = (position.y as usize)
        .checked_mul(width as usize)
        .and_then(|row| row.checked_add(position.x as usize));
    let Some(index) = index.filter(|index| *index < lower.len() && *index < upper.len()) else {
        return unknown_cell(position, "map_layer_index_invalid");
    };
    let lower_raw = lower[index];
    let upper_raw = upper[index];
    let Some(upper_index) = upper_raw.checked_sub(10_000).map(|value| value as usize) else {
        return TileCheck {
            verdict: Verdict::Unknown,
            detail: json!({"x": position.x, "y": position.y, "upper_tile_id": upper_raw, "reason": "upper_tile_id_unrecognized"}),
        };
    };
    let Some(upper_mask) = upper_masks.get(upper_index).copied() else {
        return TileCheck {
            verdict: Verdict::Unknown,
            detail: json!({"x": position.x, "y": position.y, "upper_tile_id": upper_raw, "upper_passability_index": upper_index, "reason": "upper_passability_index_out_of_range"}),
        };
    };
    if upper_mask & direction_bit == 0 {
        return TileCheck {
            verdict: Verdict::Blocked,
            detail: json!({
                "x": position.x, "y": position.y,
                "lower_tile_id": lower_raw, "upper_tile_id": upper_raw,
                "upper_passability_index": upper_index, "upper_mask": upper_mask,
                "rule": "upper_layer_direction_block",
            }),
        };
    }
    if upper_mask & PASS_ABOVE == 0 {
        return TileCheck {
            verdict: Verdict::Passable,
            detail: json!({
                "x": position.x, "y": position.y,
                "lower_tile_id": lower_raw, "upper_tile_id": upper_raw,
                "upper_passability_index": upper_index, "upper_mask": upper_mask,
                "rule": "upper_layer_allows_direction_without_above_flag",
            }),
        };
    }

    let Some((lower_index, autotile_id)) = lower_passability_index(lower_raw) else {
        return TileCheck {
            verdict: Verdict::Unknown,
            detail: json!({
                "x": position.x, "y": position.y,
                "lower_tile_id": lower_raw, "upper_tile_id": upper_raw,
                "upper_passability_index": upper_index, "upper_mask": upper_mask,
                "reason": "lower_tile_id_unrecognized",
            }),
        };
    };
    let Some(lower_mask) = lower_masks.get(lower_index).copied() else {
        return TileCheck {
            verdict: Verdict::Unknown,
            detail: json!({
                "x": position.x, "y": position.y,
                "lower_tile_id": lower_raw, "lower_passability_index": lower_index,
                "upper_tile_id": upper_raw, "upper_passability_index": upper_index,
                "reason": "lower_passability_index_out_of_range",
            }),
        };
    };
    let wall_autotile_opening = lower_mask & PASS_WALL != 0
        && autotile_id.is_some_and(|id| {
            (20..=23).contains(&id) || (33..=37).contains(&id) || matches!(id, 42 | 43 | 45 | 46)
        });
    let lower_allows = wall_autotile_opening || lower_mask & direction_bit != 0;
    let verdict = if lower_allows {
        Verdict::Passable
    } else {
        Verdict::Blocked
    };
    TileCheck {
        verdict,
        detail: json!({
            "x": position.x, "y": position.y,
            "lower_tile_id": lower_raw, "lower_passability_index": lower_index,
            "lower_mask": lower_mask, "lower_autotile_id": autotile_id,
            "upper_tile_id": upper_raw, "upper_passability_index": upper_index,
            "upper_mask": upper_mask,
            "rule": if wall_autotile_opening { "lower_wall_autotile_opening" } else if lower_allows { "lower_layer_direction_allow" } else { "lower_layer_direction_block" },
        }),
    }
}

fn lower_passability_index(raw: u32) -> Option<(usize, Option<u32>)> {
    match raw {
        0..=1999 => Some(((raw / 1000) as usize, None)),
        2000..=2999 => Some(((raw / 1000) as usize, None)),
        3000..=3149 => Some((((raw - 3000) / 50 + 3) as usize, None)),
        4000..=4599 => Some((((raw - 4000) / 50 + 6) as usize, Some((raw - 4000) % 50))),
        5000..=5143 => Some(((raw - 5000 + 18) as usize, None)),
        _ => None,
    }
}

fn event_collision_index(
    report: &Value,
    map_id: u32,
    runtime: &RuntimeState,
) -> EventCollisionIndex {
    let Some(events) = report.get("events").and_then(Value::as_array) else {
        return EventCollisionIndex::default();
    };
    let mut index = EventCollisionIndex {
        available: true,
        ..EventCollisionIndex::default()
    };
    for event in events
        .iter()
        .filter(|event| event.get("map_id").and_then(Value::as_u64) == Some(u64::from(map_id)))
    {
        let id = event.get("id").and_then(Value::as_u64);
        let page = match select_active_page(event, runtime) {
            Ok(Some(page)) => {
                let graphic = page.get("graphic");
                let has_empty_character_name = graphic
                    .and_then(|value| value.get("character_name"))
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty);
                IndexedEventPage::Active {
                    layer: page
                        .get("layer")
                        .and_then(|value| value.get("code"))
                        .and_then(Value::as_i64),
                    trigger: page
                        .get("trigger")
                        .and_then(|value| value.get("code"))
                        .and_then(Value::as_i64),
                    tile_graphic_id: graphic
                        .and_then(|value| value.get("tile_id"))
                        .and_then(Value::as_i64),
                    tile_graphic_index: has_empty_character_name
                        .then(|| graphic.and_then(|value| value.get("character_index")))
                        .flatten()
                        .and_then(Value::as_i64),
                }
            }
            Ok(None) => continue,
            Err(reason) => IndexedEventPage::Unknown(reason),
        };
        let (Some(x), Some(y)) = (
            event.get("x").and_then(Value::as_u64),
            event.get("y").and_then(Value::as_u64),
        ) else {
            index.unknown_locations = true;
            continue;
        };
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            index.unknown_locations = true;
            continue;
        };
        if matches!(&page, IndexedEventPage::Active { .. }) {
            index.occupied_positions.insert((x, y));
        }
        index
            .by_position
            .entry((x, y))
            .or_default()
            .push(IndexedEvent { id, page });
    }
    index
}

fn check_events(event_index: &EventCollisionIndex, to: Position, direction: &str) -> Value {
    if !event_index.available {
        return json!({"status": "UNKNOWN", "reason": "event_index_unavailable"});
    }
    let mut diagnostics = Vec::new();
    if event_index.unknown_event_records {
        diagnostics.push(json!({
            "reason": "event_record_unavailable",
            "status": "UNKNOWN",
            "message": "Um ou mais registros de evento não puderam ser indexados; a colisão do mapa é inconclusiva."
        }));
    }
    if event_index.unknown_locations {
        diagnostics.push(json!({
            "reason": "event_position_unavailable",
            "status": "UNKNOWN",
            "message": "Há evento(s) no mapa sem coordenadas legíveis; colisões não podem ser descartadas."
        }));
    }
    let mut blocked = Vec::new();
    if let Some(events) = event_index.by_position.get(&(to.x, to.y)) {
        for event in events {
            match &event.page {
                IndexedEventPage::Unknown(reason) => {
                    diagnostics
                        .push(json!({"event_id": event.id, "reason": reason, "status": "UNKNOWN"}));
                }
                IndexedEventPage::Active {
                    layer,
                    trigger,
                    tile_graphic_id,
                    tile_graphic_index,
                } => {
                    if matches!(*trigger, Some(1 | 2)) {
                        diagnostics.push(json!({"event_id": event.id, "reason": "event_trigger_effect_unmodeled", "trigger": trigger, "status": "UNKNOWN"}));
                        continue;
                    }
                    if !matches!(*trigger, Some(0 | 3 | 4)) {
                        diagnostics.push(json!({"event_id": event.id, "reason": "event_trigger_unmodeled", "trigger": trigger, "status": "UNKNOWN"}));
                        continue;
                    }
                    if *layer == Some(1) {
                        blocked.push(
                            json!({"event_id": event.id, "reason": "active_same_layer_event"}),
                        );
                        continue;
                    }
                    let has_tile_graphic = tile_graphic_id.is_some_and(|tile_id| tile_id != 0)
                        || tile_graphic_index.is_some_and(|index| index != 0);
                    if has_tile_graphic {
                        diagnostics.push(json!({
                            "event_id": event.id,
                            "reason": "event_tile_graphic_collision_unmodeled",
                            "tile_id": tile_graphic_id.filter(|tile_id| *tile_id != 0),
                            "tile_index": tile_graphic_index.filter(|index| *index != 0),
                            "status": "UNKNOWN"
                        }));
                        continue;
                    }
                    if !matches!(*layer, Some(0..=2)) {
                        diagnostics.push(json!({"event_id": event.id, "reason": "event_layer_unknown", "layer": layer, "status": "UNKNOWN"}));
                    }
                }
            }
        }
    }

    if !blocked.is_empty() {
        json!({"status": "BLOCKED", "direction": direction, "blocked_by": blocked, "diagnostics": diagnostics})
    } else if !diagnostics.is_empty() {
        json!({"status": "UNKNOWN", "direction": direction, "diagnostics": diagnostics})
    } else {
        json!({"status": "PASSABLE", "direction": direction, "blocked_by": [], "diagnostics": []})
    }
}

fn unsupported_map_runtime(
    report: &Value,
    map_id: u32,
    runtime: &RuntimeState,
) -> Option<(&'static str, String)> {
    let Some(events) = report.get("events").and_then(Value::as_array) else {
        return Some((
            "event_index_unavailable",
            "A lista semântica de eventos não está disponível.".to_owned(),
        ));
    };
    for event in events
        .iter()
        .filter(|event| event.get("map_id").and_then(Value::as_u64) == Some(u64::from(map_id)))
    {
        match select_active_page(event, runtime) {
            Ok(Some(page)) => {
                let movement = page
                    .get("movement")
                    .and_then(|value| value.get("move_type"))
                    .and_then(|value| value.get("code"))
                    .and_then(Value::as_i64);
                if movement != Some(0) {
                    return Some((
                        "event_movement_unmodeled",
                        "Há evento ativo com movimento dinâmico ou desconhecido; o snapshot não representa sua posição atual.".to_owned(),
                    ));
                }
                let trigger = page
                    .get("trigger")
                    .and_then(|value| value.get("code"))
                    .and_then(Value::as_i64);
                if !matches!(trigger, Some(0..=4)) {
                    return Some((
                        "event_trigger_unmodeled",
                        "Há evento ativo com trigger ausente ou código não suportado; o analisador não pode excluir efeitos de runtime.".to_owned(),
                    ));
                }
                if matches!(trigger, Some(3 | 4)) && !autonomous_page_is_passability_neutral(page) {
                    return Some((
                        "autonomous_event_unmodeled",
                        "Há evento ativo Auto Start/Parallel com comandos fora da lista neutra de passabilidade; o analisador não executa o interpretador.".to_owned(),
                    ));
                }
            }
            Ok(None) => {}
            Err(reason) => {
                let may_change_runtime = event
                    .get("page_details")
                    .and_then(Value::as_array)
                    .is_some_and(|pages| {
                        pages.iter().any(|page| {
                            let trigger = page
                                .get("trigger")
                                .and_then(|value| value.get("code"))
                                .and_then(Value::as_i64);
                            let movement = page
                                .get("movement")
                                .and_then(|value| value.get("move_type"))
                                .and_then(|value| value.get("code"))
                                .and_then(Value::as_i64);
                            matches!(trigger, Some(3 | 4))
                                || movement.is_some_and(|value| value != 0)
                        })
                    });
                if may_change_runtime {
                    return Some((
                        "event_runtime_state_unknown",
                        format!(
                            "Não foi possível selecionar uma página que pode alterar o estado: {reason}."
                        ),
                    ));
                }
            }
        }
    }
    None
}

fn runtime_unknown_result(
    query: &MapPassabilityQuery,
    map: &MapGeometry,
    chipset: &ChipsetPassability,
    code: &str,
    reason: &str,
) -> Value {
    let mut result = json!({
        "map_id": query.map_id,
        "mode": match query.mode {
            QueryMode::Move => "move",
            QueryMode::Route => "route",
            QueryMode::Candidates => "candidates",
        },
        "status": "UNKNOWN",
        "analysis_complete": false,
        "diagnostics": data_diagnostics(map, chipset),
        "reason": {"code": code, "message": reason},
    });
    if let Some(object) = result.as_object_mut() {
        match query.mode {
            QueryMode::Move => {
                if let Some(from) = query.from {
                    object.insert("from".to_owned(), json!({"x": from.x, "y": from.y}));
                }
                if let Some(to) = query.to {
                    object.insert("to".to_owned(), json!({"x": to.x, "y": to.y}));
                }
            }
            QueryMode::Route => {
                object.insert("reachable".to_owned(), Value::Null);
                if let Some(start) = query.start {
                    object.insert("start".to_owned(), json!({"x": start.x, "y": start.y}));
                }
                if let Some(goal) = query.goal {
                    object.insert("goal".to_owned(), json!({"x": goal.x, "y": goal.y}));
                }
                object.insert("path".to_owned(), json!([]));
            }
            QueryMode::Candidates => {
                object.insert("candidates".to_owned(), json!([]));
                object.insert("blocked_candidates".to_owned(), json!([]));
                object.insert("tested_positions".to_owned(), json!(0));
                object.insert("blocked_positions".to_owned(), json!(0));
                object.insert("blocked_candidates_truncated".to_owned(), json!(false));
                object.insert("unknown_positions".to_owned(), json!(0));
                object.insert("search_truncated".to_owned(), json!(false));
                if let Some(center) = query.center {
                    object.insert("center".to_owned(), json!({"x": center.x, "y": center.y}));
                }
                if let Some(origin) = query.origin {
                    object.insert("origin".to_owned(), json!({"x": origin.x, "y": origin.y}));
                }
                if let Some(radius) = query.radius {
                    object.insert("radius".to_owned(), json!(radius));
                }
                if let Some(limit) = query.candidate_limit {
                    object.insert("candidate_limit".to_owned(), json!(limit));
                }
            }
        }
    }
    result
}

fn autonomous_page_is_passability_neutral(page: &Value) -> bool {
    let Some(layer) = page
        .get("layer")
        .and_then(|value| value.get("code"))
        .and_then(Value::as_i64)
    else {
        return false;
    };
    let Some(commands) = page.get("commands").and_then(Value::as_array) else {
        return false;
    };
    // These IDs are limited to presentation/UI, labels, stopping the event, and
    // comments. Deleting an event is neutral only when its layer is known not
    // to collide with the player; every other command fails closed.
    commands.iter().all(|command| {
        let Some(code) = command.get("code").and_then(Value::as_i64) else {
            return false;
        };
        matches!(code, 11030 | 11110 | 11960 | 12110 | 12310 | 12410 | 22410)
            || (code == 12320 && matches!(layer, 0 | 2))
    })
}

fn select_active_page<'a>(
    event: &'a Value,
    runtime: &RuntimeState,
) -> Result<Option<&'a Value>, String> {
    let pages = event
        .get("page_details")
        .and_then(Value::as_array)
        .ok_or_else(|| "event_pages_unavailable".to_owned())?;
    for page in pages.iter().rev() {
        match evaluate_condition(page.get("condition"), runtime) {
            ConditionResult::True => return Ok(Some(page)),
            ConditionResult::False => continue,
            ConditionResult::Unknown(reason) => return Err(reason),
        }
    }
    Ok(None)
}

fn evaluate_condition(condition: Option<&Value>, runtime: &RuntimeState) -> ConditionResult {
    let Some(condition) = condition.filter(|condition| !condition.is_null()) else {
        return ConditionResult::True;
    };
    if condition.get("flags_present").and_then(Value::as_bool) != Some(true) {
        return ConditionResult::Unknown("condition_flags_unavailable".to_owned());
    }
    let mut unknown = None;
    for (field, id_field) in [("switch_a", "switch_a_id"), ("switch_b", "switch_b_id")] {
        match condition.get(field).and_then(Value::as_bool) {
            Some(false) => {}
            Some(true) => match condition
                .get(id_field)
                .and_then(Value::as_u64)
                .and_then(|id| u32::try_from(id).ok())
            {
                Some(id) => match runtime.switches.get(&id) {
                    Some(true) => {}
                    Some(false) => return ConditionResult::False,
                    None => unknown = Some(format!("switch_{id}_state_unknown")),
                },
                None => unknown = Some(format!("{id_field}_missing")),
            },
            None => unknown = Some(format!("{field}_flag_unknown")),
        }
    }
    match condition.get("variable").and_then(Value::as_bool) {
        Some(false) => {}
        Some(true) => {
            let id = condition
                .get("variable_id")
                .and_then(Value::as_u64)
                .and_then(|id| u32::try_from(id).ok());
            let expected = condition
                .get("variable_value")
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok());
            let comparison = condition
                .get("variable_comparison")
                .and_then(|value| value.get("code"))
                .and_then(Value::as_i64);
            match (id, expected, comparison) {
                (Some(id), Some(expected), Some(comparison)) => match runtime.variables.get(&id) {
                    None => unknown = Some(format!("variable_{id}_state_unknown")),
                    Some(actual) => {
                        let satisfied = match comparison {
                            0 => *actual == expected,
                            1 => *actual >= expected,
                            2 => *actual <= expected,
                            3 => *actual > expected,
                            4 => *actual < expected,
                            5 => *actual != expected,
                            _ => {
                                unknown = Some("variable_comparison_unsupported".to_owned());
                                true
                            }
                        };
                        if !satisfied {
                            return ConditionResult::False;
                        }
                    }
                },
                _ => unknown = Some("variable_condition_incomplete".to_owned()),
            }
        }
        None => unknown = Some("variable_flag_unknown".to_owned()),
    }
    for (field, id_field, states) in [
        ("item", "item_id", &runtime.items),
        ("actor", "actor_id", &runtime.actors),
    ] {
        match condition.get(field).and_then(Value::as_bool) {
            Some(false) => {}
            Some(true) => {
                let id = condition
                    .get(id_field)
                    .and_then(Value::as_u64)
                    .and_then(|id| u32::try_from(id).ok());
                match id {
                    Some(id) => match states.get(&id) {
                        Some(true) => {}
                        Some(false) => return ConditionResult::False,
                        None => unknown = Some(format!("{field}_state_unknown")),
                    },
                    None => unknown = Some(format!("{id_field}_missing")),
                }
            }
            None => unknown = Some(format!("{field}_flag_unknown")),
        }
    }
    for field in ["timer", "timer2"] {
        match condition.get(field).and_then(Value::as_bool) {
            Some(false) => {}
            Some(true) => unknown = Some(format!("{field}_condition_unsupported")),
            None => unknown = Some(format!("{field}_flag_unknown")),
        }
    }
    match unknown {
        Some(reason) => ConditionResult::Unknown(reason),
        None => ConditionResult::True,
    }
}

fn runtime_state_summary(runtime: &RuntimeState) -> Value {
    json!({
        "switches": runtime.switches,
        "variables": runtime.variables,
        "items": runtime.items,
        "actors": runtime.actors,
        "semantics": "only_supplied_values_are_known"
    })
}

fn data_diagnostics(map: &MapGeometry, chipset: &ChipsetPassability) -> Vec<Value> {
    map.diagnostics
        .iter()
        .map(|message| json!({"source": "LMU", "message": message}))
        .chain(
            chipset
                .diagnostics
                .iter()
                .map(|message| json!({"source": "LDB ChipSet", "message": message})),
        )
        .collect()
}

fn unknown_result(query: &MapPassabilityQuery, code: &str, message: &str) -> Value {
    let mut result = json!({
        "map_id": query.map_id,
        "mode": query_mode_name(query.mode),
        "status": "UNKNOWN",
        "analysis_complete": false,
        "diagnostics": [{"code": code, "message": message}],
        "runtime_state": runtime_state_summary(&query.runtime_state),
    });
    if let Some(object) = result.as_object_mut() {
        match query.mode {
            QueryMode::Move => {
                if let Some(from) = query.from {
                    object.insert("from".to_owned(), json!({"x": from.x, "y": from.y}));
                }
                if let Some(to) = query.to {
                    object.insert("to".to_owned(), json!({"x": to.x, "y": to.y}));
                }
            }
            QueryMode::Route => {
                object.insert("reachable".to_owned(), Value::Null);
                object.insert("path".to_owned(), json!([]));
                if let Some(start) = query.start {
                    object.insert("start".to_owned(), json!({"x": start.x, "y": start.y}));
                }
                if let Some(goal) = query.goal {
                    object.insert("goal".to_owned(), json!({"x": goal.x, "y": goal.y}));
                }
            }
            QueryMode::Candidates => {
                object.insert("candidates".to_owned(), json!([]));
                object.insert("blocked_candidates".to_owned(), json!([]));
                object.insert("tested_positions".to_owned(), json!(0));
                object.insert("blocked_positions".to_owned(), json!(0));
                object.insert("blocked_candidates_truncated".to_owned(), json!(false));
                object.insert("unknown_positions".to_owned(), json!(0));
                object.insert("search_truncated".to_owned(), json!(false));
                if let Some(center) = query.center {
                    object.insert("center".to_owned(), json!({"x": center.x, "y": center.y}));
                }
                if let Some(origin) = query.origin {
                    object.insert("origin".to_owned(), json!({"x": origin.x, "y": origin.y}));
                }
                if let Some(radius) = query.radius {
                    object.insert("radius".to_owned(), json!(radius));
                }
                if let Some(limit) = query.candidate_limit {
                    object.insert("candidate_limit".to_owned(), json!(limit));
                }
            }
        }
    }
    result
}

fn query_mode_name(mode: QueryMode) -> &'static str {
    match mode {
        QueryMode::Move => "move",
        QueryMode::Route => "route",
        QueryMode::Candidates => "candidates",
    }
}

fn route_unknown(
    query: &MapPassabilityQuery,
    endpoints: RouteEndpoints,
    nodes_visited: usize,
    max_nodes: usize,
    hypothetical_blocked_positions: &[Position],
    unknown_edges: RouteUnknownEdges<'_>,
    reason: &str,
) -> Value {
    let RouteEndpoints { start, goal } = endpoints;
    json!({
        "map_id": query.map_id,
        "mode": "route",
        "start": {"x": start.x, "y": start.y},
        "goal": {"x": goal.x, "y": goal.y},
        "status": "UNKNOWN",
        "reachable": Value::Null,
        "analysis_complete": false,
        "nodes_visited": nodes_visited,
        "max_nodes": max_nodes,
        "path": [],
        "hypothetical_blocked_positions": hypothetical_blocked_positions,
        "unknown_edges_seen": unknown_edges.seen,
        "unknown_edge_examples": unknown_edges.examples,
        "unknown_edge_examples_truncated": unknown_edges.truncated,
        "reason": reason,
    })
}

fn unknown_cell(position: Position, reason: &str) -> TileCheck {
    TileCheck {
        verdict: Verdict::Unknown,
        detail: json!({"x": position.x, "y": position.y, "reason": reason}),
    }
}

fn index(position: Position, width: u32) -> usize {
    position.y as usize * width as usize + position.x as usize
}

fn position_from_index(index: usize, width: u32) -> Position {
    Position {
        x: (index % width as usize) as u32,
        y: (index / width as usize) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn runtime_state_accepts_positive_numeric_json_object_keys() {
        let state: RuntimeState = serde_json::from_value(json!({
            "switches": { "12": true },
            "variables": { "100": 0 },
            "items": {},
            "actors": { "3": false }
        }))
        .unwrap();
        assert_eq!(state.switches.get(&12), Some(&true));
        assert_eq!(state.variables.get(&100), Some(&0));
        assert_eq!(state.actors.get(&3), Some(&false));
    }

    #[test]
    fn runtime_state_rejects_zero_invalid_and_aliased_numeric_keys() {
        for value in [
            json!({ "switches": { "0": true } }),
            json!({ "switches": { "01": true } }),
            json!({ "variables": { "not-an-id": 2 } }),
            json!({ "actors": { "01": true, "1": false } }),
        ] {
            assert!(serde_json::from_value::<RuntimeState>(value).is_err());
        }
    }

    fn map_and_chipset(
        lower_id: u32,
        upper_id: u32,
        lower_mask: u8,
        upper_mask: u8,
    ) -> (MapGeometry, ChipsetPassability) {
        let mut lower = vec![0_u8; 162];
        let mut upper = vec![0_u8; 144];
        lower[0] = lower_mask;
        upper[0] = upper_mask;
        (
            MapGeometry {
                width: Some(1),
                height: Some(1),
                chipset_id: Some(1),
                scroll_type: Some(0),
                lower_layer: Some(vec![lower_id]),
                upper_layer: Some(vec![upper_id]),
                events_incomplete: false,
                diagnostics: vec![],
            },
            ChipsetPassability {
                name: Some("test".into()),
                lower: Some(lower),
                upper: Some(upper),
                diagnostics: vec![],
            },
        )
    }

    fn open_project_data(width: u32, height: u32) -> PassabilityProjectData {
        let cell_count = (width * height) as usize;
        let mut data = PassabilityProjectData::default();
        data.maps.insert(
            1,
            MapGeometry {
                width: Some(width),
                height: Some(height),
                chipset_id: Some(1),
                scroll_type: Some(0),
                lower_layer: Some(vec![0; cell_count]),
                upper_layer: Some(vec![10_000; cell_count]),
                events_incomplete: false,
                diagnostics: vec![],
            },
        );
        data.chipsets.insert(
            1,
            ChipsetPassability {
                name: Some("test".into()),
                lower: Some(vec![0x0f; 162]),
                upper: Some(vec![0x0f; 144]),
                diagnostics: vec![],
            },
        );
        data
    }

    fn candidate_query(
        center: Position,
        radius: u32,
        origin: Option<Position>,
    ) -> MapPassabilityQuery {
        MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Candidates,
            direction: None,
            from: None,
            to: None,
            start: None,
            goal: None,
            center: Some(center),
            origin,
            radius: Some(radius),
            candidate_limit: Some(20),
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState::default(),
            max_nodes: Some(100),
        }
    }

    #[test]
    fn decodes_standard_lower_tile_blocks_without_guessing_unknown_ranges() {
        assert_eq!(lower_passability_index(0), Some((0, None)));
        assert_eq!(lower_passability_index(1999), Some((1, None)));
        assert_eq!(lower_passability_index(2000), Some((2, None)));
        assert_eq!(lower_passability_index(3000), Some((3, None)));
        assert_eq!(lower_passability_index(4050), Some((7, Some(0))));
        assert_eq!(lower_passability_index(5127), Some((145, None)));
        assert_eq!(lower_passability_index(3150), None);
        assert_eq!(lower_passability_index(4600), None);
    }

    #[test]
    fn map_edges_distinguish_horizontal_and_vertical_looping() {
        let cases = [
            (Some(0), "right", Verdict::Blocked, "map_edge_no_loop"),
            (Some(0), "down", Verdict::Blocked, "map_edge_no_loop"),
            (Some(1), "right", Verdict::Blocked, "map_edge_no_loop"),
            (
                Some(1),
                "down",
                Verdict::Unknown,
                "map_loop_semantics_unavailable",
            ),
            (
                Some(2),
                "right",
                Verdict::Unknown,
                "map_loop_semantics_unavailable",
            ),
            (Some(2), "down", Verdict::Blocked, "map_edge_no_loop"),
            (
                Some(3),
                "right",
                Verdict::Unknown,
                "map_loop_semantics_unavailable",
            ),
            (
                Some(3),
                "down",
                Verdict::Unknown,
                "map_loop_semantics_unavailable",
            ),
            (
                None,
                "right",
                Verdict::Unknown,
                "map_scroll_type_unavailable",
            ),
            (
                Some(99),
                "down",
                Verdict::Unknown,
                "map_scroll_type_unsupported",
            ),
        ];

        for (scroll_type, direction, expected_verdict, expected_reason) in cases {
            let edge = check_map_edge(scroll_type, direction);
            assert_eq!(
                edge.verdict, expected_verdict,
                "{scroll_type:?} {direction}"
            );
            assert_eq!(edge.reason, expected_reason, "{scroll_type:?} {direction}");
        }
    }

    #[test]
    fn movement_query_uses_the_non_looping_axis_at_map_edges() {
        let mut data = open_project_data(2, 2);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(1); // Vertical loop only.
        let chipset = data.chipsets.get(&1).unwrap();
        let event_index = EventCollisionIndex {
            available: true,
            ..EventCollisionIndex::default()
        };

        let horizontal_edge = check_move(
            map,
            chipset,
            &event_index,
            Position { x: 1, y: 0 },
            Position { x: 2, y: 0 },
            &[],
        );
        assert_eq!(horizontal_edge.verdict, Verdict::Blocked);
        assert_eq!(horizontal_edge.detail["reason"], "map_edge_no_loop");

        let vertical_edge = check_move(
            map,
            chipset,
            &event_index,
            Position { x: 0, y: 1 },
            Position { x: 0, y: 2 },
            &[],
        );
        assert_eq!(vertical_edge.verdict, Verdict::Unknown);
        assert_eq!(
            vertical_edge.detail["reason"],
            "map_loop_semantics_unavailable"
        );

        let invalid_origin = check_move(
            map,
            chipset,
            &event_index,
            Position { x: 2, y: 0 },
            Position { x: 3, y: 0 },
            &[],
        );
        assert_eq!(invalid_origin.verdict, Verdict::Unknown);
        assert_eq!(invalid_origin.detail["reason"], "origin_out_of_bounds");
    }

    #[test]
    fn upper_layer_direction_and_above_flags_control_lower_layer_check() {
        let (map, mut chipset) = map_and_chipset(0, 10000, PASS_DOWN, PASS_DOWN);
        let check = check_cell(
            &map,
            map.lower_layer.as_ref().unwrap(),
            map.upper_layer.as_ref().unwrap(),
            chipset.lower.as_ref().unwrap(),
            chipset.upper.as_ref().unwrap(),
            Position { x: 0, y: 0 },
            PASS_DOWN,
        );
        assert_eq!(check.verdict, Verdict::Passable);
        chipset.upper.as_mut().unwrap()[0] = PASS_UP;
        let check = check_cell(
            &map,
            map.lower_layer.as_ref().unwrap(),
            map.upper_layer.as_ref().unwrap(),
            chipset.lower.as_ref().unwrap(),
            chipset.upper.as_ref().unwrap(),
            Position { x: 0, y: 0 },
            PASS_DOWN,
        );
        assert_eq!(check.verdict, Verdict::Blocked);
    }

    #[test]
    fn lower_layer_direction_is_checked_when_upper_says_above() {
        let (map, chipset) = map_and_chipset(0, 10000, PASS_DOWN, PASS_DOWN | PASS_ABOVE);
        let check = check_cell(
            &map,
            map.lower_layer.as_ref().unwrap(),
            map.upper_layer.as_ref().unwrap(),
            chipset.lower.as_ref().unwrap(),
            chipset.upper.as_ref().unwrap(),
            Position { x: 0, y: 0 },
            PASS_DOWN,
        );
        assert_eq!(check.verdict, Verdict::Passable);
        let blocked = check_cell(
            &map,
            map.lower_layer.as_ref().unwrap(),
            map.upper_layer.as_ref().unwrap(),
            chipset.lower.as_ref().unwrap(),
            chipset.upper.as_ref().unwrap(),
            Position { x: 0, y: 0 },
            PASS_UP,
        );
        assert_eq!(blocked.verdict, Verdict::Blocked);
    }

    #[test]
    fn only_supported_wall_autotile_shapes_open_the_lower_layer() {
        let (mut map, mut chipset) = map_and_chipset(4533, 10000, 0, 0x1f);
        chipset.lower.as_mut().unwrap()[16] = PASS_WALL | PASS_ABOVE;

        let opening = check_cell(
            &map,
            map.lower_layer.as_ref().unwrap(),
            map.upper_layer.as_ref().unwrap(),
            chipset.lower.as_ref().unwrap(),
            chipset.upper.as_ref().unwrap(),
            Position { x: 0, y: 0 },
            PASS_DOWN,
        );
        assert_eq!(opening.verdict, Verdict::Passable);
        assert_eq!(opening.detail["lower_autotile_id"], 33);
        assert_eq!(opening.detail["rule"], "lower_wall_autotile_opening");

        map.lower_layer.as_mut().unwrap()[0] = 4541;
        let solid_wall = check_cell(
            &map,
            map.lower_layer.as_ref().unwrap(),
            map.upper_layer.as_ref().unwrap(),
            chipset.lower.as_ref().unwrap(),
            chipset.upper.as_ref().unwrap(),
            Position { x: 0, y: 0 },
            PASS_DOWN,
        );
        assert_eq!(solid_wall.verdict, Verdict::Blocked);
        assert_eq!(solid_wall.detail["lower_autotile_id"], 41);
        assert_eq!(solid_wall.detail["rule"], "lower_layer_direction_block");
    }

    #[test]
    fn lower_autotile_22_with_zero_mask_blocks_entry() {
        for (name, direction) in [
            ("down", PASS_DOWN),
            ("left", PASS_LEFT),
            ("right", PASS_RIGHT),
            ("up", PASS_UP),
        ] {
            let (map, mut chipset) = map_and_chipset(
                4172,
                10000,
                0,
                PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP | PASS_ABOVE,
            );
            let lower_masks = chipset.lower.as_mut().unwrap();
            lower_masks.fill(PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP);
            lower_masks[9] = 0;
            let check = check_cell(
                &map,
                map.lower_layer.as_ref().unwrap(),
                map.upper_layer.as_ref().unwrap(),
                chipset.lower.as_ref().unwrap(),
                chipset.upper.as_ref().unwrap(),
                Position { x: 0, y: 0 },
                direction,
            );
            assert_eq!(check.verdict, Verdict::Blocked, "{name}");
            assert_eq!(check.detail["lower_autotile_id"], 22, "{name}");
            assert_eq!(check.detail["lower_passability_index"], 9, "{name}");
            assert_eq!(check.detail["lower_mask"], 0, "{name}");
            assert_eq!(
                check.detail["rule"], "lower_layer_direction_block",
                "{name}"
            );
        }
    }

    #[test]
    fn move_from_zero_mask_autotile_is_blocked_when_destination_allows_direction() {
        let mut data = open_project_data(1, 2);
        let map = data.maps.get_mut(&1).unwrap();
        map.lower_layer = Some(vec![4143, 4172]);
        let chipset = data.chipsets.get_mut(&1).unwrap();
        let lower_masks = chipset.lower.as_mut().unwrap();
        lower_masks.fill(0);
        lower_masks[8] = PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP;
        lower_masks[9] = 0;
        chipset
            .upper
            .as_mut()
            .unwrap()
            .fill(PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP | PASS_ABOVE);

        let map = data.maps.get(&1).unwrap();
        let chipset = data.chipsets.get(&1).unwrap();
        let events = event_collision_index(&json!({"events": []}), 1, &RuntimeState::default());
        let result = check_move(
            map,
            chipset,
            &events,
            Position { x: 0, y: 1 },
            Position { x: 0, y: 0 },
            &[],
        );

        assert_eq!(result.verdict, Verdict::Blocked);
        assert_eq!(result.detail["direction"], "up");
        assert_eq!(result.detail["source"]["lower_tile_id"], 4172);
        assert_eq!(result.detail["source"]["lower_autotile_id"], 22);
        assert_eq!(result.detail["source"]["lower_passability_index"], 9);
        assert_eq!(result.detail["source"]["lower_mask"], 0);
        assert_eq!(
            result.detail["source"]["rule"],
            "lower_layer_direction_block"
        );
        assert_eq!(result.detail["destination"]["lower_tile_id"], 4143);
        assert_eq!(result.detail["destination"]["lower_autotile_id"], 43);
        assert_eq!(result.detail["destination"]["lower_passability_index"], 8);
        assert_eq!(result.detail["destination"]["lower_mask"], 15);
        assert_eq!(
            result.detail["destination"]["rule"],
            "lower_layer_direction_allow"
        );
    }

    #[test]
    fn move_from_zero_mask_autotile_21_blocks_all_four_exit_directions() {
        let mut data = open_project_data(3, 3);
        let center = Position { x: 1, y: 1 };
        let source_index = (center.y * 3 + center.x) as usize;
        let map = data.maps.get_mut(&1).unwrap();
        let lower = map.lower_layer.as_mut().unwrap();
        lower.fill(4143);
        lower[source_index] = 4171;

        let chipset = data.chipsets.get_mut(&1).unwrap();
        let lower_masks = chipset.lower.as_mut().unwrap();
        lower_masks.fill(PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP);
        lower_masks[9] = 0;
        chipset
            .upper
            .as_mut()
            .unwrap()
            .fill(PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP | PASS_ABOVE);

        let events = event_collision_index(&json!({"events": []}), 1, &RuntimeState::default());
        let map = data.maps.get(&1).unwrap();
        let chipset = data.chipsets.get(&1).unwrap();
        for (name, destination) in [
            ("up", Position { x: 1, y: 0 }),
            ("right", Position { x: 2, y: 1 }),
            ("down", Position { x: 1, y: 2 }),
            ("left", Position { x: 0, y: 1 }),
        ] {
            let result = check_move(map, chipset, &events, center, destination, &[]);

            assert_eq!(result.verdict, Verdict::Blocked, "{name}");
            assert_eq!(result.detail["direction"], name, "{name}");
            assert_eq!(result.detail["source"]["lower_tile_id"], 4171, "{name}");
            assert_eq!(result.detail["source"]["lower_autotile_id"], 21, "{name}");
            assert_eq!(result.detail["source"]["lower_mask"], 0, "{name}");
            assert_eq!(
                result.detail["destination"]["lower_tile_id"], 4143,
                "{name}"
            );
            assert_eq!(
                result.detail["destination"]["lower_autotile_id"], 43,
                "{name}"
            );
            assert_eq!(result.detail["destination"]["lower_mask"], 15, "{name}");
            assert_eq!(
                result.detail["event_collision"]["status"], "NOT_NEEDED",
                "{name}"
            );
        }
    }

    #[test]
    fn wall_autotile_openings_cover_all_supported_shapes_and_chipset_blocks() {
        let supported_shapes = [20, 21, 22, 23, 33, 34, 35, 36, 37, 42, 43, 45, 46];

        for block in 0..12_u32 {
            for autotile_id in 0..50_u32 {
                let lower_id = 4000 + block * 50 + autotile_id;
                let mask_index = (block + 6) as usize;
                let (map, mut chipset) = map_and_chipset(
                    lower_id,
                    10000,
                    PASS_WALL,
                    PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP | PASS_ABOVE,
                );
                chipset.lower.as_mut().unwrap()[mask_index] = PASS_WALL;

                let expected = if supported_shapes.contains(&autotile_id) {
                    Verdict::Passable
                } else {
                    Verdict::Blocked
                };
                for (direction_name, direction_bit) in [
                    ("down", PASS_DOWN),
                    ("left", PASS_LEFT),
                    ("right", PASS_RIGHT),
                    ("up", PASS_UP),
                ] {
                    let result = check_cell(
                        &map,
                        map.lower_layer.as_ref().unwrap(),
                        map.upper_layer.as_ref().unwrap(),
                        chipset.lower.as_ref().unwrap(),
                        chipset.upper.as_ref().unwrap(),
                        Position { x: 0, y: 0 },
                        direction_bit,
                    );
                    assert_eq!(
                        result.verdict, expected,
                        "lower tile {lower_id}, autotile shape {autotile_id}, direction {direction_name}"
                    );
                    assert_eq!(result.detail["lower_passability_index"], mask_index);
                    assert_eq!(result.detail["lower_autotile_id"], autotile_id);
                }
            }
        }
    }

    #[test]
    fn incomplete_or_unknown_tile_data_returns_unknown() {
        let (map, chipset) = map_and_chipset(3150, 10000, 0x0f, 0x1f);
        let check = check_cell(
            &map,
            map.lower_layer.as_ref().unwrap(),
            map.upper_layer.as_ref().unwrap(),
            chipset.lower.as_ref().unwrap(),
            chipset.upper.as_ref().unwrap(),
            Position { x: 0, y: 0 },
            PASS_DOWN,
        );
        assert_eq!(check.verdict, Verdict::Unknown);
    }

    #[test]
    fn active_page_uses_explicit_switch_and_variable_state() {
        let event = json!({"page_details":[
            {"condition":{"flags_present":true,"switch_a":false,"switch_b":false,"variable":true,"variable_id":100,"variable_value":1,"variable_comparison":{"code":0},"item":false,"actor":false,"timer":false,"timer2":false},"layer":{"code":1},"movement":{"move_type":{"code":0}}},
            {"condition":null,"layer":{"code":1},"movement":{"move_type":{"code":0}}}
        ]});
        // The higher unconditional page wins; conditions on a lower page are not evaluated.
        let active = select_active_page(&event, &RuntimeState::default())
            .unwrap()
            .unwrap();
        assert_eq!(active["condition"], Value::Null);

        let conditional = json!({"page_details":[
            {"condition":{"flags_present":true,"switch_a":false,"switch_b":false,"variable":true,"variable_id":100,"variable_value":1,"variable_comparison":{"code":0},"item":false,"actor":false,"timer":false,"timer2":false},"layer":{"code":1},"movement":{"move_type":{"code":0}}}
        ]});
        assert_eq!(
            select_active_page(&conditional, &RuntimeState::default()).unwrap_err(),
            "variable_100_state_unknown"
        );
        let runtime = RuntimeState {
            switches: BTreeMap::new(),
            variables: BTreeMap::from([(100, 1)]),
            ..RuntimeState::default()
        };
        assert!(
            select_active_page(&conditional, &runtime)
                .unwrap()
                .is_some()
        );
        let runtime = RuntimeState {
            switches: BTreeMap::new(),
            variables: BTreeMap::from([(100, 0)]),
            ..RuntimeState::default()
        };
        assert!(
            select_active_page(&conditional, &runtime)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn unknown_higher_priority_page_does_not_fall_through_to_unconditional_page() {
        let event = json!({"page_details":[
            {"condition":null,"layer":{"code":1},"movement":{"move_type":{"code":0}}},
            {"condition":{"flags_present":true,"switch_a":true,"switch_a_id":1,"switch_b":false,"variable":false,"item":false,"actor":false,"timer":false,"timer2":false},"layer":{"code":1},"movement":{"move_type":{"code":0}}}
        ]});

        assert_eq!(
            select_active_page(&event, &RuntimeState::default()).unwrap_err(),
            "switch_1_state_unknown"
        );

        let active_with_switch_on = select_active_page(
            &event,
            &RuntimeState {
                switches: BTreeMap::from([(1, true)]),
                ..RuntimeState::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(active_with_switch_on["condition"]["switch_a_id"], 1);

        let active_with_switch_off = select_active_page(
            &event,
            &RuntimeState {
                switches: BTreeMap::from([(1, false)]),
                ..RuntimeState::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(active_with_switch_off["condition"], Value::Null);
    }

    #[test]
    fn multiple_switch_conditions_require_both_known_switches_to_be_on() {
        let condition = json!({
            "flags_present": true,
            "switch_a": true,
            "switch_a_id": 1,
            "switch_b": true,
            "switch_b_id": 2,
            "variable": false,
            "item": false,
            "actor": false,
            "timer": false,
            "timer2": false
        });

        assert_eq!(
            evaluate_condition(Some(&condition), &RuntimeState::default()),
            ConditionResult::Unknown("switch_2_state_unknown".to_owned())
        );

        let both_on = RuntimeState {
            switches: BTreeMap::from([(1, true), (2, true)]),
            ..RuntimeState::default()
        };
        assert_eq!(
            evaluate_condition(Some(&condition), &both_on),
            ConditionResult::True
        );

        let one_off = RuntimeState {
            switches: BTreeMap::from([(1, true), (2, false)]),
            ..RuntimeState::default()
        };
        assert_eq!(
            evaluate_condition(Some(&condition), &one_off),
            ConditionResult::False
        );

        // A known false conjunct makes the page inactive even if another
        // required switch has no supplied runtime value.
        let second_off_first_unknown = RuntimeState {
            switches: BTreeMap::from([(2, false)]),
            ..RuntimeState::default()
        };
        assert_eq!(
            evaluate_condition(Some(&condition), &second_off_first_unknown),
            ConditionResult::False
        );
        let event = json!({"page_details":[
            {"condition":null,"layer":{"code":1}},
            {"condition":condition,"layer":{"code":1}}
        ]});
        let selected = select_active_page(&event, &second_off_first_unknown)
            .unwrap()
            .unwrap();
        assert_eq!(selected["condition"], Value::Null);
    }

    #[test]
    fn timer_page_conditions_remain_unknown_without_timer_runtime_state() {
        for (field, reason, timer, timer2) in [
            ("timer", "timer_condition_unsupported", true, false),
            ("timer2", "timer2_condition_unsupported", false, true),
        ] {
            let condition = json!({
                "flags_present": true,
                "switch_a": false,
                "switch_b": false,
                "variable": false,
                "item": false,
                "actor": false,
                "timer": timer,
                "timer_sec": 30,
                "timer2": timer2,
                "timer2_sec": 45
            });
            let runtime = RuntimeState::default();

            assert_eq!(
                evaluate_condition(Some(&condition), &runtime),
                ConditionResult::Unknown(reason.to_owned()),
                "{field} condition"
            );

            let event = json!({"page_details": [
                {"condition": null, "layer": {"code": 1}},
                {"condition": condition, "layer": {"code": 1}}
            ]});
            assert_eq!(
                select_active_page(&event, &runtime).unwrap_err(),
                reason,
                "{field} condition must not fall through to a lower-priority page"
            );
        }
    }

    #[test]
    fn variable_page_conditions_cover_supported_comparisons_and_fail_closed() {
        let condition = |comparison, expected| {
            json!({
                "flags_present": true,
                "switch_a": false,
                "switch_b": false,
                "variable": true,
                "variable_id": 7,
                "variable_value": expected,
                "variable_comparison": {"code": comparison},
                "item": false,
                "actor": false,
                "timer": false,
                "timer2": false
            })
        };
        let cases = [
            (0, 5, 5, ConditionResult::True),
            (0, 4, 5, ConditionResult::False),
            (1, 5, 5, ConditionResult::True),
            (1, 4, 5, ConditionResult::False),
            (2, 5, 5, ConditionResult::True),
            (2, 6, 5, ConditionResult::False),
            (3, 6, 5, ConditionResult::True),
            (3, 5, 5, ConditionResult::False),
            (4, 4, 5, ConditionResult::True),
            (4, 5, 5, ConditionResult::False),
            (5, 4, 5, ConditionResult::True),
            (5, 5, 5, ConditionResult::False),
        ];

        for (comparison, actual, expected, expected_result) in cases {
            let runtime = RuntimeState {
                switches: BTreeMap::new(),
                variables: BTreeMap::from([(7, actual)]),
                ..RuntimeState::default()
            };
            assert_eq!(
                evaluate_condition(Some(&condition(comparison, expected)), &runtime),
                expected_result,
                "comparison code {comparison}, actual {actual}, expected {expected}"
            );
        }

        let runtime = RuntimeState {
            switches: BTreeMap::new(),
            variables: BTreeMap::from([(7, 5)]),
            ..RuntimeState::default()
        };
        assert_eq!(
            evaluate_condition(Some(&condition(6, 5)), &runtime),
            ConditionResult::Unknown("variable_comparison_unsupported".to_owned())
        );
    }

    #[test]
    fn item_and_actor_page_conditions_require_explicit_party_state() {
        let condition = |field: &str, id_field: &str, id: u32| {
            let mut value = json!({
                "flags_present": true,
                "switch_a": false,
                "switch_b": false,
                "variable": false,
                "item": false,
                "actor": false,
                "timer": false,
                "timer2": false
            });
            let object = value.as_object_mut().unwrap();
            object.insert(field.to_owned(), json!(true));
            object.insert(id_field.to_owned(), json!(id));
            value
        };

        for (field, id_field, id) in [("item", "item_id", 12), ("actor", "actor_id", 7)] {
            let condition = condition(field, id_field, id);
            assert_eq!(
                evaluate_condition(Some(&condition), &RuntimeState::default()),
                ConditionResult::Unknown(format!("{field}_state_unknown"))
            );

            let mut present = RuntimeState::default();
            match field {
                "item" => {
                    present.items.insert(id, true);
                }
                "actor" => {
                    present.actors.insert(id, true);
                }
                _ => unreachable!(),
            }
            assert_eq!(
                evaluate_condition(Some(&condition), &present),
                ConditionResult::True
            );

            let mut absent = RuntimeState::default();
            match field {
                "item" => {
                    absent.items.insert(id, false);
                }
                "actor" => {
                    absent.actors.insert(id, false);
                }
                _ => unreachable!(),
            }
            assert_eq!(
                evaluate_condition(Some(&condition), &absent),
                ConditionResult::False
            );

            let mut missing_id = condition.clone();
            missing_id.as_object_mut().unwrap().remove(id_field);
            assert_eq!(
                evaluate_condition(Some(&missing_id), &RuntimeState::default()),
                ConditionResult::Unknown(format!("{id_field}_missing"))
            );
        }
    }

    #[test]
    fn candidate_occupancy_tracks_only_active_event_pages() {
        let event = json!({
            "map_id": 1,
            "id": 9,
            "x": 1,
            "y": 0,
            "page_details": [{
                "condition": {
                    "flags_present": true,
                    "switch_a": false,
                    "switch_b": false,
                    "variable": true,
                    "variable_id": 100,
                    "variable_value": 1,
                    "variable_comparison": {"code": 0},
                    "item": false,
                    "actor": false,
                    "timer": false,
                    "timer2": false
                },
                "layer": {"code": 1},
                "trigger": {"code": 0},
                "movement": {"move_type": {"code": 0}},
                "graphic": {"tile_id": 0, "character_name": "", "character_index": 0}
            }]
        });
        let report = json!({"events": [event.clone()]});
        let position = Position { x: 1, y: 0 };
        let data = open_project_data(2, 1);
        let query = candidate_query(position, 0, Some(Position { x: 0, y: 0 }));

        let inactive_runtime = RuntimeState {
            switches: BTreeMap::new(),
            variables: BTreeMap::from([(100, 0)]),
            ..RuntimeState::default()
        };
        let mut inactive_query = query.clone();
        inactive_query.runtime_state = inactive_runtime;
        let inactive = analyze(&data, &report, &inactive_query).unwrap();
        assert_eq!(inactive["candidates"][0]["occupancy"]["status"], "PASSABLE");
        assert_eq!(inactive["candidates"][0]["status"], "PASSABLE");

        let inactive_without_location = analyze(
            &data,
            &json!({"events": [{
                "map_id": 1,
                "id": 10,
                "page_details": event["page_details"].clone()
            }]}),
            &inactive_query,
        )
        .unwrap();
        assert_eq!(
            inactive_without_location["candidates"][0]["occupancy"]["status"],
            "PASSABLE"
        );

        let active_runtime = RuntimeState {
            switches: BTreeMap::new(),
            variables: BTreeMap::from([(100, 1)]),
            ..RuntimeState::default()
        };
        let mut active_query = query.clone();
        active_query.runtime_state = active_runtime;
        let active = analyze(&data, &report, &active_query).unwrap();
        assert_eq!(
            active["blocked_candidates"][0]["occupancy"]["status"],
            "BLOCKED"
        );
        assert_eq!(
            active["blocked_candidates"][0]["occupancy"]["reason"],
            "event_occupies_candidate_position"
        );

        let active_with_unknown_location = analyze(
            &data,
            &json!({"events": [
                event.clone(),
                {
                    "map_id": 1,
                    "id": 10,
                    "page_details": event["page_details"].clone()
                }
            ]}),
            &active_query,
        )
        .unwrap();
        assert_eq!(
            active_with_unknown_location["blocked_candidates"][0]["occupancy"]["status"],
            "BLOCKED"
        );

        let unknown = analyze(&data, &report, &query).unwrap();
        assert_eq!(unknown["candidates"][0]["occupancy"]["status"], "UNKNOWN");
        assert_eq!(
            unknown["candidates"][0]["occupancy"]["reason"],
            "event_page_state_unknown"
        );

        let unknown_without_location = analyze(
            &data,
            &json!({"events": [{
                "map_id": 1,
                "id": 10,
                "page_details": event["page_details"].clone()
            }]}),
            &query,
        )
        .unwrap();
        assert_eq!(
            unknown_without_location["candidates"][0]["occupancy"]["reason"],
            "event_position_unavailable"
        );
    }

    #[test]
    fn event_layers_and_triggers_are_not_overclaimed() {
        let event = |layer: i64, trigger: i64, tile_id: i64| {
            json!({
                "map_id": 1, "id": 9, "x": 1, "y": 0,
                "page_details": [{
                    "condition": null,
                    "layer": {"code": layer},
                    "trigger": {"code": trigger},
                    "movement": {"move_type": {"code": 0}},
                    "graphic": {"tile_id": tile_id}
                }]
            })
        };
        let to = Position { x: 1, y: 0 };
        let runtime = RuntimeState::default();
        let same_layer_index =
            event_collision_index(&json!({"events": [event(1, 0, 75)]}), 1, &runtime);
        let same_layer = check_events(&same_layer_index, to, "right");
        assert_eq!(same_layer["status"], "BLOCKED");

        let below_layer_index =
            event_collision_index(&json!({"events": [event(0, 0, 0)]}), 1, &runtime);
        let below_layer = check_events(&below_layer_index, to, "right");
        assert_eq!(below_layer["status"], "PASSABLE");

        let touch_index = event_collision_index(&json!({"events": [event(0, 1, 0)]}), 1, &runtime);
        let touch_trigger = check_events(&touch_index, to, "right");
        assert_eq!(touch_trigger["status"], "UNKNOWN");
        assert_eq!(
            touch_trigger["diagnostics"][0]["reason"],
            "event_trigger_effect_unmodeled"
        );

        let tile_graphic_index =
            event_collision_index(&json!({"events": [event(0, 0, 75)]}), 1, &runtime);
        let tile_graphic = check_events(&tile_graphic_index, to, "right");
        assert_eq!(tile_graphic["status"], "UNKNOWN");
        assert_eq!(
            tile_graphic["diagnostics"][0]["reason"],
            "event_tile_graphic_collision_unmodeled"
        );
        assert_eq!(tile_graphic["diagnostics"][0]["tile_id"], 75);

        let charset_tile_event = json!({
            "map_id": 1, "id": 10, "x": 1, "y": 0,
            "page_details": [{
                "condition": null,
                "layer": {"code": 0},
                "trigger": {"code": 0},
                "graphic": {"tile_id": null, "character_name": null, "character_index": 2}
            }]
        });
        let charset_tile_index =
            event_collision_index(&json!({"events": [charset_tile_event]}), 1, &runtime);
        let charset_tile = check_events(&charset_tile_index, to, "right");
        assert_eq!(charset_tile["status"], "UNKNOWN");
        assert_eq!(
            charset_tile["diagnostics"][0]["reason"],
            "event_tile_graphic_collision_unmodeled"
        );
        assert_eq!(charset_tile["diagnostics"][0]["tile_index"], 2);

        let character_sprite_event = json!({
            "map_id": 1, "id": 11, "x": 1, "y": 0,
            "page_details": [{
                "condition": null,
                "layer": {"code": 0},
                "trigger": {"code": 0},
                "graphic": {"tile_id": null, "character_name": "People1", "character_index": 2}
            }]
        });
        let character_sprite_index =
            event_collision_index(&json!({"events": [character_sprite_event]}), 1, &runtime);
        assert_eq!(
            check_events(&character_sprite_index, to, "right")["status"],
            "PASSABLE"
        );

        let empty_graphic_event = json!({
            "map_id": 1, "id": 12, "x": 1, "y": 0,
            "page_details": [{
                "condition": null,
                "layer": {"code": 0},
                "trigger": {"code": 0},
                "graphic": {"tile_id": null, "character_name": null, "character_index": 0}
            }]
        });
        let empty_graphic_index =
            event_collision_index(&json!({"events": [empty_graphic_event]}), 1, &runtime);
        assert_eq!(
            check_events(&empty_graphic_index, to, "right")["status"],
            "PASSABLE"
        );
    }

    #[test]
    fn below_tile_events_make_terrain_checks_inconclusive_at_both_ends() {
        let mut data = open_project_data(2, 1);
        let map = data.maps.get_mut(&1).unwrap();
        map.upper_layer = Some(vec![10000, 10001]);
        let chipset = data.chipsets.get_mut(&1).unwrap();
        chipset.upper.as_mut().unwrap()[1] = 0;
        let map = data.maps.get(&1).unwrap();
        let chipset = data.chipsets.get(&1).unwrap();
        let report_for = |x| {
            json!({"events": [{
                "map_id": 1, "id": 9, "x": x, "y": 0,
                "page_details": [{"condition": null, "layer": {"code": 0},
                    "trigger": {"code": 0}, "graphic": {"character_name": null, "character_index": 2}}]
            }]})
        };
        let from = Position { x: 0, y: 0 };
        let to = Position { x: 1, y: 0 };
        let runtime = RuntimeState::default();
        let destination_index = event_collision_index(&report_for(1), 1, &runtime);
        let destination = check_move(map, chipset, &destination_index, from, to, &[]);
        assert_eq!(destination.verdict, Verdict::Unknown);
        assert_eq!(
            destination.detail["destination"]["reason"],
            "event_tile_override_unmodeled"
        );
        let source_index = event_collision_index(&report_for(1), 1, &runtime);
        let source = check_move(map, chipset, &source_index, to, from, &[]);
        assert_eq!(source.verdict, Verdict::Unknown);
        assert_eq!(
            source.detail["source"]["reason"],
            "event_tile_override_unmodeled"
        );
        let no_event = event_collision_index(&json!({"events": []}), 1, &runtime);
        assert_eq!(
            check_move(map, chipset, &no_event, from, to, &[]).verdict,
            Verdict::Blocked
        );
        let missing_location = event_collision_index(
            &json!({"events": [{"map_id": 1, "id": 7, "x": null, "y": null}]}),
            1,
            &runtime,
        );
        assert_eq!(
            check_move(map, chipset, &missing_location, from, to, &[]).verdict,
            Verdict::Unknown
        );
        // An unrelated tile event does not erase a definite block on the other end.
        let source_only_index = event_collision_index(&report_for(0), 1, &runtime);
        assert_eq!(
            check_move(map, chipset, &source_only_index, from, to, &[]).verdict,
            Verdict::Blocked
        );
    }

    #[test]
    fn events_with_missing_locations_or_unknown_pages_prevent_passability_claims() {
        let runtime = RuntimeState::default();
        let position = Position { x: 4, y: 2 };
        let missing_location = event_collision_index(
            &json!({"events": [{
                "map_id": 1,
                "id": 2,
                "x": null,
                "y": null,
                "page_details": [{
                    "condition": null,
                    "layer": {"code": 1},
                    "trigger": {"code": 0},
                    "movement": {"move_type": {"code": 0}}
                }]
            }]}),
            1,
            &runtime,
        );
        assert_eq!(
            check_events(&missing_location, position, "right")["status"],
            "UNKNOWN"
        );

        let unknown_page = event_collision_index(
            &json!({"events": [{"map_id": 1, "id": 3, "x": 4, "y": 2, "page_details": [{
                "condition": {"flags_present": true, "switch_a": true, "switch_a_id": 8, "switch_b": false, "variable": false, "item": false, "actor": false, "timer": false, "timer2": false},
                "layer": {"code": 1}, "trigger": {"code": 0}
            }]}]}),
            1,
            &runtime,
        );
        let result = check_events(&unknown_page, position, "right");
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["diagnostics"][0]["reason"], "switch_8_state_unknown");
    }

    #[test]
    fn incomplete_event_records_prevent_passability_and_occupancy_claims() {
        let mut data = open_project_data(2, 1);
        data.maps.get_mut(&1).unwrap().events_incomplete = true;
        let report = json!({"events": []});
        let movement = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Move,
            direction: None,
            from: Some(Position { x: 0, y: 0 }),
            to: Some(Position { x: 1, y: 0 }),
            start: None,
            goal: None,
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState::default(),
            max_nodes: None,
        };

        let result = analyze(&data, &report, &movement).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(
            result["details"]["event_collision"]["diagnostics"][0]["reason"],
            "event_record_unavailable"
        );

        let candidates = analyze(
            &data,
            &report,
            &candidate_query(Position { x: 1, y: 0 }, 0, None),
        )
        .unwrap();
        assert_eq!(
            candidates["candidates"][0]["occupancy"]["status"],
            "UNKNOWN"
        );
        assert_eq!(
            candidates["candidates"][0]["occupancy"]["reason"],
            "event_record_unavailable"
        );
    }

    #[test]
    fn active_autonomous_events_make_the_map_unknown_without_running_the_vm() {
        let report = json!({"events": [{
            "map_id": 1, "id": 3, "page_details": [{
                "condition": null,
                "trigger": {"code": 4},
                "layer": {"code": 0},
                "commands": [{"code": 10210}],
                "movement": {"move_type": {"code": 0}}
            }]
        }]});
        assert_eq!(
            unsupported_map_runtime(&report, 1, &RuntimeState::default()).map(|(code, _)| code),
            Some("autonomous_event_unmodeled")
        );
        let harmless = json!({"events": [{
            "map_id": 1, "id": 3, "page_details": [{
                "condition": null,
                "trigger": {"code": 4},
                "layer": {"code": 0},
                "commands": [
                    {"code": 12410},
                    {"code": 22410},
                    {"code": 22410},
                    {"code": 22410},
                    {"code": 11110},
                    {"code": 11030},
                    {"code": 12320}
                ],
                "movement": {"move_type": {"code": 0}}
            }]
        }]});
        assert_eq!(
            unsupported_map_runtime(&harmless, 1, &RuntimeState::default()),
            None
        );

        let moving_parallel = json!({"events": [{
            "map_id": 1, "id": 8, "page_details": [{
                "condition": null,
                "trigger": {"code": 4},
                "layer": {"code": 0},
                "commands": [{"code": 11110}, {"code": 11330}],
                "movement": {"move_type": {"code": 0}}
            }]
        }]});
        assert_eq!(
            unsupported_map_runtime(&moving_parallel, 1, &RuntimeState::default())
                .map(|(code, _)| code),
            Some("autonomous_event_unmodeled")
        );

        let unsupported_trigger = json!({"events": [{
            "map_id": 1, "id": 4, "page_details": [{
                "condition": null,
                "trigger": {"code": 77},
                "layer": {"code": 0},
                "movement": {"move_type": {"code": 0}}
            }]
        }]});
        assert_eq!(
            unsupported_map_runtime(&unsupported_trigger, 1, &RuntimeState::default())
                .map(|(code, _)| code),
            Some("event_trigger_unmodeled")
        );

        let delete_event_with_unknown_layer = json!({"events": [{
            "map_id": 1, "id": 5, "page_details": [{
                "condition": null,
                "trigger": {"code": 3},
                "layer": {"code": 77},
                "movement": {"move_type": {"code": 0}},
                "commands": [{"code": 12320}]
            }]
        }]});
        assert_eq!(
            unsupported_map_runtime(
                &delete_event_with_unknown_layer,
                1,
                &RuntimeState::default()
            )
            .map(|(code, _)| code),
            Some("autonomous_event_unmodeled")
        );
    }

    #[test]
    fn route_search_never_calls_unknown_edges_blocked() {
        let mut data = PassabilityProjectData::default();
        let (_, mut chipset) = map_and_chipset(0, 10000, 0x0f, 0x0f);
        data.maps.insert(
            1,
            MapGeometry {
                width: Some(3),
                height: Some(1),
                chipset_id: Some(1),
                scroll_type: Some(1),
                lower_layer: Some(vec![0, 0, 0]),
                upper_layer: Some(vec![10000, 10000, 10000]),
                events_incomplete: false,
                diagnostics: vec![],
            },
        );
        chipset.upper = Some(vec![0x0f; 144]);
        chipset.lower = Some(vec![0x0f; 162]);
        data.chipsets.insert(1, chipset);
        let query = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 2, y: 0 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState::default(),
            max_nodes: Some(1),
        };
        let result = analyze(&data, &json!({"events":[]}), &query).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["reachable"], Value::Null);
    }

    #[test]
    fn horizontal_loop_route_retains_direction_on_a_two_tile_map() {
        let mut data = open_project_data(2, 1);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(2);
        map.upper_layer = Some(vec![10000, 10001]);
        let masks = data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap();
        masks[0] = PASS_LEFT;
        masks[1] = PASS_RIGHT;
        let query: MapPassabilityQuery = serde_json::from_value(json!({
            "map_id": 1, "mode": "route", "start": {"x": 0, "y": 0},
            "goal": {"x": 1, "y": 0}, "max_nodes": 10
        }))
        .unwrap();
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(result["status"], "PASSABLE");
        assert_eq!(result["path"], json!([{"x": 0, "y": 0}, {"x": 1, "y": 0}]));
        assert_eq!(result["step_directions"], json!(["left"]));

        let blocked_query: MapPassabilityQuery = serde_json::from_value(json!({
            "map_id": 1, "mode": "route", "start": {"x": 0, "y": 0},
            "goal": {"x": 1, "y": 0}, "hypothetical_blocked_positions": [{"x": 1, "y": 0}]
        }))
        .unwrap();
        assert_eq!(
            analyze(&data, &json!({"events": []}), &blocked_query).unwrap()["status"],
            "BLOCKED"
        );

        let masks = data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap();
        masks[0] = 0;
        let blocked = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(blocked["status"], "BLOCKED");
    }

    #[test]
    fn direct_move_requires_direction_when_horizontal_loop_is_ambiguous() {
        let mut data = open_project_data(2, 1);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(2);
        map.upper_layer = Some(vec![10000, 10001]);
        let masks = data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap();
        masks[0] = PASS_LEFT;
        masks[1] = PASS_RIGHT;
        let query = |direction: Option<&str>| -> MapPassabilityQuery {
            let mut v = json!({"map_id": 1, "mode": "move", "from": {"x": 0, "y": 0}, "to": {"x": 1, "y": 0}});
            if let Some(direction) = direction {
                v["direction"] = json!(direction);
            }
            serde_json::from_value(v).unwrap()
        };
        let report = json!({"events": []});
        let unknown = analyze(&data, &report, &query(None)).unwrap();
        assert_eq!(unknown["status"], "UNKNOWN");
        assert_eq!(
            unknown["details"]["reason"],
            "direction_required_for_ambiguous_loop"
        );
        let west = analyze(&data, &report, &query(Some("left"))).unwrap();
        assert_eq!(west["status"], "PASSABLE");
        assert_eq!(west["details"]["direction"], "left");
        let east = analyze(&data, &report, &query(Some("right"))).unwrap();
        assert_eq!(east["status"], "BLOCKED");
        assert_eq!(
            analyze(&data, &report, &query(Some("up"))).unwrap_err().0,
            "direction_destination_mismatch"
        );
        let invalid = json!({"map_id":1,"mode":"move","from":{"x":0,"y":0},"to":{"x":1,"y":0},"direction":"shell"});
        assert!(serde_json::from_value::<MapPassabilityQuery>(invalid).is_err());
    }

    #[test]
    fn explicit_move_keeps_single_tile_loop_axes_unknown() {
        for (scroll_type, width, height, from, to, direction) in [
            (3, 2, 1, json!({"x":0,"y":0}), json!({"x":0,"y":0}), "up"),
            (3, 1, 2, json!({"x":0,"y":0}), json!({"x":0,"y":0}), "left"),
            (2, 1, 1, json!({"x":0,"y":0}), json!({"x":0,"y":0}), "left"),
        ] {
            let mut data = open_project_data(width, height);
            data.maps.get_mut(&1).unwrap().scroll_type = Some(scroll_type);
            let query: MapPassabilityQuery = serde_json::from_value(json!({
                "map_id":1,"mode":"move","from":from,"to":to,"direction":direction
            }))
            .unwrap();
            let result = analyze(&data, &json!({"events":[]}), &query).unwrap();
            assert_eq!(result["status"], "UNKNOWN");
            assert_eq!(
                result["details"]["reason"],
                "map_loop_semantics_unavailable"
            );
        }
    }

    #[test]
    fn double_loop_supports_direct_moves_and_routes_on_both_axes() {
        let mut data = open_project_data(3, 3);
        data.maps.get_mut(&1).unwrap().scroll_type = Some(3);
        let report = json!({"events": []});

        for (from, to, direction) in [
            (Position { x: 0, y: 1 }, Position { x: 2, y: 1 }, "left"),
            (Position { x: 2, y: 1 }, Position { x: 0, y: 1 }, "right"),
            (Position { x: 1, y: 0 }, Position { x: 1, y: 2 }, "up"),
            (Position { x: 1, y: 2 }, Position { x: 1, y: 0 }, "down"),
        ] {
            let query: MapPassabilityQuery = serde_json::from_value(json!({
                "map_id": 1,
                "mode": "move",
                "from": from,
                "to": to,
                "direction": direction
            }))
            .unwrap();
            let result = analyze(&data, &report, &query).unwrap();
            assert_eq!(result["status"], "PASSABLE", "{direction}");
            assert_eq!(result["details"]["direction"], direction);
        }

        for (start, goal, expected_direction) in [
            (Position { x: 0, y: 1 }, Position { x: 2, y: 1 }, "left"),
            (Position { x: 2, y: 1 }, Position { x: 0, y: 1 }, "right"),
            (Position { x: 1, y: 0 }, Position { x: 1, y: 2 }, "up"),
            (Position { x: 1, y: 2 }, Position { x: 1, y: 0 }, "down"),
        ] {
            let query: MapPassabilityQuery = serde_json::from_value(json!({
                "map_id": 1,
                "mode": "route",
                "start": start,
                "goal": goal,
                "max_nodes": 16
            }))
            .unwrap();
            let result = analyze(&data, &report, &query).unwrap();
            assert_eq!(result["status"], "PASSABLE");
            assert_eq!(result["step_directions"], json!([expected_direction]));
        }
    }

    #[test]
    fn direct_move_with_two_tile_axis_requires_direction_when_it_might_loop() {
        for (scroll_type, from, to) in [
            (Some(1), json!({"x":0,"y":0}), json!({"x":0,"y":1})),
            (Some(3), json!({"x":0,"y":0}), json!({"x":1,"y":0})),
            (None, json!({"x":0,"y":0}), json!({"x":1,"y":0})),
            (Some(99), json!({"x":0,"y":0}), json!({"x":0,"y":1})),
        ] {
            let mut data = open_project_data(2, 2);
            data.maps.get_mut(&1).unwrap().scroll_type = scroll_type;
            let query: MapPassabilityQuery = serde_json::from_value(json!({
                "map_id": 1, "mode": "move", "from": from, "to": to
            }))
            .unwrap();
            let result = analyze(&data, &json!({"events": []}), &query).unwrap();
            assert_eq!(result["status"], "UNKNOWN");
            assert_eq!(
                result["details"]["reason"],
                "direction_required_for_ambiguous_loop"
            );
        }
    }

    #[test]
    fn horizontal_loop_route_preserves_unknown_event_at_wrapped_destination() {
        let mut data = open_project_data(3, 1);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(2);
        map.upper_layer = Some(vec![10000, 10001, 10000]);
        data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap()[1] = 0;
        let query: MapPassabilityQuery = serde_json::from_value(json!({
            "map_id": 1, "mode": "route", "start": {"x": 0, "y": 0},
            "goal": {"x": 2, "y": 0}, "max_nodes": 10
        }))
        .unwrap();
        let report = json!({"events": [{"map_id": 1, "id": 4, "x": 2, "y": 0,
            "page_details": [{"condition": null, "layer": {"code": 0},
                "trigger": {"code": 0}, "movement": {"move_type": {"code": 0}},
                "graphic": {"character_name": null, "character_index": 2}}]}]});
        let result = analyze(&data, &report, &query).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["analysis_complete"], false);
        assert_eq!(result["unknown_edge_examples"][0]["direction"], "left");
        assert_eq!(
            result["unknown_edge_examples"][0]["to"],
            json!({"x": 2, "y": 0})
        );
    }

    #[test]
    fn vertical_loop_direct_and_route_use_the_actual_direction() {
        let mut data = open_project_data(1, 2);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(1);
        map.upper_layer = Some(vec![10000, 10001]);
        let masks = data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap();
        masks[0] = PASS_UP;
        masks[1] = PASS_DOWN;
        let report = json!({"events": []});
        let direct: MapPassabilityQuery = serde_json::from_value(json!({
            "map_id":1, "mode":"move", "from":{"x":0,"y":0},
            "to":{"x":0,"y":1}, "direction":"up"
        }))
        .unwrap();
        let result = analyze(&data, &report, &direct).unwrap();
        assert_eq!(result["status"], "PASSABLE");
        assert_eq!(result["details"]["direction"], "up");
        let wrong_way: MapPassabilityQuery = serde_json::from_value(json!({
            "map_id":1, "mode":"move", "from":{"x":0,"y":0},
            "to":{"x":0,"y":1}, "direction":"down"
        }))
        .unwrap();
        assert_eq!(
            analyze(&data, &report, &wrong_way).unwrap()["status"],
            "BLOCKED"
        );
        let route: MapPassabilityQuery = serde_json::from_value(json!({
            "map_id":1, "mode":"route", "start":{"x":0,"y":0}, "goal":{"x":0,"y":1}
        }))
        .unwrap();
        let route = analyze(&data, &report, &route).unwrap();
        assert_eq!(route["status"], "PASSABLE");
        assert_eq!(route["step_directions"], json!(["up"]));
    }

    #[test]
    fn route_only_marks_looping_axis_edges_unknown() {
        let mut data = open_project_data(2, 1);
        data.maps.get_mut(&1).unwrap().scroll_type = Some(1); // Single-tile vertical loop is unmodeled.
        data.maps.get_mut(&1).unwrap().upper_layer = Some(vec![10000, 10001]);
        data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap()[1] = 0;
        let query = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 1, y: 0 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState::default(),
            max_nodes: Some(4),
        };

        let result = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["analysis_complete"], false);
        assert_eq!(result["unknown_edges_seen"], 2);
        let examples = result["unknown_edge_examples"].as_array().unwrap();
        assert_eq!(examples.len(), 2);
        assert!(examples.iter().all(|edge| {
            edge["reason"] == "map_loop_semantics_unavailable"
                && matches!(edge["direction"].as_str(), Some("up" | "down"))
        }));
    }

    #[test]
    fn route_unknown_result_explains_unmodeled_event_edges() {
        let data = open_project_data(3, 1);
        let query = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 2, y: 0 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState::default(),
            max_nodes: Some(10),
        };
        let report = json!({"events": [{
            "map_id": 1,
            "id": 18,
            "x": 1,
            "y": 0,
            "page_details": [{
                "condition": null,
                "trigger": {"code": 1},
                "layer": {"code": 1},
                "movement": {"move_type": {"code": 0}}
            }]
        }]});

        let result = analyze(&data, &report, &query).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["reachable"], Value::Null);
        assert_eq!(result["unknown_edges_seen"], 1);
        assert_eq!(result["unknown_edge_examples"].as_array().unwrap().len(), 1);
        assert_eq!(result["unknown_edge_examples_truncated"], false);
        let example = &result["unknown_edge_examples"][0];
        assert_eq!(example["from"], json!({"x": 0, "y": 0}));
        assert_eq!(example["to"], json!({"x": 1, "y": 0}));
        assert_eq!(example["reason"], "event_trigger_effect_unmodeled");
        assert_eq!(example["event_collision"]["diagnostics"][0]["event_id"], 18);

        let fallback = route_unknown(
            &query,
            RouteEndpoints {
                start: Position { x: 0, y: 0 },
                goal: Position { x: 2, y: 0 },
            },
            1,
            10,
            &[],
            RouteUnknownEdges {
                seen: result["unknown_edges_seen"].as_u64().unwrap() as usize,
                examples: result["unknown_edge_examples"].as_array().unwrap(),
                truncated: result["unknown_edge_examples_truncated"].as_bool().unwrap(),
            },
            "route_reconstruction_failed",
        );
        assert_eq!(fallback["unknown_edges_seen"], 1);
        assert_eq!(
            fallback["unknown_edge_examples"],
            result["unknown_edge_examples"]
        );
        assert_eq!(fallback["unknown_edge_examples_truncated"], false);
    }

    #[test]
    fn route_with_unmodeled_event_tile_graphic_stays_unknown() {
        let data = open_project_data(3, 1);
        let query = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 2, y: 0 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState::default(),
            max_nodes: Some(10),
        };
        let report = json!({"events": [{
            "map_id": 1,
            "id": 18,
            "x": 1,
            "y": 0,
            "page_details": [{
                "condition": null,
                "trigger": {"code": 0},
                "layer": {"code": 0},
                "graphic": {"tile_id": null, "character_name": null, "character_index": 2},
                "movement": {"move_type": {"code": 0}}
            }]
        }]});

        let result = analyze(&data, &report, &query).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["reachable"], Value::Null);
        assert_eq!(result["unknown_edges_seen"], 1);
        let example = &result["unknown_edge_examples"][0];
        assert_eq!(example["reason"], "event_tile_graphic_collision_unmodeled");
        assert_eq!(example["event_collision"]["diagnostics"][0]["event_id"], 18);
        assert_eq!(
            example["event_collision"]["diagnostics"][0]["tile_index"],
            2
        );
    }

    #[test]
    fn route_unknown_edge_examples_have_a_fixed_limit() {
        let mut examples = Vec::new();
        let mut truncated = false;
        for edge in 0..=MAX_ROUTE_UNKNOWN_EDGE_EXAMPLES {
            record_route_unknown_edge(&mut examples, &mut truncated, json!({"edge": edge}));
        }
        assert_eq!(examples.len(), MAX_ROUTE_UNKNOWN_EDGE_EXAMPLES);
        assert!(truncated);
    }

    #[test]
    fn route_search_returns_a_path_when_every_edge_is_known() {
        let mut data = PassabilityProjectData::default();
        data.maps.insert(
            1,
            MapGeometry {
                width: Some(3),
                height: Some(1),
                chipset_id: Some(1),
                scroll_type: Some(0),
                lower_layer: Some(vec![0, 0, 0]),
                upper_layer: Some(vec![10_000, 10_000, 10_000]),
                events_incomplete: false,
                diagnostics: vec![],
            },
        );
        data.chipsets.insert(
            1,
            ChipsetPassability {
                name: Some("test".into()),
                lower: Some(vec![0x0f; 162]),
                upper: Some(vec![0x0f; 144]),
                diagnostics: vec![],
            },
        );
        let query = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 2, y: 0 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState::default(),
            max_nodes: Some(3),
        };
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(result["status"], "PASSABLE");
        assert_eq!(result["reachable"], true);
        assert_eq!(result["path"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn route_simulates_hypothetical_npc_occupancy_without_replaying_events() {
        let data = open_project_data(3, 1);
        let query = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 2, y: 0 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![Position { x: 1, y: 0 }],
            runtime_state: RuntimeState::default(),
            max_nodes: Some(10),
        };
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(result["status"], "BLOCKED");
        assert_eq!(result["reachable"], false);
        assert_eq!(result["hypothetical_blocked_positions"][0]["x"], 1);
        assert_eq!(result["path"], json!([]));
    }

    #[test]
    fn candidate_reachability_uses_an_adjacent_tile_and_keeps_the_npc_tile_blocked() {
        let data = open_project_data(5, 5);
        let query = candidate_query(Position { x: 2, y: 2 }, 0, Some(Position { x: 0, y: 2 }));
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(result["status"], "PASSABLE");
        assert_eq!(result["candidates"][0]["status"], "PASSABLE");
        assert_eq!(
            result["candidates"][0]["interaction_access"]["status"],
            "PASSABLE"
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["candidate_blocked_during_route"],
            true
        );
        assert_ne!(
            result["candidates"][0]["interaction_access"]["reachable_interaction_position"],
            json!({"x": 2, "y": 2})
        );
        assert_eq!(
            result["candidates"][0]["occupies_player_tile_after_creation"],
            true
        );
    }

    #[test]
    fn candidate_search_radius_wraps_only_configured_axes() {
        let dimensions = MapDimensions {
            width: 3,
            height: 3,
            cell_count: 9,
        };
        let center = Position { x: 0, y: 0 };
        let mut map = MapGeometry {
            scroll_type: Some(2),
            ..MapGeometry::default()
        };

        assert_eq!(
            candidate_positions(&map, center, 1, dimensions),
            vec![
                (0, Position { x: 0, y: 0 }),
                (1, Position { x: 1, y: 0 }),
                (1, Position { x: 2, y: 0 }),
                (1, Position { x: 0, y: 1 }),
            ]
        );

        map.scroll_type = Some(3);
        assert_eq!(
            candidate_positions(&map, center, 1, dimensions),
            vec![
                (0, Position { x: 0, y: 0 }),
                (1, Position { x: 1, y: 0 }),
                (1, Position { x: 2, y: 0 }),
                (1, Position { x: 0, y: 1 }),
                (1, Position { x: 0, y: 2 }),
            ]
        );

        map.scroll_type = Some(1);
        assert_eq!(
            candidate_positions(&map, center, 1, dimensions),
            vec![
                (0, Position { x: 0, y: 0 }),
                (1, Position { x: 1, y: 0 }),
                (1, Position { x: 0, y: 1 }),
                (1, Position { x: 0, y: 2 }),
            ]
        );

        map.scroll_type = Some(0);
        assert_eq!(
            candidate_positions(&map, center, 1, dimensions),
            vec![
                (0, Position { x: 0, y: 0 }),
                (1, Position { x: 1, y: 0 }),
                (1, Position { x: 0, y: 1 }),
            ]
        );
    }

    #[test]
    fn candidate_search_deduplicates_short_loop_axes_and_keeps_shortest_distance() {
        let mut data = open_project_data(2, 2);
        data.maps.get_mut(&1).unwrap().scroll_type = Some(3);
        let dimensions = MapDimensions {
            width: 2,
            height: 2,
            cell_count: 4,
        };
        assert_eq!(
            candidate_positions(&data.maps[&1], Position { x: 0, y: 0 }, 4, dimensions),
            vec![
                (0, Position { x: 0, y: 0 }),
                (1, Position { x: 1, y: 0 }),
                (1, Position { x: 0, y: 1 }),
                (2, Position { x: 1, y: 1 }),
            ]
        );

        let mut unit_axis = open_project_data(1, 3);
        unit_axis.maps.get_mut(&1).unwrap().scroll_type = Some(3);
        let dimensions = MapDimensions {
            width: 1,
            height: 3,
            cell_count: 3,
        };
        assert_eq!(
            candidate_positions(&unit_axis.maps[&1], Position { x: 0, y: 0 }, 2, dimensions,),
            vec![
                (0, Position { x: 0, y: 0 }),
                (1, Position { x: 0, y: 1 }),
                (1, Position { x: 0, y: 2 }),
            ]
        );
    }

    #[test]
    fn candidate_entry_and_interaction_access_follow_horizontal_loop_direction() {
        let mut data = open_project_data(2, 1);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(2);
        map.upper_layer = Some(vec![10_000, 10_001]);
        let masks = data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap();
        masks[0] = PASS_LEFT;
        masks[1] = PASS_RIGHT;

        let candidate = Position { x: 0, y: 0 };
        let origin = Position { x: 1, y: 0 };
        let query = candidate_query(candidate, 0, Some(origin));
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();

        assert_eq!(
            result["candidates"][0]["entry_status"]["status"],
            "PASSABLE"
        );
        assert_eq!(
            result["candidates"][0]["entry_status"]["from"],
            json!(origin)
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["status"],
            "PASSABLE"
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["reachable_interaction_position"],
            json!(origin)
        );
    }

    #[test]
    fn candidate_entry_and_interaction_access_follow_vertical_loop_direction() {
        let mut data = open_project_data(1, 2);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(1);
        map.upper_layer = Some(vec![10_000, 10_001]);
        let masks = data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap();
        masks[0] = PASS_UP;
        masks[1] = PASS_DOWN;

        let candidate = Position { x: 0, y: 0 };
        let origin = Position { x: 0, y: 1 };
        let query = candidate_query(candidate, 0, Some(origin));
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();

        assert_eq!(
            result["candidates"][0]["entry_status"]["status"],
            "PASSABLE"
        );
        assert_eq!(
            result["candidates"][0]["entry_status"]["from"],
            json!(origin)
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["status"],
            "PASSABLE"
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["reachable_interaction_position"],
            json!(origin)
        );
    }

    #[test]
    fn candidate_adjacency_keeps_distinct_directions_and_unknown_loops_unmodeled() {
        let mut data = open_project_data(2, 1);
        let dimensions = MapDimensions {
            width: 2,
            height: 1,
            cell_count: 2,
        };
        let candidate = Position { x: 0, y: 0 };
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(2);
        assert_eq!(
            adjacent_positions(map, candidate, dimensions),
            vec![
                (Position { x: 1, y: 0 }, "right"),
                (Position { x: 1, y: 0 }, "left"),
            ]
        );
        assert!(!has_unmodeled_adjacent_edge(map, candidate, dimensions));

        map.scroll_type = Some(3);
        assert_eq!(
            adjacent_positions(map, candidate, dimensions),
            vec![
                (Position { x: 1, y: 0 }, "right"),
                (Position { x: 1, y: 0 }, "left"),
            ]
        );
        assert!(has_unmodeled_adjacent_edge(map, candidate, dimensions));

        map.scroll_type = Some(2);
        let single_tile_axis = MapDimensions {
            width: 1,
            height: 1,
            cell_count: 1,
        };
        assert!(has_unmodeled_adjacent_edge(
            map,
            Position { x: 0, y: 0 },
            single_tile_axis
        ));
    }

    #[test]
    fn candidate_access_uses_double_loop_edges_and_keeps_unit_axis_conservative() {
        let mut data = open_project_data(3, 3);
        let map = data.maps.get_mut(&1).unwrap();
        map.scroll_type = Some(3);
        let query = candidate_query(Position { x: 0, y: 1 }, 0, Some(Position { x: 2, y: 1 }));
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();

        assert_eq!(
            result["candidates"][0]["entry_status"]["status"],
            "PASSABLE"
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["status"],
            "PASSABLE"
        );
        assert_eq!(result["candidates"][0]["status"], "PASSABLE");

        let mut unit_axis = open_project_data(3, 1);
        unit_axis.maps.get_mut(&1).unwrap().scroll_type = Some(3);
        let query = candidate_query(Position { x: 0, y: 0 }, 0, Some(Position { x: 2, y: 0 }));
        let result = analyze(&unit_axis, &json!({"events": []}), &query).unwrap();
        assert_eq!(
            result["candidates"][0]["entry_status"]["status"],
            "PASSABLE"
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["status"],
            "PASSABLE"
        );
    }

    #[test]
    fn blocked_entry_terrain_prevents_a_candidate_even_when_adjacent_access_is_open() {
        let mut data = open_project_data(5, 5);
        let candidate = Position { x: 2, y: 2 };
        let cell = candidate.y as usize * 5 + candidate.x as usize;
        data.maps.get_mut(&1).unwrap().lower_layer.as_mut().unwrap()[cell] = 2000;
        data.chipsets.get_mut(&1).unwrap().lower.as_mut().unwrap()[2] = 0;
        data.chipsets.get_mut(&1).unwrap().upper.as_mut().unwrap()[0] |= PASS_ABOVE;

        let query = candidate_query(candidate, 0, Some(Position { x: 0, y: 2 }));
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();

        assert_eq!(
            result["blocked_candidates"][0]["entry_status"]["status"],
            "BLOCKED"
        );
        assert_eq!(
            result["blocked_candidates"][0]["interaction_access"]["status"],
            "PASSABLE"
        );
        assert_eq!(result["blocked_candidates"][0]["status"], "BLOCKED");
        assert_eq!(result["status"], "BLOCKED");
    }

    #[test]
    fn unknown_candidate_origin_does_not_invalidate_position_or_claim_access() {
        let data = open_project_data(5, 5);
        let query = candidate_query(Position { x: 2, y: 2 }, 0, None);
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["candidates"][0]["occupancy"]["status"], "PASSABLE");
        assert_eq!(
            result["candidates"][0]["interaction_access"]["status"],
            "UNKNOWN"
        );
        assert_eq!(
            result["candidates"][0]["interaction_access"]["reason"],
            "player_origin_required"
        );
    }

    #[test]
    fn candidate_search_excludes_occupied_coordinates_and_keeps_unknown_occupancy_unknown() {
        let data = open_project_data(5, 5);
        let query = candidate_query(Position { x: 2, y: 2 }, 0, None);
        let occupied = analyze(
            &data,
            &json!({"events": [{
                "map_id": 1,
                "id": 7,
                "x": 2,
                "y": 2,
                "page_details": [{
                    "condition": null,
                    "layer": {"code": 1},
                    "trigger": {"code": 0},
                    "movement": {"move_type": {"code": 0}},
                    "graphic": {"tile_id": 0, "character_name": "", "character_index": 0}
                }]
            }]}),
            &query,
        )
        .unwrap();
        assert_eq!(occupied["status"], "BLOCKED");
        assert_eq!(occupied["blocked_positions"], 1);
        assert!(occupied["candidates"].as_array().unwrap().is_empty());

        let unknown = analyze(
            &data,
            &json!({"events": [{
                "map_id": 1,
                "id": 8,
                "page_details": [{
                    "condition": null,
                    "layer": {"code": 1},
                    "trigger": {"code": 0},
                    "movement": {"move_type": {"code": 0}}
                }]
            }]}),
            &query,
        )
        .unwrap();
        assert_eq!(unknown["status"], "UNKNOWN");
        assert_eq!(
            unknown["candidates"][0]["occupancy"]["reason"],
            "event_position_unavailable"
        );
    }

    #[test]
    fn candidate_and_hypothetical_position_limits_fail_closed() {
        let data = open_project_data(5, 5);
        let mut query = candidate_query(Position { x: 2, y: 2 }, 5, None);
        assert_eq!(
            analyze(&data, &json!({"events": []}), &query)
                .unwrap_err()
                .0,
            "invalid_candidate_radius"
        );
        query.radius = Some(0);
        query.candidate_limit = Some(MAX_CANDIDATES + 1);
        assert_eq!(
            analyze(&data, &json!({"events": []}), &query)
                .unwrap_err()
                .0,
            "invalid_candidate_limit"
        );
        query.mode = QueryMode::Route;
        query.start = Some(Position { x: 0, y: 0 });
        query.goal = Some(Position { x: 4, y: 4 });
        query.center = None;
        query.radius = None;
        query.candidate_limit = None;
        query.hypothetical_blocked_positions =
            vec![Position { x: 1, y: 1 }; MAX_HYPOTHETICAL_BLOCKED_POSITIONS + 1];
        assert_eq!(
            analyze(&data, &json!({"events": []}), &query)
                .unwrap_err()
                .0,
            "too_many_hypothetical_positions"
        );
    }
}
