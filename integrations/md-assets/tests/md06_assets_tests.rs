use flate2::Compression;
use flate2::write::ZlibEncoder;
use sgd_maker_md_assets::{
    AssetCategory, AssetOrigin, ResourceResolver, SpriteRectSpec, adapt_image_nearest,
    check_scanline_limits, encode_sprite_rect_column_major, evaluate_scene_budget,
    extract_battlecharset_pose_32x32, extract_battlecharset_pose_48x48,
    extract_charset_frames_16x16, extract_charset_frames_24x32, extract_chipset_sheets,
    extract_system_ui_slices, pad_center_image, quantize_to_md_palette15,
};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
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

fn write_color_png(path: &std::path::Path, w: u32, h: u32, color: png::ColorType, pixels: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
}

fn write_bmp(
    path: &std::path::Path,
    width: i32,
    height: i32,
    bpp: u16,
    palette_bgra: &[[u8; 4]],
    pixel_bytes: &[u8],
) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let data_offset = 14 + 40 + palette_bgra.len() * 4;
    let file_size = data_offset + pixel_bytes.len();
    let mut bytes = Vec::with_capacity(file_size);
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&(file_size as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&(data_offset as u32).to_le_bytes());
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&bpp.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&(pixel_bytes.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 8]);
    bytes.extend_from_slice(&(palette_bgra.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    for color in palette_bgra {
        bytes.extend_from_slice(color);
    }
    bytes.extend_from_slice(pixel_bytes);
    fs::write(path, bytes).unwrap();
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
    // Real .xyz file -> must decode XYZ1 + zlib palette + pixels
    fs::create_dir_all(proj.join("Backdrop")).unwrap();
    let mut xyz_payload = vec![0u8; 768 + 16 * 16];
    xyz_payload[3] = 10;
    xyz_payload[4] = 200;
    xyz_payload[5] = 30;
    for px in &mut xyz_payload[768..] {
        *px = 1;
    }
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&xyz_payload).unwrap();
    let zbytes = enc.finish().unwrap();
    let mut xyz_bytes = Vec::new();
    xyz_bytes.extend_from_slice(b"XYZ1");
    xyz_bytes.extend_from_slice(&16u16.to_le_bytes());
    xyz_bytes.extend_from_slice(&16u16.to_le_bytes());
    xyz_bytes.extend_from_slice(&zbytes);
    fs::write(proj.join("Backdrop/cave.xyz"), xyz_bytes).unwrap();

    // Unsupported .tga file -> must return explicit format error
    fs::create_dir_all(proj.join("Panorama")).unwrap();
    fs::write(proj.join("Panorama/sky.tga"), b"TGA").unwrap();

    let resolver = ResourceResolver::new(&proj, vec![rtp.clone()]);

    let chip = resolver
        .load_indexed_image(AssetCategory::ChipSet, "TOWN")
        .expect("project chipset");
    assert_eq!(chip.origin, AssetOrigin::ProjectLocal);
    assert_eq!(chip.indices[0], 1);
    assert_eq!(chip.source_sha256.len(), 64);

    let mon = resolver
        .load_indexed_image(AssetCategory::Monster, "SLIME")
        .expect("rtp monster");
    assert_eq!(mon.origin, AssetOrigin::RtpRoot(0));

    let cave = resolver
        .load_indexed_image(AssetCategory::Backdrop, "cave")
        .expect("xyz backdrop");
    assert_eq!(cave.width, 16);
    assert_eq!(cave.height, 16);
    assert_eq!(cave.palette_rgb[1], [10, 200, 30]);
    assert_eq!(cave.indices[0], 1);

    let err_missing = resolver
        .load_indexed_image(AssetCategory::CharSet, "MissingHero")
        .unwrap_err();
    assert!(err_missing.contains("missing RM2K3 asset 'MissingHero'"));

    let err_tga = resolver
        .load_indexed_image(AssetCategory::Panorama, "sky")
        .unwrap_err();
    assert!(err_tga.contains("unsupported image format '.tga'"));

    let _ = fs::remove_dir_all(&proj);
    let _ = fs::remove_dir_all(&rtp);
}

#[test]
fn md08_negative_anti_placeholder_and_bad_dimensions() {
    let proj = temp_dir("neg");
    write_indexed_png(&proj.join("ChipSet/Exterior.png"), 64, 64, 1); // too small (< 480x256)
    write_indexed_png(&proj.join("CharSet/Actor1.png"), 64, 64, 1); // too small (< 288x256)
    write_indexed_png(&proj.join("System/System.png"), 16, 16, 1); // too small (< 96x32)
    fs::create_dir_all(proj.join("Backdrop")).unwrap();
    fs::write(proj.join("Backdrop/broken.xyz"), b"BADHDR").unwrap();
    let mut huge_xyz = b"XYZ1".to_vec();
    huge_xyz.extend_from_slice(&u16::MAX.to_le_bytes());
    huge_xyz.extend_from_slice(&u16::MAX.to_le_bytes());
    fs::write(proj.join("Backdrop/huge.xyz"), huge_xyz).unwrap();

    let resolver = ResourceResolver::new(&proj, vec![]);
    assert!(
        resolver
            .load_indexed_image(AssetCategory::Backdrop, "broken")
            .unwrap_err()
            .contains("invalid XYZ1 header")
    );
    assert!(
        resolver
            .load_indexed_image(AssetCategory::Backdrop, "huge")
            .unwrap_err()
            .contains("maximum 16777216 pixels")
    );
    let small_chip = resolver
        .load_indexed_image(AssetCategory::ChipSet, "Exterior")
        .unwrap();
    assert!(extract_chipset_sheets(&small_chip).is_err());

    let small_char = resolver
        .load_indexed_image(AssetCategory::CharSet, "Actor1")
        .unwrap();
    assert!(extract_charset_frames_24x32(&small_char, 0).is_err());

    let small_sys = resolver
        .load_indexed_image(AssetCategory::System, "System")
        .unwrap();
    assert!(extract_system_ui_slices(&small_sys).is_err());

    // Fail-closed CLI test: md06_compile --require-real-assets without valid project must fail != 0
    let bin = env!("CARGO_BIN_EXE_md06_compile");
    let status = Command::new(bin)
        .arg("--require-real-assets")
        .arg("--project-dir")
        .arg(&proj)
        .arg("--out-h")
        .arg(proj.join("out.h"))
        .arg("--out-report")
        .arg(proj.join("rep.json"))
        .status()
        .expect("run md06_compile");
    assert!(!status.success());

    let status_no_proj = Command::new(bin)
        .arg("--require-real-assets")
        .status()
        .expect("run md06_compile no proj");
    assert!(!status_no_proj.success());

    let _ = fs::remove_dir_all(&proj);
}

