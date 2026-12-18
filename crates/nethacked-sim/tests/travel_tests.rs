//! M5a V1: monsters that go to other levels and other places, against C's
//! traces and C's lines (dog.c `keepdogs`, `losedogs`, `mon_arrive`,
//! `mon_catchup_elapsed_time`; mon.c `mnexto`; teleport.c `rloc`).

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
    let mut all = w.arena.actors.iter();
    all.find(|(_, a)| a.mon.m_id == m_id && !a.is_player)
        .map(|(id, _)| id)
}

/// The hero goes down the stairs under her; the level she leaves is kept.
fn descend(w: &mut SimulationWorld) -> Vec<GameEvent> {
    let here = w.hero_coord();
    w.level.set_tile(here, Tile::Stairs { up: false });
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
    // pet-away-long: the gnome came by a trap door (migrate_to_level, MON_MIGRATING, mstate 4);
    // mon_arrive clears it (dog.c:448), but the line the kit writes after the call omits a zero
    // field and the loader merges it onto the off-level line (oracle/monsters.rs `mon_line`), so
    // its mstate stays 4: the repair is the loader's replacement of the line (handoff of Q1)
    let all = replay::replay_all("mon_arrive", |name, _, d| {
        let only_mstate = d
            .diffs
            .iter()
            .all(|x| x.text == "mon 64 mstate: C 4, Rust 0");
        (name == "pet-away-long" && only_mstate).then_some("the loader keeps a stale mstate")
    });
    assert!(all.calls >= 3, "{all:?}");
    assert_eq!(all.agreed + 1, all.calls, "{all:?}");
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
    let mut w = room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(28, 14), 801);
    w.arena.actors[dog].tameness = tame;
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
    // (2000 + 75) / 150 = 13 takes 20 to 7: still tame, so it starved, past
    // `hungrytime` + 750 (dog.c:701); a tameness of 13 or less would go wild
    // or hostile by `rn2(13)` (dog.c:693)
    let w = left_for(2000, 20);
    let dog = by_mid(&w, 801).expect("the dog is there");
    let m = &w.arena.actors[dog];
    assert_eq!((m.tameness, m.is_tame, m.is_peaceful), (0, false, false));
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
