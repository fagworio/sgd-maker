use crate::passability::{ChipsetPassability, PassabilityProjectData};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_INPUT_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_CONVERTER_STDERR_BYTES: usize = 16 * 1024;
const CONVERTER_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Default, Serialize)]
struct InspectReport {
    schema_version: String,
    status: String,
    engine: String,
    engine_version: Option<String>,
    liblcf_version: Option<String>,
    project_name: Option<String>,
    player_start: Option<PlayerStartInfo>,
    starting_party_actor_ids: Vec<u32>,
    maps: Vec<MapInfo>,
    actors: Vec<ActorInfo>,
    classes: Vec<ClassInfo>,
    battle_type: Option<i32>,
    battle_commands: Vec<BattleCommandInfo>,
    skills: Vec<SkillInfo>,
    items: Vec<ItemInfo>,
    enemies: Vec<EnemyInfo>,
    troops: Vec<TroopInfo>,
    terrains: Vec<TerrainInfo>,
    attributes: Vec<AttributeInfo>,
    states: Vec<StateInfo>,
    animations: Vec<AnimationInfo>,
    battler_animations: Vec<BattlerAnimationInfo>,
    #[serde(skip)]
    animation_frames: BTreeMap<u32, Vec<AnimationFrameInfo>>,
    #[serde(skip)]
    animation_timings: BTreeMap<u32, Vec<AnimationTimingInfo>>,
    switches: Vec<SwitchInfo>,
    variables: Vec<VariableInfo>,
    events: Vec<EventInfo>,
    references: Vec<ResourceReference>,
    diagnostics: Vec<Diagnostic>,
    #[serde(skip)]
    passability: PassabilityProjectData,
    #[serde(skip)]
    switch_usage_scan: StateUsageScan,
    #[serde(skip)]
    variable_usage_scan: StateUsageScan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct PlayerStartInfo {
    map_id: u32,
    map_name: Option<String>,
    x: u32,
    y: u32,
}

#[derive(Debug)]
pub(crate) struct InspectionSnapshot {
    pub report: serde_json::Value,
    pub passability: PassabilityProjectData,
    pub switch_usage_scan: StateUsageScan,
    pub variable_usage_scan: StateUsageScan,
    pub battler_animation_poses: BTreeMap<u32, Vec<BattlerAnimationPoseInfo>>,
    pub battler_animation_weapons: BTreeMap<u32, Vec<BattlerAnimationWeaponInfo>>,
    pub animation_frames: BTreeMap<u32, Vec<AnimationFrameInfo>>,
    pub animation_timings: BTreeMap<u32, Vec<AnimationTimingInfo>>,
    pub troop_members: BTreeMap<u32, Vec<TroopMemberInfo>>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum StateUsageKind {
    Switch,
    Variable,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct StateUsageScan {
    pub parse_complete: bool,
    pub scanned_sources: BTreeSet<String>,
    pub diagnostics: BTreeSet<String>,
    pub by_id: BTreeMap<u32, StateUsageRecord>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct StateUsageRecord {
    pub mention_count: usize,
    pub references: Vec<StateUsageMention>,
}

#[derive(Debug, Clone)]
pub(crate) struct StateUsageMention {
    pub source: String,
    pub owner_kind: String,
    pub owner_id: Option<u32>,
    pub page_id: Option<u32>,
    pub command_index: Option<usize>,
    pub command_code: Option<u32>,
    pub parameter_index: Option<usize>,
    pub match_kind: String,
}

#[derive(Serialize)]
struct MapInfo {
    id: u32,
    name: String,
    parent_id: Option<u32>,
    node_type: MapNodeType,
    source_type: Option<i32>,
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum MapNodeType {
    Root,
    Map,
    Area,
    Unknown,
}

#[derive(Serialize)]
struct ActorInfo {
    id: u32,
    name: String,
    title: Option<String>,
    character: Option<String>,
    character_index: Option<i32>,
    face: Option<String>,
    face_index: Option<i32>,
    class_id: Option<u32>,
    initial_level: Option<i32>,
    final_level: Option<i32>,
    two_weapon: Option<bool>,
    lock_equipment: Option<bool>,
    auto_battle: Option<bool>,
    super_guard: Option<bool>,
    exp_base: Option<i32>,
    exp_inflation: Option<i32>,
    exp_correction: Option<i32>,
    parameters: Option<ActorParametersInfo>,
    initial_equipment: Option<ActorEquipmentInfo>,
    battle_x: Option<i32>,
    battle_y: Option<i32>,
    battler_animation_id: Option<u32>,
    battle_commands: Option<Vec<i32>>,
    skills: Vec<ActorSkillInfo>,
}

#[derive(Serialize)]
struct BattleCommandInfo {
    id: u32,
    name: String,
    command_type: Option<i32>,
}

#[derive(Serialize)]
struct ActorParametersInfo {
    max_hp: Option<Vec<i32>>,
    max_sp: Option<Vec<i32>>,
    attack: Option<Vec<i32>>,
    defense: Option<Vec<i32>>,
    spirit: Option<Vec<i32>>,
    agility: Option<Vec<i32>>,
}

#[derive(Serialize)]
struct ActorEquipmentInfo {
    weapon_id: Option<i32>,
    shield_id: Option<i32>,
    armor_id: Option<i32>,
    helmet_id: Option<i32>,
    accessory_id: Option<i32>,
}

#[derive(Serialize)]
struct ActorSkillInfo {
    id: Option<u32>,
    level: Option<i32>,
    skill_id: Option<u32>,
}

// Compact, typed views of RPG_RT.ldb records. These expose authored fields used
// for safe references and comparison; they deliberately do not claim to be a
// lossless representation of the LDB records.
#[derive(Serialize)]
struct ClassInfo {
    id: u32,
    name: String,
    two_weapon: Option<bool>,
    lock_equipment: Option<bool>,
    auto_battle: Option<bool>,
    super_guard: Option<bool>,
    parameters: Option<serde_json::Value>,
    exp_base: Option<i32>,
    exp_inflation: Option<i32>,
    exp_correction: Option<i32>,
    battler_animation_id: Option<u32>,
    state_ranks: Option<Vec<i32>>,
    attribute_ranks: Option<Vec<i32>>,
    battle_commands: Option<Vec<i32>>,
    skill_count: usize,
    skills: Vec<ActorSkillInfo>,
}

#[derive(Serialize)]
struct SkillInfo {
    id: u32,
    name: String,
    description: Option<String>,
    skill_type: Option<i32>,
    scope: Option<i32>,
    sp_cost: Option<i32>,
    switch_id: Option<u32>,
    animation_id: Option<i32>,
    power: Option<i32>,
    hit: Option<i32>,
    occasion_field: Option<bool>,
    occasion_battle: Option<bool>,
}

#[derive(Serialize)]
struct ItemInfo {
    id: u32,
    name: String,
    description: Option<String>,
    item_type: Option<i32>,
    price: Option<i32>,
    uses: Option<i32>,
    atk_points1: Option<i32>,
    def_points1: Option<i32>,
    spi_points1: Option<i32>,
    agi_points1: Option<i32>,
    max_hp_points: Option<i32>,
    max_sp_points: Option<i32>,
    atk_points2: Option<i32>,
    def_points2: Option<i32>,
    spi_points2: Option<i32>,
    agi_points2: Option<i32>,
    two_handed: Option<bool>,
    sp_cost: Option<i32>,
    hit: Option<i32>,
    critical_hit: Option<i32>,
    animation_id: Option<u32>,
    weapon_animation: Option<i32>,
    state_chance: Option<i32>,
    prevent_critical: Option<bool>,
    raise_evasion: Option<bool>,
    half_sp_cost: Option<bool>,
    no_terrain_damage: Option<bool>,
    cursed: Option<bool>,
    reverse_state_effect: Option<bool>,
    skill_id: Option<u32>,
    switch_id: Option<u32>,
    recover_hp: Option<i32>,
    recover_hp_rate: Option<i32>,
    recover_sp: Option<i32>,
    recover_sp_rate: Option<i32>,
    occasion_field1: Option<bool>,
    occasion_field: Option<bool>,
    occasion_battle: Option<bool>,
    actor_set: Option<Vec<bool>>,
    class_set: Option<Vec<bool>>,
    state_set: Option<Vec<bool>>,
    attribute_set: Option<Vec<bool>>,
}

#[derive(Serialize)]
struct EnemyActionInfo {
    id: u32,
    kind: Option<i32>,
    basic: Option<i32>,
    skill_id: Option<i32>,
    enemy_id: Option<i32>,
    condition_type: Option<i32>,
    condition_param1: Option<i32>,
    condition_param2: Option<i32>,
    switch_id: Option<i32>,
    switch_on: Option<bool>,
    switch_on_id: Option<i32>,
    switch_off: Option<bool>,
    switch_off_id: Option<i32>,
    rating: Option<i32>,
}

#[derive(Serialize)]
struct EnemyInfo {
    id: u32,
    name: String,
    battler_name: Option<String>,
    battler_hue: Option<i32>,
    max_hp: Option<i32>,
    max_sp: Option<i32>,
    attack: Option<i32>,
    defense: Option<i32>,
    spirit: Option<i32>,
    agility: Option<i32>,
    transparent: Option<bool>,
    exp: Option<i32>,
    gold: Option<i32>,
    drop_id: Option<i32>,
    drop_prob: Option<i32>,
    critical_hit: Option<bool>,
    critical_hit_chance: Option<i32>,
    miss: Option<bool>,
    levitate: Option<bool>,
    state_ranks: Vec<i32>,
    attribute_ranks: Vec<i32>,
    action_count: usize,
    actions: Vec<EnemyActionInfo>,
}

#[derive(Serialize)]
struct TerrainInfo {
    id: u32,
    name: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct TroopMemberInfo {
    pub(crate) id: u32,
    pub(crate) enemy_id: Option<i32>,
    pub(crate) x: Option<i32>,
    pub(crate) y: Option<i32>,
    pub(crate) invisible: Option<bool>,
}

#[derive(Serialize)]
struct TroopPageConditionInfo {
    switch_a: bool,
    switch_b: bool,
    variable: bool,
    turn: bool,
    fatigue: bool,
    enemy_hp: bool,
    actor_hp: bool,
    turn_enemy: bool,
    turn_actor: bool,
    command_actor: bool,
    switch_a_id: Option<i32>,
    switch_b_id: Option<i32>,
    variable_id: Option<i32>,
    variable_value: Option<i32>,
    turn_a: Option<i32>,
    turn_b: Option<i32>,
    fatigue_min: Option<i32>,
    fatigue_max: Option<i32>,
    enemy_id: Option<i32>,
    enemy_hp_min: Option<i32>,
    enemy_hp_max: Option<i32>,
    actor_id: Option<i32>,
    actor_hp_min: Option<i32>,
    actor_hp_max: Option<i32>,
    turn_enemy_id: Option<i32>,
    turn_enemy_a: Option<i32>,
    turn_enemy_b: Option<i32>,
    turn_actor_id: Option<i32>,
    turn_actor_a: Option<i32>,
    turn_actor_b: Option<i32>,
    command_actor_id: Option<i32>,
    command_id: Option<i32>,
}

#[derive(Serialize)]
struct TroopPageCommandInfo {
    code: i32,
    indent: i32,
    string: String,
    parameters: Vec<i32>,
}

#[derive(Serialize)]
struct TroopPageInfo {
    id: u32,
    condition: Option<TroopPageConditionInfo>,
    command_count: usize,
    commands: Vec<TroopPageCommandInfo>,
}

#[derive(Serialize)]
struct TroopInfo {
    id: u32,
    name: String,
    auto_alignment: Option<bool>,
    appear_randomly: Option<bool>,
    terrain_set: Vec<bool>,
    member_count: usize,
    members: Vec<TroopMemberInfo>,
    page_count: usize,
    pages: Vec<TroopPageInfo>,
}

#[derive(Serialize)]
struct AttributeInfo {
    id: u32,
    name: String,
    attribute_type: Option<i32>,
    a_rate: Option<i32>,
    b_rate: Option<i32>,
    c_rate: Option<i32>,
    d_rate: Option<i32>,
    e_rate: Option<i32>,
}

#[derive(Serialize)]
struct StateInfo {
    id: u32,
    name: String,
    state_type: Option<i32>,
    color: Option<i32>,
    priority: Option<i32>,
    restriction: Option<i32>,
    persistence: Option<i32>,
    a_rate: Option<i32>,
    b_rate: Option<i32>,
    c_rate: Option<i32>,
    d_rate: Option<i32>,
    e_rate: Option<i32>,
    hold_turn: Option<i32>,
    auto_release_prob: Option<i32>,
    release_by_damage: Option<i32>,
    affect_type: Option<i32>,
    affect_attack: Option<bool>,
    affect_defense: Option<bool>,
    affect_spirit: Option<bool>,
    affect_agility: Option<bool>,
    reduce_hit_ratio: Option<i32>,
    avoid_attacks: Option<bool>,
    reflect_magic: Option<bool>,
    cursed: Option<bool>,
    battler_animation_id: Option<u32>,
    restrict_skill: Option<bool>,
    restrict_skill_level: Option<i32>,
    restrict_magic: Option<bool>,
    restrict_magic_level: Option<i32>,
    hp_change_type: Option<i32>,
    sp_change_type: Option<i32>,
    message_actor: Option<String>,
    message_enemy: Option<String>,
    message_already: Option<String>,
    message_affected: Option<String>,
    message_recovery: Option<String>,
    hp_change_max: Option<i32>,
    hp_change_val: Option<i32>,
    hp_change_map_steps: Option<i32>,
    hp_change_map_val: Option<i32>,
    sp_change_max: Option<i32>,
    sp_change_val: Option<i32>,
    sp_change_map_steps: Option<i32>,
    sp_change_map_val: Option<i32>,
}

#[derive(Serialize)]
struct AnimationInfo {
    id: u32,
    name: String,
    animation_name: Option<String>,
    large: Option<bool>,
    scope: Option<i32>,
    position: Option<i32>,
    frame_count: usize,
    timing_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AnimationFrameInfo {
    pub(crate) id: Option<u32>,
    pub(crate) cells: Vec<AnimationCellDataInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AnimationTimingInfo {
    pub(crate) id: Option<u32>,
    pub(crate) frame: Option<i32>,
    pub(crate) se_name: Option<String>,
    pub(crate) se_volume: Option<i32>,
    pub(crate) se_tempo: Option<i32>,
    pub(crate) se_balance: Option<i32>,
    pub(crate) flash_scope: Option<i32>,
    pub(crate) flash_red: Option<i32>,
    pub(crate) flash_green: Option<i32>,
    pub(crate) flash_blue: Option<i32>,
    pub(crate) flash_power: Option<i32>,
    pub(crate) screen_shake: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AnimationCellDataInfo {
    pub(crate) id: Option<u32>,
    pub(crate) valid: Option<i32>,
    pub(crate) cell_id: Option<i32>,
    pub(crate) x: Option<i32>,
    pub(crate) y: Option<i32>,
    pub(crate) zoom: Option<i32>,
    pub(crate) tone_red: Option<i32>,
    pub(crate) tone_green: Option<i32>,
    pub(crate) tone_blue: Option<i32>,
    pub(crate) tone_gray: Option<i32>,
    pub(crate) transparency: Option<i32>,
}

#[derive(Serialize)]
struct BattlerAnimationInfo {
    id: u32,
    name: String,
    speed: Option<i32>,
    pose_count: usize,
    weapon_count: usize,
    poses: Vec<BattlerAnimationPoseInfo>,
    weapons: Vec<BattlerAnimationWeaponInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct BattlerAnimationPoseInfo {
    pub(crate) id: Option<u32>,
    pub(crate) name: Option<String>,
    pub(crate) battler_name: Option<String>,
    pub(crate) battler_index: Option<i32>,
    pub(crate) animation_type: Option<i32>,
    pub(crate) battle_animation_id: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct BattlerAnimationWeaponInfo {
    pub(crate) id: Option<u32>,
    pub(crate) name: Option<String>,
    pub(crate) weapon_name: Option<String>,
    pub(crate) weapon_index: Option<i32>,
}

#[derive(Serialize)]
struct SwitchInfo {
    id: u32,
    name: Option<String>,
}

#[derive(Serialize)]
struct VariableInfo {
    id: u32,
    name: Option<String>,
}

#[derive(Serialize)]
struct EventInfo {
    map_id: u32,
    id: u32,
    name: String,
    x: Option<i32>,
    y: Option<i32>,
    pages: usize,
    commands: usize,
    page_details: Vec<EventPageInfo>,
}

#[derive(Serialize)]
struct EventPageInfo {
    id: Option<u32>,
    condition: Option<EventPageConditionInfo>,
    graphic: EventPageGraphicInfo,
    movement: EventPageMovementInfo,
    trigger: Option<CodedValueInfo>,
    layer: Option<CodedValueInfo>,
    overlap_forbidden: Option<bool>,
    animation_type: Option<CodedValueInfo>,
    commands: Vec<EventCommandInfo>,
}

#[derive(Serialize)]
struct EventPageConditionInfo {
    flags_present: bool,
    switch_a: Option<bool>,
    switch_a_id: Option<u32>,
    switch_b: Option<bool>,
    switch_b_id: Option<u32>,
    variable: Option<bool>,
    variable_id: Option<u32>,
    variable_value: Option<i32>,
    variable_comparison: Option<CodedValueInfo>,
    item: Option<bool>,
    item_id: Option<u32>,
    actor: Option<bool>,
    actor_id: Option<u32>,
    timer: Option<bool>,
    timer_sec: Option<i32>,
    timer2: Option<bool>,
    timer2_sec: Option<i32>,
}

#[derive(Serialize)]
struct EventPageGraphicInfo {
    tile_id: Option<i32>,
    character_name: Option<String>,
    character_index: Option<i32>,
    character_direction: Option<CodedValueInfo>,
    character_pattern: Option<i32>,
    translucent: Option<bool>,
}

#[derive(Serialize)]
struct EventPageMovementInfo {
    move_type: Option<CodedValueInfo>,
    move_frequency: Option<i32>,
    move_speed: Option<CodedValueInfo>,
    route: Option<MoveRouteInfo>,
}

#[derive(Serialize)]
struct MoveRouteInfo {
    repeat: Option<bool>,
    skippable: Option<bool>,
    commands: Vec<MoveCommandInfo>,
}

#[derive(Serialize)]
struct MoveCommandInfo {
    code: Option<i32>,
    parameter_string: Option<String>,
    parameter_a: Option<i32>,
    parameter_b: Option<i32>,
    parameter_c: Option<i32>,
}

#[derive(Serialize)]
struct CodedValueInfo {
    code: i32,
    name: Option<&'static str>,
}

#[derive(Serialize)]
struct EventCommandInfo {
    code: Option<u32>,
    indent: Option<u32>,
    text: Option<String>,
    parameters: Option<String>,
}

#[derive(Ord, PartialOrd, Eq, PartialEq, Serialize)]
struct ResourceReference {
    source: String,
    field: String,
    value: String,
}

#[derive(Serialize)]
struct Diagnostic {
    severity: &'static str,
    code: &'static str,
    message: String,
}

#[derive(Clone)]
struct MapFile {
    id: u32,
    original_name: String,
}

struct TemporaryDirectory(PathBuf);

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn run(project: &str, json: bool) -> ExitCode {
    let report = finalized_report(inspect_project(Path::new(project)));
    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(output) => println!("{output}"),
            Err(error) => {
                eprintln!("Não foi possível gerar JSON: {error}");
                return ExitCode::from(2);
            }
        }
    } else {
        print_summary(&report);
    }

    if report.status == "error" {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}

pub fn inspect_value(project: &Path) -> serde_json::Value {
    inspect_snapshot(project).report
}

pub(crate) fn inspect_snapshot(project: &Path) -> InspectionSnapshot {
    inspect_snapshot_with_encoding(project, None)
}

pub(crate) fn inspect_snapshot_with_encoding(
    project: &Path,
    encoding: Option<&str>,
) -> InspectionSnapshot {
    let report = finalized_report(inspect_project_with_encoding(project, encoding));
    let passability = report.passability.clone();
    let switch_usage_scan = report.switch_usage_scan.clone();
    let variable_usage_scan = report.variable_usage_scan.clone();
    let battler_animation_poses = report
        .battler_animations
        .iter()
        .map(|animation| (animation.id, animation.poses.clone()))
        .collect();
    let battler_animation_weapons = report
        .battler_animations
        .iter()
        .map(|animation| (animation.id, animation.weapons.clone()))
        .collect();
    let animation_frames = report.animation_frames.clone();
    let animation_timings = report.animation_timings.clone();
    let troop_members = report
        .troops
        .iter()
        .map(|troop| (troop.id, troop.members.clone()))
        .collect();
    let report = serde_json::to_value(report).unwrap_or_else(|_| {
        serde_json::json!({
            "schema_version": "1.0",
            "status": "error",
            "diagnostics": [{
                "severity": "error",
                "code": "json_serialization_failed",
                "message": "Não foi possível serializar a inspeção do projeto."
            }]
        })
    });
    InspectionSnapshot {
        report,
        passability,
        switch_usage_scan,
        variable_usage_scan,
        battler_animation_poses,
        battler_animation_weapons,
        animation_frames,
        animation_timings,
        troop_members,
    }
}

fn finalized_report(mut report: InspectReport) -> InspectReport {
    let has_errors = report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == "error");
    report.schema_version = "1.0".to_string();
    report.status = if has_errors {
        "error".to_string()
    } else if report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == "warning")
    {
        "partial".to_string()
    } else {
        "ok".to_string()
    };

    report
}

fn inspect_project(project: &Path) -> InspectReport {
    inspect_project_with_encoding(project, None)
}

fn inspect_project_with_encoding(project: &Path, encoding: Option<&str>) -> InspectReport {
    inspect_project_with_converter_and_encoding(project, None, encoding)
}

#[cfg(test)]
fn inspect_project_with_converter(
    project: &Path,
    converter_override: Option<&Path>,
) -> InspectReport {
    inspect_project_with_converter_and_encoding(project, converter_override, None)
}

fn inspect_project_with_converter_and_encoding(
    project: &Path,
    converter_override: Option<&Path>,
    encoding: Option<&str>,
) -> InspectReport {
    let mut report = InspectReport {
        engine: "RPG Maker 2003 (modo --2k3)".to_string(),
        engine_version: None,
        liblcf_version: liblcf_version(),
        ..InspectReport::default()
    };

    let root = match fs::canonicalize(project) {
        Ok(path) if path.is_dir() => path,
        Ok(_) => {
            error(
                &mut report,
                "project_not_directory",
                "O caminho informado não é uma pasta de projeto.",
            );
            return report;
        }
        Err(_) => {
            error(
                &mut report,
                "project_not_found",
                "A pasta de projeto não foi encontrada ou não pode ser lida.",
            );
            return report;
        }
    };

    report.project_name = root
        .file_name()
        .map(|name| name.to_string_lossy().to_string());
    if let Some(runtime) = find_case_insensitive(&root, "RPG_RT.exe") {
        report.engine_version = read_runtime_version(&runtime, &mut report);
    }

    let database = find_case_insensitive(&root, "RPG_RT.ldb");
    let map_tree = find_case_insensitive(&root, "RPG_RT.lmt");
    let ini = find_case_insensitive(&root, "RPG_RT.ini");
    let map_files = find_map_files(&root, &mut report);

    let Some(database) = database else {
        error(
            &mut report,
            "database_missing",
            "O projeto não contém RPG_RT.ldb.",
        );
        return report;
    };
    let Some(map_tree) = map_tree else {
        error(
            &mut report,
            "map_tree_missing",
            "O projeto não contém RPG_RT.lmt.",
        );
        return report;
    };

    let mut inputs = vec![database.clone(), map_tree.clone()];
    inputs.extend(ini.iter().cloned());
    inputs.extend(map_files.iter().map(|map| root.join(&map.original_name)));
    for input in &inputs {
        match fs::metadata(input) {
            Ok(metadata) if metadata.len() > MAX_INPUT_FILE_BYTES => {
                error(
                    &mut report,
                    "input_too_large",
                    &format!(
                        "{} excede o limite de leitura de 256 MiB.",
                        input.file_name().unwrap_or_default().to_string_lossy()
                    ),
                );
            }
            Ok(_) => {}
            Err(_) => error(
                &mut report,
                "input_unreadable",
                &format!(
                    "{} não pode ser lido.",
                    input.file_name().unwrap_or_default().to_string_lossy()
                ),
            ),
        }
    }
    if report
        .diagnostics
        .iter()
        .any(|item| item.severity == "error")
    {
        return report;
    }

    if let Some(ini) = ini.as_ref() {
        match fs::read(ini) {
            Ok(bytes) => match read_ini_title(&bytes) {
                Ok(Some(title)) => {
                    report.project_name = Some(title);
                }
                Ok(None) => {}
                Err(_) => warning(
                    &mut report,
                    "ini_encoding_unsupported",
                    "RPG_RT.ini não está em UTF-8; o título não foi decodificado.",
                ),
            },
            Err(_) => warning(
                &mut report,
                "ini_unreadable",
                "RPG_RT.ini existe, mas não pôde ser lido.",
            ),
        }
    }

    let temp = match create_temporary_directory() {
        Ok(temp) => temp,
        Err(error_message) => {
            error(&mut report, "temporary_directory_failed", &error_message);
            return report;
        }
    };

    if copy_as(&database, &temp.0, "RPG_RT.ldb").is_err()
        || copy_as(&map_tree, &temp.0, "RPG_RT.lmt").is_err()
    {
        error(
            &mut report,
            "temporary_copy_failed",
            "Não foi possível preparar uma cópia temporária dos arquivos LCF.",
        );
        return report;
    }
    if let Some(ini) = ini.as_ref() {
        let _ = copy_as(ini, &temp.0, "RPG_RT.ini");
    }
    for map in &map_files {
        let source = root.join(&map.original_name);
        let name = format!("Map{:04}.lmu", map.id);
        if copy_as(&source, &temp.0, &name).is_err() {
            error(
                &mut report,
                "temporary_copy_failed",
                &format!("Não foi possível copiar {name} para a área temporária."),
            );
            return report;
        }
    }

    let mut input_names = vec!["RPG_RT.ldb".to_string(), "RPG_RT.lmt".to_string()];
    input_names.extend(map_files.iter().map(|map| format!("Map{:04}.lmu", map.id)));
    let converter = converter_override
        .map(Path::to_path_buf)
        .or_else(|| find_program("lcf2xml"));
    let Some(converter) = converter else {
        error(
            &mut report,
            "lcf2xml_missing",
            "lcf2xml não foi encontrado no PATH nem em ~/.local/bin.",
        );
        return report;
    };
    let mut command = Command::new(converter);
    command
        .current_dir(&temp.0)
        .env("PATH", expanded_path())
        .env("LD_LIBRARY_PATH", expanded_library_path())
        .arg("--2k3");
    if let Some(encoding) = encoding {
        let Some(argument) = lcf2xml_encoding_argument(encoding) else {
            error(
                &mut report,
                "lcf_encoding_unsupported",
                "O encoding identificado não possui um code page explícito aceito pelo lcf2xml deste fluxo.",
            );
            return report;
        };
        command.arg("--encoding").arg(argument);
    }
    command.args(&input_names);
    let output = run_converter(&mut command, CONVERTER_TIMEOUT);

    match output {
        Ok(output) if !output.status.success() => {
            let message = String::from_utf8_lossy(&output.stderr);
            error(
                &mut report,
                "lcf_conversion_failed",
                &format!(
                    "lcf2xml não conseguiu ler o projeto ({}): {}",
                    output.status,
                    first_line(&message)
                ),
            );
        }
        Ok(_) => {
            report.switch_usage_scan.parse_complete = true;
            report.variable_usage_scan.parse_complete = true;
        }
        Err(ConverterFailure::Timeout) => error(
            &mut report,
            "lcf_conversion_timeout",
            "lcf2xml excedeu o limite de 30 segundos; o processo foi encerrado.",
        ),
        Err(ConverterFailure::Start(error_message)) => error(
            &mut report,
            "lcf_conversion_failed",
            &format!("Não foi possível iniciar lcf2xml: {error_message}"),
        ),
    }

    parse_map_tree(&temp.0.join("RPG_RT.emt"), &mut report);
    parse_database(&temp.0.join("RPG_RT.edb"), &mut report);

    let map_files_by_id = map_files
        .iter()
        .map(|map| (map.id, map.original_name.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut missing_maps = Vec::new();
    for map in &mut report.maps {
        map.file = map_files_by_id.get(&map.id).cloned();
        if map.node_type == MapNodeType::Map && map.file.is_none() {
            missing_maps.push(format!(
                "O mapa {} ({}) não tem o arquivo LMU correspondente.",
                map.id, map.name
            ));
        }
    }
    for message in missing_maps {
        error(&mut report, "map_file_missing", &message);
    }
    let known_map_ids = report
        .maps
        .iter()
        .map(|map| map.id)
        .collect::<BTreeSet<_>>();
    for map in &map_files {
        if !known_map_ids.contains(&map.id) {
            warning(
                &mut report,
                "orphan_map_file",
                &format!(
                    "{} não aparece na árvore de mapas RPG_RT.lmt.",
                    map.original_name
                ),
            );
        }
        let xml_path = temp.0.join(format!("Map{:04}.emu", map.id));
        parse_map_events(&xml_path, map.id, &mut report);
    }

    validate_player_start(&mut report);
    report.maps.sort_by_key(|map| map.id);
    report.actors.sort_by_key(|actor| actor.id);
    report.classes.sort_by_key(|record| record.id);
    report.skills.sort_by_key(|record| record.id);
    report.items.sort_by_key(|record| record.id);
    report.enemies.sort_by_key(|record| record.id);
    report.troops.sort_by_key(|record| record.id);
    report.states.sort_by_key(|record| record.id);
    report.animations.sort_by_key(|record| record.id);
    report.switches.sort_by_key(|switch| switch.id);
    report.variables.sort_by_key(|variable| variable.id);
    report.events.sort_by_key(|event| (event.map_id, event.id));
    report.references.sort();
    report.references.dedup();
    report
}

fn lcf2xml_encoding_argument(encoding: &str) -> Option<&'static str> {
    match encoding_rs::Encoding::for_label(encoding.trim().as_bytes())?.name() {
        "UTF-8" => Some("65001"),
        "Shift_JIS" => Some("932"),
        "GBK" => Some("936"),
        "EUC-KR" => Some("949"),
        "Big5" => Some("950"),
        "windows-874" => Some("874"),
        "windows-1250" => Some("1250"),
        "windows-1251" => Some("1251"),
        "windows-1252" => Some("1252"),
        "windows-1253" => Some("1253"),
        "windows-1254" => Some("1254"),
        "windows-1255" => Some("1255"),
        "windows-1256" => Some("1256"),
        "windows-1257" => Some("1257"),
        "windows-1258" => Some("1258"),
        _ => None,
    }
}

struct ConverterOutput {
    status: ExitStatus,
    stderr: Vec<u8>,
}

enum ConverterFailure {
    Start(std::io::Error),
    Timeout,
}

fn run_converter(
    command: &mut Command,
    timeout: Duration,
) -> Result<ConverterOutput, ConverterFailure> {
    let mut child = command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(ConverterFailure::Start)?;
    let stderr = child.stderr.take().expect("stderr was piped");
    let stderr_reader = thread::spawn(move || read_limited(stderr, MAX_CONVERTER_STDERR_BYTES));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                terminate_child(&mut child);
                let _ = stderr_reader.join();
                return Err(ConverterFailure::Timeout);
            }
            Err(_) => {
                terminate_child(&mut child);
                let _ = stderr_reader.join();
                return Err(ConverterFailure::Start(std::io::Error::other(
                    "não foi possível obter o estado do processo",
                )));
            }
        }
    };
    let stderr = stderr_reader.join().unwrap_or_default();
    Ok(ConverterOutput { status, stderr })
}

fn terminate_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn read_limited(mut input: impl Read, limit: usize) -> Vec<u8> {
    let mut captured = Vec::with_capacity(limit.min(1024));
    let mut buffer = [0_u8; 4096];
    loop {
        match input.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                let remaining = limit.saturating_sub(captured.len());
                captured.extend_from_slice(&buffer[..count.min(remaining)]);
            }
        }
    }
    captured
}

fn find_map_files(root: &Path, report: &mut InspectReport) -> Vec<MapFile> {
    let mut maps = Vec::new();
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => {
            error(
                report,
                "project_unreadable",
                "Não foi possível listar a pasta do projeto.",
            );
            return maps;
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                warning(
                    report,
                    "directory_entry_unreadable",
                    "Uma entrada da pasta do projeto não pôde ser inspecionada.",
                );
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if !lower.starts_with("map") || !lower.ends_with(".lmu") {
            continue;
        }
        let digits = &lower[3..lower.len() - 4];
        if digits.is_empty() || !digits.chars().all(|character| character.is_ascii_digit()) {
            warning(
                report,
                "map_filename_invalid",
                &format!("O arquivo {name} não corresponde ao padrão Map<ID>.lmu."),
            );
            continue;
        }
        match digits.parse::<u32>() {
            Ok(id) => maps.push(MapFile {
                id,
                original_name: name,
            }),
            Err(_) => warning(
                report,
                "map_id_invalid",
                &format!("O ID do mapa em {name} não é válido."),
            ),
        }
    }
    maps.sort_by_key(|map| map.id);

    for pair in maps.windows(2) {
        if pair[0].id == pair[1].id {
            error(
                report,
                "duplicate_map_file",
                &format!("Há mais de um arquivo LMU para o ID {}.", pair[0].id),
            );
        }
    }
    maps
}

fn parse_map_tree(path: &Path, report: &mut InspectReport) {
    let Some(contents) = read_xml(path, report) else {
        return;
    };
    let Some(document) = parse_document(&contents, path, report) else {
        return;
    };
    parse_map_tree_document(&document, report);
}

fn parse_map_tree_document(document: &roxmltree::Document<'_>, report: &mut InspectReport) {
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("MapInfo"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "map_id_missing",
                "Um MapInfo em RPG_RT.lmt não tem ID válido.",
            );
            continue;
        };
        report.maps.push(MapInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            parent_id: child_text(node, "parent_map").and_then(|value| parse_id(&value)),
            node_type: map_node_type(child_i32(node, "type")),
            source_type: child_i32(node, "type"),
            file: None,
            width: None,
            height: None,
        });
    }

