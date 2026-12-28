use sgd_maker_md_ir::IrMap;

/// Finds the typed source-map record corresponding to the map selected by the compiler.
pub fn find_project_ir_map(maps: &[IrMap], map_id: u32) -> Result<&IrMap, String> {
    maps.iter()
        .find(|map| map.id == map_id)
        .ok_or_else(|| format!("project IR has no map id={map_id}"))
}

/// Selects source-map events for strict real-asset builds; the synthetic map is demo-only.
pub fn select_event_map_for_asset_mode<'a>(
    project_map: &'a IrMap,
    demo_map: &'a IrMap,
    require_real_assets: bool,
) -> &'a IrMap {
    if require_real_assets {
        project_map
    } else {
        demo_map
    }
}

#[cfg(test)]
mod tests {
    use super::{find_project_ir_map, select_event_map_for_asset_mode};
    use sgd_maker_md_ir::{IrMap, IrMapKind};

    fn map(id: u32, name: &str) -> IrMap {
        IrMap {
            id,
            name: name.to_owned(),
            parent_id: None,
            kind: IrMapKind::Map,
            width: Some(20),
            height: Some(15),
            chipset_id: None,
            scroll_type: None,
            lower_layer: Vec::new(),
            upper_layer: Vec::new(),
            events: Vec::new(),
        }
    }

    #[test]
    fn finds_the_selected_project_ir_map_by_id_not_vector_position() {
        let maps = vec![map(3, "World Map"), map(2, "Brian's House")];

        let selected = find_project_ir_map(&maps, 2).expect("selected project map");

        assert_eq!(selected.id, 2);
        assert_eq!(selected.name, "Brian's House");
    }

    #[test]
    fn rejects_missing_project_ir_map_id() {
        let maps = vec![map(3, "World Map")];

        assert!(
            find_project_ir_map(&maps, 2)
                .expect_err("missing selected map")
                .contains("project IR has no map id=2")
        );
    }

    #[test]
    fn real_asset_mode_uses_the_selected_project_map_not_the_demo_map() {
        let project = map(2, "Brian's House");
        let demo = map(1, "Village");

        let selected = select_event_map_for_asset_mode(&project, &demo, true);

        assert_eq!(selected.id, 2);
        assert_eq!(selected.name, "Brian's House");
    }

    #[test]
    fn demo_mode_retains_the_synthetic_demo_map() {
        let project = map(2, "Brian's House");
        let demo = map(1, "Village");

        let selected = select_event_map_for_asset_mode(&project, &demo, false);

        assert_eq!(selected.id, 1);
        assert_eq!(selected.name, "Village");
    }
}
