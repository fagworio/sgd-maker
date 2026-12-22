use sgd_maker_md_gfx::{
    compile_palettes, deduplicate_tiles_with_flips, emit_sgdk_c_header, evaluate_vram_budget,
    load_png_rgba, slice_16x16_to_8x8,
};
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 4 {
        eprintln!("Usage: md02_compile <input.png> <out_header.h> <out_report.json>");
        std::process::exit(2);
    }
    let input_png = PathBuf::from(&args[1]);
    let out_header = PathBuf::from(&args[2]);
    let out_report = PathBuf::from(&args[3]);

    let decoded = load_png_rgba(&input_png).expect("load synthetic PNG");
    let pal_res = compile_palettes(&[(
        "synthetic_tileset",
        decoded.width,
        decoded.height,
        &decoded.rgba,
    )]);
    let qimg = &pal_res.images[0];
    let subtiles = slice_16x16_to_8x8(qimg.width, qimg.height, &qimg.indices).expect("slice 16x16");
    let tagged: Vec<_> = subtiles
        .into_iter()
        .map(|t| (t, qimg.palette_index))
        .collect();
    let dedup = deduplicate_tiles_with_flips(&tagged);
    let budget = evaluate_vram_budget(
        dedup.unique_tiles_count,
        pal_res.palettes.len(),
        dedup.total_input_tiles,
    );

    let header = emit_sgdk_c_header(
        &pal_res.palettes,
        &dedup,
        (decoded.width / 16) as usize,
        (decoded.height / 16) as usize,
    );
    if let Some(parent) = out_header.parent() {
        fs::create_dir_all(parent).expect("create header parent dir");
    }
    fs::write(&out_header, header).expect("write generated C header");

    let mut all_diags = pal_res.diagnostics;
    all_diags.extend(budget.diagnostics.clone());
    let report = serde_json::json!({
        "input_png": input_png,
        "width": decoded.width,
        "height": decoded.height,
        "palette_count": pal_res.palettes.len(),
        "deduplication": dedup,
        "vram_budget": budget,
        "diagnostics": all_diags,
    });
    if let Some(parent) = out_report.parent() {
        fs::create_dir_all(parent).expect("create report parent dir");
    }
    fs::write(
        &out_report,
        serde_json::to_string_pretty(&report).expect("serialize report"),
    )
    .expect("write JSON report");
}
