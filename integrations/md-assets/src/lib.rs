pub mod compiler_contract;
pub mod animation_compiler;
pub mod hardware_budget;
pub mod map_trace;
pub mod optimizer;
pub mod pipeline;
pub mod project_battle;
pub mod project_exploration;
pub mod project_map_events;
pub mod resolver;
pub mod scene_palette;
pub mod sgdk_emitter;
pub mod sheets;
pub mod ui_compiler;
pub mod ui_font;

pub use compiler_contract::{
    BACKEND_CONTRACT_VERSION, BACKEND_ID, BACKEND_MANIFEST_SCHEMA, BackendBuildManifest,
    BackendCapabilities, BackendCompileConfig, BackendDiagnostic, BackendDiagnosticSeverity,
    BackendHardwareBudget, BackendPaletteMode, SUPPORTED_IR_VERSIONS, validate_ir_for_backend,
};

pub use map_trace::{
    MapCellTraceRecord, MapQuadrantTrace, MapTileTraceInput, MapTileTraceReport,
    MapWaterAnimationFrameTrace, build_map_tile_trace,
};
pub use optimizer::{
    MD_MAX_SPRITE_PIXELS_PER_SCANLINE, MD_MAX_SPRITES_PER_SCANLINE, MD_MAX_SPRITES_TOTAL,
    MD_MAX_VRAM_BYTES, MD_VBLANK_DMA_BYTES_PER_FRAME, SpriteRectSpec, VdpSceneBudget,
    check_scanline_limits, evaluate_scene_budget, quantize_to_md_palette15,
    quantize_to_md_palette15_local_contrast, remap_indices_to_palette15,
};
pub use project_exploration::{ProjectExplorationCharacter, resolve_project_exploration_character};
pub use project_map_events::{find_project_ir_map, select_event_map_for_asset_mode};
pub use resolver::{
    AssetCategory, AssetOrigin, DecodedAssetImage, ResolvedAssetPath, ResourceResolver,
    decode_xyz_indexed,
};
pub use scene_palette::{
    AppliedScenePaletteRegionsV3, AppliedScenePaletteV2, ScenePaletteCollectionV1,
    ScenePaletteImageRegionV1, adapt_scene_palette_plan_v3, apply_scene_palette_plan,
    apply_scene_palette_plan_to_image_regions_v3, collect_scene_palette_image_regions,
    collect_scene_palette_request, collect_scene_palette_request_with_event_tiles,
    render_scene_palette_preview_rgb, source_tile_regions,
};
pub use sheets::{
    ChipsetSheets, SystemUiSlices, adapt_image_nearest, encode_event_character_frames,
    encode_sprite_rect_column_major, extract_battlecharset_pose_32x32,
    extract_battlecharset_pose_48x48, extract_charset_frames_16x16, extract_charset_frames_24x32,
    extract_chipset_sheets, extract_system_ui_slices, pad_center_image,
};
