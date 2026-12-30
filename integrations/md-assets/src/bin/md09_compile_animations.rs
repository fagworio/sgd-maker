use flate2::{Compression, write::GzEncoder};
use serde::{Deserialize, Serialize};
use sgd_maker_md_assets::ResourceResolver;
use sgd_maker_md_assets::animation_compiler::{
    CompiledTransformVariantSpec, compile_animation_atlas_pal02, compile_animations,
    compile_transform_variants, extract_battle_weapons, extract_battlecharset_poses,
    plan_animation_memory, resolve_animation_graphics, resolve_monster_graphics,
};
use sgd_maker_md_assets::resolver::AssetCategory;
use sgd_maker_md_assets::{
    ScenePaletteImageRegionV1, apply_scene_palette_plan_to_image_regions_v3,
    collect_scene_palette_image_regions,
};
use sgd_maker_md_gfx::{
    MdPalette, PaletteAssetCategoryV1, PaletteAssetOriginV1, PaletteAssignmentPlanV3,
    PaletteTileRegionV1, ScenePaletteRequestV3, bgr9_weighted_distance_sq, plan_scene_palettes_v3,
};
use sgd_maker_md_ir::IrDocument;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

#[derive(Serialize)]
struct BlobDescriptor {
    file: String,
    codec: &'static str,
    raw_bytes: usize,
    raw_sha256: String,
    stored_bytes: usize,
    stored_sha256: String,
}

#[derive(Serialize)]
struct CompactAtlas {
    family: sgd_maker_md_assets::resolver::AssetCategory,
    asset_name: String,
    source_sha256: String,
    width: usize,
    height: usize,
    palette_bgr9: [u16; 16],
    palette_banks_bgr9: Vec<[u16; 16]>,
    input_tile_count: usize,
    unique_tile_count: usize,
    tile_blob: BlobDescriptor,
    refs_blob: BlobDescriptor,
}

#[derive(Serialize)]
struct CompactTransformVariants {
    variants: Vec<CompiledTransformVariantSpec>,
    unique_tile_count: usize,
    tile_blob: BlobDescriptor,
    refs_blob: BlobDescriptor,
}

#[derive(Serialize)]
struct Manifest {
    schema_version: &'static str,
    project_id: String,
    project_revision: String,
    compiled: sgd_maker_md_assets::animation_compiler::CompiledAnimationSet,
    atlases: Vec<CompactAtlas>,
    transform_variants: CompactTransformVariants,
    battle_char_poses: Vec<sgd_maker_md_assets::animation_compiler::ExtractedBattleCharPose>,
    battle_weapons: Vec<sgd_maker_md_assets::animation_compiler::ExtractedBattleWeapon>,
    monsters: Vec<sgd_maker_md_assets::animation_compiler::CompiledMonsterGraphic>,
    memory: sgd_maker_md_assets::animation_compiler::AnimationMemoryPlan,
    pal02_request_tile_count: usize,
    pal02_asset_count: usize,
    pal02_palette_count: usize,
    pal02_shared_battle_palette: bool,
    pal02_battle_palette_report_sha256: Option<String>,
    pal02_total_weighted_distance: u64,
    pal02_diagnostics: Vec<sgd_maker_md_gfx::PaletteDiagnosticV1>,
    pal02_blob: BlobDescriptor,
}

#[derive(Deserialize)]
struct BattlePaletteReport {
    project_id: String,
    project_revision: String,
    battle_scene_palette_banks_bgr9: Vec<MdPalette>,
}

struct PaletteBankCandidate {
    weighted_distance: u64,
    bank: u8,
}

