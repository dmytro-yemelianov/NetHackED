//! M5a V1: monsters that go to other levels and other places, against C's
//! traces and C's lines (dog.c `keepdogs`, `losedogs`, `mon_arrive`,
//! `mon_catchup_elapsed_time`; mon.c `mnexto`; teleport.c `rloc`).

#[path = "support/made.rs"]
mod support_made;
use nethacked_arena::{ActorId, Edog, MCoord};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::DungeonLevel;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Coord, MountState, Tile, COLNO, ROWNO};

#[path = "support/replay_traces.rs"]
mod replay;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, give, room, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A pet of the hero with `m_id`, fed until turn 1000.
fn pet(w: &mut SimulationWorld, species: M, c: Coord, m_id: u32) -> ActorId {
    let id = mon(w, species, c, m_id);
    let m = &mut w.arena.actors[id];
    (m.is_peaceful, m.is_tame, m.tameness) = (true, true, 10);
    m.mon.edog = Some(Edog {
        parentmid: m_id,
        hungrytime: 1000,
        ..Edog::default()
    });
    id
}

/// A hostile monster with `m_id`.
fn mon(w: &mut SimulationWorld, species: M, c: Coord, m_id: u32) -> ActorId {
    let id = spawn(w, species, c);
    w.arena.actors[id].mon.m_id = m_id;
    id
}

/// The monster of this level with `m_id`.
fn by_mid(w: &SimulationWorld, m_id: u32) -> Option<ActorId> {
    let mut all = w.fmon().into_iter();
    all.find(|&id| w.arena.actors[id].mon.m_id == m_id)
}

/// The hero goes down the stairs under her; the level she leaves is kept.
fn descend(w: &mut SimulationWorld) -> Vec<GameEvent> {
    let here = w.hero_coord();
    support_made::stairs_at(w, here, false);
    w.level.stairs_down = here;
    w.step_player_action(ActionAst::Descend)
}

/// The hero goes back up from where she arrived.
fn ascend(w: &mut SimulationWorld) {
    let up = w.level.stairs_up;
    let pid = w.player_id;
    w.arena.actors[pid].coord = up;
    if let Some(steed) = w.hero.mount.as_ref().map(|m| m.steed_id) {
        w.arena.actors[steed].coord = up;
    }
    w.step_player_action(ActionAst::Ascend);
}

fn said(events: &[GameEvent], text: &str) -> bool {
    events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text: t } if t.contains(text)))
}

#[test]
fn every_mon_arrive_of_the_pet_traces() {
    // pet-away-long: mon_arrive clears mstate (dog.c:448); the loader replaces the line off the level
    let all = replay::replay_all("mon_arrive", |_, _, _| None);
    assert!(all.calls >= 3, "{all:?}");
    assert_eq!(all.agreed, all.calls, "{all:?}");
}

#[test]
fn the_pet_beside_the_hero_comes_along_and_the_far_one_stays() {
    let mut w = room();
    pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1), 501);
    pet(&mut w, M::KITTEN, at(28, 14), 502);
    descend(&mut w);
    assert_eq!(w.depth, 2);
    let near = by_mid(&w, 501).expect("the dog came along");
    let c = w.arena.actors[near].coord;
    assert!(
        c.x != 0 && c.chebyshev_distance(w.hero_coord()) <= 2,
        "{c:?}"
    );
    assert!(by_mid(&w, 502).is_none(), "the kitten stayed");
    let stored = &w.stored_levels[0].1.monsters;
    assert!(stored.iter().any(|(_, m)| m.mon.m_id == 502));
}

#[test]
fn a_chasing_orc_follows_down_the_stairs() {
    let mut w = room();
    // an orc zombie stalks (M2_STALK); a hill orc does not
    mon(&mut w, M::ORC_ZOMBIE, at(HERO.0 - 1, HERO.1), 601);
    mon(&mut w, M::HILL_ORC, at(HERO.0, HERO.1 + 1), 602);
    descend(&mut w);
    let zombie = by_mid(&w, 601).expect("the zombie followed");
    assert!(w.arena.actors[zombie].coord.x != 0);
    assert!(by_mid(&w, 602).is_none(), "the hill orc stayed");
}

