//! Explicit Mega Drive battle layout and hardware VDP budget pass (P2).

use crate::optimizer::{SpriteRectSpec, VdpSceneBudget, evaluate_scene_budget};
use crate::project_battle::ProjectBattleData;
use crate::sgdk_emitter::EncodedBattleSprite;
use std::collections::BTreeMap;

pub const MD08_BATTLE_BACKDROP_WIDTH: usize = 320;
pub const MD08_BATTLE_BACKDROP_HEIGHT: usize = 160;
pub const MD08_BATTLE_VIEWPORT_HEIGHT: i32 = 144;
pub const MD08_BATTLE_BACKDROP_MAP_WIDTH: usize = MD08_BATTLE_BACKDROP_WIDTH / 8;
pub const MD08_BATTLE_BACKDROP_MAP_HEIGHT: usize = MD08_BATTLE_BACKDROP_HEIGHT / 8;
pub const MD08_TILE_USER_INDEX: u16 = 16;
pub const MD08_ASSET_DMA_TILES_PER_FRAME: usize = 220;

pub fn rectangles_overlap(left: &SpriteRectSpec, right: &SpriteRectSpec) -> bool {
    left.x < right.x + right.width_px
        && right.x < left.x + left.width_px
        && left.y < right.y + right.height_px
        && right.y < left.y + left.height_px
}

pub fn center_anchors_to_rectangles(anchors: &[SpriteRectSpec]) -> Vec<SpriteRectSpec> {
    anchors
        .iter()
        .map(|anchor| SpriteRectSpec {
            x: anchor.x - anchor.width_px / 2,
            y: anchor.y - anchor.height_px / 2,
            width_px: anchor.width_px,
            height_px: anchor.height_px,
        })
        .collect()
}

pub fn clamp_authored_rectangles(
    authored: &[SpriteRectSpec],
    region_left: i32,
    region_right: i32,
    field_height: i32,
) -> Option<Vec<SpriteRectSpec>> {
    let mut placed = Vec::with_capacity(authored.len());
    for rect in authored {
        if rect.width_px <= 0
            || rect.height_px <= 0
            || rect.width_px > region_right - region_left
            || rect.height_px > field_height
        {
            return None;
        }
        let x = rect.x.clamp(region_left, region_right - rect.width_px);
        let y = rect.y.clamp(0, field_height - rect.height_px);
        let candidate = SpriteRectSpec {
            x,
            y,
            width_px: rect.width_px,
            height_px: rect.height_px,
        };
        if placed
            .iter()
            .any(|other| rectangles_overlap(&candidate, other))
        {
            return None;
        }
        placed.push(candidate);
    }
    Some(placed)
}

pub fn layout_party_rectangles(authored: &[SpriteRectSpec]) -> Result<Vec<SpriteRectSpec>, String> {
    const SCREEN_WIDTH: i32 = 320;
    const FIELD_HEIGHT: i32 = MD08_BATTLE_VIEWPORT_HEIGHT;
    const GAP: i32 = 8;
    let region_left = SCREEN_WIDTH / 2 + 8;
    let region_right = SCREEN_WIDTH - 8;
    let centered = center_anchors_to_rectangles(authored);
    if let Some(placed) =
        clamp_authored_rectangles(&centered, region_left, region_right, FIELD_HEIGHT)
    {
        return Ok(placed);
    }
    if authored.is_empty() || authored.len() > 4 {
        return Err(format!(
            "party formation has {} members; the battle layout supports 1..=4",
            authored.len()
        ));
    }
    let max_width = authored.iter().map(|rect| rect.width_px).max().unwrap_or(0);
    let max_height = authored
        .iter()
        .map(|rect| rect.height_px)
        .max()
        .unwrap_or(0);
    if authored.len() == 4
        && max_width <= (region_right - region_left) / 3
        && max_height * 2 <= FIELD_HEIGHT
    {
        return Ok(authored
            .iter()
            .enumerate()
            .map(|(index, rect)| {
                let column = if index < 3 { index as i32 } else { 0 };
                SpriteRectSpec {
                    x: region_right - rect.width_px - column * max_width,
                    y: if index < 3 {
                        0
                    } else {
                        FIELD_HEIGHT - rect.height_px
                    },
                    width_px: rect.width_px,
                    height_px: rect.height_px,
                }
            })
            .collect());
    }
    let columns = if authored.len() == 2 {
        1
    } else {
        ((region_right - region_left + GAP) / (max_width + GAP)).clamp(1, 2)
    };
    let rows = (authored.len() as i32 + columns - 1) / columns;
    let group_height = rows * max_height + (rows - 1) * GAP;
    if group_height > FIELD_HEIGHT {
        return Err("party formation exceeds the 320x144 battle viewport".to_owned());
    }
    let start_y = (FIELD_HEIGHT - group_height) / 2;
    Ok(authored
        .iter()
        .enumerate()
        .map(|(index, rect)| {
            let column = index as i32 % columns;
            let row = index as i32 / columns;
            SpriteRectSpec {
                x: region_right - rect.width_px - column * (max_width + GAP),
                y: start_y + row * (max_height + GAP),
                width_px: rect.width_px,
                height_px: rect.height_px,
            }
        })
        .collect())
}

