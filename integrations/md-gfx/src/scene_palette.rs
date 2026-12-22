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
