use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::{IrDocument, load_ir_from_project};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const PASS_DOWN: u8 = 0x01;
pub const PASS_LEFT: u8 = 0x02;
pub const PASS_RIGHT: u8 = 0x04;
pub const PASS_UP: u8 = 0x08;
pub const PASS_ABOVE: u8 = 0x10;
pub const PASS_WALL: u8 = 0x20;

pub const LOWER_PASSABILITY_COUNT: usize = 162;
pub const UPPER_PASSABILITY_COUNT: usize = 144;

/// Decoded RM2K3 `lower_layer` tile classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LowerTileKind {
    Water {
        water_type: u8,
        deep_mask: u8,
        pattern: u8,
    },
    Animated {
        block: u8,
        frame: u8,
    },
    Autotile {
        block: u8,
        autotile_id: u8,
    },
    Static {
        index: u16,
    },
}

/// Decoded RM2K3 `upper_layer` tile classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpperTile {
    pub raw_id: u32,
    pub index: u16,
}

/// Read-only representation of an RM2K3 `ChipSet` passability table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChipsetSpec {
    pub id: u32,
    pub name: String,
    pub chipset_name: String,
    pub lower_masks: Vec<u8>,
    pub upper_masks: Vec<u8>,
}

impl ChipsetSpec {
    /// Returns `(mask_index, optional_autotile_id)` for a `lower_layer` raw tile ID.
    pub fn lower_passability_index(raw: u32) -> Option<(usize, Option<u8>)> {
        match raw {
            0..=2999 => Some(((raw / 1000) as usize, None)),
            3000..=3149 => Some((((raw - 3000) / 50 + 3) as usize, None)),
            4000..=4599 => Some((
                ((raw - 4000) / 50 + 6) as usize,
                Some(((raw - 4000) % 50) as u8),
            )),
            5000..=5143 => Some(((raw - 5000 + 18) as usize, None)),
            _ => None,
        }
    }

    /// Returns the passability index (`0..144`) for an `upper_layer` raw tile ID.
    pub fn upper_passability_index(raw: u32) -> Option<usize> {
        if (10000..=10143).contains(&raw) {
            Some((raw - 10000) as usize)
        } else {
            None
        }
    }

    /// Returns `true` if `upper_layer` tile has `PASS_ABOVE` (`0x10`) set.
    pub fn upper_is_above_player(&self, upper_raw: u32) -> bool {
        Self::upper_passability_index(upper_raw)
            .and_then(|idx| self.upper_masks.get(idx).copied())
            .is_some_and(|mask| (mask & PASS_ABOVE) != 0)
    }
}

/// Decodes a `lower_layer` raw RM2K3 tile ID (`0..=5143`).
pub fn decode_lower_tile(raw: u32) -> Option<LowerTileKind> {
    match raw {
        0..=2999 => {
            let water_code = raw % 1000;
            Some(LowerTileKind::Water {
                water_type: (raw / 1000) as u8,
                deep_mask: (water_code / 50) as u8,
                pattern: (water_code % 50) as u8,
            })
        }
        3000..=3149 => Some(LowerTileKind::Animated {
            block: ((raw - 3000) / 50) as u8,
            frame: ((raw - 3000) % 50) as u8,
        }),
        4000..=4599 => Some(LowerTileKind::Autotile {
            block: ((raw - 4000) / 50) as u8,
            autotile_id: ((raw - 4000) % 50) as u8,
        }),
        5000..=5143 => Some(LowerTileKind::Static {
            index: (raw - 5000) as u16,
        }),
        _ => None,
    }
}

/// Decodes an `upper_layer` raw RM2K3 tile ID (`10000..=10143`).
pub fn decode_upper_tile(raw: u32) -> Option<UpperTile> {
    if (10000..=10143).contains(&raw) {
        Some(UpperTile {
            raw_id: raw,
            index: (raw - 10000) as u16,
        })
    } else {
        None
    }
}

/// Read-only representation of an RM2K3 map unit (`Map*.lmu` or synthetic fixture).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSource {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub chipset_id: u32,
    pub scroll_type: i32,
    pub lower_layer: Vec<u32>,
    pub upper_layer: Vec<u32>,
}

/// Read-only audit summary of ChipSets and Maps loaded from an RM2K3 project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMapAudit {
    pub ir: IrDocument,
    pub chipsets: BTreeMap<u32, ChipsetSpec>,
    pub maps: BTreeMap<u32, MapSource>,
}

