use super::super::codec::{LosslessEditError, error};
use super::animation::{ScalarPathErrors, replace_i32_scalar_path};

/// Replaces the battler-animation profile assigned to one existing actor.
/// This edits `Actor.battler_animation`; it does not alter the actor's map
/// character graphic or any pose record in the shared battler animation.
pub fn replace_actor_battler_animation(
    input: &[u8],
    actor_id: u32,
    expected_battler_animation_id: u32,
    replacement_battler_animation_id: u32,
) -> Result<Vec<u8>, LosslessEditError> {
    if !(1..=5000).contains(&actor_id)
        || !(1..=5000).contains(&expected_battler_animation_id)
        || !(1..=5000).contains(&replacement_battler_animation_id)
    {
        return Err(error(
            "actor_battler_animation_id_invalid",
            "Actor and battler-animation IDs must be within 1..=5000.",
        ));
    }
    let target_path = format!("Database.actors[id={actor_id}].Actor.battler_animation");
    replace_i32_scalar_path(
        input,
        &target_path,
        expected_battler_animation_id as i32,
        replacement_battler_animation_id as i32,
        ScalarPathErrors {
            malformed_code: "actor_battler_animation_malformed",
            mismatch_code: "actor_battler_animation_expected_value_mismatch",
            mismatch_message: "The actor battler-animation reference no longer matches the expected value.",
            malformed_message: "The actor battler-animation reference is malformed.",
        },
    )
}

/// Exact RPG Maker 2003 battler animation speed enum values from liblcf.
/// Smaller values advance frames faster: fast=8, medium=14, slow=20.
pub const BATTLER_ANIMATION_SPEEDS: [i32; 3] = [8, 14, 20];

/// Replaces one existing battler animation speed with an expected-value guard.
/// Only the selected field and enclosing LDB chunks are rebuilt in memory.
pub fn replace_battler_animation_speed(
    input: &[u8],
    battler_animation_id: u32,
    expected_speed: i32,
    replacement_speed: i32,
) -> Result<Vec<u8>, LosslessEditError> {
    if battler_animation_id == 0 {
        return Err(error(
            "battler_animation_id_invalid",
            "Battler animation ID must be positive.",
        ));
    }
    if !BATTLER_ANIMATION_SPEEDS.contains(&expected_speed)
        || !BATTLER_ANIMATION_SPEEDS.contains(&replacement_speed)
    {
        return Err(error(
            "battler_animation_speed_invalid",
            "Battler animation speed must be one of 8 (fast), 14 (medium), or 20 (slow).",
        ));
    }
    let target_path =
        format!("Database.battleranimations[id={battler_animation_id}].BattlerAnimation.speed");
    replace_i32_scalar_path(
        input,
        &target_path,
        expected_speed,
        replacement_speed,
        ScalarPathErrors {
            malformed_code: "battler_animation_speed_malformed",
            mismatch_code: "battler_animation_speed_expected_value_mismatch",
            mismatch_message: "The battler animation speed no longer matches the expected value.",
            malformed_message: "The battler animation speed field is malformed.",
        },
    )
}
