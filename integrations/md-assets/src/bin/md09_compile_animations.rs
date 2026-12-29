use flate2::{Compression, write::GzEncoder};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sgd_maker_md_assets::ResourceResolver;
use sgd_maker_md_assets::animation_compiler::{
    compile_animation_atlas_pal02, compile_animations,
    extract_battle_weapons, extract_battlecharset_poses, plan_animation_memory,
    resolve_animation_graphics, resolve_monster_graphics,
};
use sgd_maker_md_assets::resolver::AssetCategory;
use sgd_maker_md_assets::{
    ScenePaletteImageRegionV1, apply_scene_palette_plan_to_image_regions_v3,
    collect_scene_palette_image_regions,
};
use sgd_maker_md_gfx::{
    PaletteAssetCategoryV1, PaletteAssetOriginV1, PaletteTileRegionV1, plan_scene_palettes_v3,
};
use sgd_maker_md_ir::IrDocument;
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
struct Manifest {
    schema_version: &'static str,
    project_id: String,
    project_revision: String,
    compiled: sgd_maker_md_assets::animation_compiler::CompiledAnimationSet,
    atlases: Vec<CompactAtlas>,
    battle_char_poses: Vec<sgd_maker_md_assets::animation_compiler::ExtractedBattleCharPose>,
    battle_weapons: Vec<sgd_maker_md_assets::animation_compiler::ExtractedBattleWeapon>,
    monsters: Vec<sgd_maker_md_assets::animation_compiler::CompiledMonsterGraphic>,
    memory: sgd_maker_md_assets::animation_compiler::AnimationMemoryPlan,
    pal02_request_tile_count: usize,
    pal02_asset_count: usize,
    pal02_palette_count: usize,
    pal02_diagnostics: Vec<sgd_maker_md_gfx::PaletteDiagnosticV1>,
    pal02_blob: BlobDescriptor,
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn write_gzip_blob(path: PathBuf, raw: &[u8]) -> Result<BlobDescriptor, String> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(raw).map_err(|e| format!("gzip {}: {e}", path.display()))?;
    let stored = encoder.finish().map_err(|e| format!("finish gzip {}: {e}", path.display()))?;
    fs::write(&path, &stored).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(BlobDescriptor {
        file: path.file_name().and_then(|name| name.to_str()).ok_or("blob path has no UTF-8 file name")?.to_owned(),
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
    let mut enforce_sat_budget = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--ir" => ir_path = args.next().map(PathBuf::from),
            "--project-dir" => project = args.next().map(PathBuf::from),
            "--rtp-dir" => rtp.push(args.next().ok_or("--rtp-dir requires path")?.into()),
            "--output" => output = args.next().map(PathBuf::from),
            "--fail-on-sat-over-budget" => enforce_sat_budget = true,
            "--help" | "-h" => {
                println!(
                    "md09_compile_animations --ir <IR-document-or-bundle.json> --project-dir <RM2K3-project> [--rtp-dir <RTP>]... --output <manifest.json> [--fail-on-sat-over-budget]"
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
    let compiled = compile_animations(&document)?;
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
    let pal02_plan = plan_scene_palettes_v3(&pal02_request).map_err(|diagnostics| {
        format!("PAL.02 animation scene planning failed: {diagnostics:?}")
    })?;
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
                    (PaletteAssetOriginV1::Project, sgd_maker_md_assets::AssetOrigin::ProjectLocal) => true,
                    (PaletteAssetOriginV1::Rtp { root_index }, sgd_maker_md_assets::AssetOrigin::RtpRoot(actual)) => {
                        *root_index as usize == *actual
                    }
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
    let memory = plan_animation_memory(&atlases, &compiled)?;
    validate_sat_budget(
        enforce_sat_budget,
        memory.estimated_palette_split_sprite_entries_per_animation_frame,
        memory.sat_entry_limit,
    )?;
    let output_parent = output.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    fs::create_dir_all(output_parent).map_err(|e| format!("create {}: {e}", output_parent.display()))?;
    let stem = output.file_stem().and_then(|value| value.to_str()).ok_or("output file name is not UTF-8")?;
    let mut compact_atlases = Vec::with_capacity(atlases.len());
    for (index, atlas) in atlases.into_iter().enumerate() {
        let tile_raw = atlas.tiles_4bpp.iter().flat_map(|tile| tile.iter().copied()).collect::<Vec<_>>();
        let mut refs_raw = Vec::with_capacity(atlas.tile_refs.len() * 4);
        for tile_ref in &atlas.tile_refs {
            refs_raw.extend_from_slice(&tile_ref.tile_index.to_le_bytes());
            refs_raw.push(tile_ref.palette_index);
            refs_raw.push(u8::from(tile_ref.h_flip) | (u8::from(tile_ref.v_flip) << 1));
        }
        let tile_blob = write_gzip_blob(output_parent.join(format!("{stem}-atlas-{index:03}.tiles.gz")), &tile_raw)?;
        let refs_blob = write_gzip_blob(output_parent.join(format!("{stem}-atlas-{index:03}.refs.gz")), &refs_raw)?;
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
    let pal02_raw = serde_json::to_vec(&(&pal02_request, &pal02_plan)).map_err(|e| e.to_string())?;
    let pal02_blob = write_gzip_blob(output_parent.join(format!("{stem}-pal02.json.gz")), &pal02_raw)?;
    let manifest = Manifest {
        schema_version: "sgd.md09_compiled_animation_manifest.v2",
        project_id: document.source.project_id.clone(),
        project_revision: document.source.project_revision.clone(),
        compiled,
        atlases: compact_atlases,
        battle_char_poses: poses,
        battle_weapons: weapons,
        monsters,
        memory,
        pal02_request_tile_count: pal02_request.tiles.len(),
        pal02_asset_count: pal02_request.assets.len(),
        pal02_palette_count: pal02_plan.palettes.len(),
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
    use super::{parse_ir_document_json, validate_sat_budget};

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
}