/// Loads IR + ChipSet/Map layers strictly read-only from an RM2K3 project directory.
pub fn audit_project_maps_readonly(project_dir: &Path) -> Result<ProjectMapAudit, String> {
    let ir_bundle = load_ir_from_project(project_dir).map_err(|e| format!("{e:?}"))?;
    let ldb_path = project_dir.join("RPG_RT.ldb");
    let ldb_bytes =
        fs::read(&ldb_path).map_err(|e| format!("failed to read {}: {e}", ldb_path.display()))?;
    let chipsets = parse_ldb_chipsets(&ldb_bytes)?;

    let mut maps = BTreeMap::new();
    for ir_map in &ir_bundle.document.maps {
        if ir_map.id == 0 {
            continue;
        }
        let lmu_name = format!("Map{:04}.lmu", ir_map.id);
        let lmu_path = project_dir.join(&lmu_name);
        if !lmu_path.exists() {
            continue;
        }
        let lmu_bytes = fs::read(&lmu_path)
            .map_err(|e| format!("failed to read {}: {e}", lmu_path.display()))?;
        let parsed = parse_lmu_map(&lmu_bytes, ir_map.id, &ir_map.name)?;
        maps.insert(ir_map.id, parsed);
    }

    Ok(ProjectMapAudit {
        ir: ir_bundle.document,
        chipsets,
        maps,
    })
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u32, String> {
    let mut val = 0u32;
    loop {
        let b = *buf
            .get(*pos)
            .ok_or_else(|| "unexpected EOF reading LCF varint".to_owned())?;
        *pos += 1;
        val = (val << 7) | u32::from(b & 0x7f);
        if (b & 0x80) == 0 {
            return Ok(val);
        }
    }
}

fn read_chunks<'a>(buf: &'a [u8], pos: &mut usize) -> Result<Vec<(u32, &'a [u8])>, String> {
    let mut chunks = Vec::new();
    while *pos < buf.len() {
        let tag = read_varint(buf, pos)?;
        if tag == 0 {
            break;
        }
        let len = read_varint(buf, pos)? as usize;
        let end = pos
            .checked_add(len)
            .ok_or_else(|| "LCF chunk length overflow".to_owned())?;
        let slice = buf
            .get(*pos..end)
            .ok_or_else(|| format!("LCF chunk {tag:#x} exceeds buffer"))?;
        *pos = end;
        chunks.push((tag, slice));
    }
    Ok(chunks)
}

fn skip_lcf_header(buf: &[u8]) -> Result<usize, String> {
    let mut pos = 0usize;
    let len = read_varint(buf, &mut pos)? as usize;
    let end = pos + len;
    if end > buf.len() {
        return Err("LCF header exceeds buffer".to_owned());
    }
    Ok(end)
}

fn decode_u32_scalar(bytes: &[u8]) -> Result<u32, String> {
    let mut pos = 0usize;
    read_varint(bytes, &mut pos)
}

fn decode_u16_le_vec(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[lo, hi]| u32::from(u16::from_le_bytes([lo, hi])))
        .collect()
}

/// Parses `ChipSet` records (`0x14` in `RPG_RT.ldb`) in read-only mode.
pub fn parse_ldb_chipsets(ldb_bytes: &[u8]) -> Result<BTreeMap<u32, ChipsetSpec>, String> {
    let mut pos = skip_lcf_header(ldb_bytes)?;
    let root_chunks = read_chunks(ldb_bytes, &mut pos)?;
    let mut chipsets = BTreeMap::new();

    for (tag, payload) in root_chunks {
        if tag != 0x14 {
            continue;
        }
        let mut cpos = 0usize;
        let count = read_varint(payload, &mut cpos)?;
        for _ in 0..count {
            let id = read_varint(payload, &mut cpos)?;
            let fields = read_chunks(payload, &mut cpos)?;
            // These match liblcf's defaults when optional passability chunks are absent.
            let mut upper_masks = vec![0x0f; UPPER_PASSABILITY_COUNT];
            upper_masks[0] = PASS_ABOVE | PASS_DOWN | PASS_LEFT | PASS_RIGHT | PASS_UP;
            let mut spec = ChipsetSpec {
                id,
                name: String::new(),
                chipset_name: String::new(),
                lower_masks: vec![0x0f; LOWER_PASSABILITY_COUNT],
                upper_masks,
            };
            for (ftag, fval) in fields {
                match ftag {
                    0x01 => spec.name = String::from_utf8_lossy(fval).into_owned(),
                    0x02 => spec.chipset_name = String::from_utf8_lossy(fval).into_owned(),
                    0x04 => spec.lower_masks = fval.to_vec(),
                    0x05 => spec.upper_masks = fval.to_vec(),
                    _ => {}
                }
            }
            chipsets.insert(id, spec);
        }
    }

    Ok(chipsets)
}

