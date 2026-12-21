use crate::compiler::CompiledMapSet;
use serde::{Deserialize, Serialize};
use sgd_maker_md_gfx::{BYTES_PER_TILE_4BPP, VRAM_BUDGET_BYTES};

pub const RAM_BUDGET_BYTES: usize = 65_536;
/// Conservative NTSC VBlank DMA transfer budget per frame (~7.5 KiB).
pub const VBLANK_DMA_BUDGET_BYTES: usize = 7_680;
/// SGDK default 64x32 tile nametable per plane (4096 bytes * 2 planes = 8192 bytes).
pub const VDP_PLANES_NAMETABLE_BYTES: usize = 64 * 32 * 2 * 2;
/// `Md03WaterAnimCell`: x/y plus three frames of four 16-bit VDP words.
pub const WATER_ANIMATION_CELL_ROM_BYTES: usize = 2 + 2 + (3 * 4 * 2);
/// A water animation update replaces the four 16-bit nametable entries of a metatile.
pub const WATER_ANIMATION_TILEMAP_BYTES_PER_CELL: usize = 4 * 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapBudgetReport {
    pub unique_tile_count: usize,
    pub raw_tile_count: usize,
    pub tile_vram_bytes: usize,
    pub plane_nametable_vram_bytes: usize,
    pub sprite_vram_bytes: usize,
    pub total_vram_bytes: usize,
    pub vram_budget_bytes: usize,
    pub vram_fits: bool,
    pub rom_map_data_bytes: usize,
    pub water_animation_rom_bytes: usize,
    pub max_ram_collision_bytes: usize,
    pub runtime_state_ram_bytes: usize,
    pub total_ram_bytes: usize,
    pub ram_budget_bytes: usize,
    pub ram_fits: bool,
    pub scroll_strip_dma_bytes_per_step: usize,
    pub water_animation_tilemap_bytes_per_update: usize,
    pub vblank_dma_budget_bytes: usize,
    pub vblank_dma_fits: bool,
}

/// Computes VRAM, RAM, and per-frame VBlank DMA budgets for a compiled map set.
pub fn evaluate_map_budget(compiled: &CompiledMapSet, sprite_tiles: usize) -> MapBudgetReport {
    let tile_vram_bytes = compiled.unique_tiles.len() * BYTES_PER_TILE_4BPP;
    let sprite_vram_bytes = sprite_tiles * BYTES_PER_TILE_4BPP;
    let total_vram_bytes = tile_vram_bytes + VDP_PLANES_NAMETABLE_BYTES + sprite_vram_bytes;

    let mut rom_map_data_bytes = tile_vram_bytes;
    let mut max_ram_collision_bytes = 0usize;
    let mut max_phys_dim = 0usize;
    let mut water_animation_rom_bytes = 0usize;
    let mut max_water_animation_cells = 0usize;

    for map in &compiled.maps {
        rom_map_data_bytes += (map.bg_a_cells.len() + map.bg_b_cells.len()) * 2;
        rom_map_data_bytes += map.collision.cell_masks.len();
        let water_cells = map.water_animation_cells.len().max(1);
        let water_bytes = water_cells * WATER_ANIMATION_CELL_ROM_BYTES;
        water_animation_rom_bytes += water_bytes;
        rom_map_data_bytes += water_bytes;
        max_water_animation_cells = max_water_animation_cells.max(map.water_animation_cells.len());
        max_ram_collision_bytes = max_ram_collision_bytes.max(map.collision.cell_masks.len());
        max_phys_dim = max_phys_dim
            .max(map.physical_width as usize)
            .max(map.physical_height as usize);
    }

    let runtime_state_ram_bytes = 256;
    let total_ram_bytes = max_ram_collision_bytes + runtime_state_ram_bytes;
    // Per-step scrolling updates at most 1 row/column of 64 cells on BG_A + BG_B = 64 * 2 * 2 = 256 bytes
    let scroll_strip_dma_bytes_per_step = max_phys_dim.max(64) * 2 * 2;
    let water_animation_tilemap_bytes_per_update =
        max_water_animation_cells * WATER_ANIMATION_TILEMAP_BYTES_PER_CELL;

    MapBudgetReport {
        unique_tile_count: compiled.unique_tiles.len(),
        raw_tile_count: compiled.raw_8x8_count,
        tile_vram_bytes,
        plane_nametable_vram_bytes: VDP_PLANES_NAMETABLE_BYTES,
        sprite_vram_bytes,
        total_vram_bytes,
        vram_budget_bytes: VRAM_BUDGET_BYTES,
        vram_fits: total_vram_bytes <= VRAM_BUDGET_BYTES,
        rom_map_data_bytes,
        water_animation_rom_bytes,
        max_ram_collision_bytes,
        runtime_state_ram_bytes,
        total_ram_bytes,
        ram_budget_bytes: RAM_BUDGET_BYTES,
        ram_fits: total_ram_bytes <= RAM_BUDGET_BYTES,
        scroll_strip_dma_bytes_per_step,
        water_animation_tilemap_bytes_per_update,
        vblank_dma_budget_bytes: VBLANK_DMA_BUDGET_BYTES,
        vblank_dma_fits: scroll_strip_dma_bytes_per_step <= VBLANK_DMA_BUDGET_BYTES,
    }
}
