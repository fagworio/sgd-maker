use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::IrDocument;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicCategory {
    CharSet,
    ChipSet,
    FaceSet,
    Picture,
    System,
    Other,
}

impl GraphicCategory {
    pub fn folder_name(self) -> &'static str {
        match self {
            Self::CharSet => "CharSet",
            Self::ChipSet => "ChipSet",
            Self::FaceSet => "FaceSet",
            Self::Picture => "Picture",
            Self::System => "System",
            Self::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetResolutionStatus {
    Resolved,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphicAssetEntry {
    pub category: GraphicCategory,
    pub name: String,
    pub status: AssetResolutionStatus,
    pub resolved_path: Option<PathBuf>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphicInventory {
    pub entries: Vec<GraphicAssetEntry>,
    pub resolved_count: usize,
    pub missing_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedRgbaImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decodes a PNG file into 8-bit RGBA pixels without modifying the source file.
pub fn load_png_rgba(path: &Path) -> Result<DecodedRgbaImage, String> {
    let file = File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("failed to decode PNG header {}: {e}", path.display()))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("failed to decode PNG frame {}: {e}", path.display()))?;
    buf.truncate(info.buffer_size());

    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Grayscale => buf.into_iter().flat_map(|g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => {
            return Err(format!(
                "unexpected indexed color after EXPAND in {}",
                path.display()
            ));
        }
    };

    Ok(DecodedRgbaImage {
        width: info.width,
        height: info.height,
        rgba,
    })
}

fn resolve_asset_file(
    project_dir: &Path,
    category: GraphicCategory,
    name: &str,
) -> Option<PathBuf> {
    let folder = project_dir.join(category.folder_name());
    if !folder.is_dir() {
        return None;
    }
    for ext in ["png", "PNG", "bmp", "BMP", "xyz", "XYZ"] {
        let candidate = folder.join(format!("{name}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let exact = folder.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    None
}

/// Builds a read-only graphic inventory strictly from `IrDocument` (decoupled from `project-core`).
pub fn build_graphic_inventory(
    project_dir: &Path,
    ir_doc: &IrDocument,
) -> Result<GraphicInventory, String> {
    let mut requested: BTreeSet<(GraphicCategory, String)> = BTreeSet::new();
    for actor in &ir_doc.actors {
        if let Some(ch) = actor.character.as_deref().filter(|s| !s.is_empty()) {
            requested.insert((GraphicCategory::CharSet, ch.to_string()));
        }
        if let Some(fc) = actor.face.as_deref().filter(|s| !s.is_empty()) {
            requested.insert((GraphicCategory::FaceSet, fc.to_string()));
        }
    }
    for chipset in &ir_doc.chipsets {
        if !chipset.chipset_name.is_empty() {
            requested.insert((GraphicCategory::ChipSet, chipset.chipset_name.clone()));
        }
    }
    for map in &ir_doc.maps {
        for ev in &map.events {
            for page in &ev.pages {
                if !page.graphic.character_name.is_empty() {
                    requested.insert((
                        GraphicCategory::CharSet,
                        page.graphic.character_name.clone(),
                    ));
                }
            }
        }
    }
    for vehicle in &ir_doc.vehicles {
        if !vehicle.character_name.is_empty() {
            requested.insert((GraphicCategory::CharSet, vehicle.character_name.clone()));
        }
    }

    let mut entries = Vec::with_capacity(requested.len());
    let mut resolved_count = 0usize;
    let mut missing_count = 0usize;

    for (category, name) in requested {
        if let Some(path) = resolve_asset_file(project_dir, category, &name) {
            let dims = if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("png"))
            {
                load_png_rgba(&path).ok().map(|img| (img.width, img.height))
            } else {
                None
            };
            resolved_count += 1;
            entries.push(GraphicAssetEntry {
                category,
                name,
                status: AssetResolutionStatus::Resolved,
                resolved_path: Some(path),
                width: dims.map(|d| d.0),
                height: dims.map(|d| d.1),
            });
        } else {
            missing_count += 1;
            entries.push(GraphicAssetEntry {
                category,
                name,
                status: AssetResolutionStatus::Missing,
                resolved_path: None,
                width: None,
                height: None,
            });
        }
    }

    Ok(GraphicInventory {
        entries,
        resolved_count,
        missing_count,
    })
}
