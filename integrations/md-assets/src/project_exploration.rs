use sgd_maker_md_ir::IrActor;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectExplorationCharacter {
    pub actor_id: u32,
    pub charset_name: String,
    pub character_index: u8,
}

/// Resolves the RPG Maker map sprite metadata for the already-selected party actor.
/// Strict asset builds fail closed instead of substituting `Actor1` or character slot zero.
pub fn resolve_project_exploration_character(
    actors: &[IrActor],
    actor_id: u32,
) -> Result<ProjectExplorationCharacter, String> {
    let actor = actors
        .iter()
        .find(|actor| actor.id == actor_id)
        .ok_or_else(|| format!("party actor id={actor_id} is not present in Project Core IR"))?;
    let charset_name = actor
        .character
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .filter(|name| {
            !name.contains('/') && !name.contains('\\') && !name.chars().any(char::is_control)
        })
        .ok_or_else(|| format!("party actor id={actor_id} has no valid character charset name"))?;
    let raw_index = actor
        .character_index
        .ok_or_else(|| format!("party actor id={actor_id} has no character index"))?;
    let character_index = u8::try_from(raw_index)
        .ok()
        .filter(|index| *index < 8)
        .ok_or_else(|| {
            format!(
                "party actor id={actor_id} character index {raw_index} is outside RM2K3 CharSet range 0..8"
            )
        })?;

    Ok(ProjectExplorationCharacter {
        actor_id,
        charset_name: charset_name.to_owned(),
        character_index,
    })
}

#[cfg(test)]
mod tests {
    use super::resolve_project_exploration_character;
    use sgd_maker_md_ir::IrActor;

    fn actor(id: u32, character: Option<&str>, character_index: Option<i32>) -> IrActor {
        IrActor {
            id,
            name: format!("Actor {id}"),
            title: None,
            class_id: None,
            initial_level: None,
            final_level: None,
            character: character.map(str::to_owned),
            character_index,
            face: None,
            face_index: None,
            battle_x: None,
            battle_y: None,
            battler_animation_id: None,
            initial_equipment: None,
            learned_skills: Vec::new(),
                ..Default::default()
        }
    }

    #[test]
    fn resolves_requested_party_actor_graphic_without_using_a_fixed_charset_index() {
        let actors = vec![
            actor(2, Some("Actor2"), Some(6)),
            actor(1, Some("Actor1"), Some(0)),
        ];

        let graphic =
            resolve_project_exploration_character(&actors, 2).expect("party actor map graphic");

        assert_eq!(graphic.actor_id, 2);
        assert_eq!(graphic.charset_name, "Actor2");
        assert_eq!(graphic.character_index, 6);
    }

    #[test]
    fn rejects_missing_actor_graphics_and_out_of_range_charset_indices() {
        let missing_name = vec![actor(1, None, Some(0))];
        assert!(
            resolve_project_exploration_character(&missing_name, 1)
                .expect_err("missing charset name")
                .contains("no valid character charset name")
        );

        let path_like_name = vec![actor(1, Some("../Actor1"), Some(0))];
        assert!(
            resolve_project_exploration_character(&path_like_name, 1)
                .expect_err("charset name cannot contain path components")
                .contains("no valid character charset name")
        );

        let missing_index = vec![actor(1, Some("Actor1"), None)];
        assert!(
            resolve_project_exploration_character(&missing_index, 1)
                .expect_err("missing charset index")
                .contains("no character index")
        );

        let invalid_index = vec![actor(1, Some("Actor1"), Some(8))];
        assert!(
            resolve_project_exploration_character(&invalid_index, 1)
                .expect_err("index outside the eight RM2K3 slots")
                .contains("outside RM2K3 CharSet range 0..8")
        );
    }

    #[test]
    fn rejects_actor_ids_missing_from_the_project_ir() {
        let actors = vec![actor(1, Some("Actor1"), Some(0))];

        assert!(
            resolve_project_exploration_character(&actors, 2)
                .expect_err("missing actor")
                .contains("actor id=2 is not present")
        );
    }
}
