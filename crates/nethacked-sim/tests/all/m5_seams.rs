//! M5a's seams (card X1): the state of a monster, `fmon`, the light of a
//! level, a level's track and the pet of a new game.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{create_item_record, create_monster_record, ItemKindId, MonsterSpeciesId};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{Coord, DoorState, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    one_hero::new(11)
}

fn spawn(sim: &mut SimulationWorld, species: MonsterSpeciesId, c: Coord) -> ActorId {
    let rec = create_monster_record(species, c, &mut sim.rng.clone());
    sim.arena.spawn_actor(rec)
}

fn go_down_and_up(sim: &mut SimulationWorld) {
    let down = sim.level.stairs_down;
    sim.arena.actors.get_mut(sim.player_id).unwrap().coord = down;
    sim.step_player_action(ActionAst::Descend);
    sim.step_player_action(ActionAst::Ascend);
    assert_eq!(sim.depth, 1);
}

#[test]
fn new_monster_state_is_awake_and_sighted() {
    let mut sim = world();
    let id = spawn(
        &mut sim,
        MonsterSpeciesId::JACKAL,
        Coord::new_unchecked(10, 10),
    );
    let m = &sim.arena.actors[id].mon;
    assert!(m.mcanmove && m.mcansee);
    assert!(!m.msleeping && m.mfrozen == 0);
}

#[test]
fn fmon_is_newest_first_also_after_a_slot_is_reused() {
    let mut sim = world();
    let at = |x| Coord::new_unchecked(x, 10);
    let a = spawn(&mut sim, MonsterSpeciesId::JACKAL, at(10));
    let b = spawn(&mut sim, MonsterSpeciesId::JACKAL, at(11));
    let c = spawn(&mut sim, MonsterSpeciesId::JACKAL, at(12));
    let order: Vec<_> = sim
        .fmon()
        .into_iter()
        .filter(|i| [a, b, c].contains(i))
        .collect();
    assert_eq!(order, [c, b, a]);
    // a freed slot is taken again by the next monster, which is still the newest
    sim.arena.actors.remove(b);
    let d = spawn(&mut sim, MonsterSpeciesId::JACKAL, at(13));
    let order: Vec<_> = sim
        .fmon()
        .into_iter()
        .filter(|i| [a, c, d].contains(i))
        .collect();
    assert_eq!(order, [d, c, a]);
}

#[test]
fn fmon_keeps_its_order_across_save_and_across_a_level_change() {
    let mut sim = world();
    let at = |x| Coord::new_unchecked(x, 10);
    for x in 10..14 {
        spawn(&mut sim, MonsterSpeciesId::JACKAL, at(x));
    }
    let names = |s: &SimulationWorld| -> Vec<Coord> {
        s.fmon().iter().map(|i| s.arena.actors[*i].coord).collect()
    };
    let before = names(&sim);
    go_down_and_up(&mut sim);
    assert_eq!(names(&sim), before);
    let json = sim.to_save_json().unwrap();
    let loaded = SimulationWorld::from_save_json(
        &json,
        sim.ruleset.clone(),
        &nethacked_data::RulesetRef::vanilla(),
    )
    .unwrap();
    assert_eq!(names(&loaded), before);
}

#[test]
fn a_wielded_weapon_survives_a_level_change() {
    let mut sim = world();
    let c = Coord::new_unchecked(10, 10);
    let mon = spawn(&mut sim, MonsterSpeciesId::JACKAL, c);
    let mut rec = create_item_record(
        ItemKindId::DAGGER,
        ItemLocation::CarriedBy(mon),
        Buc::Uncursed,
    );
    rec.obj.owornmask = nethacked_data::WornMask::W_WEP.0;
    let weapon = sim.arena.spawn_item(rec);
    sim.arena.actors.get_mut(mon).unwrap().mon.mw = Some(weapon);
    go_down_and_up(&mut sim);
    let back = sim
        .fmon()
        .into_iter()
        .find(|i| sim.arena.actors[*i].coord == c)
        .unwrap();
    let mw = sim.arena.actors[back]
        .mon
        .mw
        .expect("the weapon is still wielded");
    assert_eq!(sim.arena.items[mw].location, ItemLocation::CarriedBy(back));
}

#[test]
fn a_random_monster_is_first_in_fmon() {
    let mut sim = world();
    // the pet of the start stands on the square the test wants
    sim.arena.actors.retain(|_, a| !a.is_tame);
    spawn(
        &mut sim,
        MonsterSpeciesId::JACKAL,
        Coord::new_unchecked(10, 10),
    );
    let at = Some(Coord::new_unchecked(12, 10));
    let id = sim
        .makemon(None, at, MmFlags::NOGRP, &mut Vec::new())
        .unwrap();
    assert_eq!(sim.fmon()[0], id);
}

#[test]
fn a_door_closed_with_set_tile_is_seen_by_compute_perception() {
    let mut sim = world();
    let hero = sim.arena.actors[sim.player_id].coord;
    let (x, y) = (hero.x, hero.y);
    if x + 3 >= nethacked_types::COLNO {
        return;
    }
    for dx in 0..=3 {
        sim.level
            .set_tile(Coord::new_unchecked(x + dx, y), Tile::Room);
        if let Some(lit) = sim.level.lit.as_mut() {
            lit[x + dx][y] = true; // a lit floor, whatever room she is in
        }
    }
    let far = Coord::new_unchecked(x + 3, y);
    let m = spawn(&mut sim, MonsterSpeciesId::JACKAL, far);
    assert!(sim.compute_perception().1.contains(&m));
    let door = Coord::new_unchecked(x + 1, y);
    sim.level.set_tile(
        door,
        Tile::Door {
            state: DoorState::Closed,
            trapped: false,
        },
    );
    assert!(!sim.compute_perception().1.contains(&m));
}

