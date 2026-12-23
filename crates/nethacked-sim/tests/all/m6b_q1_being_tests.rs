//! Card Q1: what a being is made with by its place (C makemon.c), and the Quest's artifact in the
//! hero's hands (C quest.c).

use std::collections::BTreeSet;

use nethacked_arena::MApType;
use nethacked_core::ArtifactLocation;
use nethacked_data::symbols::cmap;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::Rect;
use nethacked_dungeon::{Room, RoomType};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Tile};

use crate::elements_tests::lines;

#[path = "support/made.rs"]
mod made;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack.rs"]
mod pack;
use pack::hero;

const THERE: Coord = Coord::new_unchecked(40, 10);

/// A new monster of this species at [`THERE`], taken off the level again: its shape and its pack.
fn one(w: &mut SimulationWorld, m: M) -> ((MApType, u32), Vec<K>) {
    let ptr = w.ruleset.monsters.iter().position(|d| d.id == Some(m));
    let mon = w.makemon(ptr, Some(THERE), MmFlags::NOGRP, &mut Vec::new());
    let mon = mon.unwrap();
    let kinds = w.arena.items_carried_by(mon).into_iter();
    let kinds = kinds.filter_map(|o| w.otyp(o)).collect();
    let mon = w.arena.actors.remove(mon).unwrap().mon;
    ((mon.m_ap_type, mon.mappearance), kinds)
}

// C: makemon.c set_mimic_sym, rt == DELPHI: a statue or a fountain
#[test]
fn a_mimic_at_delphi_is_a_statue_or_a_fountain() {
    let mut w = hero();
    let (x1, y1, x2, y2) = (35, 6, 45, 14);
    let mut room = Room::new(Rect { x1, y1, x2, y2 }, RoomType::Normal);
    room.rtype = nethacked_dungeon::room::rtype::DELPHI;
    w.level.set_rooms(vec![room]);
    let shapes: BTreeSet<_> = (0..40).map(|_| one(&mut w, M::GIANT_MIMIC).0 .1).collect();
    let statue = u32::from(K::STATUE.obj_index().c_otyp());
    assert_eq!(shapes, BTreeSet::from([statue, cmap::S_fountain as u32]));
}

// C: makemon.c set_mimic_sym: typ == SCORR
#[test]
fn a_mimic_in_a_secret_corridor_is_a_door() {
    let mut w = hero();
    w.level.set_tile(THERE, Tile::SecretCorr);
    let door = (MApType::Furniture, cmap::S_vcdoor as u32);
    let ptr = w.ruleset.monsters.iter();
    let ptr = { ptr }.position(|d| d.id == Some(M::GIANT_MIMIC));
    let mon = w.makemon(
        ptr,
        Some(Coord::new_unchecked(41, 10)),
        MmFlags::NONE,
        &mut Vec::new(),
    );
    let mon = mon.unwrap();
    w.arena.actors[mon].coord = THERE;
    w.set_mimic_sym(mon);
    let mon = &w.arena.actors[mon].mon;
    assert_eq!((mon.m_ap_type, mon.mappearance), door);
}

// C: makemon.c m_initinv, m_initweap: gi.in_mklev && Is_earthlevel(&u.uz)
#[test]
fn who_is_made_with_the_plane_of_earth_can_dig_a_way_out() {
    let mut w = hero();
    let without = |w: &mut SimulationWorld, m: M, tool: K| {
        (0..40).filter(|_| !one(w, m).1.contains(&tool)).count()
    };
    for (m, tool) in [
        (M::MINOTAUR, K::WAN_DIGGING),
        (M::ELVEN_MONARCH, K::PICK_AXE),
    ] {
        made::stand_at(&mut w, "earth");
        w.in_mklev = true;
        assert_eq!(without(&mut w, m, tool), 0, "{m:?}");
        w.in_mklev = false;
        assert!(without(&mut w, m, tool) > 0, "{m:?} who comes later");
    }
}

/// The hero takes the Orb of Fate off the floor: what she is told.
fn takes_the_orb(w: &mut SimulationWorld) -> Vec<String> {
    let here = w.arena.actors[w.player_id].coord;
    pack::floor(w, K::ART_ORB_OF_FATE, 1, here);
    lines(&w.step_player_action(ActionAst::PickUp))
}

// C: quest.c artitouch: qt_pager("gotit") once, and not by her nemesis's death
#[test]
fn the_quests_artifact_speaks_the_first_time_she_holds_it() {
    let mut w = hero();
    let told = takes_the_orb(&mut w);
    let words = "As you pick up the Orb of Fate, your mind is suddenly filled with images,";
    let of_quest = |told: &[String]| told.iter().filter(|l| *l == words).count();
    assert_eq!(of_quest(&told), 1, "{told:?}");
    let place = w.quest_state.artifact_location;
    assert_eq!(place, ArtifactLocation::CarriedByHero);
    let orb = w.arena.items_carried_by(w.player_id);
    for o in orb {
        w.arena.items.remove(o);
    }
    assert_eq!(of_quest(&takes_the_orb(&mut w)), 0);
}
