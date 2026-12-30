use serde::{Deserialize, Serialize};

/// Version of the hardware-independent intermediate representation (MD01 / P1b).
pub const IR_SCHEMA_VERSION: &str = "1.5";

/// Top-level hardware-independent intermediate representation of an RPG Maker 2003 project.
///
/// This model intentionally excludes target hardware details (such as Mega Drive VRAM,
/// 15-color palettes, tileplanes, or M68K/Z80 layout) and binary LCF chunk details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrDocument {
    pub ir_version: String,
    pub source: IrProjectMetadata,
    pub maps: Vec<IrMap>,
    pub actors: Vec<IrActor>,
    #[serde(default)]
    pub classes: Vec<IrClass>,
    pub skills: Vec<IrSkill>,
    pub items: Vec<IrItem>,
    #[serde(default)]
    pub states: Vec<IrState>,
    #[serde(default)]
    pub attributes: Vec<IrAttribute>,
    #[serde(default)]
    pub animations: Vec<IrAnimation>,
    #[serde(default)]
    pub enemies: Vec<IrEnemy>,
    #[serde(default)]
    pub troops: Vec<IrTroop>,
    #[serde(default)]
    pub battler_animations: Vec<IrBattlerAnimation>,
    #[serde(default)]
    pub chipsets: Vec<IrChipset>,
    #[serde(default)]
    pub common_events: Vec<IrCommonEvent>,
    #[serde(default)]
    pub system: Option<IrSystemConfig>,
    #[serde(default)]
    pub terrains: Vec<IrTerrain>,
    #[serde(default)]
    pub vehicles: Vec<IrVehicle>,
    #[serde(default)]
    pub terms: Option<IrTerms>,
    #[serde(default)]
    pub unknown_chunks: Vec<IrUnknownChunk>,
}

