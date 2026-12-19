use sgd_maker_md_assets::{
    AssetCategory, AssetOrigin, ResourceResolver, SpriteRectSpec, adapt_image_nearest,
    check_scanline_limits, evaluate_scene_budget, extract_battlecharset_pose_32x32,
    extract_charset_frames_16x16, extract_chipset_sheets, quantize_to_md_palette15,
};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = std::env::temp_dir().join(format!("sgd_md_assets_{tag}_{nanos}"));
    fs::create_dir_all(&p).unwrap();
    p
}

fn write_indexed_png(path: &std::path::Path, w: u32, h: u32, fill: u8) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(vec![0, 0, 0, 36, 144, 36, 252, 216, 180]);
    let mut writer = enc.write_header().unwrap();
    let data = vec![fill; (w * h) as usize];
    writer.write_image_data(&data).unwrap();
}

#[test]
fn md06_01_resolver_precedence_and_explicit_diagnostics() {
    let proj = temp_dir("proj");
    let rtp = temp_dir("rtp");

    // Same asset name in both -> ProjectLocal must win over RTP (case-insensitive)
    write_indexed_png(&proj.join("ChipSet/town.png"), 480, 256, 1);
    write_indexed_png(&rtp.join("ChipSet/Town.png"), 480, 256, 2);
    // Asset only in RTP -> must resolve from RtpRoot(0)
    write_indexed_png(&rtp.join("Monster/slime.png"), 64, 64, 2);
    // Unsupported .xyz file -> must return explicit format error
    fs::create_dir_all(proj.join("Backdrop")).unwrap();
    fs::write(proj.join("Backdrop/cave.xyz"), b"XYZ1").unwrap();

    let resolver = ResourceResolver::new(&proj, vec![rtp.clone()]);

    let chip = resolver
        .load_indexed_image(AssetCategory::ChipSet, "TOWN")
        .expect("project chipset");
    assert_eq!(chip.origin, AssetOrigin::ProjectLocal);
    assert_eq!(chip.indices[0], 1);

    let mon = resolver
        .load_indexed_image(AssetCategory::Monster, "SLIME")
        .expect("rtp monster");
    assert_eq!(mon.origin, AssetOrigin::RtpRoot(0));

    let err_missing = resolver
        .load_indexed_image(AssetCategory::CharSet, "MissingHero")
        .unwrap_err();
    assert!(err_missing.contains("missing RM2K3 asset 'MissingHero'"));

    let err_xyz = resolver
        .load_indexed_image(AssetCategory::Backdrop, "cave")
        .unwrap_err();
    assert!(err_xyz.contains("unsupported image format '.xyz'"));

    let _ = fs::remove_dir_all(&proj);
    let _ = fs::remove_dir_all(&rtp);
}

#[test]
fn md06_02_03_05_06_extracts_chipset_charset_battlecharset_and_adapts() {
    let proj = temp_dir("sheets");
    write_indexed_png(&proj.join("ChipSet/field.png"), 480, 256, 1);
    write_indexed_png(&proj.join("CharSet/hero.png"), 288, 256, 2);
    write_indexed_png(&proj.join("BattleCharSet/alex.png"), 144, 384, 2);
    write_indexed_png(&proj.join("Backdrop/plains.png"), 320, 240, 1);

    let resolver = ResourceResolver::new(&proj, vec![]);

    let chip = resolver
        .load_indexed_image(AssetCategory::ChipSet, "field")
        .unwrap();
    let sheets = extract_chipset_sheets(&chip).unwrap();
    assert_eq!(sheets.autotile_blocks.len(), 12);
    assert_eq!(sheets.lower_sheet_indices[0], 1);

    let ch = resolver
        .load_indexed_image(AssetCategory::CharSet, "hero")
        .unwrap();
    let frames = extract_charset_frames_16x16(&ch, 0).unwrap();
    assert_eq!(frames.len(), 12);
    assert_eq!(frames[0][0], 2);

    let bch = resolver
        .load_indexed_image(AssetCategory::BattleCharSet, "alex")
        .unwrap();
    let pose = extract_battlecharset_pose_32x32(&bch, 1, 0).unwrap();
    assert_eq!(pose[0], 2);

    let bg = resolver
        .load_indexed_image(AssetCategory::Backdrop, "plains")
        .unwrap();
    let adapted = adapt_image_nearest(&bg, 320, 136);
    assert_eq!(adapted.len(), 320 * 136);

    let _ = fs::remove_dir_all(&proj);
}

#[test]
fn md06_09_palette15_quantization_and_vdp_scanline_budget() {
    let mut pal = vec![[0u8, 0, 0]];
    for i in 1..40u8 {
        pal.push([i * 6, (i * 5) % 255, (i * 3) % 255]);
    }
    let indices: Vec<u8> = (0..256).map(|i| (i % 40) as u8).collect();
    let (md_pal, remapped) = quantize_to_md_palette15(&pal, &indices);
    assert!(md_pal.used_colors <= 16);
    assert!(remapped.iter().all(|&x| x < 16));
    assert_eq!(remapped[0], 0); // transparency preserved

    let ok_sprites = vec![
        SpriteRectSpec {
            x: 48,
            y: 80,
            width_px: 16,
            height_px: 16,
        },
        SpriteRectSpec {
            x: 208,
            y: 80,
            width_px: 32,
            height_px: 32,
        },
    ];
    let budget = evaluate_scene_budget("battle", 320, 128, 96, 1280, &ok_sprites).unwrap();
    assert!(budget.vram_fits);
    assert!(budget.scanline_fits);
    assert!(budget.dma_fits);

    // > 20 sprites on same scanline must fail explicitly
    let overflow_sprites: Vec<SpriteRectSpec> = (0..22)
        .map(|i| SpriteRectSpec {
            x: i * 16,
            y: 80,
            width_px: 16,
            height_px: 16,
        })
        .collect();
    assert!(check_scanline_limits(&overflow_sprites).is_err());
}
