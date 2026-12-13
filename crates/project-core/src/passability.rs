use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

const MAP_TILE_LIMIT: usize = 1_000_000;
const MAX_ROUTE_NODES: usize = 10_000;
const MAX_RUNTIME_STATE_ENTRIES: usize = 10_000;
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
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ChipsetPassability {
    pub name: Option<String>,
    pub lower: Option<Vec<u8>>,
    pub upper: Option<Vec<u8>>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueryMode {
    Move,
    Route,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeState {
    #[serde(default)]
    pub switches: BTreeMap<u32, bool>,
    #[serde(default)]
    pub variables: BTreeMap<u32, i32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPassabilityQuery {
    pub map_id: u32,
    pub mode: QueryMode,
    pub from: Option<Position>,
    pub to: Option<Position>,
    pub start: Option<Position>,
    pub goal: Option<Position>,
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

#[derive(Debug)]
enum ConditionResult {
    True,
    False,
    Unknown(String),
}

#[derive(Default)]
struct EventCollisionIndex {
    available: bool,
    unknown_locations: bool,
    by_position: BTreeMap<(u32, u32), Vec<IndexedEvent>>,
}

struct IndexedEvent {
    id: Option<u64>,
    page: IndexedEventPage,
}

enum IndexedEventPage {
    Active {
        layer: Option<i64>,
        trigger: Option<i64>,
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
                || query.max_nodes.is_some()
            {
                Some("mode=move exige from e to e não aceita start/goal/max_nodes.")
            } else {
                None
            }
        }
        QueryMode::Route => {
            if query.start.is_none()
                || query.goal.is_none()
                || query.from.is_some()
                || query.to.is_some()
            {
                Some("mode=route exige start e goal e não aceita from/to.")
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
    {
        return Err((
            "runtime_state_too_large",
            format!(
                "runtime_state aceita no máximo {MAX_RUNTIME_STATE_ENTRIES} switches e {MAX_RUNTIME_STATE_ENTRIES} variáveis."
            ),
        ));
    }

    let map = data.maps.get(&query.map_id);
    let (Some(map), Some(width), Some(height)) = (
        map,
        map.and_then(|map| map.width),
        map.and_then(|map| map.height),
    ) else {
        return Ok(unknown_result(
            query.map_id,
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
                query.map_id,
                "map_dimensions_unsupported",
                "As dimensões do mapa excedem o limite seguro de células.",
            ));
        }
    };
    let Some(chipset_id) = map.chipset_id else {
        return Ok(unknown_result(
            query.map_id,
            "chipset_id_unavailable",
            "O LMU não contém um ID de ChipSet válido.",
        ));
    };
    if chipset_id == 0 {
        return Ok(unknown_result(
            query.map_id,
            "default_chipset_unresolved",
            "O mapa usa o ChipSet padrão (ID 0); a seleção efetiva não é resolvida por este snapshot.",
        ));
    }
    let Some(chipset) = data.chipsets.get(&chipset_id) else {
        return Ok(unknown_result(
            query.map_id,
            "chipset_unavailable",
            &format!("O ChipSet {chipset_id} não está disponível no banco convertido."),
        ));
    };
    if chipset.lower.is_none() || chipset.upper.is_none() {
        let details = chipset.diagnostics.join("; ");
        return Ok(unknown_result(
            query.map_id,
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
            query.map_id,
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
            query.map_id,
            "map_layer_length_mismatch",
            "O comprimento das camadas não corresponde a largura × altura.",
        ));
    }
    if let Some((code, reason)) =
        unsupported_map_runtime(report, query.map_id, &query.runtime_state)
    {
        return Ok(runtime_unknown_result(query, map, chipset, code, &reason));
    }
    let event_index = event_collision_index(report, query.map_id, &query.runtime_state);

    match query.mode {
        QueryMode::Move => {
            let from = query.from.expect("validated move query");
            let to = query.to.expect("validated move query");
            validate_position(from, width, height)?;
            let check = check_move(map, chipset, &event_index, from, to);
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
                "diagnostics": data_diagnostics(map, chipset),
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
                map,
                chipset,
                &event_index,
                query,
                RouteEndpoints { start, goal },
                requested_nodes,
                MapDimensions {
                    width,
                    height,
                    cell_count,
                },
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
    map: &MapGeometry,
    chipset: &ChipsetPassability,
    event_index: &EventCollisionIndex,
    query: &MapPassabilityQuery,
    endpoints: RouteEndpoints,
    max_nodes: usize,
    dimensions: MapDimensions,
) -> Value {
    let RouteEndpoints { start, goal } = endpoints;
    let MapDimensions {
        width,
        height,
        cell_count,
    } = dimensions;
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
            "runtime_state": runtime_state_summary(&query.runtime_state),
            "diagnostics": data_diagnostics(map, chipset),
        });
    }

    let start_index = index(start, width);
    let goal_index = index(goal, width);
    let mut parents = vec![usize::MAX; cell_count];
    parents[start_index] = start_index;
    let mut queue = VecDeque::from([start_index]);
    let mut nodes_visited = 0usize;
    let mut unknown_edges = 0usize;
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
            let next_x = i64::from(current.x) + i64::from(dx);
            let next_y = i64::from(current.y) + i64::from(dy);
            if next_x < 0 || next_y < 0 || next_x >= i64::from(width) || next_y >= i64::from(height)
            {
                if map.scroll_type != Some(0) {
                    unknown_edges = unknown_edges.saturating_add(1);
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
            let movement = check_move(map, chipset, event_index, current, next);
            match movement.verdict {
                Verdict::Passable => {
                    parents[next_index] = current_index;
                    queue.push_back(next_index);
                }
                Verdict::Blocked => {}
                Verdict::Unknown => unknown_edges = unknown_edges.saturating_add(1),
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
                    start,
                    goal,
                    nodes_visited,
                    max_nodes,
                    "route_reconstruction_failed",
                );
            }
            path.push(cursor);
        }
        path.reverse();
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
            "unknown_edges_seen": unknown_edges,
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
        "analysis_complete": !truncated,
        "nodes_visited": nodes_visited,
        "max_nodes": max_nodes,
        "unknown_edges_seen": unknown_edges,
        "runtime_state": runtime_state_summary(&query.runtime_state),
        "path": [],
        "diagnostics": data_diagnostics(map, chipset),
        "reason": if truncated { "node_limit_reached" } else if unknown_edges > 0 { "unknown_edges_prevented_conclusion" } else { "all_reachable_edges_blocked" },
    })
}

fn check_move(
    map: &MapGeometry,
    chipset: &ChipsetPassability,
    event_index: &EventCollisionIndex,
    from: Position,
    to: Position,
) -> MoveCheck {
    let (direction, from_bit, to_bit) = match (
        to.x as i64 - from.x as i64,
        to.y as i64 - from.y as i64,
    ) {
        (0, -1) => ("up", PASS_UP, PASS_DOWN),
        (1, 0) => ("right", PASS_RIGHT, PASS_LEFT),
        (0, 1) => ("down", PASS_DOWN, PASS_UP),
        (-1, 0) => ("left", PASS_LEFT, PASS_RIGHT),
        _ => {
            return MoveCheck {
                verdict: Verdict::Unknown,
                detail: json!({"reason": "movement_must_be_one_cardinal_tile", "direction": null}),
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
    let out_of_bounds = to.x >= width || to.y >= height;
    if out_of_bounds {
        let verdict = if map.scroll_type == Some(0) {
            Verdict::Blocked
        } else {
            Verdict::Unknown
        };
        return MoveCheck {
            verdict,
            detail: json!({
                "direction": direction,
                "reason": if verdict == Verdict::Blocked { "map_edge_no_loop" } else { "map_loop_semantics_unavailable" },
                "from": {"x": from.x, "y": from.y},
                "to": {"x": to.x, "y": to.y},
                "scroll_type": map.scroll_type,
            }),
        };
    }
    if from.x >= width || from.y >= height {
        return MoveCheck {
            verdict: Verdict::Unknown,
            detail: json!({"direction": direction, "reason": "origin_out_of_bounds"}),
        };
    }
    let source = check_cell(map, lower, upper, lower_masks, upper_masks, from, from_bit);
    let destination = check_cell(map, lower, upper, lower_masks, upper_masks, to, to_bit);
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
        let page = match select_active_page(event, runtime) {
            Ok(Some(page)) => IndexedEventPage::Active {
                layer: page
                    .get("layer")
                    .and_then(|value| value.get("code"))
                    .and_then(Value::as_i64),
                trigger: page
                    .get("trigger")
                    .and_then(|value| value.get("code"))
                    .and_then(Value::as_i64),
            },
            Ok(None) => continue,
            Err(reason) => IndexedEventPage::Unknown(reason),
        };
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
                IndexedEventPage::Active { layer, trigger } => {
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
                    } else if !matches!(*layer, Some(0..=2)) {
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
        "mode": match query.mode { QueryMode::Move => "move", QueryMode::Route => "route" },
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
        matches!(code, 11030 | 11960 | 12110 | 12310 | 12410 | 22410)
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
    for field in ["item", "actor", "timer", "timer2"] {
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
    json!({"switches": runtime.switches, "variables": runtime.variables, "semantics": "only_supplied_values_are_known"})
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

fn unknown_result(map_id: u32, code: &str, message: &str) -> Value {
    json!({
        "map_id": map_id,
        "mode": "unknown",
        "status": "UNKNOWN",
        "analysis_complete": false,
        "diagnostics": [{"code": code, "message": message}],
        "path": [],
    })
}

fn route_unknown(
    query: &MapPassabilityQuery,
    start: Position,
    goal: Position,
    nodes_visited: usize,
    max_nodes: usize,
    reason: &str,
) -> Value {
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
        };
        assert!(
            select_active_page(&conditional, &runtime)
                .unwrap()
                .is_some()
        );
        let runtime = RuntimeState {
            switches: BTreeMap::new(),
            variables: BTreeMap::from([(100, 0)]),
        };
        assert!(
            select_active_page(&conditional, &runtime)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn event_layers_and_triggers_are_not_overclaimed() {
        let event = |layer: i64, trigger: i64| {
            json!({
                "map_id": 1, "id": 9, "x": 1, "y": 0,
                "page_details": [{
                    "condition": null,
                    "layer": {"code": layer},
                    "trigger": {"code": trigger},
                    "movement": {"move_type": {"code": 0}},
                    "graphic": {"tile_id": 75}
                }]
            })
        };
        let to = Position { x: 1, y: 0 };
        let runtime = RuntimeState::default();
        let same_layer_index =
            event_collision_index(&json!({"events": [event(1, 0)]}), 1, &runtime);
        let same_layer = check_events(&same_layer_index, to, "right");
        assert_eq!(same_layer["status"], "BLOCKED");

        let below_layer_index =
            event_collision_index(&json!({"events": [event(0, 0)]}), 1, &runtime);
        let below_layer = check_events(&below_layer_index, to, "right");
        assert_eq!(below_layer["status"], "PASSABLE");

        let touch_index = event_collision_index(&json!({"events": [event(0, 1)]}), 1, &runtime);
        let touch_trigger = check_events(&touch_index, to, "right");
        assert_eq!(touch_trigger["status"], "UNKNOWN");
        assert_eq!(
            touch_trigger["diagnostics"][0]["reason"],
            "event_trigger_effect_unmodeled"
        );
    }

    #[test]
    fn events_with_missing_locations_or_unknown_pages_prevent_passability_claims() {
        let runtime = RuntimeState::default();
        let position = Position { x: 4, y: 2 };
        let missing_location = event_collision_index(
            &json!({"events": [{"map_id": 1, "id": 2, "x": null, "y": null, "page_details": []}]}),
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
    fn active_autonomous_events_make_the_map_unknown_without_running_the_vm() {
        let report = json!({"events": [{
            "map_id": 1, "id": 3, "page_details": [{
                "condition": null,
                "trigger": {"code": 3},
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
                "trigger": {"code": 3},
                "layer": {"code": 0},
                "commands": [{"code": 11960}, {"code": 11030}, {"code": 12320}],
                "movement": {"move_type": {"code": 0}}
            }]
        }]});
        assert_eq!(
            unsupported_map_runtime(&harmless, 1, &RuntimeState::default()),
            None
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
                diagnostics: vec![],
            },
        );
        chipset.upper = Some(vec![0x0f; 144]);
        chipset.lower = Some(vec![0x0f; 162]);
        data.chipsets.insert(1, chipset);
        let query = MapPassabilityQuery {
            map_id: 1,
            mode: QueryMode::Route,
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 2, y: 0 }),
            runtime_state: RuntimeState::default(),
            max_nodes: Some(1),
        };
        let result = analyze(&data, &json!({"events":[]}), &query).unwrap();
        assert_eq!(result["status"], "UNKNOWN");
        assert_eq!(result["reachable"], Value::Null);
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
            from: None,
            to: None,
            start: Some(Position { x: 0, y: 0 }),
            goal: Some(Position { x: 2, y: 0 }),
            runtime_state: RuntimeState::default(),
            max_nodes: Some(3),
        };
        let result = analyze(&data, &json!({"events": []}), &query).unwrap();
        assert_eq!(result["status"], "PASSABLE");
        assert_eq!(result["reachable"], true);
        assert_eq!(result["path"].as_array().unwrap().len(), 3);
    }
}