    let start = document.descendants().find(|node| {
        node.has_tag_name("Start")
            && child_i32(*node, "party_map_id").is_some()
            && child_i32(*node, "party_x").is_some()
            && child_i32(*node, "party_y").is_some()
    });
    if let Some(start) = start {
        let (Some(map_id), Some(x), Some(y)) = (
            child_i32(start, "party_map_id"),
            child_i32(start, "party_x"),
            child_i32(start, "party_y"),
        ) else {
            return;
        };
        if map_id < 0 || x < 0 || y < 0 {
            warning(
                report,
                "player_start_invalid",
                "A posição inicial do jogador contém um ID ou coordenada negativa.",
            );
            return;
        }
        let map_id = map_id as u32;
        let map_name = report
            .maps
            .iter()
            .find(|map| map.id == map_id && map.node_type == MapNodeType::Map)
            .map(|map| map.name.clone());
        report.player_start = Some(PlayerStartInfo {
            map_id,
            map_name,
            x: x as u32,
            y: y as u32,
        });
    } else if document
        .descendants()
        .any(|node| node.has_tag_name("Start"))
    {
        warning(
            report,
            "player_start_invalid",
            "A posição inicial do jogador está presente no LMT, mas seus campos não puderam ser interpretados.",
        );
    }
}

fn validate_player_start(report: &mut InspectReport) {
    let Some(start) = report.player_start.as_ref() else {
        return;
    };
    let Some(map) = report
        .maps
        .iter()
        .find(|map| map.id == start.map_id && map.node_type == MapNodeType::Map)
    else {
        report.player_start = None;
        warning(
            report,
            "player_start_map_invalid",
            "A posição inicial do jogador aponta para um mapa inexistente na árvore LMT.",
        );
        return;
    };
    let (Some(width), Some(height)) = (map.width, map.height) else {
        report.player_start = None;
        warning(
            report,
            "player_start_map_dimensions_unavailable",
            "As dimensões do mapa inicial não estão disponíveis para validar as coordenadas.",
        );
        return;
    };
    if start.x >= width || start.y >= height {
        report.player_start = None;
        warning(
            report,
            "player_start_out_of_bounds",
            "A posição inicial do jogador está fora dos limites do mapa.",
        );
    }
}

fn parse_database(path: &Path, report: &mut InspectReport) {
    let Some(contents) = read_xml(path, report) else {
        return;
    };
    let Some(document) = parse_document(&contents, path, report) else {
        return;
    };
    parse_database_document(&document, report);
}

fn parse_database_document(document: &roxmltree::Document<'_>, report: &mut InspectReport) {
    parse_starting_party(document, report);
    parse_chipsets(document, report);
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Actor"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "actor_id_missing",
                "Um ator em RPG_RT.ldb não tem ID válido.",
            );
            continue;
        };
        let parameters = node
            .descendants()
            .find(|child| child.has_tag_name("Parameters"))
            .map(parse_actor_parameters);
        let initial_equipment = node
            .descendants()
            .find(|child| child.has_tag_name("Equipment"))
            .map(parse_actor_equipment);
        report.actors.push(ActorInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            title: child_text(node, "title"),
            character: child_text(node, "character_name"),
            character_index: child_i32(node, "character_index"),
            face: child_text(node, "face_name"),
            face_index: child_i32(node, "face_index"),
            class_id: child_i32(node, "class_id").and_then(|value| u32::try_from(value).ok()),
            initial_level: child_i32(node, "initial_level"),
            final_level: child_i32(node, "final_level"),
            two_weapon: child_bool(node, "two_weapon"),
            lock_equipment: child_bool(node, "lock_equipment"),
            auto_battle: child_bool(node, "auto_battle"),
            super_guard: child_bool(node, "super_guard"),
            exp_base: child_i32(node, "exp_base"),
            exp_inflation: child_i32(node, "exp_inflation"),
            exp_correction: child_i32(node, "exp_correction"),
            parameters,
            initial_equipment,
            battle_x: child_i32(node, "battle_x"),
            battle_y: child_i32(node, "battle_y"),
            battler_animation_id: child_i32(node, "battler_animation")
                .and_then(|value| u32::try_from(value).ok()),
            battle_commands: child_text(node, "battle_commands").map(|text| {
                text.split_whitespace()
                    .filter_map(|token| token.parse::<i32>().ok())
                    .collect::<Vec<_>>()
            }),
            skills: node
                .descendants()
                .filter(|child| child.has_tag_name("Learning"))
                .map(parse_actor_skill)
                .collect(),
        });
    }
    for actor_id in report.starting_party_actor_ids.clone() {
        if !report.actors.iter().any(|actor| actor.id == actor_id) {
            error(
                report,
                "starting_party_actor_missing",
                &format!("A formação inicial referencia o ator inexistente {actor_id}."),
            );
        }
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Class"))
    {
        let Some(id) = database_record_id(node, "class", report) else {
            continue;
        };
        let parse_list = |field: &str| {
            child_text(node, field).map(|text| {
                text.split_whitespace()
                    .filter_map(|token| token.parse::<i32>().ok())
                    .collect::<Vec<_>>()
            })
        };
        let mut curves = serde_json::Map::new();
        if let Some(parameters) = node
            .descendants()
            .find(|child| child.has_tag_name("Parameters"))
        {
            for (field, tag) in [
                ("max_hp", "maxhp"),
                ("max_sp", "maxsp"),
                ("attack", "attack"),
                ("defense", "defense"),
                ("spirit", "spirit"),
                ("agility", "agility"),
            ] {
                if let Some(text) = child_text(parameters, tag) {
                    let values = text
                        .split_whitespace()
                        .filter_map(|token| token.parse::<i32>().ok())
                        .collect::<Vec<_>>();
                    if values.len() == 99 {
                        curves.insert(field.to_owned(), serde_json::json!(values));
                    } else {
                        report.diagnostics.push(Diagnostic {
                            severity: "error",
                            code: "class_parameter_curve_invalid",
                            message: format!(
                                "A curva {field} da classe {id} contém {} valores; são esperados 99.",
                                values.len()
                            ),
                        });
                    }
                }
            }
        }
        let parameters = (curves.len() == 6).then_some(serde_json::Value::Object(curves));
        report.classes.push(ClassInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            two_weapon: child_bool(node, "two_weapon"),
            lock_equipment: child_bool(node, "lock_equipment"),
            auto_battle: child_bool(node, "auto_battle"),
            super_guard: child_bool(node, "super_guard"),
            parameters,
            exp_base: child_i32(node, "exp_base"),
            exp_inflation: child_i32(node, "exp_inflation"),
            exp_correction: child_i32(node, "exp_correction"),
            battler_animation_id: child_i32(node, "battler_animation")
                .and_then(|value| u32::try_from(value).ok()),
            state_ranks: parse_list("state_ranks"),
            attribute_ranks: parse_list("attribute_ranks"),
            battle_commands: parse_list("battle_commands"),
            skill_count: node
                .descendants()
                .filter(|child| child.has_tag_name("Learning"))
                .count(),
            skills: node
                .descendants()
                .filter(|child| child.has_tag_name("Learning"))
                .map(parse_actor_skill)
                .collect(),
        });
    }

    if let Some(bc_root) = document
        .descendants()
        .find(|node| node.has_tag_name("BattleCommands"))
    {
        report.battle_type = child_i32(bc_root, "battle_type");
        for node in bc_root
            .descendants()
            .filter(|node| node.has_tag_name("BattleCommand"))
        {
            let Some(id) = database_record_id(node, "battle_command", report) else {
                continue;
            };
            report.battle_commands.push(BattleCommandInfo {
                id,
                name: child_text(node, "name").unwrap_or_default(),
                command_type: child_i32(node, "type"),
            });
        }
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Skill"))
    {
        let Some(id) = database_record_id(node, "skill", report) else {
            continue;
        };
        report.skills.push(SkillInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            description: child_text(node, "description"),
            skill_type: child_i32(node, "type"),
            scope: child_i32(node, "scope"),
            sp_cost: child_i32(node, "sp_cost"),
            switch_id: child_i32(node, "switch_id").and_then(|value| u32::try_from(value).ok()),
            animation_id: child_i32(node, "animation_id"),
            power: child_i32(node, "power"),
            hit: child_i32(node, "hit"),
            occasion_field: child_bool(node, "occasion_field"),
            occasion_battle: child_bool(node, "occasion_battle"),
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Item"))
    {
        let Some(id) = database_record_id(node, "item", report) else {
            continue;
        };
        let actor_set = child_bitset(node, "actor_set");
        let class_set = child_bitset(node, "class_set");
        let state_set = child_bitset(node, "state_set");
        let attribute_set = child_bitset(node, "attribute_set");
        for (field, parsed) in [("actor_set", &actor_set), ("class_set", &class_set)] {
            if raw_child_text(node, field).is_some_and(|value| !value.trim().is_empty())
                && parsed.is_none()
            {
                error(
                    report,
                    "equipment_permission_bitset_invalid",
                    &format!("O item {id} contém um bitset inválido em <{field}>."),
                );
            }
        }
        report.items.push(ItemInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            description: child_text(node, "description"),
            item_type: child_i32(node, "type"),
            price: child_i32(node, "price"),
            uses: child_i32(node, "uses"),
            atk_points1: child_i32(node, "atk_points1"),
            def_points1: child_i32(node, "def_points1"),
            spi_points1: child_i32(node, "spi_points1"),
            agi_points1: child_i32(node, "agi_points1"),
            max_hp_points: child_i32(node, "max_hp_points"),
            max_sp_points: child_i32(node, "max_sp_points"),
            atk_points2: child_i32(node, "atk_points2"),
            def_points2: child_i32(node, "def_points2"),
            spi_points2: child_i32(node, "spi_points2"),
            agi_points2: child_i32(node, "agi_points2"),
            two_handed: child_bool(node, "two_handed"),
            sp_cost: child_i32(node, "sp_cost"),
            hit: child_i32(node, "hit"),
            critical_hit: child_i32(node, "critical_hit"),
            animation_id: child_i32(node, "animation_id")
                .and_then(|value| u32::try_from(value).ok()),
            weapon_animation: child_i32_with_default(node, "weapon_animation", -1),
            state_chance: child_i32(node, "state_chance"),
            prevent_critical: child_bool(node, "prevent_critical"),
            raise_evasion: child_bool(node, "raise_evasion"),
            half_sp_cost: child_bool(node, "half_sp_cost"),
            no_terrain_damage: child_bool(node, "no_terrain_damage"),
            cursed: child_bool(node, "cursed"),
            reverse_state_effect: child_bool(node, "reverse_state_effect"),
            skill_id: child_i32(node, "skill_id").and_then(|value| u32::try_from(value).ok()),
            switch_id: child_i32(node, "switch_id").and_then(|value| u32::try_from(value).ok()),
            recover_hp: child_i32(node, "recover_hp"),
            recover_hp_rate: child_i32(node, "recover_hp_rate"),
            recover_sp: child_i32(node, "recover_sp"),
            recover_sp_rate: child_i32(node, "recover_sp_rate"),
            occasion_field1: child_bool(node, "occasion_field1"),
            occasion_field: child_bool(node, "occasion_field2"),
            occasion_battle: child_bool(node, "occasion_battle"),
            actor_set,
            class_set,
            state_set,
            attribute_set,
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Enemy"))
    {
        let Some(id) = database_record_id(node, "enemy", report) else {
            continue;
        };
        let actions: Vec<EnemyActionInfo> = node
            .descendants()
            .filter(|child| child.has_tag_name("EnemyAction"))
            .enumerate()
            .map(|(idx, action)| {
                let action_id = action
                    .attribute("id")
                    .and_then(|raw| raw.parse::<u32>().ok())
                    .unwrap_or((idx + 1) as u32);
                EnemyActionInfo {
                    id: action_id,
                    kind: child_i32(action, "kind"),
                    basic: child_i32(action, "basic"),
                    skill_id: child_i32(action, "skill_id"),
                    enemy_id: child_i32(action, "enemy_id"),
                    condition_type: child_i32(action, "condition_type"),
                    condition_param1: child_i32(action, "condition_param1"),
                    condition_param2: child_i32(action, "condition_param2"),
                    switch_id: child_i32(action, "switch_id"),
                    switch_on: child_bool(action, "switch_on"),
                    switch_on_id: child_i32(action, "switch_on_id"),
                    switch_off: child_bool(action, "switch_off"),
                    switch_off_id: child_i32(action, "switch_off_id"),
                    rating: child_i32(action, "rating"),
                }
            })
            .collect();
        report.enemies.push(EnemyInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            battler_name: child_text(node, "battler_name"),
            battler_hue: child_i32(node, "battler_hue"),
            max_hp: child_i32(node, "max_hp"),
            max_sp: child_i32(node, "max_sp"),
            attack: child_i32(node, "attack"),
            defense: child_i32(node, "defense"),
            spirit: child_i32(node, "spirit"),
            agility: child_i32(node, "agility"),
            transparent: child_bool(node, "transparent"),
            exp: child_i32(node, "exp"),
            gold: child_i32(node, "gold"),
            drop_id: child_i32(node, "drop_id"),
            drop_prob: child_i32(node, "drop_prob"),
            critical_hit: child_bool(node, "critical_hit"),
            critical_hit_chance: child_i32(node, "critical_hit_chance"),
            miss: child_bool(node, "miss"),
            levitate: child_bool(node, "levitate"),
            state_ranks: child_i32_list(node, "state_ranks").unwrap_or_default(),
            attribute_ranks: child_i32_list(node, "attribute_ranks").unwrap_or_default(),
            action_count: actions.len(),
            actions,
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Terrain"))
    {
        if let Some(id) = database_record_id(node, "terrain", report) {
            report.terrains.push(TerrainInfo {
                id,
                name: child_text(node, "name").unwrap_or_default(),
            });
        }
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Troop"))
    {
        let Some(id) = database_record_id(node, "troop", report) else {
            continue;
        };
        let members: Vec<TroopMemberInfo> = node
            .descendants()
            .filter(|child| child.has_tag_name("TroopMember"))
            .enumerate()
            .map(|(idx, member)| TroopMemberInfo {
                id: member
                    .attribute("id")
                    .and_then(|raw| raw.parse::<u32>().ok())
                    .unwrap_or((idx + 1) as u32),
                enemy_id: child_i32(member, "enemy_id"),
                x: child_i32(member, "x"),
                y: child_i32(member, "y"),
                invisible: child_bool(member, "invisible"),
            })
            .collect();
        let pages: Vec<TroopPageInfo> = node
            .descendants()
            .filter(|child| child.has_tag_name("TroopPage"))
            .enumerate()
            .map(|(idx, page)| {
                let condition = page
                    .descendants()
                    .find(|child| child.has_tag_name("TroopPageCondition"))
                    .map(|cond| {
                        let flags = cond
                            .descendants()
                            .find(|child| child.has_tag_name("TroopPageCondition_Flags"));
                        let flag =
                            |tag: &str| flags.and_then(|f| child_bool(f, tag)).unwrap_or(false);
                        TroopPageConditionInfo {
                            switch_a: flag("switch_a"),
                            switch_b: flag("switch_b"),
                            variable: flag("variable"),
                            turn: flag("turn"),
                            fatigue: flag("fatigue"),
                            enemy_hp: flag("enemy_hp"),
                            actor_hp: flag("actor_hp"),
                            turn_enemy: flag("turn_enemy"),
                            turn_actor: flag("turn_actor"),
                            command_actor: flag("command_actor"),
                            switch_a_id: child_i32(cond, "switch_a_id"),
                            switch_b_id: child_i32(cond, "switch_b_id"),
                            variable_id: child_i32(cond, "variable_id"),
                            variable_value: child_i32(cond, "variable_value"),
                            turn_a: child_i32(cond, "turn_a"),
                            turn_b: child_i32(cond, "turn_b"),
                            fatigue_min: child_i32(cond, "fatigue_min"),
                            fatigue_max: child_i32(cond, "fatigue_max"),
                            enemy_id: child_i32(cond, "enemy_id"),
                            enemy_hp_min: child_i32(cond, "enemy_hp_min"),
                            enemy_hp_max: child_i32(cond, "enemy_hp_max"),
                            actor_id: child_i32(cond, "actor_id"),
                            actor_hp_min: child_i32(cond, "actor_hp_min"),
                            actor_hp_max: child_i32(cond, "actor_hp_max"),
                            turn_enemy_id: child_i32(cond, "turn_enemy_id"),
                            turn_enemy_a: child_i32(cond, "turn_enemy_a"),
                            turn_enemy_b: child_i32(cond, "turn_enemy_b"),
                            turn_actor_id: child_i32(cond, "turn_actor_id"),
                            turn_actor_a: child_i32(cond, "turn_actor_a"),
                            turn_actor_b: child_i32(cond, "turn_actor_b"),
                            command_actor_id: child_i32(cond, "command_actor_id"),
                            command_id: child_i32(cond, "command_id"),
                        }
                    });
                let commands: Vec<TroopPageCommandInfo> = page
                    .descendants()
                    .filter(|child| child.has_tag_name("EventCommand"))
                    .map(|cmd| TroopPageCommandInfo {
                        code: child_i32(cmd, "code").unwrap_or(0),
                        indent: child_i32(cmd, "indent").unwrap_or(0),
                        string: child_text(cmd, "string").unwrap_or_default(),
                        parameters: child_i32_list(cmd, "parameters").unwrap_or_default(),
                    })
                    .collect();
                TroopPageInfo {
                    id: page
                        .attribute("id")
                        .and_then(|raw| raw.parse::<u32>().ok())
                        .unwrap_or((idx + 1) as u32),
                    condition,
                    command_count: commands.len(),
                    commands,
                }
            })
            .collect();
        report.troops.push(TroopInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            auto_alignment: child_bool(node, "auto_alignment"),
            appear_randomly: child_bool(node, "appear_randomly"),
            terrain_set: child_bitset(node, "terrain_set").unwrap_or_default(),
            member_count: members.len(),
            members,
            page_count: pages.len(),
            pages,
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Attribute"))
    {
        let Some(id) = database_record_id(node, "attribute", report) else {
            continue;
        };
        report.attributes.push(AttributeInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            attribute_type: child_i32(node, "type"),
            a_rate: child_i32(node, "a_rate"),
            b_rate: child_i32(node, "b_rate"),
            c_rate: child_i32(node, "c_rate"),
            d_rate: child_i32(node, "d_rate"),
            e_rate: child_i32(node, "e_rate"),
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("State"))
    {
        let Some(id) = database_record_id(node, "state", report) else {
            continue;
        };
        report.states.push(StateInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            state_type: child_i32(node, "type"),
            color: child_i32(node, "color"),
            priority: child_i32(node, "priority"),
            restriction: child_i32(node, "restriction"),
            persistence: child_i32(node, "persistence"),
            a_rate: child_i32(node, "a_rate"),
            b_rate: child_i32(node, "b_rate"),
            c_rate: child_i32(node, "c_rate"),
            d_rate: child_i32(node, "d_rate"),
            e_rate: child_i32(node, "e_rate"),
            hold_turn: child_i32(node, "hold_turn"),
            auto_release_prob: child_i32(node, "auto_release_prob"),
            release_by_damage: child_i32(node, "release_by_damage"),
            affect_type: child_i32(node, "affect_type"),
            affect_attack: child_bool(node, "affect_attack"),
            affect_defense: child_bool(node, "affect_defense"),
            affect_spirit: child_bool(node, "affect_spirit"),
            affect_agility: child_bool(node, "affect_agility"),
            reduce_hit_ratio: child_i32(node, "reduce_hit_ratio"),
            avoid_attacks: child_bool(node, "avoid_attacks"),
            reflect_magic: child_bool(node, "reflect_magic"),
            cursed: child_bool(node, "cursed"),
            battler_animation_id: child_i32(node, "battler_animation_id")
                .and_then(|v| u32::try_from(v).ok()),
            restrict_skill: child_bool(node, "restrict_skill"),
            restrict_skill_level: child_i32(node, "restrict_skill_level"),
            restrict_magic: child_bool(node, "restrict_magic"),
            restrict_magic_level: child_i32(node, "restrict_magic_level"),
            hp_change_type: child_i32(node, "hp_change_type"),
            sp_change_type: child_i32(node, "sp_change_type"),
            message_actor: child_text(node, "message_actor"),
            message_enemy: child_text(node, "message_enemy"),
            message_already: child_text(node, "message_already"),
            message_affected: child_text(node, "message_affected"),
            message_recovery: child_text(node, "message_recovery"),
            hp_change_max: child_i32(node, "hp_change_max"),
            hp_change_val: child_i32(node, "hp_change_val"),
            hp_change_map_steps: child_i32(node, "hp_change_map_steps"),
            hp_change_map_val: child_i32(node, "hp_change_map_val"),
            sp_change_max: child_i32(node, "sp_change_max"),
            sp_change_val: child_i32(node, "sp_change_val"),
            sp_change_map_steps: child_i32(node, "sp_change_map_steps"),
            sp_change_map_val: child_i32(node, "sp_change_map_val"),
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Animation"))
    {
        let Some(id) = database_record_id(node, "animation", report) else {
            continue;
        };
        let frames = node
            .descendants()
            .filter(|child| child.has_tag_name("AnimationFrame"))
            .map(|frame| AnimationFrameInfo {
                id: frame.attribute("id").and_then(parse_id),
                cells: frame
                    .descendants()
                    .filter(|child| child.has_tag_name("AnimationCellData"))
                    .map(|cell| AnimationCellDataInfo {
                        id: cell.attribute("id").and_then(parse_id),
                        valid: child_i32_with_default(cell, "valid", 1),
                        cell_id: child_i32_with_default(cell, "cell_id", 0),
                        x: child_i32_with_default(cell, "x", 0),
                        y: child_i32_with_default(cell, "y", 0),
                        zoom: child_i32_with_default(cell, "zoom", 100),
                        tone_red: child_i32_with_default(cell, "tone_red", 100),
                        tone_green: child_i32_with_default(cell, "tone_green", 100),
                        tone_blue: child_i32_with_default(cell, "tone_blue", 100),
                        tone_gray: child_i32_with_default(cell, "tone_gray", 100),
                        transparency: child_i32_with_default(cell, "transparency", 0),
                    })
                    .collect(),
            })
            .collect::<Vec<_>>();
        let timings = node
            .descendants()
            .filter(|child| child.has_tag_name("AnimationTiming"))
            .map(|timing| {
                let sound_node = timing
                    .children()
                    .find(|c| c.has_tag_name("se"))
                    .and_then(|se| se.children().find(|c| c.has_tag_name("Sound")));
                AnimationTimingInfo {
                    id: timing.attribute("id").and_then(parse_id),
                    frame: child_i32_with_default(timing, "frame", 0),
                    se_name: sound_node.and_then(|s| child_text(s, "name")),
                    se_volume: sound_node.and_then(|s| child_i32_with_default(s, "volume", 100)),
                    se_tempo: sound_node.and_then(|s| child_i32_with_default(s, "tempo", 100)),
                    se_balance: sound_node.and_then(|s| child_i32_with_default(s, "balance", 50)),
                    flash_scope: child_i32_with_default(timing, "flash_scope", 0),
                    flash_red: child_i32_with_default(timing, "flash_red", 31),
                    flash_green: child_i32_with_default(timing, "flash_green", 31),
                    flash_blue: child_i32_with_default(timing, "flash_blue", 31),
                    flash_power: child_i32_with_default(timing, "flash_power", 31),
                    screen_shake: child_i32_with_default(timing, "screen_shake", 0),
                }
            })
            .collect::<Vec<_>>();
        report.animation_frames.insert(id, frames.clone());
        report.animation_timings.insert(id, timings.clone());
        report.animations.push(AnimationInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            animation_name: child_text(node, "animation_name"),
            large: child_bool(node, "large"),
            scope: child_i32(node, "scope"),
            position: child_i32(node, "position"),
            frame_count: frames.len(),
            timing_count: timings.len(),
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("BattlerAnimation"))
    {
        let Some(id) = database_record_id(node, "battler animation", report) else {
            continue;
        };
        report.battler_animations.push(BattlerAnimationInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            speed: child_i32(node, "speed"),
            pose_count: node
                .descendants()
                .filter(|child| child.has_tag_name("BattlerAnimationPose"))
                .count(),
            weapon_count: node
                .descendants()
                .filter(|child| child.has_tag_name("BattlerAnimationWeapon"))
                .count(),
            poses: node
                .descendants()
                .filter(|child| child.has_tag_name("BattlerAnimationPose"))
                .map(|pose| BattlerAnimationPoseInfo {
                    id: pose.attribute("id").and_then(parse_id),
                    name: child_text(pose, "name"),
                    battler_name: child_text(pose, "battler_name"),
                    battler_index: child_i32_with_default(pose, "battler_index", 0),
                    animation_type: child_i32_with_default(pose, "animation_type", 0),
                    battle_animation_id: child_i32_with_default(pose, "battle_animation_id", 1),
                })
                .collect(),
            weapons: node
                .descendants()
                .filter(|child| child.has_tag_name("BattlerAnimationWeapon"))
                .map(|weapon| BattlerAnimationWeaponInfo {
                    id: weapon.attribute("id").and_then(parse_id),
                    name: child_text(weapon, "name"),
                    weapon_name: child_text(weapon, "weapon_name"),
                    weapon_index: child_i32_with_default(weapon, "weapon_index", 0),
                })
                .collect(),
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Switch"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "switch_id_missing",
                "Um switch em RPG_RT.ldb não tem ID válido.",
            );
            continue;
        };
        report.switches.push(SwitchInfo {
            id,
            name: child_text(node, "name"),
        });
    }

    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Variable"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "variable_id_missing",
                "Uma variável em RPG_RT.ldb não tem ID válido.",
            );
            continue;
        };
        report.variables.push(VariableInfo {
            id,
            name: child_text(node, "name"),
        });
    }

    collect_references(document.root_element(), "RPG_RT.ldb", report);
    collect_state_usage(
        document.root_element(),
        "RPG_RT.ldb",
        report,
        StateUsageKind::Switch,
    );
    collect_state_usage(
        document.root_element(),
        "RPG_RT.ldb",
        report,
        StateUsageKind::Variable,
    );
}

fn parse_starting_party(document: &roxmltree::Document<'_>, report: &mut InspectReport) {
    let Some(system) = document
        .descendants()
        .find(|node| node.has_tag_name("System"))
    else {
        report.starting_party_actor_ids = vec![1];
        return;
    };
    let Some(party) = system
        .children()
        .find(|node| node.is_element() && node.has_tag_name("party"))
    else {
        // liblcf's RM2K3 default when the field is absent is the first actor.
        report.starting_party_actor_ids = vec![1];
        return;
    };
    let raw = party.text().unwrap_or_default().trim();
    if raw.is_empty() {
        report.starting_party_actor_ids.clear();
        return;
    }
    let parsed = raw
        .split_whitespace()
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>();
    let Ok(parsed) = parsed else {
        error(
            report,
            "starting_party_invalid",
            "A lista de atores da formação inicial contém um ID inválido.",
        );
        return;
    };
    if parsed.iter().any(|id| *id <= 0) {
        error(
            report,
            "starting_party_invalid",
            "A lista de atores da formação inicial contém um ID não positivo.",
        );
        return;
    }
    report.starting_party_actor_ids = parsed.into_iter().map(|id| id as u32).collect();
}

fn database_record_id(
    node: roxmltree::Node<'_, '_>,
    category: &str,
    report: &mut InspectReport,
) -> Option<u32> {
    node.attribute("id").and_then(parse_id).or_else(|| {
        error(
            report,
            "database_record_id_missing",
            &format!("Um registro de {category} em RPG_RT.ldb não tem ID válido."),
        );
        None
    })
}

fn parse_chipsets(document: &roxmltree::Document<'_>, report: &mut InspectReport) {
    for node in document
        .descendants()
        .filter(|child| child.has_tag_name("Chipset"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            continue;
        };
        let mut chipset = ChipsetPassability {
            name: child_text(node, "chipset_name"),
            ..ChipsetPassability::default()
        };
        chipset.lower =
            parse_passability_masks(node, "passable_data_lower", 162, &mut chipset.diagnostics);
        chipset.upper =
            parse_passability_masks(node, "passable_data_upper", 144, &mut chipset.diagnostics);
        if report.passability.chipsets.insert(id, chipset).is_some() {
            // The semantic validator separately reports duplicate IDs. Do not pick a
            // seemingly authoritative duplicate for passability analysis.
            if let Some(duplicate) = report.passability.chipsets.get_mut(&id) {
                duplicate.lower = None;
                duplicate.upper = None;
                duplicate
                    .diagnostics
                    .push(format!("O ChipSet {id} aparece mais de uma vez."));
            }
        }
    }
}

fn parse_passability_masks(
    node: roxmltree::Node<'_, '_>,
    field: &str,
    expected_len: usize,
    diagnostics: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let Some(text) = child_text(node, field) else {
        diagnostics.push(format!("O campo <{field}> não está presente."));
        return None;
    };
    let mut values = Vec::new();
    for value in text.split_whitespace() {
        let Ok(value) = value.parse::<u32>() else {
            diagnostics.push(format!(
                "O campo <{field}> contém um valor que não é inteiro."
            ));
            return None;
        };
        let Ok(value) = u8::try_from(value) else {
            diagnostics.push(format!(
                "O campo <{field}> contém uma máscara fora do intervalo u8."
            ));
            return None;
        };
        if value & !0x7f != 0 {
            diagnostics.push(format!(
                "O campo <{field}> contém bits de passagem desconhecidos."
            ));
            return None;
        }
        values.push(value);
        if values.len() > expected_len {
            diagnostics.push(format!(
                "O campo <{field}> contém mais de {expected_len} entradas."
            ));
            return None;
        }
    }
    if values.len() != expected_len {
        diagnostics.push(format!(
            "O campo <{field}> contém {} entradas; eram esperadas {expected_len}.",
            values.len()
        ));
        return None;
    }
    Some(values)
}

fn parse_map_events(path: &Path, map_id: u32, report: &mut InspectReport) {
    let Some(contents) = read_xml(path, report) else {
        mark_map_events_incomplete(report, map_id);
        return;
    };
    let Some(document) = parse_document(&contents, path, report) else {
        mark_map_events_incomplete(report, map_id);
        return;
    };
    parse_map_dimensions_document(&document, map_id, report);
    parse_map_events_document(&document, map_id, report);
}

fn mark_map_events_incomplete(report: &mut InspectReport, map_id: u32) {
    report
        .passability
        .maps
        .entry(map_id)
        .or_default()
        .events_incomplete = true;
}

fn parse_map_dimensions_document(
    document: &roxmltree::Document<'_>,
    map_id: u32,
    report: &mut InspectReport,
) {
    let Some(index) = report
        .maps
        .iter()
        .position(|map| map.id == map_id && map.node_type == MapNodeType::Map)
    else {
        return;
    };
    let Some(map_node) = document.descendants().find(|node| node.has_tag_name("Map")) else {
        warning(
            report,
            "map_dimensions_unavailable",
            &format!("As dimensões do mapa {map_id} não estão presentes no LMU convertido."),
        );
        return;
    };
    let width = child_i32(map_node, "width")
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0);
    let height = child_i32(map_node, "height")
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0);
    match (width, height) {
        (Some(width), Some(height)) => {
            report.maps[index].width = Some(width);
            report.maps[index].height = Some(height);
        }
        _ => warning(
            report,
            "map_dimensions_unavailable",
            &format!("O LMU do mapa {map_id} não contém largura e altura positivas válidas."),
        ),
    }
}

fn parse_map_events_document(
    document: &roxmltree::Document<'_>,
    map_id: u32,
    report: &mut InspectReport,
) {
    parse_map_passability_document(document, map_id, report);
    collect_references(
        document.root_element(),
        &format!("Map{:04}.lmu", map_id),
        report,
    );
    collect_state_usage(
        document.root_element(),
        &format!("Map{:04}.lmu", map_id),
        report,
        StateUsageKind::Variable,
    );
    collect_state_usage(
        document.root_element(),
        &format!("Map{:04}.lmu", map_id),
        report,
        StateUsageKind::Switch,
    );
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Event"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "event_id_missing",
                &format!("Um evento no mapa {map_id} não tem ID válido."),
            );
            mark_map_events_incomplete(report, map_id);
            continue;
        };
        let page_details = node
            .descendants()
            .filter(|child| child.has_tag_name("EventPage"))
            .map(parse_event_page)
            .collect::<Vec<_>>();
        let pages = page_details.len();
        let commands = node
            .descendants()
            .filter(|child| child.has_tag_name("EventCommand"))
            .count();
        report.events.push(EventInfo {
            map_id,
            id,
            name: child_text(node, "name").unwrap_or_default(),
            x: child_text(node, "x").and_then(|value| value.parse().ok()),
            y: child_text(node, "y").and_then(|value| value.parse().ok()),
            pages,
            commands,
            page_details,
        });
    }
}

fn parse_map_passability_document(
    document: &roxmltree::Document<'_>,
    map_id: u32,
    report: &mut InspectReport,
) {
    const MAX_PASSABILITY_CELLS: usize = 1_000_000;
    let geometry = report.passability.maps.entry(map_id).or_default();
    let Some(map_node) = document.descendants().find(|node| node.has_tag_name("Map")) else {
        geometry
            .diagnostics
            .push("O LMU convertido não contém <Map>.".to_owned());
        return;
    };
    geometry.width = child_i32(map_node, "width")
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0);
    geometry.height = child_i32(map_node, "height")
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0);
    geometry.chipset_id =
        child_i32(map_node, "chipset_id").and_then(|value| u32::try_from(value).ok());
    geometry.scroll_type = child_i32(map_node, "scroll_type");

    let cell_count = geometry.width.and_then(|width| {
        geometry.height.and_then(|height| {
            usize::try_from(width)
                .ok()?
                .checked_mul(usize::try_from(height).ok()?)
        })
    });
    if !cell_count.is_some_and(|count| count > 0 && count <= MAX_PASSABILITY_CELLS) {
        geometry.diagnostics.push(format!(
            "As dimensões do mapa não são positivas ou excedem {MAX_PASSABILITY_CELLS} células."
        ));
        return;
    }
    let cell_count = cell_count.expect("validated cell count");
    geometry.lower_layer = parse_tile_layer(
        map_node,
        "lower_layer",
        cell_count,
        &mut geometry.diagnostics,
    );
    geometry.upper_layer = parse_tile_layer(
        map_node,
        "upper_layer",
        cell_count,
        &mut geometry.diagnostics,
    );
    if !matches!(geometry.scroll_type, Some(0..=3)) {
        geometry
            .diagnostics
            .push("O scroll_type do mapa está ausente ou fora dos valores conhecidos.".to_owned());
    }
}

fn parse_tile_layer(
    map_node: roxmltree::Node<'_, '_>,
    field: &str,
    expected_len: usize,
    diagnostics: &mut Vec<String>,
) -> Option<Vec<u32>> {
    let Some(text) = child_text(map_node, field) else {
        diagnostics.push(format!("A camada <{field}> não está presente."));
        return None;
    };
    let mut values = Vec::with_capacity(expected_len);
    for value in text.split_whitespace() {
        let Ok(value) = value.parse::<u32>() else {
            diagnostics.push(format!("A camada <{field}> contém um ID inválido."));
            return None;
        };
        values.push(value);
        if values.len() > expected_len {
            diagnostics.push(format!(
                "A camada <{field}> excede a quantidade de {expected_len} células."
            ));
            return None;
        }
    }
    if values.len() != expected_len {
        diagnostics.push(format!(
            "A camada <{field}> tem {} células; eram esperadas {expected_len}.",
            values.len()
        ));
        return None;
    }
    Some(values)
}

fn parse_actor_parameters(node: roxmltree::Node<'_, '_>) -> ActorParametersInfo {
    ActorParametersInfo {
        max_hp: child_i32_list(node, "maxhp"),
        max_sp: child_i32_list(node, "maxsp"),
        attack: child_i32_list(node, "attack"),
        defense: child_i32_list(node, "defense"),
        spirit: child_i32_list(node, "spirit"),
        agility: child_i32_list(node, "agility"),
    }
}

fn parse_actor_equipment(node: roxmltree::Node<'_, '_>) -> ActorEquipmentInfo {
    ActorEquipmentInfo {
        weapon_id: child_i32(node, "weapon_id"),
        shield_id: child_i32(node, "shield_id"),
        armor_id: child_i32(node, "armor_id"),
        helmet_id: child_i32(node, "helmet_id"),
        accessory_id: child_i32(node, "accessory_id"),
    }
}

fn parse_actor_skill(node: roxmltree::Node<'_, '_>) -> ActorSkillInfo {
    ActorSkillInfo {
        id: node.attribute("id").and_then(parse_id),
        level: child_i32(node, "level"),
        skill_id: child_i32(node, "skill_id").and_then(|value| u32::try_from(value).ok()),
    }
}

fn parse_event_page(page: roxmltree::Node<'_, '_>) -> EventPageInfo {
    let graphic = EventPageGraphicInfo {
        tile_id: child_i32(page, "tile_id"),
        character_name: child_text(page, "character_name"),
        character_index: child_i32(page, "character_index"),
        character_direction: coded_value(
            child_i32(page, "character_direction"),
            0,
            &["up", "right", "down", "left"],
        ),
        character_pattern: child_i32(page, "character_pattern"),
        translucent: child_bool(page, "translucent"),
    };
    let movement = EventPageMovementInfo {
        move_type: coded_value(
            child_i32(page, "move_type"),
            0,
            &[
                "stationary",
                "random",
                "vertical",
                "horizontal",
                "toward",
                "away",
                "custom",
            ],
        ),
        move_frequency: child_i32(page, "move_frequency"),
        move_speed: coded_value(
            child_i32(page, "move_speed"),
            1,
            &["eighth", "quarter", "half", "normal", "double", "fourfold"],
        ),
        route: parse_move_route(page),
    };
    EventPageInfo {
        id: page.attribute("id").and_then(parse_id),
        condition: parse_event_page_condition(page),
        graphic,
        movement,
        trigger: coded_value(
            child_i32(page, "trigger"),
            0,
            &["action", "touched", "collision", "auto_start", "parallel"],
        ),
        layer: coded_value(child_i32(page, "layer"), 0, &["below", "same", "above"]),
        overlap_forbidden: child_bool(page, "overlap_forbidden"),
        animation_type: coded_value(
            child_i32(page, "animation_type"),
            0,
            &[
                "non_continuous",
                "continuous",
                "fixed_non_continuous",
                "fixed_continuous",
                "fixed_graphic",
                "spin",
                "step_frame_fix",
            ],
        ),
        commands: page
            .descendants()
            .filter(|child| child.has_tag_name("EventCommand"))
            .map(parse_event_command)
            .collect(),
    }
}

fn parse_event_page_condition(page: roxmltree::Node<'_, '_>) -> Option<EventPageConditionInfo> {
    let condition = page
        .descendants()
        .find(|child| child.has_tag_name("EventPageCondition"))?;
    let flags = condition
        .descendants()
        .find(|child| child.has_tag_name("EventPageCondition_Flags"));
    let active = |name| flags.and_then(|flags| child_bool(flags, name));
    let switch_a = active("switch_a");
    let switch_b = active("switch_b");
    let variable = active("variable");
    let item = active("item");
    let actor = active("actor");
    let timer = active("timer");
    let timer2 = active("timer2");
    let variable_active = variable == Some(true);

    Some(EventPageConditionInfo {
        flags_present: flags.is_some(),
        switch_a,
        switch_a_id: (switch_a == Some(true))
            .then(|| child_i32(condition, "switch_a_id"))
            .flatten()
            .and_then(|value| u32::try_from(value).ok()),
        switch_b,
        switch_b_id: (switch_b == Some(true))
            .then(|| child_i32(condition, "switch_b_id"))
            .flatten()
            .and_then(|value| u32::try_from(value).ok()),
        variable,
        variable_id: variable_active
            .then(|| child_i32(condition, "variable_id"))
            .flatten()
            .and_then(|value| u32::try_from(value).ok()),
        variable_value: variable_active
            .then(|| child_i32(condition, "variable_value"))
            .flatten(),
        variable_comparison: variable_active
            .then(|| {
                coded_value(
                    child_i32(condition, "compare_operator"),
                    0,
                    &[
                        "equal",
                        "greater_equal",
                        "less_equal",
                        "greater",
                        "less",
                        "not_equal",
                    ],
                )
            })
            .flatten(),
        item,
        item_id: (item == Some(true))
            .then(|| child_i32(condition, "item_id"))
            .flatten()
            .and_then(|value| u32::try_from(value).ok()),
        actor,
        actor_id: (actor == Some(true))
            .then(|| child_i32(condition, "actor_id"))
            .flatten()
            .and_then(|value| u32::try_from(value).ok()),
        timer,
        timer_sec: (timer == Some(true))
            .then(|| child_i32(condition, "timer_sec"))
            .flatten(),
        timer2,
        timer2_sec: (timer2 == Some(true))
            .then(|| child_i32(condition, "timer2_sec"))
            .flatten(),
    })
}

fn parse_move_route(page: roxmltree::Node<'_, '_>) -> Option<MoveRouteInfo> {
    let route = page
        .descendants()
        .find(|child| child.has_tag_name("MoveRoute"))?;
    Some(MoveRouteInfo {
        repeat: child_bool(route, "repeat"),
        skippable: child_bool(route, "skippable"),
        commands: route
            .descendants()
            .filter(|child| child.has_tag_name("MoveCommand"))
            .map(|command| MoveCommandInfo {
                code: child_i32(command, "command_id"),
                parameter_string: raw_child_text(command, "parameter_string"),
                parameter_a: child_i32(command, "parameter_a"),
                parameter_b: child_i32(command, "parameter_b"),
                parameter_c: child_i32(command, "parameter_c"),
            })
            .collect(),
    })
}

fn parse_event_command(command: roxmltree::Node<'_, '_>) -> EventCommandInfo {
    EventCommandInfo {
        code: child_text(command, "code").and_then(|value| parse_id(&value)),
        indent: child_text(command, "indent").and_then(|value| parse_id(&value)),
        text: raw_child_text(command, "string"),
        parameters: raw_child_text(command, "parameters"),
    }
}

const MAX_STATE_USAGE_REFERENCES_PER_ID: usize = 20;

fn collect_state_usage(
    root: roxmltree::Node<'_, '_>,
    source: &str,
    report: &mut InspectReport,
    kind: StateUsageKind,
) {
    let (known_ids, noun) = match kind {
        StateUsageKind::Switch => (
            report
                .switches
                .iter()
                .map(|record| record.id)
                .collect::<BTreeSet<_>>(),
            "switch",
        ),
        StateUsageKind::Variable => (
            report
                .variables
                .iter()
                .map(|record| record.id)
                .collect::<BTreeSet<_>>(),
            "variable",
        ),
    };
    state_usage_scan_mut(report, kind)
        .scanned_sources
        .insert(source.to_owned());

    for condition in root
        .descendants()
        .filter(|node| node.has_tag_name("EventPageCondition"))
    {
        let flags = condition
            .descendants()
            .find(|node| node.has_tag_name("EventPageCondition_Flags"));
        let Some(flags) = flags else {
            mark_state_usage_incomplete(report, kind, "page_condition_flags_missing");
            continue;
        };
        let condition_fields: &[(&str, &str)] = match kind {
            StateUsageKind::Switch => &[("switch_a", "switch_a_id"), ("switch_b", "switch_b_id")],
            StateUsageKind::Variable => &[("variable", "variable_id")],
        };
        for (flag_name, id_name) in condition_fields {
            if child_bool(flags, flag_name) != Some(true) {
                continue;
            }
            let id = child_i32(condition, id_name)
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| *id > 0);
            let Some(id) = id else {
                mark_state_usage_incomplete(
                    report,
                    kind,
                    &format!("page_condition_{noun}_id_invalid"),
                );
                continue;
            };
            if !known_ids.contains(&id) {
                mark_state_usage_incomplete(
                    report,
                    kind,
                    &format!("page_condition_{noun}_id_missing"),
                );
            }
            add_state_usage_mention(
                report,
                kind,
                id,
                state_usage_mention(condition, source, None, None, "page_condition"),
            );
        }
    }

    if matches!(kind, StateUsageKind::Switch) {
        for field in root.descendants().filter(|node| {
            node.is_element()
                && matches!(
                    node.tag_name().name(),
                    "switch_id" | "switch_a_id" | "switch_b_id" | "switch_on_id" | "switch_off_id"
                )
                && !node
                    .ancestors()
                    .any(|ancestor| ancestor.has_tag_name("EventPageCondition"))
        }) {
            let id = field
                .text()
                .and_then(|text| text.trim().parse::<i64>().ok())
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| *id > 0);
            let Some(id) = id else {
                mark_state_usage_incomplete(report, kind, "database_switch_id_invalid");
                continue;
            };
            if !known_ids.contains(&id) {
                mark_state_usage_incomplete(report, kind, "database_switch_id_missing");
            }
            add_state_usage_mention(
                report,
                kind,
                id,
                state_usage_mention(field, source, None, None, "database_switch_field_match"),
            );
        }
    }

    for command in root
        .descendants()
        .filter(|node| node.has_tag_name("EventCommand"))
    {
        let command_code = child_text(command, "code").and_then(|code| code.parse::<u32>().ok());
        if command_code.is_none() {
            mark_state_usage_incomplete(report, kind, "event_command_code_invalid");
        }
        if let Some(parameters) = raw_child_text(command, "parameters") {
            for (parameter_index, token) in parameters.split_whitespace().enumerate() {
                let Ok(value) = token.parse::<i64>() else {
                    mark_state_usage_incomplete(
                        report,
                        kind,
                        "event_command_parameters_not_numeric",
                    );
                    continue;
                };
                let Ok(id) = u32::try_from(value) else {
                    continue;
                };
                if id == 0 || !known_ids.contains(&id) {
                    continue;
                }
                add_state_usage_mention(
                    report,
                    kind,
                    id,
                    state_usage_mention(
                        command,
                        source,
                        command_code,
                        Some(parameter_index),
                        "possible_numeric_parameter_match",
                    ),
                );
            }
        }
        if let (StateUsageKind::Variable, Some(text)) = (kind, raw_child_text(command, "string")) {
            let (variable_ids, escapes_complete) = variable_escape_ids(&text);
            if !escapes_complete {
                mark_state_usage_incomplete(report, kind, "variable_text_escape_invalid");
            }
            for variable_id in variable_ids {
                if !known_ids.contains(&variable_id) {
                    mark_state_usage_incomplete(report, kind, "variable_text_escape_id_missing");
                }
                add_state_usage_mention(
                    report,
                    kind,
                    variable_id,
                    state_usage_mention(
                        command,
                        source,
                        command_code,
                        None,
                        "variable_text_escape",
                    ),
                );
            }
        }
    }
}

