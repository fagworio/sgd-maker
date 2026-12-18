use crate::palette::{GfxDiagnostic, MAX_PALETTES};
use crate::tiles::BYTES_PER_TILE_4BPP;
use serde::{Deserialize, Serialize};

pub const VRAM_BUDGET_BYTES: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VramBudgetReport {
    pub vram_limit_bytes: usize,
    pub total_input_tiles: usize,
    pub unique_tiles: usize,
    pub tile_vram_bytes: usize,
    pub saved_vram_bytes: usize,
    pub palette_count: usize,
    pub max_palettes: usize,
    pub within_budget: bool,
    pub diagnostics: Vec<GfxDiagnostic>,
}

/// Evaluates Mega Drive 64 KiB VRAM and 4-palette budget in a separate diagnostic pass.
pub fn evaluate_vram_budget(
    unique_tiles: usize,
    palette_count: usize,
    total_input_tiles: usize,
) -> VramBudgetReport {
    let tile_vram_bytes = unique_tiles * BYTES_PER_TILE_4BPP;
    let raw_bytes = total_input_tiles * BYTES_PER_TILE_4BPP;
    let saved_vram_bytes = raw_bytes.saturating_sub(tile_vram_bytes);
    let mut diagnostics = Vec::new();
    let mut within_budget = true;

    if tile_vram_bytes > VRAM_BUDGET_BYTES {
        within_budget = false;
        diagnostics.push(GfxDiagnostic {
            code: "gfx_vram_budget_exceeded".to_string(),
            severity: "error".to_string(),
            message: format!(
                "Tile VRAM usage ({tile_vram_bytes} bytes) exceeds 64 KiB ({VRAM_BUDGET_BYTES} bytes)."
            ),
        });
    } else if tile_vram_bytes * 5 > VRAM_BUDGET_BYTES * 4 {
        diagnostics.push(GfxDiagnostic {
            code: "gfx_vram_budget_high".to_string(),
            severity: "warning".to_string(),
            message: format!(
                "Tile VRAM usage ({tile_vram_bytes} bytes) exceeds 80% of 64 KiB budget."
            ),
        });
    }

    if palette_count > MAX_PALETTES {
        within_budget = false;
        diagnostics.push(GfxDiagnostic {
            code: "gfx_palette_budget_exceeded".to_string(),
            severity: "error".to_string(),
            message: format!(
                "Palette count ({palette_count}) exceeds Mega Drive limit ({MAX_PALETTES})."
            ),
        });
    }

    VramBudgetReport {
        vram_limit_bytes: VRAM_BUDGET_BYTES,
        total_input_tiles,
        unique_tiles,
        tile_vram_bytes,
        saved_vram_bytes,
        palette_count,
        max_palettes: MAX_PALETTES,
        within_budget,
        diagnostics,
    }
}
