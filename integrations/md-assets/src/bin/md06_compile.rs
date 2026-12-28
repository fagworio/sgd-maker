use serde::Serialize;
use sgd_maker_md_assets::{
    AssetCategory, DecodedAssetImage, MapTileTraceInput, MapTileTraceReport, ResourceResolver,
    ScenePaletteImageRegionV1, SpriteRectSpec, VdpSceneBudget, adapt_image_nearest,
    adapt_scene_palette_plan_v3, apply_scene_palette_plan,
    apply_scene_palette_plan_to_image_regions_v3, build_map_tile_trace,
    collect_scene_palette_image_regions, collect_scene_palette_request_with_event_tiles,
    encode_event_character_frames, encode_sprite_rect_column_major, evaluate_scene_budget,
    extract_battlecharset_pose_48x48, extract_charset_frames_24x32, extract_chipset_sheets,
    extract_system_ui_slices, find_project_ir_map, pad_center_image,
    project_battle::ProjectBattleData, project_battle::select_project_battle_data,
    quantize_to_md_palette15, quantize_to_md_palette15_local_contrast,
    render_scene_palette_preview_rgb, resolve_project_exploration_character,
    select_event_map_for_asset_mode,
};
use sgd_maker_md_battle::{
    UnsupportedBattlePolicy, compile_battle_database, emit_sgdk_battle_header,
};
use sgd_maker_md_event::{
    EventDiagnostic, MAX_ACTIVE_NPCS, NO_EVENT_GRAPHIC, UnsupportedOpcodePolicy,
    compile_events_with_transfer_targets, emit_sgdk_events_header,
};
use sgd_maker_md_gfx::{
    MdPalette, PaletteAssetCategoryV1, PaletteAssetIdentityV1, PaletteAssignmentPlanV3,
    PaletteCandidateReportV3, PaletteDiagnosticV1, PaletteTileRegionV1, SceneGroupContinuityReport,
    ScenePaletteRequestV3, Tile8x8, bgr9_weighted_distance_sq, deduplicate_tiles_with_flips,
    evaluate_group_continuity, plan_scene_palettes, plan_scene_palettes_v3_candidates,
    rgb_to_md_bgr9,
};
use sgd_maker_md_ir::{
    IrChoiceCancelMode, IrEventCommand, IrEventLayer, IrEventPage, IrEventTrigger, IrMap,
    IrMapEvent, IrMapKind, IrNpcGraphic, IrPageCondition, IrSwitchOp, IrVariableOp,
    IrVariableOperand,
};
use sgd_maker_md_map::{
    LowerTileKind, MapBudgetReport, MapSource, PaletteTileSource, TilesetInput, VdpCell,
    audit_project_maps_readonly, compile_maps, decode_lower_tile, emit_sgdk_maps_header,
    evaluate_map_budget, resolve_autotile_quadrants, validate_portals,
};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

const MD08_BATTLE_BACKDROP_WIDTH: usize = 320;
const MD08_BATTLE_BACKDROP_HEIGHT: usize = 160;
const MD08_BATTLE_VIEWPORT_HEIGHT: i32 = 144;
const MD08_BATTLE_BACKDROP_MAP_WIDTH: usize = MD08_BATTLE_BACKDROP_WIDTH / 8;
const MD08_BATTLE_BACKDROP_MAP_HEIGHT: usize = MD08_BATTLE_BACKDROP_HEIGHT / 8;
const MD08_TILE_USER_INDEX: u16 = 16;
const MD08_ASSET_DMA_TILES_PER_FRAME: usize = 220;

#[derive(Serialize)]
struct AssetSourceProvenance {
    category: String,
    requested_name: String,
    origin: String,
    source_path: String,
    source_sha256: String,
    source_format: String,
    width: usize,
    height: usize,
    transparency_index: u8,
    palette_entries: usize,
    used_palette_indices: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct MapAutotileUsage {
    block: u8,
    pattern: u8,
    quadrants: [u8; 4],
    cells: usize,
    map_cells: Vec<[u32; 2]>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct MapUpperLayerUsage {
    x: u32,
    y: u32,
    source_tile_id: u32,
    compiled_quadrants: [VdpCell; 4],
}

#[derive(Debug, Default, Serialize)]
struct ScenePaletteGroupMetric {
    tiles: usize,
    lossy_tiles: usize,
    distinct_source_colors_mapped: usize,
    baseline_weighted_distance: u64,
    quantized_weighted_distance: u64,
}

#[derive(Debug, Serialize)]
struct ScenePaletteV3AssetMetric {
    asset: PaletteAssetIdentityV1,
    tiles: usize,
    lossy_tiles: usize,
    source_color_occurrences: u64,
    distinct_source_colors: usize,
    distinct_source_colors_remapped: usize,
    baseline_weighted_distance: u64,
    total_weighted_distance: u64,
    distance_delta: i64,
}

fn scene_palette_v3_group_metrics(
    request: &ScenePaletteRequestV3,
    plan: &PaletteAssignmentPlanV3,
    baseline_palettes: &BTreeMap<PaletteAssetIdentityV1, MdPalette>,
) -> Result<Vec<ScenePaletteV3AssetMetric>, String> {
    if request.scene_id != plan.scene_id {
        return Err("scene palette v3 metrics received a plan for another scene".to_owned());
    }
    if request.tiles.len() != plan.tiles.len() {
        return Err("scene palette v3 metrics require a complete tile plan".to_owned());
    }
    let requests = request
        .tiles
        .iter()
        .map(|tile| (tile.identity.clone(), tile))
        .collect::<BTreeMap<_, _>>();
    if requests.len() != request.tiles.len() {
        return Err("scene palette v3 metrics request repeats a tile identity".to_owned());
    }
    let mut grouped = BTreeMap::<PaletteAssetIdentityV1, ScenePaletteV3AssetMetric>::new();
    let mut assignments = BTreeMap::new();
    let mut colors_by_asset = BTreeMap::<PaletteAssetIdentityV1, BTreeSet<u16>>::new();
    let mut remapped_by_asset = BTreeMap::<PaletteAssetIdentityV1, BTreeSet<u16>>::new();
    for assignment in &plan.tiles {
        if assignments
            .insert(assignment.identity.clone(), ())
            .is_some()
        {
            return Err("scene palette v3 metrics plan repeats a tile identity".to_owned());
        }
        let tile = requests
            .get(&assignment.identity)
            .ok_or_else(|| "scene palette v3 metrics plan has an unknown tile".to_owned())?;
        let bank = plan
            .palettes
            .get(assignment.bank as usize)
            .ok_or_else(|| "scene palette v3 metrics plan uses a missing bank".to_owned())?;
        let baseline = baseline_palettes
            .get(&assignment.identity.asset)
            .ok_or_else(|| "scene palette v3 metrics baseline is missing an asset".to_owned())?;
        let metric = grouped
            .entry(assignment.identity.asset.clone())
            .or_insert_with(|| ScenePaletteV3AssetMetric {
                asset: assignment.identity.asset.clone(),
                tiles: 0,
                lossy_tiles: 0,
                source_color_occurrences: 0,
                distinct_source_colors: 0,
                distinct_source_colors_remapped: 0,
                baseline_weighted_distance: 0,
                total_weighted_distance: 0,
                distance_delta: 0,
            });
        metric.tiles += 1;
        metric.lossy_tiles += usize::from(assignment.weighted_distance > 0);
        metric.total_weighted_distance = metric
            .total_weighted_distance
            .saturating_add(assignment.weighted_distance);
        for (color, count) in &tile.color_histogram {
            metric.source_color_occurrences = metric
                .source_color_occurrences
                .saturating_add(u64::from(*count));
            colors_by_asset
                .entry(assignment.identity.asset.clone())
                .or_default()
                .insert(*color);
        }
        let baseline_tile_distance =
            tile.color_histogram
                .iter()
                .fold(0u64, |sum, (color, count)| {
                    let nearest = baseline
                        .colors
                        .iter()
                        .enumerate()
                        .skip(1)
                        .take(baseline.used_colors.saturating_sub(1))
                        .map(|(index, candidate)| {
                            (index, bgr9_weighted_distance_sq(*color, *candidate))
                        })
                        .min_by_key(|(index, distance)| (*distance, *index))
                        .map_or(0, |(_, distance)| distance);
                    sum.saturating_add(nearest.saturating_mul(u64::from(*count)))
                });
        metric.baseline_weighted_distance = metric.baseline_weighted_distance.saturating_add(
            baseline_tile_distance.saturating_mul(u64::from(tile.constraints.priority.max(1))),
        );
        for (source_color, output_index) in &assignment.color_indices {
            let output_color = bank
                .colors
                .get(*output_index as usize)
                .ok_or_else(|| "scene palette v3 metrics index exceeds bank".to_owned())?;
            if source_color != output_color {
                remapped_by_asset
                    .entry(assignment.identity.asset.clone())
                    .or_default()
                    .insert(*source_color);
            }
        }
    }
    if assignments.len() != requests.len()
        || assignments
            .keys()
            .collect::<std::collections::BTreeSet<_>>()
            != requests.keys().collect::<std::collections::BTreeSet<_>>()
    {
        return Err("scene palette v3 metrics plan does not cover the request exactly".to_owned());
    }
    for (asset, metric) in &mut grouped {
        metric.distinct_source_colors = colors_by_asset.get(asset).map_or(0, BTreeSet::len);
        metric.distinct_source_colors_remapped =
            remapped_by_asset.get(asset).map_or(0, BTreeSet::len);
        let delta = i128::from(metric.total_weighted_distance)
            - i128::from(metric.baseline_weighted_distance);
        metric.distance_delta = delta.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    }
    Ok(grouped.into_values().collect())
}

fn preserve_scene_palette_bank_baseline(
    request: &ScenePaletteRequestV3,
    plan: &mut PaletteAssignmentPlanV3,
    bank_id: u8,
    baseline: &MdPalette,
) -> Result<(), String> {
    if request.scene_id != plan.scene_id || plan.palettes.len() != 4 || bank_id >= 4 {
        return Err("scene palette bank baseline does not match the plan".to_owned());
    }
    if !plan.diagnostics.is_empty() || baseline.used_colors < 2 || baseline.used_colors > 16 {
        return Err("scene palette bank baseline or plan is not valid".to_owned());
    }
    let requests = request
        .tiles
        .iter()
        .map(|tile| (tile.identity.clone(), tile))
        .collect::<BTreeMap<_, _>>();
    if requests.len() != request.tiles.len() {
        return Err("scene palette bank baseline request repeats a tile identity".to_owned());
    }
    plan.palettes[usize::from(bank_id)] = baseline.clone();
    for assignment in plan.tiles.iter_mut().filter(|tile| tile.bank == bank_id) {
        let tile = requests
            .get(&assignment.identity)
            .ok_or_else(|| "scene palette bank baseline plan has an unknown tile".to_owned())?;
        if tile.constraints.allowed_bank_mask & (1 << bank_id) == 0
            || assignment.transparent_index != tile.constraints.transparent_index
        {
            return Err("scene palette bank baseline violates tile constraints".to_owned());
        }
        let mut color_indices = Vec::with_capacity(tile.color_histogram.len());
        let mut weighted_distance = 0u64;
        for (source_color, count) in &tile.color_histogram {
            let (index, distance) = baseline
                .colors
                .iter()
                .enumerate()
                .skip(1)
                .take(baseline.used_colors - 1)
                .map(|(index, color)| (index, bgr9_weighted_distance_sq(*source_color, *color)))
                .min_by_key(|(index, distance)| (*distance, *index))
                .ok_or_else(|| "scene palette bank baseline has no opaque colors".to_owned())?;
            color_indices.push((*source_color, index as u8));
            weighted_distance =
                weighted_distance.saturating_add(distance.saturating_mul(u64::from(*count)));
        }
        assignment.color_indices = color_indices;
        assignment.weighted_distance =
            weighted_distance.saturating_mul(u64::from(tile.constraints.priority.max(1)));
    }
    plan.total_weighted_distance = plan
        .tiles
        .iter()
        .map(|tile| tile.weighted_distance)
        .fold(0u64, u64::saturating_add);
    Ok(())
}

fn map_upper_layer_usage(
    map: &MapSource,
    physical_width: u32,
    bg_a_cells: &[VdpCell],
) -> Vec<MapUpperLayerUsage> {
    map.upper_layer
        .iter()
        .enumerate()
        .filter_map(|(index, source_tile_id)| {
            if *source_tile_id == 10000 {
                return None;
            }
            let x = index as u32 % map.width;
            let y = index as u32 / map.width;
            let px = x * 2;
            let py = y * 2;
            let row = (py * physical_width) as usize;
            Some(MapUpperLayerUsage {
                x,
                y,
                source_tile_id: *source_tile_id,
                compiled_quadrants: [
                    bg_a_cells[row + px as usize],
                    bg_a_cells[row + px as usize + 1],
                    bg_a_cells[row + physical_width as usize + px as usize],
                    bg_a_cells[row + physical_width as usize + px as usize + 1],
                ],
            })
        })
        .collect()
}

fn map_autotile_usage(lower_layer: &[u32], map_width: u32) -> Vec<MapAutotileUsage> {
    let mut coordinates = BTreeMap::<(u8, u8), Vec<[u32; 2]>>::new();
    for (index, raw) in lower_layer.iter().enumerate() {
        if let Some(LowerTileKind::Autotile { block, autotile_id }) = decode_lower_tile(*raw) {
            coordinates.entry((block, autotile_id)).or_default().push([
                (index % map_width as usize) as u32,
                (index / map_width as usize) as u32,
            ]);
        }
    }
    coordinates
        .into_iter()
        .map(|((block, pattern), map_cells)| MapAutotileUsage {
            block,
            pattern,
            quadrants: resolve_autotile_quadrants(pattern),
            cells: map_cells.len(),
            map_cells,
        })
        .collect()
}

#[derive(Serialize)]
struct EventGraphicAssetBuildReport {
    asset_id: u8,
    name: String,
    character_index: u8,
    translucent: bool,
    source_sha256: String,
    frame_count: usize,
    tiles_per_frame: usize,
    rom_bytes: usize,
}

#[derive(Serialize)]
struct Md08AssetBuildReport {
    project_id: String,
    project_revision: String,
    real_assets_required: bool,
    event_source_map_id: u32,
    event_source_map_name: String,
    event_skip_unsupported_commands: bool,
    compiled_event_count: usize,
    compiled_event_page_count: usize,
    compiled_event_graphic_page_count: usize,
    compiled_event_graphic_event_count: usize,
    compiled_event_graphic_asset_count: usize,
    event_graphic_assets: Vec<EventGraphicAssetBuildReport>,
    event_sprite_vram_slot_count: usize,
    event_sprite_vram_tiles_reserved: usize,
    event_sprite_vram_bytes_reserved: usize,
    event_graphic_rom_bytes: usize,
    event_graphic_sprite_dma_bytes_per_frame: usize,
    unsupported_event_command_count: usize,
    event_diagnostics: Vec<EventDiagnostic>,
    selected_map_id: u32,
    selected_map_name: String,
    selected_map_start_x: u32,
    selected_map_start_y: u32,
    selected_map_width: u32,
    selected_map_height: u32,
    selected_map_chipset_id: u32,
    selected_map_chipset_name: String,
    map_tile_trace: MapTileTraceReport,
    selected_exploration_actor_id: u32,
    selected_exploration_charset: String,
    selected_exploration_character_index: u8,
    map_tile_count: usize,
    map_autotile_usage: Vec<MapAutotileUsage>,
    map_upper_priority_tiles: usize,
    map_upper_priority_quadrants: usize,
    map_upper_layer_usage: Vec<MapUpperLayerUsage>,
    map_transparent_upper_cells: usize,
    map_water_animation_cells: usize,
    scene_palette_schema: String,
    scene_palette_allowed_banks: u8,
    scene_palette_requested_tiles: usize,
    scene_palette_assigned_tiles: usize,
    scene_palette_bank_tile_counts: [usize; 4],
    scene_palette_diagnostics: Vec<String>,
    scene_palette_v2_assigned_tiles: usize,
    scene_palette_v2_bank_tile_counts: [usize; 4],
    scene_palette_v2_lossy_tiles: usize,
    scene_palette_v2_source_colors_lost: usize,
    scene_palette_v2_total_weighted_distance: u64,
    scene_palette_global_baseline_weighted_distance: u64,
    scene_palette_v2_distance_delta: i64,
    scene_palette_v2_distance_reduction_ppm: i64,
    scene_palette_v2_groups: BTreeMap<String, ScenePaletteGroupMetric>,
    scene_palette_v2_map_compiled: bool,
    scene_palette_v2_unique_tiles: usize,
    scene_palette_v2_cells_by_bank: [usize; 4],
    scene_palette_output_mode: String,
    scene_palette_v3_request_schema: String,
    scene_palette_v3_asset_provenance: Vec<PaletteAssetIdentityV1>,
    scene_palette_v3_asset_metrics: Vec<ScenePaletteV3AssetMetric>,
    scene_palette_v3_tile_identity_count: usize,
    scene_palette_v3_planned_tiles: usize,
    scene_palette_v3_bank_tile_counts: [usize; 4],
    scene_palette_v3_total_weighted_distance: u64,
    scene_palette_v3_diagnostics: Vec<PaletteDiagnosticV1>,
    scene_palette_v3_applied_asset_count: usize,
    scene_palette_v3_applied_tile_count: usize,
    scene_palette_v3_applied_bank_tile_counts: [usize; 4],
    scene_palette_v3_selected_strategy: String,
    scene_palette_v3_continuity: SceneGroupContinuityReport,
    scene_palette_v3_shared_colors_unique: usize,
    scene_palette_v3_shared_colors_recycled_pairs: usize,
    scene_palette_v3_shared_colors_minority: usize,
    scene_palette_v3_candidates: Vec<PaletteCandidateReportV3>,
    battle_scene_palette_schema: String,
    battle_scene_palette_assets: Vec<PaletteAssetIdentityV1>,
    battle_scene_palette_asset_metrics: Vec<ScenePaletteV3AssetMetric>,
    battle_scene_palette_tile_count: usize,
    battle_scene_palette_planned_tiles: usize,
    battle_scene_palette_bank_tile_counts: [usize; 4],
    battle_scene_palette_total_weighted_distance: u64,
    battle_scene_palette_diagnostics: Vec<PaletteDiagnosticV1>,
    battle_scene_palette_applied_asset_count: usize,
    battle_scene_palette_applied_tile_count: usize,
    battle_scene_palette_applied_bank_tile_counts: [usize; 4],
    map_storage_budget: MapBudgetReport,
    selected_troop_id: u32,
    selected_troop_members: usize,
    enemy_asset_count: usize,
    battle_sprite_tile_count: usize,
    battle_scene_upload_frames: usize,
    battle_scene_upload_bytes: usize,
    unsupported_skill_ids: Vec<u32>,
    unsupported_troop_event_ids: Vec<u32>,
    provenance: Vec<AssetSourceProvenance>,
    explore_budget: VdpSceneBudget,
    battle_budget: VdpSceneBudget,
}

struct CliConfig {
    assets_h: PathBuf,
    report_json: PathBuf,
    project_dir: Option<PathBuf>,
    rtp_dirs: Vec<PathBuf>,
    require_real_assets: bool,
    skip_unsupported_event_commands: bool,
    use_scene_palette_v2: bool,
    comparison_dir: Option<PathBuf>,
    troop_id: Option<u32>,
    map_id: Option<u32>,
    start_x: Option<u32>,
    start_y: Option<u32>,
}

fn resolve_map_selection(
    maps: &BTreeMap<u32, MapSource>,
    project_start_map_id: u32,
    project_start_x: u32,
    project_start_y: u32,
    map_id_override: Option<u32>,
    start_x_override: Option<u32>,
    start_y_override: Option<u32>,
) -> Result<(&MapSource, u32, u32), String> {
    if start_x_override.is_some() != start_y_override.is_some() {
        return Err("--start-x and --start-y must be provided together".to_owned());
    }
    let map_id = map_id_override.unwrap_or(project_start_map_id);
    let map = maps
        .get(&map_id)
        .ok_or_else(|| format!("selected map {map_id} is unavailable in the project"))?;
    let (x, y) = match (start_x_override, start_y_override) {
        (Some(x), Some(y)) => (x, y),
        (None, None) if map_id == project_start_map_id => (project_start_x, project_start_y),
        (None, None) => {
            return Err(format!(
                "--map-id {map_id} differs from the LMT player-start map; --start-x and --start-y are required"
            ));
        }
        _ => unreachable!("paired start coordinates were checked above"),
    };
    if x >= map.width || y >= map.height {
        return Err(format!(
            "selected start ({x},{y}) is outside map {} ({}x{})",
            map.id, map.width, map.height
        ));
    }
    Ok((map, x, y))
}

fn adapt_battle_backdrop(img: &DecodedAssetImage) -> Vec<u8> {
    adapt_image_nearest(img, MD08_BATTLE_BACKDROP_WIDTH, MD08_BATTLE_BACKDROP_HEIGHT)
}

fn system_ui_palette_request_image(
    system: &DecodedAssetImage,
) -> Result<DecodedAssetImage, String> {
    let ui_slices = extract_system_ui_slices(system)?;
    let make_bar_raw = |fill_idx: u8| -> [u8; 64] {
        let mut pixels = [0u8; 64];
        for y in 0..8 {
            for x in 0..8 {
                pixels[y * 8 + x] = if y == 0 || y == 7 {
                    ui_slices.gauge_border_idx
                } else {
                    fill_idx
                };
            }
        }
        pixels
    };
    let raw_ui = [
        ui_slices.bg_rows[0],
        ui_slices.bg_rows[1],
        ui_slices.bg_rows[2],
        ui_slices.bg_rows[3],
        ui_slices.frame_tl,
        ui_slices.frame_t,
        ui_slices.frame_tr,
        ui_slices.frame_l,
        ui_slices.frame_r,
        ui_slices.frame_bl,
        ui_slices.frame_b,
        ui_slices.frame_br,
        ui_slices.cursor_8x8,
        make_bar_raw(ui_slices.gauge_bg_idx),
        make_bar_raw(ui_slices.gauge_hp_idx),
        make_bar_raw(ui_slices.gauge_mp_idx),
        make_bar_raw(ui_slices.gauge_atb_idx),
    ];
    let indices = raw_ui.into_iter().flatten().collect();
    Ok(DecodedAssetImage {
        width: 8,
        height: 8 * 17,
        indices,
        ..system.clone()
    })
}

fn merge_scene_palette_requests(
    target: &mut ScenePaletteRequestV3,
    additional: ScenePaletteRequestV3,
) -> Result<(), String> {
    if target.schema != additional.schema || target.scene_id != additional.scene_id {
        return Err("cannot merge palette requests with different schemas or scene ids".to_owned());
    }
    target.assets.extend(additional.assets);
    target.assets.sort();
    target.assets.dedup();
    target.tiles.extend(additional.tiles);
    target
        .tiles
        .sort_by(|left, right| left.identity.cmp(&right.identity));
    if target
        .tiles
        .windows(2)
        .any(|pair| pair[0].identity == pair[1].identity)
    {
        return Err(format!(
            "scene '{}' repeats a palette tile identity",
            target.scene_id
        ));
    }
    Ok(())
}

fn has_event_skip_unsupported_flag(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--event-skip-unsupported")
}

fn parse_cli() -> Result<CliConfig, String> {
    let args: Vec<String> = env::args().collect();
    let skip_unsupported_event_commands = has_event_skip_unsupported_flag(&args);
    let mut positional = Vec::new();
    let mut project_dir = env::var("MD06_PROJECT_DIR").ok().map(PathBuf::from);
    let mut rtp_dirs: Vec<PathBuf> = env::var("MD06_RTP_DIR")
        .ok()
        .map(|s| vec![PathBuf::from(s)])
        .unwrap_or_default();
    let mut require_real_assets = false;
    let mut use_scene_palette_v2 = false;
    let mut comparison_dir = None;
    let mut troop_id = None;
    let mut map_id = None;
    let mut start_x = None;
    let mut start_y = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--project-dir" => {
                i += 1;
                let v = args.get(i).ok_or("--project-dir requires a path")?;
                project_dir = Some(PathBuf::from(v));
            }
            "--rtp-dir" => {
                i += 1;
                let v = args.get(i).ok_or("--rtp-dir requires a path")?;
                rtp_dirs.push(PathBuf::from(v));
            }
            "--require-real-assets" => {
                require_real_assets = true;
            }
            "--event-skip-unsupported" => {}
            "--scene-palette-v2" => {
                use_scene_palette_v2 = true;
            }
            "--comparison-dir" => {
                i += 1;
                let v = args.get(i).ok_or("--comparison-dir requires a path")?;
                comparison_dir = Some(PathBuf::from(v));
            }
            "--troop-id" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or("--troop-id requires an unsigned integer")?;
                troop_id = Some(
                    value
                        .parse::<u32>()
                        .map_err(|error| format!("invalid --troop-id '{value}': {error}"))?,
                );
            }
            "--map-id" => {
                i += 1;
                let value = args.get(i).ok_or("--map-id requires an unsigned integer")?;
                map_id = Some(
                    value
                        .parse::<u32>()
                        .map_err(|error| format!("invalid --map-id '{value}': {error}"))?,
                );
            }
            "--start-x" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or("--start-x requires an unsigned integer")?;
                start_x = Some(
                    value
                        .parse::<u32>()
                        .map_err(|error| format!("invalid --start-x '{value}': {error}"))?,
                );
            }
            "--start-y" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or("--start-y requires an unsigned integer")?;
                start_y = Some(
                    value
                        .parse::<u32>()
                        .map_err(|error| format!("invalid --start-y '{value}': {error}"))?,
                );
            }
            "--out-h" => {
                i += 1;
                let v = args.get(i).ok_or("--out-h requires a path")?;
                positional.insert(0, v.clone());
            }
            "--out-report" => {
                i += 1;
                let v = args.get(i).ok_or("--out-report requires a path")?;
                if positional.is_empty() {
                    positional.push("build/md06_assets.h".to_owned());
                }
                positional.push(v.clone());
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag '{other}'"));
            }
            pos => positional.push(pos.to_owned()),
        }
        i += 1;
    }

    let assets_h = PathBuf::from(
        positional
            .first()
            .map(String::as_str)
            .unwrap_or("build/md06_assets.h"),
    );
    let report_json = PathBuf::from(
        positional
            .get(1)
            .map(String::as_str)
            .unwrap_or("build/md06_budget_report.json"),
    );

    if require_real_assets && project_dir.is_none() && rtp_dirs.is_empty() {
        return Err(
            "--require-real-assets set, but neither --project-dir nor --rtp-dir was provided"
                .to_owned(),
        );
    }

    Ok(CliConfig {
        assets_h,
        report_json,
        project_dir,
        rtp_dirs,
        require_real_assets,
        skip_unsupported_event_commands,
        use_scene_palette_v2,
        comparison_dir,
        troop_id,
        map_id,
        start_x,
        start_y,
    })
}

