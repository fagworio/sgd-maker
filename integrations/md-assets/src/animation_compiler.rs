use crate::{
    AssetCategory, DecodedAssetImage, ResourceResolver, extract_battlecharset_pose_48x48,
    quantize_to_md_palette15_local_contrast,
};
use serde::{Deserialize, Serialize};
use sgd_maker_md_gfx::{Tile8x8, TileRef, deduplicate_tiles_with_flips};
use sgd_maker_md_ir::{IrAnimationCellData, IrDocument};
use std::collections::{BTreeMap, BTreeSet};

pub const ANIMATION_COMPILER_VERSION: &str = "md09.02.v3";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledAnimationSet {
    pub compiler_version: String,
    pub project_id: String,
    pub project_revision: String,
    pub animations: Vec<CompiledAnimation>,
    pub battler_animations: Vec<CompiledBattlerAnimation>,
    pub references: CompiledAnimationReferences,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CompiledAnimationReferences {
    pub actors: Vec<ActorAnimationReference>,
    pub classes: Vec<ClassAnimationReference>,
    pub items: Vec<ItemAnimationReference>,
    pub skills: Vec<SkillAnimationReference>,
    pub states: Vec<StateAnimationReference>,
    pub enemies: Vec<EnemyAnimationReference>,
    pub troops: Vec<TroopAnimationReference>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorAnimationReference {
    pub actor_id: u32,
    pub class_id: Option<u32>,
    pub battler_animation_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassAnimationReference {
    pub class_id: u32,
    pub battler_animation_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemAnimationReference {
    pub item_id: u32,
    pub animation_id: Option<u32>,
    pub weapon_animation: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillAnimationReference {
    pub skill_id: u32,
    pub animation_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateAnimationReference {
    pub state_id: u32,
    pub battler_animation_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnemyAnimationReference {
    pub enemy_id: u32,
    pub battler_name: Option<String>,
    pub battler_hue: Option<i32>,
    pub transparent: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TroopAnimationReference {
    pub troop_id: u32,
    pub members: Vec<TroopAnimationMemberReference>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TroopAnimationMemberReference {
    pub member_id: u32,
    pub enemy_id: u32,
    pub x: i32,
    pub y: i32,
    pub invisible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledBattlerAnimation {
    pub id: u32,
    pub name: String,
    pub speed: Option<i32>,
    pub poses: Vec<CompiledBattlerPose>,
    pub weapons: Vec<CompiledBattleWeapon>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledBattlerPose {
    pub id: Option<u32>,
    pub name: Option<String>,
    pub asset_name: Option<String>,
    pub asset_index: Option<i32>,
    pub animation_type: Option<i32>,
    pub battle_animation_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledBattleWeapon {
    pub id: Option<u32>,
    pub name: Option<String>,
    pub asset_name: Option<String>,
    pub asset_index: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledAnimation {
    pub id: u32,
    pub name: String,
    pub asset_name: Option<String>,
    pub asset_family: Option<AssetCategory>,
    pub scope: Option<i32>,
    pub position: Option<i32>,
    pub duration_ticks: u32,
    pub frames: Vec<CompiledAnimationFrame>,
    pub timings: Vec<sgd_maker_md_ir::IrAnimationTiming>,
}

/// Resolve all common-animation sheets using the explicit RM2K3 `large` flag.
pub fn resolve_animation_graphics(
    document: &IrDocument,
    resolver: &ResourceResolver,
) -> Result<Vec<CompiledBattlerGraphic>, String> {
    let mut graphics = Vec::new();
    for animation in &document.animations {
        let Some(name) = animation.animation_name.as_deref() else {
            let has_visual_cells = animation
                .frames
                .iter()
                .any(|frame| frame.cells.iter().any(|cell| cell.valid.unwrap_or(0) != 0));
            if has_visual_cells || !animation.timings.is_empty() {
                return Err(format!(
                    "animation {} has active cells or timings but no required animation_name",
                    animation.id
                ));
            }
            continue;
        };
        let category = animation_asset_category(animation.large, name);
        let image = resolver
            .load_indexed_image(category, name)
            .map_err(|error| {
                format!(
                    "required {:?} graphic '{}' for animation {}: {error}",
                    category, name, animation.id
                )
            })?;
        if image.width == 0 || image.height == 0 {
            return Err(format!(
                "{:?} graphic '{}' for animation {} is empty",
                category, name, animation.id
            ));
        }
        let expected = animation_sheet_dimensions(category);
        if (image.width, image.height) != expected {
            return Err(format!(
                "{:?} graphic '{}' for animation {} has dimensions {}x{}, expected {}x{}",
                category, name, animation.id, image.width, image.height, expected.0, expected.1
            ));
        }
        graphics.push(compiled_battler_graphic(&image));
    }
    Ok(graphics)
}

fn animation_asset_category(large: Option<bool>, name: &str) -> AssetCategory {
    if name.to_ascii_lowercase().starts_with("battle2/") {
        AssetCategory::Battle2
    } else if name.to_ascii_lowercase().starts_with("battle/") {
        AssetCategory::Battle
    } else if large == Some(true) {
        AssetCategory::Battle2
    } else {
        AssetCategory::Battle
    }
}

fn animation_sheet_dimensions(category: AssetCategory) -> (usize, usize) {
    match category {
        AssetCategory::Battle => (480, 480),
        AssetCategory::Battle2 => (640, 640),
        _ => (0, 0),
    }
}

fn animation_cell_graphics_ref(
    cell_id: i32,
    category: AssetCategory,
) -> Result<AnimationGraphicCellRef, String> {
    if !(0..25).contains(&cell_id) {
        return Err(format!("animation cell index {cell_id} is outside 0..25"));
    }
    let (sheet_width, _) = animation_sheet_dimensions(category);
    let cell_size = match category {
        AssetCategory::Battle => 96usize,
        AssetCategory::Battle2 => 128usize,
        _ => return Err(format!("unsupported animation graphic family {category:?}")),
    };
    let cell_id = cell_id as usize;
    let x = (cell_id % 5) * cell_size;
    let y = (cell_id / 5) * cell_size;
    let first_source_tile = (y / 8)
        .checked_mul(sheet_width / 8)
        .and_then(|row| row.checked_add(x / 8))
        .ok_or("animation cell source tile offset overflow")?;
    Ok(AnimationGraphicCellRef {
        cell_id: cell_id as u8,
        source_x: u16::try_from(x).map_err(|_| "animation cell x offset overflow")?,
        source_y: u16::try_from(y).map_err(|_| "animation cell y offset overflow")?,
        width: cell_size as u16,
        height: cell_size as u16,
        first_source_tile: u32::try_from(first_source_tile)
            .map_err(|_| "animation cell tile offset overflow")?,
        tile_columns: (cell_size / 8) as u16,
        sheet_tile_columns: (sheet_width / 8) as u16,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledAnimationFrame {
    pub source_frame_id: Option<u32>,
    pub cells: Vec<CompiledAnimationCell>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledAnimationCell {
    pub source: IrAnimationCellData,
    pub graphics: Option<AnimationGraphicCellRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_index: Option<u16>,
}

/// Geometry linking an RM2K3 cell ID to the sheet and row-major 8x8 tile atlas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimationGraphicCellRef {
    pub cell_id: u8,
    pub source_x: u16,
    pub source_y: u16,
    pub width: u16,
    pub height: u16,
    pub first_source_tile: u32,
    /// Tile columns in the full source sheet, used to step between cell rows.
    pub sheet_tile_columns: u16,
    /// Tile columns inside the selected cell crop.
    pub tile_columns: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledBattlerGraphic {
    pub family: AssetCategory,
    pub asset_name: String,
    pub source_sha256: String,
    pub width: usize,
    pub height: usize,
    pub palette_rgb: Vec<[u8; 3]>,
    pub indices: Vec<u8>,
    pub origin: crate::AssetOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledAnimationAtlas {
    pub family: AssetCategory,
    pub asset_name: String,
    pub source_sha256: String,
    pub width: usize,
    pub height: usize,
    pub palette_bgr9: [u16; 16],
    /// Distinct CRAM banks referenced by this atlas; empty means `palette_bgr9` only.
    #[serde(default)]
    pub palette_banks_bgr9: Vec<[u16; 16]>,
    pub tiles_4bpp: Vec<[u8; 32]>,
    pub tile_refs: Vec<TileRef>,
    pub input_tile_count: usize,
    pub deduplicated_tile_count: usize,
    pub rom_bytes: usize,
    pub vram_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimationMemoryPlan {
    pub atlas_count: usize,
    pub unique_tiles: usize,
    /// Minimum raw ROM payload for atlas tiles plus packed four-byte atlas
    /// references. The CLI adds transform-bank tile/reference bytes before it
    /// serializes the final manifest. Does not include sequence metadata.
    pub rom_bytes: usize,
    pub atlas_tile_bytes: usize,
    pub atlas_reference_count: usize,
    pub atlas_reference_bytes: usize,
    /// Raw ROM payload for transformed 4bpp tiles, loaded from ROM on demand.
    #[serde(default)]
    pub transform_variant_tile_bytes: usize,
    /// Raw four-byte tile lookup references for transform variants.
    #[serde(default)]
    pub transform_variant_reference_bytes: usize,
    pub vram_bytes: usize,
    pub vram_capacity_bytes: usize,
    pub vram_fits_if_resident: bool,
    /// Peak number of distinct non-transparent source tile patterns referenced
    /// by one animation frame. A plane renderer can address these tiles
    /// independently even though sprite rectangles require contiguous blocks.
    pub peak_frame_unique_tile_count: usize,
    pub peak_frame_unique_tile_bytes: usize,
    pub cram_bytes: usize,
    pub cram_capacity_bytes: usize,
    pub cram_fits: bool,
    pub dma_bytes_per_full_upload: usize,
    pub dma_limit_bytes_per_frame: usize,
    pub dma_frames_for_full_upload: usize,
    pub full_upload_fits_single_frame: bool,
    /// Peak 32x32-pixel hardware-sprite pieces after splitting each piece by its
    /// nontransparent source-tile palette banks. Rendering must recompose each
    /// piece per bank before using this SAT estimate.
    pub estimated_palette_split_sprite_entries_per_animation_frame: usize,
    /// Conservative upper bound when each nontransparent source tile uses its
    /// own 8x8 hardware sprite. This may exceed the VDP's 80-entry SAT limit.
    pub max_nontransparent_tile_sprites_per_animation_frame: usize,
    /// Mega Drive SAT uses one 8-byte record per hardware sprite entry.
    pub sat_bytes_per_animation_frame: usize,
    /// Conditional Work RAM estimate for a compact 8-byte-per-entry SAT shadow.
    /// The animation runtime has not defined this buffer's ABI yet.
    pub work_ram_sat_staging_bytes_if_compact: usize,
    pub sat_entry_limit: usize,
    pub scanline_sprite_limit: usize,
    pub scanline_sprite_pixel_limit: usize,
    pub palette_split_sat_estimate_fits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledMonsterGraphic {
    pub enemy_id: u32,
    pub enemy_name: String,
    pub asset_name: String,
    pub battler_hue: Option<i32>,
    pub transparent: Option<bool>,
    pub source_sha256: String,
    pub width: usize,
    pub height: usize,
    pub palette_rgb: Vec<[u8; 3]>,
    pub indices: Vec<u8>,
    pub origin: crate::AssetOrigin,
}

pub fn resolve_monster_graphics(
    document: &IrDocument,
    resolver: &ResourceResolver,
) -> Result<Vec<CompiledMonsterGraphic>, String> {
    let mut output = Vec::new();
    for enemy in &document.enemies {
        let Some(name) = enemy
            .battler_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
        else {
            continue;
        };
        if enemy
            .battler_hue
            .is_some_and(|hue| !(0..=359).contains(&hue))
        {
            return Err(format!(
                "enemy {} ({}) has invalid monster hue {:?}",
                enemy.id, enemy.name, enemy.battler_hue
            ));
        }
        let image = resolver
            .load_indexed_image(AssetCategory::Monster, name)
            .map_err(|error| {
                format!(
                    "required Monster '{}' for enemy {}: {error}",
                    name, enemy.id
                )
            })?;
        output.push(CompiledMonsterGraphic {
            enemy_id: enemy.id,
            enemy_name: enemy.name.clone(),
            asset_name: name.to_owned(),
            battler_hue: enemy.battler_hue,
            transparent: enemy.transparent,
            source_sha256: image.source_sha256,
            width: image.width,
            height: image.height,
            palette_rgb: image.palette_rgb,
            indices: image.indices,
            origin: image.origin,
        });
    }
    Ok(output)
}

pub fn plan_animation_memory(
    atlases: &[CompiledAnimationAtlas],
    compiled: &CompiledAnimationSet,
) -> Result<AnimationMemoryPlan, String> {
    let unique_tiles = atlases.iter().try_fold(0usize, |sum, atlas| {
        sum.checked_add(atlas.deduplicated_tile_count)
            .ok_or("animation tile count overflow")
    })?;
    let atlas_tile_bytes = unique_tiles
        .checked_mul(32)
        .ok_or("animation ROM size overflow")?;
    let atlas_reference_count = atlases.iter().try_fold(0usize, |sum, atlas| {
        sum.checked_add(atlas.tile_refs.len())
            .ok_or("animation tile reference count overflow")
    })?;
    // The compact runtime reference wire format is u16 tile index, u8 palette,
    // and one packed flip-flags byte (also used by the refs gzip sidecars).
    let atlas_reference_bytes = atlas_reference_count
        .checked_mul(4)
        .ok_or("animation reference ROM size overflow")?;
    let rom_bytes = atlas_tile_bytes
        .checked_add(atlas_reference_bytes)
        .ok_or("animation ROM size overflow")?;
    let vram_bytes = atlas_tile_bytes;
    let vram_capacity_bytes = crate::optimizer::MD_MAX_VRAM_BYTES;
    let vram_fits_if_resident = vram_bytes <= vram_capacity_bytes;
    let mut palettes = BTreeSet::new();
    for atlas in atlases {
        if atlas.palette_banks_bgr9.is_empty() {
            palettes.insert(atlas.palette_bgr9);
        } else {
            palettes.extend(atlas.palette_banks_bgr9.iter().copied());
        }
    }
    let cram_bytes = palettes
        .len()
        .checked_mul(32)
        .ok_or("animation CRAM size overflow")?;
    let cram_capacity_bytes = 4usize * 16 * 2;
    let mut estimated_palette_split_sprite_entries_per_animation_frame = 0usize;
    let mut max_nontransparent_tile_sprites_per_animation_frame = 0usize;
    let mut peak_frame_unique_tile_count = 0usize;
    for animation in &compiled.animations {
        for (frame_index, frame) in animation.frames.iter().enumerate() {
            let mut palette_split_entries = 0usize;
            let mut nontransparent_tile_entries = 0usize;
            let mut frame_unique_tiles = BTreeSet::new();
            for cell in &frame.cells {
                let Some(graphics) = cell.graphics.as_ref() else {
                    continue;
                };
                let family = animation.asset_family.ok_or_else(|| {
                    format!(
                        "animation {} frame {frame_index} has cell graphics without asset family",
                        animation.id
                    )
                })?;
                let asset_name = animation.asset_name.as_deref().ok_or_else(|| {
                    format!(
                        "animation {} frame {frame_index} has cell graphics without asset name",
                        animation.id
                    )
                })?;
                let atlas = atlases
                    .iter()
                    .find(|atlas| atlas.family == family && atlas.asset_name == asset_name)
                    .ok_or_else(|| {
                        format!(
                            "animation {} frame {frame_index} has no compiled atlas for {:?}/{}",
                            animation.id, family, asset_name
                        )
                    })?;
                let tile_width = usize::from(graphics.width / 8);
                let tile_height = usize::from(graphics.height / 8);
                let cell_columns = usize::from(graphics.tile_columns);
                let sheet_columns = usize::from(graphics.sheet_tile_columns);
                if tile_width != cell_columns || sheet_columns == 0 || cell_columns > sheet_columns
                {
                    return Err(format!(
                        "animation {} frame {frame_index} has invalid cell tile geometry",
                        animation.id
                    ));
                }
                for chunk_y in (0..tile_height).step_by(4) {
                    for chunk_x in (0..tile_width).step_by(4) {
                        let mut palette_banks = BTreeSet::new();
                        for tile_y in chunk_y..(chunk_y + 4).min(tile_height) {
                            for tile_x in chunk_x..(chunk_x + 4).min(tile_width) {
                                let source_index = usize::try_from(graphics.first_source_tile)
                                    .map_err(|_| "animation source tile offset overflow")?
                                    .checked_add(
                                        tile_y
                                            .checked_mul(sheet_columns)
                                            .ok_or("animation source tile offset overflow")?,
                                    )
                                    .and_then(|index| index.checked_add(tile_x))
                                    .ok_or("animation source tile offset overflow")?;
                                let tile_ref = atlas.tile_refs.get(source_index).ok_or_else(|| {
                                    format!(
                                        "animation {} frame {frame_index} source tile {source_index} is outside atlas {:?}/{}",
                                        animation.id, family, asset_name
                                    )
                                })?;
                                let tile = atlas
                                    .tiles_4bpp
                                    .get(usize::from(tile_ref.tile_index))
                                    .ok_or_else(|| {
                                        format!(
                                            "animation {} frame {frame_index} tile index {} is outside atlas {:?}/{}",
                                            animation.id, tile_ref.tile_index, family, asset_name
                                        )
                                    })?;
                                if tile.iter().any(|byte| *byte != 0) {
                                    palette_banks.insert(tile_ref.palette_index);
                                    nontransparent_tile_entries = nontransparent_tile_entries
                                        .checked_add(1)
                                        .ok_or("animation SAT count overflow")?;
                                    frame_unique_tiles.insert(tile_ref.tile_index);
                                }
                            }
                        }
                        palette_split_entries = palette_split_entries
                            .checked_add(palette_banks.len())
                            .ok_or("animation SAT count overflow")?;
                    }
                }
            }
            estimated_palette_split_sprite_entries_per_animation_frame =
                estimated_palette_split_sprite_entries_per_animation_frame
                    .max(palette_split_entries);
            max_nontransparent_tile_sprites_per_animation_frame =
                max_nontransparent_tile_sprites_per_animation_frame
                    .max(nontransparent_tile_entries);
            peak_frame_unique_tile_count =
                peak_frame_unique_tile_count.max(frame_unique_tiles.len());
        }
    }
    let peak_frame_unique_tile_bytes = peak_frame_unique_tile_count
        .checked_mul(32)
        .ok_or("animation frame tile size overflow")?;
    let sat_bytes_per_animation_frame = estimated_palette_split_sprite_entries_per_animation_frame
        .checked_mul(8)
        .ok_or("animation SAT byte count overflow")?;
    let sat_entry_limit = crate::optimizer::MD_MAX_SPRITES_TOTAL;
    let dma_limit_bytes_per_frame = crate::optimizer::MD_VBLANK_DMA_BYTES_PER_FRAME;
    let dma_frames_for_full_upload = vram_bytes
        .checked_add(dma_limit_bytes_per_frame - 1)
        .ok_or("animation DMA frame count overflow")?
        / dma_limit_bytes_per_frame;
    Ok(AnimationMemoryPlan {
        atlas_count: atlases.len(),
        unique_tiles,
        rom_bytes,
        atlas_tile_bytes,
        atlas_reference_count,
        atlas_reference_bytes,
        transform_variant_tile_bytes: 0,
        transform_variant_reference_bytes: 0,
        vram_bytes,
        vram_capacity_bytes,
        vram_fits_if_resident,
        peak_frame_unique_tile_count,
        peak_frame_unique_tile_bytes,
        cram_bytes,
        cram_capacity_bytes,
        cram_fits: cram_bytes <= cram_capacity_bytes,
        dma_bytes_per_full_upload: vram_bytes,
        dma_limit_bytes_per_frame,
        dma_frames_for_full_upload,
        full_upload_fits_single_frame: vram_bytes <= dma_limit_bytes_per_frame,
        estimated_palette_split_sprite_entries_per_animation_frame,
        max_nontransparent_tile_sprites_per_animation_frame,
        sat_bytes_per_animation_frame,
        work_ram_sat_staging_bytes_if_compact: sat_bytes_per_animation_frame,
        sat_entry_limit,
        scanline_sprite_limit: crate::optimizer::MD_MAX_SPRITES_PER_SCANLINE,
        scanline_sprite_pixel_limit: crate::optimizer::MD_MAX_SPRITE_PIXELS_PER_SCANLINE,
        palette_split_sat_estimate_fits: estimated_palette_split_sprite_entries_per_animation_frame
            <= sat_entry_limit,
    })
}

pub fn compile_animation_atlas(
    image: &CompiledBattlerGraphic,
) -> Result<CompiledAnimationAtlas, String> {
    if image.width == 0
        || image.height == 0
        || !image.width.is_multiple_of(8)
        || !image.height.is_multiple_of(8)
    {
        return Err(format!(
            "animation asset '{}' dimensions {}x{} must be non-zero multiples of 8",
            image.asset_name, image.width, image.height
        ));
    }
    if image.indices.len()
        != image
            .width
            .checked_mul(image.height)
            .ok_or("animation asset dimensions overflow")?
    {
        return Err(format!(
            "animation asset '{}' has inconsistent indexed pixel buffer",
            image.asset_name
        ));
    }
    let (palette, remapped) = quantize_to_md_palette15_local_contrast(
        &image.palette_rgb,
        &image.indices,
        image.width,
        image.height,
    )?;
    let mut tiles = Vec::with_capacity((image.width / 8) * (image.height / 8));
    for y in (0..image.height).step_by(8) {
        for x in (0..image.width).step_by(8) {
            let mut bytes = [0u8; 32];
            for row in 0..8 {
                for pair in 0..4 {
                    let left = remapped[(y + row) * image.width + x + pair * 2];
                    let right = remapped[(y + row) * image.width + x + pair * 2 + 1];
                    if left > 15 || right > 15 {
                        return Err(format!(
                            "animation asset '{}' remap exceeds 4bpp",
                            image.asset_name
                        ));
                    }
                    bytes[row * 4 + pair] = (left << 4) | right;
                }
            }
            tiles.push((Tile8x8 { bytes }, 0));
        }
    }
    let deduplicated = deduplicate_tiles_with_flips(&tiles);
    let tile_bytes = deduplicated
        .unique_tiles
        .iter()
        .map(|tile| tile.bytes)
        .collect::<Vec<_>>();
    let unique_count = tile_bytes.len();
    let size = unique_count
        .checked_mul(32)
        .ok_or("animation atlas byte size overflow")?;
    Ok(CompiledAnimationAtlas {
        family: image.family,
        asset_name: image.asset_name.clone(),
        source_sha256: image.source_sha256.clone(),
        width: image.width,
        height: image.height,
        palette_bgr9: palette.colors,
        palette_banks_bgr9: Vec::new(),
        tiles_4bpp: tile_bytes,
        tile_refs: deduplicated.tile_refs,
        input_tile_count: tiles.len(),
        deduplicated_tile_count: unique_count,
        rom_bytes: size,
        vram_bytes: size,
    })
}

/// Builds an atlas from indices already assigned by PAL.02, preserving each tile's CRAM bank.
pub fn compile_animation_atlas_pal02(
    image: &DecodedAssetImage,
    banks_by_source_tile: &BTreeMap<u16, u8>,
    palette_banks: &[[u16; 16]],
) -> Result<CompiledAnimationAtlas, String> {
    if palette_banks.len() != 4
        || image.width == 0
        || image.height == 0
        || !image.width.is_multiple_of(8)
        || !image.height.is_multiple_of(8)
        || image.indices.len()
            != image
                .width
                .checked_mul(image.height)
                .ok_or("animation dimensions overflow")?
    {
        return Err(format!(
            "PAL.02 image '{}' has invalid indexed dimensions",
            image.name
        ));
    }
    let mut tiles = Vec::with_capacity((image.width / 8) * (image.height / 8));
    for ty in 0..image.height / 8 {
        for tx in 0..image.width / 8 {
            let index = ty * (image.width / 8) + tx;
            let source_tile = u16::try_from(index)
                .map_err(|_| format!("asset '{}' exceeds 65535 source tiles", image.name))?;
            let bank = *banks_by_source_tile.get(&source_tile).ok_or_else(|| {
                format!(
                    "PAL.02 omitted bank for '{}' source tile {source_tile}",
                    image.name
                )
            })?;
            if bank >= 4 {
                return Err(format!(
                    "PAL.02 assigned invalid bank {bank} to '{}' tile {source_tile}",
                    image.name
                ));
            }
            let mut bytes = [0u8; 32];
            for y in 0..8 {
                for pair in 0..4 {
                    let l = image.indices[(ty * 8 + y) * image.width + tx * 8 + pair * 2];
                    let r = image.indices[(ty * 8 + y) * image.width + tx * 8 + pair * 2 + 1];
                    if l > 15 || r > 15 {
                        return Err(format!(
                            "PAL.02 output index exceeds 4bpp in '{}' tile {source_tile}",
                            image.name
                        ));
                    }
                    bytes[y * 4 + pair] = (l << 4) | r;
                }
            }
            tiles.push((Tile8x8 { bytes }, bank));
        }
    }
    let dedup = deduplicate_tiles_with_flips(&tiles);
    let unique = dedup
        .unique_tiles
        .iter()
        .map(|t| t.bytes)
        .collect::<Vec<_>>();
    let size = unique
        .len()
        .checked_mul(32)
        .ok_or("PAL.02 atlas size overflow")?;
    Ok(CompiledAnimationAtlas {
        family: image.category,
        asset_name: image.name.clone(),
        source_sha256: image.source_sha256.clone(),
        width: image.width,
        height: image.height,
        palette_bgr9: [0; 16],
        palette_banks_bgr9: palette_banks.to_vec(),
        tiles_4bpp: unique,
        tile_refs: dedup.tile_refs,
        input_tile_count: tiles.len(),
        deduplicated_tile_count: dedup.unique_tiles_count,
        rom_bytes: size,
        vram_bytes: size,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedBattleCharPose {
    pub battler_animation_id: u32,
    pub pose_id: Option<u32>,
    pub asset_name: String,
    pub pose_row: usize,
    pub frames_48x48: Vec<Vec<u8>>,
    pub source_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedBattleWeapon {
    pub battler_animation_id: u32,
    pub weapon_id: Option<u32>,
    pub asset_name: String,
    pub weapon_index: usize,
    pub frames_24x24: Vec<Vec<u8>>,
    pub source_sha256: String,
}

/// Extract independent 24x24 weapon graphics from the RM2K3 BattleWeapon sheet.
pub fn extract_battle_weapons(
    document: &IrDocument,
    resolver: &ResourceResolver,
) -> Result<Vec<ExtractedBattleWeapon>, String> {
    let mut output = Vec::new();
    for animation in &document.battler_animations {
        for weapon in &animation.weapons {
            let Some(asset_name) = weapon.weapon_name.as_deref() else {
                continue;
            };
            let index = weapon.weapon_index.ok_or_else(|| {
                format!(
                    "battler animation {} weapon {:?} references '{}' without weapon_index",
                    animation.id, weapon.id, asset_name
                )
            })?;
            let index = usize::try_from(index).map_err(|_| {
                format!(
                    "battler animation {} weapon {:?} has invalid BattleWeapon index {index}",
                    animation.id, weapon.id
                )
            })?;
            let image = resolver
                .load_indexed_image(AssetCategory::Weapon, asset_name)
                .map_err(|error| {
                    format!(
                        "required BattleWeapon '{}' for battler animation {} weapon {:?}: {error}",
                        asset_name, animation.id, weapon.id
                    )
                })?;
            const CELL: usize = 24;
            let columns = image.width / CELL;
            let rows = image.height / CELL;
            let count = columns
                .checked_mul(rows)
                .ok_or("BattleWeapon sheet dimensions overflow")?;
            if index >= count {
                return Err(format!(
                    "BattleWeapon '{}' index {index} is outside {}x{} sheet grid {}x{}",
                    asset_name, image.width, image.height, columns, rows
                ));
            }
            let x = (index % columns) * CELL;
            let y = (index / columns) * CELL;
            let mut pixels = vec![0; CELL * CELL];
            for row in 0..CELL {
                let src = (y + row) * image.width + x;
                pixels[row * CELL..(row + 1) * CELL]
                    .copy_from_slice(&image.indices[src..src + CELL]);
            }
            output.push(ExtractedBattleWeapon {
                battler_animation_id: animation.id,
                weapon_id: weapon.id,
                asset_name: asset_name.to_owned(),
                weapon_index: index,
                frames_24x24: vec![pixels],
                source_sha256: image.source_sha256,
            });
        }
    }
    Ok(output)
}

/// Resolve and extract every BattleCharSet pose declared by the IR, preserving all three frames.
pub fn extract_battlecharset_poses(
    document: &IrDocument,
    resolver: &ResourceResolver,
) -> Result<Vec<ExtractedBattleCharPose>, String> {
    let mut output = Vec::new();
    for animation in &document.battler_animations {
        for pose in &animation.poses {
            let Some(asset_name) = pose.battler_name.as_deref() else {
                continue;
            };
            let row = pose.battler_index.ok_or_else(|| {
                format!(
                    "battler animation {} pose {:?} references '{}' without battler_index",
                    animation.id, pose.id, asset_name
                )
            })?;
            let row = usize::try_from(row).map_err(|_| {
                format!(
                    "battler animation {} pose {:?} has invalid BattleCharSet row {row}",
                    animation.id, pose.id
                )
            })?;
            let image = resolver
                .load_indexed_image(AssetCategory::BattleCharSet, asset_name)
                .map_err(|error| {
                    format!(
                        "required BattleCharSet '{}' for battler animation {} pose {:?}: {error}",
                        asset_name, animation.id, pose.id
                    )
                })?;
            let mut frames = Vec::with_capacity(3);
            for frame in 0..3 {
                let pixels = extract_battlecharset_pose_48x48(&image, row, frame)?;
                frames.push(pixels.to_vec());
            }
            output.push(ExtractedBattleCharPose {
                battler_animation_id: animation.id,
                pose_id: pose.id,
                asset_name: asset_name.to_owned(),
                pose_row: row,
                frames_48x48: frames,
                source_sha256: image.source_sha256,
            });
        }
    }
    Ok(output)
}

pub fn compiled_battler_graphic(image: &DecodedAssetImage) -> CompiledBattlerGraphic {
    CompiledBattlerGraphic {
        family: image.category,
        asset_name: image.name.clone(),
        source_sha256: image.source_sha256.clone(),
        width: image.width,
        height: image.height,
        palette_rgb: image.palette_rgb.clone(),
        indices: image.indices.clone(),
        origin: image.origin.clone(),
    }
}

/// Compile the animation portion of an IR document while preserving source ordering and values.
/// Invalid cell references and malformed indices fail the whole compilation.
pub fn compile_animations(document: &IrDocument) -> Result<CompiledAnimationSet, String> {
    let mut ids = BTreeSet::new();
    let mut animations = Vec::with_capacity(document.animations.len());
    for animation in &document.animations {
        if !ids.insert(animation.id) {
            return Err(format!("duplicate animation id {}", animation.id));
        }
        if animation
            .scope
            .is_some_and(|scope| !(0..=1).contains(&scope))
        {
            return Err(format!(
                "animation {} has unsupported scope {:?}; expected enum value 0 or 1",
                animation.id, animation.scope
            ));
        }
        if animation
            .position
            .is_some_and(|position| !(0..=2).contains(&position))
        {
            return Err(format!(
                "animation {} has invalid Y position {:?}; expected enum value 0, 1, or 2",
                animation.id, animation.position
            ));
        }
        let cell_category = animation
            .animation_name
            .as_deref()
            .map(|name| animation_asset_category(animation.large, name));
        let mut duration = 0_u32;
        let mut frames = Vec::with_capacity(animation.frames.len());
        for (frame_index, frame) in animation.frames.iter().enumerate() {
            let mut cells = Vec::with_capacity(frame.cells.len());
            for cell in &frame.cells {
                if let Some(valid) = cell.valid
                    && valid != 0
                    && valid != 1
                {
                    return Err(format!(
                        "animation {} frame {} has invalid cell valid flag {valid}",
                        animation.id, frame_index
                    ));
                }
                if let Some(cell_id) = cell.cell_id
                    && cell_id < 0
                {
                    return Err(format!(
                        "animation {} frame {} has negative cell index {cell_id}",
                        animation.id, frame_index
                    ));
                }
                let graphics = if cell.valid == Some(1) {
                    let cell_id = cell.cell_id.ok_or_else(|| {
                        format!(
                            "animation {} frame {} has an active cell without cell_id",
                            animation.id, frame_index
                        )
                    })?;
                    let category = cell_category.ok_or_else(|| {
                        format!(
                            "animation {} frame {} has an active cell without animation asset",
                            animation.id, frame_index
                        )
                    })?;
                    Some(
                        animation_cell_graphics_ref(cell_id, category).map_err(|error| {
                            format!("animation {} frame {}: {error}", animation.id, frame_index)
                        })?,
                    )
                } else {
                    None
                };
                cells.push(CompiledAnimationCell {
                    source: cell.clone(),
                    graphics,
                    variant_index: None,
                });
            }
            frames.push(CompiledAnimationFrame {
                source_frame_id: frame.id,
                cells,
            });
            duration = duration
                .checked_add(1)
                .ok_or_else(|| format!("animation {} duration overflow", animation.id))?;
        }
        for timing in &animation.timings {
            let frame = timing.frame.ok_or_else(|| {
                format!("animation {} has timing without frame index", animation.id)
            })?;
            // RM2K3 timing frame numbers are 1-based: frame 1 is active on
            // runtime tick 0. Timings may extend beyond the last authored
            // graphic frame and still contribute to the runtime duration.
            if frame < 1 {
                return Err(format!(
                    "animation {} timing frame {frame} is outside 1..=65535",
                    animation.id
                ));
            }
            let timing_duration = frame as u32;
            if timing_duration > u32::from(u16::MAX) {
                return Err(format!(
                    "animation {} timing frame {frame} exceeds the runtime duration limit {}",
                    animation.id,
                    u16::MAX
                ));
            }
            duration = duration.max(timing_duration);
        }
        let asset_name = animation.animation_name.clone();
        if asset_name
            .as_deref()
            .is_some_and(|name| name.trim().is_empty())
        {
            return Err(format!(
                "animation {} has an empty required asset name",
                animation.id
            ));
        }
        animations.push(CompiledAnimation {
            id: animation.id,
            name: animation.name.clone(),
            asset_name,
            asset_family: cell_category,
            scope: animation.scope,
            position: animation.position,
            duration_ticks: duration,
            frames,
            timings: animation.timings.clone(),
        });
    }
    let battler_animations = document
        .battler_animations
        .iter()
        .map(|animation| {
            let poses = animation
                .poses
                .iter()
                .map(|pose| {
                    if pose.battler_index.is_some_and(|index| index < 0) {
                        return Err(format!(
                            "battler animation {} pose {:?} has negative BattleCharSet index",
                            animation.id, pose.id
                        ));
                    }
                    Ok(CompiledBattlerPose {
                        id: pose.id,
                        name: pose.name.clone(),
                        asset_name: pose.battler_name.clone(),
                        asset_index: pose.battler_index,
                        animation_type: pose.animation_type,
                        battle_animation_id: pose.battle_animation_id,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let weapons = animation
                .weapons
                .iter()
                .map(|weapon| {
                    if weapon.weapon_index.is_some_and(|index| index < 0) {
                        return Err(format!(
                            "battler animation {} weapon {:?} has negative BattleWeapon index",
                            animation.id, weapon.id
                        ));
                    }
                    Ok(CompiledBattleWeapon {
                        id: weapon.id,
                        name: weapon.name.clone(),
                        asset_name: weapon.weapon_name.clone(),
                        asset_index: weapon.weapon_index,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(CompiledBattlerAnimation {
                id: animation.id,
                name: animation.name.clone(),
                speed: animation.speed,
                poses,
                weapons,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(CompiledAnimationSet {
        compiler_version: ANIMATION_COMPILER_VERSION.into(),
        project_id: document.source.project_id.clone(),
        project_revision: document.source.project_revision.clone(),
        animations,
        battler_animations,
        references: compile_animation_references(document),
        diagnostics: Vec::new(),
    })
}

fn compile_animation_references(document: &IrDocument) -> CompiledAnimationReferences {
    CompiledAnimationReferences {
        actors: document
            .actors
            .iter()
            .map(|actor| ActorAnimationReference {
                actor_id: actor.id,
                class_id: actor.class_id,
                battler_animation_id: actor.battler_animation_id,
            })
            .collect(),
        classes: document
            .classes
            .iter()
            .map(|class| ClassAnimationReference {
                class_id: class.id,
                battler_animation_id: class.battler_animation_id,
            })
            .collect(),
        items: document
            .items
            .iter()
            .filter_map(|item| {
                item.equipment_stats
                    .as_ref()
                    .map(|stats| ItemAnimationReference {
                        item_id: item.id,
                        animation_id: stats.animation_id,
                        weapon_animation: stats.weapon_animation,
                    })
            })
            .collect(),
        skills: document
            .skills
            .iter()
            .map(|skill| SkillAnimationReference {
                skill_id: skill.id,
                animation_id: skill.animation_id,
            })
            .collect(),
        states: document
            .states
            .iter()
            .map(|state| StateAnimationReference {
                state_id: state.id,
                battler_animation_id: state.battler_animation_id,
            })
            .collect(),
        enemies: document
            .enemies
            .iter()
            .map(|enemy| EnemyAnimationReference {
                enemy_id: enemy.id,
                battler_name: enemy.battler_name.clone(),
                battler_hue: enemy.battler_hue,
                transparent: enemy.transparent,
            })
            .collect(),
        troops: document
            .troops
            .iter()
            .map(|troop| TroopAnimationReference {
                troop_id: troop.id,
                members: troop
                    .members
                    .iter()
                    .map(|member| TroopAnimationMemberReference {
                        member_id: member.id,
                        enemy_id: member.enemy_id,
                        x: member.x,
                        y: member.y,
                        invisible: member.invisible,
                    })
                    .collect(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgd_maker_md_ir::{
        IrActor, IrAnimation, IrAnimationCellData, IrAnimationFrame, IrAnimationTiming,
        IrBattlerAnimation, IrBattlerAnimationPose, IrBattlerAnimationWeapon, IrClass, IrDocument,
        IrEnemy, IrProjectMetadata, IrSkill, IrState, IrTroop, IrTroopMember,
    };

    fn fixture() -> IrDocument {
        IrDocument {
            ir_version: "1.5".into(),
            source: IrProjectMetadata {
                project_id: "fixture".into(),
                project_revision: "revision".into(),
                project_name: None,
                source_engine: "RPG Maker 2003".into(),
                player_start: None,
                starting_party_actor_ids: vec![],
            },
            maps: vec![],
            actors: vec![],
            classes: vec![],
            skills: vec![],
            items: vec![],
            states: vec![],
            attributes: vec![],
            enemies: vec![],
            troops: vec![],
            battler_animations: vec![],
            chipsets: vec![],
            common_events: vec![],
            system: None,
            terrains: vec![],
            vehicles: vec![],
            terms: None,
            unknown_chunks: vec![],
            animations: vec![IrAnimation {
                id: 4,
                name: "test".into(),
                animation_name: Some("spell".into()),
                frames: vec![IrAnimationFrame {
                    id: Some(1),
                    cells: vec![IrAnimationCellData {
                        valid: Some(1),
                        cell_id: Some(0),
                        x: Some(-12),
                        zoom: Some(80),
                        transparency: Some(20),
                        ..Default::default()
                    }],
                }],
                timings: vec![IrAnimationTiming {
                    frame: Some(1),
                    se_name: Some("hit".into()),
                    flash_power: Some(3),
                    ..Default::default()
                }],
                ..Default::default()
            }],
        }
    }

    fn opaque_animation_atlas(document: &IrDocument) -> Vec<CompiledAnimationAtlas> {
        let animation = &document.animations[0];
        let family = animation_asset_category(
            animation.large,
            animation.animation_name.as_deref().unwrap(),
        );
        let (width, height) = animation_sheet_dimensions(family);
        let tile_count = width / 8 * height / 8;
        vec![CompiledAnimationAtlas {
            family,
            asset_name: animation.animation_name.clone().unwrap(),
            source_sha256: "fixture".into(),
            width,
            height,
            palette_bgr9: [0; 16],
            palette_banks_bgr9: vec![[0; 16]; 2],
            tiles_4bpp: vec![[0; 32], [0x11; 32]],
            tile_refs: vec![
                TileRef {
                    tile_index: 1,
                    palette_index: 0,
                    h_flip: false,
                    v_flip: false,
                };
                tile_count
            ],
            input_tile_count: tile_count,
            deduplicated_tile_count: 1,
            rom_bytes: 32,
            vram_bytes: 32,
        }]
    }

    #[test]
    fn preserves_cell_transform_timing_order_and_identity() {
        let out = compile_animations(&fixture()).unwrap();
        assert_eq!(out.animations[0].frames[0].cells[0].source.x, Some(-12));
        assert_eq!(out.animations[0].frames[0].cells[0].source.zoom, Some(80));
        let graphics = out.animations[0].frames[0].cells[0]
            .graphics
            .as_ref()
            .unwrap();
        assert_eq!(graphics.source_x, 0);
        assert_eq!(graphics.source_y, 0);
        assert_eq!(graphics.width, 96);
        assert_eq!(graphics.first_source_tile, 0);
        assert_eq!(graphics.tile_columns, 12);
        assert_eq!(graphics.sheet_tile_columns, 60);
        assert_eq!(out.animations[0].timings[0].se_name.as_deref(), Some("hit"));
        assert_eq!(out.animations[0].duration_ticks, 1);
        assert!(!out.project_id.is_empty());
    }

    #[test]
    fn preserves_timeline_order_duration_and_all_cell_timing_fields() {
        let mut document = fixture();
        let first_cell = IrAnimationCellData {
            id: Some(1),
            valid: Some(1),
            cell_id: Some(2),
            x: Some(-31),
            y: Some(17),
            zoom: Some(125),
            tone_red: Some(12),
            tone_green: Some(-7),
            tone_blue: Some(33),
            tone_gray: Some(4),
            transparency: Some(61),
        };
        let second_cell = IrAnimationCellData {
            id: Some(2),
            valid: Some(1),
            cell_id: Some(8),
            x: Some(44),
            y: Some(-19),
            zoom: Some(75),
            tone_red: Some(-20),
            tone_green: Some(0),
            tone_blue: Some(20),
            tone_gray: Some(8),
            transparency: Some(10),
        };
        document.animations[0].frames = vec![
            IrAnimationFrame {
                id: Some(1),
                cells: vec![first_cell.clone()],
            },
            IrAnimationFrame {
                id: Some(2),
                cells: vec![second_cell.clone()],
            },
        ];
        let first_timing = IrAnimationTiming {
            id: Some(10),
            frame: Some(3),
            se_name: Some("first source timing".into()),
            se_volume: Some(70),
            se_tempo: Some(115),
            se_balance: Some(-10),
            flash_scope: Some(2),
            flash_red: Some(64),
            flash_green: Some(32),
            flash_blue: Some(16),
            flash_power: Some(45),
            screen_shake: Some(5),
        };
        let second_timing = IrAnimationTiming {
            id: Some(11),
            frame: Some(1),
            se_name: Some("second source timing".into()),
            se_volume: Some(35),
            se_tempo: Some(90),
            se_balance: Some(12),
            flash_scope: Some(1),
            flash_red: Some(1),
            flash_green: Some(2),
            flash_blue: Some(3),
            flash_power: Some(4),
            screen_shake: Some(2),
        };
        // Preserve authoring order even when timing frame numbers are non-monotonic.
        document.animations[0].timings = vec![first_timing.clone(), second_timing.clone()];
        document.animations[0].scope = Some(1);
        document.animations[0].position = Some(1);

        let compiled = compile_animations(&document).unwrap();
        let animation = &compiled.animations[0];
        assert_eq!(animation.scope, Some(1));
        assert_eq!(animation.position, Some(1));
        assert_eq!(animation.frames.len(), 2);
        assert_eq!(animation.frames[0].source_frame_id, Some(1));
        assert_eq!(animation.frames[1].source_frame_id, Some(2));
        assert_eq!(animation.frames[0].cells[0].source, first_cell);
        assert_eq!(animation.frames[1].cells[0].source, second_cell);
        assert_eq!(animation.timings, vec![first_timing, second_timing]);
        assert_eq!(animation.duration_ticks, 3);
    }

    #[test]
    fn rejects_invalid_timing_and_cell_indices() {
        let mut document = fixture();
        document.animations[0].timings[0].frame = Some(0);
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("outside 1..=65535")
        );
        document = fixture();
        document.animations[0].timings[0].frame = Some(i32::from(u16::MAX));
        assert_eq!(
            compile_animations(&document).unwrap().animations[0].duration_ticks,
            u32::from(u16::MAX)
        );
        document = fixture();
        document.animations[0].timings[0].frame = Some(i32::from(u16::MAX) + 1);
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("exceeds the runtime duration limit 65535")
        );
        document = fixture();
        document.animations[0].frames[0].cells[0].cell_id = Some(-1);
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("negative cell index")
        );
        document = fixture();
        document.animations[0].frames[0].cells[0].cell_id = Some(25);
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("outside 0..25")
        );
        document = fixture();
        document.animations[0].large = Some(true);
        document.animations[0].frames[0].cells[0].cell_id = Some(24);
        let cell = compile_animations(&document).unwrap().animations[0].frames[0].cells[0]
            .graphics
            .clone()
            .unwrap();
        assert_eq!((cell.source_x, cell.source_y, cell.width), (512, 512, 128));
        assert_eq!(cell.first_source_tile, 5_184);
        assert_eq!(cell.tile_columns, 16);
        assert_eq!(cell.sheet_tile_columns, 80);
        document.animations[0].frames[0].cells[0].cell_id = None;
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("active cell without cell_id")
        );
    }

    fn write_indexed_png(path: &std::path::Path, width: u32, height: u32) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_palette(vec![0, 0, 0, 220, 96, 32]);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![1; (width * height) as usize])
            .unwrap();
    }

    #[test]
    fn battle2_resolves_640_sheet_and_compiles_5_by_5_cell_stride() {
        let root = std::env::temp_dir().join(format!(
            "sgd_md09_battle2_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        write_indexed_png(&root.join("Battle2/large_spell.png"), 640, 640);
        write_indexed_png(&root.join("Battle2/fire.png"), 640, 640);
        let resolver = ResourceResolver::new(&root, vec![]);

        let mut document = fixture();
        document.animations[0].large = Some(true);
        document.animations[0].animation_name = Some("large_spell".into());
        document.animations[0].frames[0].cells = [0, 4, 5, 20, 24]
            .into_iter()
            .map(|cell_id| IrAnimationCellData {
                valid: Some(1),
                cell_id: Some(cell_id),
                ..Default::default()
            })
            .collect();
        let resolved = resolve_animation_graphics(&document, &resolver).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].family, AssetCategory::Battle2);
        assert_eq!((resolved[0].width, resolved[0].height), (640, 640));
        let selected_asset = resolver
            .resolve(AssetCategory::Battle2, "large_spell")
            .unwrap();
        assert!(
            selected_asset
                .resolved_path
                .ends_with("Battle2/large_spell.png")
        );

        let compiled = compile_animations(&document).unwrap();
        let animation = &compiled.animations[0];
        assert_eq!(animation.asset_family, Some(AssetCategory::Battle2));
        let expected = [
            (0, 0, 0),
            (512, 0, 64),
            (0, 128, 1280),
            (0, 512, 5120),
            (512, 512, 5184),
        ];
        for (cell, (source_x, source_y, first_source_tile)) in
            animation.frames[0].cells.iter().zip(expected)
        {
            let graphics = cell.graphics.as_ref().unwrap();
            assert_eq!(graphics.width, 128);
            assert_eq!(graphics.height, 128);
            assert_eq!(graphics.sheet_tile_columns, 80);
            assert_eq!(graphics.tile_columns, 16);
            assert_eq!(
                (
                    graphics.source_x,
                    graphics.source_y,
                    graphics.first_source_tile
                ),
                (source_x, source_y, first_source_tile)
            );
        }

        let mut prefixed_document = fixture();
        prefixed_document.animations[0].animation_name = Some("Battle2/fire".into());
        let prefixed = resolve_animation_graphics(&prefixed_document, &resolver).unwrap();
        assert_eq!(prefixed[0].family, AssetCategory::Battle2);
        assert_eq!((prefixed[0].width, prefixed[0].height), (640, 640));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_invalid_animation_scope_and_position_enums() {
        let mut document = fixture();
        document.animations[0].scope = Some(2);
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("expected enum value 0 or 1")
        );

        document = fixture();
        document.animations[0].position = Some(3);
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("expected enum value 0, 1, or 2")
        );
    }

    #[test]
    fn maps_battle_cell_rows_using_full_sheet_stride() {
        let mut document = fixture();
        document.animations[0].frames[0].cells[0].cell_id = Some(5);
        let graphics = compile_animations(&document).unwrap().animations[0].frames[0].cells[0]
            .graphics
            .clone()
            .unwrap();
        assert_eq!(graphics.source_x, 0);
        assert_eq!(graphics.source_y, 96);
        assert_eq!(graphics.first_source_tile, 720);
        assert_eq!(graphics.sheet_tile_columns, 60);
        assert_eq!(graphics.tile_columns, 12);
        assert_eq!(
            graphics.first_source_tile + u32::from(graphics.sheet_tile_columns),
            780
        );
    }

    #[test]
    fn rejects_missing_required_animation_graphics() {
        let root = std::env::temp_dir().join(format!(
            "sgd_md09_missing_asset_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let resolver = ResourceResolver::new(root.clone(), vec![]);
        let error = resolve_animation_graphics(&fixture(), &resolver).unwrap_err();
        assert!(error.contains("required Battle graphic 'spell'"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn plans_sat_and_work_ram_for_peak_animation_frame() {
        let document = fixture();
        let atlas = opaque_animation_atlas(&document);
        let compiled = compile_animations(&document).unwrap();
        let plan = plan_animation_memory(&atlas, &compiled).unwrap();
        let baseline_peak_frame_unique_tile_count = plan.peak_frame_unique_tile_count;
        assert_eq!(plan.atlas_tile_bytes, atlas[0].deduplicated_tile_count * 32);
        assert_eq!(plan.atlas_reference_count, atlas[0].tile_refs.len());
        assert_eq!(plan.atlas_reference_bytes, atlas[0].tile_refs.len() * 4);
        assert_eq!(
            plan.rom_bytes,
            plan.atlas_tile_bytes + plan.atlas_reference_bytes
        );
        assert_eq!(plan.vram_bytes, plan.atlas_tile_bytes);
        assert_eq!(
            plan.vram_capacity_bytes,
            crate::optimizer::MD_MAX_VRAM_BYTES
        );
        assert_eq!(
            plan.vram_fits_if_resident,
            plan.vram_bytes <= plan.vram_capacity_bytes
        );
        assert!(plan.peak_frame_unique_tile_count > 0);
        assert_eq!(
            plan.peak_frame_unique_tile_bytes,
            plan.peak_frame_unique_tile_count * 32
        );
        assert_eq!(plan.cram_capacity_bytes, 4 * 16 * 2);
        assert_eq!(plan.cram_fits, plan.cram_bytes <= plan.cram_capacity_bytes);
        assert_eq!(
            plan.dma_limit_bytes_per_frame,
            crate::optimizer::MD_VBLANK_DMA_BYTES_PER_FRAME
        );
        assert_eq!(
            plan.dma_frames_for_full_upload,
            plan.vram_bytes.div_ceil(plan.dma_limit_bytes_per_frame)
        );
        assert_eq!(
            plan.full_upload_fits_single_frame,
            plan.vram_bytes <= plan.dma_limit_bytes_per_frame
        );
        assert_eq!(
            plan.scanline_sprite_limit,
            crate::optimizer::MD_MAX_SPRITES_PER_SCANLINE
        );
        assert_eq!(
            plan.scanline_sprite_pixel_limit,
            crate::optimizer::MD_MAX_SPRITE_PIXELS_PER_SCANLINE
        );
        assert_eq!(
            plan.estimated_palette_split_sprite_entries_per_animation_frame,
            9
        );
        assert_eq!(
            plan.max_nontransparent_tile_sprites_per_animation_frame,
            144
        );
        assert_eq!(plan.sat_bytes_per_animation_frame, 72);
        assert_eq!(plan.work_ram_sat_staging_bytes_if_compact, 72);
        assert_eq!(plan.sat_entry_limit, 80);
        assert!(plan.palette_split_sat_estimate_fits);

        let mut document = fixture();
        let mut cells = document.animations[0].frames[0].cells.clone();
        cells.resize(9, cells[0].clone());
        document.animations[0].frames[0].cells = cells;
        let atlas = opaque_animation_atlas(&document);
        let compiled = compile_animations(&document).unwrap();
        let plan = plan_animation_memory(&atlas, &compiled).unwrap();
        assert_eq!(
            plan.estimated_palette_split_sprite_entries_per_animation_frame,
            81
        );
        assert_eq!(
            plan.max_nontransparent_tile_sprites_per_animation_frame,
            1_296
        );
        assert_eq!(
            plan.peak_frame_unique_tile_count,
            baseline_peak_frame_unique_tile_count
        );
        assert_eq!(plan.sat_bytes_per_animation_frame, 648);
        assert!(!plan.palette_split_sat_estimate_fits);
    }

    #[test]
    fn plans_extra_sat_entries_when_one_piece_uses_multiple_palette_banks() {
        let document = fixture();
        let mut atlas = opaque_animation_atlas(&document);
        atlas[0].tile_refs[0].palette_index = 1;
        let compiled = compile_animations(&document).unwrap();

        let plan = plan_animation_memory(&atlas, &compiled).unwrap();

        assert_eq!(
            plan.estimated_palette_split_sprite_entries_per_animation_frame,
            10
        );
        assert_eq!(
            plan.max_nontransparent_tile_sprites_per_animation_frame,
            144
        );
    }

    #[test]
    fn rejects_missing_animation_atlas_during_memory_planning() {
        let compiled = compile_animations(&fixture()).unwrap();

        let error = plan_animation_memory(&[], &compiled).unwrap_err();

        assert!(error.contains("has no compiled atlas"));
    }

    #[test]
    fn rejects_tile_reference_outside_compiled_atlas_during_memory_planning() {
        let document = fixture();
        let compiled = compile_animations(&document).unwrap();
        let mut atlas = opaque_animation_atlas(&document);
        atlas[0].tile_refs[0].tile_index = 2;

        let error = plan_animation_memory(&atlas, &compiled).unwrap_err();

        assert!(error.contains("tile index 2 is outside atlas"));
    }

    #[test]
    fn preserves_battler_pose_and_independent_weapon_references() {
        let mut document = fixture();
        document.battler_animations.push(IrBattlerAnimation {
            id: 9,
            name: "Hero".into(),
            speed: Some(4),
            poses: vec![IrBattlerAnimationPose {
                id: Some(2),
                name: Some("Attack".into()),
                battler_name: Some("HeroBattle".into()),
                battler_index: Some(1),
                animation_type: Some(3),
                battle_animation_id: Some(21),
            }],
            weapons: vec![IrBattlerAnimationWeapon {
                id: Some(7),
                name: Some("Sword".into()),
                weapon_name: Some("SwordBattle".into()),
                weapon_index: Some(4),
            }],
        });
        let out = compile_animations(&document).unwrap();
        let battler = &out.battler_animations[0];
        assert_eq!(battler.speed, Some(4));
        assert_eq!(battler.poses[0].asset_name.as_deref(), Some("HeroBattle"));
        assert_eq!(battler.poses[0].battle_animation_id, Some(21));
        assert_eq!(
            battler.weapons[0].asset_name.as_deref(),
            Some("SwordBattle")
        );
        assert_eq!(battler.weapons[0].asset_index, Some(4));
    }

    #[test]
    fn preserves_project_animation_reference_graph() {
        let mut document = fixture();
        document.actors.push(IrActor {
            id: 3,
            class_id: Some(7),
            battler_animation_id: Some(9),
            ..Default::default()
        });
        document.classes.push(IrClass {
            id: 7,
            battler_animation_id: Some(10),
            ..Default::default()
        });
        document.skills.push(IrSkill {
            id: 12,
            name: "Spark".into(),
            description: None,
            kind: None,
            scope: None,
            sp_cost: None,
            power: None,
            hit: None,
            animation_id: Some(21),
            switch_id: None,
            occasion_field: None,
            occasion_battle: None,
        });
        document.states.push(IrState {
            id: 14,
            battler_animation_id: Some(11),
            ..Default::default()
        });
        document.enemies.push(IrEnemy {
            id: 15,
            name: "Slime".into(),
            battler_name: Some("Slime".into()),
            battler_hue: Some(35),
            transparent: Some(true),
            max_hp: 1,
            max_sp: 0,
            attack: 1,
            defense: 1,
            spirit: 1,
            agility: 1,
            exp: 0,
            gold: 0,
            drop_id: None,
            action_count: 0,
        });
        document.troops.push(IrTroop {
            id: 16,
            members: vec![IrTroopMember {
                id: 2,
                enemy_id: 15,
                x: 72,
                y: 44,
                invisible: false,
            }],
            ..Default::default()
        });

        let references = compile_animations(&document).unwrap().references;
        assert_eq!(references.actors[0].class_id, Some(7));
        assert_eq!(references.actors[0].battler_animation_id, Some(9));
        assert_eq!(references.classes[0].battler_animation_id, Some(10));
        assert_eq!(references.skills[0].animation_id, Some(21));
        assert_eq!(references.states[0].battler_animation_id, Some(11));
        assert_eq!(references.enemies[0].battler_hue, Some(35));
        assert_eq!(references.enemies[0].transparent, Some(true));
        assert_eq!(references.troops[0].members[0].enemy_id, 15);
        assert_eq!(references.troops[0].members[0].x, 72);
    }

    #[test]
    fn rejects_negative_battler_graphic_indices() {
        let mut document = fixture();
        document.battler_animations.push(IrBattlerAnimation {
            id: 1,
            poses: vec![IrBattlerAnimationPose {
                battler_index: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        });
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("negative BattleCharSet index")
        );
        document.battler_animations[0].poses.clear();
        document.battler_animations[0]
            .weapons
            .push(IrBattlerAnimationWeapon {
                weapon_index: Some(-1),
                ..Default::default()
            });
        assert!(
            compile_animations(&document)
                .unwrap_err()
                .contains("negative BattleWeapon index")
        );
    }

    #[test]
    fn atlas_quantizes_to_4bpp_and_deduplicates_flip_variants() {
        let mut indices = vec![0u8; 16 * 8];
        for y in 0..8 {
            for x in 0..8 {
                indices[y * 16 + x] = if x < 4 { 1 } else { 2 };
            }
        }
        for y in 0..8 {
            for x in 0..8 {
                indices[y * 16 + 8 + x] = indices[y * 16 + (7 - x)];
            }
        }
        let image = DecodedAssetImage {
            category: AssetCategory::Battle,
            name: "synthetic".into(),
            width: 16,
            height: 8,
            palette_rgb: vec![[0, 0, 0], [255, 32, 16], [16, 64, 255]],
            indices,
            origin: crate::AssetOrigin::ProjectLocal,
            source_path: "synthetic.png".into(),
            source_sha256: "test-hash".into(),
        };
        let atlas = compile_animation_atlas(&compiled_battler_graphic(&image)).unwrap();
        assert_eq!(atlas.input_tile_count, 2);
        assert_eq!(atlas.deduplicated_tile_count, 1);
        assert_eq!(atlas.tile_refs.len(), 2);
        assert!(atlas.tile_refs[1].h_flip);
        assert_eq!(atlas.rom_bytes, 32);
        assert_eq!(atlas.vram_bytes, 32);
    }

    #[test]
    fn precompiles_zoom_and_tone_transform_variants_deterministically() {
        assert_eq!(super::canonical_zoom_bucket(0), 0);
        assert_eq!(super::canonical_zoom_bucket(45), 50);
        assert_eq!(super::canonical_zoom_bucket(100), 100);
        assert_eq!(super::canonical_zoom_bucket(145), 150);

        let gray = super::apply_rm2k3_tone_rgb([200, 40, 20], 100, 100, 100, 0);
        assert_eq!(gray[0], gray[1]);
        assert_eq!(gray[1], gray[2]);

        let (scaled, sw, sh) =
            super::scale_indexed_cell_nearest_centered(&vec![1u8; 96 * 96], 96, 96, 50);
        assert_eq!((sw, sh), (48, 48));
        assert_eq!(scaled.len(), 48 * 48);
        assert!(scaled.iter().all(|&p| p == 1));
    }

    #[test]
    fn classifies_neutral_invisible_and_non_neutral_cell_transforms() {
        let mut document = fixture();
        document.animations[0].frames[0].cells = vec![
            IrAnimationCellData {
                valid: Some(1),
                cell_id: Some(0),
                zoom: Some(100),
                tone_red: Some(100),
                tone_green: Some(100),
                tone_blue: Some(100),
                tone_gray: Some(100),
                ..Default::default()
            },
            IrAnimationCellData {
                valid: Some(1),
                cell_id: Some(0),
                zoom: Some(0),
                ..Default::default()
            },
            IrAnimationCellData {
                valid: Some(1),
                cell_id: Some(0),
                zoom: Some(80),
                ..Default::default()
            },
            IrAnimationCellData {
                valid: Some(1),
                cell_id: Some(0),
                zoom: Some(100),
                tone_red: Some(150),
                ..Default::default()
            },
        ];
        let mut compiled = compile_animations(&document).unwrap();
        let mut palette = [0u16; 16];
        palette[1] = sgd_maker_md_gfx::rgb_to_md_bgr9(220, 96, 32);
        palette[2] = sgd_maker_md_gfx::rgb_to_md_bgr9(32, 64, 220);
        let battle_palettes = (0..4)
            .map(|_| sgd_maker_md_gfx::MdPalette {
                colors: palette,
                used_colors: 3,
            })
            .collect::<Vec<_>>();
        let mut indices = vec![1; 480 * 480];
        for y in 0..96 {
            indices[y * 480 + 8..y * 480 + 16].fill(2);
        }
        let image = DecodedAssetImage {
            category: AssetCategory::Battle,
            name: "spell".into(),
            width: 480,
            height: 480,
            palette_rgb: vec![[0, 0, 0], [220, 96, 32], [32, 64, 220]],
            indices,
            origin: crate::AssetOrigin::ProjectLocal,
            source_path: "Battle/spell.png".into(),
            source_sha256: "synthetic-transform-fixture".into(),
        };

        let bank = compile_transform_variants(
            &mut compiled,
            std::slice::from_ref(&image),
            &battle_palettes,
            1_000,
        )
        .unwrap();

        let cells = &compiled.animations[0].frames[0].cells;
        assert_eq!(
            cells[0].variant_index, None,
            "neutral transforms use the base atlas"
        );
        assert_eq!(cells[1].variant_index, None, "zero zoom is invisible");
        let zoom_variant = cells[2].variant_index.unwrap();
        let tone_variant = cells[3].variant_index.unwrap();
        assert_ne!(zoom_variant, tone_variant);
        assert_eq!(bank.variants.len(), 2);
        assert_eq!(bank.variants[zoom_variant as usize].zoom_bucket, 75);
        assert_eq!(bank.variants[zoom_variant as usize].tone, [100; 4]);
        assert_eq!(bank.variants[tone_variant as usize].zoom_bucket, 100);
        assert_eq!(
            bank.variants[tone_variant as usize].tone,
            [150, 100, 100, 100]
        );
        assert!(!bank.tiles_4bpp.is_empty());
        assert!(!bank.tile_refs.is_empty());

        let mut over_budget = compile_animations(&document).unwrap();
        let error = compile_transform_variants(
            &mut over_budget,
            std::slice::from_ref(&image),
            &battle_palettes,
            0,
        )
        .unwrap_err();
        assert!(error.contains("exceeds the transform tile budget 0"));
        assert!(
            over_budget.animations[0].frames[0]
                .cells
                .iter()
                .all(|cell| cell.variant_index.is_none())
        );

        let mut mid_variant_budget = compile_animations(&document).unwrap();
        let error = compile_transform_variants(
            &mut mid_variant_budget,
            std::slice::from_ref(&image),
            &battle_palettes,
            1,
        )
        .unwrap_err();
        assert!(error.contains("exceeds the transform tile budget 1"));
        assert!(
            mid_variant_budget.animations[0].frames[0]
                .cells
                .iter()
                .all(|cell| cell.variant_index.is_none())
        );
    }
}

/// Canonical precompiled zoom buckets (0 = invisible, 50/75/100/125/150%).
pub fn canonical_zoom_bucket(zoom: i32) -> u16 {
    if zoom <= 0 {
        return 0;
    }
    const BUCKETS: [u16; 5] = [50, 75, 100, 125, 150];
    *BUCKETS
        .iter()
        .min_by_key(|&&b| (i32::from(b) - zoom).abs())
        .unwrap_or(&100)
}

/// Quantizes an RM2K3 tone channel (0..=200) into canonical 50-step buckets.
pub fn canonical_tone_channel(v: i32) -> u8 {
    (((v.clamp(0, 200) + 25) / 50) * 50) as u8
}

/// Applies RM2K3 cell tone (red/green/blue/gray in 0..=200) to an RGB triplet.
pub fn apply_rm2k3_tone_rgb(
    rgb: [u8; 3],
    tone_r: i32,
    tone_g: i32,
    tone_b: i32,
    tone_gray: i32,
) -> [u8; 3] {
    let r = i32::from(rgb[0]);
    let g = i32::from(rgb[1]);
    let b = i32::from(rgb[2]);
    let gray = (77 * r + 150 * g + 29 * b) >> 8;
    let sat = tone_gray.clamp(0, 200);
    let adjust = |c: i32, gain: i32| -> u8 {
        let mixed = gray + ((c - gray) * sat) / 100;
        ((mixed * gain.clamp(0, 200)) / 100).clamp(0, 255) as u8
    };
    [adjust(r, tone_r), adjust(g, tone_g), adjust(b, tone_b)]
}

/// Nearest-neighbor centered scaling of an indexed cell crop to 8px-aligned dimensions.
pub fn scale_indexed_cell_nearest_centered(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    zoom_bucket: u16,
) -> (Vec<u8>, usize, usize) {
    let z = usize::from(zoom_bucket.clamp(25, 150));
    let dst_w = ((src_w * z / 100).clamp(8, 144)).div_ceil(8) * 8;
    let dst_h = ((src_h * z / 100).clamp(8, 144)).div_ceil(8) * 8;
    let mut dst = vec![0u8; dst_w * dst_h];
    for dy in 0..dst_h {
        let sy_rel =
            ((dy as isize - (dst_h as isize) / 2) * 100) / (z as isize) + (src_h as isize) / 2;
        if sy_rel < 0 || sy_rel >= src_h as isize {
            continue;
        }
        let sy = sy_rel as usize;
        for dx in 0..dst_w {
            let sx_rel =
                ((dx as isize - (dst_w as isize) / 2) * 100) / (z as isize) + (src_w as isize) / 2;
            if sx_rel < 0 || sx_rel >= src_w as isize {
                continue;
            }
            dst[dy * dst_w + dx] = src[sy * src_w + sx_rel as usize];
        }
    }
    (dst, dst_w, dst_h)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledTransformVariantSpec {
    pub first_ref: u32,
    pub tile_columns: u8,
    pub rows: u8,
    pub zoom_bucket: u8,
    pub tone: [u8; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledTransformVariantBank {
    pub variants: Vec<CompiledTransformVariantSpec>,
    pub tiles_4bpp: Vec<[u8; 32]>,
    pub tile_refs: Vec<TileRef>,
}

/// Precompiles non-neutral RM2K3 zoom and tone cell variants into a ROM-resident deduplicated tile bank
/// (zero extra Mega Drive Work RAM; VDP DMAs directly from ROM).
pub fn compile_transform_variants(
    compiled: &mut CompiledAnimationSet,
    scene_images: &[DecodedAssetImage],
    battle_palettes: &[sgd_maker_md_gfx::MdPalette],
    max_variant_tiles: usize,
) -> Result<CompiledTransformVariantBank, String> {
    use std::collections::BTreeMap;
    if battle_palettes.len() != 4 {
        return Err("transform variant compiler requires exactly 4 battle palettes".to_owned());
    }
    let img_by_key: BTreeMap<(AssetCategory, &str), &DecodedAssetImage> = scene_images
        .iter()
        .map(|img| ((img.category, img.name.as_str()), img))
        .collect();

    let mut variants = Vec::new();
    let mut tiles_4bpp: Vec<[u8; 32]> = Vec::new();
    let mut tile_refs: Vec<TileRef> = Vec::new();
    let mut tile_dedup: BTreeMap<[u8; 32], u16> = BTreeMap::new();
    let mut variant_lookup: BTreeMap<(AssetCategory, String, u8, u16, [u8; 4]), u16> =
        BTreeMap::new();

    for anim in &mut compiled.animations {
        let (Some(family), Some(asset_name)) = (anim.asset_family, anim.asset_name.clone()) else {
            continue;
        };
        let Some(&img) = img_by_key.get(&(family, asset_name.as_str())) else {
            continue;
        };
        for frame in &mut anim.frames {
            for cell in &mut frame.cells {
                if cell.source.valid != Some(1) {
                    continue;
                }
                let Some(gfx) = &cell.graphics else {
                    continue;
                };
                let zoom = cell.source.zoom.unwrap_or(100);
                if zoom <= 0 {
                    continue;
                }
                let zb = canonical_zoom_bucket(zoom);
                let tb = [
                    canonical_tone_channel(cell.source.tone_red.unwrap_or(100)),
                    canonical_tone_channel(cell.source.tone_green.unwrap_or(100)),
                    canonical_tone_channel(cell.source.tone_blue.unwrap_or(100)),
                    canonical_tone_channel(cell.source.tone_gray.unwrap_or(100)),
                ];
                if zb == 100 && tb == [100, 100, 100, 100] {
                    continue;
                }
                let key = (family, asset_name.clone(), gfx.cell_id, zb, tb);
                if let Some(&existing_idx) = variant_lookup.get(&key) {
                    cell.variant_index = Some(existing_idx);
                    continue;
                }
                if variants.len() >= u16::MAX as usize {
                    return Err(format!(
                        "animation {} exceeds the maximum transform variant count {}",
                        anim.id,
                        u16::MAX
                    ));
                }
                if tiles_4bpp.len() >= max_variant_tiles {
                    return Err(format!(
                        "animation {} cell {} exceeds the transform tile budget {}",
                        anim.id, gfx.cell_id, max_variant_tiles
                    ));
                }
                let sx0 = usize::from(gfx.source_x);
                let sy0 = usize::from(gfx.source_y);
                let sw = usize::from(gfx.width);
                let sh = usize::from(gfx.height);
                if sx0 + sw > img.width || sy0 + sh > img.height {
                    continue;
                }
                let mut crop = vec![0u8; sw * sh];
                for y in 0..sh {
                    let row = (sy0 + y) * img.width + sx0;
                    crop[y * sw..(y + 1) * sw].copy_from_slice(&img.indices[row..row + sw]);
                }
                let (scaled, dw, dh) = scale_indexed_cell_nearest_centered(&crop, sw, sh, zb);
                let tcols = dw / 8;
                let trows = dh / 8;
                let first_ref = tile_refs.len() as u32;
                let mut local_refs = Vec::with_capacity(tcols * trows);

                for ty in 0..trows {
                    for tx in 0..tcols {
                        let mut non_zero = false;
                        let mut bgr9_px = [0u16; 64];
                        for py in 0..8 {
                            for px in 0..8 {
                                let idx = scaled[(ty * 8 + py) * dw + (tx * 8 + px)] as usize;
                                if idx == 0 {
                                    continue;
                                }
                                non_zero = true;
                                let rgb = img.palette_rgb.get(idx).copied().unwrap_or([0, 0, 0]);
                                let toned = apply_rm2k3_tone_rgb(
                                    rgb,
                                    i32::from(tb[0]),
                                    i32::from(tb[1]),
                                    i32::from(tb[2]),
                                    i32::from(tb[3]),
                                );
                                bgr9_px[py * 8 + px] =
                                    sgd_maker_md_gfx::rgb_to_md_bgr9(toned[0], toned[1], toned[2]);
                            }
                        }
                        if !non_zero {
                            local_refs.push(TileRef {
                                tile_index: u16::MAX,
                                palette_index: 0,
                                h_flip: false,
                                v_flip: false,
                            });
                            continue;
                        }
                        let mut best_bank = 0u8;
                        let mut best_err = u64::MAX;
                        let mut best_tile = [0u8; 32];
                        for (bank, pal) in battle_palettes.iter().enumerate() {
                            let mut err = 0u64;
                            let mut tile = [0u8; 32];
                            for py in 0..8 {
                                for pair in 0..4 {
                                    let mut nibs = [0u8; 2];
                                    for side in 0..2 {
                                        let c = bgr9_px[py * 8 + pair * 2 + side];
                                        if c == 0 {
                                            nibs[side] = 0;
                                            continue;
                                        }
                                        let (bi, bd) = pal
                                            .colors
                                            .iter()
                                            .enumerate()
                                            .skip(1)
                                            .take(pal.used_colors.saturating_sub(1))
                                            .map(|(i, &pc)| {
                                                (
                                                    i as u8,
                                                    sgd_maker_md_gfx::bgr9_weighted_distance_sq(
                                                        c, pc,
                                                    ),
                                                )
                                            })
                                            .min_by_key(|&(i, d)| (d, i))
                                            .unwrap_or((1, 0));
                                        err = err.saturating_add(bd);
                                        nibs[side] = bi;
                                    }
                                    tile[py * 4 + pair] = (nibs[0] << 4) | (nibs[1] & 0x0F);
                                }
                            }
                            if err < best_err {
                                best_err = err;
                                best_bank = bank as u8;
                                best_tile = tile;
                            }
                        }
                        let tile_index = if let Some(&existing) = tile_dedup.get(&best_tile) {
                            existing
                        } else if tiles_4bpp.len() < max_variant_tiles
                            && tiles_4bpp.len() < 0x7FFFusize
                        {
                            let idx = tiles_4bpp.len() as u16;
                            tiles_4bpp.push(best_tile);
                            tile_dedup.insert(best_tile, idx);
                            idx
                        } else {
                            return Err(format!(
                                "animation {} cell {} exceeds the transform tile budget {}",
                                anim.id, gfx.cell_id, max_variant_tiles
                            ));
                        };
                        local_refs.push(TileRef {
                            tile_index,
                            palette_index: best_bank,
                            h_flip: false,
                            v_flip: false,
                        });
                    }
                }
                let variant_idx = variants.len() as u16;
                tile_refs.extend(local_refs);
                variants.push(CompiledTransformVariantSpec {
                    first_ref,
                    tile_columns: tcols as u8,
                    rows: trows as u8,
                    zoom_bucket: zb as u8,
                    tone: tb,
                });
                variant_lookup.insert(key, variant_idx);
                cell.variant_index = Some(variant_idx);
            }
        }
    }

    Ok(CompiledTransformVariantBank {
        variants,
        tiles_4bpp,
        tile_refs,
    })
}
