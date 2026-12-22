use sgd_maker_md_audio::inventory::{Md07BudgetReport, SramLayoutSpec};
use sgd_maker_md_audio::{
    SfxKind, compile_inventory_header, compile_score_to_vgm, default_battle_score,
    default_explore_score, default_md07_items, default_victory_score, generate_sfx_wav,
};
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().collect();
    let res_dir = args.get(1).map(String::as_str).unwrap_or("res");
    let inv_hdr_path = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("build/md07_inventory.h");
    let report_path = args
        .get(3)
        .map(String::as_str)
        .unwrap_or("build/md07_budget_report.json");

    fs::create_dir_all(res_dir).expect("create res dir");
    if let Some(parent) = Path::new(inv_hdr_path).parent() {
        fs::create_dir_all(parent).expect("create build dir");
    }
    if let Some(parent) = Path::new(report_path).parent() {
        fs::create_dir_all(parent).expect("create report dir");
    }

    let bgm_explore = compile_score_to_vgm(&default_explore_score());
    let bgm_battle = compile_score_to_vgm(&default_battle_score());
    let bgm_victory = compile_score_to_vgm(&default_victory_score());

    fs::write(Path::new(res_dir).join("bgm_explore.vgm"), &bgm_explore)
        .expect("write bgm_explore.vgm");
    fs::write(Path::new(res_dir).join("bgm_battle.vgm"), &bgm_battle)
        .expect("write bgm_battle.vgm");
    fs::write(Path::new(res_dir).join("bgm_victory.vgm"), &bgm_victory)
        .expect("write bgm_victory.vgm");

    let sfx_kinds = [
        SfxKind::Cursor,
        SfxKind::Confirm,
        SfxKind::Cancel,
        SfxKind::Attack,
        SfxKind::Skill,
        SfxKind::Heal,
        SfxKind::Save,
        SfxKind::Load,
        SfxKind::Error,
    ];
    let mut sfx_wav_total_bytes = 0usize;
    let mut res_txt = String::new();
    res_txt.push_str("XGM2 bgm_explore \"bgm_explore.vgm\"\n");
    res_txt.push_str("XGM2 bgm_battle \"bgm_battle.vgm\"\n");
    res_txt.push_str("XGM2 bgm_victory \"bgm_victory.vgm\"\n");

    for kind in sfx_kinds {
        let wav = generate_sfx_wav(kind);
        sfx_wav_total_bytes += wav.len();
        fs::write(Path::new(res_dir).join(kind.filename()), &wav).expect("write sfx wav");
        let _ = writeln!(
            res_txt,
            "WAV {} \"{}\" XGM2 13300",
            kind.symbol_name(),
            kind.filename()
        );
    }
    fs::write(Path::new(res_dir).join("resources.res"), res_txt).expect("write resources.res");

    let items = default_md07_items();
    let sram = SramLayoutSpec::md07_default();
    let inv_hdr = compile_inventory_header(&items, &sram).expect("compile inventory header");
    fs::write(inv_hdr_path, inv_hdr).expect("write inventory header");

    let report = Md07BudgetReport {
        bgm_explore_vgm_bytes: bgm_explore.len(),
        bgm_battle_vgm_bytes: bgm_battle.len(),
        bgm_victory_vgm_bytes: bgm_victory.len(),
        sfx_wav_total_bytes,
        inventory_item_count: items.len(),
        sram,
        audio_and_sram_fit: sram.fits_64k_cart,
    };
    let json = serde_json::to_string_pretty(&report).expect("serialize md07 budget report");
    fs::write(report_path, json).expect("write md07 budget report");
}