#[test]
fn md08_decodes_png_rgb_rgba_and_bmp_8_24_bit() {
    let proj = temp_dir("formats");
    write_color_png(
        &proj.join("Panorama/rgb.png"),
        2,
        1,
        png::ColorType::Rgb,
        &[255, 0, 0, 0, 0, 0],
    );
    write_color_png(
        &proj.join("Panorama/rgba.png"),
        2,
        1,
        png::ColorType::Rgba,
        &[0, 0, 0, 0, 0, 255, 0, 255],
    );
    // 2x2 8-bit BMP, bottom-up rows, each row padded to 4 bytes.
    write_bmp(
        &proj.join("Battle2/indexed.bmp"),
        2,
        2,
        8,
        &[[0, 0, 0, 0], [0, 0, 255, 0]],
        &[1, 0, 0, 0, 0, 1, 0, 0],
    );
    // 2x2 24-bit BMP, bottom-up BGR rows, each row padded to 4 bytes.
    write_bmp(
        &proj.join("Battle2/rgb24.bmp"),
        2,
        2,
        24,
        &[],
        &[0, 255, 0, 255, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0],
    );

    let resolver = ResourceResolver::new(&proj, vec![]);
    let rgb = resolver
        .load_indexed_image(AssetCategory::Panorama, "rgb")
        .unwrap();
    assert_eq!((rgb.width, rgb.height), (2, 1));
    assert_ne!(rgb.indices[0], 0);
    assert_ne!(rgb.indices[1], 0); // opaque black is distinct from transparent index 0

    let rgba = resolver
        .load_indexed_image(AssetCategory::Panorama, "rgba")
        .unwrap();
    assert_eq!(rgba.indices[0], 0);
    assert_ne!(rgba.indices[1], 0);

    let indexed = resolver
        .load_indexed_image(AssetCategory::Battle2, "indexed")
        .unwrap();
    assert_eq!((indexed.width, indexed.height), (2, 2));
    assert_eq!(indexed.indices, [0, 1, 1, 0]);

    let bmp24 = resolver
        .load_indexed_image(AssetCategory::Battle2, "rgb24")
        .unwrap();
    assert_eq!((bmp24.width, bmp24.height), (2, 2));
    assert!(bmp24.indices.iter().all(|&idx| idx != 0));
    assert_eq!(bmp24.palette_rgb[bmp24.indices[0] as usize], [252, 0, 0]);

    let _ = fs::remove_dir_all(&proj);
}

#[test]
fn md08_column_major_and_48x48_extraction() {
    let mut px = vec![0u8; 24 * 32];
    px[0] = 3; // top-left pixel (x=0, y=0)
    px[8] = 5; // tile col 1, row 0 (x=8, y=0)
    let tiles = encode_sprite_rect_column_major(&px, 24, 0, 0, 3, 4);
    assert_eq!(tiles.len(), 12);
    assert_eq!(tiles[0][0] >> 4, 3); // col 0, row 0
    assert_eq!(tiles[4][0] >> 4, 5); // col 1, row 0 is at index 1*4 + 0 = 4 (column-major!)

    let proj = temp_dir("48x48");
    write_indexed_png(&proj.join("BattleCharSet/Hero.png"), 144, 384, 4);
    write_indexed_png(&proj.join("Monster/Goblin.png"), 46, 73, 7);
    let resolver = ResourceResolver::new(&proj, vec![]);
    let bch = resolver
        .load_indexed_image(AssetCategory::BattleCharSet, "Hero")
        .unwrap();
    let pose = extract_battlecharset_pose_48x48(&bch, 0, 1).unwrap();
    assert_eq!(pose.len(), 48 * 48);
    assert_eq!(pose[0], 4);

    let mon = resolver
        .load_indexed_image(AssetCategory::Monster, "Goblin")
        .unwrap();
    let padded = pad_center_image(&mon, 48, 80);
    assert_eq!(padded[0], 0); // top-left padding is transparent
    assert_eq!(padded[3 * 48 + 1], 7); // centered goblin body is opaque
    let _ = fs::remove_dir_all(&proj);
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
    assert_eq!(budget.max_sprites_active, 2);
    assert_eq!(budget.max_sprites_on_scanline, 2);
    assert_eq!(budget.max_sprite_px_on_scanline, 48);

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

    let total_overflow: Vec<SpriteRectSpec> = (0..9)
        .map(|_| SpriteRectSpec {
            x: 0,
            y: 0,
            width_px: 96,
            height_px: 96,
        })
        .collect();
    let total_error = check_scanline_limits(&total_overflow).unwrap_err();
    assert!(total_error.contains("total hardware sprite count 81"));
}
