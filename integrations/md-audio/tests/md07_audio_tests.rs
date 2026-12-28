use sgd_maker_md_audio::inventory::{InventoryCompileError, SramLayoutSpec};
use sgd_maker_md_audio::{
    SfxKind, compile_inventory_header, compile_score_to_vgm, default_battle_score,
    default_explore_score, default_md07_items, default_victory_score, generate_sfx_wav,
    parse_smf_note_preview,
};

#[test]
fn md07_vgm_header_loop_and_determinism() {
    let explore = default_explore_score();
    let v1 = compile_score_to_vgm(&explore);
    let v2 = compile_score_to_vgm(&explore);
    assert_eq!(v1, v2, "VGM compilation must be deterministic");
    assert_eq!(&v1[0..4], b"Vgm ");
    let version = u32::from_le_bytes([v1[8], v1[9], v1[10], v1[11]]);
    assert_eq!(version, 0x0000_0150);
    let psg_clk = u32::from_le_bytes([v1[0x0C], v1[0x0D], v1[0x0E], v1[0x0F]]);
    let ym_clk = u32::from_le_bytes([v1[0x2C], v1[0x2D], v1[0x2E], v1[0x2F]]);
    assert_eq!(psg_clk, 3_579_545);
    assert_eq!(ym_clk, 7_670_454);
    let loop_off = u32::from_le_bytes([v1[0x1C], v1[0x1D], v1[0x1E], v1[0x1F]]);
    assert!(loop_off > 0, "looping score must write loop offset");
    assert_eq!(*v1.last().unwrap(), 0x66, "VGM stream must end with 0x66");

    let battle = compile_score_to_vgm(&default_battle_score());
    assert!(battle.len() > 0x40);
    let victory = compile_score_to_vgm(&default_victory_score());
    let vic_loop = u32::from_le_bytes([victory[0x1C], victory[0x1D], victory[0x1E], victory[0x1F]]);
    assert_eq!(vic_loop, 0, "non-looping fanfare must have loop_offset = 0");
}

#[test]
fn md07_smf_midi_parser_and_diagnostics() {
    let invalid = b"NOT_MIDI";
    let err = parse_smf_note_preview(invalid).unwrap_err();
    assert_eq!(err.code, "INVALID_SMF_HEADER");

    // Minimal valid SMF with MThd + MTrk containing C4 (60) and E4 (64) Note-On events
    let smf = [
        b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 0, 96, b'M', b'T', b'r', b'k', 0, 0, 0, 12,
        0x00, 0x90, 60, 100, // delta 0, note 60 vel 100
        0x30, 0x90, 64, 100, // delta 48, note 64 vel 100
        0x00, 0xFF, 0x2F, 0x00, // End of track
    ];
    let notes = parse_smf_note_preview(&smf).unwrap();
    assert_eq!(notes, vec![60, 64]);
}

#[test]
fn md07_sfx_wav_headers_are_valid_and_deterministic() {
    for kind in [
        SfxKind::Cursor,
        SfxKind::Confirm,
        SfxKind::Cancel,
        SfxKind::Attack,
        SfxKind::Skill,
        SfxKind::Heal,
        SfxKind::Save,
        SfxKind::Load,
        SfxKind::Error,
    ] {
        let w1 = generate_sfx_wav(kind);
        let w2 = generate_sfx_wav(kind);
        assert_eq!(w1, w2);
        assert_eq!(&w1[0..4], b"RIFF");
        assert_eq!(&w1[8..12], b"WAVE");
        assert_eq!(&w1[12..16], b"fmt ");
        assert_eq!(&w1[36..40], b"data");
        assert!(w1.len() > 44);
    }
}

#[test]
fn md07_inventory_and_sram_budget_validation() {
    let items = default_md07_items();
    let sram = SramLayoutSpec::md07_default();
    assert!(sram.fits_64k_cart);
    let hdr = compile_inventory_header(&items, &sram).unwrap();
    assert!(hdr.contains("#define MD07_ITEM_COUNT 9"));
    assert!(hdr.contains("#define MD07_EQUIP_SLOT_COUNT 5"));
    assert!(hdr.contains("#define ITEM_KIND_ARMOR 3"));
    assert!(hdr.contains("#define ITEM_KIND_HELMET 4"));
    assert!(hdr.contains("#define ITEM_KIND_ACCESSORY 5"));
    assert!(hdr.contains("Potion"));
    assert!(hdr.contains("SteelBlade"));

    let mut bad_items = items.clone();
    bad_items[0].name = "Poção".to_string();
    assert!(matches!(
        compile_inventory_header(&bad_items, &sram),
        Err(InventoryCompileError::NonAsciiItemName { .. })
    ));

    let bad_sram = SramLayoutSpec {
        fits_64k_cart: false,
        total_sram_bytes_used: 40_000,
        ..sram
    };
    assert!(matches!(
        compile_inventory_header(&items, &bad_sram),
        Err(InventoryCompileError::SramOverflow { .. })
    ));
}