fn add_state_usage_mention(
    report: &mut InspectReport,
    kind: StateUsageKind,
    id: u32,
    mention: StateUsageMention,
) {
    let record = state_usage_scan_mut(report, kind)
        .by_id
        .entry(id)
        .or_default();
    record.mention_count = record.mention_count.saturating_add(1);
    if record.references.len() < MAX_STATE_USAGE_REFERENCES_PER_ID {
        record.references.push(mention);
    }
}

fn state_usage_scan_mut(report: &mut InspectReport, kind: StateUsageKind) -> &mut StateUsageScan {
    match kind {
        StateUsageKind::Switch => &mut report.switch_usage_scan,
        StateUsageKind::Variable => &mut report.variable_usage_scan,
    }
}

fn mark_state_usage_incomplete(report: &mut InspectReport, kind: StateUsageKind, diagnostic: &str) {
    let scan = state_usage_scan_mut(report, kind);
    scan.diagnostics.insert(diagnostic.to_owned());
    scan.parse_complete = false;
}

fn state_usage_mention(
    node: roxmltree::Node<'_, '_>,
    source: &str,
    command_code: Option<u32>,
    parameter_index: Option<usize>,
    match_kind: &str,
) -> StateUsageMention {
    let owner = node.ancestors().find(|ancestor| {
        ["CommonEvent", "Event", "BattleCommand", "Enemy"]
            .iter()
            .any(|tag| ancestor.has_tag_name(*tag))
    });
    let owner_kind = owner
        .map(|owner| owner.tag_name().name().to_owned())
        .unwrap_or_else(|| "unknown".to_owned());
    let owner_id = owner
        .and_then(|owner| owner.attribute("id"))
        .and_then(parse_id);
    let page_id = node
        .ancestors()
        .find(|ancestor| ancestor.has_tag_name("EventPage"))
        .and_then(|page| page.attribute("id"))
        .and_then(parse_id);
    let command_index = node
        .has_tag_name("EventCommand")
        .then(|| {
            node.parent().and_then(|parent| {
                parent
                    .children()
                    .filter(|child| child.has_tag_name("EventCommand"))
                    .position(|child| child == node)
            })
        })
        .flatten();
    StateUsageMention {
        source: source.to_owned(),
        owner_kind,
        owner_id,
        page_id,
        command_index,
        command_code,
        parameter_index,
        match_kind: match_kind.to_owned(),
    }
}