fn bgr9_to_rgb8(bgr9: u16) -> [u8; 3] {
    let r = (((bgr9 >> 1) & 0x07) * 255 / 7) as u8;
    let g = (((bgr9 >> 5) & 0x07) * 255 / 7) as u8;
    let b = (((bgr9 >> 9) & 0x07) * 255 / 7) as u8;
    [r, g, b]
}

fn scene_palette_distance(
    request: &sgd_maker_md_gfx::ScenePaletteRequestV2,
    palette: &MdPalette,
) -> u64 {
    request.tiles.iter().fold(0u64, |scene_total, tile| {
        let tile_total = tile
            .color_histogram
            .iter()
            .fold(0u64, |total, (color, count)| {
                let nearest = palette
                    .colors
                    .iter()
                    .enumerate()
                    .skip(1)
                    .take(palette.used_colors.saturating_sub(1))
                    .map(|(index, candidate)| {
                        (index, bgr9_weighted_distance_sq(*color, *candidate))
                    })
                    .min_by_key(|(index, distance)| (*distance, *index))
                    .map_or(0, |(_, distance)| distance);
                total.saturating_add(nearest.saturating_mul(u64::from(*count)))
            });
        scene_total.saturating_add(tile_total.saturating_mul(u64::from(tile.priority.max(1))))
    })
}

fn scene_palette_source_group(source: PaletteTileSource) -> String {
    match source {
        PaletteTileSource::Autotile { block, .. } => format!("autotile_block_{block:02}"),
        PaletteTileSource::LowerStatic { .. } => "lower_static".to_owned(),
        PaletteTileSource::UpperStatic { .. } => "upper_static".to_owned(),
        PaletteTileSource::Water { frame, .. } => format!("water_frame_{frame}"),
    }
}

fn tile_palette_distance(
    tile: &sgd_maker_md_gfx::TilePaletteRequestV2,
    palette: &MdPalette,
) -> u64 {
    tile.color_histogram
        .iter()
        .fold(0u64, |total, (color, count)| {
            let nearest = palette
                .colors
                .iter()
                .enumerate()
                .skip(1)
                .take(palette.used_colors.saturating_sub(1))
                .map(|(index, candidate)| (index, bgr9_weighted_distance_sq(*color, *candidate)))
                .min_by_key(|(index, distance)| (*distance, *index))
                .map_or(0, |(_, distance)| distance);
            total.saturating_add(nearest.saturating_mul(u64::from(*count)))
        })
        .saturating_mul(u64::from(tile.priority.max(1)))
}

fn write_png_rgb(path: &Path, width: usize, height: usize, rgb: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let file = fs::File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("png header {}: {e}", path.display()))?;
    writer
        .write_image_data(rgb)
        .map_err(|e| format!("png data {}: {e}", path.display()))?;
    Ok(())
}

fn indexed_to_rgb(width: usize, height: usize, palette: &[[u8; 3]], indices: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 3);
    for &idx in indices.iter().take(width * height) {
        if idx == 0 {
            out.extend_from_slice(&[24, 16, 40]); // dark magenta-slate backdrop for transparency preview
        } else {
            let c = palette.get(idx as usize).copied().unwrap_or([0, 0, 0]);
            out.extend_from_slice(&c);
        }
    }
    out
}

fn quantized_to_rgb(width: usize, height: usize, pal: &MdPalette, indices: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 3);
    for &idx in indices.iter().take(width * height) {
        if idx == 0 {
            out.extend_from_slice(&[24, 16, 40]);
        } else {
            let c = bgr9_to_rgb8(pal.colors[(idx & 0x0F) as usize]);
            out.extend_from_slice(&c);
        }
    }
    out
}

fn decode_4bpp_tiles_grid_to_rgb(
    tiles: &[[u8; 32]],
    cols_tiles: usize,
    rows_tiles: usize,
    pal: &MdPalette,
    column_major: bool,
) -> Vec<u8> {
    let w = cols_tiles * 8;
    let h = rows_tiles * 8;
    let mut rgb = vec![0u8; w * h * 3];
    for ty in 0..rows_tiles {
        for tx in 0..cols_tiles {
            let tile_idx = if column_major {
                tx * rows_tiles + ty
            } else {
                ty * cols_tiles + tx
            };
            let tile = tiles.get(tile_idx).copied().unwrap_or([0u8; 32]);
            for py in 0..8 {
                for px4 in 0..4 {
                    let b = tile[py * 4 + px4];
                    let p0 = (b >> 4) & 0x0F;
                    let p1 = b & 0x0F;
                    for (sub, p) in [(0, p0), (1, p1)] {
                        let gx = tx * 8 + px4 * 2 + sub;
                        let gy = ty * 8 + py;
                        let off = (gy * w + gx) * 3;
                        let c = if p == 0 {
                            [24, 16, 40]
                        } else {
                            bgr9_to_rgb8(pal.colors[p as usize])
                        };
                        rgb[off..off + 3].copy_from_slice(&c);
                    }
                }
            }
        }
    }
    rgb
}

fn tile_from_indices(indices: &[u8], stride_w: usize, x0: usize, y0: usize) -> [u8; 32] {
    let mut tile = [0u8; 32];
    for py in 0..8 {
        for px4 in 0..4 {
            let sx = x0 + px4 * 2;
            let sy = y0 + py;
            let p0 = indices[sy * stride_w + sx] & 0x0F;
            let p1 = indices[sy * stride_w + sx + 1] & 0x0F;
            tile[py * 4 + px4] = (p0 << 4) | p1;
        }
    }
    tile
}

fn quantize_shared_palette15(images: &[&DecodedAssetImage]) -> (MdPalette, Vec<Vec<u8>>) {
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for img in images {
        for &idx in &img.indices {
            if idx == 0 {
                continue;
            }
            let rgb = img
                .palette_rgb
                .get(idx as usize)
                .copied()
                .unwrap_or([0, 0, 0]);
            let bgr9 = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
            *counts.entry(bgr9).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<(u16, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut colors = [0u16; 16];
    let mut used = 1usize;
    for (bgr9, _) in ranked.into_iter().take(15) {
        colors[used] = bgr9;
        used += 1;
    }
    let pal = MdPalette {
        colors,
        used_colors: used,
    };

    let remapped_list = images
        .iter()
        .map(|img| {
            let mut remap = [0u8; 256];
            for (src_idx, rgb) in img.palette_rgb.iter().enumerate() {
                if src_idx == 0 {
                    remap[src_idx] = 0;
                    continue;
                }
                let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
                let tr = ((target >> 1) & 7) as i32;
                let tg = ((target >> 5) & 7) as i32;
                let tb = ((target >> 9) & 7) as i32;
                let mut best = 1u8;
                let mut best_dist = i32::MAX;
                for (slot, &c) in colors.iter().enumerate().skip(1) {
                    if c == 0 && slot >= used {
                        continue;
                    }
                    let dr = (((c >> 1) & 7) as i32) - tr;
                    let dg = (((c >> 5) & 7) as i32) - tg;
                    let db = (((c >> 9) & 7) as i32) - tb;
                    let dist = dr * dr + dg * dg + db * db;
                    if dist < best_dist {
                        best_dist = dist;
                        best = slot as u8;
                    }
                }
                remap[src_idx] = best;
            }
            img.indices.iter().map(|&idx| remap[idx as usize]).collect()
        })
        .collect();

    (pal, remapped_list)
}

fn quantize_system_palette_with_text(img: &DecodedAssetImage) -> (MdPalette, Vec<u8>) {
    // Reserve slot 15 for crisp white text (0x0EEE) used by SGDK VDP_drawTextBG.
    // Quantize System.png into slots 1..14, keeping slot 0 transparent.
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for &idx in &img.indices {
        if idx == 0 {
            continue;
        }
        let rgb = img
            .palette_rgb
            .get(idx as usize)
            .copied()
            .unwrap_or([0, 0, 0]);
        let bgr9 = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
        *counts.entry(bgr9).or_insert(0) += 1;
    }
    let mut ranked: Vec<(u16, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut colors = [0u16; 16];
    let mut used = 1usize;
    for (bgr9, _) in ranked.into_iter().take(14) {
        colors[used] = bgr9;
        used += 1;
    }
    colors[15] = 0x0EEE; // Crisp white for VDP text

    let mut remap = [0u8; 256];
    for (src_idx, rgb) in img.palette_rgb.iter().enumerate() {
        if src_idx == 0 {
            remap[src_idx] = 0;
            continue;
        }
        let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
        let tr = ((target >> 1) & 7) as i32;
        let tg = ((target >> 5) & 7) as i32;
        let tb = ((target >> 9) & 7) as i32;
        let mut best = 1u8;
        let mut best_dist = i32::MAX;
        for (slot, &c) in colors.iter().enumerate().take(15).skip(1) {
            if c == 0 && slot >= used {
                continue;
            }
            let dr = (((c >> 1) & 7) as i32) - tr;
            let dg = (((c >> 5) & 7) as i32) - tg;
            let db = (((c >> 9) & 7) as i32) - tb;
            let dist = dr * dr + dg * dg + db * db;
            if dist < best_dist {
                best_dist = dist;
                best = slot as u8;
            }
        }
        remap[src_idx] = best;
    }
    let remapped = img.indices.iter().map(|&idx| remap[idx as usize]).collect();
    (
        MdPalette {
            colors,
            used_colors: used,
        },
        remapped,
    )
}

fn remap_to_md_palette(img: &DecodedAssetImage, palette: &MdPalette) -> Vec<u8> {
    img.indices
        .iter()
        .map(|&src_idx| {
            if src_idx == 0 {
                return 0;
            }
            let rgb = img
                .palette_rgb
                .get(src_idx as usize)
                .copied()
                .unwrap_or([0, 0, 0]);
            let target = rgb_to_md_bgr9(rgb[0], rgb[1], rgb[2]);
            let mut best_idx = 1usize;
            let mut best_dist = i32::MAX;
            for (slot, &candidate) in palette
                .colors
                .iter()
                .enumerate()
                .take(palette.used_colors)
                .skip(1)
            {
                let dr = (((candidate >> 1) & 7) as i32) - (((target >> 1) & 7) as i32);
                let dg = (((candidate >> 5) & 7) as i32) - (((target >> 5) & 7) as i32);
                let db = (((candidate >> 9) & 7) as i32) - (((target >> 9) & 7) as i32);
                let distance = dr * dr + dg * dg + db * db;
                if distance < best_dist {
                    best_dist = distance;
                    best_idx = slot;
                }
            }
            best_idx as u8
        })
        .collect()
}

fn encode_48x48_in_4_hw_sprites(pixels: &[u8]) -> Vec<[u8; 32]> {
    // 48x48 split into 4 hardware sprites:
    // (0,0) 32x32 (4x4), (32,0) 16x32 (2x4), (0,32) 32x16 (4x2), (32,32) 16x16 (2x2)
    let mut out = Vec::with_capacity(36);
    out.extend(encode_sprite_rect_column_major(pixels, 48, 0, 0, 4, 4));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 32, 0, 2, 4));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 0, 32, 4, 2));
    out.extend(encode_sprite_rect_column_major(pixels, 48, 32, 32, 2, 2));
    out
}

#[derive(Debug, Clone)]
struct EncodedBattleSpriteChunk {
    x_px: usize,
    y_px: usize,
    width_tiles: usize,
    height_tiles: usize,
    tile_offset: usize,
}

#[derive(Debug, Clone)]
struct EncodedBattleSprite {
    asset_name: String,
    width: usize,
    height: usize,
    first_chunk: usize,
    chunks: Vec<EncodedBattleSpriteChunk>,
}

fn encode_battle_sprite(
    image: &DecodedAssetImage,
    remapped: &[u8],
    tiles: &mut Vec<[u8; 32]>,
    all_chunks: &mut Vec<EncodedBattleSpriteChunk>,
) -> Result<EncodedBattleSprite, String> {
    if remapped.len() != image.width * image.height {
        return Err(format!(
            "battle sprite '{}' has {} remapped pixels for {}x{} dimensions",
            image.name,
            remapped.len(),
            image.width,
            image.height
        ));
    }
    let width = image.width.div_ceil(8) * 8;
    let height = image.height.div_ceil(8) * 8;
    let quantized = DecodedAssetImage {
        indices: remapped.to_vec(),
        ..image.clone()
    };
    let padded = pad_center_image(&quantized, width, height);
    let first_chunk = all_chunks.len();
    let first_tile = tiles.len();
    let mut chunks = Vec::new();
    for y_tile in (0..height / 8).step_by(4) {
        for x_tile in (0..width / 8).step_by(4) {
            let chunk_width = (width / 8 - x_tile).min(4);
            let chunk_height = (height / 8 - y_tile).min(4);
            let tile_offset = tiles.len();
            tiles.extend(encode_sprite_rect_column_major(
                &padded,
                width,
                x_tile * 8,
                y_tile * 8,
                chunk_width,
                chunk_height,
            ));
            let chunk = EncodedBattleSpriteChunk {
                x_px: x_tile * 8,
                y_px: y_tile * 8,
                width_tiles: chunk_width,
                height_tiles: chunk_height,
                tile_offset,
            };
            chunks.push(chunk.clone());
            all_chunks.push(chunk);
        }
    }
    let sprite_tiles = &tiles[first_tile..];
    assert_non_trivial_tiles(&format!("Monster/{}", image.name), sprite_tiles)?;
    Ok(EncodedBattleSprite {
        asset_name: image.name.clone(),
        width,
        height,
        first_chunk,
        chunks,
    })
}

