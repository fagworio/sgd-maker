//! Versioned scene palette requests and deterministic bank planning.
//!
//! This first PAL.02 slice plans exact BGR9 colors only. It deliberately does
//! not quantize, reserve banks by asset category, or infer opaque index zero.

use crate::palette::{
    COLORS_PER_PALETTE, MAX_PALETTES, MdPalette, USABLE_COLORS_PER_PALETTE,
    bgr9_weighted_distance_sq,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCENE_PALETTE_REQUEST_SCHEMA: &str = "sgd.scene_palette_request.v1";
pub const SCENE_PALETTE_PLAN_SCHEMA: &str = "sgd.scene_palette_plan.v1";
pub const SCENE_PALETTE_REQUEST_V2_SCHEMA: &str = "sgd.scene_palette_request.v2";
pub const SCENE_PALETTE_PLAN_V2_SCHEMA: &str = "sgd.scene_palette_plan.v2";
pub const SCENE_PALETTE_REQUEST_V3_SCHEMA: &str = "sgd.scene_palette_request.v3";
pub const SCENE_PALETTE_PLAN_V3_SCHEMA: &str = "sgd.scene_palette_plan.v3";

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilePaletteRequestV2 {
    pub tile_id: u32,
    /// BGR9 color occurrences in this source tile (and compatible animation frames).
    pub color_histogram: Vec<(u16, u32)>,
    pub has_transparency: bool,
    pub allowed_banks: u8,
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePaletteRequestV2 {
    pub schema: String,
    pub scene_id: String,
    pub tiles: Vec<TilePaletteRequestV2>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedTilePaletteV2 {
    pub tile_id: u32,
    pub bank: u8,
    pub color_indices: Vec<(u16, u8)>,
    pub has_transparency: bool,
    pub weighted_distance: u64,
    pub source_colors: usize,
    pub output_colors: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePalettePlanV2 {
    pub schema: String,
    pub scene_id: String,
    pub palettes: Vec<MdPalette>,
    pub tiles: Vec<PlannedTilePaletteV2>,
    pub diagnostics: Vec<String>,
    pub iterations: u8,
    pub total_weighted_distance: u64,
}

/// Asset category carried across the palette-planner boundary without depending on md-assets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaletteAssetCategoryV1 {
    ChipSet,
    CharSet,
    BattleCharSet,
    Monster,
    Backdrop,
    System,
    System2,
    Battle,
    Battle2,
    FaceSet,
    Weapon,
    Panorama,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaletteAssetOriginV1 {
    Project,
    Rtp { root_index: u32 },
}

/// Paths are deliberately omitted: content hash + logical name + origin provide provenance
/// without leaking machine-specific project/RTP locations into generated reports.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PaletteAssetIdentityV1 {
    pub category: PaletteAssetCategoryV1,
    pub logical_name: String,
    pub source_sha256: String,
    pub origin: PaletteAssetOriginV1,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PaletteTileRegionV1 {
    LowerStatic,
    UpperStatic,
    Autotile { block: u8 },
    Water { frame: u8 },
    CAnimation,
    SpriteFrame { frame: u16 },
    ImageRegion,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PaletteTileIdentityV1 {
    pub asset: PaletteAssetIdentityV1,
    pub region: PaletteTileRegionV1,
    /// 8x8 source-sheet tile index within `region`, before deduplication/VRAM packing.
    pub source_tile_index: u16,
}

/// Constraints stay per tile and do not assign a bank to an asset category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteConstraintsV1 {
    pub allowed_bank_mask: u8,
    /// Explicit output index for transparent source pixels; `None` means opaque source.
    pub transparent_index: Option<u8>,
    /// Relative semantic importance used by the quantizer, not a palette-bank identifier.
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilePaletteRequestV3 {
    pub identity: PaletteTileIdentityV1,
    pub color_histogram: Vec<(u16, u32)>,
    pub constraints: PaletteConstraintsV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePaletteRequestV3 {
    pub schema: String,
    pub scene_id: String,
    pub assets: Vec<PaletteAssetIdentityV1>,
    pub tiles: Vec<TilePaletteRequestV3>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaletteDiagnosticCodeV1 {
    UnsupportedSchema,
    DuplicateAssetIdentity,
    UnknownAssetIdentity,
    DuplicateTileIdentity,
    InvalidConstraints,
    TileColorOverflow,
    BankConflict,
    NoPermittedBank,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteDiagnosticV1 {
    pub code: PaletteDiagnosticCodeV1,
    pub tile: Option<PaletteTileIdentityV1>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedTilePaletteV3 {
    pub identity: PaletteTileIdentityV1,
    pub bank: u8,
    pub color_indices: Vec<(u16, u8)>,
    pub transparent_index: Option<u8>,
    pub weighted_distance: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteAssignmentPlanV3 {
    pub schema: String,
    pub scene_id: String,
    pub palettes: Vec<MdPalette>,
    pub tiles: Vec<PlannedTilePaletteV3>,
    pub diagnostics: Vec<PaletteDiagnosticV1>,
    pub iterations: u8,
    pub total_weighted_distance: u64,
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

fn quantization_distance(a: u16, b: u16) -> u64 {
    bgr9_weighted_distance_sq(a, b)
}

fn nearest_palette_color(color: u16, palette: &[u16]) -> (usize, u64) {
    palette
        .iter()
        .enumerate()
        .map(|(index, candidate)| (index, quantization_distance(color, *candidate)))
        .min_by_key(|(index, distance)| (*distance, *index))
        .unwrap_or((0, u64::MAX))
}

fn histogram_error(histogram: &[(u16, u32)], palette: &[u16]) -> u64 {
    histogram.iter().fold(0u64, |total, (color, count)| {
        total.saturating_add(
            nearest_palette_color(*color, palette)
                .1
                .saturating_mul(u64::from(*count)),
        )
    })
}

fn tile_scene_error(tile: &TilePaletteRequestV2, palette: &[u16]) -> u64 {
    histogram_error(&tile.color_histogram, palette)
        .saturating_mul(u64::from(tile.priority.max(1)))
}

fn fit_palette(histogram: &BTreeMap<u16, u64>) -> Vec<u16> {
    if histogram.is_empty() {
        return Vec::new();
    }
    let mut centers = vec![*histogram
        .iter()
        .max_by(|(color_a, count_a), (color_b, count_b)| {
            count_a.cmp(count_b).then_with(|| color_b.cmp(color_a))
        })
        .expect("non-empty histogram")
        .0];

    while centers.len() < USABLE_COLORS_PER_PALETTE {
        let next = histogram
            .iter()
            .filter(|(color, _)| !centers.contains(color))
            .map(|(color, count)| {
                let nearest = centers
                    .iter()
                    .map(|center| quantization_distance(*color, *center))
                    .min()
                    .unwrap_or(0);
                (*color, nearest.saturating_mul(*count))
            })
            .max_by(|(color_a, score_a), (color_b, score_b)| {
                score_a.cmp(score_b).then_with(|| color_b.cmp(color_a))
            });
        let Some((color, score)) = next else { break };
        if score == 0 {
            break;
        }
        centers.push(color);
    }

    for _ in 0..4 {
        let mut weighted_channels = vec![[0u64; 3]; centers.len()];
        let mut weights = vec![0u64; centers.len()];
        for (color, count) in histogram {
            let (nearest, _) = nearest_palette_color(*color, &centers);
            let channels = [(*color >> 1) & 7, (*color >> 5) & 7, (*color >> 9) & 7];
            for channel in 0..3 {
                weighted_channels[nearest][channel] += u64::from(channels[channel]) * count;
            }
            weights[nearest] += count;
        }
        for (index, weight) in weights.iter().enumerate() {
            if *weight == 0 {
                continue;
            }
            let r = ((weighted_channels[index][0] + weight / 2) / weight).min(7) as u16;
            let g = ((weighted_channels[index][1] + weight / 2) / weight).min(7) as u16;
            let b = ((weighted_channels[index][2] + weight / 2) / weight).min(7) as u16;
            centers[index] = (b << 9) | (g << 5) | (r << 1);
        }
        let mut unique = Vec::with_capacity(centers.len());
        for color in centers {
            if !unique.contains(&color) {
                unique.push(color);
            }
        }
        centers = unique;
        if centers.len() < USABLE_COLORS_PER_PALETTE {
            for color in histogram.keys() {
                if !centers.contains(color) {
                    centers.push(*color);
                    if centers.len() == USABLE_COLORS_PER_PALETTE {
                        break;
                    }
                }
            }
        }
    }
    centers
}

/// Quantizes a scene's BGR9 histograms into its permitted dynamic banks, then assigns every
/// source tile to the permitted bank with the smallest weighted color error. The metric is a
/// deterministic RGB3+luminance baseline; perceptual OKLab and dithering remain future work.
pub fn plan_scene_palettes_quantized(request: &ScenePaletteRequestV2) -> ScenePalettePlanV2 {
    plan_scene_palettes_quantized_inner(request, None)
}

/// Uses the selected PAL.01 palette as a preserved scene bank. Every tile allowed to use that
/// bank can keep its old mapping when a candidate bank would increase its measured error.
pub fn plan_scene_palettes_quantized_with_baseline(
    request: &ScenePaletteRequestV2,
    baseline: &MdPalette,
    baseline_bank: u8,
) -> ScenePalettePlanV2 {
    plan_scene_palettes_quantized_inner(request, Some((baseline, usize::from(baseline_bank))))
}

/// Plans a provenance-rich v3 request through the existing deterministic BGR9 quantizer.
/// This adapter keeps fitting/allocation independent from asset import while preserving the
/// exact source identity in every assignment and diagnostic.
pub fn plan_scene_palettes_v3(
    request: &ScenePaletteRequestV3,
) -> Result<PaletteAssignmentPlanV3, Vec<PaletteDiagnosticV1>> {
    plan_scene_palettes_v3_inner(request, None)
}

pub fn plan_scene_palettes_v3_with_baseline(
    request: &ScenePaletteRequestV3,
    baseline: &MdPalette,
    baseline_bank: u8,
) -> Result<PaletteAssignmentPlanV3, Vec<PaletteDiagnosticV1>> {
    plan_scene_palettes_v3_inner(request, Some((baseline, baseline_bank)))
}

fn plan_scene_palettes_v3_inner(
    request: &ScenePaletteRequestV3,
    baseline: Option<(&MdPalette, u8)>,
) -> Result<PaletteAssignmentPlanV3, Vec<PaletteDiagnosticV1>> {
    let diagnostic = |code, tile, detail: String| PaletteDiagnosticV1 { code, tile, detail };
    if request.schema != SCENE_PALETTE_REQUEST_V3_SCHEMA {
        return Err(vec![diagnostic(
            PaletteDiagnosticCodeV1::UnsupportedSchema,
            None,
            format!("unsupported request schema {}", request.schema),
        )]);
    }

    let declared_assets: BTreeSet<_> = request.assets.iter().cloned().collect();
    if declared_assets.len() != request.assets.len() {
        return Err(vec![diagnostic(
            PaletteDiagnosticCodeV1::DuplicateAssetIdentity,
            None,
            "request repeats an asset identity".to_owned(),
        )]);
    }
    let mut tiles = request.tiles.clone();
    tiles.sort_by(|a, b| a.identity.cmp(&b.identity));
    let mut tile_identities = BTreeSet::new();
    let mut validation_diagnostics = Vec::new();
    let mut legacy_tiles = Vec::with_capacity(tiles.len());
    let mut identity_by_id = BTreeMap::new();
    for (index, tile) in tiles.iter().enumerate() {
        if !declared_assets.contains(&tile.identity.asset) {
            validation_diagnostics.push(diagnostic(
                PaletteDiagnosticCodeV1::UnknownAssetIdentity,
                Some(tile.identity.clone()),
                "tile references an asset absent from the scene request".to_owned(),
            ));
            continue;
        }
        if !tile_identities.insert(tile.identity.clone()) {
            validation_diagnostics.push(diagnostic(
                PaletteDiagnosticCodeV1::DuplicateTileIdentity,
                Some(tile.identity.clone()),
                "request repeats a source tile identity".to_owned(),
            ));
            continue;
        }
        let mask = tile.constraints.allowed_bank_mask;
        let transparent_index = tile.constraints.transparent_index;
        if mask == 0 || mask & !0x0f != 0 || transparent_index.is_some_and(|index| index != 0) {
            validation_diagnostics.push(diagnostic(
                PaletteDiagnosticCodeV1::InvalidConstraints,
                Some(tile.identity.clone()),
                format!(
                    "unsupported constraints: allowed_bank_mask=0x{mask:X}, transparent_index={transparent_index:?}; current tile compiler supports bank bits 0..3 and transparent index 0"
                ),
            ));
            continue;
        }
        let mut histogram = BTreeSet::new();
        if tile.color_histogram.iter().any(|(color, count)| {
            *color & !0x0eee != 0 || *count == 0 || !histogram.insert(*color)
        }) {
            validation_diagnostics.push(diagnostic(
                PaletteDiagnosticCodeV1::InvalidConstraints,
                Some(tile.identity.clone()),
                "histogram contains duplicate, zero-frequency, or non-BGR9 entries".to_owned(),
            ));
            continue;
        }
        let id = index as u32;
        identity_by_id.insert(id, tile.identity.clone());
        legacy_tiles.push(TilePaletteRequestV2 {
            tile_id: id,
            color_histogram: tile.color_histogram.clone(),
            has_transparency: transparent_index.is_some(),
            allowed_banks: mask,
            priority: tile.constraints.priority,
        });
    }
    if !validation_diagnostics.is_empty() {
        return Err(validation_diagnostics);
    }

    let legacy_request = ScenePaletteRequestV2 {
        schema: SCENE_PALETTE_REQUEST_V2_SCHEMA.to_owned(),
        scene_id: request.scene_id.clone(),
        tiles: legacy_tiles,
    };
    let legacy = match baseline {
        Some((palette, bank)) => plan_scene_palettes_quantized_with_baseline(
            &legacy_request,
            palette,
            bank,
        ),
        None => plan_scene_palettes_quantized(&legacy_request),
    };
    let mut diagnostics = Vec::new();
    for detail in legacy.diagnostics {
        let tile_id_text = detail
            .strip_prefix("tile_color_overflow:")
            .or_else(|| detail.strip_prefix("tile_bank_conflict:"))
            .or_else(|| detail.strip_prefix("tile_has_no_permitted_palette:"));
        let tile_id = tile_id_text
            .and_then(|rest| rest.split(':').next())
            .and_then(|part| part.parse::<u32>().ok());
        let tile = tile_id.and_then(|id| identity_by_id.get(&id).cloned());
        let code = if detail.starts_with("tile_color_overflow:") {
            PaletteDiagnosticCodeV1::TileColorOverflow
        } else if detail.starts_with("tile_bank_conflict:") {
            PaletteDiagnosticCodeV1::BankConflict
        } else if detail.starts_with("tile_has_no_permitted_palette:") {
            PaletteDiagnosticCodeV1::NoPermittedBank
        } else {
            PaletteDiagnosticCodeV1::Other
        };
        diagnostics.push(diagnostic(code, tile, detail));
    }
    let planned = legacy
        .tiles
        .into_iter()
        .map(|tile| PlannedTilePaletteV3 {
            identity: identity_by_id[&tile.tile_id].clone(),
            bank: tile.bank,
            color_indices: tile.color_indices,
            transparent_index: tile.has_transparency.then_some(0),
            weighted_distance: tile.weighted_distance,
        })
        .collect();
    Ok(PaletteAssignmentPlanV3 {
        schema: SCENE_PALETTE_PLAN_V3_SCHEMA.to_owned(),
        scene_id: legacy.scene_id,
        palettes: legacy.palettes,
        tiles: planned,
        diagnostics,
        iterations: legacy.iterations,
        total_weighted_distance: legacy.total_weighted_distance,
    })
}

fn plan_scene_palettes_quantized_inner(
    request: &ScenePaletteRequestV2,
    baseline: Option<(&MdPalette, usize)>,
) -> ScenePalettePlanV2 {
    let mut diagnostics = Vec::new();
    if request.schema != SCENE_PALETTE_REQUEST_V2_SCHEMA {
        diagnostics.push(format!("unsupported_request_schema:{}", request.schema));
        return ScenePalettePlanV2 {
            schema: SCENE_PALETTE_PLAN_V2_SCHEMA.to_owned(),
            scene_id: request.scene_id.clone(),
            palettes: (0..MAX_PALETTES)
                .map(|_| MdPalette { colors: [0; COLORS_PER_PALETTE], used_colors: 1 })
                .collect(),
            tiles: Vec::new(),
            diagnostics,
            iterations: 0,
            total_weighted_distance: 0,
        };
    }

    let mut tiles = request.tiles.clone();
    tiles.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.tile_id.cmp(&b.tile_id)));
    let bank_ids: Vec<usize> = (0..MAX_PALETTES)
        .filter(|bank| tiles.iter().any(|tile| tile.allowed_banks & (1 << bank) != 0))
        .collect();
    let mut banks = vec![Vec::<u16>::new(); MAX_PALETTES];
    let fixed_baseline_bank = baseline.and_then(|(palette, bank)| {
        (bank < MAX_PALETTES && bank_ids.contains(&bank) && palette.used_colors > 1)
            .then(|| {
                banks[bank] = palette.colors[1..palette.used_colors.min(COLORS_PER_PALETTE)].to_vec();
                bank
            })
    });
    if baseline.is_some() && fixed_baseline_bank.is_none() {
        diagnostics.push("baseline_palette_bank_unavailable".to_owned());
    }
    let mut all_histogram = BTreeMap::<u16, u64>::new();
    for tile in &tiles {
        for (color, count) in &tile.color_histogram {
            *all_histogram.entry(*color).or_default() +=
                u64::from(*count) * u64::from(tile.priority.max(1));
        }
    }
    if fixed_baseline_bank.is_none()
        && let Some(first) = bank_ids.iter().find(|bank| banks[**bank].is_empty())
    {
        banks[*first] = fit_palette(&all_histogram);
    }
    for &bank in &bank_ids {
        if !banks[bank].is_empty() {
            continue;
        }
        let seed = tiles
            .iter()
            .filter(|tile| tile.allowed_banks & (1 << bank) != 0)
            .max_by(|a, b| {
                let error = |tile: &TilePaletteRequestV2| {
                    bank_ids
                        .iter()
                        .filter(|candidate| !banks[**candidate].is_empty())
                        .map(|candidate| tile_scene_error(tile, &banks[*candidate]))
                        .min()
                        .unwrap_or(u64::MAX)
                };
                error(a).cmp(&error(b)).then_with(|| b.tile_id.cmp(&a.tile_id))
            });
        if let Some(seed) = seed {
            let histogram = seed
                .color_histogram
                .iter()
                .map(|(color, count)| {
                    (*color, u64::from(*count) * u64::from(seed.priority.max(1)))
                })
                .collect();
            banks[bank] = fit_palette(&histogram);
        }
    }

    let iterations = 5;
    let mut assignment = BTreeMap::<u32, usize>::new();
    for _ in 0..iterations {
        let mut bank_histograms = vec![BTreeMap::<u16, u64>::new(); MAX_PALETTES];
        assignment.clear();
        for tile in &tiles {
            let selected = bank_ids
                .iter()
                .copied()
                .filter(|bank| tile.allowed_banks & (1 << bank) != 0)
                .filter(|bank| !banks[*bank].is_empty() || tile.color_histogram.is_empty())
                .min_by_key(|bank| (tile_scene_error(tile, &banks[*bank]), *bank));
            let Some(bank) = selected else {
                diagnostics.push(format!("tile_has_no_permitted_palette:{}", tile.tile_id));
                continue;
            };
            assignment.insert(tile.tile_id, bank);
            for (color, count) in &tile.color_histogram {
                *bank_histograms[bank].entry(*color).or_default() +=
                    u64::from(*count) * u64::from(tile.priority.max(1));
            }
        }
        for bank in &bank_ids {
            if Some(*bank) != fixed_baseline_bank && !bank_histograms[*bank].is_empty() {
                banks[*bank] = fit_palette(&bank_histograms[*bank]);
            }
        }
    }

    let palettes = banks
        .iter()
        .map(|bank| {
            let mut colors = [0; COLORS_PER_PALETTE];
            for (index, color) in bank.iter().take(USABLE_COLORS_PER_PALETTE).enumerate() {
                colors[index + 1] = *color;
            }
            MdPalette {
                colors,
                used_colors: bank.len().min(USABLE_COLORS_PER_PALETTE) + 1,
            }
        })
        .collect();
    let mut planned = Vec::new();
    let mut total_weighted_distance = 0u64;
    for tile in &tiles {
        let Some(&bank) = assignment.get(&tile.tile_id) else { continue };
        let mut mapping = Vec::new();
        let mut output_indices = BTreeSet::new();
        let mut weighted_distance = 0u64;
        for (color, count) in &tile.color_histogram {
            let (slot, distance) = nearest_palette_color(*color, &banks[bank]);
            let index = slot as u8 + 1;
            mapping.push((*color, index));
            output_indices.insert(index);
            weighted_distance = weighted_distance.saturating_add(
                distance
                    .saturating_mul(u64::from(*count))
                    .saturating_mul(u64::from(tile.priority.max(1))),
            );
        }
        total_weighted_distance = total_weighted_distance.saturating_add(weighted_distance);
        planned.push(PlannedTilePaletteV2 {
            tile_id: tile.tile_id,
            bank: bank as u8,
            color_indices: mapping,
            has_transparency: tile.has_transparency,
            weighted_distance,
            source_colors: tile.color_histogram.len(),
            output_colors: output_indices.len(),
        });
    }
    planned.sort_by_key(|tile| tile.tile_id);
    ScenePalettePlanV2 {
        schema: SCENE_PALETTE_PLAN_V2_SCHEMA.to_owned(),
        scene_id: request.scene_id.clone(),
        palettes,
        tiles: planned,
        diagnostics,
        iterations,
        total_weighted_distance,
    }
}

/// Deterministic graphic group identifier for continuity analysis across quadrants, frames, and sheets.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SceneGraphicGroupId {
    pub asset_category: PaletteAssetCategoryV1,
    pub asset_name: String,
    pub kind: String,
    pub index: u16,
}

/// Derives the logical graphic group for a source tile identity without game-specific rules.
pub fn graphic_group_for_identity(identity: &PaletteTileIdentityV1) -> SceneGraphicGroupId {
    let (kind, index) = match identity.region {
        PaletteTileRegionV1::LowerStatic => ("metatile_lower", identity.source_tile_index / 4),
        PaletteTileRegionV1::UpperStatic => ("metatile_upper", identity.source_tile_index / 4),
        PaletteTileRegionV1::Autotile { block } => ("autotile", u16::from(block)),
        PaletteTileRegionV1::Water { .. } => ("water", 0),
        PaletteTileRegionV1::CAnimation => ("c_animation", 0),
        PaletteTileRegionV1::SpriteFrame { .. } => ("sprite_sheet", 0),
        PaletteTileRegionV1::ImageRegion => ("image_region", 0),
    };
    SceneGraphicGroupId {
        asset_category: identity.asset.category,
        asset_name: identity.asset.logical_name.clone(),
        kind: kind.to_owned(),
        index,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneGroupContinuityReport {
    pub total_groups: usize,
    pub split_bank_groups: usize,
    pub coherence_ppm: u32,
    pub max_group_weighted_distance: u64,
}

/// Measures bank coherence and weighted error across logical graphic groups in a v3 plan.
pub fn evaluate_group_continuity(plan: &PaletteAssignmentPlanV3) -> SceneGroupContinuityReport {
    let mut by_group: BTreeMap<SceneGraphicGroupId, ([usize; MAX_PALETTES], u64)> = BTreeMap::new();
    let mut total_tiles = 0usize;
    for tile in &plan.tiles {
        let group = graphic_group_for_identity(&tile.identity);
        let entry = by_group.entry(group).or_insert(([0; MAX_PALETTES], 0));
        if usize::from(tile.bank) < MAX_PALETTES {
            entry.0[usize::from(tile.bank)] += 1;
        }
        entry.1 = entry.1.saturating_add(tile.weighted_distance);
        total_tiles += 1;
    }

    let total_groups = by_group.len();
    let mut split_bank_groups = 0usize;
    let mut coherent_tiles = 0usize;
    let mut max_group_weighted_distance = 0u64;

    for (counts, group_dist) in by_group.values() {
        let non_empty_banks = counts.iter().filter(|&&c| c > 0).count();
        if non_empty_banks > 1 {
            split_bank_groups += 1;
        }
        coherent_tiles += counts.iter().copied().max().unwrap_or(0);
        max_group_weighted_distance = max_group_weighted_distance.max(*group_dist);
    }

    let coherence_ppm = if total_tiles == 0 {
        1_000_000
    } else {
        ((u64::try_from(coherent_tiles).unwrap_or(0) * 1_000_000)
            / u64::try_from(total_tiles).unwrap_or(1)) as u32
    };

    SceneGroupContinuityReport {
        total_groups,
        split_bank_groups,
        coherence_ppm,
        max_group_weighted_distance,
    }
}

/// Converts a Mega Drive BGR9 color (`0x0BBB_0GGG_0RRR` shifted by 1 bit per channel) into OKLab.
pub fn bgr9_to_oklab(bgr9: u16) -> [f32; 3] {
    let r3 = ((bgr9 >> 1) & 0x07) as f64;
    let g3 = ((bgr9 >> 5) & 0x07) as f64;
    let b3 = ((bgr9 >> 9) & 0x07) as f64;

    let to_linear = |c3: f64| -> f64 {
        let srgb = (c3 * 255.0 / 7.0) / 255.0;
        if srgb <= 0.04045 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    };

    let r = to_linear(r3);
    let g = to_linear(g3);
    let b = to_linear(b3);

    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();

    [
        (0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s) as f32,
        (1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s) as f32,
        (0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s) as f32,
    ]
}

/// Squared perceptual OKLab distance between two BGR9 colors.
pub fn oklab_distance_sq(a: u16, b: u16) -> f32 {
    if a == b {
        return 0.0;
    }
    let la = bgr9_to_oklab(a);
    let lb = bgr9_to_oklab(b);
    let dl = la[0] - lb[0];
    let da = la[1] - lb[1];
    let db = la[2] - lb[2];
    dl * dl + da * da + db * db
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedColorEntry {
    pub bgr9: u16,
    pub total_pixels: u64,
    pub tile_count: usize,
    pub group_count: usize,
    pub is_minority_detail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedColorRegistry {
    pub unique_bgr9_count: usize,
    pub recycled_equivalent_pairs: usize,
    pub minority_detail_colors: usize,
    pub entries: Vec<SharedColorEntry>,
}

/// Builds a scene-wide registry of BGR9 colors, group support, minority details, and perceptual equivalents.
pub fn build_shared_color_registry(request: &ScenePaletteRequestV3) -> SharedColorRegistry {
    let mut stats: BTreeMap<u16, (u64, BTreeSet<usize>, BTreeSet<SceneGraphicGroupId>)> =
        BTreeMap::new();
    let mut total_scene_pixels = 0u64;

    for (tile_idx, tile) in request.tiles.iter().enumerate() {
        let group = graphic_group_for_identity(&tile.identity);
        for &(color, count) in &tile.color_histogram {
            let c = u64::from(count);
            total_scene_pixels = total_scene_pixels.saturating_add(c);
            let entry = stats.entry(color).or_default();
            entry.0 = entry.0.saturating_add(c);
            entry.1.insert(tile_idx);
            entry.2.insert(group.clone());
        }
    }

    let minority_threshold = (total_scene_pixels / 100).max(4);
    let mut entries = Vec::with_capacity(stats.len());
    let mut minority_detail_colors = 0usize;
    for (bgr9, (total_pixels, tile_set, group_set)) in stats {
        let is_minority_detail = total_pixels <= minority_threshold && !group_set.is_empty();
        if is_minority_detail {
            minority_detail_colors += 1;
        }
        entries.push(SharedColorEntry {
            bgr9,
            total_pixels,
            tile_count: tile_set.len(),
            group_count: group_set.len(),
            is_minority_detail,
        });
    }

    let mut recycled_equivalent_pairs = 0usize;
    let threshold_sq = 0.035_f32 * 0.035_f32;
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            if oklab_distance_sq(entries[i].bgr9, entries[j].bgr9) <= threshold_sq {
                recycled_equivalent_pairs += 1;
            }
        }
    }

    SharedColorRegistry {
        unique_bgr9_count: entries.len(),
        recycled_equivalent_pairs,
        minority_detail_colors,
        entries,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneOklabMetrics {
    pub mean_oklab_delta_x1000: u32,
    pub p95_oklab_delta_x1000: u32,
    pub max_oklab_delta_x1000: u32,
}

/// Evaluates pixel-weighted perceptual OKLab error for a v3 plan against the request histograms.
pub fn evaluate_oklab_error(
    request: &ScenePaletteRequestV3,
    plan: &PaletteAssignmentPlanV3,
) -> SceneOklabMetrics {
    let mut by_identity = BTreeMap::new();
    for tile in &plan.tiles {
        by_identity.insert(&tile.identity, tile);
    }

    let mut weighted_sum = 0.0_f64;
    let mut total_pixels = 0u64;
    let mut max_delta = 0.0_f64;
    let mut samples: Vec<(u32, u64)> = Vec::new();

    for req_tile in &request.tiles {
        let Some(planned) = by_identity.get(&req_tile.identity) else {
            continue;
        };
        let palette = &plan.palettes[usize::from(planned.bank)];
        let index_map: BTreeMap<u16, u8> = planned.color_indices.iter().copied().collect();
        for &(src_bgr9, count) in &req_tile.color_histogram {
            let out_idx = index_map.get(&src_bgr9).copied().unwrap_or(1);
            let out_bgr9 = palette.colors[usize::from(out_idx).min(COLORS_PER_PALETTE - 1)];
            let delta = oklab_distance_sq(src_bgr9, out_bgr9).sqrt() as f64;
            let c = u64::from(count);
            weighted_sum += delta * (c as f64);
            total_pixels = total_pixels.saturating_add(c);
            if delta > max_delta {
                max_delta = delta;
            }
            samples.push(((delta * 1000.0).round() as u32, c));
        }
    }

    if total_pixels == 0 {
        return SceneOklabMetrics {
            mean_oklab_delta_x1000: 0,
            p95_oklab_delta_x1000: 0,
            max_oklab_delta_x1000: 0,
        };
    }

    samples.sort_by_key(|&(d, _)| d);
    let p95_target = (total_pixels * 95).div_ceil(100);
    let mut seen = 0u64;
    let mut p95_delta = 0u32;
    for (d, c) in samples {
        seen = seen.saturating_add(c);
        p95_delta = d;
        if seen >= p95_target {
            break;
        }
    }

    SceneOklabMetrics {
        mean_oklab_delta_x1000: ((weighted_sum / (total_pixels as f64)) * 1000.0).round() as u32,
        p95_oklab_delta_x1000: p95_delta,
        max_oklab_delta_x1000: (max_delta * 1000.0).round() as u32,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteCandidateReportV3 {
    pub strategy: String,
    pub oklab: SceneOklabMetrics,
    pub continuity: SceneGroupContinuityReport,
    pub total_weighted_distance: u64,
    #[serde(default)]
    pub mean_hue_penalty_x1000: u32,
    #[serde(default)]
    pub worst_group_hue_penalty_x1000: u32,
    #[serde(default)]
    pub worst_group_oklab_delta_x1000: u32,
    #[serde(default)]
    pub chromatic_cost_x1000: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteCandidateSelectionV3 {
    pub selected_strategy: String,
    pub plan: PaletteAssignmentPlanV3,
    pub registry: SharedColorRegistry,
    pub candidates: Vec<PaletteCandidateReportV3>,
}

fn nearest_palette_color_oklab(color: u16, palette: &[u16]) -> (usize, f32, u64) {
    palette
        .iter()
        .enumerate()
        .map(|(idx, &cand)| {
            (
                idx,
                oklab_distance_sq(color, cand),
                bgr9_weighted_distance_sq(color, cand),
            )
        })
        .min_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.0.cmp(&b.0))
        })
        .unwrap_or((0, 0.0, 0))
}

const NEUTRAL_CHROMA_THRESHOLD: f32 = 0.032;

/// Hue/chroma mismatch penalty in OKLab-squared units.
/// Neutral colors (`C < NEUTRAL_CHROMA_THRESHOLD`) remain freely recyclable across materials,
/// while opposing chromatic hues (e.g., lilac vs yellow) are strongly penalized.
fn chromatic_hue_penalty_sq(src: u16, cand: u16) -> f32 {
    let la = bgr9_to_oklab(src);
    let lb = bgr9_to_oklab(cand);
    let ca = (la[1] * la[1] + la[2] * la[2]).sqrt();
    let cb = (lb[1] * lb[1] + lb[2] * lb[2]).sqrt();

    if ca >= NEUTRAL_CHROMA_THRESHOLD && cb >= NEUTRAL_CHROMA_THRESHOLD {
        let cos_dh = ((la[1] * lb[1] + la[2] * lb[2]) / (ca * cb)).clamp(-1.0, 1.0);
        let one_minus_cos = 1.0 - cos_dh;
        0.045 * ca.min(cb) * one_minus_cos
    } else if ca < NEUTRAL_CHROMA_THRESHOLD && cb >= NEUTRAL_CHROMA_THRESHOLD {
        // Avoid tinting neutral highlights/shadows (e.g., stone/wall grays) with strong chromatic hues.
        let excess = cb - NEUTRAL_CHROMA_THRESHOLD;
        0.18 * excess * excess
    } else if ca >= NEUTRAL_CHROMA_THRESHOLD && cb < NEUTRAL_CHROMA_THRESHOLD {
        // Mildly prefer staying in the same chromatic family over desaturating to gray,
        // while keeping neutral recycling much cheaper than cross-hue corruption.
        0.015 * ca * ca
    } else {
        0.0
    }
}

fn chromatic_distance_sq(src: u16, cand: u16) -> f32 {
    oklab_distance_sq(src, cand) + chromatic_hue_penalty_sq(src, cand)
}

/// Computes the pixel-weighted mean OKLab `(a, b)` chroma vector of a tile's chromatic pixels.
fn tile_chromatic_context_ab(histogram: &[(u16, u32)]) -> [f32; 2] {
    let mut sum_a = 0.0_f64;
    let mut sum_b = 0.0_f64;
    let mut weight = 0.0_f64;
    for &(color, count) in histogram {
        let lab = bgr9_to_oklab(color);
        let c = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
        if c >= NEUTRAL_CHROMA_THRESHOLD {
            let w = f64::from(count);
            sum_a += f64::from(lab[1]) * w;
            sum_b += f64::from(lab[2]) * w;
            weight += w;
        }
    }
    if weight <= 0.0 {
        [0.0, 0.0]
    } else {
        [(sum_a / weight) as f32, (sum_b / weight) as f32]
    }
}

/// Contextual chromatic distance: preserves hue for chromatic source colors and aligns neutral
/// highlights/shadows (`C < NEUTRAL_CHROMA_THRESHOLD`) with the tile's dominant chromatic ramp
/// when no exact neutral exists in the bank (e.g., mapping a light highlight on a cool/lilac
/// wall to light lilac instead of warm yellow).
fn contextual_chromatic_distance_sq(src: u16, cand: u16, tile_ab: [f32; 2]) -> f32 {
    let base = chromatic_distance_sq(src, cand);
    let la = bgr9_to_oklab(src);
    let ca = (la[1] * la[1] + la[2] * la[2]).sqrt();
    if ca >= NEUTRAL_CHROMA_THRESHOLD {
        return base;
    }
    let tc = (tile_ab[0] * tile_ab[0] + tile_ab[1] * tile_ab[1]).sqrt();
    if tc < 0.025 {
        return base;
    }
    let lb = bgr9_to_oklab(cand);
    let cb = (lb[1] * lb[1] + lb[2] * lb[2]).sqrt();
    if cb < NEUTRAL_CHROMA_THRESHOLD {
        return base;
    }
    let cos_align = ((lb[1] * tile_ab[0] + lb[2] * tile_ab[1]) / (cb * tc)).clamp(-1.0, 1.0);
    // Penalize neutral-to-opposite-hue tinting relative to the tile's chromatic family.
    let misalignment = 1.0 - cos_align;
    base + 0.018 * cb * misalignment
}

fn nearest_palette_color_chromatic_ctx(
    color: u16,
    palette: &[u16],
    tile_ab: [f32; 2],
) -> (usize, f32, u64) {
    palette
        .iter()
        .enumerate()
        .map(|(idx, &cand)| {
            (
                idx,
                contextual_chromatic_distance_sq(color, cand, tile_ab),
                bgr9_weighted_distance_sq(color, cand),
            )
        })
        .min_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.0.cmp(&b.0))
        })
        .unwrap_or((0, 0.0, 0))
}

fn evaluate_chromatic_group_metrics(
    request: &ScenePaletteRequestV3,
    plan: &PaletteAssignmentPlanV3,
    oklab: &SceneOklabMetrics,
) -> (u32, u32, u32, u32) {
    let mut by_identity = BTreeMap::new();
    for tile in &plan.tiles {
        by_identity.insert(&tile.identity, tile);
    }

    let mut hue_weighted_sum = 0.0_f64;
    let mut total_pixels = 0u64;
    let mut group_stats: BTreeMap<SceneGraphicGroupId, (f64, f64, u64)> = BTreeMap::new();

    for req_tile in &request.tiles {
        let Some(planned) = by_identity.get(&req_tile.identity) else {
            continue;
        };
        let palette = &plan.palettes[usize::from(planned.bank)];
        let index_map: BTreeMap<u16, u8> = planned.color_indices.iter().copied().collect();
        let group = graphic_group_for_identity(&req_tile.identity);
        let tile_ab = tile_chromatic_context_ab(&req_tile.color_histogram);
        let group_entry = group_stats.entry(group).or_default();

        for &(src_bgr9, count) in &req_tile.color_histogram {
            let out_idx = index_map.get(&src_bgr9).copied().unwrap_or(1);
            let out_bgr9 = palette.colors[usize::from(out_idx).min(COLORS_PER_PALETTE - 1)];
            let c = u64::from(count);
            let oklab_d = oklab_distance_sq(src_bgr9, out_bgr9).sqrt() as f64;
            let hue_pen = (contextual_chromatic_distance_sq(src_bgr9, out_bgr9, tile_ab)
                - oklab_distance_sq(src_bgr9, out_bgr9))
                .max(0.0)
                .sqrt() as f64;
            hue_weighted_sum += hue_pen * (c as f64);
            total_pixels = total_pixels.saturating_add(c);
            group_entry.0 += oklab_d * (c as f64);
            group_entry.1 += hue_pen * (c as f64);
            group_entry.2 = group_entry.2.saturating_add(c);
        }
    }

    let mean_hue_penalty_x1000 = if total_pixels > 0 {
        ((hue_weighted_sum / (total_pixels as f64)) * 1000.0).round() as u32
    } else {
        0
    };

    let worst_group_oklab_delta_x1000 = group_stats
        .values()
        .filter(|&&(_, _, px)| px >= 64)
        .map(|&(sum, _, px)| ((sum / (px as f64)) * 1000.0).round() as u32)
        .max()
        .unwrap_or(0);

    let worst_group_hue_penalty_x1000 = group_stats
        .values()
        .filter(|&&(_, _, px)| px >= 64)
        .map(|&(_, hue_sum, px)| ((hue_sum / (px as f64)) * 1000.0).round() as u32)
        .max()
        .unwrap_or(0);

    let chromatic_cost_x1000 = oklab
        .mean_oklab_delta_x1000
        .saturating_add(mean_hue_penalty_x1000.saturating_mul(2))
        .saturating_add(worst_group_hue_penalty_x1000 / 2)
        .saturating_add(worst_group_oklab_delta_x1000 / 4)
        .saturating_add(oklab.p95_oklab_delta_x1000 / 2);

    (
        mean_hue_penalty_x1000,
        worst_group_hue_penalty_x1000,
        worst_group_oklab_delta_x1000,
        chromatic_cost_x1000,
    )
}

fn plan_scene_palettes_v3_chromatic_ramps(
    request: &ScenePaletteRequestV3,
    registry: &SharedColorRegistry,
) -> Result<PaletteAssignmentPlanV3, Vec<PaletteDiagnosticV1>> {
    let mut base = plan_scene_palettes_v3_inner(request, None)?;
    if request.tiles.is_empty() {
        return Ok(base);
    }

    let mut bank_histograms: [BTreeMap<u16, u64>; MAX_PALETTES] = Default::default();
    let mut tile_by_identity: BTreeMap<&PaletteTileIdentityV1, &TilePaletteRequestV3> =
        BTreeMap::new();
    for tile in &request.tiles {
        tile_by_identity.insert(&tile.identity, tile);
    }

    let mut group_bank_counts: BTreeMap<SceneGraphicGroupId, [usize; MAX_PALETTES]> =
        BTreeMap::new();
    for planned in &base.tiles {
        if let Some(req_tile) = tile_by_identity.get(&planned.identity) {
            let b = usize::from(planned.bank);
            let group = graphic_group_for_identity(&planned.identity);
            group_bank_counts.entry(group).or_default()[b] += 1;
            for &(color, count) in &req_tile.color_histogram {
                let weight =
                    u64::from(count).saturating_mul(u64::from(req_tile.constraints.priority.max(1)));
                *bank_histograms[b].entry(color).or_default() += weight;
            }
        }
    }

    let mut bank_colors: [Vec<u16>; MAX_PALETTES] = Default::default();
    for bank in 0..MAX_PALETTES {
        bank_colors[bank] = fit_palette_oklab(&bank_histograms[bank], registry);
    }

    let mut tiles_sorted = request.tiles.clone();
    tiles_sorted.sort_by(|a, b| a.identity.cmp(&b.identity));

    for _iter in 0..3 {
        let mut preferred_group_bank: BTreeMap<SceneGraphicGroupId, usize> = BTreeMap::new();
        for (group, counts) in &group_bank_counts {
            if let Some((best_b, _)) = counts
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(&a.0)))
            {
                preferred_group_bank.insert(group.clone(), best_b);
            }
        }

        let mut next_hists: [BTreeMap<u16, u64>; MAX_PALETTES] = Default::default();
        let mut next_group_counts: BTreeMap<SceneGraphicGroupId, [usize; MAX_PALETTES]> =
            BTreeMap::new();

        for tile in &tiles_sorted {
            let group = graphic_group_for_identity(&tile.identity);
            let tile_ab = tile_chromatic_context_ab(&tile.color_histogram);
            let pref_bank = preferred_group_bank.get(&group).copied();
            let permitted: Vec<usize> = (0..MAX_PALETTES)
                .filter(|b| tile.constraints.allowed_bank_mask & (1 << b) != 0)
                .filter(|&b| !bank_colors[b].is_empty())
                .collect();
            let chosen_bank = permitted
                .into_iter()
                .min_by(|&b1, &b2| {
                    let score = |bank: usize| -> f64 {
                        let raw: f64 = tile
                            .color_histogram
                            .iter()
                            .map(|&(c, cnt)| {
                                nearest_palette_color_chromatic_ctx(
                                    c,
                                    &bank_colors[bank],
                                    tile_ab,
                                )
                                .1 as f64
                                    * f64::from(cnt)
                            })
                            .sum();
                        if pref_bank == Some(bank) {
                            raw * 0.96
                        } else {
                            raw
                        }
                    };
                    score(b1).total_cmp(&score(b2)).then_with(|| b1.cmp(&b2))
                })
                .unwrap_or(0);
            next_group_counts.entry(group).or_default()[chosen_bank] += 1;
            for &(color, count) in &tile.color_histogram {
                let weight =
                    u64::from(count).saturating_mul(u64::from(tile.constraints.priority.max(1)));
                *next_hists[chosen_bank].entry(color).or_default() += weight;
            }
        }
        group_bank_counts = next_group_counts;
        for bank in 0..MAX_PALETTES {
            if !next_hists[bank].is_empty() {
                bank_colors[bank] = fit_palette_oklab(&next_hists[bank], registry);
            }
        }
    }

    let mut palettes = Vec::with_capacity(MAX_PALETTES);
    for colors in &bank_colors {
        let mut entries = [0u16; COLORS_PER_PALETTE];
        for (i, &c) in colors.iter().take(USABLE_COLORS_PER_PALETTE).enumerate() {
            entries[i + 1] = c;
        }
        palettes.push(MdPalette {
            colors: entries,
            used_colors: colors.len().min(USABLE_COLORS_PER_PALETTE) + 1,
        });
    }

    let mut preferred_group_bank: BTreeMap<SceneGraphicGroupId, usize> = BTreeMap::new();
    for (group, counts) in &group_bank_counts {
        if let Some((best_b, _)) = counts
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(&a.0)))
        {
            preferred_group_bank.insert(group.clone(), best_b);
        }
    }

    let mut planned_tiles = Vec::with_capacity(tiles_sorted.len());
    let mut total_weighted_distance = 0u64;
    for tile in &tiles_sorted {
        let group = graphic_group_for_identity(&tile.identity);
        let tile_ab = tile_chromatic_context_ab(&tile.color_histogram);
        let pref_bank = preferred_group_bank.get(&group).copied();
        let permitted: Vec<usize> = (0..MAX_PALETTES)
            .filter(|b| tile.constraints.allowed_bank_mask & (1 << b) != 0)
            .filter(|&b| !bank_colors[b].is_empty())
            .collect();
        let chosen_bank = permitted
            .into_iter()
            .min_by(|&b1, &b2| {
                let score = |bank: usize| -> f64 {
                    let raw: f64 = tile
                        .color_histogram
                        .iter()
                        .map(|&(c, cnt)| {
                            nearest_palette_color_chromatic_ctx(c, &bank_colors[bank], tile_ab).1
                                as f64
                                * f64::from(cnt)
                        })
                        .sum();
                    if pref_bank == Some(bank) {
                        raw * 0.92
                    } else {
                        raw
                    }
                };
                score(b1).total_cmp(&score(b2)).then_with(|| b1.cmp(&b2))
            })
            .unwrap_or_else(|| {
                usize::from(tile.constraints.allowed_bank_mask.trailing_zeros() as u8)
            });

        let mut color_indices = Vec::with_capacity(tile.color_histogram.len());
        let mut tile_weighted_dist = 0u64;
        for &(color, count) in &tile.color_histogram {
            let (slot, _chrom_d, bgr9_d) =
                nearest_palette_color_chromatic_ctx(color, &bank_colors[chosen_bank], tile_ab);
            color_indices.push((color, (slot as u8) + 1));
            tile_weighted_dist = tile_weighted_dist.saturating_add(
                bgr9_d
                    .saturating_mul(u64::from(count))
                    .saturating_mul(u64::from(tile.constraints.priority.max(1))),
            );
        }
        total_weighted_distance = total_weighted_distance.saturating_add(tile_weighted_dist);
        planned_tiles.push(PlannedTilePaletteV3 {
            identity: tile.identity.clone(),
            bank: chosen_bank as u8,
            color_indices,
            transparent_index: tile.constraints.transparent_index,
            weighted_distance: tile_weighted_dist,
        });
    }

    base.palettes = palettes;
    base.tiles = planned_tiles;
    base.total_weighted_distance = total_weighted_distance;
    base.iterations = 3;
    Ok(base)
}

fn fit_palette_oklab(
    histogram: &BTreeMap<u16, u64>,
    registry: &SharedColorRegistry,
) -> Vec<u16> {
    if histogram.is_empty() {
        return Vec::new();
    }
    let minority_set: BTreeSet<u16> = registry
        .entries
        .iter()
        .filter(|e| e.is_minority_detail)
        .map(|e| e.bgr9)
        .collect();
    let mut ranked: Vec<(u16, u64)> = histogram
        .iter()
        .map(|(&c, &w)| {
            let bonus = if minority_set.contains(&c) {
                w / 4 + 8
            } else {
                0
            };
            (c, w.saturating_add(bonus))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    if ranked.len() <= USABLE_COLORS_PER_PALETTE {
        let mut out: Vec<u16> = ranked.into_iter().map(|(c, _)| c).collect();
        out.sort_unstable();
        return out;
    }

    let mut chosen = Vec::with_capacity(USABLE_COLORS_PER_PALETTE);
    chosen.push(ranked[0].0);
    while chosen.len() < USABLE_COLORS_PER_PALETTE {
        let mut best_color = ranked[0].0;
        let mut best_gain = -1.0_f64;
        for &(cand, weight) in &ranked {
            if chosen.contains(&cand) {
                continue;
            }
            let min_dist = chosen
                .iter()
                .map(|&c| oklab_distance_sq(cand, c))
                .fold(f32::MAX, f32::min);
            let gain = (min_dist as f64) * ((weight as f64).sqrt());
            if gain > best_gain {
                best_gain = gain;
                best_color = cand;
            }
        }
        if chosen.contains(&best_color) {
            break;
        }
        chosen.push(best_color);
    }
    chosen.sort_unstable();
    chosen
}

fn plan_scene_palettes_v3_oklab_continuity(
    request: &ScenePaletteRequestV3,
    registry: &SharedColorRegistry,
) -> Result<PaletteAssignmentPlanV3, Vec<PaletteDiagnosticV1>> {
    // Reuse v3 validation via baseline-free run first.
    let mut base = plan_scene_palettes_v3_inner(request, None)?;
    if request.tiles.is_empty() {
        return Ok(base);
    }

    let mut bank_histograms: [BTreeMap<u16, u64>; MAX_PALETTES] = Default::default();
    let mut tile_by_identity: BTreeMap<&PaletteTileIdentityV1, &TilePaletteRequestV3> =
        BTreeMap::new();
    for tile in &request.tiles {
        tile_by_identity.insert(&tile.identity, tile);
    }
    for planned in &base.tiles {
        if let Some(req_tile) = tile_by_identity.get(&planned.identity) {
            let b = usize::from(planned.bank);
            for &(color, count) in &req_tile.color_histogram {
                let weight = u64::from(count).saturating_mul(u64::from(req_tile.constraints.priority.max(1)));
                *bank_histograms[b].entry(color).or_default() += weight;
            }
        }
    }

    let mut bank_colors: [Vec<u16>; MAX_PALETTES] = Default::default();
    for bank in 0..MAX_PALETTES {
        bank_colors[bank] = fit_palette_oklab(&bank_histograms[bank], registry);
    }

    let mut tiles_sorted = request.tiles.clone();
    tiles_sorted.sort_by(|a, b| a.identity.cmp(&b.identity));

    for _iter in 0..3 {
        let mut next_hists: [BTreeMap<u16, u64>; MAX_PALETTES] = Default::default();
        for tile in &tiles_sorted {
            let permitted: Vec<usize> = (0..MAX_PALETTES)
                .filter(|b| tile.constraints.allowed_bank_mask & (1 << b) != 0)
                .filter(|&b| !bank_colors[b].is_empty())
                .collect();
            let chosen_bank = permitted
                .into_iter()
                .min_by(|&b1, &b2| {
                    let e1: f64 = tile
                        .color_histogram
                        .iter()
                        .map(|&(c, cnt)| {
                            nearest_palette_color_oklab(c, &bank_colors[b1]).1 as f64
                                * f64::from(cnt)
                        })
                        .sum();
                    let e2: f64 = tile
                        .color_histogram
                        .iter()
                        .map(|&(c, cnt)| {
                            nearest_palette_color_oklab(c, &bank_colors[b2]).1 as f64
                                * f64::from(cnt)
                        })
                        .sum();
                    e1.total_cmp(&e2).then_with(|| b1.cmp(&b2))
                })
                .unwrap_or(0);
            for &(color, count) in &tile.color_histogram {
                let weight = u64::from(count).saturating_mul(u64::from(tile.constraints.priority.max(1)));
                *next_hists[chosen_bank].entry(color).or_default() += weight;
            }
        }
        for bank in 0..MAX_PALETTES {
            if !next_hists[bank].is_empty() {
                bank_colors[bank] = fit_palette_oklab(&next_hists[bank], registry);
            }
        }
    }

    let mut palettes = Vec::with_capacity(MAX_PALETTES);
    for colors in &bank_colors {
        let mut entries = [0u16; COLORS_PER_PALETTE];
        for (i, &c) in colors.iter().take(USABLE_COLORS_PER_PALETTE).enumerate() {
            entries[i + 1] = c;
        }
        palettes.push(MdPalette {
            colors: entries,
            used_colors: colors.len().min(USABLE_COLORS_PER_PALETTE) + 1,
        });
    }

    let mut planned_tiles = Vec::with_capacity(tiles_sorted.len());
    let mut total_weighted_distance = 0u64;
    for tile in &tiles_sorted {
        let permitted: Vec<usize> = (0..MAX_PALETTES)
            .filter(|b| tile.constraints.allowed_bank_mask & (1 << b) != 0)
            .filter(|&b| !bank_colors[b].is_empty())
            .collect();
        let chosen_bank = permitted
            .into_iter()
            .min_by(|&b1, &b2| {
                let e1: f64 = tile
                    .color_histogram
                    .iter()
                    .map(|&(c, cnt)| {
                        nearest_palette_color_oklab(c, &bank_colors[b1]).1 as f64 * f64::from(cnt)
                    })
                    .sum();
                let e2: f64 = tile
                    .color_histogram
                    .iter()
                    .map(|&(c, cnt)| {
                        nearest_palette_color_oklab(c, &bank_colors[b2]).1 as f64 * f64::from(cnt)
                    })
                    .sum();
                e1.total_cmp(&e2).then_with(|| b1.cmp(&b2))
            })
            .unwrap_or_else(|| usize::from(tile.constraints.allowed_bank_mask.trailing_zeros() as u8));

        let mut color_indices = Vec::with_capacity(tile.color_histogram.len());
        let mut tile_weighted_dist = 0u64;
        for &(color, count) in &tile.color_histogram {
            let (slot, _oklab_d, bgr9_d) = nearest_palette_color_oklab(color, &bank_colors[chosen_bank]);
            color_indices.push((color, (slot as u8) + 1));
            tile_weighted_dist = tile_weighted_dist.saturating_add(
                bgr9_d
                    .saturating_mul(u64::from(count))
                    .saturating_mul(u64::from(tile.constraints.priority.max(1))),
            );
        }
        total_weighted_distance = total_weighted_distance.saturating_add(tile_weighted_dist);
        planned_tiles.push(PlannedTilePaletteV3 {
            identity: tile.identity.clone(),
            bank: chosen_bank as u8,
            color_indices,
            transparent_index: tile.constraints.transparent_index,
            weighted_distance: tile_weighted_dist,
        });
    }

    base.palettes = palettes;
    base.tiles = planned_tiles;
    base.total_weighted_distance = total_weighted_distance;
    base.iterations = 3;
    Ok(base)
}

/// Evaluates multiple deterministic palette planning candidates and selects the best by perceptual
/// OKLab error and group continuity (`PAL.02.07-B/C/D`).
pub fn plan_scene_palettes_v3_candidates(
    request: &ScenePaletteRequestV3,
    baseline: Option<(&MdPalette, u8)>,
) -> Result<PaletteCandidateSelectionV3, Vec<PaletteDiagnosticV1>> {
    let registry = build_shared_color_registry(request);
    let mut candidate_plans: Vec<(String, PaletteAssignmentPlanV3)> = Vec::new();

    if let Some((pal, bank)) = baseline {
        candidate_plans.push((
            "baseline_protected".to_owned(),
            plan_scene_palettes_v3_with_baseline(request, pal, bank)?,
        ));
    }
    candidate_plans.push((
        "free_bgr9_frequency".to_owned(),
        plan_scene_palettes_v3(request)?,
    ));
    candidate_plans.push((
        "oklab_group_continuity".to_owned(),
        plan_scene_palettes_v3_oklab_continuity(request, &registry)?,
    ));
    candidate_plans.push((
        "oklab_chromatic_ramps".to_owned(),
        plan_scene_palettes_v3_chromatic_ramps(request, &registry)?,
    ));

    let mut reports = Vec::with_capacity(candidate_plans.len());
    let mut best_idx = 0usize;
    let mut best_key = (u32::MAX, u32::MAX, usize::MAX, u64::MAX);

    for (idx, (strategy, plan)) in candidate_plans.iter().enumerate() {
        let oklab = evaluate_oklab_error(request, plan);
        let continuity = evaluate_group_continuity(plan);
        let (
            mean_hue_penalty_x1000,
            worst_group_hue_penalty_x1000,
            worst_group_oklab_delta_x1000,
            chromatic_cost_x1000,
        ) = evaluate_chromatic_group_metrics(request, plan, &oklab);
        let key = (
            chromatic_cost_x1000,
            oklab.mean_oklab_delta_x1000,
            continuity.split_bank_groups,
            plan.total_weighted_distance,
        );
        if key < best_key {
            best_key = key;
            best_idx = idx;
        }
        reports.push(PaletteCandidateReportV3 {
            strategy: strategy.clone(),
            oklab,
            continuity,
            total_weighted_distance: plan.total_weighted_distance,
            mean_hue_penalty_x1000,
            worst_group_hue_penalty_x1000,
            worst_group_oklab_delta_x1000,
            chromatic_cost_x1000,
        });
    }

    let (selected_strategy, plan) = candidate_plans.swap_remove(best_idx);
    Ok(PaletteCandidateSelectionV3 {
        selected_strategy,
        plan,
        registry,
        candidates: reports,
    })
}
