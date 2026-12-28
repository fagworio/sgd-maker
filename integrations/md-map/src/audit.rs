use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::{IrDocument, IrMapKind, load_ir_from_project};
use std::collections::BTreeMap;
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

/// Loads IR + ChipSet/Map layers strictly read-only via `md-ir` (canonical parser in `project-core`).
pub fn audit_project_maps_readonly(project_dir: &Path) -> Result<ProjectMapAudit, String> {
    let ir_bundle = load_ir_from_project(project_dir).map_err(|e| format!("{e:?}"))?;

    let mut chipsets = BTreeMap::new();
    for ir_chipset in &ir_bundle.document.chipsets {
        chipsets.insert(
            ir_chipset.id,
            ChipsetSpec {
                id: ir_chipset.id,
                name: ir_chipset.name.clone(),
                chipset_name: ir_chipset.chipset_name.clone(),
                lower_masks: ir_chipset.lower_masks.clone(),
                upper_masks: ir_chipset.upper_masks.clone(),
            },
        );
    }

    let mut maps = BTreeMap::new();
    for ir_map in &ir_bundle.document.maps {
        if ir_map.id == 0 || ir_map.kind != IrMapKind::Map {
            continue;
        }
        if ir_map.lower_layer.is_empty() && ir_map.upper_layer.is_empty() {
            continue;
        }
        let width = ir_map
            .width
            .ok_or_else(|| format!("Map {} is missing width in IR", ir_map.id))?;
        let height = ir_map
            .height
            .ok_or_else(|| format!("Map {} is missing height in IR", ir_map.id))?;
        let expected = (width as usize) * (height as usize);
        if ir_map.lower_layer.len() != expected {
            return Err(format!(
                "Map {} lower_layer length {} != width*height ({expected})",
                ir_map.id,
                ir_map.lower_layer.len()
            ));
        }
        if ir_map.upper_layer.len() != expected {
            return Err(format!(
                "Map {} upper_layer length {} != width*height ({expected})",
                ir_map.id,
                ir_map.upper_layer.len()
            ));
        }
        maps.insert(
            ir_map.id,
            MapSource {
                id: ir_map.id,
                name: ir_map.name.clone(),
                width,
                height,
                chipset_id: ir_map.chipset_id.unwrap_or(1),
                scroll_type: ir_map.scroll_type.unwrap_or(0),
                lower_layer: ir_map.lower_layer.clone(),
                upper_layer: ir_map.upper_layer.clone(),
            },
        );
    }

    Ok(ProjectMapAudit {
        ir: ir_bundle.document,
        chipsets,
        maps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn audit_consumes_canonical_ir_chipsets_and_map_layers_without_direct_lcf_parsing() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ci/minimal-lcf")
            .canonicalize()
            .expect("minimal-lcf");
        let audit = audit_project_maps_readonly(&fixture).expect("readonly audit");
        let map1 = audit.maps.get(&1).expect("Map0001 from IR");
        assert_eq!(map1.width, 20);
        assert_eq!(map1.height, 15);
        assert_eq!(map1.lower_layer.len(), 300);
        assert_eq!(map1.upper_layer.len(), 300);

        if let Ok(home) = std::env::var("HOME") {
            let qa_fixture =
                PathBuf::from(home).join(".local/share/sgd-maker/qa-fixtures/SGD Maker QA Fixture");
            if qa_fixture.is_dir() {
                let qa_audit = audit_project_maps_readonly(&qa_fixture).expect("QA readonly audit");
                assert!(!qa_audit.chipsets.is_empty());
                assert!(qa_audit.maps.contains_key(&2));
                assert!(qa_audit.maps.contains_key(&3));
            }
        }
    }
}