fn rectangles_overlap(left: &SpriteRectSpec, right: &SpriteRectSpec) -> bool {
    left.x < right.x + right.width_px
        && right.x < left.x + left.width_px
        && left.y < right.y + right.height_px
        && right.y < left.y + left.height_px
}

fn center_anchors_to_rectangles(anchors: &[SpriteRectSpec]) -> Vec<SpriteRectSpec> {
    anchors
        .iter()
        .map(|anchor| SpriteRectSpec {
            x: anchor.x - anchor.width_px / 2,
            y: anchor.y - anchor.height_px / 2,
            width_px: anchor.width_px,
            height_px: anchor.height_px,
        })
        .collect()
}

fn clamp_authored_rectangles(
    authored: &[SpriteRectSpec],
    region_left: i32,
    region_right: i32,
    field_height: i32,
) -> Option<Vec<SpriteRectSpec>> {
    let mut placed = Vec::with_capacity(authored.len());
    for rect in authored {
        if rect.width_px <= 0
            || rect.height_px <= 0
            || rect.width_px > region_right - region_left
            || rect.height_px > field_height
        {
            return None;
        }
        let x = rect.x.clamp(region_left, region_right - rect.width_px);
        let y = rect.y.clamp(0, field_height - rect.height_px);
        let candidate = SpriteRectSpec {
            x,
            y,
            width_px: rect.width_px,
            height_px: rect.height_px,
        };
        if placed
            .iter()
            .any(|other| rectangles_overlap(&candidate, other))
        {
            return None;
        }
        placed.push(candidate);
    }
    Some(placed)
}

fn layout_party_rectangles(authored: &[SpriteRectSpec]) -> Result<Vec<SpriteRectSpec>, String> {
    const SCREEN_WIDTH: i32 = 320;
    const FIELD_HEIGHT: i32 = MD08_BATTLE_VIEWPORT_HEIGHT;
    const GAP: i32 = 8;
    let region_left = SCREEN_WIDTH / 2 + 8;
    let region_right = SCREEN_WIDTH - 8;
    let centered = center_anchors_to_rectangles(authored);
    if let Some(placed) =
        clamp_authored_rectangles(&centered, region_left, region_right, FIELD_HEIGHT)
    {
        return Ok(placed);
    }
    if authored.is_empty() || authored.len() > 4 {
        return Err(format!(
            "party formation has {} members; the battle layout supports 1..=4",
            authored.len()
        ));
    }
    let max_width = authored.iter().map(|rect| rect.width_px).max().unwrap_or(0);
    let max_height = authored
        .iter()
        .map(|rect| rect.height_px)
        .max()
        .unwrap_or(0);
    if authored.len() == 4
        && max_width <= (region_right - region_left) / 3
        && max_height * 2 <= FIELD_HEIGHT
    {
        return Ok(authored
            .iter()
            .enumerate()
            .map(|(index, rect)| {
                let column = if index < 3 { index as i32 } else { 0 };
                SpriteRectSpec {
                    x: region_right - rect.width_px - column * max_width,
                    y: if index < 3 {
                        0
                    } else {
                        FIELD_HEIGHT - rect.height_px
                    },
                    width_px: rect.width_px,
                    height_px: rect.height_px,
                }
            })
            .collect());
    }
    let columns = if authored.len() == 2 {
        1
    } else {
        ((region_right - region_left + GAP) / (max_width + GAP)).clamp(1, 2)
    };
    let rows = (authored.len() as i32 + columns - 1) / columns;
    let group_height = rows * max_height + (rows - 1) * GAP;
    if group_height > FIELD_HEIGHT {
        return Err("party formation exceeds the 320x144 battle viewport".to_owned());
    }
    let start_y = (FIELD_HEIGHT - group_height) / 2;
    Ok(authored
        .iter()
        .enumerate()
        .map(|(index, rect)| {
            let column = index as i32 % columns;
            let row = index as i32 / columns;
            SpriteRectSpec {
                x: region_right - rect.width_px - column * (max_width + GAP),
                y: start_y + row * (max_height + GAP),
                width_px: rect.width_px,
                height_px: rect.height_px,
            }
        })
        .collect())
}

fn layout_enemy_rectangles(authored: &[SpriteRectSpec]) -> Result<Vec<SpriteRectSpec>, String> {
    const SCREEN_WIDTH: i32 = 320;
    const FIELD_HEIGHT: i32 = MD08_BATTLE_VIEWPORT_HEIGHT;
    const RIGHT_EDGE: i32 = SCREEN_WIDTH / 2 + 8;
    const LEFT_MARGIN: i32 = 8;
    let centered = center_anchors_to_rectangles(authored);
    let mut placed = Vec::with_capacity(centered.len());
    for rect in &centered {
        if rect.width_px <= 0
            || rect.height_px <= 0
            || rect.width_px > RIGHT_EDGE - LEFT_MARGIN
            || rect.height_px > FIELD_HEIGHT
        {
            return Err(format!(
                "enemy surface {}x{} cannot fit the left battle region",
                rect.width_px, rect.height_px
            ));
        }
        /* TroopMember x/y are center anchors. Preserve authored overlaps and order. */
        placed.push(SpriteRectSpec {
            x: rect.x.clamp(LEFT_MARGIN, RIGHT_EDGE - rect.width_px),
            y: rect.y.clamp(0, FIELD_HEIGHT - rect.height_px),
            width_px: rect.width_px,
            height_px: rect.height_px,
        });
    }
    Ok(placed)
}

fn project_battle_entity_rectangles(
    battle: &ProjectBattleData,
    enemy_assets: &[EncodedBattleSprite],
    enemy_asset_index_by_name: &BTreeMap<String, usize>,
) -> Result<Vec<SpriteRectSpec>, String> {
    let authored_party = battle
        .actor_assets
        .iter()
        .map(|actor| SpriteRectSpec {
            x: i32::from(actor.battle_x),
            y: i32::from(actor.battle_y),
            width_px: 48,
            height_px: 48,
        })
        .collect::<Vec<_>>();
    let mut entities = layout_party_rectangles(&authored_party)?;

    let troop = battle.document.troops.first().ok_or_else(|| {
        format!(
            "selected troop id={} is missing from battle IR",
            battle.selected_troop_id
        )
    })?;
    if troop.members.len() != battle.enemy_asset_names.len() {
        return Err(format!(
            "selected troop id={} member/asset counts differ ({} vs {})",
            troop.id,
            troop.members.len(),
            battle.enemy_asset_names.len()
        ));
    }
    let authored_enemies = troop
        .members
        .iter()
        .zip(&battle.enemy_asset_names)
        .map(|(member, asset_name)| {
            let name = asset_name.as_ref().ok_or_else(|| {
                format!(
                    "troop id={} member id={} has no real Monster asset",
                    troop.id, member.id
                )
            })?;
            let asset_index = *enemy_asset_index_by_name.get(name).ok_or_else(|| {
                format!("Monster asset '{}' has no encoded sprite dimensions", name)
            })?;
            let asset = enemy_assets
                .get(asset_index)
                .ok_or_else(|| format!("Monster asset '{}' has invalid encoded index", name))?;
            Ok(SpriteRectSpec {
                x: member.x,
                y: member.y,
                width_px: asset.width as i32,
                height_px: asset.height as i32,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    entities.extend(layout_enemy_rectangles(&authored_enemies)?);
    Ok(entities)
}

fn evaluate_project_battle_budget(
    entity_rectangles: &[SpriteRectSpec],
    unique_bg_tiles: usize,
    sprite_tiles: usize,
    system_font_tiles: usize,
    per_frame_dma_bytes: usize,
) -> Result<VdpSceneBudget, String> {
    let mut best = None;
    for target in entity_rectangles {
        let mut sprites = entity_rectangles.to_vec();
        let cursor_x = target.x + (target.width_px - 16) / 2;
        let cursor_y = (target.y - 18).max(1);
        for dy in [0, 8] {
            for dx in [0, 8] {
                sprites.push(SpriteRectSpec {
                    x: cursor_x + dx,
                    y: cursor_y + dy,
                    width_px: 8,
                    height_px: 8,
                });
            }
        }
        let candidate = evaluate_scene_budget(
            "battle",
            unique_bg_tiles,
            sprite_tiles,
            system_font_tiles,
            per_frame_dma_bytes,
            &sprites,
        )?;
        let replace = best.as_ref().is_none_or(|current: &VdpSceneBudget| {
            (
                candidate.max_sprites_on_scanline,
                candidate.max_sprite_px_on_scanline,
            ) > (
                current.max_sprites_on_scanline,
                current.max_sprite_px_on_scanline,
            )
        });
        if replace {
            best = Some(candidate);
        }
    }
    best.ok_or_else(|| "battle scene has no renderable entities for VDP budget".to_owned())
}

fn assert_non_trivial_tiles(label: &str, tiles: &[[u8; 32]]) -> Result<(), String> {
    let non_zero_tiles = tiles.iter().filter(|t| t.iter().any(|&b| b != 0)).count();
    if non_zero_tiles == 0 {
        return Err(format!(
            "anti-placeholder guard failed: '{label}' produced 0 non-zero tiles"
        ));
    }
    let mut unique_bytes = std::collections::BTreeSet::new();
    for t in tiles {
        for &b in t {
            unique_bytes.insert(b);
        }
    }
    if unique_bytes.len() <= 2 {
        return Err(format!(
            "anti-placeholder guard failed: '{label}' has degenerate byte diversity ({})",
            unique_bytes.len()
        ));
    }
    Ok(())
}

fn write_palette_c(out: &mut String, name: &str, pal: &MdPalette) {
    out.push_str(&format!("static const u16 {name}[16] = {{\n    "));
    for (i, c) in pal.colors.iter().enumerate() {
        out.push_str(&format!("0x{c:04X}"));
        if i + 1 < 16 {
            out.push_str(", ");
        }
    }
    out.push_str("\n};\n\n");
}

fn write_tiles_c(out: &mut String, name: &str, tiles: &[[u8; 32]]) {
    out.push_str(&format!(
        "static const u32 {name}[{}][8] = {{\n",
        tiles.len()
    ));
    for t in tiles {
        out.push_str("    {");
        for w in 0..8 {
            let v = u32::from_be_bytes([t[w * 4], t[w * 4 + 1], t[w * 4 + 2], t[w * 4 + 3]]);
            out.push_str(&format!("0x{v:08X}"));
            if w + 1 < 8 {
                out.push(',');
            }
        }
        out.push_str("},\n");
    }
    out.push_str("};\n\n");
}

fn write_event_graphic_tiles_c(
    out: &mut String,
    graphics: &[Vec<Vec<[u8; 32]>>],
) -> Result<(), String> {
    out.push_str("#define MD08_EVENT_GRAPHIC_FRAME_COUNT 12\n");
    out.push_str("#define MD08_EVENT_GRAPHIC_TILES_PER_FRAME 12\n");
    // The outer table index is the dense asset_id stored in the MD04 page/asset tables.
    out.push_str(
        "static const u32 md08_event_graphic_tiles[MD04_EVENT_GRAPHIC_STORAGE_COUNT][12][12][8] = {\n",
    );
    if graphics.is_empty() {
        out.push_str("    { { { 0 } } },\n");
    } else {
        for (asset_index, frames) in graphics.iter().enumerate() {
            if frames.len() != 12 || frames.iter().any(|tiles| tiles.len() != 12) {
                return Err(format!(
                    "event graphic asset {asset_index} has invalid shape; expected 12 frames × 12 tiles"
                ));
            }
            out.push_str("    {\n");
            for frame in frames {
                out.push_str("        {\n");
                for tile in frame {
                    out.push_str("            {");
                    for word in 0..8 {
                        let value = u32::from_be_bytes([
                            tile[word * 4],
                            tile[word * 4 + 1],
                            tile[word * 4 + 2],
                            tile[word * 4 + 3],
                        ]);
                        out.push_str(&format!("0x{value:08X}"));
                        if word < 7 {
                            out.push(',');
                        }
                    }
                    out.push_str("},\n");
                }
                out.push_str("        },\n");
            }
            out.push_str("    },\n");
        }
    }
    out.push_str("};\n\n");
    Ok(())
}

fn write_event_tile_graphic_tiles_c(
    out: &mut String,
    tile_graphics: &[Vec<[u8; 32]>],
    palettes: &[u8],
) -> Result<(), String> {
    if tile_graphics.len() != palettes.len() {
        return Err(format!(
            "event tile graphic count {} disagrees with palette count {}",
            tile_graphics.len(),
            palettes.len()
        ));
    }
    out.push_str("#define MD08_EVENT_TILE_GRAPHIC_TILES_PER_FRAME 4\n");
    out.push_str(
        "static const u32 md08_event_tile_graphics[MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT][4][8] = {\n",
    );
    if tile_graphics.is_empty() {
        out.push_str("    { { 0 } },\n");
    } else {
        for (asset_index, tiles) in tile_graphics.iter().enumerate() {
            if tiles.len() != 4 {
                return Err(format!(
                    "event tile graphic asset {asset_index} has {} tiles; expected 4",
                    tiles.len()
                ));
            }
            out.push_str("    {\n");
            for tile in tiles {
                out.push_str("        {");
                for word in 0..8 {
                    let value = u32::from_be_bytes([
                        tile[word * 4],
                        tile[word * 4 + 1],
                        tile[word * 4 + 2],
                        tile[word * 4 + 3],
                    ]);
                    out.push_str(&format!("0x{value:08X}"));
                    if word < 7 {
                        out.push(',');
                    }
                }
                out.push_str("},\n");
            }
            out.push_str("    },\n");
        }
    }
    out.push_str("};\n\n");
    out.push_str(
        "static const u8 md08_event_tile_palettes[MD04_EVENT_TILE_GRAPHIC_STORAGE_COUNT] = {\n    ",
    );
    if palettes.is_empty() {
        out.push('0');
    } else {
        for (idx, pal) in palettes.iter().enumerate() {
            if idx > 0 {
                out.push_str(", ");
            }
            out.push_str(&pal.to_string());
        }
    }
    out.push_str("\n};\n\n");
    Ok(())
}

fn validate_event_graphic_asset_ids(asset_ids: impl IntoIterator<Item = u8>) -> Result<(), String> {
    for (table_index, asset_id) in asset_ids.into_iter().enumerate() {
        if usize::from(asset_id) != table_index {
            return Err(format!(
                "event graphic asset id {asset_id} does not match C table index {table_index}"
            ));
        }
    }
    Ok(())
}

type MapCAnimationCellBuild = (u16, u16, u8, u8, [u16; 4]);

fn write_map_c_animation_table_c(
    out: &mut String,
    cells: &[MapCAnimationCellBuild],
    block_mask: u8,
) {
    out.push_str(
        "typedef struct { u16 x; u16 y; u8 block; u8 source_variant; u16 attributes[4]; } Md08MapAnimCell;\n",
    );
    out.push_str(&format!(
        "#define MD08_MAP_ANIM_CELL_COUNT {}\n#define MD08_MAP_ANIM_BLOCK_MASK {}\n",
        cells.len(),
        block_mask
    ));
    out.push_str(&format!(
        "static const Md08MapAnimCell md08_map_anim_cells[{}] = {{\n",
        cells.len().max(1)
    ));
    if cells.is_empty() {
        out.push_str("    { 0, 0, 0, 0, { 0, 0, 0, 0 } },\n");
    } else {
        for (x, y, block, source_variant, attributes) in cells {
            let attrs = attributes
                .iter()
                .map(|word| format!("0x{word:04X}"))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "    {{ {x}, {y}, {block}, {source_variant}, {{ {attrs} }} }},\n"
            ));
        }
    }
    out.push_str("};\n\n");
}

fn write_u16_array_c(out: &mut String, name: &str, data: &[u16]) {
    out.push_str(&format!("static const u16 {name}[{}] = {{\n", data.len()));
    for (i, &v) in data.iter().enumerate() {
        if i % 16 == 0 {
            out.push_str("    ");
        }
        out.push_str(&format!("0x{v:04X}"));
        if i + 1 < data.len() {
            out.push(',');
        }
        if i % 16 == 15 || i + 1 == data.len() {
            out.push('\n');
        } else {
            out.push(' ');
        }
    }
    out.push_str("};\n\n");
}

fn write_battle_sprite_tables_c(
    out: &mut String,
    actor_assets: &[sgd_maker_md_assets::project_battle::ActorBattleAssets],
    enemy_assets: &[EncodedBattleSprite],
    enemy_chunks: &[EncodedBattleSpriteChunk],
    enemy_asset_for_enemy: &[usize],
) {
    out.push_str("typedef struct { u16 x_px; u16 y_px; u16 tile_offset; u8 width_tiles; u8 height_tiles; } Md08SpriteChunkSpec;\n");
    out.push_str("typedef struct { u16 width_px; u16 height_px; u16 first_chunk; u8 chunk_count; } Md08EnemyAssetSpec;\n\n");
    out.push_str(&format!(
        "#define MD08_BATTLE_ACTOR_COUNT {}\n",
        actor_assets.len()
    ));
    out.push_str(&format!(
        "#define MD08_ENEMY_ASSET_COUNT {}\n",
        enemy_assets.len()
    ));
    out.push_str(&format!(
        "#define MD08_ENEMY_SPRITE_CHUNK_COUNT {}\n",
        enemy_chunks.len()
    ));
    out.push_str("static const u16 md08_battle_actor_x[MD08_BATTLE_ACTOR_COUNT] = { ");
    for (index, actor) in actor_assets.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&actor.battle_x.to_string());
    }
    out.push_str(" };\nstatic const u16 md08_battle_actor_y[MD08_BATTLE_ACTOR_COUNT] = { ");
    for (index, actor) in actor_assets.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&actor.battle_y.to_string());
    }
    out.push_str(
        " };\nstatic const u16 md08_start_party_actor_spec_indices[MD08_BATTLE_ACTOR_COUNT] = { ",
    );
    for (index, actor) in actor_assets.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&actor.actor_spec_index.to_string());
    }
    out.push_str(" };\n\n");

    out.push_str("static const Md08EnemyAssetSpec md08_enemy_assets[MD08_ENEMY_ASSET_COUNT] = {\n");
    for asset in enemy_assets {
        out.push_str(&format!(
            "    {{ {}, {}, {}, {} }}, /* {} */\n",
            asset.width,
            asset.height,
            asset.first_chunk,
            asset.chunks.len(),
            asset.asset_name.replace("*/", "")
        ));
    }
    out.push_str("};\n\n");

    out.push_str("static const Md08SpriteChunkSpec md08_enemy_sprite_chunks[MD08_ENEMY_SPRITE_CHUNK_COUNT] = {\n");
    for chunk in enemy_chunks {
        out.push_str(&format!(
            "    {{ {}, {}, {}, {}, {} }},\n",
            chunk.x_px, chunk.y_px, chunk.tile_offset, chunk.width_tiles, chunk.height_tiles
        ));
    }
    out.push_str("};\n\n");

    out.push_str(&format!(
        "static const u8 md08_enemy_asset_for_enemy[{}] = {{ ",
        enemy_asset_for_enemy.len()
    ));
    for (index, asset_index) in enemy_asset_for_enemy.iter().enumerate() {
        if index != 0 {
            out.push_str(", ");
        }
        out.push_str(&asset_index.to_string());
    }
    out.push_str(" };\n\n");
}