fn variable_escape_ids(text: &str) -> (Vec<u32>, bool) {
    let bytes = text.as_bytes();
    let mut ids = Vec::new();
    let mut complete = true;
    let mut index = 0;
    while index + 2 < bytes.len() {
        if bytes[index] != b'\\'
            || !bytes[index + 1].eq_ignore_ascii_case(&b'v')
            || bytes[index + 2] != b'['
        {
            index += 1;
            continue;
        }
        let start = index + 3;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end == start || end >= bytes.len() || bytes[end] != b']' {
            complete = false;
            index = end.max(index + 1);
            continue;
        }
        match std::str::from_utf8(&bytes[start..end])
            .ok()
            .and_then(|digits| digits.parse::<u32>().ok())
        {
            Some(id) if id > 0 => ids.push(id),
            _ => complete = false,
        }
        index = end + 1;
    }
    (ids, complete)
}

fn map_node_type(code: Option<i32>) -> MapNodeType {
    match code {
        Some(0) => MapNodeType::Root,
        Some(1) => MapNodeType::Map,
        Some(2) => MapNodeType::Area,
        _ => MapNodeType::Unknown,
    }
}

fn coded_value(
    code: Option<i32>,
    first_code: i32,
    names: &[&'static str],
) -> Option<CodedValueInfo> {
    code.map(|code| CodedValueInfo {
        code,
        name: code
            .checked_sub(first_code)
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| names.get(index).copied()),
    })
}

