use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetCategory {
    ChipSet,
    CharSet,
    BattleCharSet,
    Monster,
    Backdrop,
    System,
    System2,
    Battle,
    Battle2,
    FaceSet,
    Weapon,
    Panorama,
    Title,
    GameOver,
    Picture,
}

impl AssetCategory {
    pub fn folder_name(self) -> &'static str {
        match self {
            Self::ChipSet => "ChipSet",
            Self::CharSet => "CharSet",
            Self::BattleCharSet => "BattleCharSet",
            Self::Monster => "Monster",
            Self::Backdrop => "Backdrop",
            Self::System => "System",
            Self::System2 => "System2",
            Self::Battle => "Battle",
            Self::Battle2 => "Battle2",
            Self::FaceSet => "FaceSet",
            Self::Weapon => "Weapon",
            Self::Panorama => "Panorama",
            Self::Title => "Title",
            Self::GameOver => "GameOver",
            Self::Picture => "Picture",
        }
    }

    pub fn candidate_folders(self) -> &'static [&'static str] {
        match self {
            Self::Weapon => &["Weapon", "BattleWeapon"],
            _ => match self {
                Self::ChipSet => &["ChipSet"],
                Self::CharSet => &["CharSet"],
                Self::BattleCharSet => &["BattleCharSet"],
                Self::Monster => &["Monster"],
                Self::Backdrop => &["Backdrop"],
                Self::System => &["System"],
                Self::System2 => &["System2"],
                Self::Battle => &["Battle"],
                Self::Battle2 => &["Battle2"],
                Self::FaceSet => &["FaceSet"],
                Self::Weapon => &["Weapon", "BattleWeapon"],
                Self::Panorama => &["Panorama"],
                Self::Title => &["Title"],
                Self::GameOver => &["GameOver"],
                Self::Picture => &["Picture"],
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetOrigin {
    ProjectLocal,
    RtpRoot(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedAssetPath {
    pub category: AssetCategory,
    pub requested_name: String,
    pub resolved_path: PathBuf,
    pub origin: AssetOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedAssetImage {
    pub category: AssetCategory,
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub palette_rgb: Vec<[u8; 3]>,
    pub indices: Vec<u8>,
    pub origin: AssetOrigin,
    pub source_path: PathBuf,
    pub source_sha256: String,
}

/// Hardware-independent RM2K3 Resource Resolver (project-local precedence over RTP roots).
#[derive(Debug, Clone)]
pub struct ResourceResolver {
    project_dir: PathBuf,
    rtp_roots: Vec<PathBuf>,
}

impl ResourceResolver {
    pub fn new(project_dir: impl AsRef<Path>, rtp_roots: Vec<PathBuf>) -> Self {
        Self {
            project_dir: project_dir.as_ref().to_path_buf(),
            rtp_roots,
        }
    }

    /// Resolves an asset strictly following RM2K3 precedence:
    ///
    /// 1. `<project_dir>/<Category>/<name>.(png|bmp)` (case-insensitive)
    /// 2. Each configured RTP root in order.
    ///
    /// Fails explicitly with diagnostic if missing or unsupported extension (e.g. `.xyz`).
    pub fn resolve(
        &self,
        category: AssetCategory,
        requested_name: &str,
    ) -> Result<ResolvedAssetPath, String> {
        if requested_name.trim().is_empty() {
            return Err(format!(
                "empty asset name requested in category {}",
                category.folder_name()
            ));
        }

        let mut search_roots = Vec::with_capacity(1 + self.rtp_roots.len());
        search_roots.push((AssetOrigin::ProjectLocal, &self.project_dir));
        for (idx, root) in self.rtp_roots.iter().enumerate() {
            search_roots.push((AssetOrigin::RtpRoot(idx), root));
        }

        let target_stem = Path::new(requested_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(requested_name)
            .to_ascii_lowercase();

        for (origin, root) in search_roots {
            for folder in category.candidate_folders() {
                let cat_dir = match find_case_insensitive_subdir(root, folder) {
                    Some(d) => d,
                    None => continue,
                };
                let entries = fs::read_dir(&cat_dir)
                    .map_err(|e| format!("failed to read {}: {e}", cat_dir.display()))?;
                let mut candidates: Vec<(String, PathBuf)> = Vec::new();
                for entry in entries.flatten() {
                    let p = entry.path();
                    if !p.is_file() {
                        continue;
                    }
                    let stem = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if stem == target_stem {
                        let ext = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        candidates.push((ext, p));
                    }
                }
                candidates.sort_by(|a, b| a.0.cmp(&b.0));

                for ext_pref in ["png", "bmp", "xyz"] {
                    if let Some((_, p)) = candidates.iter().find(|(ext, _)| ext == ext_pref) {
                        return Ok(ResolvedAssetPath {
                            category,
                            requested_name: requested_name.to_owned(),
                            resolved_path: p.clone(),
                            origin,
                        });
                    }
                }
                if let Some((ext, p)) = candidates.first() {
                    return Err(format!(
                        "unsupported image format '.{ext}' for {}/{} at {} (expected .png, .bmp or .xyz)",
                        category.folder_name(),
                        requested_name,
                        p.display()
                    ));
                }
            }
        }

        Err(format!(
            "missing RM2K3 asset '{requested_name}' in category {} (checked project dir {} and {} RTP root(s))",
            category.folder_name(),
            self.project_dir.display(),
            self.rtp_roots.len()
        ))
    }

    pub fn load_indexed_image(
        &self,
        category: AssetCategory,
        requested_name: &str,
    ) -> Result<DecodedAssetImage, String> {
        let resolved = self.resolve(category, requested_name)?;
        let ext = resolved
            .resolved_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let raw_bytes = fs::read(&resolved.resolved_path)
            .map_err(|e| format!("failed to read {}: {e}", resolved.resolved_path.display()))?;
        let source_sha256 = format!("{:x}", Sha256::digest(&raw_bytes));
        let (width, height, palette_rgb, indices) = match ext.as_str() {
            "png" => decode_png_indexed(&resolved.resolved_path)?,
            "bmp" => decode_bmp_indexed(&resolved.resolved_path)?,
            "xyz" => decode_xyz_indexed(&raw_bytes, &resolved.resolved_path)?,
            other => {
                return Err(format!(
                    "unsupported image extension '.{other}' at {}",
                    resolved.resolved_path.display()
                ));
            }
        };

        Ok(DecodedAssetImage {
            category,
            name: requested_name.to_owned(),
            width,
            height,
            palette_rgb,
            indices,
            origin: resolved.origin,
            source_path: resolved.resolved_path,
            source_sha256,
        })
    }
}

fn find_case_insensitive_subdir(root: &Path, name: &str) -> Option<PathBuf> {
    let direct = root.join(name);
    if direct.is_dir() {
        return Some(direct);
    }
    let lower = name.to_ascii_lowercase();
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir()
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase() == lower)
        {
            return Some(p);
        }
    }
    None
}

type DecodedRaw = (usize, usize, Vec<[u8; 3]>, Vec<u8>);

const MAX_DECODED_IMAGE_PIXELS: usize = 16 * 1024 * 1024;

fn checked_pixel_count(width: usize, height: usize, path: &Path) -> Result<usize, String> {
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| format!("image dimensions overflow in {}", path.display()))?;
    if width == 0 || height == 0 || pixels > MAX_DECODED_IMAGE_PIXELS {
        return Err(format!(
            "unsupported image dimensions {width}x{height} in {} (maximum {MAX_DECODED_IMAGE_PIXELS} pixels)",
            path.display()
        ));
    }
    Ok(pixels)
}

fn decode_png_indexed(path: &Path) -> Result<DecodedRaw, String> {
    let file =
        fs::File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    let reader = decoder
        .read_info()
        .map_err(|e| format!("invalid PNG {}: {e}", path.display()))?;

    // Check raw info before expand if indexed, or reopen cleanly for indexed palette preservation
    let info_color = reader.info().color_type;
    let width = reader.info().width as usize;
    let height = reader.info().height as usize;
    let pixels = checked_pixel_count(width, height, path)?;

    // Reopen without EXPAND if indexed so we preserve exact RM2K3 palette index 0 transparency
    drop(reader);
    let file2 =
        fs::File::open(path).map_err(|e| format!("failed to reopen {}: {e}", path.display()))?;
    let dec2 = png::Decoder::new(BufReader::new(file2));
    let mut r2 = dec2
        .read_info()
        .map_err(|e| format!("invalid PNG {}: {e}", path.display()))?;

    if r2.info().color_type == png::ColorType::Indexed
        && r2.info().bit_depth == png::BitDepth::Eight
    {
        let plte = r2
            .info()
            .palette
            .as_ref()
            .ok_or_else(|| format!("indexed PNG {} missing PLTE", path.display()))?;
        let mut palette_rgb = Vec::with_capacity(plte.len() / 3);
        for chunk in plte.as_chunks::<3>().0 {
            palette_rgb.push([chunk[0], chunk[1], chunk[2]]);
        }
        let mut buf = vec![0u8; r2.output_buffer_size()];
        let out_info = r2
            .next_frame(&mut buf)
            .map_err(|e| format!("failed decoding PNG {}: {e}", path.display()))?;
        buf.truncate(out_info.buffer_size());
        if buf.len() != pixels {
            return Err(format!(
                "indexed PNG {} decoded {} pixels, expected {pixels}",
                path.display(),
                buf.len()
            ));
        }
        return Ok((width, height, palette_rgb, buf));
    }

    // Fallback for RGB/RGBA PNGs: quantize deterministically preserving transparent pixels at index 0
    drop(r2);
    let file3 =
        fs::File::open(path).map_err(|e| format!("failed to reopen {}: {e}", path.display()))?;
    let mut dec3 = png::Decoder::new(BufReader::new(file3));
    dec3.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut r3 = dec3
        .read_info()
        .map_err(|e| format!("invalid PNG {}: {e}", path.display()))?;
    let mut rgba = vec![0u8; r3.output_buffer_size()];
    let out3 = r3
        .next_frame(&mut rgba)
        .map_err(|e| format!("failed decoding RGBA PNG {}: {e}", path.display()))?;
    rgba.truncate(out3.buffer_size());
    if rgba.len() != pixels * 4 {
        return Err(format!(
            "RGB/RGBA PNG {} decoded {} bytes, expected {}",
            path.display(),
            rgba.len(),
            pixels * 4
        ));
    }

    if info_color == png::ColorType::Grayscale {
        // Handled identically via RGBA expansion
    }
    quantize_rgba_to_indexed(width, height, &rgba)
}

fn quantize_rgba_to_indexed(
    width: usize,
    height: usize,
    rgba: &[u8],
) -> Result<DecodedRaw, String> {
    let pixels = checked_pixel_count(width, height, Path::new("<decoded RGBA image>"))?;
    if rgba.len() != pixels * 4 {
        return Err(format!(
            "RGBA pixel buffer has {} bytes, expected {} for {width}x{height}",
            rgba.len(),
            pixels * 4
        ));
    }
    let mut palette_rgb = vec![[0u8, 0u8, 0u8]]; // index 0 reserved for transparency
    let mut map: BTreeMap<[u8; 3], u8> = BTreeMap::new();
    let mut indices = Vec::with_capacity(width * height);

    for px in rgba.as_chunks::<4>().0 {
        if px[3] < 128 {
            indices.push(0);
            continue;
        }
        // Snap to 3-bit-per-channel stepped levels (0,36,72,108,144,180,216,252) to fit compact palettes
        let rgb = [
            ((px[0] as u16 * 7 + 127) / 255 * 36) as u8,
            ((px[1] as u16 * 7 + 127) / 255 * 36) as u8,
            ((px[2] as u16 * 7 + 127) / 255 * 36) as u8,
        ];
        if let Some(&idx) = map.get(&rgb) {
            indices.push(idx);
        } else if palette_rgb.len() < 256 {
            let idx = palette_rgb.len() as u8;
            palette_rgb.push(rgb);
            map.insert(rgb, idx);
            indices.push(idx);
        } else {
            // Find nearest existing non-zero color
            let mut best_idx = 1u8;
            let mut best_dist = i32::MAX;
            for (i, c) in palette_rgb.iter().enumerate().skip(1) {
                let dr = i32::from(c[0]) - i32::from(rgb[0]);
                let dg = i32::from(c[1]) - i32::from(rgb[1]);
                let db = i32::from(c[2]) - i32::from(rgb[2]);
                let dist = dr * dr + dg * dg + db * db;
                if dist < best_dist {
                    best_dist = dist;
                    best_idx = i as u8;
                }
            }
            indices.push(best_idx);
        }
    }

    Ok((width, height, palette_rgb, indices))
}

/// Decodes an RM2K3 `.xyz` image (`XYZ1` + u16 LE width + u16 LE height + zlib(256*3 RGB + pixels)).
pub fn decode_xyz_indexed(bytes: &[u8], path: &Path) -> Result<DecodedRaw, String> {
    if bytes.len() < 8 || &bytes[0..4] != b"XYZ1" {
        return Err(format!("invalid XYZ1 header in {}", path.display()));
    }
    let width = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let height = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let pixels = checked_pixel_count(width, height, path)?;
    let expected_len = 256 * 3 + pixels;
    let decoder = flate2::read::ZlibDecoder::new(&bytes[8..]);
    let mut decoder = decoder.take((expected_len + 1) as u64);
    let mut decompressed = Vec::new();
    decoder
        .read_to_end(&mut decompressed)
        .map_err(|e| format!("failed zlib decompression for XYZ {}: {e}", path.display()))?;

    if decompressed.len() != expected_len {
        return Err(format!(
            "XYZ {} payload length {} != expected {} (768 + {}x{})",
            path.display(),
            decompressed.len(),
            expected_len,
            width,
            height
        ));
    }
    let mut palette_rgb = Vec::with_capacity(256);
    for i in 0..256 {
        let off = i * 3;
        palette_rgb.push([
            decompressed[off],
            decompressed[off + 1],
            decompressed[off + 2],
        ]);
    }
    let indices = decompressed[768..].to_vec();
    Ok((width, height, palette_rgb, indices))
}

fn decode_bmp_indexed(path: &Path) -> Result<DecodedRaw, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return Err(format!("invalid BMP header in {}", path.display()));
    }
    let data_offset = u32::from_le_bytes(bytes[10..14].try_into().unwrap()) as usize;
    let width = i32::from_le_bytes(bytes[18..22].try_into().unwrap());
    let height_raw = i32::from_le_bytes(bytes[22..26].try_into().unwrap());
    let bpp = u16::from_le_bytes(bytes[28..30].try_into().unwrap());
    let compression = u32::from_le_bytes(bytes[30..34].try_into().unwrap());
    if width <= 0 || height_raw == 0 || compression != 0 {
        return Err(format!("unsupported BMP layout in {}", path.display()));
    }
    let w = width as usize;
    let h = height_raw.unsigned_abs() as usize;
    let pixels = checked_pixel_count(w, h, path)?;
    let top_down = height_raw < 0;

    if bpp == 8 {
        let header_size = u32::from_le_bytes(bytes[14..18].try_into().unwrap()) as usize;
        let pal_start = 14 + header_size;
        let mut palette_rgb = Vec::with_capacity(256);
        for i in 0..256 {
            let off = pal_start + i * 4;
            if off + 4 <= data_offset && off + 4 <= bytes.len() {
                palette_rgb.push([bytes[off + 2], bytes[off + 1], bytes[off]]);
            } else {
                palette_rgb.push([0, 0, 0]);
            }
        }
        let stride = w
            .checked_add(3)
            .ok_or_else(|| format!("BMP row stride overflow in {}", path.display()))?
            & !3;
        let needed = stride
            .checked_mul(h)
            .and_then(|n| data_offset.checked_add(n))
            .ok_or_else(|| format!("BMP pixel range overflow in {}", path.display()))?;
        if needed > bytes.len() {
            return Err(format!("truncated BMP pixel data in {}", path.display()));
        }
        let mut indices = vec![0u8; pixels];
        for row in 0..h {
            let src_y = if top_down { row } else { h - 1 - row };
            let src_off = data_offset + src_y * stride;
            let src_slice = bytes
                .get(src_off..src_off + w)
                .ok_or_else(|| format!("truncated BMP pixel data in {}", path.display()))?;
            indices[row * w..(row + 1) * w].copy_from_slice(src_slice);
        }
        Ok((w, h, palette_rgb, indices))
    } else if bpp == 24 {
        let row_bytes = w
            .checked_mul(3)
            .and_then(|n| n.checked_add(3))
            .ok_or_else(|| format!("BMP row stride overflow in {}", path.display()))?
            & !3;
        let needed = row_bytes
            .checked_mul(h)
            .and_then(|n| data_offset.checked_add(n))
            .ok_or_else(|| format!("BMP pixel range overflow in {}", path.display()))?;
        if needed > bytes.len() {
            return Err(format!(
                "truncated 24-bit BMP pixel data in {}",
                path.display()
            ));
        }
        let mut rgba = Vec::with_capacity(pixels * 4);
        for row in 0..h {
            let src_y = if top_down { row } else { h - 1 - row };
            let src_off = data_offset + src_y * row_bytes;
            for x in 0..w {
                let p = src_off + x * 3;
                let b = *bytes
                    .get(p)
                    .ok_or_else(|| format!("truncated 24-bit BMP in {}", path.display()))?;
                let g = bytes[p + 1];
                let r = bytes[p + 2];
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        quantize_rgba_to_indexed(w, h, &rgba)
    } else {
        Err(format!(
            "unsupported BMP bpp={bpp} in {} (expected 8 or 24)",
            path.display()
        ))
    }
}
