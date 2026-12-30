//! Versioned contracts for the Mega Drive / SGDK compiler backend (P2).
//!
//! Defines the explicit boundary `IR v1.5 + Assets -> BackendPlan -> SGDK Artifacts`
//! without coupling the neutral IR (`md-ir`) to Mega Drive hardware details.

use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::{IrDocument, IrMapKind};
use std::collections::BTreeMap;

/// Canonical identifier for the Mega Drive / SGDK backend.
pub const BACKEND_ID: &str = "megadrive-sgdk";
/// Version of the backend compiler contract.
pub const BACKEND_CONTRACT_VERSION: &str = "1.0";
/// Schema identifier for reproducible build manifests emitted by the compiler.
pub const BACKEND_MANIFEST_SCHEMA: &str = "sgd.md_backend_manifest.v1";
/// Neutral IR schema versions explicitly accepted by this backend.
pub const SUPPORTED_IR_VERSIONS: &[&str] = &["1.4", "1.5"];

/// Mega Drive physical hardware budget limits enforced by the compiler.
pub const MD_MAX_VRAM_BYTES_LIMIT: usize = 65_536;
pub const MD_MAX_DMA_BYTES_PER_FRAME_LIMIT: usize = 7_680;
pub const MD_CRAM_BANK_COUNT: usize = 4;
pub const MD_COLORS_PER_CRAM_BANK: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendPaletteMode {
    Pal02Default,
    Pal01Fallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendDiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendDiagnostic {
    pub code: String,
    pub severity: BackendDiagnosticSeverity,
    pub stage: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendCapabilities {
    pub palette_modes: Vec<String>,
    pub supports_autotiles: bool,
    pub supports_charset_24x32: bool,
    pub supports_tile_events_16x16: bool,
    pub supports_battle_atb: bool,
    pub supports_xgm2_audio: bool,
    pub supports_sram_save: bool,
    pub supports_terrain_runtime: bool,
    pub supports_vehicle_runtime: bool,
}

impl Default for BackendCapabilities {
    fn default() -> Self {
        Self {
            palette_modes: vec![
                "pal02_oklab_chromatic_ramps".to_owned(),
                "pal01_global_baseline".to_owned(),
            ],
            supports_autotiles: true,
            supports_charset_24x32: true,
            supports_tile_events_16x16: true,
            supports_battle_atb: true,
            supports_xgm2_audio: true,
            supports_sram_save: true,
            supports_terrain_runtime: false,
            supports_vehicle_runtime: false,
        }
    }
}

/// Typed, CLI-independent backend compilation configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendCompileConfig {
    pub require_real_assets: bool,
    pub palette_mode: BackendPaletteMode,
    pub event_skip_unsupported: bool,
    pub selected_map_id: Option<u32>,
    pub start_x: Option<u32>,
    pub start_y: Option<u32>,
    pub selected_troop_id: Option<u32>,
}

/// Explicit hardware budget stage output distinguishing map storage, explore scene,
/// battle scene, and per-frame DMA against Mega Drive hardware limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendHardwareBudget {
    pub map_storage_vram_bytes: usize,
    pub explore_vram_bytes: usize,
    pub battle_vram_bytes: usize,
    pub explore_dma_bytes_per_frame: usize,
    pub battle_dma_bytes_per_frame: usize,
    pub cram_banks_used: usize,
    pub max_vram_bytes: usize,
    pub max_dma_bytes_per_frame: usize,
    pub fits_all: bool,
}