#[test]
fn a_fleeing_stalker_and_a_sleeping_pet_stay() {
    let mut w = room();
    let z = mon(&mut w, M::ORC_ZOMBIE, at(HERO.0 - 1, HERO.1), 611);
    w.arena.actors[z].is_fleeing = true;
    let p = pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1), 612);
    w.arena.actors[p].mon.msleeping = true;
    descend(&mut w);
    assert!(by_mid(&w, 611).is_none() && by_mid(&w, 612).is_none());
}

#[test]
fn a_pet_at_its_meal_stays_behind() {
    let mut w = room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1), 701);
    w.arena.actors[dog].mon.meating = 5;
    let events = descend(&mut w);
    assert!(said(&events, "is still eating."), "{events:?}");
    assert!(by_mid(&w, 701).is_none());
}

/// A pet as tame as `tame` left behind on the first level while the hero
/// spends `turns` on the second.
fn left_for(turns: u64, tame: u32) -> SimulationWorld {
    left_hungry_for(turns, tame, 0)
}

/// [`left_for`], of a pet hungry for `since` turns when it was left.
fn left_hungry_for(turns: u64, tame: u32, since: i64) -> SimulationWorld {
    let mut w = room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(28, 14), 801);
    w.arena.actors[dog].tameness = tame;
    let now = w.scheduler.turn as i64;
    if let Some(edog) = &mut w.arena.actors[dog].mon.edog {
        edog.hungrytime = now - since;
    }
    descend(&mut w);
    assert!(by_mid(&w, 801).is_none());
    w.scheduler.turn += turns;
    ascend(&mut w);
    assert_eq!(w.depth, 1);
    w
}

#[test]
fn a_pet_left_for_a_hundred_turns_is_less_tame() {
    let w = left_for(100, 10);
    let dog = by_mid(&w, 801).expect("the dog is there");
    // (100 + 75) / 150 = 1 (dog.c:690)
    assert_eq!(w.arena.actors[dog].tameness, 9);
    assert!(w.arena.actors[dog].is_peaceful);
}

#[test]
fn a_pet_left_for_two_thousand_turns_is_hostile() {
    // (2000 + 75) / 150 = 13 takes 20 to 7: still tame; a tameness of 13 or less
    // would go wild or hostile by `rn2(13)` (dog.c:693). It gets hungrier while
    // she is away (restore.c getlev) and starves past `hungrytime` + 750 (dog.c:706): one
    // that would be hungry only 1300 turns after she left is not there yet
    for (hungry_since, left) in [(-1300, (7, true, true)), (0, (0, false, false))] {
        let w = left_hungry_for(2000, 20, hungry_since);
        let dog = by_mid(&w, 801).expect("the dog is there");
        let m = &w.arena.actors[dog];
        assert_eq!((m.tameness, m.is_tame, m.is_peaceful), left);
    }
}

#[test]
fn what_a_monster_carries_goes_with_it() {
    let mut w = room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1), 901);
    give(&mut w, dog, K::FOOD_RATION);
    descend(&mut w);
    let dog = by_mid(&w, 901).expect("the dog came along");
    let pack = w.arena.items_carried_by(dog);
    assert_eq!(pack.len(), 1);
    assert_eq!(w.otyp(pack[0]), Some(K::FOOD_RATION));
}

#[test]
fn what_a_monster_in_limbo_carries_comes_back_with_it() {
    let mut w = room();
    let orc = mon(&mut w, M::HILL_ORC, at(25, 12), 911);
    give(&mut w, orc, K::DAGGER);
    w.m_into_limbo(orc, &mut Vec::new());
    assert!(by_mid(&w, 911).is_none());
    let m = &w.migrating[0];
    assert_eq!(
        (m.muy, m.mtrack0.x, m.mtrack1),
        (1, 1, MCoord { x: 25, y: 12 })
    );
    assert_eq!(m.pack.len(), 1);
    let mydogs = Vec::new();
    w.losedogs(mydogs, &mut Vec::new());
    let orc = by_mid(&w, 911).expect("it came back");
    assert!(w.migrating.is_empty());
    assert_eq!(w.arena.items_carried_by(orc).len(), 1);
}