/// Parses `Map*.lmu` dimensions, chipset_id, `lower_layer`, and `upper_layer` in read-only mode.
pub fn parse_lmu_map(lmu_bytes: &[u8], map_id: u32, map_name: &str) -> Result<MapSource, String> {
    let mut pos = skip_lcf_header(lmu_bytes)?;
    let chunks = read_chunks(lmu_bytes, &mut pos)?;
    let mut width = 20u32;
    let mut height = 15u32;
    let mut chipset_id = 1u32;
    let mut scroll_type = 0i32;
    let mut lower_layer = Vec::new();
    let mut upper_layer = Vec::new();

    for (tag, payload) in chunks {
        match tag {
            0x01 => chipset_id = decode_u32_scalar(payload)?,
            0x02 => width = decode_u32_scalar(payload)?,
            0x03 => height = decode_u32_scalar(payload)?,
            0x0b => scroll_type = decode_u32_scalar(payload)? as i32,
            0x47 => lower_layer = decode_u16_le_vec(payload),
            0x48 => upper_layer = decode_u16_le_vec(payload),
            _ => {}
        }
    }

    let expected = (width as usize) * (height as usize);
    if lower_layer.len() != expected {
        return Err(format!(
            "Map {map_id} lower_layer length {} != width*height ({expected})",
            lower_layer.len()
        ));
    }
    if upper_layer.len() != expected {
        return Err(format!(
            "Map {map_id} upper_layer length {} != width*height ({expected})",
            upper_layer.len()
        ));
    }

    Ok(MapSource {
        id: map_id,
        name: map_name.to_owned(),
        width,
        height,
        chipset_id,
        scroll_type,
        lower_layer,
        upper_layer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_varint(mut value: usize) -> Vec<u8> {
        let mut bytes = vec![(value & 0x7f) as u8];
        value >>= 7;
        while value != 0 {
            bytes.push(0x80 | (value & 0x7f) as u8);
            value >>= 7;
        }
        bytes.reverse();
        bytes
    }

    fn chunk(tag: u32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = encode_varint(tag as usize);
        bytes.extend(encode_varint(payload.len()));
        bytes.extend(payload);
        bytes
    }

    #[test]
    fn parses_real_ldb_chipset_chunk_and_ignores_empty_1b_chunk() {
        let mut record = encode_varint(1);
        record.extend(chunk(0x01, b"Dungeon"));
        record.extend(chunk(0x02, b"Dungeon"));
        let lower: Vec<u8> = (0..LOWER_PASSABILITY_COUNT)
            .map(|i| (i % 0x40) as u8)
            .collect();
        let upper: Vec<u8> = (0..UPPER_PASSABILITY_COUNT)
            .map(|i| (i % 0x20) as u8)
            .collect();
        record.extend(chunk(0x04, &lower));
        record.extend(chunk(0x05, &upper));
        record.push(0); // end of chipset record fields

        let mut chipset_table = encode_varint(1);
        chipset_table.extend(record);
        let mut ldb = encode_varint(11);
        ldb.extend(b"LcfDataBase");
        ldb.extend(chunk(0x14, &chipset_table));
        ldb.extend([0x1b, 0]); // Empty non-ChipSet root chunk in real LDB files.

        let chipsets = parse_ldb_chipsets(&ldb).expect("ChipSet chunk should parse");
        let parsed = chipsets.get(&1).expect("ChipSet 1");
        assert_eq!(parsed.name, "Dungeon");
        assert_eq!(parsed.chipset_name, "Dungeon");
        assert_eq!(parsed.lower_masks, lower);
        assert_eq!(parsed.upper_masks, upper);
    }

    #[test]
    fn absent_chipset_masks_use_liblcf_defaults() {
        let mut record = encode_varint(1);
        record.extend(chunk(0x01, b"Default"));
        record.push(0);
        let mut chipset_table = encode_varint(1);
        chipset_table.extend(record);
        let mut ldb = encode_varint(11);
        ldb.extend(b"LcfDataBase");
        ldb.extend(chunk(0x14, &chipset_table));

        let chipsets = parse_ldb_chipsets(&ldb).expect("ChipSet chunk should parse");
        let parsed = chipsets.get(&1).expect("ChipSet 1");
        assert_eq!(parsed.lower_masks, vec![0x0f; LOWER_PASSABILITY_COUNT]);
        assert_eq!(parsed.upper_masks[0], 0x1f);
        assert!(parsed.upper_masks[1..].iter().all(|&mask| mask == 0x0f));
    }
}