impl BackendHardwareBudget {
    pub fn evaluate(
        map_storage_vram_bytes: usize,
        explore_vram_bytes: usize,
        battle_vram_bytes: usize,
        explore_dma_bytes_per_frame: usize,
        battle_dma_bytes_per_frame: usize,
    ) -> (Self, Vec<BackendDiagnostic>) {
        let mut diagnostics = Vec::new();
        if map_storage_vram_bytes > MD_MAX_VRAM_BYTES_LIMIT {
            diagnostics.push(BackendDiagnostic {
                code: "budget_map_vram_overflow".to_owned(),
                severity: BackendDiagnosticSeverity::Error,
                stage: "hardware_validation".to_owned(),
                message: format!(
                    "map storage VRAM {map_storage_vram_bytes} B exceeds Mega Drive limit {MD_MAX_VRAM_BYTES_LIMIT} B"
                ),
            });
        }
        if explore_vram_bytes > MD_MAX_VRAM_BYTES_LIMIT {
            diagnostics.push(BackendDiagnostic {
                code: "budget_explore_vram_overflow".to_owned(),
                severity: BackendDiagnosticSeverity::Error,
                stage: "hardware_validation".to_owned(),
                message: format!(
                    "explore scene VRAM {explore_vram_bytes} B exceeds Mega Drive limit {MD_MAX_VRAM_BYTES_LIMIT} B"
                ),
            });
        }
        if battle_vram_bytes > MD_MAX_VRAM_BYTES_LIMIT {
            diagnostics.push(BackendDiagnostic {
                code: "budget_battle_vram_overflow".to_owned(),
                severity: BackendDiagnosticSeverity::Error,
                stage: "hardware_validation".to_owned(),
                message: format!(
                    "battle scene VRAM {battle_vram_bytes} B exceeds Mega Drive limit {MD_MAX_VRAM_BYTES_LIMIT} B"
                ),
            });
        }
        if explore_dma_bytes_per_frame > MD_MAX_DMA_BYTES_PER_FRAME_LIMIT {
            diagnostics.push(BackendDiagnostic {
                code: "budget_explore_dma_overflow".to_owned(),
                severity: BackendDiagnosticSeverity::Error,
                stage: "hardware_validation".to_owned(),
                message: format!(
                    "explore DMA {explore_dma_bytes_per_frame} B/frame exceeds limit {MD_MAX_DMA_BYTES_PER_FRAME_LIMIT} B/frame"
                ),
            });
        }
        if battle_dma_bytes_per_frame > MD_MAX_DMA_BYTES_PER_FRAME_LIMIT {
            diagnostics.push(BackendDiagnostic {
                code: "budget_battle_dma_overflow".to_owned(),
                severity: BackendDiagnosticSeverity::Error,
                stage: "hardware_validation".to_owned(),
                message: format!(
                    "battle DMA {battle_dma_bytes_per_frame} B/frame exceeds limit {MD_MAX_DMA_BYTES_PER_FRAME_LIMIT} B/frame"
                ),
            });
        }
        let fits_all = diagnostics.is_empty();
        (
            Self {
                map_storage_vram_bytes,
                explore_vram_bytes,
                battle_vram_bytes,
                explore_dma_bytes_per_frame,
                battle_dma_bytes_per_frame,
                cram_banks_used: MD_CRAM_BANK_COUNT,
                max_vram_bytes: MD_MAX_VRAM_BYTES_LIMIT,
                max_dma_bytes_per_frame: MD_MAX_DMA_BYTES_PER_FRAME_LIMIT,
                fits_all,
            },
            diagnostics,
        )
    }
}

/// Versioned, deterministic build manifest emitted alongside SGDK artifacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendBuildManifest {
    pub schema: String,
    pub backend_id: String,
    pub backend_version: String,
    pub ir_version: String,
    pub project_id: String,
    pub project_revision: String,
    pub selected_map_id: u32,
    pub capabilities: BackendCapabilities,
    pub config: BackendCompileConfig,
    pub hardware_budget: BackendHardwareBudget,
    pub input_hashes: BTreeMap<String, String>,
    pub output_hashes: BTreeMap<String, String>,
    pub diagnostics: Vec<BackendDiagnostic>,
}