/// A level of stone but for a corridor of `len` squares from the hero east.
fn corridor(len: usize) -> SimulationWorld {
    let mut w = room();
    w.level = DungeonLevel::new_solid(Tile::Stone);
    for x in 0..len {
        w.level.set_tile(at(HERO.0 + x, HERO.1), Tile::Corr);
    }
    w.level.lit = Some(vec![vec![true; ROWNO]; COLNO]);
    w
}

#[test]
fn a_crowded_stair_sends_the_last_one_away() {
    let mut w = corridor(2);
    mon(&mut w, M::HILL_ORC, at(HERO.0 + 1, HERO.1), 1001);
    let last = mon(&mut w, M::HILL_ORC, at(HERO.0 + 5, HERO.1 + 5), 1002);
    w.mnexto(last, 0, &mut Vec::new());
    // no room next to her: it waits to come back near its square (mon.c:3986)
    assert!(by_mid(&w, 1002).is_none());
    let m = &w.migrating[0];
    assert_eq!((m.actor.mon.m_id, m.muy, m.mtrack0.x), (1002, 1, 1));
}

#[test]
fn a_teleported_monster_forgets_its_track() {
    let mut w = room();
    // a stream where it lands elsewhere: C's
    // rndencode draw (allmain.c:72) moved the old one
    w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(0);
    let orc = mon(&mut w, M::HILL_ORC, at(25, 12), 1101);
    w.arena.actors[orc].mon.mtrack[0] = MCoord { x: 24, y: 12 };
    assert!(w.rloc(orc, 0, &mut Vec::new()));
    let m = &w.arena.actors[orc];
    assert_eq!(m.mon.mtrack, [MCoord::default(); 4]);
    let here = w.hero_coord();
    // it aims again (set_apparxy): it sees her
    assert_eq!((m.mon.mux, m.mon.muy), (here.x as i16, here.y as i16));
}

#[test]
fn a_steed_walks_first_down_and_up_again() {
    let mut w = room();
    let pony = pet(&mut w, M::PONY, at(HERO.0, HERO.1), 1201);
    w.hero.mount = Some(MountState {
        steed_id: pony,
        saddle_equipped: true,
    });
    mon(&mut w, M::HILL_ORC, at(28, 14), 1202);
    descend(&mut w);
    assert_eq!(w.fmon().first(), Some(&pony), "first on the new level");
    assert_eq!(w.arena.actors[pony].coord, w.hero_coord());
    ascend(&mut w);
    assert_eq!(w.fmon().first(), Some(&pony), "first back on the old one");
    assert!(by_mid(&w, 1202).is_some());
}

/// How many times the monster with `m_id` is held: in the arena, on
/// `migrating`, or in a level kept in `stored_levels`.
fn held(w: &SimulationWorld, m_id: u32) -> usize {
    let arena = w
        .arena
        .actors
        .iter()
        .filter(|(_, a)| a.mon.m_id == m_id && !a.is_player)
        .count();
    let migrating = w
        .migrating
        .iter()
        .filter(|m| m.actor.mon.m_id == m_id)
        .count();
    let stored: usize = w
        .stored_levels
        .iter()
        .map(|(_, l)| {
            l.monsters
                .iter()
                .filter(|(_, m)| m.mon.m_id == m_id)
                .count()
        })
        .sum();
    arena + migrating + stored
}

// C: mon.c relmon, dog.c keepdogs: a monster is on one list
#[test]
fn a_monster_is_never_on_two_lists() {
    let mut w = room();
    pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1), 931);
    let orc = mon(&mut w, M::HILL_ORC, at(25, 12), 932);
    assert_eq!((held(&w, 931), held(&w, 932)), (1, 1));
    // C: migrate_to_level: relmon(mtmp, &migrating_mons), then the codes
    let branch = w.current_branch;
    w.migrate_to_level(orc, (branch, 3), 1, None); // MIGR_APPROX_XY
    assert!(by_mid(&w, 932).is_none(), "it left the arena");
    assert_eq!(w.migrating.len(), 1);
    assert_eq!((held(&w, 931), held(&w, 932)), (1, 1));
    descend(&mut w);
    assert!(by_mid(&w, 931).is_some(), "the pet came down the stairs");
    assert_eq!((held(&w, 931), held(&w, 932)), (1, 1), "once each after it");
}

