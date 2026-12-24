//! M6c X1: what the endgame keeps is saved with the game, and what C does not save is not.

use nethacked_data::Ruleset;
use nethacked_dungeon::Bubble;
use nethacked_sim::{RulesetRef, SimulationWorld};
use nethacked_types::{BranchId, Coord, Tile};

/// A new game taken to the Plane of Water, with bubbles as `movebubbles` will keep them.
fn on_the_plane_of_water() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(5);
    let water = w.dungeon.topology.water_level;
    let branch = BranchId::ElementalPlanes;
    w.unpack_or_generate_level(branch, water.dlevel as usize);
    (w.current_branch, w.depth) = (branch, water.dlevel as usize);
    w.level.bubbles = vec![
        Bubble {
            x: 10,
            y: 4,
            dx: 1,
            dy: -1,
            bm: vec![2, 1, 0x3],
        },
        Bubble {
            x: 30,
            y: 9,
            dx: 0,
            dy: 1,
            bm: vec![3, 2, 0x7, 0x7],
        },
    ];
    w.water.up = true;
    w.water.wportal = Some(Coord::new_unchecked(12, 7));
    w.water.hero_bubble = Some(1);
    w.water.clog_msgmv = 300;
    w.carry.jingle = "CEG".into();
    w.conducts.pets = 2;
    let ev = &mut w.plight.uevent;
    (ev.invoked, ev.uheard_tune, ev.uopened_dbridge) = (true, 2, true);
    (ev.uvibrated, ev.ascended) = (true, true);
    w
}

// C: mkmaze.c save_waterlevel, restore_waterlevel
#[test]
fn a_game_saved_in_the_middle_of_the_plane_of_water_loads_to_the_same_world() {
    let w = on_the_plane_of_water();
    assert!(w.level.tiles.iter().flatten().any(|t| *t == Tile::Water));
    let save = w.to_save_json().unwrap();
    let back =
        SimulationWorld::from_save_json(&save, Ruleset::vanilla(), &RulesetRef::vanilla()).unwrap();
    assert_eq!(back.level.bubbles, w.level.bubbles);
    assert_eq!(back.level.tiles, w.level.tiles);
    assert_eq!((back.water.up, back.water.wportal), (true, w.water.wportal));
    // C saves neither the bubble she is in nor the turn of the last "besieged."
    assert_eq!((back.water.hero_bubble, back.water.clog_msgmv), (None, 0));
    assert_eq!(back.carry.jingle, "CEG");
    assert_eq!(back.conducts.pets, 2);
    assert_eq!(back.plight.uevent, w.plight.uevent);
    // the order of a map's keys is not the world's
    let value = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    assert_eq!(value(&back.to_save_json().unwrap()), value(&save));
}

// C: dog.c initedog
#[test]
fn the_starting_pet_counts_for_the_pet_conduct() {
    let w = SimulationWorld::new_with_seed(5);
    assert!(w.startingpet_mid != 0);
    assert_eq!(w.conducts.pets, 1);
}