/// Validates an incoming neutral `IrDocument` and `BackendCompileConfig` before running
/// any backend compilation pass (fail-closed on unsupported IR versions or invalid map targets).
pub fn validate_ir_for_backend(
    doc: &IrDocument,
    cfg: &BackendCompileConfig,
) -> Result<Vec<BackendDiagnostic>, String> {
    if !SUPPORTED_IR_VERSIONS.contains(&doc.ir_version.as_str()) {
        return Err(format!(
            "unsupported IR schema version '{}' for backend '{}' v{} (supported: {:?})",
            doc.ir_version, BACKEND_ID, BACKEND_CONTRACT_VERSION, SUPPORTED_IR_VERSIONS
        ));
    }

    if cfg.start_x.is_some() != cfg.start_y.is_some() {
        return Err(
            "invalid backend config: start_x and start_y must be provided together".to_owned(),
        );
    }

    let mut diagnostics = Vec::new();
    let playable_maps: Vec<_> = doc
        .maps
        .iter()
        .filter(|m| m.kind == IrMapKind::Map && m.id > 0)
        .collect();
    if playable_maps.is_empty() {
        return Err("IR document contains no playable Map nodes (id > 0)".to_owned());
    }

    if let Some(target_map_id) = cfg.selected_map_id {
        let Some(map) = playable_maps.iter().find(|m| m.id == target_map_id) else {
            return Err(format!(
                "requested map_id={target_map_id} does not exist in IR document"
            ));
        };
        if let (Some(sx), Some(sy)) = (cfg.start_x, cfg.start_y)
            && let (Some(w), Some(h)) = (map.width, map.height)
            && (sx >= w || sy >= h)
        {
            return Err(format!(
                "override start ({sx},{sy}) is out of bounds for map_id={target_map_id} ({w}x{h})"
            ));
        }
    }

    if !doc.unknown_chunks.is_empty() {
        diagnostics.push(BackendDiagnostic {
            code: "backend_ir_contains_unknown_chunks".to_owned(),
            severity: BackendDiagnosticSeverity::Warning,
            stage: "input_validation".to_owned(),
            message: format!(
                "IR carries {} unknown LCF chunk(s); preserved as provenance only",
                doc.unknown_chunks.len()
            ),
        });
    }

    Ok(diagnostics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgd_maker_md_ir::{IR_SCHEMA_VERSION, IrMap, IrProjectMetadata};

    fn minimal_ir_doc(ir_version: &str) -> IrDocument {
        IrDocument {
            ir_version: ir_version.to_owned(),
            source: IrProjectMetadata {
                project_id: "test-proj".to_owned(),
                project_revision: "rev1".to_owned(),
                project_name: Some("Test".to_owned()),
                source_engine: "rpg_maker_2003".to_owned(),
                player_start: None,
                starting_party_actor_ids: vec![1],
            },
            maps: vec![IrMap {
                id: 2,
                name: "House".to_owned(),
                parent_id: Some(0),
                kind: IrMapKind::Map,
                width: Some(20),
                height: Some(15),
                chipset_id: Some(1),
                scroll_type: Some(0),
                lower_layer: vec![5000; 300],
                upper_layer: vec![10000; 300],
                events: Vec::new(),
            }],
            actors: Vec::new(),
            classes: Vec::new(),
            skills: Vec::new(),
            items: Vec::new(),
            states: Vec::new(),
            attributes: Vec::new(),
            animations: Vec::new(),
            enemies: Vec::new(),
            troops: Vec::new(),
            battler_animations: Vec::new(),
            chipsets: Vec::new(),
            common_events: Vec::new(),
            system: None,
            terrains: Vec::new(),
            vehicles: Vec::new(),
            terms: None,
            unknown_chunks: Vec::new(),
        }
    }

    fn default_cfg() -> BackendCompileConfig {
        BackendCompileConfig {
            require_real_assets: true,
            palette_mode: BackendPaletteMode::Pal02Default,
            event_skip_unsupported: false,
            selected_map_id: Some(2),
            start_x: Some(10),
            start_y: Some(7),
            selected_troop_id: None,
        }
    }

    #[test]
    fn rejects_unsupported_ir_schema_version() {
        let doc = minimal_ir_doc("2.0-future");
        let err = validate_ir_for_backend(&doc, &default_cfg())
            .expect_err("future IR version must be rejected");
        assert!(err.contains("unsupported IR schema version"));
    }

    #[test]
    fn accepts_ir_v1_4_and_v1_5_and_rejects_missing_or_oob_map() {
        for ver in ["1.4", IR_SCHEMA_VERSION] {
            let doc = minimal_ir_doc(ver);
            assert!(validate_ir_for_backend(&doc, &default_cfg()).is_ok());
        }

        let doc = minimal_ir_doc(IR_SCHEMA_VERSION);
        let mut missing_map = default_cfg();
        missing_map.selected_map_id = Some(99);
        assert!(validate_ir_for_backend(&doc, &missing_map).is_err());

        let mut oob = default_cfg();
        oob.start_x = Some(20);
        assert!(validate_ir_for_backend(&doc, &oob).is_err());

        let mut half_coords = default_cfg();
        half_coords.start_y = None;
        assert!(validate_ir_for_backend(&doc, &half_coords).is_err());
    }

    #[test]
    fn hardware_budget_detects_vram_and_dma_overflows_explicitly() {
        let (ok_budget, ok_diags) =
            BackendHardwareBudget::evaluate(19_008, 32_992, 54_944, 1_920, 7_040);
        assert!(ok_budget.fits_all);
        assert!(ok_diags.is_empty());

        let (bad_budget, bad_diags) =
            BackendHardwareBudget::evaluate(19_008, 70_000, 54_944, 1_920, 8_192);
        assert!(!bad_budget.fits_all);
        assert!(
            bad_diags
                .iter()
                .any(|d| d.code == "budget_explore_vram_overflow")
        );
        assert!(
            bad_diags
                .iter()
                .any(|d| d.code == "budget_battle_dma_overflow")
        );
    }

    #[test]
    fn build_manifest_serializes_deterministically() {
        let (budget, diags) = BackendHardwareBudget::evaluate(19_008, 32_992, 54_944, 1_920, 7_040);
        let mut inputs = BTreeMap::new();
        inputs.insert("Interior".to_owned(), "abc".to_owned());
        let mut outputs = BTreeMap::new();
        outputs.insert("md06_assets.h".to_owned(), "def".to_owned());
        let m1 = BackendBuildManifest {
            schema: BACKEND_MANIFEST_SCHEMA.to_owned(),
            backend_id: BACKEND_ID.to_owned(),
            backend_version: BACKEND_CONTRACT_VERSION.to_owned(),
            ir_version: IR_SCHEMA_VERSION.to_owned(),
            project_id: "p".to_owned(),
            project_revision: "r".to_owned(),
            selected_map_id: 2,
            capabilities: BackendCapabilities::default(),
            config: default_cfg(),
            hardware_budget: budget,
            input_hashes: inputs,
            output_hashes: outputs,
            diagnostics: diags,
        };
        let j1 = serde_json::to_string_pretty(&m1).expect("json 1");
        let j2 = serde_json::to_string_pretty(&m1).expect("json 2");
        assert_eq!(j1, j2);
    }
}