fn palette_sprite_chunk_key(
    tile: &sgd_maker_md_gfx::TilePaletteRequestV3,
) -> Result<(sgd_maker_md_gfx::PaletteAssetIdentityV1, usize, usize), String> {
    let columns = match tile.identity.asset.category {
        PaletteAssetCategoryV1::Battle => 60usize,
        PaletteAssetCategoryV1::Battle2 => 80usize,
        _ => return Err("animation palette request contains a non-Battle asset".to_owned()),
    };
    let source_index = usize::from(tile.identity.source_tile_index);
    if source_index >= columns * columns {
        return Err(format!(
            "animation palette tile {} is outside its {}x{} sheet",
            source_index, columns, columns
        ));
    }
    // RM2K3 cells are 12x12 or 16x16 tiles, so cell edges align to 4x4 VDP sprite chunks.
    Ok((
        tile.identity.asset.clone(),
        (source_index % columns) / 4,
        (source_index / columns) / 4,
    ))
}

fn remap_tile_colors(
    tile: &sgd_maker_md_gfx::TilePaletteRequestV3,
    palette: &MdPalette,
) -> Result<(u64, Vec<(u16, u8)>), String> {
    let mut color_indices = Vec::with_capacity(tile.color_histogram.len());
    let mut distance = 0u64;
    for &(source_color, count) in &tile.color_histogram {
        let (color_index, color_distance) = palette
            .colors
            .iter()
            .enumerate()
            .skip(1)
            .take(palette.used_colors.saturating_sub(1))
            .map(|(index, target)| (index, bgr9_weighted_distance_sq(source_color, *target)))
            .min_by_key(|(index, color_distance)| (*color_distance, *index))
            .ok_or("battle palette bank has no opaque colors")?;
        color_indices.push((source_color, color_index as u8));
        distance = distance.saturating_add(
            color_distance
                .saturating_mul(u64::from(count))
                .saturating_mul(u64::from(tile.constraints.priority.max(1))),
        );
    }
    Ok((distance, color_indices))
}

fn rebase_palette_plan_to_battle_banks(
    request: &ScenePaletteRequestV3,
    plan: &mut PaletteAssignmentPlanV3,
    palettes: &[MdPalette],
) -> Result<(), String> {
    if palettes.len() != 4
        || palettes.iter().any(|palette| {
            palette.used_colors == 0 || palette.used_colors > 16 || palette.colors[0] != 0
        })
    {
        return Err("battle palette report must contain four valid BGR9 palettes".to_owned());
    }
    let tiles = request
        .tiles
        .iter()
        .map(|tile| (&tile.identity, tile))
        .collect::<std::collections::BTreeMap<_, _>>();
    if tiles.len() != request.tiles.len() || plan.tiles.len() != request.tiles.len() {
        return Err("PAL.02 animation plan does not exactly cover its request".to_owned());
    }

    let mut sprite_chunks = std::collections::BTreeMap::new();
    for tile in &request.tiles {
        sprite_chunks
            .entry(palette_sprite_chunk_key(tile)?)
            .or_insert_with(Vec::new)
            .push(tile);
    }
    let mut bank_by_chunk = std::collections::BTreeMap::new();
    for (chunk, chunk_tiles) in sprite_chunks {
        let allowed_banks = chunk_tiles.iter().fold(0b1111u8, |mask, tile| {
            mask & tile.constraints.allowed_bank_mask
        });
        let mut best: Option<PaletteBankCandidate> = None;
        for (bank, palette) in palettes.iter().enumerate() {
            if allowed_banks & (1 << bank) == 0 {
                continue;
            }
            let distance = chunk_tiles.iter().try_fold(0u64, |sum, tile| {
                remap_tile_colors(tile, palette)
                    .map(|(tile_distance, _)| sum.saturating_add(tile_distance))
            })?;
            if best.as_ref().is_none_or(|candidate| {
                (distance, bank as u8) < (candidate.weighted_distance, candidate.bank)
            }) {
                best = Some(PaletteBankCandidate {
                    weighted_distance: distance,
                    bank: bank as u8,
                });
            }
        }
        let candidate = best.ok_or("animation sprite chunk has no common allowed palette bank")?;
        bank_by_chunk.insert(chunk, candidate.bank);
    }

    let mut total_weighted_distance = 0u64;
    for assignment in &mut plan.tiles {
        let tile = tiles
            .get(&assignment.identity)
            .ok_or("PAL.02 animation plan contains an unknown tile")?;
        let chunk = palette_sprite_chunk_key(tile)?;
        let bank = *bank_by_chunk
            .get(&chunk)
            .ok_or("PAL.02 animation plan has no bank for sprite chunk")?;
        let (distance, color_indices) = remap_tile_colors(tile, &palettes[usize::from(bank)])?;
        assignment.bank = bank;
        assignment.color_indices = color_indices;
        assignment.weighted_distance = distance;
        total_weighted_distance = total_weighted_distance.saturating_add(distance);
    }
    plan.palettes = palettes.to_vec();
    plan.total_weighted_distance = total_weighted_distance;
    Ok(())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn write_gzip_blob(path: PathBuf, raw: &[u8]) -> Result<BlobDescriptor, String> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(raw)
        .map_err(|e| format!("gzip {}: {e}", path.display()))?;
    let stored = encoder
        .finish()
        .map_err(|e| format!("finish gzip {}: {e}", path.display()))?;
    fs::write(&path, &stored).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(BlobDescriptor {
        file: path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("blob path has no UTF-8 file name")?
            .to_owned(),
        codec: "gzip",
        raw_bytes: raw.len(),
        raw_sha256: sha256(raw),
        stored_bytes: stored.len(),
        stored_sha256: sha256(&stored),
    })
}

