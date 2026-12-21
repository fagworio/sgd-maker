//! Versioned scene palette requests and deterministic bank planning.
//!
//! This first PAL.02 slice plans exact BGR9 colors only. It deliberately does
//! not quantize, reserve banks by asset category, or infer opaque index zero.

use crate::palette::{COLORS_PER_PALETTE, MAX_PALETTES, MdPalette, USABLE_COLORS_PER_PALETTE};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const SCENE_PALETTE_REQUEST_SCHEMA: &str = "sgd.scene_palette_request.v1";
pub const SCENE_PALETTE_PLAN_SCHEMA: &str = "sgd.scene_palette_plan.v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilePaletteRequestV1 {
    /// Stable source tile identity (8x8), independent of its final VRAM index.
    pub tile_id: u32,
    /// Distinct opaque colors encoded as Mega Drive BGR9 values.
    pub opaque_bgr9: Vec<u16>,
    /// Whether source transparency is present. Transparent pixels map to index 0.
    pub has_transparency: bool,
    /// Bit mask of banks this tile may use; bit 0 permits PAL0.
    pub allowed_banks: u8,
    /// Higher values are planned first. This is semantic input, not a bank ID.
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePaletteRequestV1 {
    pub schema: String,
    pub scene_id: String,
    pub tiles: Vec<TilePaletteRequestV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedTilePaletteV1 {
    pub tile_id: u32,
    pub bank: u8,
    /// Source BGR9 color to local 4bpp palette index, sorted by BGR9.
    pub color_indices: Vec<(u16, u8)>,
    pub has_transparency: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePalettePlanV1 {
    pub schema: String,
    pub scene_id: String,
    pub palettes: Vec<MdPalette>,
    pub tiles: Vec<PlannedTilePaletteV1>,
    pub diagnostics: Vec<String>,
}

#[derive(Default)]
struct Bank {
    colors: BTreeSet<u16>,
}

/// Assign tile requests to compatible banks without fixed category ownership.
/// Exact colors are shared across tiles in a bank; over-budget requests remain
/// unassigned and produce diagnostics instead of silently losing colors.
pub fn plan_scene_palettes(request: &ScenePaletteRequestV1) -> ScenePalettePlanV1 {
    let mut diagnostics = Vec::new();
    if request.schema != SCENE_PALETTE_REQUEST_SCHEMA {
        diagnostics.push(format!("unsupported_request_schema:{}", request.schema));
        return ScenePalettePlanV1 {
            schema: SCENE_PALETTE_PLAN_SCHEMA.to_string(),
            scene_id: request.scene_id.clone(),
            palettes: (0..MAX_PALETTES)
                .map(|_| MdPalette { colors: [0; COLORS_PER_PALETTE], used_colors: 1 })
                .collect(),
            tiles: Vec::new(),
            diagnostics,
        };
    }

    let mut tiles = request.tiles.clone();
    tiles.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.tile_id.cmp(&b.tile_id)));
    let mut banks: Vec<Bank> = (0..MAX_PALETTES).map(|_| Bank::default()).collect();
    let mut planned = Vec::new();

    for tile in tiles {
        let colors: BTreeSet<u16> = tile.opaque_bgr9.iter().copied().collect();
        if colors.len() > USABLE_COLORS_PER_PALETTE {
            diagnostics.push(format!("tile_color_overflow:{}:{}", tile.tile_id, colors.len()));
            continue;
        }
        let candidates: Vec<usize> = (0..MAX_PALETTES)
            .filter(|bank| tile.allowed_banks & (1 << bank) != 0)
            .filter(|&bank| banks[bank].colors.union(&colors).count() <= USABLE_COLORS_PER_PALETTE)
            .collect();
        let Some(bank_id) = candidates.into_iter().min_by_key(|&bank| {
            (banks[bank].colors.union(&colors).count() - banks[bank].colors.len(), bank)
        }) else {
            diagnostics.push(format!("tile_bank_conflict:{}", tile.tile_id));
            continue;
        };
        banks[bank_id].colors.extend(colors.iter().copied());
        let color_indices = colors.iter().map(|color| (*color, 0)).collect();
        let assignment = PlannedTilePaletteV1 {
            tile_id: tile.tile_id,
            bank: bank_id as u8,
            color_indices,
            has_transparency: tile.has_transparency,
        };
        planned.push(assignment);
    }

    let palettes = banks
        .iter()
        .map(|bank| {
            let mut colors = [0; COLORS_PER_PALETTE];
            for (index, color) in bank.colors.iter().enumerate() {
                colors[index + 1] = *color;
            }
            MdPalette { colors, used_colors: bank.colors.len() + 1 }
        })
        .collect();
    for assignment in &mut planned {
        let bank_colors = &banks[assignment.bank as usize].colors;
        for (color, index) in &mut assignment.color_indices {
            *index = bank_colors.iter().position(|candidate| candidate == color).unwrap() as u8 + 1;
        }
    }
    planned.sort_by_key(|tile| tile.tile_id);
    ScenePalettePlanV1 {
        schema: SCENE_PALETTE_PLAN_SCHEMA.to_string(),
        scene_id: request.scene_id.clone(),
        palettes,
        tiles: planned,
        diagnostics,
    }
}
