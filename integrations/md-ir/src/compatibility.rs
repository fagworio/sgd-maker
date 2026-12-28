use crate::model::{IrDiagnostic, IrDiagnosticSeverity, IrDocument, IrEventCommand, IrMapKind};

/// Evaluates non-blocking target-compatibility diagnostics for downstream Mega Drive
/// compilation passes (MD02+) without mutating or coupling the neutral IR document.
pub fn evaluate_compatibility(doc: &IrDocument) -> Vec<IrDiagnostic> {
    let mut diagnostics = Vec::new();

    let playable_maps = doc.maps.iter().filter(|m| m.kind == IrMapKind::Map).count();
    if playable_maps == 0 {
        diagnostics.push(IrDiagnostic {
            code: "compat_no_playable_maps".to_string(),
            severity: IrDiagnosticSeverity::Warning,
            scope: "maps".to_string(),
            target_id: None,
            message: "No playable Map nodes found in IR; downstream MD02+ compilation will have no starting map.".to_string(),
        });
    }

    for map in &doc.maps {
        if map.kind == IrMapKind::Map
            && let (Some(w), Some(h)) = (map.width, map.height)
            && (w > 128 || h > 128)
        {
            diagnostics.push(IrDiagnostic {
                code: "compat_large_map_dimensions".to_string(),
                severity: IrDiagnosticSeverity::Warning,
                scope: "map".to_string(),
                target_id: Some(map.id),
                message: format!(
                    "Map {} ({}x{}) exceeds 128x128 tiles and may require chunked streaming in MD02+.",
                    map.id, w, h
                ),
            });
        }
        for ev in &map.events {
            for page in &ev.pages {
                for (cmd_idx, cmd) in page.commands.iter().enumerate() {
                    if let IrEventCommand::Unsupported { opcode, .. } = cmd {
                        diagnostics.push(IrDiagnostic {
                            code: "compat_unsupported_event_opcode".to_string(),
                            severity: IrDiagnosticSeverity::Warning,
                            scope: "event_command".to_string(),
                            target_id: Some(ev.id),
                            message: format!(
                                "Unsupported RM2K3 event opcode {opcode} in map_id={} event_id={} ({},{}) page_id={} command_index={cmd_idx}",
                                map.id, ev.id, ev.x, ev.y, page.id
                            ),
                        });
                    }
                }
            }
        }
    }

    if doc.actors.len() > 8 {
        diagnostics.push(IrDiagnostic {
            code: "compat_actor_roster_large".to_string(),
            severity: IrDiagnosticSeverity::Info,
            scope: "actors".to_string(),
            target_id: None,
            message: format!(
                "Project defines {} actors; MD02+ static party tables may paginate beyond 8 actors.",
                doc.actors.len()
            ),
        });
    }

    for item in &doc.items {
        if item.name.len() > 16 {
            diagnostics.push(IrDiagnostic {
                code: "compat_item_name_length".to_string(),
                severity: IrDiagnosticSeverity::Info,
                scope: "item".to_string(),
                target_id: Some(item.id),
                message: format!(
                    "Item {} name ({} bytes) exceeds 16-column HUD width and may wrap/truncate in MD02+.",
                    item.id,
                    item.name.len()
                ),
            });
        }
    }

    for class in &doc.classes {
        if class.two_weapon {
            diagnostics.push(IrDiagnostic {
                code: "compat_class_two_weapon_unsupported".to_string(),
                severity: IrDiagnosticSeverity::Warning,
                scope: "class".to_string(),
                target_id: Some(class.id),
                message: format!(
                    "Class {} enables two_weapon which is outside the MD05 single-weapon battle profile.",
                    class.id
                ),
            });
        }
    }

    for troop in &doc.troops {
        if troop.member_count > 4 {
            diagnostics.push(IrDiagnostic {
                code: "compat_troop_size_limit".to_string(),
                severity: IrDiagnosticSeverity::Warning,
                scope: "troop".to_string(),
                target_id: Some(troop.id),
                message: format!(
                    "Troop {} has {} members (> 4 max simultaneous enemies in MD05 profile).",
                    troop.id, troop.member_count
                ),
            });
        }
    }

    if !doc.chipsets.is_empty() {
        for map in &doc.maps {
            if let Some(cid) = map.chipset_id
                && !doc.chipsets.iter().any(|c| c.id == cid)
            {
                diagnostics.push(IrDiagnostic {
                    code: "compat_unresolved_chipset_ref".to_string(),
                    severity: IrDiagnosticSeverity::Warning,
                    scope: "map".to_string(),
                    target_id: Some(map.id),
                    message: format!(
                        "Map {} references chipset_id={} which is missing from IR chipsets.",
                        map.id, cid
                    ),
                });
            }
        }
    }

    if !doc.common_events.is_empty() {
        for map in &doc.maps {
            for ev in &map.events {
                for page in &ev.pages {
                    for cmd in &page.commands {
                        if let IrEventCommand::CallCommonEvent { common_event_id } = cmd
                            && !doc.common_events.iter().any(|ce| ce.id == *common_event_id)
                        {
                            diagnostics.push(IrDiagnostic {
                                code: "compat_unresolved_common_event_ref".to_string(),
                                severity: IrDiagnosticSeverity::Warning,
                                scope: "event_command".to_string(),
                                target_id: Some(ev.id),
                                message: format!(
                                    "Map {} event {} calls common_event_id={} missing from IR common_events.",
                                    map.id, ev.id, common_event_id
                                ),
                            });
                        }
                    }
                }
            }
        }
    }

    for terrain in &doc.terrains {
        if terrain.damage != 0 || terrain.bush_depth > 0 {
            diagnostics.push(IrDiagnostic {
                code: "compat_terrain_damage_or_bush".to_string(),
                severity: IrDiagnosticSeverity::Info,
                scope: "terrain".to_string(),
                target_id: Some(terrain.id),
                message: format!(
                    "Terrain {} ('{}') uses damage={} / bush_depth={} not yet emulated in MD runtime.",
                    terrain.id, terrain.name, terrain.damage, terrain.bush_depth
                ),
            });
        }
    }

    for vehicle in &doc.vehicles {
        if vehicle.start_map_id > 0 {
            diagnostics.push(IrDiagnostic {
                code: "compat_vehicle_configured".to_string(),
                severity: IrDiagnosticSeverity::Info,
                scope: "vehicle".to_string(),
                target_id: Some(vehicle.start_map_id),
                message: format!(
                    "Vehicle {:?} ('{}') starts on map_id={} ({},{}); vehicle navigation is not yet emulated in MD runtime.",
                    vehicle.kind, vehicle.character_name, vehicle.start_map_id, vehicle.start_x, vehicle.start_y
                ),
            });
        }
    }

    for unknown in &doc.unknown_chunks {
        diagnostics.push(IrDiagnostic {
            code: "compat_unknown_lcf_chunk".to_string(),
            severity: IrDiagnosticSeverity::Warning,
            scope: unknown.scope.clone(),
            target_id: unknown.record_id,
            message: format!(
                "Unknown LCF chunk {:#x} in {} (scope={}, record_id={:?}).",
                unknown.chunk_tag, unknown.source_file, unknown.scope, unknown.record_id
            ),
        });
    }

    diagnostics
}
