use super::*;
use nethacked_data::ItemKindId;
use nethacked_types::{Buc, Coord};
#[test]
fn packing_registers_mutated_legacy_artifacts_and_restores_stable_identity() {
    let mut world = SimulationWorld::new_with_seed(7);
    let mut item = world
        .ruleset
        .create_item_record_by_id(
            ItemKindId::ART_EXCALIBUR,
            ItemLocation::Floor(Coord::new(3, 4).unwrap()),
            Buc::Blessed,
        )
        .unwrap();
    item.artifact_id = None;
    let id = world.arena.spawn_item(item);
    assert!(!world.arena.artifact_history.contains("ART_EXCALIBUR"));
    world.pack_current_level(&[]);
    assert!(!world.arena.items.contains_key(id));
    assert!(world.arena.artifact_history.contains("ART_EXCALIBUR"));
    assert!(world
        .stored_levels
        .iter()
        .flat_map(|(_, l)| l.items.iter())
        .any(|(_, i)| i.artifact_id.as_deref() == Some("ART_EXCALIBUR")));
    let save = world.to_save_json().unwrap();
    let mut loaded =
        SimulationWorld::from_save_json(&save, world.ruleset.clone(), &world.ruleset_ref).unwrap();
    loaded.unpack_or_generate_level(world.current_branch, world.depth);
    assert!(loaded
        .arena
        .items
        .iter()
        .any(|(_, i)| i.artifact_id.as_deref() == Some("ART_EXCALIBUR")));
}