fn main() -> Result<(), String> {
    let cfg = parse_cli()?;
    let project_dir = cfg.project_dir.clone().ok_or(
        "missing --project-dir (real RM2K3 project directory is required; placeholder fallback disabled)",
    )?;
    let resolver = ResourceResolver::new(&project_dir, cfg.rtp_dirs.clone());
    let map_audit = audit_project_maps_readonly(&project_dir)?;
    let ir_document = &map_audit.ir;
    let player_start = ir_document.source.player_start.as_ref().ok_or_else(|| {
        "project has no validated LMT player start; refusing to select a synthetic map".to_owned()
    })?;
    let (source_map, selected_start_x, selected_start_y) = resolve_map_selection(
        &map_audit.maps,
        player_start.map_id,
        player_start.x,
        player_start.y,
        cfg.map_id,
        cfg.start_x,
        cfg.start_y,
    )?;
    let source_ir_map = find_project_ir_map(&ir_document.maps, source_map.id)?;
    let demo_ir_map = IrMap {
        id: 1,
        name: "Village".to_owned(),
        parent_id: None,
        kind: IrMapKind::Map,
        width: Some(24),
        height: Some(18),
        chipset_id: None,
        scroll_type: None,
        lower_layer: Vec::new(),
        upper_layer: Vec::new(),
        events: vec![IrMapEvent {
            id: 1,
            name: "Elder".to_owned(),
            x: 5,
            y: 6,
            pages: vec![IrEventPage {
                id: 1,
                condition: IrPageCondition::default(),
                graphic: IrNpcGraphic {
                    character_name: "Actor1".to_owned(),
                    character_index: 4,
                    direction: 2,
                    pattern: 1,
                    translucent: false,
                },
                trigger: IrEventTrigger::ActionKey,
                layer: IrEventLayer::SameLevel,
                overlap_forbidden: true,
                move_route: None,
                commands: vec![
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Real RM2K3 graphics!".to_owned()],
                    },
                    IrEventCommand::ShowChoices {
                        options: vec!["Enter Battle".to_owned(), "Keep Exploring".to_owned()],
                        cancel_mode: IrChoiceCancelMode::Disallow,
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 0,
                        label: "Enter Battle".to_owned(),
                    },
                    IrEventCommand::ControlSwitch {
                        switch_id: 1,
                        op: IrSwitchOp::SetOn,
                    },
                    IrEventCommand::ControlVariable {
                        variable_id: 1,
                        op: IrVariableOp::Add,
                        operand: IrVariableOperand::Constant(1),
                    },
                    IrEventCommand::ChoiceOption {
                        option_index: 1,
                        label: "Keep Exploring".to_owned(),
                    },
                    IrEventCommand::ShowMessage {
                        lines: vec!["ELDER: Enjoy the village.".to_owned()],
                    },
                    IrEventCommand::ChoiceEnd,
                ],
            }],
        }],
    };
    let source_chipset = map_audit
        .chipsets
        .get(&source_map.chipset_id)
        .ok_or_else(|| {
            format!(
                "map {} references missing ChipSet {}",
                source_map.id, source_map.chipset_id
            )
        })?;
    let chipset =
        resolver.load_indexed_image(AssetCategory::ChipSet, &source_chipset.chipset_name)?;
    let raw_chipset_sheets = extract_chipset_sheets(&chipset)?;

    let event_source_map =
        select_event_map_for_asset_mode(source_ir_map, &demo_ir_map, cfg.require_real_assets);
    let mut opaque_event_upper_tiles = BTreeSet::new();
    for event in &event_source_map.events {
        for page in &event.pages {
            if page.graphic.character_name.is_empty()
                && page.graphic.character_index > 0
                && let Ok(tile_idx) = u8::try_from(page.graphic.character_index)
                && usize::from(tile_idx) < 144
            {
                let col = usize::from(tile_idx) % 6;
                let row = usize::from(tile_idx) / 6;
                let px0 = col * 16;
                let py0 = row * 16;
                let mut has_opaque = false;
                for dy in 0..16 {
                    let row_start = (py0 + dy) * raw_chipset_sheets.upper_sheet_width + px0;
                    if raw_chipset_sheets.upper_sheet_indices[row_start..row_start + 16]
                        .iter()
                        .any(|&idx| idx != 0)
                    {
                        has_opaque = true;
                        break;
                    }
                }
                if has_opaque {
                    opaque_event_upper_tiles.insert(tile_idx);
                }
            }
        }
    }
    let event_opcode_policy = if cfg.skip_unsupported_event_commands {
        UnsupportedOpcodePolicy::SkipWithDiagnostic
    } else {
        UnsupportedOpcodePolicy::Reject
    };
    let project_transfer_targets: Vec<(u32, u32, u32)> = ir_document
        .maps
        .iter()
        .map(|m| (m.id, m.width.unwrap_or(20), m.height.unwrap_or(15)))
        .collect();
    let compiled_events = compile_events_with_transfer_targets(
        &[event_source_map],
        event_opcode_policy,
        Some(&opaque_event_upper_tiles),
        &project_transfer_targets,
    )?;
    if compiled_events.events.len() > MAX_ACTIVE_NPCS {
        return Err(format!(
            "selected event map id={} has {} events; MD08 runtime supports at most {} active event slots",
            event_source_map.id,
            compiled_events.events.len(),
            MAX_ACTIVE_NPCS
        ));
    }
    let compiled_event_graphic_page_count = compiled_events
        .pages
        .iter()
        .filter(|page| page.has_graphic || page.tile_graphic_asset_id != NO_EVENT_GRAPHIC)
        .count();
    let compiled_event_graphic_event_count = event_source_map
        .events
        .iter()
        .filter(|event| {
            event.pages.iter().any(|page| {
                !page.graphic.character_name.is_empty()
                    || (page.graphic.character_index > 0
                        && u8::try_from(page.graphic.character_index)
                            .is_ok_and(|idx| opaque_event_upper_tiles.contains(&idx)))
            })
        })
        .count();
    // The runtime loads one map at a time, and graphic slots are reused per map.
    let event_sprite_vram_slot_count = compiled_events
        .events
        .iter()
        .filter_map(|event| {
            (event.sprite_vram_slot != NO_EVENT_GRAPHIC)
                .then_some(usize::from(event.sprite_vram_slot) + 1)
        })
        .max()
        .unwrap_or(0);
    let event_sprite_vram_tiles_reserved = event_sprite_vram_slot_count * 12;
    let event_sprite_vram_bytes_reserved = event_sprite_vram_tiles_reserved * 32;
    let event_graphic_sprite_dma_bytes_per_frame = event_sprite_vram_bytes_reserved;
    let project_battle = select_project_battle_data(ir_document, cfg.troop_id)?;
    let selected_actor = project_battle.actor_assets.first().ok_or_else(|| {
        "project battle database has no actor battler animation; real-asset mode refuses placeholders".to_owned()
    })?;
    if project_battle.actor_assets.len() > 4 {
        return Err(format!(
            "project has {} actor battlers; the MD08 party profile supports at most 4",
            project_battle.actor_assets.len()
        ));
    }
    let exploration_character =
        resolve_project_exploration_character(&ir_document.actors, selected_actor.actor_id)?;

    let extra_event_upper_tiles: Vec<u16> = opaque_event_upper_tiles
        .iter()
        .copied()
        .map(u16::from)
        .collect();
    // PAL2 carries character sprites and PAL3 the System/HUD in this runtime scene,
    // so the map request may use PAL0/PAL1. This is a scene constraint, not a category rule.
    let mut scene_palette_collection = collect_scene_palette_request_with_event_tiles(
        format!("map-{}", source_map.id),
        &chipset,
        source_map,
        &extra_event_upper_tiles,
        0b0011,
    )?;
    let scene_palette_plan = plan_scene_palettes(&scene_palette_collection.request);
    let charset =
        resolver.load_indexed_image(AssetCategory::CharSet, &exploration_character.charset_name)?;
    let event_charset_names = compiled_events
        .graphic_assets
        .iter()
        .map(|asset| asset.name.clone())
        .collect::<BTreeSet<_>>();
    let event_charset_images = event_charset_names
        .into_iter()
        .map(|name| {
            resolver
                .load_indexed_image(AssetCategory::CharSet, &name)
                .map(|image| (name, image))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let mut actor_pose_images = Vec::with_capacity(project_battle.actor_assets.len() * 4);
    for actor in &project_battle.actor_assets {
        for pose in [&actor.idle, &actor.attack, &actor.skill, &actor.victory] {
            actor_pose_images
                .push(resolver.load_indexed_image(AssetCategory::BattleCharSet, &pose.asset_name)?);
        }
    }
    let actor_pose_refs = actor_pose_images.iter().collect::<Vec<_>>();
    let legacy_bat_pal1 = quantize_shared_palette15(&actor_pose_refs).0;
    let enemy_asset_names = project_battle
        .enemy_asset_names
        .iter()
        .flatten()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    if enemy_asset_names.is_empty() {
        return Err(format!(
            "selected project troop {} has no visible enemy with a real battler asset",
            project_battle.selected_troop_id
        ));
    }
    let enemy_images = enemy_asset_names
        .iter()
        .map(|name| {
            resolver
                .load_indexed_image(AssetCategory::Monster, name)
                .map(|image| (name.clone(), image))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let battlechar = actor_pose_images[0].clone();
    let monster = enemy_images.values().next().cloned().ok_or_else(|| {
        "selected project troop has no decoded Monster asset; placeholder fallback is disabled"
            .to_owned()
    })?;
    let backdrop = resolver.load_indexed_image(AssetCategory::Backdrop, "Grassland")?;
    let system = resolver.load_indexed_image(AssetCategory::System, "System")?;
    let system2 = resolver.load_indexed_image(AssetCategory::System2, "System2A")?;
    let ui_strip_img = system_ui_palette_request_image(&system)?;
    let legacy_sys_pal = quantize_system_palette_with_text(&ui_strip_img).0;

    let leader_char_index = usize::from(exploration_character.character_index);
    let mut exploration_sprite_groups = vec![(&charset, leader_char_index)];
    let mut included_event_sprite_keys = BTreeSet::from([(
        exploration_character.charset_name.clone(),
        leader_char_index,
    )]);
    for asset in &compiled_events.graphic_assets {
        let character_index = usize::from(asset.character_index);
        if included_event_sprite_keys.insert((asset.name.clone(), character_index)) {
            let image = event_charset_images
                .get(&asset.name)
                .ok_or_else(|| format!("event CharSet '{}' was not resolved", asset.name))?;
            exploration_sprite_groups.push((image, character_index));
        }
    }
    let mut exploration_regions = Vec::new();
    for (sprite_sheet, char_index) in exploration_sprite_groups {
        let character_x = (char_index % 4) * 72;
        let character_y = (char_index / 4) * 128;
        for frame in 0..12usize {
            exploration_regions.push(ScenePaletteImageRegionV1 {
                image: sprite_sheet,
                region: PaletteTileRegionV1::SpriteFrame {
                    frame: (char_index * 12 + frame) as u16,
                },
                x: character_x + (frame % 3) * 24,
                y: character_y + (frame / 3) * 32,
                width: 24,
                height: 32,
                source_tile_index_base: 0,
                allowed_bank_mask: 0b0100,
                priority: 255,
            });
        }
    }
    exploration_regions.push(ScenePaletteImageRegionV1 {
        image: &ui_strip_img,
        region: PaletteTileRegionV1::ImageRegion,
        x: 0,
        y: 0,
        width: ui_strip_img.width,
        height: ui_strip_img.height,
        source_tile_index_base: 0,
        allowed_bank_mask: 0b1000,
        priority: 255,
    });
    exploration_regions.push(ScenePaletteImageRegionV1 {
        image: &system2,
        region: PaletteTileRegionV1::ImageRegion,
        x: 0,
        y: 0,
        width: system2.width,
        height: system2.height,
        source_tile_index_base: 0,
        allowed_bank_mask: 0b1000,
        priority: 200,
    });
    let exploration_assets = collect_scene_palette_image_regions(
        scene_palette_collection.request_v3.scene_id.clone(),
        &exploration_regions,
    )?;
    merge_scene_palette_requests(&mut scene_palette_collection.request_v3, exploration_assets)?;

    let battle_backdrop = DecodedAssetImage {
        width: MD08_BATTLE_BACKDROP_WIDTH,
        height: MD08_BATTLE_BACKDROP_HEIGHT,
        indices: adapt_battle_backdrop(&backdrop),
        ..backdrop.clone()
    };
    let mut battle_regions = vec![ScenePaletteImageRegionV1 {
        image: &battle_backdrop,
        region: PaletteTileRegionV1::ImageRegion,
        x: 0,
        y: 0,
        width: battle_backdrop.width,
        height: battle_backdrop.height,
        source_tile_index_base: 0,
        allowed_bank_mask: 0b0001,
        priority: 200,
    }];
    for (actor_index, actor) in project_battle.actor_assets.iter().enumerate() {
        let pose_rows = [
            actor.idle.row,
            actor.attack.row,
            actor.skill.row,
            actor.victory.row,
        ];
        for (pose_index, row) in pose_rows.into_iter().enumerate() {
            battle_regions.push(ScenePaletteImageRegionV1 {
                image: &actor_pose_images[actor_index * 4 + pose_index],
                region: PaletteTileRegionV1::SpriteFrame {
                    frame: (actor_index * 4 + pose_index) as u16,
                },
                x: 48,
                y: row * 48,
                width: 48,
                height: 48,
                source_tile_index_base: 0,
                allowed_bank_mask: 0b0010,
                priority: 255,
            });
        }
    }
    for image in enemy_images.values() {
        battle_regions.push(ScenePaletteImageRegionV1 {
            image,
            region: PaletteTileRegionV1::ImageRegion,
            x: 0,
            y: 0,
            width: image.width,
            height: image.height,
            source_tile_index_base: 0,
            allowed_bank_mask: 0b0100,
            priority: 220,
        });
    }
    battle_regions.push(ScenePaletteImageRegionV1 {
        image: &ui_strip_img,
        region: PaletteTileRegionV1::ImageRegion,
        x: 0,
        y: 0,
        width: ui_strip_img.width,
        height: ui_strip_img.height,
        source_tile_index_base: 0,
        allowed_bank_mask: 0b1000,
        priority: 255,
    });
    battle_regions.push(ScenePaletteImageRegionV1 {
        image: &system2,
        region: PaletteTileRegionV1::ImageRegion,
        x: 0,
        y: 0,
        width: system2.width,
        height: system2.height,
        source_tile_index_base: 0,
        allowed_bank_mask: 0b1000,
        priority: 200,
    });
    let battle_palette_request = collect_scene_palette_image_regions(
        format!("battle-troop-{}", project_battle.selected_troop_id),
        &battle_regions,
    )?;

    let mut provenance_sources = vec![&chipset, &charset, &backdrop, &system, &system2];
    for image in event_charset_images.values() {
        if !provenance_sources.iter().any(|source| {
            source.source_path == image.source_path && source.source_sha256 == image.source_sha256
        }) {
            provenance_sources.push(image);
        }
    }
    provenance_sources.extend(actor_pose_images.iter());
    provenance_sources.extend(enemy_images.values());
    let provenance = provenance_sources
        .into_iter()
        .map(|img| AssetSourceProvenance {
            category: img.category.folder_name().to_owned(),
            requested_name: img.name.clone(),
            origin: format!("{:?}", img.origin),
            source_path: img.source_path.display().to_string(),
            source_sha256: img.source_sha256.clone(),
            source_format: img
                .source_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_uppercase())
                .unwrap_or_else(|| "UNKNOWN".to_owned()),
            width: img.width,
            height: img.height,
            transparency_index: 0,
            palette_entries: img.palette_rgb.len(),
            used_palette_indices: img
                .indices
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
        })
        .collect::<Vec<_>>();

    // 1. Compile the LMT player-start map from its referenced real ChipSet.
    let (mut exp_pal0, quantized_chipset_indices) = quantize_to_md_palette15_local_contrast(
        &chipset.palette_rgb,
        &chipset.indices,
        chipset.width,
        chipset.height,
    )?;
    let baseline_exp_pal0 = exp_pal0.clone();
    let mut exp_pal1 = exp_pal0.clone();
    let scene_palette_selection_v3 = plan_scene_palettes_v3_candidates(
        &scene_palette_collection.request_v3,
        Some((&baseline_exp_pal0, 0)),
    )
    .map_err(|diagnostics| format!("scene palette v3 planning failed: {diagnostics:?}"))?;
    let mut scene_palette_plan_v3 = scene_palette_selection_v3.plan.clone();
    preserve_scene_palette_bank_baseline(
        &scene_palette_collection.request_v3,
        &mut scene_palette_plan_v3,
        3,
        &legacy_sys_pal,
    )?;
    let battle_scene_palette_selection_v3 =
        plan_scene_palettes_v3_candidates(&battle_palette_request, Some((&legacy_bat_pal1, 1)))
            .map_err(|diagnostics| {
                format!("battle scene palette v3 planning failed: {diagnostics:?}")
            })?;
    let mut battle_scene_palette_plan_v3 = battle_scene_palette_selection_v3.plan.clone();
    preserve_scene_palette_bank_baseline(
        &battle_palette_request,
        &mut battle_scene_palette_plan_v3,
        3,
        &legacy_sys_pal,
    )?;
    let applied_exploration_assets = if cfg.use_scene_palette_v2 {
        Some(apply_scene_palette_plan_to_image_regions_v3(
            &scene_palette_collection.request_v3,
            &scene_palette_plan_v3,
            &exploration_regions,
        )?)
    } else {
        None
    };
    let applied_battle_assets = if cfg.use_scene_palette_v2 {
        Some(apply_scene_palette_plan_to_image_regions_v3(
            &battle_palette_request,
            &battle_scene_palette_plan_v3,
            &battle_regions,
        )?)
    } else {
        None
    };
    if cfg.use_scene_palette_v2
        && scene_palette_plan_v3.palettes[3] != battle_scene_palette_plan_v3.palettes[3]
    {
        return Err(
            "exploration and battle scene plans disagree on shared System/System2 PAL3; runtime uses one System palette".to_owned(),
        );
    }
    let scene_palette_quantized_plan =
        adapt_scene_palette_plan_v3(&scene_palette_collection, &scene_palette_plan_v3)?;
    let quantized_chipset = DecodedAssetImage {
        indices: quantized_chipset_indices,
        ..chipset.clone()
    };
    let chipset_sheets = extract_chipset_sheets(&quantized_chipset)?;
    let mut compiled_maps = compile_maps(
        &[source_map],
        &map_audit.chipsets,
        &TilesetInput {
            lower_sheet_width: chipset_sheets.lower_sheet_width,
            lower_sheet_height: chipset_sheets.lower_sheet_height,
            lower_sheet_indices: &chipset_sheets.lower_sheet_indices,
            upper_sheet_width: chipset_sheets.upper_sheet_width,
            upper_sheet_height: chipset_sheets.upper_sheet_height,
            upper_sheet_indices: &chipset_sheets.upper_sheet_indices,
            autotile_blocks: &chipset_sheets.autotile_blocks,
            water_sheet_indices: &chipset_sheets.water_sheet_indices,
            palette_id: 0,
            palette_ids_by_tile: None,
        },
    )?;
    let applied_scene_palette = apply_scene_palette_plan(
        &chipset,
        &scene_palette_collection,
        &scene_palette_quantized_plan,
    )?;
    if let Some(cmp_dir) = &cfg.comparison_dir {
        write_png_rgb(
            &cmp_dir.join("chipset_global_bgr9_full.png"),
            chipset.width,
            chipset.height,
            &quantized_to_rgb(
                chipset.width,
                chipset.height,
                &baseline_exp_pal0,
                &quantized_chipset.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("chipset_4_tiles_scene_palette_v2.png"),
            chipset.width,
            chipset.height,
            &render_scene_palette_preview_rgb(
                &chipset,
                &scene_palette_collection,
                &applied_scene_palette,
                &quantized_chipset.indices,
                &baseline_exp_pal0,
            )?,
        )?;
    }
    let scene_palette_v2_sheets = extract_chipset_sheets(&applied_scene_palette.image)?;
    let scene_palette_v2_maps = compile_maps(
        &[source_map],
        &map_audit.chipsets,
        &TilesetInput {
            lower_sheet_width: scene_palette_v2_sheets.lower_sheet_width,
            lower_sheet_height: scene_palette_v2_sheets.lower_sheet_height,
            lower_sheet_indices: &scene_palette_v2_sheets.lower_sheet_indices,
            upper_sheet_width: scene_palette_v2_sheets.upper_sheet_width,
            upper_sheet_height: scene_palette_v2_sheets.upper_sheet_height,
            upper_sheet_indices: &scene_palette_v2_sheets.upper_sheet_indices,
            autotile_blocks: &scene_palette_v2_sheets.autotile_blocks,
            water_sheet_indices: &scene_palette_v2_sheets.water_sheet_indices,
            palette_id: 0,
            palette_ids_by_tile: Some(&applied_scene_palette.palette_ids_by_tile),
        },
    )?;
    let mut scene_palette_v2_cells_by_bank = [0usize; 4];
    for cell in scene_palette_v2_maps.maps[0]
        .bg_a_cells
        .iter()
        .chain(&scene_palette_v2_maps.maps[0].bg_b_cells)
    {
        scene_palette_v2_cells_by_bank[cell.palette_id as usize] += 1;
    }
    let scene_palette_v2_unique_tiles = scene_palette_v2_maps.unique_tiles.len();
    for assignment in &scene_palette_quantized_plan.tiles {
        let source = scene_palette_collection
            .source_by_tile_id
            .get(&assignment.tile_id)
            .ok_or_else(|| {
                format!(
                    "palette plan references unknown tile {}",
                    assignment.tile_id
                )
            })?;
        if matches!(source, PaletteTileSource::LowerStatic { tile_index } if tile_index / 4 >= 144)
            && assignment.bank != 0
        {
            return Err(format!(
                "C-animation tile {} must use PAL0 for the existing runtime overlay",
                assignment.tile_id
            ));
        }
    }
    if cfg.use_scene_palette_v2 {
        exp_pal0 = scene_palette_quantized_plan.palettes[0].clone();
        exp_pal1 = scene_palette_quantized_plan.palettes[1].clone();
        compiled_maps = scene_palette_v2_maps;
    }
    let map_tiles_raw: Vec<[u8; 32]> = compiled_maps
        .unique_tiles
        .iter()
        .map(|tile| tile.bytes)
        .collect();
    assert_non_trivial_tiles(
        &format!("ChipSet/{} map {}", chipset.name, source_map.id),
        &map_tiles_raw,
    )?;
    let compiled_start_map = &compiled_maps.maps[0];
    let map_c_animation_cells = source_map
        .lower_layer
        .iter()
        .enumerate()
        .filter_map(|(index, raw)| match decode_lower_tile(*raw) {
            Some(LowerTileKind::Animated { block, frame }) => {
                let x = index % source_map.width as usize;
                let y = index / source_map.width as usize;
                let px = x * 2;
                let py = y * 2;
                let row0 = py * compiled_start_map.physical_width as usize;
                let row1 = row0 + compiled_start_map.physical_width as usize;
                let attributes = [
                    compiled_start_map.bg_b_cells[row0 + px].to_vdp_word(),
                    compiled_start_map.bg_b_cells[row0 + px + 1].to_vdp_word(),
                    compiled_start_map.bg_b_cells[row1 + px].to_vdp_word(),
                    compiled_start_map.bg_b_cells[row1 + px + 1].to_vdp_word(),
                ];
                Some((x as u16, y as u16, block, frame, attributes))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let c_animation_block_mask = map_c_animation_cells
        .iter()
        .fold(0u8, |mask, (_, _, block, _, _)| mask | (1 << block));

    // 2. The party leader and every selected-map event CharSet share Explore PAL2.
    let mut exploration_charsets = vec![&charset];
    for image in event_charset_images.values() {
        if !exploration_charsets.iter().any(|source| {
            source.source_path == image.source_path && source.source_sha256 == image.source_sha256
        }) {
            exploration_charsets.push(image);
        }
    }
    let (mut exp_pal2, char_remapped_list) = quantize_shared_palette15(&exploration_charsets);
    let legacy_exp_pal2 = exp_pal2.clone();
    let mut charset_q = DecodedAssetImage {
        indices: char_remapped_list[0].clone(),
        ..charset.clone()
    };
    let mut event_charset_q_by_name = BTreeMap::<String, DecodedAssetImage>::new();
    for (name, image) in &event_charset_images {
        let source_index = exploration_charsets
            .iter()
            .position(|source| {
                source.source_path == image.source_path
                    && source.source_sha256 == image.source_sha256
            })
            .ok_or_else(|| format!("event CharSet '{}' is absent from PAL2 quantization", name))?;
        event_charset_q_by_name.insert(
            name.clone(),
            DecodedAssetImage {
                indices: char_remapped_list[source_index].clone(),
                ..image.clone()
            },
        );
    }
    if cfg.use_scene_palette_v2 {
        let applied = applied_exploration_assets
            .as_ref()
            .ok_or("scene palette v3 assets were not applied")?;
        exp_pal2 = scene_palette_plan_v3.palettes[2].clone();
        charset_q = applied.image_for(&charset)?.clone();
        for (name, image) in &event_charset_images {
            event_charset_q_by_name.insert(name.clone(), applied.image_for(image)?.clone());
        }
    }
    let hero_frames = extract_charset_frames_24x32(&charset_q, leader_char_index)?;
    let hero_frames_cm: Vec<Vec<[u8; 32]>> = hero_frames
        .iter()
        .map(|f| encode_sprite_rect_column_major(f, 24, 0, 0, 3, 4))
        .collect();
    assert_non_trivial_tiles(
        &format!(
            "CharSet/{}/actor-{}/slot-{}/party-leader",
            charset.name, exploration_character.actor_id, leader_char_index
        ),
        &hero_frames_cm[6],
    )?;
    validate_event_graphic_asset_ids(
        compiled_events
            .graphic_assets
            .iter()
            .map(|asset| asset.asset_id),
    )?;
    // Preserve compiler order; pages use each asset_id as the matching frame-array index.
    let event_graphic_frames = compiled_events
        .graphic_assets
        .iter()
        .map(|asset| {
            let image = event_charset_q_by_name.get(&asset.name).ok_or_else(|| {
                format!(
                    "event graphic '{}' has no quantized CharSet image",
                    asset.name
                )
            })?;
            encode_event_character_frames(
                image,
                usize::from(asset.character_index),
                asset.translucent,
            )
        })
        .collect::<Result<Vec<_>, String>>()?;
    let event_graphic_rom_bytes = event_graphic_frames
        .iter()
        .map(|frames| frames.iter().map(|tiles| tiles.len() * 32).sum::<usize>())
        .sum::<usize>();

    // 3. Project-selected actor pose sheets share Battle PAL1.
    let (mut bat_pal1, actor_pose_remapped) = quantize_shared_palette15(&actor_pose_refs);
    let mut actor_pose_quantized = actor_pose_images
        .iter()
        .zip(actor_pose_remapped)
        .map(|(image, indices)| DecodedAssetImage {
            indices,
            ..image.clone()
        })
        .collect::<Vec<_>>();
    if cfg.use_scene_palette_v2 {
        let applied = applied_battle_assets
            .as_ref()
            .ok_or("battle scene palette v3 assets were not applied")?;
        bat_pal1 = battle_scene_palette_plan_v3.palettes[1].clone();
        for (output, source) in actor_pose_quantized.iter_mut().zip(&actor_pose_images) {
            *output = applied.image_for(source)?.clone();
        }
    }
    let mut battle_poses_tiles = Vec::with_capacity(project_battle.actor_assets.len());
    for (actor_index, actor) in project_battle.actor_assets.iter().enumerate() {
        let pose_rows = [
            actor.idle.row,
            actor.attack.row,
            actor.skill.row,
            actor.victory.row,
        ];
        let mut actor_tiles = Vec::with_capacity(4);
        for (pose_index, row) in pose_rows.into_iter().enumerate() {
            let image = &actor_pose_quantized[actor_index * 4 + pose_index];
            let pose_px = extract_battlecharset_pose_48x48(image, row, 1)?;
            let tiles = encode_48x48_in_4_hw_sprites(&pose_px);
            assert_non_trivial_tiles(
                &format!("BattleCharSet/{}/pose-row-{row}", image.name),
                &tiles,
            )?;
            actor_tiles.push(tiles);
        }
        battle_poses_tiles.push(actor_tiles);
    }

    // 4. Every distinct Monster used by this project's selected troop is kept at
    // its source dimensions, padded only to an 8px tile boundary, then split into
    // hardware sprites no larger than 4x4 tiles.
    let enemy_image_refs = enemy_images.values().collect::<Vec<_>>();
    let (mut bat_pal2, mut enemy_remapped) = quantize_shared_palette15(&enemy_image_refs);
    let legacy_bat_pal2 = bat_pal2.clone();
    if cfg.use_scene_palette_v2 {
        let applied = applied_battle_assets
            .as_ref()
            .ok_or("battle scene palette v3 assets were not applied")?;
        bat_pal2 = battle_scene_palette_plan_v3.palettes[2].clone();
        for ((_, source), output) in enemy_images.iter().zip(&mut enemy_remapped) {
            *output = applied.image_for(source)?.indices.clone();
        }
    }
    let mut enemy_sprite_tiles = Vec::new();
    let mut enemy_sprite_chunks = Vec::new();
    let mut enemy_sprite_assets = Vec::new();
    let mut enemy_asset_index_by_name = BTreeMap::new();
    for ((asset_name, image), remapped) in enemy_images.iter().zip(enemy_remapped) {
        let mut encoded = encode_battle_sprite(
            image,
            &remapped,
            &mut enemy_sprite_tiles,
            &mut enemy_sprite_chunks,
        )?;
        encoded.asset_name.clone_from(asset_name);
        enemy_asset_index_by_name.insert(asset_name.clone(), enemy_sprite_assets.len());
        enemy_sprite_assets.push(encoded);
    }

    // 5. Backdrop (Grassland 320x240 -> faithful 320x160 viewport) -> Battle PAL0 + deduplicated tiles
    let (mut bat_pal0, mut bg_remapped) =
        quantize_to_md_palette15(&backdrop.palette_rgb, &backdrop.indices);
    let legacy_bat_pal0 = bat_pal0.clone();
    if cfg.use_scene_palette_v2 {
        let applied = applied_battle_assets
            .as_ref()
            .ok_or("battle scene palette v3 assets were not applied")?;
        bat_pal0 = battle_scene_palette_plan_v3.palettes[0].clone();
        bg_remapped = applied.image_for(&battle_backdrop)?.indices.clone();
    }
    let bg_320x160 = if cfg.use_scene_palette_v2 {
        bg_remapped
    } else {
        let bg_q = DecodedAssetImage {
            indices: bg_remapped,
            ..backdrop.clone()
        };
        adapt_battle_backdrop(&bg_q)
    };
    let mut bg_raw_tiles = vec![(Tile8x8 { bytes: [0u8; 32] }, 0u8)];
    let mut bg_raw_indices =
        Vec::with_capacity(MD08_BATTLE_BACKDROP_MAP_WIDTH * MD08_BATTLE_BACKDROP_MAP_HEIGHT);
    for ty in 0..MD08_BATTLE_BACKDROP_MAP_HEIGHT {
        for tx in 0..MD08_BATTLE_BACKDROP_MAP_WIDTH {
            let bytes = tile_from_indices(&bg_320x160, MD08_BATTLE_BACKDROP_WIDTH, tx * 8, ty * 8);
            bg_raw_indices.push(bg_raw_tiles.len());
            bg_raw_tiles.push((Tile8x8 { bytes }, 0u8));
        }
    }
    let bg_dedup = deduplicate_tiles_with_flips(&bg_raw_tiles);
    let bg_tiles_raw: Vec<[u8; 32]> = bg_dedup.unique_tiles.iter().map(|t| t.bytes).collect();
    assert_non_trivial_tiles("Backdrop/Grassland", &bg_tiles_raw)?;
    let bg_map_u16: Vec<u16> = bg_raw_indices
        .iter()
        .map(|&raw_id| {
            let m = &bg_dedup.tile_refs[raw_id];
            let mut attr = m.tile_index & 0x07FF;
            if m.h_flip {
                attr |= 1 << 11;
            }
            if m.v_flip {
                attr |= 1 << 12;
            }
            attr
        })
        .collect();

    // 6. System (System.png 160x80) -> PAL3 + window bg gradient + frame + cursor + gauge bars
    let ui_count = ui_strip_img.height / 8;
    let ui_strip_indices = ui_strip_img.indices.clone();
    let (mut sys_pal, mut ui_strip_q) = quantize_system_palette_with_text(&ui_strip_img);

    let mut system2_q = remap_to_md_palette(&system2, &sys_pal);
    if cfg.use_scene_palette_v2 {
        let applied = applied_exploration_assets
            .as_ref()
            .ok_or("scene palette v3 assets were not applied")?;
        sys_pal = scene_palette_plan_v3.palettes[3].clone();
        ui_strip_q = applied.image_for(&ui_strip_img)?.indices.clone();
        system2_q = applied.image_for(&system2)?.indices.clone();
    }
    let mut system2_tiles = Vec::with_capacity((system2.width / 8) * (system2.height / 8));
    for ty in 0..system2.height / 8 {
        for tx in 0..system2.width / 8 {
            system2_tiles.push(tile_from_indices(&system2_q, system2.width, tx * 8, ty * 8));
        }
    }
    assert_non_trivial_tiles("System2/System2A", &system2_tiles)?;
    let ui_tiles: Vec<[u8; 32]> = (0..ui_count)
        .map(|i| tile_from_indices(&ui_strip_q, 8, 0, i * 8))
        .collect();
    assert_non_trivial_tiles("System/UI", &ui_tiles)?;

    // Optional: emit stages 1..4 PNGs for 5-stage visual proof board (MD08.00-A.04)
    if let Some(cmp_dir) = &cfg.comparison_dir {
        fs::create_dir_all(cmp_dir).map_err(|e| format!("mkdir {}: {e}", cmp_dir.display()))?;
        // 1. ChipSet (96x64 crop of Lower sheet)
        write_png_rgb(
            &cmp_dir.join("chipset_1_orig.png"),
            chipset.width,
            chipset.height,
            &indexed_to_rgb(
                chipset.width,
                chipset.height,
                &chipset.palette_rgb,
                &chipset.indices,
            ),
        )?;
        let source_sheets = extract_chipset_sheets(&chipset)?;
        write_png_rgb(
            &cmp_dir.join("chipset_2_ext.png"),
            96,
            64,
            &indexed_to_rgb(
                96,
                64,
                &chipset.palette_rgb,
                &source_sheets.lower_sheet_indices[..96 * 64],
            ),
        )?;
        let quantized_sheets = extract_chipset_sheets(&quantized_chipset)?;
        write_png_rgb(
            &cmp_dir.join("chipset_3_bgr9.png"),
            96,
            64,
            &quantized_to_rgb(
                96,
                64,
                &exp_pal0,
                &quantized_sheets.lower_sheet_indices[..96 * 64],
            ),
        )?;
        let mut rebuilt_c = Vec::new();
        for ty in 0..8 {
            for tx in 0..12 {
                rebuilt_c.push(tile_from_indices(
                    &quantized_sheets.lower_sheet_indices,
                    96,
                    tx * 8,
                    ty * 8,
                ));
            }
        }
        write_png_rgb(
            &cmp_dir.join("chipset_4_tiles.png"),
            96,
            64,
            &decode_4bpp_tiles_grid_to_rgb(&rebuilt_c, 12, 8, &exp_pal0, false),
        )?;

        // 2. Selected party leader CharSet frame (24x32).
        let hero_orig = extract_charset_frames_24x32(&charset, leader_char_index)?;
        write_png_rgb(
            &cmp_dir.join("charset_1_orig.png"),
            charset.width,
            charset.height,
            &indexed_to_rgb(
                charset.width,
                charset.height,
                &charset.palette_rgb,
                &charset.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("charset_2_ext.png"),
            24,
            32,
            &indexed_to_rgb(24, 32, &charset.palette_rgb, &hero_orig[7]),
        )?;
        write_png_rgb(
            &cmp_dir.join("charset_3_bgr9.png"),
            24,
            32,
            &quantized_to_rgb(24, 32, &exp_pal2, &hero_frames[7]),
        )?;
        write_png_rgb(
            &cmp_dir.join("charset_4_tiles.png"),
            24,
            32,
            &decode_4bpp_tiles_grid_to_rgb(&hero_frames_cm[7], 3, 4, &exp_pal2, true),
        )?;

        // 3. Project-selected actor idle BattleCharSet pose (48x48)
        let bchar_orig_pose =
            extract_battlecharset_pose_48x48(&battlechar, selected_actor.idle.row, 1)?;
        let bchar_q_pose =
            extract_battlecharset_pose_48x48(&actor_pose_quantized[0], selected_actor.idle.row, 1)?;
        write_png_rgb(
            &cmp_dir.join("battlechar_1_orig.png"),
            battlechar.width,
            battlechar.height,
            &indexed_to_rgb(
                battlechar.width,
                battlechar.height,
                &battlechar.palette_rgb,
                &battlechar.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("battlechar_2_ext.png"),
            48,
            48,
            &indexed_to_rgb(48, 48, &battlechar.palette_rgb, &bchar_orig_pose),
        )?;
        write_png_rgb(
            &cmp_dir.join("battlechar_3_bgr9.png"),
            48,
            48,
            &quantized_to_rgb(48, 48, &bat_pal1, &bchar_q_pose),
        )?;
        let bchar_cm = encode_sprite_rect_column_major(&bchar_q_pose, 48, 0, 0, 6, 6);
        write_png_rgb(
            &cmp_dir.join("battlechar_4_tiles.png"),
            48,
            48,
            &decode_4bpp_tiles_grid_to_rgb(&bchar_cm, 6, 6, &bat_pal1, true),
        )?;

        // 4. First real Monster used by the selected troop; pad only to 8px tiles.
        let mon_pad_w = monster.width.div_ceil(8) * 8;
        let mon_pad_h = monster.height.div_ceil(8) * 8;
        let mon_orig_pad = pad_center_image(&monster, mon_pad_w, mon_pad_h);
        let mon_remapped = remap_to_md_palette(&monster, &bat_pal2);
        let mon_quantized = DecodedAssetImage {
            indices: mon_remapped,
            ..monster.clone()
        };
        let mon_quantized_pad = pad_center_image(&mon_quantized, mon_pad_w, mon_pad_h);
        write_png_rgb(
            &cmp_dir.join("monster_1_orig.png"),
            monster.width,
            monster.height,
            &indexed_to_rgb(
                monster.width,
                monster.height,
                &monster.palette_rgb,
                &monster.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("monster_2_ext.png"),
            mon_pad_w,
            mon_pad_h,
            &indexed_to_rgb(mon_pad_w, mon_pad_h, &monster.palette_rgb, &mon_orig_pad),
        )?;
        write_png_rgb(
            &cmp_dir.join("monster_3_bgr9.png"),
            mon_pad_w,
            mon_pad_h,
            &quantized_to_rgb(mon_pad_w, mon_pad_h, &bat_pal2, &mon_quantized_pad),
        )?;
        let mon_cm = encode_sprite_rect_column_major(
            &mon_quantized_pad,
            mon_pad_w,
            0,
            0,
            mon_pad_w / 8,
            mon_pad_h / 8,
        );
        write_png_rgb(
            &cmp_dir.join("monster_4_tiles.png"),
            mon_pad_w,
            mon_pad_h,
            &decode_4bpp_tiles_grid_to_rgb(&mon_cm, mon_pad_w / 8, mon_pad_h / 8, &bat_pal2, true),
        )?;

        // 5. Backdrop Grassland (320x160)
        let bg_orig_320x160 = adapt_battle_backdrop(&backdrop);
        write_png_rgb(
            &cmp_dir.join("backdrop_1_orig.png"),
            backdrop.width,
            backdrop.height,
            &indexed_to_rgb(
                backdrop.width,
                backdrop.height,
                &backdrop.palette_rgb,
                &backdrop.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("backdrop_2_ext.png"),
            MD08_BATTLE_BACKDROP_WIDTH,
            MD08_BATTLE_BACKDROP_HEIGHT,
            &indexed_to_rgb(
                MD08_BATTLE_BACKDROP_WIDTH,
                MD08_BATTLE_BACKDROP_HEIGHT,
                &backdrop.palette_rgb,
                &bg_orig_320x160,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("backdrop_3_bgr9.png"),
            MD08_BATTLE_BACKDROP_WIDTH,
            MD08_BATTLE_BACKDROP_HEIGHT,
            &quantized_to_rgb(
                MD08_BATTLE_BACKDROP_WIDTH,
                MD08_BATTLE_BACKDROP_HEIGHT,
                &bat_pal0,
                &bg_320x160,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("backdrop_4_tiles.png"),
            MD08_BATTLE_BACKDROP_WIDTH,
            MD08_BATTLE_BACKDROP_HEIGHT,
            &decode_4bpp_tiles_grid_to_rgb(
                &bg_raw_tiles[1..]
                    .iter()
                    .map(|t| t.0.bytes)
                    .collect::<Vec<_>>(),
                MD08_BATTLE_BACKDROP_MAP_WIDTH,
                MD08_BATTLE_BACKDROP_MAP_HEIGHT,
                &bat_pal0,
                false,
            ),
        )?;

        // 6. System UI strip (17 tiles 8x8: bg rows, frame, cursor, gauges)
        let strip_w = 8 * ui_count;
        // lay tiles horizontally for readability
        let mut orig_h = vec![0u8; strip_w * 8];
        let mut q_h = vec![0u8; strip_w * 8];
        for t in 0..ui_count {
            for y in 0..8 {
                for x in 0..8 {
                    orig_h[y * strip_w + t * 8 + x] = ui_strip_indices[t * 64 + y * 8 + x];
                    q_h[y * strip_w + t * 8 + x] = ui_strip_q[t * 64 + y * 8 + x];
                }
            }
        }
        write_png_rgb(
            &cmp_dir.join("system_1_orig.png"),
            system.width,
            system.height,
            &indexed_to_rgb(
                system.width,
                system.height,
                &system.palette_rgb,
                &system.indices,
            ),
        )?;
        write_png_rgb(
            &cmp_dir.join("system_2_ext.png"),
            strip_w,
            8,
            &indexed_to_rgb(strip_w, 8, &system.palette_rgb, &orig_h),
        )?;
        write_png_rgb(
            &cmp_dir.join("system_3_bgr9.png"),
            strip_w,
            8,
            &quantized_to_rgb(strip_w, 8, &sys_pal, &q_h),
        )?;
        write_png_rgb(
            &cmp_dir.join("system_4_tiles.png"),
            strip_w,
            8,
            &decode_4bpp_tiles_grid_to_rgb(&ui_tiles, ui_count, 1, &sys_pal, false),
        )?;

        // System2: extract its 16x16 right-arrow cursor, quantize it to PAL3,
        // and reconstruct its exact 2x2 8x8 tile grid for the runtime.
        write_png_rgb(
            &cmp_dir.join("system2_1_orig.png"),
            system2.width,
            system2.height,
            &indexed_to_rgb(
                system2.width,
                system2.height,
                &system2.palette_rgb,
                &system2.indices,
            ),
        )?;
        let mut arrow_indices = Vec::with_capacity(16 * 16);
        for y in 0..16 {
            arrow_indices
                .extend_from_slice(&system2.indices[y * system2.width..y * system2.width + 16]);
        }
        let arrow = DecodedAssetImage {
            width: 16,
            height: 16,
            indices: arrow_indices,
            ..system2.clone()
        };
        write_png_rgb(
            &cmp_dir.join("system2_2_ext.png"),
            16,
            16,
            &indexed_to_rgb(16, 16, &arrow.palette_rgb, &arrow.indices),
        )?;
        let arrow_q = if cfg.use_scene_palette_v2 {
            (0..16usize)
                .flat_map(|y| {
                    system2_q[y * system2.width..y * system2.width + 16]
                        .iter()
                        .copied()
                })
                .collect()
        } else {
            remap_to_md_palette(&arrow, &sys_pal)
        };
        write_png_rgb(
            &cmp_dir.join("system2_3_bgr9.png"),
            16,
            16,
            &quantized_to_rgb(16, 16, &sys_pal, &arrow_q),
        )?;
        let mut arrow_tiles = Vec::with_capacity(4);
        for ty in 0..2 {
            for tx in 0..2 {
                arrow_tiles.push(tile_from_indices(&arrow_q, 16, tx * 8, ty * 8));
            }
        }
        write_png_rgb(
            &cmp_dir.join("system2_4_tiles.png"),
            16,
            16,
            &decode_4bpp_tiles_grid_to_rgb(&arrow_tiles, 2, 2, &sys_pal, true),
        )?;
    }

    // Evaluate the initial exploration sprite layout plus worst-case event-frame uploads.
    let map_width_px = source_map.width as i32 * 16;
    let map_height_px = source_map.height as i32 * 16;
    let camera_x = (selected_start_x as i32 * 16 + 8 - 160).clamp(0, (map_width_px - 320).max(0));
    let camera_y = (selected_start_y as i32 * 16 + 8 - 112).clamp(0, (map_height_px - 224).max(0));
    let mut explore_sprites = vec![SpriteRectSpec {
        x: selected_start_x as i32 * 16 - camera_x - 4,
        y: selected_start_y as i32 * 16 - camera_y - 16,
        width_px: 24,
        height_px: 32,
    }];
    for event in &compiled_events.events {
        if event.sprite_vram_slot == NO_EVENT_GRAPHIC {
            continue;
        }
        let x = event.x as i32 * 16 - camera_x - 4;
        let y = event.y as i32 * 16 - camera_y - 16;
        if !(-24..320).contains(&x) || !(-32..224).contains(&y) {
            continue;
        }
        explore_sprites.push(SpriteRectSpec {
            x,
            y,
            width_px: 24,
            height_px: 32,
        });
    }
    let explore_budget = evaluate_scene_budget(
        "exploration",
        map_tiles_raw.len() + 12,
        12 + event_sprite_vram_tiles_reserved + ui_tiles.len() + system2_tiles.len(),
        128,
        12 * 32
            + event_sprite_vram_bytes_reserved
            + 640
            + c_animation_block_mask.count_ones() as usize * 4 * 32,
        &explore_sprites,
    )?;
    let battle_upload_tile_groups = [
        bg_dedup.unique_tiles.len(),
        project_battle.actor_assets.len() * 36,
        enemy_sprite_tiles.len(),
        ui_tiles.len(),
        system2_tiles.len(),
    ];
    let battle_scene_upload_frames = battle_upload_tile_groups
        .iter()
        .map(|tiles| tiles.div_ceil(MD08_ASSET_DMA_TILES_PER_FRAME))
        .sum::<usize>();
    let battle_scene_upload_bytes = battle_upload_tile_groups.iter().sum::<usize>() * 32;
    let battle_upload_dma_bytes = battle_upload_tile_groups
        .iter()
        .map(|tiles| (*tiles).min(MD08_ASSET_DMA_TILES_PER_FRAME) * 32)
        .max()
        .unwrap_or(0);
    let battle_entity_rectangles = project_battle_entity_rectangles(
        &project_battle,
        &enemy_sprite_assets,
        &enemy_asset_index_by_name,
    )?;
    let battle_budget = evaluate_project_battle_budget(
        &battle_entity_rectangles,
        bg_dedup.unique_tiles.len(),
        project_battle.actor_assets.len() * 36
            + enemy_sprite_tiles.len()
            + ui_tiles.len()
            + system2_tiles.len(),
        128,
        (36 * 32 + 640).max(battle_upload_dma_bytes),
    )?;

    validate_portals(&compiled_maps, &[])?;

    let mut battle_doc = project_battle.document.clone();
    let unsupported_skill_ids = battle_doc
        .skills
        .iter()
        .filter(|skill| skill.kind.unwrap_or(0) != 0)
        .map(|skill| skill.id)
        .collect::<Vec<_>>();
    let unsupported_skill_set = unsupported_skill_ids
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    battle_doc
        .skills
        .retain(|skill| !unsupported_skill_set.contains(&skill.id));
    for actor in &mut battle_doc.actors {
        actor
            .learned_skills
            .retain(|skill| !unsupported_skill_set.contains(&skill.skill_id));
    }
    let compiled_battle =
        compile_battle_database(&battle_doc, UnsupportedBattlePolicy::DiagnosticOnly)?;
    let unsupported_troop_event_ids = compiled_battle
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.scope == "troop_event_pages")
        .map(|diagnostic| diagnostic.target_id)
        .collect::<Vec<_>>();
    let enemy_asset_for_enemy = compiled_battle
        .enemies
        .iter()
        .map(|compiled_enemy| {
            let enemy = battle_doc
                .enemies
                .iter()
                .find(|enemy| enemy.id == compiled_enemy.enemy_id)
                .ok_or_else(|| {
                    format!(
                        "compiled enemy id={} is missing from the imported project database",
                        compiled_enemy.enemy_id
                    )
                })?;
            let asset_name = enemy
                .battler_name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .ok_or_else(|| {
                    format!(
                        "enemy id={} ({}) has no real Monster asset reference",
                        enemy.id, enemy.name
                    )
                })?;
            enemy_asset_index_by_name
                .get(asset_name)
                .copied()
                .ok_or_else(|| {
                    format!(
                        "enemy id={} asset '{}' was not decoded from the selected troop",
                        enemy.id, asset_name
                    )
                })
        })
        .collect::<Result<Vec<_>, String>>()?;

    // Emit C header
    let mut out = String::new();
    out.push_str("#ifndef MD06_ASSETS_H\n#define MD06_ASSETS_H\n\n#include <genesis.h>\n\n");
    let dummy_spr = [[0u8; 32]; 4];
    out.push_str(&emit_sgdk_maps_header(
        &compiled_maps,
        &exp_pal0,
        &exp_pal2,
        &dummy_spr,
        &[],
    ));
    out.push_str(&emit_sgdk_events_header(&compiled_events));
    out.push_str(&emit_sgdk_battle_header(&compiled_battle));
    write_battle_sprite_tables_c(
        &mut out,
        &project_battle.actor_assets,
        &enemy_sprite_assets,
        &enemy_sprite_chunks,
        &enemy_asset_for_enemy,
    );
    for p in &provenance {
        out.push_str(&format!(
            "/* ASSET {}: {} ({}) sha256={} */\n",
            p.category, p.requested_name, p.origin, p.source_sha256
        ));
    }
    out.push('\n');

    write_palette_c(&mut out, "md08_explore_pal0", &exp_pal0);
    write_palette_c(&mut out, "md08_explore_pal1", &exp_pal1);
    write_palette_c(&mut out, "md08_explore_pal2", &exp_pal2);
    write_palette_c(&mut out, "md08_battle_pal0", &bat_pal0);
    write_palette_c(&mut out, "md08_battle_pal1", &bat_pal1);
    write_palette_c(&mut out, "md08_battle_pal2", &bat_pal2);
    write_palette_c(&mut out, "md08_system_palette", &sys_pal);

    out.push_str(&format!(
        "#define MD08_MAP_TILE_COUNT {}\n",
        map_tiles_raw.len()
    ));
    out.push_str(&format!(
        "#define MD08_START_LOGICAL_X {}\n#define MD08_START_LOGICAL_Y {}\n",
        selected_start_x, selected_start_y
    ));
    out.push_str(&format!(
        "#define MD08_EVENT_SPRITE_SLOT_COUNT {}\n#define MD08_EVENT_SPRITE_STORAGE_SLOT_COUNT {}\n#define MD08_EVENT_SPRITE_VRAM_TILES {}\n",
        event_sprite_vram_slot_count,
        event_sprite_vram_slot_count.max(1),
        event_sprite_vram_tiles_reserved
    ));
    write_tiles_c(&mut out, "md08_map_tiles_data", &map_tiles_raw);

    write_map_c_animation_table_c(&mut out, &map_c_animation_cells, c_animation_block_mask);
    write_tiles_c(
        &mut out,
        "md08_c_animation_tiles",
        if cfg.use_scene_palette_v2 {
            &scene_palette_v2_sheets.c_animation_tiles
        } else {
            &chipset_sheets.c_animation_tiles
        },
    );

    out.push_str("static const u32 md08_hero_anim_tiles[12][12][8] = {\n");
    for f in &hero_frames_cm {
        out.push_str("    {\n");
        for t in f {
            out.push_str("        {");
            for w in 0..8 {
                let v = u32::from_be_bytes([t[w * 4], t[w * 4 + 1], t[w * 4 + 2], t[w * 4 + 3]]);
                out.push_str(&format!("0x{v:08X}"));
                if w + 1 < 8 {
                    out.push(',');
                }
            }
            out.push_str("},\n");
        }
        out.push_str("    },\n");
    }
    out.push_str("};\n\n");
    write_event_graphic_tiles_c(&mut out, &event_graphic_frames)?;

    let active_upper_sheet = if cfg.use_scene_palette_v2 {
        &scene_palette_v2_sheets
    } else {
        &chipset_sheets
    };
    let mut event_tile_graphics = Vec::with_capacity(compiled_events.tile_graphic_assets.len());
    let mut event_tile_palettes = Vec::with_capacity(compiled_events.tile_graphic_assets.len());
    let candidate_tile_pals: [(&MdPalette, u8); 2] = [(&exp_pal0, 0), (&exp_pal1, 1)];
    for asset in &compiled_events.tile_graphic_assets {
        let col = usize::from(asset.upper_tile_index) % 6;
        let row = usize::from(asset.upper_tile_index) / 6;
        let px0 = col * 16;
        let py0 = row * 16;
        let mut pixels = vec![0u8; 16 * 16];
        let bank = if cfg.use_scene_palette_v2 {
            // A 2x2 VDP hardware sprite uses a single palette bank across all 4 quadrants.
            // Score PAL0 vs PAL1 in OKLab over all opaque pixels of the source 16x16 tile,
            // then remap all 4 quadrants coherently against the winning palette.
            let mut best_bank = 0u8;
            let mut best_err = u64::MAX;
            let mut best_pixels = vec![0u8; 16 * 16];
            for &(pal, bank_id) in &candidate_tile_pals {
                let mut err_sum = 0u64;
                let mut remapped = vec![0u8; 16 * 16];
                for dy in 0..16 {
                    let row_start = (py0 + dy) * raw_chipset_sheets.upper_sheet_width + px0;
                    for dx in 0..16 {
                        let raw_idx = raw_chipset_sheets.upper_sheet_indices[row_start + dx];
                        if raw_idx == 0 {
                            continue;
                        }
                        let [r, g, b] = chipset
                            .palette_rgb
                            .get(usize::from(raw_idx))
                            .copied()
                            .ok_or_else(|| {
                                format!(
                                    "event tile {} references missing ChipSet palette index {}",
                                    asset.upper_tile_index, raw_idx
                                )
                            })?;
                        let src_bgr9 = rgb_to_md_bgr9(r, g, b);
                        let (best_idx, best_d) = pal
                            .colors
                            .iter()
                            .enumerate()
                            .skip(1)
                            .take(pal.used_colors.saturating_sub(1))
                            .map(|(i, &c)| {
                                let d = (sgd_maker_md_gfx::oklab_distance_sq(src_bgr9, c)
                                    * 1_000_000.0)
                                    .round() as u64;
                                (i as u8, d)
                            })
                            .min_by_key(|&(i, d)| (d, i))
                            .ok_or_else(|| {
                                format!(
                                    "event tile {} cannot remap against empty palette bank {}",
                                    asset.upper_tile_index, bank_id
                                )
                            })?;
                        err_sum = err_sum.saturating_add(best_d);
                        let mut out_idx = best_idx;
                        if asset.translucent && (dx + dy) % 2 == 0 {
                            out_idx = 0;
                        }
                        remapped[dy * 16 + dx] = out_idx;
                    }
                }
                if err_sum < best_err {
                    best_err = err_sum;
                    best_bank = bank_id;
                    best_pixels = remapped;
                }
            }
            pixels = best_pixels;
            best_bank
        } else {
            for dy in 0..16 {
                let row_start = (py0 + dy) * active_upper_sheet.upper_sheet_width + px0;
                for dx in 0..16 {
                    let mut px = active_upper_sheet.upper_sheet_indices[row_start + dx];
                    if asset.translucent && px != 0 && (dx + dy) % 2 == 0 {
                        px = 0;
                    }
                    pixels[dy * 16 + dx] = px;
                }
            }
            0
        };
        let tiles = encode_sprite_rect_column_major(&pixels, 16, 0, 0, 2, 2);
        event_tile_graphics.push(tiles);
        event_tile_palettes.push(bank);
    }
    write_event_tile_graphic_tiles_c(&mut out, &event_tile_graphics, &event_tile_palettes)?;

    out.push_str(
        "static const u32 md08_battle_hero_poses[MD08_BATTLE_ACTOR_COUNT][4][36][8] = {\n",
    );
    for actor_poses in &battle_poses_tiles {
        out.push_str("    {\n");
        for pose_tiles in actor_poses {
            out.push_str("        {\n");
            for t in pose_tiles {
                out.push_str("            {");
                for w in 0..8 {
                    let v =
                        u32::from_be_bytes([t[w * 4], t[w * 4 + 1], t[w * 4 + 2], t[w * 4 + 3]]);
                    out.push_str(&format!("0x{v:08X}"));
                    if w + 1 < 8 {
                        out.push(',');
                    }
                }
                out.push_str("},\n");
            }
            out.push_str("        },\n");
        }
        out.push_str("    },\n");
    }
    out.push_str("};\n\n");

    out.push_str(&format!(
        "#define MD08_ENEMY_TILE_COUNT {}\n",
        enemy_sprite_tiles.len()
    ));
    write_tiles_c(&mut out, "md08_enemy_tiles", &enemy_sprite_tiles);

    out.push_str(&format!(
        "#define MD08_BG_TILE_COUNT {}\n",
        bg_tiles_raw.len()
    ));
    out.push_str(&format!(
        "#define MD08_BG_MAP_WIDTH {}\n#define MD08_BG_MAP_HEIGHT {}\n",
        MD08_BATTLE_BACKDROP_MAP_WIDTH, MD08_BATTLE_BACKDROP_MAP_HEIGHT
    ));
    write_tiles_c(&mut out, "md08_bg_tiles", &bg_tiles_raw);
    write_u16_array_c(&mut out, "md08_bg_map", &bg_map_u16);

    out.push_str(&format!("#define MD08_UI_TILE_COUNT {}\n", ui_tiles.len()));
    write_tiles_c(&mut out, "md08_ui_tiles", &ui_tiles);
    out.push_str(&format!(
        "#define MD08_SYSTEM2_TILE_COUNT {}\n",
        system2_tiles.len()
    ));
    write_tiles_c(&mut out, "md08_system2_tiles", &system2_tiles);

    out.push_str("#endif\n");

    if let Some(parent) = cfg.assets_h.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(&cfg.assets_h, out).map_err(|e| format!("write {}: {e}", cfg.assets_h.display()))?;

    let scene_palette_global_baseline_weighted_distance = scene_palette_distance(
        &scene_palette_collection.quantization_request,
        &baseline_exp_pal0,
    );
    let scene_palette_v2_distance_delta = i64::try_from(
        i128::from(scene_palette_global_baseline_weighted_distance)
            - i128::from(scene_palette_quantized_plan.total_weighted_distance),
    )
    .unwrap_or({
        if scene_palette_global_baseline_weighted_distance
            >= scene_palette_quantized_plan.total_weighted_distance
        {
            i64::MAX
        } else {
            i64::MIN
        }
    });
    let scene_palette_v2_distance_reduction_ppm =
        if scene_palette_global_baseline_weighted_distance == 0 {
            0
        } else {
            (i128::from(scene_palette_v2_distance_delta) * 1_000_000
                / i128::from(scene_palette_global_baseline_weighted_distance))
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
        };
    let requests_by_id = scene_palette_collection
        .quantization_request
        .tiles
        .iter()
        .map(|tile| (tile.tile_id, tile))
        .collect::<BTreeMap<_, _>>();
    let mut scene_palette_v2_groups = BTreeMap::<String, ScenePaletteGroupMetric>::new();
    for assignment in &scene_palette_quantized_plan.tiles {
        let request_tile = requests_by_id.get(&assignment.tile_id).ok_or_else(|| {
            format!(
                "scene palette plan references missing request tile {}",
                assignment.tile_id
            )
        })?;
        let source = scene_palette_collection
            .source_by_tile_id
            .get(&assignment.tile_id)
            .copied()
            .ok_or_else(|| {
                format!(
                    "scene palette plan lacks source identity for tile {}",
                    assignment.tile_id
                )
            })?;
        let group = scene_palette_v2_groups
            .entry(scene_palette_source_group(source))
            .or_default();
        group.tiles += 1;
        group.lossy_tiles += usize::from(assignment.weighted_distance > 0);
        group.distinct_source_colors_mapped += assignment
            .source_colors
            .saturating_sub(assignment.output_colors);
        group.baseline_weighted_distance += tile_palette_distance(request_tile, &baseline_exp_pal0);
        group.quantized_weighted_distance += assignment.weighted_distance;
    }
    let mut exploration_baseline_palettes = BTreeMap::new();
    for asset in &scene_palette_collection.request_v3.assets {
        let palette = match asset.category {
            PaletteAssetCategoryV1::ChipSet => &baseline_exp_pal0,
            PaletteAssetCategoryV1::CharSet => &legacy_exp_pal2,
            PaletteAssetCategoryV1::System | PaletteAssetCategoryV1::System2 => &legacy_sys_pal,
            _ => {
                return Err(format!(
                    "no PAL.01 exploration baseline for {:?}",
                    asset.category
                ));
            }
        };
        exploration_baseline_palettes.insert(asset.clone(), palette.clone());
    }
    let mut battle_baseline_palettes = BTreeMap::new();
    for asset in &battle_palette_request.assets {
        let palette = match asset.category {
            PaletteAssetCategoryV1::BattleCharSet => &legacy_bat_pal1,
            PaletteAssetCategoryV1::Monster => &legacy_bat_pal2,
            PaletteAssetCategoryV1::Backdrop => &legacy_bat_pal0,
            PaletteAssetCategoryV1::System | PaletteAssetCategoryV1::System2 => &legacy_sys_pal,
            _ => {
                return Err(format!(
                    "no PAL.01 battle baseline for {:?}",
                    asset.category
                ));
            }
        };
        battle_baseline_palettes.insert(asset.clone(), palette.clone());
    }
    let event_graphic_assets = compiled_events
        .graphic_assets
        .iter()
        .map(|asset| {
            let image = event_charset_images.get(&asset.name).ok_or_else(|| {
                format!(
                    "event graphic '{}' has no source image for the build report",
                    asset.name
                )
            })?;
            let frames = event_graphic_frames
                .get(usize::from(asset.asset_id))
                .ok_or_else(|| {
                    format!(
                        "event graphic asset {} has no encoded frames",
                        asset.asset_id
                    )
                })?;
            Ok(EventGraphicAssetBuildReport {
                asset_id: asset.asset_id,
                name: asset.name.clone(),
                character_index: asset.character_index,
                translucent: asset.translucent,
                source_sha256: image.source_sha256.clone(),
                frame_count: frames.len(),
                tiles_per_frame: frames.first().map_or(0, Vec::len),
                rom_bytes: frames.iter().map(|tiles| tiles.len() * 32).sum(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let map_tile_trace = build_map_tile_trace(MapTileTraceInput {
        project_id: &ir_document.source.project_id,
        project_revision: &ir_document.source.project_revision,
        source: source_map,
        compiled: compiled_start_map,
        chipset_id: source_map.chipset_id,
        chipset_name: &source_chipset.chipset_name,
        chipset_hash: &chipset.source_sha256,
        original_chipset: &chipset,
        compiled_tiles: &map_tiles_raw,
        c_animation_tiles: if cfg.use_scene_palette_v2 {
            &scene_palette_v2_sheets.c_animation_tiles
        } else {
            &chipset_sheets.c_animation_tiles
        },
        tile_user_index: MD08_TILE_USER_INDEX,
    })?;

    let report = Md08AssetBuildReport {
        project_id: ir_document.source.project_id.clone(),
        project_revision: ir_document.source.project_revision.clone(),
        real_assets_required: cfg.require_real_assets,
        event_source_map_id: event_source_map.id,
        event_source_map_name: event_source_map.name.clone(),
        event_skip_unsupported_commands: cfg.skip_unsupported_event_commands,
        compiled_event_count: compiled_events.events.len(),
        compiled_event_page_count: compiled_events.pages.len(),
        compiled_event_graphic_page_count,
        compiled_event_graphic_event_count,
        compiled_event_graphic_asset_count: compiled_events.graphic_assets.len(),
        event_graphic_assets,
        event_sprite_vram_slot_count,
        event_sprite_vram_tiles_reserved,
        event_sprite_vram_bytes_reserved,
        event_graphic_rom_bytes,
        event_graphic_sprite_dma_bytes_per_frame,
        unsupported_event_command_count: compiled_events.diagnostics.len(),
        event_diagnostics: compiled_events.diagnostics.clone(),
        selected_map_id: source_map.id,
        selected_map_name: source_map.name.clone(),
        selected_map_start_x: selected_start_x,
        selected_map_start_y: selected_start_y,
        selected_map_width: source_map.width,
        selected_map_height: source_map.height,
        selected_map_chipset_id: source_chipset.id,
        selected_map_chipset_name: source_chipset.chipset_name.clone(),
        map_tile_trace,
        selected_exploration_actor_id: exploration_character.actor_id,
        selected_exploration_charset: exploration_character.charset_name.clone(),
        selected_exploration_character_index: exploration_character.character_index,
        map_tile_count: map_tiles_raw.len(),
        map_autotile_usage: map_autotile_usage(&source_map.lower_layer, source_map.width),
        map_upper_priority_tiles: compiled_start_map.high_priority_upper_tiles,
        map_upper_priority_quadrants: compiled_start_map
            .bg_a_cells
            .iter()
            .filter(|cell| cell.high_priority)
            .count(),
        map_upper_layer_usage: map_upper_layer_usage(
            source_map,
            compiled_start_map.physical_width,
            &compiled_start_map.bg_a_cells,
        ),
        map_transparent_upper_cells: compiled_start_map.transparent_upper_cells,
        map_water_animation_cells: compiled_start_map.water_animation_cells.len(),
        scene_palette_schema: scene_palette_plan.schema.clone(),
        scene_palette_allowed_banks: 0b0011,
        scene_palette_requested_tiles: scene_palette_collection.request.tiles.len(),
        scene_palette_assigned_tiles: scene_palette_plan.tiles.len(),
        scene_palette_bank_tile_counts: std::array::from_fn(|bank| {
            scene_palette_plan
                .tiles
                .iter()
                .filter(|tile| tile.bank as usize == bank)
                .count()
        }),
        scene_palette_diagnostics: scene_palette_plan.diagnostics,
        scene_palette_v2_assigned_tiles: scene_palette_quantized_plan.tiles.len(),
        scene_palette_v2_bank_tile_counts: std::array::from_fn(|bank| {
            scene_palette_quantized_plan
                .tiles
                .iter()
                .filter(|tile| tile.bank as usize == bank)
                .count()
        }),
        scene_palette_v2_lossy_tiles: scene_palette_quantized_plan
            .tiles
            .iter()
            .filter(|tile| tile.weighted_distance > 0)
            .count(),
        scene_palette_v2_source_colors_lost: scene_palette_quantized_plan
            .tiles
            .iter()
            .map(|tile| tile.source_colors.saturating_sub(tile.output_colors))
            .sum(),
        scene_palette_v2_total_weighted_distance: scene_palette_quantized_plan
            .total_weighted_distance,
        scene_palette_global_baseline_weighted_distance,
        scene_palette_v2_distance_delta,
        scene_palette_v2_distance_reduction_ppm,
        scene_palette_v2_groups,
        scene_palette_v2_map_compiled: true,
        scene_palette_v2_unique_tiles,
        scene_palette_v2_cells_by_bank,
        scene_palette_output_mode: if cfg.use_scene_palette_v2 {
            "scene_palette_v3_full_scene_assets".to_owned()
        } else {
            "pal01_global_baseline".to_owned()
        },
        scene_palette_v3_request_schema: scene_palette_collection.request_v3.schema.clone(),
        scene_palette_v3_asset_provenance: scene_palette_collection.request_v3.assets.clone(),
        scene_palette_v3_asset_metrics: scene_palette_v3_group_metrics(
            &scene_palette_collection.request_v3,
            &scene_palette_plan_v3,
            &exploration_baseline_palettes,
        )?,
        scene_palette_v3_tile_identity_count: scene_palette_collection.request_v3.tiles.len(),
        scene_palette_v3_planned_tiles: scene_palette_plan_v3.tiles.len(),
        scene_palette_v3_bank_tile_counts: std::array::from_fn(|bank| {
            scene_palette_plan_v3
                .tiles
                .iter()
                .filter(|tile| tile.bank as usize == bank)
                .count()
        }),
        scene_palette_v3_total_weighted_distance: scene_palette_plan_v3.total_weighted_distance,
        scene_palette_v3_diagnostics: scene_palette_plan_v3.diagnostics.clone(),
        scene_palette_v3_applied_asset_count: if cfg.use_scene_palette_v2 {
            scene_palette_collection.request_v3.assets.len()
        } else {
            0
        },
        scene_palette_v3_applied_tile_count: if cfg.use_scene_palette_v2 {
            scene_palette_plan_v3.tiles.len()
        } else {
            0
        },
        scene_palette_v3_applied_bank_tile_counts: if cfg.use_scene_palette_v2 {
            std::array::from_fn(|bank| {
                scene_palette_plan_v3
                    .tiles
                    .iter()
                    .filter(|tile| tile.bank as usize == bank)
                    .count()
            })
        } else {
            [0; 4]
        },
        scene_palette_v3_selected_strategy: scene_palette_selection_v3.selected_strategy,
        scene_palette_v3_continuity: evaluate_group_continuity(&scene_palette_plan_v3),
        scene_palette_v3_shared_colors_unique: scene_palette_selection_v3
            .registry
            .unique_bgr9_count,
        scene_palette_v3_shared_colors_recycled_pairs: scene_palette_selection_v3
            .registry
            .recycled_equivalent_pairs,
        scene_palette_v3_shared_colors_minority: scene_palette_selection_v3
            .registry
            .minority_detail_colors,
        scene_palette_v3_candidates: scene_palette_selection_v3.candidates,
        battle_scene_palette_schema: battle_palette_request.schema.clone(),
        battle_scene_palette_assets: battle_palette_request.assets.clone(),
        battle_scene_palette_asset_metrics: scene_palette_v3_group_metrics(
            &battle_palette_request,
            &battle_scene_palette_plan_v3,
            &battle_baseline_palettes,
        )?,
        battle_scene_palette_tile_count: battle_palette_request.tiles.len(),
        battle_scene_palette_planned_tiles: battle_scene_palette_plan_v3.tiles.len(),
        battle_scene_palette_bank_tile_counts: std::array::from_fn(|bank| {
            battle_scene_palette_plan_v3
                .tiles
                .iter()
                .filter(|tile| tile.bank as usize == bank)
                .count()
        }),
        battle_scene_palette_total_weighted_distance: battle_scene_palette_plan_v3
            .total_weighted_distance,
        battle_scene_palette_diagnostics: battle_scene_palette_plan_v3.diagnostics.clone(),
        battle_scene_palette_applied_asset_count: if cfg.use_scene_palette_v2 {
            battle_palette_request.assets.len()
        } else {
            0
        },
        battle_scene_palette_applied_tile_count: if cfg.use_scene_palette_v2 {
            battle_scene_palette_plan_v3.tiles.len()
        } else {
            0
        },
        battle_scene_palette_applied_bank_tile_counts: if cfg.use_scene_palette_v2 {
            std::array::from_fn(|bank| {
                battle_scene_palette_plan_v3
                    .tiles
                    .iter()
                    .filter(|tile| tile.bank as usize == bank)
                    .count()
            })
        } else {
            [0; 4]
        },
        map_storage_budget: evaluate_map_budget(
            &compiled_maps,
            12 + event_sprite_vram_tiles_reserved + compiled_events.tile_graphic_assets.len() * 4,
        ),
        selected_troop_id: project_battle.selected_troop_id,
        selected_troop_members: project_battle
            .document
            .troops
            .first()
            .map_or(0, |troop| troop.members.len()),
        enemy_asset_count: enemy_sprite_assets.len(),
        battle_sprite_tile_count: enemy_sprite_tiles.len(),
        battle_scene_upload_frames,
        battle_scene_upload_bytes,
        unsupported_skill_ids,
        unsupported_troop_event_ids,
        provenance,
        explore_budget,
        battle_budget,
    };
    if let Some(parent) = cfg.report_json.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(&report).map_err(|e| format!("json: {e}"))?;
    fs::write(&cfg.report_json, json)
        .map_err(|e| format!("write {}: {e}", cfg.report_json.display()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        EncodedBattleSprite, EncodedBattleSpriteChunk, MD08_BATTLE_BACKDROP_HEIGHT,
        MD08_BATTLE_BACKDROP_MAP_HEIGHT, MD08_BATTLE_BACKDROP_MAP_WIDTH,
        MD08_BATTLE_BACKDROP_WIDTH, MapSource, VdpCell, adapt_battle_backdrop,
        assert_non_trivial_tiles, bgr9_to_rgb8, evaluate_project_battle_budget,
        layout_enemy_rectangles, layout_party_rectangles, map_autotile_usage,
        map_upper_layer_usage, preserve_scene_palette_bank_baseline, resolve_map_selection,
        rgb_to_md_bgr9, scene_palette_v3_group_metrics, validate_event_graphic_asset_ids,
        write_battle_sprite_tables_c,
    };
    use sgd_maker_md_assets::project_battle::{ActorBattleAssets, BattlePoseAsset};
    use sgd_maker_md_assets::{AssetCategory, AssetOrigin, DecodedAssetImage, SpriteRectSpec};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    #[test]
    fn scene_palette_v3_metrics_report_loss_and_unique_remaps_per_asset() {
        use sgd_maker_md_gfx::{
            MdPalette, PaletteAssetCategoryV1, PaletteAssetIdentityV1, PaletteAssetOriginV1,
            PaletteAssignmentPlanV3, PaletteConstraintsV1, PaletteTileIdentityV1,
            PaletteTileRegionV1, PlannedTilePaletteV3, SCENE_PALETTE_PLAN_V3_SCHEMA,
            SCENE_PALETTE_REQUEST_V3_SCHEMA, ScenePaletteRequestV3, TilePaletteRequestV3,
        };

        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::CharSet,
            logical_name: "metric-probe".to_owned(),
            source_sha256: "probe-sha256".to_owned(),
            origin: PaletteAssetOriginV1::Project,
        };
        let tile = |source_tile_index| PaletteTileIdentityV1 {
            asset: asset.clone(),
            region: PaletteTileRegionV1::ImageRegion,
            source_tile_index,
        };
        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "metric-probe".to_owned(),
            assets: vec![asset.clone()],
            tiles: vec![
                TilePaletteRequestV3 {
                    identity: tile(0),
                    color_histogram: vec![(0x002, 64)],
                    constraints: PaletteConstraintsV1 {
                        allowed_bank_mask: 0b0100,
                        transparent_index: None,
                        priority: 1,
                    },
                },
                TilePaletteRequestV3 {
                    identity: tile(1),
                    color_histogram: vec![(0x002, 64)],
                    constraints: PaletteConstraintsV1 {
                        allowed_bank_mask: 0b0100,
                        transparent_index: Some(0),
                        priority: 1,
                    },
                },
            ],
        };
        let mut palettes = (0..4)
            .map(|_| MdPalette {
                colors: [0; 16],
                used_colors: 1,
            })
            .collect::<Vec<_>>();
        palettes[2].colors[1] = 0x004;
        palettes[2].used_colors = 2;
        let plan = PaletteAssignmentPlanV3 {
            schema: SCENE_PALETTE_PLAN_V3_SCHEMA.to_owned(),
            scene_id: "metric-probe".to_owned(),
            palettes,
            tiles: vec![
                PlannedTilePaletteV3 {
                    identity: tile(0),
                    bank: 2,
                    color_indices: vec![(0x002, 1)],
                    transparent_index: None,
                    weighted_distance: 10,
                },
                PlannedTilePaletteV3 {
                    identity: tile(1),
                    bank: 2,
                    color_indices: vec![(0x002, 1)],
                    transparent_index: Some(0),
                    weighted_distance: 20,
                },
            ],
            diagnostics: vec![],
            iterations: 1,
            total_weighted_distance: 30,
        };

        let baseline = MdPalette {
            colors: {
                let mut colors = [0; 16];
                colors[1] = 0x002;
                colors
            },
            used_colors: 2,
        };
        let baselines = BTreeMap::from([(asset.clone(), baseline)]);
        let metrics = scene_palette_v3_group_metrics(&request, &plan, &baselines)
            .expect("metrics bind assignments to request identities");
        assert_eq!(metrics.len(), 1);
        assert_eq!(metrics[0].asset, asset);
        assert_eq!(metrics[0].tiles, 2);
        assert_eq!(metrics[0].lossy_tiles, 2);
        assert_eq!(metrics[0].source_color_occurrences, 128);
        assert_eq!(metrics[0].distinct_source_colors, 1);
        assert_eq!(metrics[0].distinct_source_colors_remapped, 1);
        assert_eq!(metrics[0].total_weighted_distance, 30);
        assert_eq!(metrics[0].baseline_weighted_distance, 0);
        assert_eq!(metrics[0].distance_delta, 30);
    }

    #[test]
    fn scene_palette_v3_shared_ui_bank_can_be_rebased_without_regression() {
        use sgd_maker_md_gfx::{
            MdPalette, PaletteAssetCategoryV1, PaletteAssetIdentityV1, PaletteAssetOriginV1,
            PaletteAssignmentPlanV3, PaletteConstraintsV1, PaletteTileIdentityV1,
            PaletteTileRegionV1, PlannedTilePaletteV3, SCENE_PALETTE_PLAN_V3_SCHEMA,
            SCENE_PALETTE_REQUEST_V3_SCHEMA, ScenePaletteRequestV3, TilePaletteRequestV3,
        };

        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::System,
            logical_name: "ui-baseline".to_owned(),
            source_sha256: "ui-sha256".to_owned(),
            origin: PaletteAssetOriginV1::Project,
        };
        let identity = PaletteTileIdentityV1 {
            asset: asset.clone(),
            region: PaletteTileRegionV1::ImageRegion,
            source_tile_index: 0,
        };
        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "ui-baseline".to_owned(),
            assets: vec![asset],
            tiles: vec![TilePaletteRequestV3 {
                identity: identity.clone(),
                color_histogram: vec![(0x002, 64)],
                constraints: PaletteConstraintsV1 {
                    allowed_bank_mask: 0b1000,
                    transparent_index: None,
                    priority: 255,
                },
            }],
        };
        let mut palettes = (0..4)
            .map(|_| MdPalette {
                colors: [0; 16],
                used_colors: 1,
            })
            .collect::<Vec<_>>();
        palettes[3].colors[1] = 0x004;
        palettes[3].used_colors = 2;
        let mut plan = PaletteAssignmentPlanV3 {
            schema: SCENE_PALETTE_PLAN_V3_SCHEMA.to_owned(),
            scene_id: "ui-baseline".to_owned(),
            palettes,
            tiles: vec![PlannedTilePaletteV3 {
                identity,
                bank: 3,
                color_indices: vec![(0x002, 1)],
                transparent_index: None,
                weighted_distance: 255,
            }],
            diagnostics: vec![],
            iterations: 1,
            total_weighted_distance: 255,
        };
        let mut baseline = MdPalette {
            colors: [0; 16],
            used_colors: 2,
        };
        baseline.colors[1] = 0x002;

        preserve_scene_palette_bank_baseline(&request, &mut plan, 3, &baseline)
            .expect("shared UI bank uses the runtime baseline");

        assert_eq!(plan.palettes[3], baseline);
        assert_eq!(plan.tiles[0].color_indices, vec![(0x002, 1)]);
        assert_eq!(plan.tiles[0].weighted_distance, 0);
        assert_eq!(plan.total_weighted_distance, 0);
    }

    #[test]
    fn md08_bgr9_cram_codes_reconstruct_exactly_for_all_512_colors() {
        for red in 0..8u8 {
            for green in 0..8u8 {
                for blue in 0..8u8 {
                    let packed =
                        (u16::from(blue) << 9) | (u16::from(green) << 5) | (u16::from(red) << 1);
                    let reconstructed = bgr9_to_rgb8(packed);
                    assert_eq!(
                        rgb_to_md_bgr9(reconstructed[0], reconstructed[1], reconstructed[2]),
                        packed,
                        "CRAM color 0x{packed:03X}"
                    );
                }
            }
        }
    }

    #[test]
    fn map_autotile_usage_counts_each_real_block_and_pattern_deterministically() {
        let usage = map_autotile_usage(&[4000 + 6, 4000 + 6, 4000 + 50 + 44, 5000, 2000], 3);
        assert_eq!(
            usage,
            vec![
                super::MapAutotileUsage {
                    block: 0,
                    pattern: 6,
                    quadrants: [26, 5, 32, 11],
                    cells: 2,
                    map_cells: vec![[0, 0], [1, 0]],
                },
                super::MapAutotileUsage {
                    block: 1,
                    pattern: 44,
                    quadrants: [36, 41, 42, 47],
                    cells: 1,
                    map_cells: vec![[2, 0]],
                },
            ]
        );
    }

    #[test]
    fn map_upper_layer_usage_records_source_coords_and_four_vdp_quadrants() {
        let source = MapSource {
            id: 2,
            name: "controlled layers".to_owned(),
            width: 2,
            height: 1,
            chipset_id: 3,
            scroll_type: 0,
            lower_layer: vec![5000, 5000],
            upper_layer: vec![10002, 10000],
        };
        let mut bg_a = vec![VdpCell::EMPTY; 8];
        for (index, tile_index) in [(0, 11), (1, 12), (4, 13), (5, 14)] {
            bg_a[index] = VdpCell {
                tile_index,
                palette_id: 2,
                h_flip: index == 1,
                v_flip: index == 4,
                high_priority: true,
            };
        }

        let usage = map_upper_layer_usage(&source, 4, &bg_a);
        assert_eq!(usage.len(), 1, "empty source tile is omitted");
        assert_eq!(
            (usage[0].x, usage[0].y, usage[0].source_tile_id),
            (0, 0, 10002)
        );
        assert_eq!(
            usage[0].compiled_quadrants.map(|cell| cell.tile_index),
            [11, 12, 13, 14]
        );
        assert!(
            usage[0]
                .compiled_quadrants
                .iter()
                .all(|cell| cell.high_priority)
        );
        assert!(usage[0].compiled_quadrants[1].h_flip);
        assert!(usage[0].compiled_quadrants[2].v_flip);
    }

    #[test]
    fn map_selection_defaults_to_lmt_and_requires_valid_override_coordinates() {
        let make_map = |id, name: &str| MapSource {
            id,
            name: name.to_owned(),
            width: 20,
            height: 15,
            chipset_id: 1,
            scroll_type: 0,
            lower_layer: vec![5000; 20 * 15],
            upper_layer: vec![10000; 20 * 15],
        };
        let maps = BTreeMap::from([
            (2, make_map(2, "Brian's House")),
            (3, make_map(3, "World Map")),
        ]);

        let (map, x, y) = resolve_map_selection(&maps, 2, 10, 6, None, None, None).unwrap();
        assert_eq!((map.id, x, y), (2, 10, 6));

        let (map, x, y) =
            resolve_map_selection(&maps, 2, 10, 6, Some(3), Some(9), Some(6)).unwrap();
        assert_eq!((map.id, x, y), (3, 9, 6));

        assert!(
            resolve_map_selection(&maps, 2, 10, 6, Some(3), None, None)
                .unwrap_err()
                .contains("--start-x and --start-y are required")
        );
        assert!(
            resolve_map_selection(&maps, 2, 10, 6, Some(3), Some(20), Some(6))
                .unwrap_err()
                .contains("outside map 3")
        );
        assert!(
            resolve_map_selection(&maps, 2, 10, 6, None, Some(9), None)
                .unwrap_err()
                .contains("provided together")
        );
    }

    #[test]
    fn md08_backdrop_is_adapted_to_320x160_and_twenty_tile_rows() {
        let mut indices = Vec::with_capacity(320 * 240);
        for y in 0..240 {
            indices.extend(std::iter::repeat_n(y as u8, 320));
        }
        let backdrop = DecodedAssetImage {
            category: AssetCategory::Backdrop,
            name: "Grassland".to_owned(),
            width: 320,
            height: 240,
            palette_rgb: vec![[0, 0, 0]; 256],
            indices,
            origin: AssetOrigin::RtpRoot(0),
            source_path: PathBuf::from("Grassland.png"),
            source_sha256: "0".repeat(64),
        };

        let pixels = adapt_battle_backdrop(&backdrop);
        assert_eq!(
            (MD08_BATTLE_BACKDROP_WIDTH, MD08_BATTLE_BACKDROP_HEIGHT),
            (320, 160)
        );
        assert_eq!(
            (
                MD08_BATTLE_BACKDROP_MAP_WIDTH,
                MD08_BATTLE_BACKDROP_MAP_HEIGHT
            ),
            (40, 20)
        );
        assert_eq!(pixels.len(), 320 * 160);
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[159 * 320], 238);
    }

    #[test]
    fn md08_anti_placeholder_guard_rejects_blank_and_geometric_byte_runs() {
        let blank = [[0u8; 32]; 12];
        let blank_error = assert_non_trivial_tiles("synthetic blank", &blank).unwrap_err();
        assert!(blank_error.contains("0 non-zero tiles"));

        let mut repeated = [[0u8; 32]; 12];
        for tile in &mut repeated {
            tile.fill(0x11);
        }
        let repeated_error = assert_non_trivial_tiles("synthetic bands", &repeated).unwrap_err();
        assert!(repeated_error.contains("degenerate byte diversity"));
    }

    #[test]
    fn md08_anti_placeholder_guard_accepts_palette_rich_asset_tiles() {
        let mut tiles = [[0u8; 32]; 12];
        for (tile_idx, tile) in tiles.iter_mut().enumerate() {
            for (byte_idx, byte) in tile.iter_mut().enumerate() {
                *byte = ((tile_idx * 17 + byte_idx * 11) & 0xFF) as u8;
            }
        }
        assert_non_trivial_tiles("real asset sample", &tiles).unwrap();
    }

    #[test]
    fn md08_battle_budget_uses_project_dimensions_and_target_cursor() {
        let party = layout_party_rectangles(&[SpriteRectSpec {
            x: 264,
            y: 96,
            width_px: 48,
            height_px: 48,
        }])
        .unwrap();
        let enemies = layout_enemy_rectangles(&[
            SpriteRectSpec {
                x: 132,
                y: 108,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 44,
                y: 120,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 68,
                y: 80,
                width_px: 88,
                height_px: 88,
            },
        ])
        .unwrap();
        assert_eq!(
            enemies
                .iter()
                .map(|rect| (rect.x, rect.y))
                .collect::<Vec<_>>(),
            [(96, 72), (8, 72), (24, 36)]
        );
        let mut entities = party;
        entities.extend(enemies);

        let budget = evaluate_project_battle_budget(&entities, 771, 375, 128, 7040).unwrap();
        assert_eq!(budget.max_sprites_active, 35);
        assert_eq!(budget.max_sprites_on_scanline, 11);
        assert_eq!(budget.max_sprite_px_on_scanline, 280);
        assert!(budget.scanline_fits);
    }

    #[test]
    fn md08_battle_budget_covers_dynamic_one_three_and_four_member_formations() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let enemy = |x, y, width_px, height_px| SpriteRectSpec {
            x,
            y,
            width_px,
            height_px,
        };
        let evaluate =
            |scenario: &str, party_anchors: &[SpriteRectSpec], enemy_anchors: &[SpriteRectSpec]| {
                let mut entities = layout_party_rectangles(party_anchors).unwrap();
                entities.extend(layout_enemy_rectangles(enemy_anchors).unwrap());
                evaluate_project_battle_budget(&entities, 771, 375, 128, 7040)
                    .unwrap_or_else(|error| panic!("{scenario}: {error}"))
            };

        let one_vs_one = evaluate("1v1", &[actor(264, 96)], &[enemy(52, 80, 88, 88)]);
        assert_eq!(
            (
                one_vs_one.max_sprites_on_scanline,
                one_vs_one.max_sprite_px_on_scanline
            ),
            (5, 136)
        );

        let three_vs_two = evaluate(
            "3v2",
            &[actor(192, 80), actor(240, 80), actor(288, 80)],
            &[enemy(52, 44, 88, 88), enemy(132, 132, 72, 72)],
        );
        assert_eq!(
            (
                three_vs_two.max_sprites_on_scanline,
                three_vs_two.max_sprite_px_on_scanline
            ),
            (12, 304)
        );

        // Four authored battlers use two rows; varied enemy dimensions and the
        // target cursor are included in the per-scanline budget.
        let four_vs_four = evaluate(
            "4v4",
            &[
                actor(192, 44),
                actor(256, 44),
                actor(192, 112),
                actor(256, 112),
            ],
            &[
                enemy(32, 32, 32, 32),
                enemy(112, 32, 32, 32),
                enemy(32, 112, 48, 32),
                enemy(112, 112, 32, 48),
            ],
        );
        assert_eq!(
            (
                four_vs_four.max_sprites_on_scanline,
                four_vs_four.max_sprite_px_on_scanline
            ),
            (7, 176)
        );
        assert!(
            one_vs_one.scanline_fits && three_vs_two.scanline_fits && four_vs_four.scanline_fits
        );
    }

    #[test]
    fn md08_two_member_party_avoids_vdp_overflow_against_real_troop_dimensions() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let mut entities = layout_party_rectangles(&[actor(264, 96), actor(220, 120)])
            .expect("two-member project party should fit the battle viewport");
        assert_eq!((entities[0].x, entities[0].y), (264, 20));
        assert_eq!((entities[1].x, entities[1].y), (264, 76));

        let enemies = layout_enemy_rectangles(&[
            SpriteRectSpec {
                x: 132,
                y: 108,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 44,
                y: 120,
                width_px: 72,
                height_px: 72,
            },
            SpriteRectSpec {
                x: 68,
                y: 80,
                width_px: 88,
                height_px: 88,
            },
        ])
        .expect("real Mantis and Horse dimensions should fit the left region");
        entities.extend(enemies);

        let budget = evaluate_project_battle_budget(&entities, 771, 375, 128, 7040)
            .expect("two heroes against three real enemy surfaces should fit VDP scanline limits");
        assert_eq!(budget.max_sprite_px_on_scanline, 280);
        assert!(budget.scanline_fits);
    }

    #[test]
    fn md08_four_member_party_fits_real_three_enemy_troop_scanline_budget() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let mut entities = layout_party_rectangles(&[
            actor(264, 96),
            actor(252, 108),
            actor(276, 116),
            actor(264, 124),
        ])
        .expect("four overlapping authored actor positions should use a safe layout");
        assert_eq!(
            entities
                .iter()
                .map(|rect| (rect.x, rect.y))
                .collect::<Vec<_>>(),
            [(264, 0), (216, 0), (168, 0), (264, 96)]
        );

        entities.extend(
            layout_enemy_rectangles(&[
                SpriteRectSpec {
                    x: 132,
                    y: 108,
                    width_px: 72,
                    height_px: 72,
                },
                SpriteRectSpec {
                    x: 44,
                    y: 120,
                    width_px: 72,
                    height_px: 72,
                },
                SpriteRectSpec {
                    x: 68,
                    y: 80,
                    width_px: 88,
                    height_px: 88,
                },
            ])
            .expect("real Mantis and Horse dimensions should fit the left region"),
        );

        let budget = evaluate_project_battle_budget(&entities, 771, 375, 128, 7040)
            .expect("four heroes against the real three-enemy troop should fit scanline limits");
        assert_eq!(budget.max_sprite_px_on_scanline, 280);
        assert!(budget.scanline_fits);
    }

    #[test]
    fn md08_four_member_non_overlapping_authored_formation_is_preserved() {
        let actor = |x, y| SpriteRectSpec {
            x,
            y,
            width_px: 48,
            height_px: 48,
        };
        let layout = layout_party_rectangles(&[
            actor(192, 40),
            actor(256, 40),
            actor(192, 104),
            actor(256, 104),
        ])
        .expect("a valid four-member project formation should remain authored");
        assert_eq!(
            layout
                .iter()
                .map(|rect| (rect.x, rect.y))
                .collect::<Vec<_>>(),
            [(168, 16), (232, 16), (168, 80), (232, 80)]
        );
    }

    #[test]
    fn md08_emits_project_ordered_multi_actor_and_enemy_asset_tables() {
        let actors = vec![
            ActorBattleAssets {
                actor_id: 1,
                actor_spec_index: 0,
                battle_x: 264,
                battle_y: 96,
                idle: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 0,
                },
                attack: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 1,
                },
                skill: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 2,
                },
                victory: BattlePoseAsset {
                    asset_name: "HeroA".to_owned(),
                    row: 3,
                },
            },
            ActorBattleAssets {
                actor_id: 2,
                actor_spec_index: 4,
                battle_x: 248,
                battle_y: 112,
                idle: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 4,
                },
                attack: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 5,
                },
                skill: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 6,
                },
                victory: BattlePoseAsset {
                    asset_name: "HeroB".to_owned(),
                    row: 7,
                },
            },
        ];
        let enemies = vec![
            EncodedBattleSprite {
                asset_name: "Mantis".to_owned(),
                width: 66,
                height: 70,
                first_chunk: 0,
                chunks: vec![EncodedBattleSpriteChunk {
                    x_px: 0,
                    y_px: 0,
                    width_tiles: 4,
                    height_tiles: 4,
                    tile_offset: 0,
                }],
            },
            EncodedBattleSprite {
                asset_name: "Horse".to_owned(),
                width: 85,
                height: 82,
                first_chunk: 1,
                chunks: vec![EncodedBattleSpriteChunk {
                    x_px: 0,
                    y_px: 0,
                    width_tiles: 4,
                    height_tiles: 4,
                    tile_offset: 16,
                }],
            },
        ];
        let chunks = enemies
            .iter()
            .flat_map(|enemy| enemy.chunks.clone())
            .collect::<Vec<_>>();
        let mut header = String::new();

        write_battle_sprite_tables_c(&mut header, &actors, &enemies, &chunks, &[0, 1, 0]);

        assert!(header.contains("#define MD08_BATTLE_ACTOR_COUNT 2"));
        assert!(header.contains("#define MD08_ENEMY_ASSET_COUNT 2"));
        assert!(header.contains("{ 264, 248 }"));
        assert!(header.contains("{ 96, 112 }"));
        assert!(
            header.contains(
                "md08_start_party_actor_spec_indices[MD08_BATTLE_ACTOR_COUNT] = { 0, 4 }"
            )
        );
        assert!(header.contains("66, 70, 0, 1 }, /* Mantis */"));
        assert!(header.contains("85, 82, 1, 1 }, /* Horse */"));
        assert!(header.contains("md08_enemy_asset_for_enemy[3] = { 0, 1, 0 }"));
    }

    #[test]
    fn event_skip_unsupported_requires_explicit_cli_flag() {
        let explicit = vec![
            "md06_compile".to_owned(),
            "--event-skip-unsupported".to_owned(),
        ];
        let default = vec!["md06_compile".to_owned()];

        assert!(super::has_event_skip_unsupported_flag(&explicit));
        assert!(!super::has_event_skip_unsupported_flag(&default));
    }

    #[test]
    fn md08_event_graphic_tiles_keep_asset_frame_tile_order() {
        let mut frame = vec![[0u8; 32]; 12];
        frame[0][..4].copy_from_slice(&[0x12, 0x34, 0x56, 0x78]);
        let graphics = vec![vec![frame; 12]];
        let mut header = String::new();

        super::write_event_graphic_tiles_c(&mut header, &graphics)
            .expect("12 frames with 12 tiles each are serializable");

        assert!(header.contains(
            "static const u32 md08_event_graphic_tiles[MD04_EVENT_GRAPHIC_STORAGE_COUNT][12][12][8]"
        ));
        assert_eq!(header.matches("0x12345678").count(), 12);
        assert!(header.contains("#define MD08_EVENT_GRAPHIC_FRAME_COUNT 12"));
        assert!(header.contains("#define MD08_EVENT_GRAPHIC_TILES_PER_FRAME 12"));
    }

    #[test]
    fn md08_event_asset_ids_are_dense_tile_table_indices() {
        validate_event_graphic_asset_ids([0, 1]).expect("dense ids index the frame table");
        let error = validate_event_graphic_asset_ids([0, 2])
            .expect_err("non-dense ids would index the wrong frame resource");
        assert!(error.contains("C table index 1"));
    }

    #[test]
    fn md08_event_graphic_tiles_emit_zero_storage_when_no_assets_exist() {
        let mut header = String::new();

        super::write_event_graphic_tiles_c(&mut header, &[])
            .expect("empty asset table still has valid C storage");

        assert!(header.contains("    { { { 0 } } },"));
    }

    #[test]
    fn md08_event_graphic_tiles_reject_incomplete_frame_sets() {
        let graphics = vec![vec![vec![[0u8; 32]; 12]; 11]];
        let mut header = String::new();

        let error = super::write_event_graphic_tiles_c(&mut header, &graphics)
            .expect_err("incomplete frame sets must not be emitted");

        assert!(error.contains("expected 12 frames × 12 tiles"));
    }

    #[test]
    fn md08_c_animation_table_preserves_source_vdp_attributes_per_quadrant() {
        let cells = vec![(2, 3, 1, 7, [0xF800, 0x2800, 0x5000, 0x7800])];
        let mut header = String::new();

        super::write_map_c_animation_table_c(&mut header, &cells, 0b010);

        assert!(header.contains("u16 attributes[4];"));
        assert!(header.contains("{ 2, 3, 1, 7, { 0xF800, 0x2800, 0x5000, 0x7800 } }"));
        assert!(header.contains("#define MD08_MAP_ANIM_BLOCK_MASK 2"));
    }
}