/// A chameleon in the shape of a jackal, with `m_id`.
fn chameleon(w: &mut SimulationWorld, c: Coord, m_id: u32) -> ActorId {
    let id = mon(w, M::JACKAL, c, m_id);
    let cham = nethacked_arena::ActorSpecies::Vanilla(M::CHAMELEON.c_name().into());
    w.arena.actors[id].mon.cham = Some(cham);
    id
}

/// Whether the monster with `m_id` is a chameleon in its own shape.
fn in_own_shape(w: &SimulationWorld, m_id: u32) -> bool {
    let id = by_mid(w, m_id).expect("on the level");
    let def = w.ruleset.monster_for_actor(&w.arena.actors[id]);
    def.and_then(|d| d.id) == Some(M::CHAMELEON) && w.arena.actors[id].mon.cham.is_none()
}

// C: restore.c:1214-1216 getlev, mon.c:4649 restore_cham (the hero's
// protection of now shows the true form)
#[test]
fn a_chameleon_of_a_level_she_returns_to_is_itself_under_protection() {
    let mut w = room();
    chameleon(&mut w, at(25, 12), 1201);
    descend(&mut w);
    walk::grant(&mut w, nethacked_data::Prop::ProtFromShapeChangers);
    ascend(&mut w);
    assert!(in_own_shape(&w, 1201));
}

// C: dog.c:459-463 mon_arrive -> restore_cham
#[test]
fn a_chameleon_that_arrives_is_itself_under_protection() {
    let mut w = room();
    let cham = chameleon(&mut w, at(25, 12), 1202);
    w.m_into_limbo(cham, &mut Vec::new());
    walk::grant(&mut w, nethacked_data::Prop::ProtFromShapeChangers);
    w.losedogs(Vec::new(), &mut Vec::new());
    assert!(in_own_shape(&w, 1202));
}

// C: mon.c:2586-2589 relmon (at the head of migrating_mons), dog.c:389-400
// losedogs (from the head), dog.c:431-432 (each arrives at the head of fmon)
#[test]
fn two_migrants_arrive_newest_first() {
    let mut w = room();
    let a = mon(&mut w, M::HILL_ORC, at(25, 12), 1);
    let b = mon(&mut w, M::HILL_ORC, at(28, 12), 2);
    w.m_into_limbo(a, &mut Vec::new());
    w.m_into_limbo(b, &mut Vec::new());
    assert_eq!(w.migrating[0].actor.mon.m_id, 2, "b is the head");
    w.losedogs(Vec::new(), &mut Vec::new());
    // b arrived first, then a, which now walks first
    let first = w.fmon()[0];
    assert_eq!(w.arena.actors[first].mon.m_id, 1);
}

// C: mon.c:4046-4051 mnearto (the one in the way is MON_OFFMAP for a while),
// steed.c:929-931 place_monster (MON_FLOOR again)
#[test]
fn the_monster_mnearto_pushes_away_stands_on_the_floor_again() {
    let mut w = room();
    let a = mon(&mut w, M::HILL_ORC, at(25, 12), 1);
    let b = mon(&mut w, M::HILL_ORC, at(27, 12), 2);
    assert_eq!(w.mnearto(a, at(27, 12), true, 0, &mut Vec::new()), 2);
    assert_ne!(w.arena.actors[b].coord, at(27, 12));
    assert_eq!(w.arena.actors[b].mon.mstate, 0, "MON_FLOOR");
}

// C: dog.c:615-621 (Wiz_arrive with no room: m_into_limbo), wizard.c:748
#[test]
fn the_wizard_with_no_room_waits_in_limbo() {
    let mut w = corridor(1);
    let wiz = mon(&mut w, M::HILL_ORC, at(HERO.0 + 5, HERO.1 + 5), 1301);
    w.m_into_limbo(wiz, &mut Vec::new());
    let mm = w.migrating.remove(0);
    let wiz = w.put_back(mm);
    let placed = w.mon_arrive(wiz, nethacked_sim::Arrival::WizArrive, &mut Vec::new());
    assert!(!placed);
    assert!(by_mid(&w, 1301).is_none(), "off the level");
    let m = &w.migrating[0];
    assert_eq!(m.actor.mon.m_id, 1301);
    assert_eq!(m.actor.mon.mstate, 0x0c, "MON_LIMBO | MON_MIGRATING");
}