#[test]
fn tracks_go_with_their_level() {
    let mut sim = world();
    sim.level.utrack.clear();
    sim.level.utrack.pnt = 1;
    sim.level.utrack.ring.push(Coord::new_unchecked(5, 5));
    go_down_and_up(&mut sim);
    // the old track, and what settrack (W1) put behind it since
    let track = &sim.level.utrack;
    assert_eq!(track.ring.first(), Some(&Coord::new_unchecked(5, 5)));
    assert_eq!(track.pnt, track.ring.len());
    assert!(track.ring[1..].iter().all(|c| *c == sim.hero_coord()));
}

#[test]
fn a_corridor_is_dark_and_a_lit_room_with_its_walls_is_not() {
    let sim = world();
    let level = &sim.level;
    let in_room = |c: Coord| {
        level
            .rooms
            .iter()
            .any(|r| c.x >= r.x1 && c.x <= r.x2 && c.y >= r.y1 && c.y <= r.y2)
    };
    let corr = (1..nethacked_types::COLNO - 1)
        .flat_map(|x| (1..nethacked_types::ROWNO - 1).map(move |y| Coord::new_unchecked(x, y)))
        .find(|c| matches!(level.get_tile(*c), Tile::Corr) && !in_room(*c))
        .expect("the first level has a corridor");
    assert!(!level.lit_at(corr));
    // a wall of a lit room is lit
    let room = level.rooms.iter().find(|r| !r.is_dark).unwrap();
    assert!(level.lit_at(Coord::new_unchecked(room.x1, room.y1)));
}

/// The design's decision 5 (P1): a new game has a pet, by C's own choice.
#[test]
fn a_new_game_by_default_has_its_pet() {
    let pettype = nethacked_data::CharacterConfig::default().pettype;
    assert_eq!(pettype, nethacked_data::PetType::Any);
    // the default game, not the fixture of a hero alone
    let sim = SimulationWorld::new_with_seed(11);
    let json = sim.to_save_json().unwrap();
    assert!(!json.contains("pettype"));
    assert!(json.contains("startingpet_mid"));
    assert_eq!(sim.arena.actors.values().filter(|a| a.is_tame).count(), 1);
}

#[test]
fn no_trap_on_its_square_and_nothing_happens() {
    let mut sim = world();
    let id = spawn(
        &mut sim,
        MonsterSpeciesId::JACKAL,
        Coord::new_unchecked(10, 10),
    );
    sim.take_entered_stubs();
    let mut events = Vec::new();
    assert_eq!(
        sim.mintrap(
            id,
            nethacked_sim::mtrap::mintrapflags::NO_TRAP_FLAGS,
            &mut events
        ),
        nethacked_sim::mon_types::MTrap::NotCaught
    );
    assert!(!sim.find_misc(id));
    // C trap.c:3736 mintrap: no trap on its square, `mtrapped = 0`
    assert!(sim.take_entered_stubs().is_empty());
    assert!(events.is_empty());
}

#[test]
fn the_traits_of_a_corpse_hold_no_weapon() {
    // C mkobj.c:2176 MON_NOWEP: a corpse remembers its monster, not its weapon.
    let mut sim = world();
    let id = spawn(
        &mut sim,
        MonsterSpeciesId::JACKAL,
        Coord::new_unchecked(10, 10),
    );
    let weapon = sim.arena.spawn_item(create_item_record(
        ItemKindId::DAGGER,
        ItemLocation::CarriedBy(id),
        Buc::Uncursed,
    ));
    sim.arena.actors.get_mut(id).unwrap().mon.mw = Some(weapon);
    let traits = nethacked_arena::SavedMonsterTraits::from_actor(&sim.arena.actors[id], 1);
    assert_eq!(traits.actor.mon.mw, None);
}

/// X2: C's `movemon` walks `fmon`, the newest monster first, so of two
/// jackals next to the hero the one that was made last bites first.
#[test]
fn two_jackals_act_newest_first() {
    use nethacked_sim::GameEvent;
    let mut sim = world();
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid);
    sim.arena.items.clear();
    let hero = Coord::new_unchecked(10, 10);
    for x in 5..=20 {
        for y in 5..=15 {
            sim.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    sim.arena.actors.get_mut(pid).unwrap().coord = hero;
    sim.arena.actors.get_mut(pid).unwrap().hp = 5000;
    sim.arena.actors.get_mut(pid).unwrap().max_hp = 5000;
    sim.moveloop.debug_mongen = true;
    let older = spawn(
        &mut sim,
        MonsterSpeciesId::JACKAL,
        Coord::new_unchecked(11, 10),
    );
    let newer = spawn(
        &mut sim,
        MonsterSpeciesId::JACKAL,
        Coord::new_unchecked(9, 10),
    );
    for m in [older, newer] {
        sim.arena.actors.get_mut(m).unwrap().movement = 12;
    }
    let events = sim.step_menu_requested(ActionAst::Wait);
    let attackers: Vec<ActorId> = events
        .iter()
        .filter_map(|e| match e {
            GameEvent::AttackLanded { attacker, .. } | GameEvent::AttackMissed { attacker, .. } => {
                Some(*attacker)
            }
            _ => None,
        })
        .collect();
    assert_eq!(attackers.first(), Some(&newer), "{attackers:?}");
    assert!(attackers.contains(&older));
}