impl IrDocument {
    /// Serializes the IR document to deterministic, pretty-printed JSON.
    pub fn to_deterministic_json(&self) -> Result<String, serde_json::Error> {
        let mut normalized = self.clone();
        normalized.maps.sort_by_key(|m| m.id);
        for map in &mut normalized.maps {
            map.events.sort_by_key(|e| e.id);
            for ev in &mut map.events {
                ev.pages.sort_by_key(|p| p.id);
            }
        }
        normalized.actors.sort_by_key(|a| a.id);
        normalized.classes.sort_by_key(|c| c.id);
        normalized.skills.sort_by_key(|s| s.id);
        normalized.items.sort_by_key(|i| i.id);
        normalized.states.sort_by_key(|s| s.id);
        normalized.attributes.sort_by_key(|a| a.id);
        normalized.animations.sort_by_key(|animation| animation.id);
        for animation in &mut normalized.animations {
            animation.frames.sort_by_key(|frame| frame.id);
        }
        normalized.enemies.sort_by_key(|e| e.id);
        normalized.troops.sort_by_key(|t| t.id);
        normalized
            .battler_animations
            .sort_by_key(|animation| animation.id);
        for animation in &mut normalized.battler_animations {
            animation.poses.sort_by_key(|pose| pose.id);
        }
        for actor in &mut normalized.actors {
            actor.learned_skills.sort_by_key(|s| (s.level, s.skill_id));
        }
        normalized.chipsets.sort_by_key(|c| c.id);
        normalized.common_events.sort_by_key(|ce| ce.id);
        normalized.terrains.sort_by_key(|t| t.id);
        normalized.unknown_chunks.sort_by(|a, b| {
            (&a.source_file, &a.scope, a.record_id, a.chunk_tag).cmp(&(
                &b.source_file,
                &b.scope,
                b.record_id,
                b.chunk_tag,
            ))
        });
        serde_json::to_string_pretty(&normalized)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrProjectMetadata {
    pub project_id: String,
    pub project_revision: String,
    pub project_name: Option<String>,
    pub source_engine: String,
    pub player_start: Option<IrPlayerStart>,
    #[serde(default = "default_starting_party_actor_ids")]
    pub starting_party_actor_ids: Vec<u32>,
}

fn default_starting_party_actor_ids() -> Vec<u32> {
    vec![1]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrPlayerStart {
    pub map_id: u32,
    pub map_name: Option<String>,
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrMapKind {
    Root,
    Map,
    Area,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrMap {
    pub id: u32,
    pub name: String,
    pub parent_id: Option<u32>,
    pub kind: IrMapKind,
    pub width: Option<u32>,
    pub height: Option<u32>,
    #[serde(default)]
    pub chipset_id: Option<u32>,
    #[serde(default)]
    pub scroll_type: Option<i32>,
    #[serde(default)]
    pub lower_layer: Vec<u32>,
    #[serde(default)]
    pub upper_layer: Vec<u32>,
    #[serde(default)]
    pub events: Vec<IrMapEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrEventTrigger {
    ActionKey,
    PlayerTouch,
    EventTouch,
    Autorun,
    Parallel,
}

impl IrEventTrigger {
    pub fn try_from_rm2k3(code: u32) -> Result<Self, u32> {
        match code {
            0 => Ok(Self::ActionKey),
            1 => Ok(Self::PlayerTouch),
            2 => Ok(Self::EventTouch),
            3 => Ok(Self::Autorun),
            4 => Ok(Self::Parallel),
            other => Err(other),
        }
    }

    pub fn from_rm2k3(code: u32) -> Self {
        Self::try_from_rm2k3(code).unwrap_or(Self::Parallel)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrEventLayer {
    BelowPlayer,
    SameLevel,
    AbovePlayer,
}

impl IrEventLayer {
    pub fn try_from_rm2k3(code: u32) -> Result<Self, u32> {
        match code {
            0 => Ok(Self::BelowPlayer),
            1 => Ok(Self::SameLevel),
            2 => Ok(Self::AbovePlayer),
            other => Err(other),
        }
    }

    pub fn from_rm2k3(code: u32) -> Self {
        Self::try_from_rm2k3(code).unwrap_or(Self::SameLevel)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrCompareOp {
    Equal,
    GreaterEqual,
    LessEqual,
    Greater,
    Less,
    NotEqual,
}

impl IrCompareOp {
    pub fn try_from_rm2k3(code: i32) -> Result<Self, i32> {
        match code {
            0 => Ok(Self::Equal),
            1 => Ok(Self::GreaterEqual),
            2 => Ok(Self::LessEqual),
            3 => Ok(Self::Greater),
            4 => Ok(Self::Less),
            5 => Ok(Self::NotEqual),
            other => Err(other),
        }
    }

    pub fn from_rm2k3(code: i32) -> Self {
        Self::try_from_rm2k3(code).unwrap_or(Self::NotEqual)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrPageCondition {
    pub switch_a_id: Option<u32>,
    pub switch_b_id: Option<u32>,
    pub variable_id: Option<u32>,
    pub variable_value: i32,
    pub compare_op: Option<IrCompareOp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrNpcGraphic {
    pub character_name: String,
    pub character_index: u32,
    pub direction: u8,
    pub pattern: u8,
    pub translucent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrSwitchOp {
    SetOn,
    SetOff,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrVariableOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum IrVariableOperand {
    Constant(i32),
    Variable(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IrConditionKind {
    Switch {
        switch_id: u32,
        expected_on: bool,
    },
    Variable {
        variable_id: u32,
        op: IrCompareOp,
        operand: IrVariableOperand,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum IrChoiceCancelMode {
    Disallow,
    Choice(u8),
    Branch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IrEventCommand {
    ShowMessage {
        lines: Vec<String>,
    },
    ShowChoices {
        options: Vec<String>,
        cancel_mode: IrChoiceCancelMode,
    },
    ChoiceOption {
        option_index: u8,
        label: String,
    },
    ChoiceEnd,
    ControlSwitch {
        switch_id: u32,
        op: IrSwitchOp,
    },
    ControlVariable {
        variable_id: u32,
        op: IrVariableOp,
        operand: IrVariableOperand,
    },
    ConditionalBranch {
        condition: IrConditionKind,
        has_else: bool,
    },
    ElseBranch,
    EndBranch,
    Wait {
        frames: u32,
    },
    TransferPlayer {
        map_id: u32,
        x: u32,
        y: u32,
        direction: u8,
    },
    OpenSaveMenu,
    OpenLoadMenu,
    ChangeFaceGraphic {
        face_name: String,
        face_index: u8,
        position: u8,
        flipped: bool,
    },
    InputNumber {
        digits: u8,
        variable_id: u32,
    },
    TintScreen {
        red: u8,
        green: u8,
        blue: u8,
        saturation: u8,
        frames: u32,
        wait: bool,
    },
    ShowPicture {
        picture_id: u8,
        name: String,
        #[serde(default)]
        use_vars: bool,
        x: i32,
        y: i32,
    },
    MovePicture {
        picture_id: u8,
        #[serde(default)]
        use_vars: bool,
        x: i32,
        y: i32,
        frames: u32,
        wait: bool,
    },
    ErasePicture {
        picture_id: u8,
    },
    KeyInputProcessing {
        variable_id: u32,
        wait: bool,
    },
    MoveEvent {
        target_id: u32,
        step_count: u8,
    },
    ChangeMenuAccess {
        allow: bool,
    },
    ChangeGold {
        decrease: bool,
        amount: u32,
    },
    ChangeItems {
        decrease: bool,
        item_id: u32,
        amount: u32,
    },
    FullHeal,
    CallShop {
        goods: Vec<u32>,
    },
    ShowInn {
        price: u32,
    },
    CallBattle {
        troop_id: u32,
    },
    OpenMainMenu,
    CallCommonEvent {
        common_event_id: u32,
    },
    Label {
        id: u32,
    },
    JumpToLabel {
        id: u32,
    },
    EraseEvent,
    Comment,
    End,
    Unsupported {
        opcode: i32,
        indent: i32,
        text: String,
        parameters: Vec<i32>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrEventPage {
    pub id: u32,
    pub condition: IrPageCondition,
    pub graphic: IrNpcGraphic,
    pub trigger: IrEventTrigger,
    pub layer: IrEventLayer,
    pub overlap_forbidden: bool,
    #[serde(default)]
    pub move_route: Option<IrMoveRoute>,
    pub commands: Vec<IrEventCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrMapEvent {
    pub id: u32,
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub pages: Vec<IrEventPage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrStatCurves {
    #[serde(default)]
    pub max_hp: Vec<i32>,
    #[serde(default)]
    pub max_sp: Vec<i32>,
    #[serde(default)]
    pub attack: Vec<i32>,
    #[serde(default)]
    pub defense: Vec<i32>,
    #[serde(default)]
    pub spirit: Vec<i32>,
    #[serde(default)]
    pub agility: Vec<i32>,
}

impl IrStatCurves {
    pub fn stats_at_level(&self, level: i32) -> Option<[i32; 6]> {
        let idx = usize::try_from(level.saturating_sub(1)).unwrap_or(0);
        let hp = *self.max_hp.get(idx).or_else(|| self.max_hp.last())?;
        let sp = *self.max_sp.get(idx).or_else(|| self.max_sp.last())?;
        let atk = *self.attack.get(idx).or_else(|| self.attack.last())?;
        let def = *self.defense.get(idx).or_else(|| self.defense.last())?;
        let spi = *self.spirit.get(idx).or_else(|| self.spirit.last())?;
        let agi = *self.agility.get(idx).or_else(|| self.agility.last())?;
        Some([hp, sp, atk, def, spi, agi])
    }
}

/// Official RPG Maker 2003 EXP required to advance from `level` to `level + 1`.
pub fn rm2k3_exp_to_next_level(level: u32, base: i32, inflation: i32, correction: i32) -> u32 {
    if level == 0 || level >= 99 {
        return 0;
    }
    let lv = i64::from(level);
    let delta = i64::from(base) + lv * i64::from(inflation) + i64::from(correction);
    delta.clamp(1, 9_999_999) as u32
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrActor {
    pub id: u32,
    pub name: String,
    pub title: Option<String>,
    pub class_id: Option<u32>,
    pub initial_level: Option<i32>,
    pub final_level: Option<i32>,
    pub character: Option<String>,
    #[serde(default)]
    pub character_index: Option<i32>,
    pub face: Option<String>,
    #[serde(default)]
    pub face_index: Option<i32>,
    #[serde(default)]
    pub battle_x: Option<i32>,
    #[serde(default)]
    pub battle_y: Option<i32>,
    #[serde(default)]
    pub battler_animation_id: Option<u32>,
    #[serde(default)]
    pub two_weapon: bool,
    #[serde(default)]
    pub exp_base: Option<i32>,
    #[serde(default)]
    pub exp_inflation: Option<i32>,
    #[serde(default)]
    pub exp_correction: Option<i32>,
    #[serde(default)]
    pub parameters: Option<IrStatCurves>,
    #[serde(default)]
    pub battle_commands: Vec<u32>,
    pub initial_equipment: Option<IrInitialEquipment>,
    pub learned_skills: Vec<IrLearnedSkill>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrBattlerAnimation {
    pub id: u32,
    pub name: String,
    pub speed: Option<i32>,
    pub poses: Vec<IrBattlerAnimationPose>,
    #[serde(default)]
    pub weapons: Vec<IrBattlerAnimationWeapon>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrBattlerAnimationPose {
    pub id: Option<u32>,
    pub name: Option<String>,
    pub battler_name: Option<String>,
    pub battler_index: Option<i32>,
    pub animation_type: Option<i32>,
    pub battle_animation_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrBattlerAnimationWeapon {
    pub id: Option<u32>,
    pub name: Option<String>,
    pub weapon_name: Option<String>,
    pub weapon_index: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrAnimation {
    pub id: u32,
    pub name: String,
    pub animation_name: Option<String>,
    pub large: Option<bool>,
    pub scope: Option<i32>,
    pub position: Option<i32>,
    #[serde(default)]
    pub frames: Vec<IrAnimationFrame>,
    #[serde(default)]
    pub timings: Vec<IrAnimationTiming>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrAnimationTiming {
    pub id: Option<u32>,
    pub frame: Option<i32>,
    pub se_name: Option<String>,
    pub se_volume: Option<i32>,
    pub se_tempo: Option<i32>,
    pub se_balance: Option<i32>,
    pub flash_scope: Option<i32>,
    pub flash_red: Option<i32>,
    pub flash_green: Option<i32>,
    pub flash_blue: Option<i32>,
    pub flash_power: Option<i32>,
    pub screen_shake: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrAnimationFrame {
    pub id: Option<u32>,
    #[serde(default)]
    pub cells: Vec<IrAnimationCellData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrAnimationCellData {
    pub id: Option<u32>,
    pub valid: Option<i32>,
    pub cell_id: Option<i32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub zoom: Option<i32>,
    pub tone_red: Option<i32>,
    pub tone_green: Option<i32>,
    pub tone_blue: Option<i32>,
    pub tone_gray: Option<i32>,
    pub transparency: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrInitialEquipment {
    pub weapon_id: Option<u32>,
    pub shield_id: Option<u32>,
    pub armor_id: Option<u32>,
    pub helmet_id: Option<u32>,
    pub accessory_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrLearnedSkill {
    pub level: i32,
    pub skill_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrSkill {
    pub id: u32,
    pub name: String,
    pub description: Option<String>,
    pub kind: Option<i32>,
    pub scope: Option<i32>,
    pub sp_cost: Option<i32>,
    pub power: Option<i32>,
    pub hit: Option<i32>,
    pub animation_id: Option<i32>,
    pub switch_id: Option<u32>,
    #[serde(default)]
    pub occasion_field: Option<bool>,
    #[serde(default)]
    pub occasion_battle: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrItemKind {
    Common,
    Weapon,
    Shield,
    Armor,
    Helmet,
    Accessory,
    Medicine,
    Book,
    Material,
    Special,
    Switch,
    Unknown,
}

impl IrItemKind {
    pub fn from_rm2k3_type(code: Option<i32>) -> Self {
        match code {
            Some(0) => Self::Common,
            Some(1) => Self::Weapon,
            Some(2) => Self::Shield,
            Some(3) => Self::Armor,
            Some(4) => Self::Helmet,
            Some(5) => Self::Accessory,
            Some(6) => Self::Medicine,
            Some(7) => Self::Book,
            Some(8) => Self::Material,
            Some(9) => Self::Special,
            Some(10) => Self::Switch,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrEquipmentStats {
    pub atk: i32,
    pub def: i32,
    pub spi: i32,
    pub agi: i32,
    pub two_handed: bool,
    pub sp_cost: i32,
    pub hit: i32,
    pub critical_hit: i32,
    pub animation_id: Option<u32>,
    pub weapon_animation: Option<i32>,
    pub state_chance: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrItem {
    pub id: u32,
    pub name: String,
    pub description: Option<String>,
    pub kind: IrItemKind,
    pub price: Option<i32>,
    pub uses: Option<i32>,
    pub equipment_stats: Option<IrEquipmentStats>,
    #[serde(default)]
    pub recover_hp: Option<i32>,
    #[serde(default)]
    pub recover_hp_rate: Option<i32>,
    #[serde(default)]
    pub recover_sp: Option<i32>,
    #[serde(default)]
    pub recover_sp_rate: Option<i32>,
    pub occasion_field: Option<bool>,
    pub occasion_battle: Option<bool>,
    #[serde(default)]
    pub actor_set: Vec<bool>,
    #[serde(default)]
    pub class_set: Vec<bool>,
    #[serde(default)]
    pub state_set: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrDiagnosticSeverity {
    Info,
    Warning,
}

/// Non-blocking compatibility or export diagnostic emitted separately from the IR payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrDiagnostic {
    pub code: String,
    pub severity: IrDiagnosticSeverity,
    pub scope: String,
    pub target_id: Option<u32>,
    pub message: String,
}

/// Result of loading an RM2K3 project into MD01+ IR: the neutral IR plus non-blocking diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrBundle {
    pub document: IrDocument,
    pub compatibility_diagnostics: Vec<IrDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrClass {
    pub id: u32,
    pub name: String,
    pub two_weapon: bool,
    pub lock_equipment: bool,
    pub auto_battle: bool,
    pub super_guard: bool,
    #[serde(default)]
    pub exp_base: Option<i32>,
    #[serde(default)]
    pub exp_inflation: Option<i32>,
    #[serde(default)]
    pub exp_correction: Option<i32>,
    #[serde(default)]
    pub parameters: Option<IrStatCurves>,
    #[serde(default)]
    pub battler_animation_id: Option<u32>,
    #[serde(default)]
    pub battle_commands: Vec<u32>,
    pub skill_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrState {
    pub id: u32,
    pub name: String,
    pub state_type: Option<i32>,
    pub priority: Option<i32>,
    pub restriction: Option<i32>,
    pub persistence: Option<i32>,
    pub hold_turn: i32,
    pub auto_release_prob: i32,
    pub affect_type: i32,
    pub affect_attack: bool,
    pub affect_defense: bool,
    pub affect_spirit: bool,
    pub affect_agility: bool,
    #[serde(default)]
    pub battler_animation_id: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrAttributeKind {
    Physical,
    Magical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrAttribute {
    pub id: u32,
    pub name: String,
    pub kind: IrAttributeKind,
    pub a_rate: i32,
    pub b_rate: i32,
    pub c_rate: i32,
    pub d_rate: i32,
    pub e_rate: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrEnemy {
    pub id: u32,
    pub name: String,
    pub battler_name: Option<String>,
    #[serde(default)]
    pub battler_hue: Option<i32>,
    #[serde(default)]
    pub transparent: Option<bool>,
    pub max_hp: i32,
    pub max_sp: i32,
    pub attack: i32,
    pub defense: i32,
    pub spirit: i32,
    pub agility: i32,
    pub exp: i32,
    pub gold: i32,
    pub drop_id: Option<i32>,
    pub action_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrTroopMember {
    pub id: u32,
    pub enemy_id: u32,
    pub x: i32,
    pub y: i32,
    pub invisible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrTroop {
    pub id: u32,
    pub name: String,
    pub member_count: usize,
    pub page_count: usize,
    #[serde(default)]
    pub auto_alignment: Option<bool>,
    #[serde(default)]
    pub terrain_set: Option<Vec<bool>>,
    #[serde(default)]
    pub appear_randomly: Option<bool>,
    #[serde(default)]
    pub members: Vec<IrTroopMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrChipset {
    pub id: u32,
    pub name: String,
    pub chipset_name: String,
    #[serde(default)]
    pub terrain_data: Vec<u16>,
    #[serde(default)]
    pub lower_masks: Vec<u8>,
    #[serde(default)]
    pub upper_masks: Vec<u8>,
    pub animation_type: u32,
    pub animation_speed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrMoveCommand {
    pub code: u32,
    pub string_param: String,
    #[serde(default)]
    pub parameters: Vec<i32>,
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrMoveRoute {
    #[serde(default)]
    pub commands: Vec<IrMoveCommand>,
    pub repeat: bool,
    pub skippable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrCommonEvent {
    pub id: u32,
    pub name: String,
    pub trigger: u32,
    pub switch_flag: bool,
    pub switch_id: u32,
    #[serde(default)]
    pub commands: Vec<IrEventCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrMusic {
    pub name: String,
    pub fadein: u32,
    pub volume: u32,
    pub tempo: u32,
    pub balance: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrSound {
    pub name: String,
    pub volume: u32,
    pub tempo: u32,
    pub balance: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrBattleCommand {
    pub id: u32,
    pub name: String,
    /// RM2K3 BattleCommand type: 0=Attack, 1=Skill, 2=SubSkill, 3=Defend, 4=Item, 5=Escape, 6=LinkEvent.
    pub command_type: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrSystemConfig {
    pub ldb_id: u32,
    pub boat_name: String,
    pub ship_name: String,
    pub airship_name: String,
    pub title_name: String,
    pub gameover_name: String,
    pub system_name: String,
    pub system2_name: String,
    #[serde(default)]
    pub party: Vec<u32>,
    #[serde(default)]
    pub menu_commands: Vec<u16>,
    #[serde(default)]
    pub battle_type: Option<i32>,
    #[serde(default)]
    pub battle_commands: Vec<IrBattleCommand>,
    pub title_music: IrMusic,
    pub battle_music: IrMusic,
    pub battle_end_music: IrMusic,
    pub inn_music: IrMusic,
    pub cursor_se: IrSound,
    pub decision_se: IrSound,
    pub cancel_se: IrSound,
    pub buzzer_se: IrSound,
    pub message_stretch: u32,
    pub font_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrTerrain {
    pub id: u32,
    pub name: String,
    pub damage: i32,
    pub encounter_rate: u32,
    pub background_name: String,
    pub boat_pass: bool,
    pub ship_pass: bool,
    pub airship_pass: bool,
    pub airship_land: bool,
    pub bush_depth: u32,
    pub footstep: Option<IrSound>,
    pub on_damage_se: bool,
    pub background_type: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IrVehicleKind {
    Boat,
    Ship,
    Airship,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrVehicle {
    pub kind: IrVehicleKind,
    pub character_name: String,
    pub character_index: u32,
    pub bgm: IrMusic,
    pub start_map_id: u32,
    pub start_x: u32,
    pub start_y: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct IrTerms {
    pub encounter: String,
    pub special_combat: String,
    pub escape_success: String,
    pub escape_failure: String,
    pub victory: String,
    pub defeat: String,
    pub exp_received: String,
    pub gold_received_a: String,
    pub gold_received_b: String,
    pub item_received: String,
    pub attacking: String,
    pub gold: String,
    pub battle_fight: String,
    pub battle_auto: String,
    pub battle_escape: String,
    pub command_attack: String,
    pub command_defend: String,
    pub command_item: String,
    pub command_skill: String,
    pub menu_equipment: String,
    pub menu_save: String,
    pub menu_quit: String,
    pub new_game: String,
    pub load_game: String,
    pub exit_game: String,
    pub status: String,
    pub level: String,
    pub health_points: String,
    pub spirit_points: String,
    pub normal_status: String,
    pub exp_short: String,
    pub lvl_short: String,
    pub hp_short: String,
    pub sp_short: String,
    pub sp_cost: String,
    pub attack: String,
    pub defense: String,
    pub spirit: String,
    pub agility: String,
    pub weapon: String,
    pub shield: String,
    pub armor: String,
    pub helmet: String,
    pub accessory: String,
    pub save_game_message: String,
    pub load_game_message: String,
    pub file: String,
    pub exit_game_message: String,
    pub yes: String,
    pub no: String,
    #[serde(default)]
    pub row: String,
    #[serde(default)]
    pub order: String,
    #[serde(default)]
    pub wait_on: String,
    #[serde(default)]
    pub wait_off: String,
    #[serde(default)]
    pub shop_greeting: String,
    #[serde(default)]
    pub shop_buy: String,
    #[serde(default)]
    pub shop_sell: String,
    #[serde(default)]
    pub shop_leave: String,
    #[serde(default)]
    pub shop_buy_select: String,
    #[serde(default)]
    pub shop_sell_select: String,
    #[serde(default)]
    pub possessed_items: String,
    #[serde(default)]
    pub equipped_items: String,
    #[serde(default)]
    pub inn_greeting_1: String,
    #[serde(default)]
    pub inn_greeting_2: String,
    #[serde(default)]
    pub inn_accept: String,
    #[serde(default)]
    pub inn_cancel: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrUnknownChunk {
    pub source_file: String,
    pub scope: String,
    pub record_id: Option<u32>,
    pub chunk_tag: u32,
}