fn collect_references(node: roxmltree::Node<'_, '_>, source: &str, report: &mut InspectReport) {
    for element in node.descendants().filter(|node| node.is_element()) {
        let field = element.tag_name().name();
        if field.ends_with("_name")
            && let Some(value) = element
                .text()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        {
            report.references.push(ResourceReference {
                source: source.to_string(),
                field: field.to_string(),
                value: value.to_string(),
            });
        }
    }
}

fn read_xml(path: &Path, report: &mut InspectReport) -> Option<String> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => {
            error(
                report,
                "converted_file_missing",
                &format!("lcf2xml não produziu {name}."),
            );
            return None;
        }
    };
    if metadata.len() > MAX_INPUT_FILE_BYTES {
        error(
            report,
            "converted_file_too_large",
            &format!("{name} excede o limite de leitura de 256 MiB."),
        );
        return None;
    }
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(_) => {
            error(
                report,
                "xml_encoding_invalid",
                &format!("{name} não está em UTF-8 válido."),
            );
            return None;
        }
    };
    Some(contents)
}

fn parse_document<'a>(
    contents: &'a str,
    path: &Path,
    report: &mut InspectReport,
) -> Option<roxmltree::Document<'a>> {
    match roxmltree::Document::parse(contents) {
        Ok(document) => {
            validate_semantic_values(
                &document,
                &path.file_name().unwrap_or_default().to_string_lossy(),
                report,
            );
            Some(document)
        }
        Err(error_message) => {
            error(
                report,
                "xml_invalid",
                &format!(
                    "{} contém XML inválido: {error_message}.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
            );
            None
        }
    }
}

fn validate_semantic_values(
    document: &roxmltree::Document<'_>,
    source: &str,
    report: &mut InspectReport,
) {
    const SIGNED_INTEGER_FIELDS: &[&str] = &[
        "type",
        "character_index",
        "face_index",
        "initial_level",
        "final_level",
        "maxhp",
        "maxsp",
        "attack",
        "defense",
        "spirit",
        "agility",
        "weapon_id",
        "shield_id",
        "armor_id",
        "helmet_id",
        "accessory_id",
        "level",
        "x",
        "y",
        "variable_value",
        "compare_operator",
        "timer_sec",
        "timer2_sec",
        "character_pattern",
        "move_type",
        "move_frequency",
        "move_speed",
        "trigger",
        "layer",
        "animation_type",
        "command_id",
        "parameter_a",
        "parameter_b",
        "parameter_c",
    ];
    const UNSIGNED_INTEGER_FIELDS: &[&str] = &[
        "parent_map",
        "class_id",
        "skill_id",
        "switch_a_id",
        "switch_b_id",
        "variable_id",
        "item_id",
        "actor_id",
        "code",
        "indent",
    ];
    const INTEGER_LIST_FIELDS: &[&str] =
        &["maxhp", "maxsp", "attack", "defense", "spirit", "agility"];
    const BOOLEAN_FIELDS: &[&str] = &[
        "switch_a",
        "switch_b",
        "variable",
        "item",
        "actor",
        "timer",
        "timer2",
        "translucent",
        "overlap_forbidden",
        "repeat",
        "skippable",
    ];
    const REQUIRED_RECORD_IDS: &[&str] = &[
        "MapInfo",
        "Actor",
        "Class",
        "Skill",
        "Item",
        "Enemy",
        "Troop",
        "State",
        "Animation",
        "Switch",
        "Variable",
        "Event",
    ];

    let mut reported = HashSet::new();
    let mut record_ids = BTreeMap::<String, HashSet<u32>>::new();
    for node in document.descendants().filter(|node| node.is_element()) {
        if node
            .ancestors()
            .any(|ancestor| ancestor.has_tag_name("Terms"))
        {
            continue;
        }
        let field = node.tag_name().name();
        if REQUIRED_RECORD_IDS.contains(&field) {
            let key = format!("record_id_missing:{field}");
            match node.attribute("id").and_then(parse_id) {
                None if reported.insert(key) => error(
                    report,
                    "semantic_record_id_missing",
                    &format!(
                        "{source} contém um registro <{field}> sem ID numérico válido; o registro não pode ser identificado com segurança."
                    ),
                ),
                None => {}
                Some(id)
                    if !record_ids.entry(field.to_string()).or_default().insert(id)
                        && reported.insert(format!("record_id_duplicate:{field}:{id}")) =>
                {
                    error(
                        report,
                        "semantic_record_id_duplicate",
                        &format!("{source} contém IDs duplicados em registros <{field}>."),
                    );
                }
                Some(_) => {}
            }
        } else if let Some(id) = node.attribute("id")
            && parse_id(id).is_none()
            && reported.insert(format!("id:{}", node.tag_name().name()))
        {
            warning(
                report,
                "semantic_id_invalid",
                &format!(
                    "{source} contém um ID inválido em <{}>; o registro foi ignorado pelo modelo semântico.",
                    node.tag_name().name()
                ),
            );
        }
        if (SIGNED_INTEGER_FIELDS.contains(&field) || UNSIGNED_INTEGER_FIELDS.contains(&field))
            && let Some(value) = node.text().map(str::trim).filter(|value| !value.is_empty())
        {
            let valid = if INTEGER_LIST_FIELDS.contains(&field) {
                value
                    .split_whitespace()
                    .all(|part| part.parse::<i32>().is_ok())
            } else if UNSIGNED_INTEGER_FIELDS.contains(&field) {
                value.parse::<u32>().is_ok()
            } else {
                value.parse::<i32>().is_ok()
            };
            if !valid && reported.insert(format!("integer:{field}")) {
                warning(
                    report,
                    "semantic_integer_invalid",
                    &format!(
                        "{source} contém um valor inválido no campo numérico <{field}>; o campo não foi interpretado."
                    ),
                );
            }
        }

        if BOOLEAN_FIELDS.contains(&field)
            && let Some(value) = node.text().map(str::trim).filter(|value| !value.is_empty())
            && !matches!(value, "T" | "F" | "true" | "false" | "1" | "0")
            && reported.insert(format!("boolean:{field}"))
        {
            warning(
                report,
                "semantic_boolean_invalid",
                &format!(
                    "{source} contém um valor inválido no campo booleano <{field}>; o campo não foi interpretado."
                ),
            );
        }
    }
}