fn parse_ir_document_json(bytes: &[u8]) -> Result<IrDocument, String> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("parse IR JSON: {e}"))?;
    let document = value.get("document").unwrap_or(&value).clone();
    serde_json::from_value(document).map_err(|e| format!("parse IR document: {e}"))
}

fn validate_sat_budget(
    enforce: bool,
    estimated_entries: usize,
    entry_limit: usize,
) -> Result<(), String> {
    if enforce && estimated_entries > entry_limit {
        return Err(format!(
            "animation frame SAT estimate {estimated_entries} exceeds the Mega Drive limit {entry_limit}"
        ));
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut ir_path = None;
    let mut project = None;
    let mut rtp = Vec::new();
    let mut output = None;
    let mut battle_palette_report = None;
    let mut enforce_sat_budget = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--ir" => ir_path = args.next().map(PathBuf::from),
            "--project-dir" => project = args.next().map(PathBuf::from),
            "--rtp-dir" => rtp.push(args.next().ok_or("--rtp-dir requires path")?.into()),
            "--output" => output = args.next().map(PathBuf::from),
            "--battle-palette-report" => battle_palette_report = args.next().map(PathBuf::from),
            "--fail-on-sat-over-budget" => enforce_sat_budget = true,
            "--help" | "-h" => {
                println!(
                    "md09_compile_animations --ir <IR-document-or-bundle.json> --project-dir <RM2K3-project> [--rtp-dir <RTP>]... --output <manifest.json> [--battle-palette-report <md06-budget-report.json>] [--fail-on-sat-over-budget]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let ir_path = ir_path.ok_or("missing --ir")?;
    let project = project.ok_or("missing --project-dir")?;
    let output = output.ok_or("missing --output")?;
    let document = parse_ir_document_json(
        &fs::read(&ir_path).map_err(|e| format!("read {}: {e}", ir_path.display()))?,
    )?;
    let resolver = ResourceResolver::new(project, rtp);
    let mut compiled = compile_animations(&document)?;
    let mut images = resolve_animation_graphics(&document, &resolver)?;
    let poses = extract_battlecharset_poses(&document, &resolver)?;
    let weapons = extract_battle_weapons(&document, &resolver)?;
    let monsters = resolve_monster_graphics(&document, &resolver)?;
    let mut scene_images = Vec::new();
    for animation in &document.animations {
        let Some(name) = animation.animation_name.as_deref() else {
            continue;
        };
        let category = if name.to_ascii_lowercase().starts_with("battle2/")
            || (animation.large == Some(true) && !name.to_ascii_lowercase().starts_with("battle/"))
        {
            AssetCategory::Battle2
        } else {
            AssetCategory::Battle
        };
        let image = resolver.load_indexed_image(category, name)?;
        if !scene_images
            .iter()
            .any(|existing: &sgd_maker_md_assets::DecodedAssetImage| {
                existing.category == image.category
                    && existing.name == image.name
                    && existing.source_sha256 == image.source_sha256
            })
        {
            scene_images.push(image);
        }
    }
    let regions = scene_images
        .iter()
        .map(|image| ScenePaletteImageRegionV1 {
            image,
            region: PaletteTileRegionV1::LowerStatic,
            x: 0,
            y: 0,
            width: image.width,
            height: image.height,
            source_tile_index_base: 0,
            allowed_bank_mask: 0b1111,
            priority: 128,
        })
        .collect::<Vec<_>>();
    let pal02_request = collect_scene_palette_image_regions("md09-animation-effects", &regions)?;
    let mut pal02_plan = plan_scene_palettes_v3(&pal02_request).map_err(|diagnostics| {
        format!("PAL.02 animation scene planning failed: {diagnostics:?}")
    })?;
    let shared_battle_palette_report_sha256 = if let Some(path) = battle_palette_report {
        let bytes = fs::read(&path)
            .map_err(|error| format!("read battle palette report {}: {error}", path.display()))?;
        let report: BattlePaletteReport = serde_json::from_slice(&bytes)
            .map_err(|error| format!("parse battle palette report {}: {error}", path.display()))?;
        if report.project_id != document.source.project_id
            || report.project_revision != document.source.project_revision
        {
            return Err(format!(
                "battle palette report identity/revision mismatch: expected {}/{}, got {}/{}",
                document.source.project_id,
                document.source.project_revision,
                report.project_id,
                report.project_revision
            ));
        }
        rebase_palette_plan_to_battle_banks(
            &pal02_request,
            &mut pal02_plan,
            &report.battle_scene_palette_banks_bgr9,
        )?;
        Some(sha256(&bytes))
    } else {
        None
    };
    let pal02_applied =
        apply_scene_palette_plan_to_image_regions_v3(&pal02_request, &pal02_plan, &regions)?;
    // Keep a single atlas per resolved image identity, deduplicating duplicate references.
    images.sort_by(|a, b| {
        (a.family, &a.asset_name, &a.source_sha256).cmp(&(
            b.family,
            &b.asset_name,
            &b.source_sha256,
        ))
    });
    images.dedup_by(|a, b| {
        a.family == b.family && a.asset_name == b.asset_name && a.source_sha256 == b.source_sha256
    });
    let atlases = scene_images
        .iter()
        .map(|image| {
            let applied = pal02_applied.image_for(image)?;
            let mut banks = std::collections::BTreeMap::new();
            for planned in &pal02_plan.tiles {
                let asset = &planned.identity.asset;
                let category_matches = matches!(
                    (asset.category, image.category),
                    (PaletteAssetCategoryV1::Battle, AssetCategory::Battle)
                        | (PaletteAssetCategoryV1::Battle2, AssetCategory::Battle2)
                );
                let origin_matches = match (&asset.origin, &image.origin) {
                    (
                        PaletteAssetOriginV1::Project,
                        sgd_maker_md_assets::AssetOrigin::ProjectLocal,
                    ) => true,
                    (
                        PaletteAssetOriginV1::Rtp { root_index },
                        sgd_maker_md_assets::AssetOrigin::RtpRoot(actual),
                    ) => *root_index as usize == *actual,
                    _ => false,
                };
                if category_matches
                    && origin_matches
                    && asset.logical_name == image.name
                    && asset.source_sha256 == image.source_sha256
                {
                    banks.insert(planned.identity.source_tile_index, planned.bank);
                }
            }
            let palette_banks = pal02_plan
                .palettes
                .iter()
                .map(|palette| palette.colors)
                .collect::<Vec<_>>();
            compile_animation_atlas_pal02(applied, &banks, &palette_banks)
        })
        .collect::<Result<Vec<_>, String>>()?;
    // The runtime reserves bit 15 as the variant-bank tag and serializes the
    // remaining 15 bits as the tile index. This is a format limit, not a claim
    // that all variants fit in VRAM simultaneously; frames upload only needed tiles.
    const MAX_TRANSFORM_VARIANT_TILES: usize = 0x7FFF;
    let transform_bank = compile_transform_variants(
        &mut compiled,
        &scene_images,
        &pal02_plan.palettes,
        MAX_TRANSFORM_VARIANT_TILES,
    )?;
    let mut memory = plan_animation_memory(&atlases, &compiled)?;
    memory.transform_variant_tile_bytes = transform_bank
        .tiles_4bpp
        .len()
        .checked_mul(32)
        .ok_or("transform variant ROM size overflow")?;
    memory.transform_variant_reference_bytes = transform_bank
        .tile_refs
        .len()
        .checked_mul(4)
        .ok_or("transform variant reference ROM size overflow")?;
    memory.rom_bytes = memory
        .rom_bytes
        .checked_add(memory.transform_variant_tile_bytes)
        .and_then(|bytes| bytes.checked_add(memory.transform_variant_reference_bytes))
        .ok_or("animation ROM size overflow including transform variants")?;
    validate_sat_budget(
        enforce_sat_budget,
        memory.estimated_palette_split_sprite_entries_per_animation_frame,
        memory.sat_entry_limit,
    )?;
    let output_parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    fs::create_dir_all(output_parent)
        .map_err(|e| format!("create {}: {e}", output_parent.display()))?;
    let stem = output
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or("output file name is not UTF-8")?;
    let mut compact_atlases = Vec::with_capacity(atlases.len());
    for (index, atlas) in atlases.into_iter().enumerate() {
        let tile_raw = atlas
            .tiles_4bpp
            .iter()
            .flat_map(|tile| tile.iter().copied())
            .collect::<Vec<_>>();
        let mut refs_raw = Vec::with_capacity(atlas.tile_refs.len() * 4);
        for tile_ref in &atlas.tile_refs {
            refs_raw.extend_from_slice(&tile_ref.tile_index.to_le_bytes());
            refs_raw.push(tile_ref.palette_index);
            refs_raw.push(u8::from(tile_ref.h_flip) | (u8::from(tile_ref.v_flip) << 1));
        }
        let tile_blob = write_gzip_blob(
            output_parent.join(format!("{stem}-atlas-{index:03}.tiles.gz")),
            &tile_raw,
        )?;
        let refs_blob = write_gzip_blob(
            output_parent.join(format!("{stem}-atlas-{index:03}.refs.gz")),
            &refs_raw,
        )?;
        compact_atlases.push(CompactAtlas {
            family: atlas.family,
            asset_name: atlas.asset_name,
            source_sha256: atlas.source_sha256,
            width: atlas.width,
            height: atlas.height,
            palette_bgr9: atlas.palette_bgr9,
            palette_banks_bgr9: atlas.palette_banks_bgr9,
            input_tile_count: atlas.input_tile_count,
            unique_tile_count: atlas.deduplicated_tile_count,
            tile_blob,
            refs_blob,
        });
    }
    let var_tile_raw = transform_bank
        .tiles_4bpp
        .iter()
        .flat_map(|tile| tile.iter().copied())
        .collect::<Vec<_>>();
    let mut var_refs_raw = Vec::with_capacity(transform_bank.tile_refs.len() * 4);
    for tile_ref in &transform_bank.tile_refs {
        var_refs_raw.extend_from_slice(&tile_ref.tile_index.to_le_bytes());
        var_refs_raw.push(tile_ref.palette_index);
        var_refs_raw.push(u8::from(tile_ref.h_flip) | (u8::from(tile_ref.v_flip) << 1));
    }
    let var_tile_blob = write_gzip_blob(
        output_parent.join(format!("{stem}-variants.tiles.gz")),
        &var_tile_raw,
    )?;
    let var_refs_blob = write_gzip_blob(
        output_parent.join(format!("{stem}-variants.refs.gz")),
        &var_refs_raw,
    )?;
    let transform_variants = CompactTransformVariants {
        variants: transform_bank.variants,
        unique_tile_count: transform_bank.tiles_4bpp.len(),
        tile_blob: var_tile_blob,
        refs_blob: var_refs_blob,
    };
    let pal02_raw =
        serde_json::to_vec(&(&pal02_request, &pal02_plan)).map_err(|e| e.to_string())?;
    let pal02_blob = write_gzip_blob(
        output_parent.join(format!("{stem}-pal02.json.gz")),
        &pal02_raw,
    )?;
    let manifest = Manifest {
        schema_version: "sgd.md09_compiled_animation_manifest.v2",
        project_id: document.source.project_id.clone(),
        project_revision: document.source.project_revision.clone(),
        compiled,
        atlases: compact_atlases,
        transform_variants,
        battle_char_poses: poses,
        battle_weapons: weapons,
        monsters,
        memory,
        pal02_request_tile_count: pal02_request.tiles.len(),
        pal02_asset_count: pal02_request.assets.len(),
        pal02_palette_count: pal02_plan.palettes.len(),
        pal02_shared_battle_palette: shared_battle_palette_report_sha256.is_some(),
        pal02_battle_palette_report_sha256: shared_battle_palette_report_sha256,
        pal02_total_weighted_distance: pal02_plan.total_weighted_distance,
        pal02_diagnostics: pal02_plan.diagnostics,
        pal02_blob,
    };
    let bytes = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
    fs::write(&output, &bytes).map_err(|e| format!("write {}: {e}", output.display()))?;
    println!(
        "manifest={} bytes={} animations={} atlases={} poses={} weapons={} monsters={} pal02_tiles={}",
        output.display(),
        bytes.len(),
        manifest.compiled.animations.len(),
        manifest.atlases.len(),
        manifest.battle_char_poses.len(),
        manifest.battle_weapons.len(),
        manifest.monsters.len(),
        manifest.pal02_request_tile_count
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{parse_ir_document_json, rebase_palette_plan_to_battle_banks, validate_sat_budget};
    use sgd_maker_md_gfx::{
        MdPalette, PaletteAssetCategoryV1, PaletteAssetIdentityV1, PaletteAssetOriginV1,
        PaletteConstraintsV1, PaletteTileIdentityV1, PaletteTileRegionV1,
        SCENE_PALETTE_REQUEST_V3_SCHEMA, ScenePaletteRequestV3, TilePaletteRequestV3,
        plan_scene_palettes_v3,
    };

    const DOCUMENT: &str = r#"{
        "ir_version":"1.5",
        "source":{"project_id":"qa","project_revision":"r1","project_name":null,"source_engine":"RPG Maker 2003","player_start":null},
        "maps":[],"actors":[],"skills":[],"items":[]
    }"#;

    #[test]
    fn accepts_ir_document_and_md01_bundle_inputs() {
        let document = parse_ir_document_json(DOCUMENT.as_bytes()).unwrap();
        assert_eq!(document.source.project_id, "qa");

        let bundle = format!("{{\"document\":{DOCUMENT},\"compatibility_diagnostics\":[]}}");
        let document = parse_ir_document_json(bundle.as_bytes()).unwrap();
        assert_eq!(document.source.project_revision, "r1");
    }

    #[test]
    fn sat_budget_gate_is_opt_in_and_rejects_over_limit_estimates() {
        assert!(validate_sat_budget(false, 81, 80).is_ok());
        assert!(validate_sat_budget(true, 80, 80).is_ok());
        let error = validate_sat_budget(true, 81, 80).unwrap_err();
        assert!(error.contains("estimate 81 exceeds the Mega Drive limit 80"));
    }

    #[test]
    fn animation_tiles_choose_the_closest_existing_battle_palette_bank() {
        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::Battle,
            logical_name: "2003 Blow".to_owned(),
            source_sha256: "source-hash".to_owned(),
            origin: PaletteAssetOriginV1::Rtp { root_index: 0 },
        };
        let identity = PaletteTileIdentityV1 {
            asset: asset.clone(),
            region: PaletteTileRegionV1::ImageRegion,
            source_tile_index: 17,
        };
        let adjacent_identity = PaletteTileIdentityV1 {
            asset: asset.clone(),
            region: PaletteTileRegionV1::ImageRegion,
            source_tile_index: 18,
        };
        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "battle-animation-test".to_owned(),
            assets: vec![asset],
            tiles: vec![
                TilePaletteRequestV3 {
                    identity,
                    color_histogram: vec![(0x0200, 64)],
                    constraints: PaletteConstraintsV1 {
                        allowed_bank_mask: 0b1111,
                        transparent_index: Some(0),
                        priority: 128,
                    },
                },
                TilePaletteRequestV3 {
                    identity: adjacent_identity,
                    color_histogram: vec![(0x0400, 64)],
                    constraints: PaletteConstraintsV1 {
                        allowed_bank_mask: 0b1111,
                        transparent_index: Some(0),
                        priority: 128,
                    },
                },
            ],
        };
        let mut plan = plan_scene_palettes_v3(&request).expect("animation palette plan");
        let palettes = [0x0002, 0x0200, 0x0400, 0x0600].map(|color| MdPalette {
            colors: [0, color, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            used_colors: 2,
        });

        rebase_palette_plan_to_battle_banks(&request, &mut plan, &palettes)
            .expect("shared battle palette remap");

        assert_eq!(plan.palettes, palettes);
        assert_eq!(plan.tiles[0].bank, 1);
        assert_eq!(plan.tiles[0].color_indices, vec![(0x0200, 1)]);
        assert_eq!(plan.tiles[0].weighted_distance, 0);
        assert_eq!(plan.tiles[1].bank, 1);
        assert_eq!(plan.tiles[1].color_indices, vec![(0x0400, 1)]);
        assert!(plan.tiles[1].weighted_distance > 0);
        assert_eq!(
            plan.total_weighted_distance,
            plan.tiles[0].weighted_distance + plan.tiles[1].weighted_distance
        );
    }

    #[test]
    fn shared_battle_palette_requires_four_valid_banks_and_exact_request_coverage() {
        let asset = PaletteAssetIdentityV1 {
            category: PaletteAssetCategoryV1::Battle2,
            logical_name: "empty".to_owned(),
            source_sha256: "hash".to_owned(),
            origin: PaletteAssetOriginV1::Project,
        };
        let request = ScenePaletteRequestV3 {
            schema: SCENE_PALETTE_REQUEST_V3_SCHEMA.to_owned(),
            scene_id: "empty".to_owned(),
            assets: vec![asset],
            tiles: Vec::new(),
        };
        let mut plan = plan_scene_palettes_v3(&request).expect("empty plan");
        let invalid = [MdPalette {
            colors: [0; 16],
            used_colors: 1,
        }];
        let error = rebase_palette_plan_to_battle_banks(&request, &mut plan, &invalid)
            .expect_err("must reject a report without four battle banks");
        assert!(error.contains("four valid BGR9 palettes"));
    }
}