pub fn layout_enemy_rectangles(authored: &[SpriteRectSpec]) -> Result<Vec<SpriteRectSpec>, String> {
    const SCREEN_WIDTH: i32 = 320;
    const FIELD_HEIGHT: i32 = MD08_BATTLE_VIEWPORT_HEIGHT;
    const RIGHT_EDGE: i32 = SCREEN_WIDTH / 2 + 8;
    const LEFT_MARGIN: i32 = 8;
    let centered = center_anchors_to_rectangles(authored);
    let mut placed = Vec::with_capacity(centered.len());
    for rect in &centered {
        if rect.width_px <= 0
            || rect.height_px <= 0
            || rect.width_px > RIGHT_EDGE - LEFT_MARGIN
            || rect.height_px > FIELD_HEIGHT
        {
            return Err(format!(
                "enemy surface {}x{} cannot fit the left battle region",
                rect.width_px, rect.height_px
            ));
        }
        /* TroopMember x/y are center anchors. Preserve authored overlaps and order. */
        placed.push(SpriteRectSpec {
            x: rect.x.clamp(LEFT_MARGIN, RIGHT_EDGE - rect.width_px),
            y: rect.y.clamp(0, FIELD_HEIGHT - rect.height_px),
            width_px: rect.width_px,
            height_px: rect.height_px,
        });
    }
    Ok(placed)
}

pub fn project_battle_entity_rectangles(
    battle: &ProjectBattleData,
    enemy_assets: &[EncodedBattleSprite],
    enemy_asset_index_by_name: &BTreeMap<String, usize>,
) -> Result<Vec<SpriteRectSpec>, String> {
    let authored_party = battle
        .actor_assets
        .iter()
        .map(|actor| SpriteRectSpec {
            x: i32::from(actor.battle_x),
            y: i32::from(actor.battle_y),
            width_px: 48,
            height_px: 48,
        })
        .collect::<Vec<_>>();
    let mut entities = layout_party_rectangles(&authored_party)?;

    let troop = battle.document.troops.first().ok_or_else(|| {
        format!(
            "selected troop id={} is missing from battle IR",
            battle.selected_troop_id
        )
    })?;
    if troop.members.len() != battle.enemy_asset_names.len() {
        return Err(format!(
            "selected troop id={} member/asset counts differ ({} vs {})",
            troop.id,
            troop.members.len(),
            battle.enemy_asset_names.len()
        ));
    }
    let authored_enemies = troop
        .members
        .iter()
        .zip(&battle.enemy_asset_names)
        .map(|(member, asset_name)| {
            let name = asset_name.as_ref().ok_or_else(|| {
                format!(
                    "troop id={} member id={} has no real Monster asset",
                    troop.id, member.id
                )
            })?;
            let asset_index = *enemy_asset_index_by_name.get(name).ok_or_else(|| {
                format!("Monster asset '{}' has no encoded sprite dimensions", name)
            })?;
            let asset = enemy_assets
                .get(asset_index)
                .ok_or_else(|| format!("Monster asset '{}' has invalid encoded index", name))?;
            Ok(SpriteRectSpec {
                x: member.x,
                y: member.y,
                width_px: asset.width as i32,
                height_px: asset.height as i32,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    entities.extend(layout_enemy_rectangles(&authored_enemies)?);
    Ok(entities)
}

pub fn evaluate_project_battle_budget(
    entity_rectangles: &[SpriteRectSpec],
    unique_bg_tiles: usize,
    sprite_tiles: usize,
    system_font_tiles: usize,
    per_frame_dma_bytes: usize,
) -> Result<VdpSceneBudget, String> {
    let mut best = None;
    for target in entity_rectangles {
        let mut sprites = entity_rectangles.to_vec();
        let cursor_x = target.x + (target.width_px - 16) / 2;
        let cursor_y = (target.y - 18).max(1);
        for dy in [0, 8] {
            for dx in [0, 8] {
                sprites.push(SpriteRectSpec {
                    x: cursor_x + dx,
                    y: cursor_y + dy,
                    width_px: 8,
                    height_px: 8,
                });
            }
        }
        let candidate = evaluate_scene_budget(
            "battle",
            unique_bg_tiles,
            sprite_tiles,
            system_font_tiles,
            per_frame_dma_bytes,
            &sprites,
        )?;
        let replace = best.as_ref().is_none_or(|current: &VdpSceneBudget| {
            (
                candidate.max_sprites_on_scanline,
                candidate.max_sprite_px_on_scanline,
            ) > (
                current.max_sprites_on_scanline,
                current.max_sprite_px_on_scanline,
            )
        });
        if replace {
            best = Some(candidate);
        }
    }
    best.ok_or_else(|| "battle scene has no renderable entities for VDP budget".to_owned())
}