fn child_text(node: roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn raw_child_text(node: roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
        .and_then(|child| child.text())
        .map(str::to_string)
}

fn child_i32(node: roxmltree::Node<'_, '_>, name: &str) -> Option<i32> {
    child_text(node, name).and_then(|value| value.parse().ok())
}

fn child_i32_with_default(node: roxmltree::Node<'_, '_>, name: &str, default: i32) -> Option<i32> {
    let raw = node
        .children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
        .and_then(|child| child.text())
        .map(str::trim);
    match raw.filter(|value| !value.is_empty()) {
        Some(value) => value.parse().ok(),
        None => Some(default),
    }
}

fn child_i32_list(node: roxmltree::Node<'_, '_>, name: &str) -> Option<Vec<i32>> {
    child_text(node, name)?
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()
        .ok()
}

fn child_bool(node: roxmltree::Node<'_, '_>, name: &str) -> Option<bool> {
    match child_text(node, name)?.as_str() {
        "T" | "true" | "1" => Some(true),
        "F" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn child_bitset(node: roxmltree::Node<'_, '_>, name: &str) -> Option<Vec<bool>> {
    let value = child_text(node, name)?;
    value
        .split_whitespace()
        .map(|bit| match bit {
            "T" => Some(true),
            "F" => Some(false),
            _ => None,
        })
        .collect()
}

fn parse_id(value: &str) -> Option<u32> {
    value.parse::<u32>().ok()
}

fn read_ini_title(bytes: &[u8]) -> Result<Option<String>, std::str::Utf8Error> {
    let contents = std::str::from_utf8(bytes)?;
    Ok(contents.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if key
            .trim()
            .trim_start_matches('\u{feff}')
            .eq_ignore_ascii_case("GameTitle")
        {
            let value = value.trim();
            (!value.is_empty()).then(|| value.to_string())
        } else {
            None
        }
    }))
}

fn read_runtime_version(path: &Path, report: &mut InspectReport) -> Option<String> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    match fs::metadata(path) {
        Ok(metadata) if metadata.len() > MAX_INPUT_FILE_BYTES => {
            warning(
                report,
                "runtime_executable_too_large",
                &format!("{name} excede o limite de leitura de 256 MiB."),
            );
            return None;
        }
        Err(_) => {
            warning(
                report,
                "runtime_executable_unreadable",
                &format!("{name} não pode ser inspecionado."),
            );
            return None;
        }
        _ => {}
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => {
            warning(
                report,
                "runtime_executable_unreadable",
                &format!("{name} não pode ser lido."),
            );
            return None;
        }
    };
    match crate::pe_version::file_version(&bytes) {
        Some(version) => Some(version),
        None => {
            warning(
                report,
                "runtime_version_unavailable",
                &format!("A versão FileVersion de {name} não foi identificada."),
            );
            None
        }
    }
}

fn find_case_insensitive(root: &Path, expected: &str) -> Option<PathBuf> {
    fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .find_map(|entry| {
            let file_type = entry.file_type().ok()?;
            (file_type.is_file()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(expected))
            .then(|| entry.path())
        })
}

fn copy_as(source: &Path, destination: &Path, name: &str) -> std::io::Result<()> {
    fs::copy(source, destination.join(name)).map(|_| ())
}

