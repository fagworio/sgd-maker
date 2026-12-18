use crate::audit::{
    ChipsetSpec, MapSource, PASS_ABOVE, PASS_DOWN, PASS_LEFT, PASS_RIGHT, PASS_UP, PASS_WALL,
};
use serde::{Deserialize, Serialize};

/// Per-tile directional collision mask derived strictly from the RM2K3 ChipSet.
/// Bit layout matches RM2K3 lower/upper directional bits:
/// - `0x01`: Down allowed
/// - `0x02`: Left allowed
/// - `0x04`: Right allowed
/// - `0x08`: Up allowed
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollisionMatrix {
    pub map_id: u32,
    pub width: u32,
    pub height: u32,
    /// `width * height` entries; bits `0x01 | 0x02 | 0x04 | 0x08` mean directional passability.
    pub cell_masks: Vec<u8>,
}

impl CollisionMatrix {
    /// Returns `true` if entering/leaving cell `(x, y)` in `dir_bit` (`PASS_DOWN`..`PASS_UP`) is allowed.
    pub fn allows_direction(&self, x: u32, y: u32, dir_bit: u8) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        (self.cell_masks[idx] & dir_bit) != 0
    }
}

/// Computes the collision matrix exclusively from `ChipsetSpec` passability masks
/// (`passable_data_lower` and `passable_data_upper`), never from tile pixel appearance.
pub fn build_collision_matrix(
    map: &MapSource,
    chipset: &ChipsetSpec,
) -> Result<CollisionMatrix, String> {
    let expected = (map.width as usize) * (map.height as usize);
    if map.lower_layer.len() != expected || map.upper_layer.len() != expected {
        return Err(format!(
            "map {} layer size mismatch for {}x{}",
            map.id, map.width, map.height
        ));
    }

    let mut cell_masks = Vec::with_capacity(expected);
    for i in 0..expected {
        let x = (i as u32) % map.width;
        let y = (i as u32) / map.width;
        let lower_raw = map.lower_layer[i];
        let upper_raw = map.upper_layer[i];
        let upper_idx = ChipsetSpec::upper_passability_index(upper_raw).ok_or_else(|| {
            format!(
                "unsupported tile in map_id={} layer=upper ({x},{y}) tile_id={upper_raw}",
                map.id
            )
        })?;
        let upper_mask = *chipset.upper_masks.get(upper_idx).ok_or_else(|| {
            format!(
                "upper passability index {upper_idx} out of range in map_id={} layer=upper ({x},{y}) tile_id={upper_raw}",
                map.id
            )
        })?;

        let (lower_idx, autotile_id) =
            ChipsetSpec::lower_passability_index(lower_raw).ok_or_else(|| {
                format!(
                    "unsupported tile in map_id={} layer=lower ({x},{y}) tile_id={lower_raw}",
                    map.id
                )
            })?;
        let lower_mask = *chipset.lower_masks.get(lower_idx).ok_or_else(|| {
            format!(
                "lower passability index {lower_idx} out of range in map_id={} layer=lower ({x},{y}) tile_id={lower_raw}",
                map.id
            )
        })?;

        let mut allowed = 0u8;
        for dir_bit in [PASS_DOWN, PASS_LEFT, PASS_RIGHT, PASS_UP] {
            if (upper_mask & dir_bit) == 0 {
                continue;
            }
            if (upper_mask & PASS_ABOVE) == 0 {
                allowed |= dir_bit;
                continue;
            }
            let wall_opening = (lower_mask & PASS_WALL) != 0
                && autotile_id.is_some_and(|id| {
                    (20..=23).contains(&id)
                        || (33..=37).contains(&id)
                        || matches!(id, 42 | 43 | 45 | 46)
                });
            if wall_opening || (lower_mask & dir_bit) != 0 {
                allowed |= dir_bit;
            }
        }
        cell_masks.push(allowed);
    }

    Ok(CollisionMatrix {
        map_id: map.id,
        width: map.width,
        height: map.height,
        cell_masks,
    })
}
