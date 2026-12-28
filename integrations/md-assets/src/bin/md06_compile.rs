//! Thin CLI entry point for the Mega Drive / SGDK asset & scene compiler (P2).
//!
//! All compiler passes, versioned contracts, hardware budgets, and SGDK emitters
//! live in library modules under `sgd_maker_md_assets`.

fn main() -> Result<(), String> {
    sgd_maker_md_assets::pipeline::run_cli()
}