fn create_temporary_directory() -> Result<TemporaryDirectory, String> {
    let base = env::temp_dir();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    for attempt in 0..10 {
        let path = base.join(format!(
            "sgd-maker-inspect-{}-{timestamp}-{attempt}",
            std::process::id()
        ));
        match create_private_directory(&path) {
            Ok(()) => return Ok(TemporaryDirectory(path)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("Não foi possível reservar uma pasta temporária exclusiva.".to_string())
}

fn create_private_directory(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

fn find_program(name: &str) -> Option<PathBuf> {
    let path = expanded_path();
    env::split_paths(&path)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn expanded_path() -> OsString {
    let mut paths = env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect::<Vec<_>>();
    if let Some(home) = env::var_os("HOME") {
        paths.push(PathBuf::from(&home).join(".cargo/bin"));
        paths.push(PathBuf::from(home).join(".local/bin"));
    }
    env::join_paths(paths).unwrap_or_default()
}

fn expanded_library_path() -> OsString {
    let mut paths = vec![PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/lib")];
    if let Some(existing) = env::var_os("LD_LIBRARY_PATH") {
        paths.extend(env::split_paths(&existing));
    }
    env::join_paths(paths).unwrap_or_default()
}

fn liblcf_version() -> Option<String> {
    let path = find_program("pkg-config")?;
    let pkg_config_path = PathBuf::from(env::var_os("HOME").unwrap_or_default())
        .join(".local/lib/pkgconfig")
        .into_os_string();
    let output = Command::new(path)
        .args(["--modversion", "liblcf"])
        .env("PATH", expanded_path())
        .env("PKG_CONFIG_PATH", pkg_config_path)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn first_line(stderr: &str) -> &str {
    stderr.lines().next().unwrap_or("sem detalhe").trim()
}

fn error(report: &mut InspectReport, code: &'static str, message: &str) {
    report.diagnostics.push(Diagnostic {
        severity: "error",
        code,
        message: message.to_string(),
    });
}

fn warning(report: &mut InspectReport, code: &'static str, message: &str) {
    report.diagnostics.push(Diagnostic {
        severity: "warning",
        code,
        message: message.to_string(),
    });
}

fn print_summary(report: &InspectReport) {
    println!(
        "Projeto: {}",
        report.project_name.as_deref().unwrap_or("(sem título)")
    );
    println!("Estado: {}", report.status);
    println!(
        "Formato: {}; liblcf {}",
        report.engine,
        report.liblcf_version.as_deref().unwrap_or("não detectada")
    );
    println!(
        "Mapas: {}; atores: {}; eventos: {}; referências: {}",
        report.maps.len(),
        report.actors.len(),
        report.events.len(),
        report.references.len()
    );
    for diagnostic in &report.diagnostics {
        println!(
            "{} [{}] {}",
            diagnostic.severity.to_uppercase(),
            diagnostic.code,
            diagnostic.message
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rm2k3_starting_party_order_and_default() {
        let explicit = roxmltree::Document::parse(
            r#"<LDB><Database><System><party>2 1</party></System><actors>
                <Actor id="0001"><name>Brian</name></Actor>
                <Actor id="0002"><name>Ruins</name></Actor>
            </actors></Database></LDB>"#,
        )
        .unwrap();
        let mut report = InspectReport::default();
        parse_database_document(&explicit, &mut report);
        assert_eq!(report.starting_party_actor_ids, vec![2, 1]);
        assert!(report.diagnostics.is_empty());

        let omitted = roxmltree::Document::parse(
            r#"<LDB><Database><actors><Actor id="0001"><name>Brian</name></Actor></actors></Database></LDB>"#,
        )
        .unwrap();
        let mut report = InspectReport::default();
        parse_database_document(&omitted, &mut report);
        assert_eq!(report.starting_party_actor_ids, vec![1]);
        assert!(report.diagnostics.is_empty());
    }

    #[test]
    fn preserves_empty_party_and_rejects_invalid_or_missing_actor_ids() {
        let empty = roxmltree::Document::parse(
            r#"<LDB><Database><System><party /></System></Database></LDB>"#,
        )
        .unwrap();
        let mut report = InspectReport::default();
        parse_database_document(&empty, &mut report);
        assert!(report.starting_party_actor_ids.is_empty());
        assert!(report.diagnostics.is_empty());

        let invalid = roxmltree::Document::parse(
            r#"<LDB><Database><System><party>0</party></System><actors>
                <Actor id="0001"><name>Brian</name></Actor>
            </actors></Database></LDB>"#,
        )
        .unwrap();
        let mut report = InspectReport::default();
        parse_database_document(&invalid, &mut report);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|item| { item.code == "starting_party_invalid" && item.severity == "error" })
        );

        let missing_actor = roxmltree::Document::parse(
            r#"<LDB><Database><System><party>2</party></System><actors>
                <Actor id="0001"><name>Brian</name></Actor>
            </actors></Database></LDB>"#,
        )
        .unwrap();
        let mut report = InspectReport::default();
        parse_database_document(&missing_actor, &mut report);
        assert!(report.diagnostics.iter().any(|item| {
            item.code == "starting_party_actor_missing" && item.severity == "error"
        }));
    }

    #[test]
    fn explicit_encoding_is_translated_to_lcf2xml_code_page() {
        assert_eq!(lcf2xml_encoding_argument("windows-1252"), Some("1252"));
        assert_eq!(lcf2xml_encoding_argument("utf-8"), Some("65001"));
        assert_eq!(lcf2xml_encoding_argument("shift_jis"), Some("932"));
        assert_eq!(lcf2xml_encoding_argument("unsupported-label"), None);
    }

    #[test]
    fn passability_parser_enforces_the_liblcf_chipset_mask_lengths() {
        let lower_values = std::iter::repeat_n("15", 162).collect::<Vec<_>>().join(" ");
        let lower_xml =
            format!("<Chipset><passable_data_lower>{lower_values}</passable_data_lower></Chipset>");
        let lower_document = roxmltree::Document::parse(&lower_xml).unwrap();
        let mut diagnostics = Vec::new();
        let lower = parse_passability_masks(
            lower_document.root_element(),
            "passable_data_lower",
            162,
            &mut diagnostics,
        );
        assert_eq!(lower.unwrap().len(), 162);
        assert!(diagnostics.is_empty());

        let upper_values = std::iter::repeat_n("31", 144).collect::<Vec<_>>().join(" ");
        let upper_xml =
            format!("<Chipset><passable_data_upper>{upper_values}</passable_data_upper></Chipset>");
        let upper_document = roxmltree::Document::parse(&upper_xml).unwrap();
        let upper = parse_passability_masks(
            upper_document.root_element(),
            "passable_data_upper",
            144,
            &mut diagnostics,
        );
        assert_eq!(upper.unwrap().len(), 144);

        let invalid_document = roxmltree::Document::parse(
            "<Chipset><passable_data_lower>256</passable_data_lower></Chipset>",
        )
        .unwrap();
        assert!(
            parse_passability_masks(
                invalid_document.root_element(),
                "passable_data_lower",
                162,
                &mut diagnostics,
            )
            .is_none()
        );
        assert!(diagnostics.iter().any(|message| message.contains("u8")));
    }

    #[test]
    fn passability_parser_checks_map_layer_dimensions_and_does_not_extend_report_json() {
        let valid_xml = r#"<LMU><Map>
            <width>2</width><height>2</height><chipset_id>3</chipset_id><scroll_type>0</scroll_type>
            <lower_layer>0 1 2 3</lower_layer><upper_layer>10000 10001 10002 10003</upper_layer>
        </Map></LMU>"#;
        let valid_document = roxmltree::Document::parse(valid_xml).unwrap();
        let mut report = InspectReport::default();
        parse_map_passability_document(&valid_document, 7, &mut report);
        let geometry = &report.passability.maps[&7];
        assert_eq!(
            (geometry.width, geometry.height, geometry.chipset_id),
            (Some(2), Some(2), Some(3))
        );
        assert_eq!(geometry.lower_layer.as_ref().unwrap().len(), 4);
        assert_eq!(geometry.upper_layer.as_ref().unwrap().len(), 4);
        assert!(geometry.diagnostics.is_empty());

        let invalid_xml = r#"<LMU><Map>
            <width>2</width><height>2</height><chipset_id>3</chipset_id><scroll_type>0</scroll_type>
            <lower_layer>0 1 2</lower_layer><upper_layer>10000 10001 10002 10003</upper_layer>
        </Map></LMU>"#;
        let invalid_document = roxmltree::Document::parse(invalid_xml).unwrap();
        let mut invalid_report = InspectReport::default();
        parse_map_passability_document(&invalid_document, 7, &mut invalid_report);
        let geometry = &invalid_report.passability.maps[&7];
        assert!(geometry.lower_layer.is_none());
        assert!(geometry.upper_layer.is_some());
        assert!(
            geometry
                .diagnostics
                .iter()
                .any(|message| message.contains("3 células"))
        );

        let encoded_report = serde_json::to_value(&report).unwrap();
        assert!(encoded_report.get("passability").is_none());
        assert!(encoded_report["maps"].as_array().unwrap().is_empty());
    }

    #[test]
    fn classifies_root_maps_and_area_nodes_without_losing_ids() {
        let xml = r#"<LMT><TreeMap><maps>
            <MapInfo id="0000"><name>Projeto</name><parent_map>0</parent_map><type>0</type></MapInfo>
            <MapInfo id="0002"><name>Região</name><parent_map>0</parent_map><type>2</type></MapInfo>
            <MapInfo id="0007"><name>Floresta São João</name><parent_map>2</parent_map><type>1</type></MapInfo>
        </maps></TreeMap></LMT>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_map_tree_document(&document, &mut report);

        assert_eq!(report.maps.len(), 3);
        assert_eq!(report.maps[0].node_type, MapNodeType::Root);
        assert_eq!(report.maps[1].node_type, MapNodeType::Area);
        assert_eq!(report.maps[1].source_type, Some(2));
        assert_eq!(report.maps[2].node_type, MapNodeType::Map);
        assert_eq!(report.maps[2].id, 7);
        assert_eq!(report.maps[2].name, "Floresta São João");
        assert_eq!(report.maps[2].parent_id, Some(2));
    }

    #[test]
    fn reads_and_validates_the_lmt_player_start() {
        let xml = r#"<LMT><TreeMap><maps>
            <MapInfo id="0002"><name>Brian's House</name><type>1</type></MapInfo>
            </maps><start><Start><party_map_id>2</party_map_id><party_x>18</party_x>
            <party_y>9</party_y></Start></start></TreeMap></LMT>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();
        parse_map_tree_document(&document, &mut report);

        let map_xml = r#"<LMU><Map><width>20</width><height>15</height><events /></Map></LMU>"#;
        let map = roxmltree::Document::parse(map_xml).unwrap();
        parse_map_dimensions_document(&map, 2, &mut report);
        validate_player_start(&mut report);

        assert_eq!(
            report.player_start,
            Some(PlayerStartInfo {
                map_id: 2,
                map_name: Some("Brian's House".to_string()),
                x: 18,
                y: 9,
            })
        );
        assert!(report.diagnostics.is_empty());
    }

    #[test]
    fn rejects_an_out_of_bounds_lmt_player_start() {
        let xml = r#"<LMT><TreeMap><maps>
            <MapInfo id="0002"><name>Brian's House</name><type>1</type></MapInfo>
            </maps><start><Start><party_map_id>2</party_map_id><party_x>20</party_x>
            <party_y>9</party_y></Start></start></TreeMap></LMT>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();
        parse_map_tree_document(&document, &mut report);

        let map_xml = r#"<LMU><Map><width>20</width><height>15</height><events /></Map></LMU>"#;
        let map = roxmltree::Document::parse(map_xml).unwrap();
        parse_map_dimensions_document(&map, 2, &mut report);
        validate_player_start(&mut report);

        assert!(report.player_start.is_none());
        assert_eq!(report.diagnostics[0].code, "player_start_out_of_bounds");
    }

    #[test]
    fn reads_positive_map_dimensions_from_lmu_xml() {
        let tree_xml = r#"<LMT><TreeMap><maps><MapInfo id="0001"><name>MAP0001</name><type>1</type></MapInfo></maps></TreeMap></LMT>"#;
        let tree = roxmltree::Document::parse(tree_xml).unwrap();
        let mut report = InspectReport::default();
        parse_map_tree_document(&tree, &mut report);

        let map_xml = r#"<LMU><Map><width>100</width><height>80</height><events /></Map></LMU>"#;
        let map = roxmltree::Document::parse(map_xml).unwrap();
        parse_map_dimensions_document(&map, 1, &mut report);

        assert_eq!(report.maps[0].width, Some(100));
        assert_eq!(report.maps[0].height, Some(80));
        assert!(report.diagnostics.is_empty());
    }

    #[test]
    fn warns_when_map_dimensions_are_missing_or_invalid() {
        let tree_xml = r#"<LMT><TreeMap><maps><MapInfo id="0001"><name>MAP0001</name><type>1</type></MapInfo></maps></TreeMap></LMT>"#;
        let tree = roxmltree::Document::parse(tree_xml).unwrap();
        let mut report = InspectReport::default();
        parse_map_tree_document(&tree, &mut report);

        let map_xml = r#"<LMU><Map><width>0</width><height>80</height></Map></LMU>"#;
        let map = roxmltree::Document::parse(map_xml).unwrap();
        parse_map_dimensions_document(&map, 1, &mut report);

        assert_eq!(report.maps[0].width, None);
        assert_eq!(report.maps[0].height, None);
        assert_eq!(report.diagnostics[0].code, "map_dimensions_unavailable");
    }

    #[test]
    fn preserves_unknown_enum_codes_and_warns_on_invalid_present_values() {
        let xml = r#"<Root><LDB><Terms><level>Nível</level><attack>Ataque</attack></Terms>
            <Actor id="1"><weapon_id>-1</weapon_id></Actor></LDB>
            <LMU><MapInfo id="1"><type>77</type></MapInfo>
            <Event><EventPage id="2"><move_type>88</move_type><trigger>not-a-number</trigger>
                <repeat>maybe</repeat></EventPage></Event>
            <EventPage id="bad-id"><layer></layer></EventPage></LMU></Root>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        validate_semantic_values(&document, "fixture.emu", &mut report);

        assert_eq!(map_node_type(Some(77)), MapNodeType::Unknown);
        let unknown_move_type = coded_value(
            Some(88),
            0,
            &[
                "stationary",
                "random",
                "vertical",
                "horizontal",
                "toward",
                "away",
                "custom",
            ],
        )
        .unwrap();
        assert_eq!(unknown_move_type.code, 88);
        assert_eq!(unknown_move_type.name, None);
        assert_eq!(report.diagnostics.len(), 4);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|item| item.code == "semantic_integer_invalid")
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|item| item.code == "semantic_boolean_invalid")
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|item| item.code == "semantic_id_invalid")
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|item| item.code == "semantic_record_id_missing" && item.severity == "error")
        );
    }

    #[test]
    fn diagnoses_missing_and_duplicate_domain_record_ids() {
        let xml = r#"<LDB><Database><actors>
            <Actor id="7"><name>Um</name></Actor>
            <Actor id="7"><name>Dois</name></Actor>
            <Actor><name>Sem ID</name></Actor>
        </actors></Database></LDB>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        validate_semantic_values(&document, "RPG_RT.edb", &mut report);

        assert!(report.diagnostics.iter().any(|item| {
            item.code == "semantic_record_id_duplicate" && item.severity == "error"
        }));
        assert!(
            report.diagnostics.iter().any(|item| {
                item.code == "semantic_record_id_missing" && item.severity == "error"
            })
        );
    }

    #[test]
    fn parses_actor_database_fields_switches_and_variables() {
        let xml = r#"<LDB><Database><actors>
            <Actor id="0003">
                <name>João</name><title>Guardião</title><character_name>Hero1</character_name><character_index>2</character_index>
                <face_name>Actor2</face_name><face_index>1</face_index><class_id>4</class_id><initial_level>3</initial_level><final_level>45</final_level><battle_x>264</battle_x><battle_y>120</battle_y><battler_animation>2</battler_animation>
                <parameters><Parameters><maxhp>100 200 300</maxhp><maxsp>10 20</maxsp><attack>5 6</attack><defense>7</defense><spirit>8</spirit><agility>9</agility></Parameters></parameters>
                <initial_equipment><Equipment><weapon_id>9</weapon_id><shield_id>8</shield_id><armor_id>7</armor_id><helmet_id>6</helmet_id><accessory_id>5</accessory_id></Equipment></initial_equipment>
                <skills><Learning id="0002"><level>5</level><skill_id>12</skill_id></Learning></skills>
            </Actor>
        </actors><switches><Switch id="0012"><name>Missão iniciada</name></Switch></switches>
        <variables><Variable id="0021"><name>Contador de interações</name></Variable></variables></Database></LDB>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_database_document(&document, &mut report);

        assert_eq!(report.actors.len(), 1);
        assert_eq!(report.actors[0].id, 3);
        assert_eq!(report.actors[0].name, "João");
        assert_eq!(report.actors[0].title.as_deref(), Some("Guardião"));
        assert_eq!(report.actors[0].character_index, Some(2));
        assert_eq!(report.actors[0].class_id, Some(4));
        assert_eq!(report.actors[0].initial_level, Some(3));
        assert_eq!(report.actors[0].final_level, Some(45));
        assert_eq!(report.actors[0].battle_x, Some(264));
        assert_eq!(report.actors[0].battle_y, Some(120));
        assert_eq!(report.actors[0].battler_animation_id, Some(2));
        assert_eq!(
            report.actors[0].parameters.as_ref().unwrap().max_hp,
            Some(vec![100, 200, 300])
        );
        assert_eq!(
            report.actors[0]
                .initial_equipment
                .as_ref()
                .unwrap()
                .weapon_id,
            Some(9)
        );
        assert_eq!(report.actors[0].skills[0].skill_id, Some(12));
        assert_eq!(report.switches[0].id, 12);
        assert_eq!(report.switches[0].name.as_deref(), Some("Missão iniciada"));
        assert_eq!(report.variables[0].id, 21);
        assert_eq!(
            report.variables[0].name.as_deref(),
            Some("Contador de interações")
        );
        assert_eq!(report.references.len(), 2);
        assert!(
            report
                .references
                .iter()
                .any(|reference| reference.value == "Hero1")
        );
    }

    #[test]
    fn parses_whitelisted_rpg2003_database_catalog_fields_and_nested_counts() {
        let curve = std::iter::repeat_n("100", 99).collect::<Vec<_>>().join(" ");
        let xml = format!(
            r#"<LDB><Database>
            <classes><Class id="0002"><name>Explorador</name><two_weapon>F</two_weapon><auto_battle>T</auto_battle>
                <parameters><Parameters><maxhp>{curve}</maxhp><maxsp>{curve}</maxsp><attack>{curve}</attack><defense>{curve}</defense><spirit>{curve}</spirit><agility>{curve}</agility></Parameters></parameters>
                <exp_base>1</exp_base><exp_inflation>677</exp_inflation><exp_correction>-2</exp_correction><battler_animation>7</battler_animation>
                <state_ranks>0 2</state_ranks><attribute_ranks>4</attribute_ranks><battle_commands>1 8 3 4 5 0 0</battle_commands>
                <skills><Learning id="0001"><level>2</level><skill_id>7</skill_id></Learning></skills>
            </Class></classes>
            <skills><Skill id="0007"><name>Primeiros socorros</name><description>Recupera HP</description><type>0</type><scope>3</scope><sp_cost>2</sp_cost><switch_id>4</switch_id><animation_id>3</animation_id><power>10</power><hit>95</hit></Skill></skills>
            <items><Item id="0008"><name>Kit</name><description>Suprimentos</description><type>6</type><price>50</price><uses>1</uses><skill_id>7</skill_id><switch_id>4</switch_id><occasion_field2>T</occasion_field2><occasion_battle>F</occasion_battle></Item><Item id="0009"><name>Espada</name><type>1</type><price>120</price><weapon_animation>4</weapon_animation><actor_set>T F T</actor_set><class_set>F T</class_set></Item></items>
            <enemies><Enemy id="0003"><name>Sentinela</name><battler_name>Monster1</battler_name><max_hp>80</max_hp><max_sp>5</max_sp><attack>12</attack><defense>7</defense><spirit>3</spirit><agility>4</agility><exp>10</exp><gold>2</gold><drop_id>9</drop_id><actions><EnemyAction/></actions></Enemy></enemies>
            <troops><Troop id="0004"><name>Encontro</name><members><TroopMember id="0001"><enemy_id>3</enemy_id><x>48</x><y>72</y><invisible>F</invisible></TroopMember><TroopMember id="0002"><enemy_id>7</enemy_id><x>120</x><y>96</y><invisible>T</invisible></TroopMember></members><pages><TroopPage id="0001"/></pages></Troop></troops>
            <states><State id="0005"><name>Atordoado</name><type>1</type><priority>80</priority><restriction>1</restriction><persistence>0</persistence></State></states>
            <animations><Animation id="0006"><name>Cura</name><animation_name>Magic1</animation_name><large>F</large><scope>0</scope><position>2</position><frames><AnimationFrame id="0001"><cells><AnimationCellData id="0001"><valid>1</valid><cell_id>4</cell_id><x>-12</x><y>8</y><zoom>120</zoom><tone_red>100</tone_red><tone_green>90</tone_green><tone_blue>80</tone_blue><tone_gray>0</tone_gray><transparency>25</transparency></AnimationCellData></cells></AnimationFrame><AnimationFrame id="0002"/></frames><timings><AnimationTiming/></timings></Animation></animations>
            <battleranimations><BattlerAnimation id="0007"><name>Hero classic</name><speed>6</speed><poses><BattlerAnimationPose id="0001"><name>Idle</name><battler_name>Hero1</battler_name><battler_index>5</battler_index><animation_type>1</animation_type><battle_animation_id>6</battle_animation_id></BattlerAnimationPose><BattlerAnimationPose id="0002"><name>Attack</name></BattlerAnimationPose></poses><weapons><BattlerAnimationWeapon id="0001"><name>Sword</name><weapon_name>BattleWeapon</weapon_name><weapon_index>3</weapon_index></BattlerAnimationWeapon></weapons></BattlerAnimation></battleranimations>
        </Database></LDB>"#
        );
        let document = roxmltree::Document::parse(&xml).unwrap();
        let mut report = InspectReport::default();
        parse_database_document(&document, &mut report);

        assert_eq!(report.classes[0].id, 2);
        assert_eq!(report.classes[0].skill_count, 1);
        assert_eq!(
            report.classes[0].parameters.as_ref().unwrap()["max_hp"]
                .as_array()
                .unwrap()
                .len(),
            99
        );
        assert_eq!(report.classes[0].exp_inflation, Some(677));
        assert_eq!(report.classes[0].exp_correction, Some(-2));
        assert_eq!(report.classes[0].battler_animation_id, Some(7));
        assert_eq!(report.classes[0].state_ranks, Some(vec![0, 2]));
        assert_eq!(report.classes[0].attribute_ranks, Some(vec![4]));
        assert_eq!(
            report.classes[0].battle_commands,
            Some(vec![1, 8, 3, 4, 5, 0, 0])
        );
        assert_eq!(report.classes[0].skills[0].skill_id, Some(7));
        assert_eq!(report.skills[0].switch_id, Some(4));
        assert_eq!(report.skills[0].scope, Some(3));
        assert_eq!(report.items[0].item_type, Some(6));
        assert_eq!(report.items[0].weapon_animation, Some(-1));
        assert_eq!(report.items[1].item_type, Some(1));
        assert_eq!(report.items[1].actor_set, Some(vec![true, false, true]));
        assert_eq!(report.items[1].class_set, Some(vec![false, true]));
        assert_eq!(report.items[1].weapon_animation, Some(4));
        assert_eq!(report.enemies[0].action_count, 1);
        assert_eq!(report.enemies[0].max_hp, Some(80));
        assert_eq!(report.troops[0].member_count, 2);
        assert_eq!(report.troops[0].page_count, 1);
        assert_eq!(report.troops[0].members[0].id, 1);
        assert_eq!(report.troops[0].members[0].enemy_id, Some(3));
        assert_eq!(report.troops[0].members[0].x, Some(48));
        assert_eq!(report.troops[0].members[0].y, Some(72));
        assert_eq!(report.troops[0].members[0].invisible, Some(false));
        assert_eq!(report.troops[0].members[1].invisible, Some(true));
        assert_eq!(report.states[0].restriction, Some(1));
        assert_eq!(report.animations[0].frame_count, 2);
        assert_eq!(report.animations[0].timing_count, 1);
        let frame = &report.animation_frames[&6][0];
        assert_eq!(frame.id, Some(1));
        assert_eq!(frame.cells[0].id, Some(1));
        assert_eq!(frame.cells[0].valid, Some(1));
        assert_eq!(frame.cells[0].cell_id, Some(4));
        assert_eq!(frame.cells[0].x, Some(-12));
        assert_eq!(frame.cells[0].y, Some(8));
        assert_eq!(frame.cells[0].zoom, Some(120));
        assert_eq!(frame.cells[0].tone_red, Some(100));
        assert_eq!(frame.cells[0].tone_green, Some(90));
        assert_eq!(frame.cells[0].tone_blue, Some(80));
        assert_eq!(frame.cells[0].tone_gray, Some(0));
        assert_eq!(frame.cells[0].transparency, Some(25));
        let default_frame = &report.animation_frames[&6][1];
        assert_eq!(default_frame.cells.len(), 0);
        assert_eq!(report.battler_animations[0].id, 7);
        assert_eq!(report.battler_animations[0].name, "Hero classic");
        assert_eq!(report.battler_animations[0].speed, Some(6));
        assert_eq!(report.battler_animations[0].pose_count, 2);
        assert_eq!(report.battler_animations[0].weapon_count, 1);
        assert_eq!(report.battler_animations[0].poses[0].id, Some(1));
        assert_eq!(
            report.battler_animations[0].poses[0].name.as_deref(),
            Some("Idle")
        );
        assert_eq!(
            report.battler_animations[0].poses[0]
                .battler_name
                .as_deref(),
            Some("Hero1")
        );
        assert_eq!(report.battler_animations[0].poses[0].battler_index, Some(5));
        assert_eq!(
            report.battler_animations[0].poses[0].animation_type,
            Some(1)
        );
        assert_eq!(
            report.battler_animations[0].poses[0].battle_animation_id,
            Some(6)
        );
        assert_eq!(
            report.battler_animations[0].poses[1].name.as_deref(),
            Some("Attack")
        );
        assert_eq!(report.battler_animations[0].poses[1].battler_name, None);
        assert_eq!(report.battler_animations[0].poses[1].battler_index, Some(0));
        assert_eq!(
            report.battler_animations[0].poses[1].animation_type,
            Some(0)
        );
        assert_eq!(
            report.battler_animations[0].poses[1].battle_animation_id,
            Some(1)
        );
        assert_eq!(report.battler_animations[0].weapons[0].id, Some(1));
        assert_eq!(
            report.battler_animations[0].weapons[0].name.as_deref(),
            Some("Sword")
        );
        assert_eq!(
            report.battler_animations[0].weapons[0]
                .weapon_name
                .as_deref(),
            Some("BattleWeapon")
        );
        assert_eq!(
            report.battler_animations[0].weapons[0].weapon_index,
            Some(3)
        );

        let serialized = serde_json::to_value(&report).unwrap();
        assert_eq!(serialized["troops"][0]["members"][0]["enemy_id"], 3);
        assert_eq!(serialized["troops"][0]["members"][0]["x"], 48);
        assert_eq!(serialized["troops"][0]["members"][0]["y"], 72);
        assert_eq!(serialized["troops"][0]["members"][0]["invisible"], false);
        assert_eq!(serialized["troops"][0]["members"][1]["invisible"], true);
        assert_eq!(
            serialized["battler_animations"][0]["poses"][0]["battler_index"],
            5
        );
        assert_eq!(
            serialized["battler_animations"][0]["poses"][0]["animation_type"],
            1
        );
        assert_eq!(
            serialized["battler_animations"][0]["poses"][0]["battle_animation_id"],
            6
        );
        assert_eq!(
            serialized["battler_animations"][0]["weapons"][0]["weapon_name"],
            "BattleWeapon"
        );
        assert_eq!(
            serialized["battler_animations"][0]["weapons"][0]["weapon_index"],
            3
        );
        assert_eq!(
            serialized["battler_animations"][0]["poses"][1]["battler_index"],
            0
        );
        assert_eq!(
            serialized["battler_animations"][0]["poses"][1]["animation_type"],
            0
        );
        assert_eq!(
            serialized["battler_animations"][0]["poses"][1]["battle_animation_id"],
            1
        );
    }

    #[test]
    fn invalid_equipment_permission_bitsets_make_inspection_diagnostic() {
        let xml = r#"<LDB><Database><items>
            <Item id="0001"><name>Espada</name><type>1</type><actor_set>T X F</actor_set></Item>
        </items></Database></LDB>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_database_document(&document, &mut report);

        assert!(report.items[0].actor_set.is_none());
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "equipment_permission_bitset_invalid"
                && diagnostic.severity == "error"
        }));
    }

    #[test]
    fn validates_ids_for_new_database_record_categories() {
        let xml = r#"<LDB><Database><classes>
            <Class id="2"><name>Um</name></Class><Class id="2"><name>Dois</name></Class>
            <Class><name>Sem ID</name></Class>
        </classes></Database></LDB>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        validate_semantic_values(&document, "RPG_RT.edb", &mut report);
        parse_database_document(&document, &mut report);

        assert!(report.diagnostics.iter().any(|item| {
            item.code == "semantic_record_id_duplicate" && item.severity == "error"
        }));
        assert!(
            report.diagnostics.iter().any(|item| {
                item.code == "semantic_record_id_missing" && item.severity == "error"
            })
        );
        assert_eq!(report.classes.len(), 2);
    }

    #[test]
    fn variable_usage_scans_common_event_commands_and_text_escapes() {
        let xml = r#"<LDB><Database>
            <variables>
                <Variable id="0001"><name>One</name></Variable>
                <Variable id="0003"><name>Three</name></Variable>
                <Variable id="0004"><name>Four</name></Variable>
            </variables>
            <commonevents><CommonEvent id="0007"><event_commands>
                <EventCommand><code>10220</code><indent>0</indent><parameters>0 4 4 1 0 1 0</parameters></EventCommand>
                <EventCommand><code>10110</code><indent>0</indent><string>Hello \\V[3]</string></EventCommand>
            </event_commands></CommonEvent></commonevents>
        </Database></LDB>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();
        report.variable_usage_scan.parse_complete = true;

        parse_database_document(&document, &mut report);

        let numeric = report.variable_usage_scan.by_id.get(&4).unwrap();
        assert!(numeric.mention_count > 0);
        assert!(numeric.references.iter().any(|reference| {
            reference.source == "RPG_RT.ldb"
                && reference.owner_kind == "CommonEvent"
                && reference.owner_id == Some(7)
                && reference.command_code == Some(10220)
                && reference.match_kind == "possible_numeric_parameter_match"
        }));
        let escaped = report.variable_usage_scan.by_id.get(&3).unwrap();
        assert!(escaped.references.iter().any(|reference| {
            reference.owner_kind == "CommonEvent"
                && reference.owner_id == Some(7)
                && reference.command_code == Some(10110)
                && reference.match_kind == "variable_text_escape"
        }));
        assert!(report.variable_usage_scan.parse_complete);
        assert!(
            report
                .variable_usage_scan
                .scanned_sources
                .contains("RPG_RT.ldb")
        );
    }

    #[test]
    fn variable_usage_scans_page_conditions_and_marks_opaque_parameters_incomplete() {
        let database = r#"<LDB><Database><variables>
            <Variable id="0004"><name>Four</name></Variable>
        </variables></Database></LDB>"#;
        let database = roxmltree::Document::parse(database).unwrap();
        let mut report = InspectReport::default();
        report.variable_usage_scan.parse_complete = true;
        parse_database_document(&database, &mut report);

        let map = r#"<LMU><Map><events><Event id="0012"><pages><EventPage id="0002">
            <condition><EventPageCondition><flags><EventPageCondition_Flags>
                <variable>T</variable>
            </EventPageCondition_Flags></flags><variable_id>4</variable_id></EventPageCondition></condition>
            <event_commands><EventCommand><code>999</code><parameters>opaque value</parameters></EventCommand></event_commands>
        </EventPage></pages></Event></events></Map></LMU>"#;
        let map = roxmltree::Document::parse(map).unwrap();
        parse_map_events_document(&map, 2, &mut report);

        let condition = report.variable_usage_scan.by_id.get(&4).unwrap();
        assert!(condition.references.iter().any(|reference| {
            reference.source == "Map0002.lmu"
                && reference.owner_kind == "Event"
                && reference.owner_id == Some(12)
                && reference.page_id == Some(2)
                && reference.match_kind == "page_condition"
        }));
        assert!(!report.variable_usage_scan.parse_complete);
        assert!(
            report
                .variable_usage_scan
                .diagnostics
                .contains("event_command_parameters_not_numeric")
        );
    }

    #[test]
    fn switch_usage_scans_both_page_conditions_and_numeric_command_parameters() {
        let database = r#"<LDB><Database><switches>
            <Switch id="0003"><name>QA A</name></Switch>
            <Switch id="0008"><name>QA B</name></Switch>
        </switches>
        <Skills><Skill id="0001"><switch_id>8</switch_id></Skill></Skills>
        <Enemies><Enemy id="0002"><actions><EnemyAction>
            <switch_on>T</switch_on><switch_on_id>3</switch_on_id>
            <switch_off>T</switch_off><switch_off_id>8</switch_off_id>
        </EnemyAction></actions></Enemy></Enemies>
        </Database></LDB>"#;
        let database = roxmltree::Document::parse(database).unwrap();
        let mut report = InspectReport::default();
        report.switch_usage_scan.parse_complete = true;
        parse_database_document(&database, &mut report);

        let map = r#"<LMU><Map><events><Event id="0012"><pages><EventPage id="0002">
            <condition><EventPageCondition><flags><EventPageCondition_Flags>
                <switch_a>T</switch_a><switch_b>T</switch_b><variable>F</variable>
            </EventPageCondition_Flags></flags><switch_a_id>3</switch_a_id><switch_b_id>8</switch_b_id></EventPageCondition></condition>
            <event_commands><EventCommand><code>10210</code><parameters>0 8 0 0</parameters></EventCommand></event_commands>
        </EventPage></pages></Event></events></Map></LMU>"#;
        let map = roxmltree::Document::parse(map).unwrap();
        parse_map_events_document(&map, 2, &mut report);

        let first = report.switch_usage_scan.by_id.get(&3).unwrap();
        assert!(first.references.iter().any(|reference| {
            reference.source == "Map0002.lmu"
                && reference.owner_id == Some(12)
                && reference.page_id == Some(2)
                && reference.match_kind == "page_condition"
        }));
        assert!(first.references.iter().any(|reference| {
            reference.owner_kind == "Enemy"
                && reference.owner_id == Some(2)
                && reference.match_kind == "database_switch_field_match"
        }));
        let second = report.switch_usage_scan.by_id.get(&8).unwrap();
        assert!(second.mention_count >= 2);
        assert!(second.references.iter().any(|reference| {
            reference.command_code == Some(10210)
                && reference.parameter_index == Some(1)
                && reference.match_kind == "possible_numeric_parameter_match"
        }));
        assert!(second.references.iter().any(|reference| {
            reference.source == "RPG_RT.ldb"
                && reference.match_kind == "database_switch_field_match"
        }));
        assert!(second.references.iter().any(|reference| {
            reference.owner_kind == "Enemy"
                && reference.owner_id == Some(2)
                && reference.match_kind == "database_switch_field_match"
        }));
        assert!(report.switch_usage_scan.parse_complete);
        assert!(
            report
                .switch_usage_scan
                .scanned_sources
                .contains("RPG_RT.ldb")
        );
        assert!(
            report
                .switch_usage_scan
                .scanned_sources
                .contains("Map0002.lmu")
        );
    }

    #[test]
    fn switch_usage_marks_missing_ids_and_opaque_commands_incomplete() {
        let database = r#"<LDB><Database><switches>
            <Switch id="0003"><name>QA</name></Switch>
        </switches></Database></LDB>"#;
        let database = roxmltree::Document::parse(database).unwrap();
        let mut report = InspectReport::default();
        report.switch_usage_scan.parse_complete = true;
        parse_database_document(&database, &mut report);

        let map = r#"<LMU><Map><events><Event id="0012"><pages><EventPage id="0002">
            <condition><EventPageCondition><flags><EventPageCondition_Flags>
                <switch_a>T</switch_a><switch_b>F</switch_b>
            </EventPageCondition_Flags></flags><switch_a_id>9</switch_a_id></EventPageCondition></condition>
            <event_commands><EventCommand><code>999</code><parameters>opaque value</parameters></EventCommand></event_commands>
        </EventPage></pages></Event></events></Map></LMU>"#;
        let map = roxmltree::Document::parse(map).unwrap();
        parse_map_events_document(&map, 2, &mut report);

        assert!(!report.switch_usage_scan.parse_complete);
        assert!(
            report
                .switch_usage_scan
                .diagnostics
                .contains("page_condition_switch_id_missing")
        );
        assert!(
            report
                .switch_usage_scan
                .diagnostics
                .contains("event_command_parameters_not_numeric")
        );
        assert!(report.switch_usage_scan.by_id.contains_key(&9));
    }

    #[test]
    fn parses_event_pages_commands_positions_and_accented_text() {
        let xml = r#"<LMU><Map><events><Event id="0012">
            <name>Guardiã</name><x>8</x><y>4</y><pages>
                <EventPage id="0001">
                    <condition><EventPageCondition><flags><EventPageCondition_Flags><switch_a>T</switch_a><switch_b>F</switch_b><variable>T</variable><item>F</item><actor>F</actor><timer>F</timer><timer2>F</timer2></EventPageCondition_Flags></flags><switch_a_id>12</switch_a_id><switch_b_id>8</switch_b_id><variable_id>21</variable_id><variable_value>5</variable_value><item_id>3</item_id><actor_id>4</actor_id><timer_sec>30</timer_sec><timer2_sec>45</timer2_sec><compare_operator>4</compare_operator></EventPageCondition></condition>
                    <character_name>People1</character_name><character_index>2</character_index><character_direction>3</character_direction><character_pattern>1</character_pattern><translucent>F</translucent>
                    <move_type>6</move_type><move_frequency>4</move_frequency><trigger>4</trigger><layer>1</layer><overlap_forbidden>T</overlap_forbidden><animation_type>4</animation_type><move_speed>5</move_speed>
                    <move_route><MoveRoute><move_commands><MoveCommand><command_id>777</command_id><parameter_string>raw route data</parameter_string><parameter_a>1</parameter_a><parameter_b>2</parameter_b><parameter_c>3</parameter_c></MoveCommand></move_commands><repeat>T</repeat><skippable>F</skippable></MoveRoute></move_route>
                    <event_commands><EventCommand><code>101</code><indent>0</indent><string>Olá, Guardiã!</string><parameters>1 2</parameters></EventCommand><EventCommand><code>999</code><indent>1</indent><parameters>future command payload</parameters></EventCommand></event_commands>
                </EventPage>
                <EventPage id="0002"><event_commands><EventCommand/></event_commands></EventPage>
            </pages>
        </Event></events></Map></LMU>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_map_events_document(&document, 9, &mut report);

        assert_eq!(report.events.len(), 1);
        assert_eq!(report.events[0].map_id, 9);
        assert_eq!(report.events[0].id, 12);
        assert_eq!(report.events[0].name, "Guardiã");
        assert_eq!((report.events[0].x, report.events[0].y), (Some(8), Some(4)));
        assert_eq!(report.events[0].pages, 2);
        assert_eq!(report.events[0].commands, 3);
        assert_eq!(report.events[0].page_details[0].id, Some(1));
        assert_eq!(report.events[0].page_details[0].commands[0].code, Some(101));
        let page = &report.events[0].page_details[0];
        assert_eq!(page.condition.as_ref().unwrap().switch_a_id, Some(12));
        assert_eq!(page.condition.as_ref().unwrap().switch_b_id, None);
        assert_eq!(page.condition.as_ref().unwrap().variable_id, Some(21));
        assert_eq!(
            page.condition
                .as_ref()
                .unwrap()
                .variable_comparison
                .as_ref()
                .unwrap()
                .name,
            Some("less")
        );
        assert_eq!(page.graphic.character_name.as_deref(), Some("People1"));
        assert_eq!(
            page.graphic.character_direction.as_ref().unwrap().name,
            Some("left")
        );
        assert_eq!(
            page.movement.move_type.as_ref().unwrap().name,
            Some("custom")
        );
        assert_eq!(
            page.movement.move_speed.as_ref().unwrap().name,
            Some("double")
        );
        assert_eq!(page.trigger.as_ref().unwrap().name, Some("parallel"));
        assert_eq!(page.layer.as_ref().unwrap().name, Some("same"));
        assert_eq!(
            page.movement.route.as_ref().unwrap().commands[0].code,
            Some(777)
        );
        assert_eq!(page.movement.route.as_ref().unwrap().repeat, Some(true));
        assert_eq!(page.commands[1].code, Some(999));
        assert_eq!(
            page.commands[1].parameters.as_deref(),
            Some("future command payload")
        );
        assert_eq!(page.commands[0].text.as_deref(), Some("Olá, Guardiã!"));
        assert_eq!(page.commands[0].parameters.as_deref(), Some("1 2"));
    }

    #[test]
    fn invalid_event_ids_mark_map_event_data_incomplete() {
        let xml = r#"<LMU><Map><events>
            <Event id="not-an-id"><name>Evento sem identidade</name><x>1</x><y>0</y></Event>
        </events></Map></LMU>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_map_events_document(&document, 9, &mut report);

        assert!(report.events.is_empty());
        assert!(report.passability.maps[&9].events_incomplete);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "event_id_missing")
        );
    }

    #[test]
    fn reads_utf8_ini_titles_and_rejects_unsupported_encoding() {
        assert_eq!(
            read_ini_title("\u{feff}GameTitle=São João\n".as_bytes()).unwrap(),
            Some("São João".to_string())
        );
        assert!(read_ini_title(b"GameTitle=invalid-\xff").is_err());
    }

    #[test]
    fn reports_missing_project_and_required_lcf_files() {
        let temp = create_temporary_directory().unwrap();
        let missing = inspect_project(&temp.0.join("missing project"));
        assert!(
            missing
                .diagnostics
                .iter()
                .any(|item| { item.code == "project_not_found" && item.severity == "error" })
        );

        let project = temp.0.join("project");
        fs::create_dir(&project).unwrap();
        fs::write(project.join("RPG_RT.ldb"), b"database").unwrap();
        let missing_map_tree = inspect_project(&project);
        assert!(
            missing_map_tree
                .diagnostics
                .iter()
                .any(|item| { item.code == "map_tree_missing" && item.severity == "error" })
        );
    }
}

#[cfg(all(test, unix))]
mod converter_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fixture_project(ini: &[u8]) -> (TemporaryDirectory, PathBuf) {
        let temp = create_temporary_directory().unwrap();
        let project = temp.0.join("project RPG Maker São João");
        fs::create_dir(&project).unwrap();
        fs::write(project.join("RPG_RT.ini"), ini).unwrap();
        fs::write(project.join("RPG_RT.ldb"), b"LCF database source").unwrap();
        fs::write(project.join("RPG_RT.lmt"), b"LCF map tree source").unwrap();
        fs::write(project.join("Map0001.lmu"), b"LCF map source").unwrap();
        (temp, project)
    }

    fn fake_converter(directory: &Path, mode: &str) -> PathBuf {
        let path = directory.join("fake lcf2xml");
        let script = match mode {
            "valid" => {
                r#"#!/bin/sh
printf '%s' '<LMT><TreeMap><maps><MapInfo id="0000"><name>Fixture</name><type>0</type></MapInfo><MapInfo id="0001"><name>Mapa de teste</name><type>1</type></MapInfo><MapInfo id="0005"><name>Área de teste</name><type>2</type></MapInfo></maps></TreeMap></LMT>' > RPG_RT.emt
printf '%s' '<LDB><Database><actors><Actor id="0001"><name>Protagonista</name><character_name>Hero1</character_name></Actor></actors></Database></LDB>' > RPG_RT.edb
printf '%s' '<LMU><Map><width>32</width><height>24</height><events><Event id="0001"><name>NPC São João</name><x>3</x><y>4</y><pages><EventPage id="0001"><event_commands><EventCommand><code>101</code><indent>0</indent><string>Olá, mundo!</string><parameters>0 0</parameters></EventCommand></event_commands></EventPage></pages></Event></events></Map></LMU>' > Map0001.emu
"#
            }
            "invalid_xml" => {
                r#"#!/bin/sh
printf '%s' '<LMT>' > RPG_RT.emt
printf '%s' '<LDB>' > RPG_RT.edb
printf '%s' '<LMU>' > Map0001.emu
"#
            }
            "failure" => "#!/bin/sh\nprintf '%s\\n' 'fixture conversion failure' >&2\nexit 7\n",
            _ => panic!("unknown fake converter mode"),
        };
        fs::write(&path, script).unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&path, permissions).unwrap();
        path
    }

    fn has_error(report: &InspectReport, code: &str) -> bool {
        report
            .diagnostics
            .iter()
            .any(|item| item.code == code && item.severity == "error")
    }

    #[test]
    fn inspects_fixture_through_private_copy_with_utf8_path_and_title() {
        let (temp, project) = fixture_project("GameTitle=Fixture São João\n".as_bytes());
        let input_names = ["RPG_RT.ini", "RPG_RT.ldb", "RPG_RT.lmt", "Map0001.lmu"];
        let inputs_before = input_names
            .iter()
            .map(|name| fs::read(project.join(name)).unwrap())
            .collect::<Vec<_>>();
        let converter = fake_converter(&temp.0, "valid");

        let report = inspect_project_with_converter(&project, Some(&converter));

        assert!(report.diagnostics.is_empty());
        assert_eq!(report.project_name.as_deref(), Some("Fixture São João"));
        assert_eq!(report.maps.len(), 3);
        assert_eq!(report.maps[2].node_type, MapNodeType::Area);
        assert_eq!(report.maps[2].file, None);
        assert_eq!(report.maps[1].width, Some(32));
        assert_eq!(report.maps[1].height, Some(24));
        assert_eq!(report.actors.len(), 1);
        assert_eq!(report.actors[0].id, 1);
        assert_eq!(report.events.len(), 1);
        assert_eq!(report.events[0].name, "NPC São João");
        assert_eq!(
            report.events[0].page_details[0].commands[0].text.as_deref(),
            Some("Olá, mundo!")
        );
        for (name, original) in input_names.iter().zip(inputs_before) {
            assert_eq!(fs::read(project.join(name)).unwrap(), original);
        }
    }

    #[test]
    fn reports_converter_failure_and_malformed_xml() {
        let (temp, project) = fixture_project(b"GameTitle=Fixture\n");
        let failed_converter = fake_converter(&temp.0, "failure");
        let failed = inspect_project_with_converter(&project, Some(&failed_converter));
        assert!(has_error(&failed, "lcf_conversion_failed"));

        let invalid_converter = fake_converter(&temp.0, "invalid_xml");
        let invalid_xml = inspect_project_with_converter(&project, Some(&invalid_converter));
        assert!(has_error(&invalid_xml, "xml_invalid"));
    }

    #[test]
    fn terminates_a_converter_that_exceeds_its_timeout() {
        let mut command = Command::new("/bin/sleep");
        command.arg("2");
        let started = Instant::now();

        let result = run_converter(&mut command, Duration::from_millis(50));

        assert!(matches!(result, Err(ConverterFailure::Timeout)));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn reports_unsupported_ini_encoding_without_losing_lcf_inventory() {
        let (temp, project) = fixture_project(b"GameTitle=Fixture-\xff\n");
        let converter = fake_converter(&temp.0, "valid");

        let report = inspect_project_with_converter(&project, Some(&converter));

        assert_eq!(report.maps.len(), 3);
        assert_eq!(report.events.len(), 1);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|item| item.code == "ini_encoding_unsupported" && item.severity == "warning")
        );
    }

    #[test]
    fn warns_when_runtime_has_no_pe_file_version() {
        let (temp, project) = fixture_project(b"GameTitle=Fixture\n");
        fs::write(project.join("RPG_RT.exe"), b"not a PE executable").unwrap();
        let converter = fake_converter(&temp.0, "valid");

        let report = inspect_project_with_converter(&project, Some(&converter));

        assert_eq!(report.maps.len(), 3);
        assert_eq!(report.engine_version, None);
        assert!(report.diagnostics.iter().any(|item| {
            item.code == "runtime_version_unavailable" && item.severity == "warning"
        }));
    }

    #[test]
    fn creates_private_temporary_directories() {
        let temp = create_temporary_directory().unwrap();
        let permissions = fs::metadata(&temp.0).unwrap().permissions();
        assert_eq!(permissions.mode() & 0o077, 0);
    }
}
