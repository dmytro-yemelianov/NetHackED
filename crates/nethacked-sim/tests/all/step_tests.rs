//! M5a W2: the step of a monster against C's traces and C's lines that no
//! trace reaches.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use nethacked_arena::{ActorId, CorpseSpecies, ItemId};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::mon_types::MMove;
use nethacked_sim::monmove::goal::Aim;
use nethacked_sim::monmove::lined::Boulders;
use nethacked_sim::monmove::traps::ttyp;
use nethacked_sim::oracle::{replay_calls, stub_call, CallDiff, Trace, TraceEvent};
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Coord, DoorState, Tile, TrapType};

#[path = "support/replay_traces.rs"]
mod replay;
#[path = "support/walk.rs"]
mod walk;

use replay::{gas, hero_field, replay_all, terrain};
use walk::{at, drop_at, give, grant, put_hero, room, set_trap, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

#[test]
fn every_set_apparxy_of_the_traces() {
    let all = replay_all("set_apparxy", |_, _, _| None);
    assert!(all.calls > 0);
}

/// By the event of the call, why a `mfndpos` of `t` may differ.
fn odd_mfndpos(t: &Trace) -> BTreeMap<usize, &'static str> {
    let r = replay_calls(t, "mfndpos", stub_call("mfndpos"));
    let odd = r.differed.iter().chain(r.entered.values().flatten());
    odd.filter_map(|d| Some((d.event, terrain(t, d)?)))
        .collect()
}

/// Why the `m_move` call `d` may differ: the hero has a form the engine does
/// not have yet, or the `mfndpos` inside of it differs.
fn unlike(t: &Trace, d: &CallDiff, odd: &BTreeMap<usize, &'static str>) -> Option<&'static str> {
    if hero_field(t, d.event, "umonnum") != hero_field(t, d.event, "umonster") {
        return Some("a polymorphed hero (M7)");
    }
    if gas(t, d.event) {
        return Some("a cloud of gas in the line of sight (M6)");
    }
    let is_end = |e: &TraceEvent| matches!(e, TraceEvent::State { tag, text } if tag == "ret" && text.starts_with("m_move "));
    let end = d.event + t.events[d.event..].iter().position(is_end)?;
    odd.range(d.event..end).next().map(|(_, why)| *why)
}

#[test]
fn every_m_move_of_the_traces() {
    let odd = RefCell::new(HashMap::new());
    let all = replay_all("m_move", |name, t, d| {
        // `walk-angry` call 17: the dwarf, already hostile and fleeing, digs
        // beside stone that is W_NONDIGGABLE (the trace's flags 8 on row 9);
        // C's `mfndpos` leaves five squares, the engine's `may_dig` (always
        // true) eight. Not the anger of V2 (V2's report)
        if name == "walk-angry" && d.call == 17 {
            return Some("W_NONDIGGABLE, walls nobody digs (M6)");
        }
        let mut odd = odd.borrow_mut();
        let of_trace = odd.entry(name.to_string());
        unlike(t, d, of_trace.or_insert_with(|| odd_mfndpos(t)))
    });
    assert!(all.calls > 0);
}

fn here() -> Coord {
    at(HERO.0, HERO.1)
}

fn dist2(a: Coord, b: Coord) -> i64 {
    let d = |a: usize, b: usize| (a as i64 - b as i64).pow(2);
    d(a.x, b.x) + d(a.y, b.y)
}

/// Where `mon` is after one `m_move`, which starts each time from `from`
/// with no track of its own.
fn step_from(w: &mut SimulationWorld, mon: ActorId, from: Coord) -> Coord {
    w.arena.actors[mon].coord = from;
    w.mon_track_clear(mon);
    w.m_move(mon, false, &mut Vec::new());
    w.arena.actors[mon].coord
}

fn thinks(w: &SimulationWorld, mon: ActorId) -> Coord {
    let m = &w.arena.actors[mon].mon;
    at(m.mux as usize, m.muy as usize)
}

fn closed_door() -> Tile {
    Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    }
}

/// A corpse, tin or egg of `species`.
fn of(w: &mut SimulationWorld, item: ItemId, species: &str) {
    let species = CorpseSpecies::Vanilla(species.into());
    let o = &mut w.arena.items[item];
    if o.is_corpse() || o.name.contains("corpse") {
        o.corpse_species = Some(species);
    } else {
        o.obj.corpsenm = Some(species);
    }
}

// monmove.c set_apparxy

#[test]
fn an_invisible_hero_is_looked_for_in_the_wrong_square() {
    // monmove.c:2227-2262: rn2(3), then a square next to her
    let mut w = room();
    let m = spawn(&mut w, M::JACKAL, at(19, 9));
    grant(&mut w, Prop::Invis);
    let (mut found, mut near) = (0, 0);
    for _ in 0..600 {
        // it knew her old square, and she has moved
        (w.arena.actors[m].mon.mux, w.arena.actors[m].mon.muy) = (15, 10);
        w.set_apparxy(m);
        let c = thinks(&w, m);
        assert!(c.chebyshev_distance(here()) <= 1);
        assert_ne!(c, at(19, 9), "not its own square");
        if c == here() {
            found += 1;
        } else {
            near += 1;
        }
    }
    // a third by the first draw, and 1 in 8 of the rest
    assert!((190..310).contains(&found), "{found} found, {near} near");
}

#[test]
fn an_invisible_hero_who_stands_still_is_not_forgotten() {
    // monmove.c:2219-2223
    let mut w = room();
    let m = spawn(&mut w, M::JACKAL, at(15, 10));
    grant(&mut w, Prop::Invis);
    let before = w.rng.clone();
    for _ in 0..50 {
        w.set_apparxy(m);
        assert_eq!(thinks(&w, m), here());
    }
    assert_eq!(w.rng, before, "no draw");
    // nor by a pet
    let pet = spawn(&mut w, M::LITTLE_DOG, at(15, 11));
    w.arena.actors[pet].tameness = 10;
    (w.arena.actors[pet].mon.mux, w.arena.actors[pet].mon.muy) = (1, 1);
    w.set_apparxy(pet);
    assert_eq!(thinks(&w, pet), here());
}

#[test]
fn who_is_not_fooled_and_by_how_much() {
    // monmove.c:2227-2240
    let mut w = room();
    let farthest = |w: &mut SimulationWorld, species: M, blind: bool| {
        let m = spawn(w, species, at(15, 10));
        w.arena.actors[m].mon.mcansee = !blind;
        let tries = (0..200).map(|_| {
            (w.arena.actors[m].mon.mux, w.arena.actors[m].mon.muy) = (15, 12);
            w.set_apparxy(m);
            thinks(w, m).chebyshev_distance(here())
        });
        tries.max().unwrap()
    };
    assert_eq!(farthest(&mut w, M::JACKAL, false), 0, "sees her");
    assert_eq!(farthest(&mut w, M::JACKAL, true), 1, "is blind");
    grant(&mut w, Prop::Displaced);
    assert_eq!(farthest(&mut w, M::JACKAL, false), 2, "sees her image");
    assert_eq!(farthest(&mut w, M::DISPLACER_BEAST, false), 0);
    grant(&mut w, Prop::Invis);
    assert_eq!(farthest(&mut w, M::JACKAL, false), 1, "does not see her");
    w.player_gold = 100;
    assert_eq!(farthest(&mut w, M::XORN, false), 0, "smells the gold");
    w.player_gold = 0;
    assert_eq!(farthest(&mut w, M::XORN, false), 1);
}

#[test]
fn a_door_hides_the_hero_from_those_who_pass_it() {
    // monmove.c:2257
    let mut w = room();
    put_hero(&mut w, at(10, 5));
    w.level.set_tile(at(10, 4), closed_door());
    grant(&mut w, Prop::Invis);
    let mut at_door = |species: M| {
        let m = spawn(&mut w, species, at(15, 10));
        (0..400).any(|_| {
            (w.arena.actors[m].mon.mux, w.arena.actors[m].mon.muy) = (15, 12);
            w.set_apparxy(m);
            thinks(&w, m) == at(10, 4)
        })
    };
    assert!(!at_door(M::JACKAL));
    assert!(at_door(M::GRAY_OOZE));
    assert!(at_door(M::XORN));
}

// monmove.c m_move

#[test]
fn a_dog_follows_tracks_around_the_corner() {
    // monmove.c:1880-1888: a wall with a gap at (15, 5) between the two
    let mut w = room();
    let wall = Tile::Wall { horizontal: false };
    for y in 6..=15 {
        w.level.set_tile(at(15, y), wall.clone());
    }
    let up = (6..=10).rev().map(|y| at(14, y));
    let down = (6..=10).map(|y| at(16, y));
    for c in up.chain([at(15, 5)]).chain(down) {
        put_hero(&mut w, c);
        w.settrack();
    }
    let dog = spawn(&mut w, M::JACKAL, at(14, 9));
    let mut way = vec![];
    for _ in 0..20 {
        w.m_move(dog, false, &mut Vec::new());
        way.push(w.arena.actors[dog].coord);
    }
    assert_eq!(way[..4], [at(14, 8), at(14, 7), at(14, 6), at(15, 5)]);
    assert!(way.last().unwrap().is_adjacent(at(16, 10)), "{way:?}");
    // without the track it stays at the wall, as near to her as it gets
    w.initrack();
    assert_eq!(step_from(&mut w, dog, at(14, 9)), at(14, 10));
}

#[test]
fn a_bat_flutters() {
    // monmove.c:1871: rn2(3)
    let mut w = room();
    let mut wrong = |species: M| {
        let m = spawn(&mut w, species, at(14, 10));
        let nearer = |c: Coord| dist2(c, here()) < dist2(at(14, 10), here());
        let turns = (0..300).filter(|_| !nearer(step_from(&mut w, m, at(14, 10))));
        let turns = turns.count();
        w.arena.destroy_actor(m);
        turns
    };
    assert_eq!(wrong(M::JACKAL), 0);
    for species in [M::BAT, M::YELLOW_LIGHT, M::STALKER] {
        // a third of the turns, and 5 squares of 8 are not nearer
        assert!((35..95).contains(&wrong(species)), "{species:?}");
    }
}

#[test]
fn two_monsters_never_share_a_square() {
    let mut w = room();
    let species = [M::JACKAL, M::BAT, M::GRID_BUG, M::HILL_ORC, M::NEWT];
    let mons: Vec<_> = (0..20)
        .map(|i| spawn(&mut w, species[i % 5], at(8 + i % 5, 8 + i / 5)))
        .collect();
    for _ in 0..30 {
        for m in &mons {
            w.m_move(*m, false, &mut Vec::new());
            let taken: Vec<_> = w.arena.actors.values().map(|a| a.coord).collect();
            let mut unique = taken.clone();
            unique.sort_by_key(|c| (c.x, c.y));
            unique.dedup();
            assert_eq!(unique.len(), taken.len());
        }
    }
}

#[test]
fn a_dwarf_goes_for_gold() {
    let mut w = room();
    let dwarf = spawn(&mut w, M::DWARF, at(10, 10));
    assert_eq!(step_from(&mut w, dwarf, at(10, 10)).x, 11, "to the hero");
    drop_at(&mut w, at(10, 13), K::GOLD_PIECE);
    assert_eq!(step_from(&mut w, dwarf, at(10, 10)), at(10, 11));
    // a jackal does not care
    let jackal = spawn(&mut w, M::JACKAL, at(10, 14));
    assert_eq!(step_from(&mut w, jackal, at(10, 14)).x, 11);
}

#[test]
fn it_does_not_attack_the_hero_but_learns_where_she_is() {
    // monmove.c:2002-2012
    let mut w = room();
    let m = spawn(&mut w, M::JACKAL, at(19, 10));
    w.arena.actors[m].mon.mcansee = false;
    (w.arena.actors[m].mon.mux, w.arena.actors[m].mon.muy) = (15, 10);
    let mut stayed = 0;
    for _ in 0..200 {
        w.arena.actors[m].coord = at(19, 10);
        if w.m_move(m, false, &mut Vec::new()) == MMove::Nothing {
            stayed += 1;
            assert_eq!(w.arena.actors[m].coord, at(19, 10));
            assert_eq!(thinks(&w, m), here());
        }
    }
    assert!(stayed > 5, "{stayed}"); // one square of eight
}

#[test]
fn one_that_flees_or_is_confused() {
    // monmove.c:1860-1863
    let mut w = room();
    let m = spawn(&mut w, M::JACKAL, at(14, 10));
    w.arena.actors[m].is_fleeing = true;
    for _ in 0..50 {
        assert_eq!(step_from(&mut w, m, at(14, 10)).x, 13);
    }
    w.arena.actors[m].mon.mconf = true;
    let xs: std::collections::BTreeSet<_> = (0..100)
        .map(|_| step_from(&mut w, m, at(14, 10)).x)
        .collect();
    assert_eq!(xs.len(), 3, "anywhere");
}

#[test]
fn it_eats_or_stays_hidden() {
    // monmove.c:1742-1753
    let mut w = room();
    let dog = spawn(&mut w, M::JACKAL, at(10, 10));
    w.arena.actors[dog].mon.meating = 2;
    assert_eq!(w.m_move(dog, false, &mut Vec::new()), MMove::Done);
    assert_eq!(w.m_move(dog, false, &mut Vec::new()), MMove::Done);
    assert_eq!(w.arena.actors[dog].mon.meating, 0);
    assert_eq!(w.m_move(dog, false, &mut Vec::new()), MMove::Moved);
    let snake = spawn(&mut w, M::SNAKE, at(12, 12));
    drop_at(&mut w, at(12, 12), K::DAGGER);
    let moved = (0..500).filter(|_| step_from(&mut w, snake, at(12, 12)) != at(12, 12));
    assert!((25..80).contains(&moved.count()), "one turn of ten");
}

#[test]
fn what_a_snake_hides_under() {
    // monmove.c:2130-2163
    let mut w = room();
    let c = at(10, 10);
    let (low, top) = (
        drop_at(&mut w, c, K::GOLD_PIECE),
        drop_at(&mut w, c, K::GOLD_PIECE),
    );
    let mut coins = |a: u32, b: u32| {
        (w.arena.items[low].quantity, w.arena.items[top].quantity) = (a, b);
        (w.can_hide_under_obj(top), w.can_hide_under_obj(low))
    };
    assert_eq!(coins(5, 4), (false, false));
    assert_eq!(coins(5, 5), (true, false));
    assert_eq!(coins(10, 1), (true, true));
    coins(1, 1);
    let dagger = drop_at(&mut w, c, K::DAGGER);
    assert!(w.can_hide_under_obj(dagger));
    assert!(!w.can_hide_under_obj(top), "the dagger lies above");
    set_trap(&mut w, c, TrapType::Pit);
    assert!(w.can_hide_under_obj(dagger));
    set_trap(&mut w, c, TrapType::Web);
    assert!(!w.can_hide_under_obj(dagger));
    let jackal = spawn(&mut w, M::JACKAL, c);
    let held = give(&mut w, jackal, K::DAGGER);
    assert!(!w.can_hide_under_obj(held), "not on the floor");
}

#[test]
fn a_leprechaun_with_gold_keeps_away() {
    // monmove.c:1145-1150, 1875
    let mut w = room();
    let m = spawn(&mut w, M::LEPRECHAUN, at(14, 10));
    assert!(!w.leppie_avoidance(m));
    let gold = give(&mut w, m, K::GOLD_PIECE);
    w.arena.items[gold].quantity = 50;
    for (hers, avoids) in [(0, true), (49, true), (50, false), (60, false)] {
        w.player_gold = hers;
        assert_eq!(w.leppie_avoidance(m), avoids, "{hers}");
        let x = step_from(&mut w, m, at(14, 10)).x;
        assert_eq!(x, if avoids { 13 } else { 15 }, "{hers}");
    }
    let dwarf = spawn(&mut w, M::DWARF, at(14, 12));
    give(&mut w, dwarf, K::GOLD_PIECE);
    w.player_gold = 0;
    assert!(!w.leppie_avoidance(dwarf));
}

#[test]
fn who_fights_from_afar_keeps_its_distance() {
    // monmove.c:1185-1229
    let mut w = room();
    let orc = spawn(&mut w, M::HILL_ORC, at(16, 10));
    let appr = |w: &mut SimulationWorld, m: ActorId| w.m_balks_at_approaching(1, m).0;
    assert_eq!(appr(&mut w, orc), 1);
    let bow = give(&mut w, orc, K::ORCISH_BOW);
    w.arena.actors[orc].mon.mw = Some(bow);
    assert_eq!(appr(&mut w, orc), 1, "no arrows");
    let arrows = give(&mut w, orc, K::ORCISH_ARROW);
    assert!(w.m_has_launcher_and_ammo(orc));
    assert_eq!(appr(&mut w, orc), -1);
    w.arena.actors[orc].is_peaceful = true;
    assert_eq!(appr(&mut w, orc), 1, "peaceful");
    w.arena.actors[orc].is_peaceful = false;
    w.arena.actors[orc].coord = at(15, 10);
    assert_eq!(appr(&mut w, orc), 1, "far away");
    w.arena.destroy_item(arrows);
    // a polearm, up to MON_POLE_DIST
    let pole = give(&mut w, orc, K::HALBERD);
    w.arena.actors[orc].mon.mw = Some(pole);
    for (c, a) in [
        (at(18, 11), -1),
        (at(18, 10), -1),
        (at(18, 12), 1),
        (at(17, 10), 1),
    ] {
        w.arena.actors[orc].coord = c;
        assert_eq!(appr(&mut w, orc), a, "{c:?}");
    }
}

#[test]
fn a_dragon_breathes_from_afar() {
    // mhitu.c:2413-2425, mondata.c:1660-1669
    let mut w = room();
    let red = spawn(&mut w, M::RED_DRAGON, at(16, 10));
    let appr = |w: &mut SimulationWorld, m: ActorId| w.m_balks_at_approaching(1, m).0;
    let max = w.arena.actors[red].max_hp;
    w.arena.actors[red].hp = max;
    assert_eq!(appr(&mut w, red), -1);
    w.arena.actors[red].mspec_used = 5;
    assert_eq!(appr(&mut w, red), 1, "it has just breathed");
    w.arena.actors[red].hp = (max + 1) / 3 - 1;
    assert_eq!(appr(&mut w, red), -1, "it is hurt");
    w.arena.actors[red].mon.seen_resistance = 0x0002; // M_SEEN_FIRE
    assert_eq!(appr(&mut w, red), 1, "it saw her resist fire");
    // a random breath: one of eight, of which she resists seven
    let chromatic = spawn(&mut w, M::CHROMATIC_DRAGON, at(16, 11));
    w.arena.actors[chromatic].mon.seen_resistance = 0x00ff & !0x0040;
    let breath_only = |w: &mut SimulationWorld| {
        let tries = (0..400).filter(|_| w.ranged_attk_available(chromatic));
        tries.count()
    };
    let magic = w.ruleset.monster_by_id(M::CHROMATIC_DRAGON).unwrap();
    let casts = (magic.attacks.iter()).any(|a| a.at == nethacked_types::AttackType::Magic);
    let seen = breath_only(&mut w);
    if casts {
        assert_eq!(seen, 400, "a spell is not among the resistances");
    } else {
        assert!((25..80).contains(&seen), "{seen}");
    }
    let jackal = spawn(&mut w, M::JACKAL, at(16, 12));
    assert!(!w.ranged_attk_available(jackal));
}

#[test]
fn when_a_monster_is_lined_up() {
    // mthrowu.c:1341-1405
    let mut w = room();
    let m = spawn(&mut w, M::HILL_ORC, at(15, 10));
    let mut from = |c: Coord| {
        w.arena.actors[m].coord = c;
        w.lined_up(m)
    };
    assert!(from(at(15, 10)) && from(at(15, 15)) && from(at(13, 10)));
    assert!(!from(at(12, 10)), "8 squares away");
    assert!(!from(at(15, 11)), "not in line");
    assert!(!from(here()), "where it takes her to be itself");
    // where it takes her to be counts
    (w.arena.actors[m].mon.mux, w.arena.actors[m].mon.muy) = (15, 13);
    w.arena.actors[m].coord = at(15, 10);
    assert!(w.lined_up(m));
    (w.arena.actors[m].mon.mux, w.arena.actors[m].mon.muy) = (20, 10);
    let wall = Tile::Wall { horizontal: false };
    w.level.set_tile(at(17, 10), wall);
    assert!(!w.lined_up(m));
    w.level.set_tile(at(17, 10), closed_door());
    assert!(!w.lined_up(m));
}

#[test]
fn boulders_on_the_line() {
    // mthrowu.c:1362-1372: rn2(2 + boulders) < 2
    let mut w = room();
    let m = spawn(&mut w, M::HILL_ORC, at(15, 10));
    for x in 17..19 {
        drop_at(&mut w, at(x, 10), K::BOULDER);
    }
    let (a, b) = (here(), at(15, 10));
    if w.couldsee(b) {
        return; // the stub of lane sight looks past boulders
    }
    assert!(!w.linedup(a, b, Boulders::Block));
    assert!(w.linedup(a, b, Boulders::Ignore));
    let hits = (0..400).filter(|_| w.lined_up(m)).count();
    assert!((160..240).contains(&hits), "2 of 4: {hits}");
    let wand = give(&mut w, m, K::WAN_STRIKING);
    assert!((0..50).all(|_| w.lined_up(m)));
    w.arena.destroy_item(wand);
    let giant = spawn(&mut w, M::HILL_GIANT, at(15, 10));
    assert!((0..50).all(|_| w.lined_up(giant)));
}

#[test]
fn one_that_covets_attacks_who_has_the_goal() {
    // monmove.c:1777-1803
    let mut w = room();
    let vlad = spawn(&mut w, M::VLAD_THE_IMPALER, at(10, 10));
    let newt = spawn(&mut w, M::NEWT, at(11, 11));
    w.arena.actors[newt].hp = 1000;
    w.arena.actors[newt].max_hp = 1000;
    // Vlad's bite drains a level; one of level 0 dies of it (uhitm.c:2509)
    w.arena.actors[newt].level = 20;
    (
        w.arena.actors[vlad].mon.mgoal.x,
        w.arena.actors[vlad].mon.mgoal.y,
    ) = (11, 11);
    for _ in 0..20 {
        // Vlad's blow may knock the newt back (uhitm.c mhitm_knockback)
        w.arena.actors[newt].coord = at(11, 11);
        assert_eq!(w.m_move(vlad, false, &mut Vec::new()), MMove::Moved);
        assert_eq!(w.arena.actors[vlad].coord, at(10, 10));
    }
    assert!(w.arena.actors[newt].hp < 1000);
    // too far away for that
    w.arena.actors[newt].coord = at(12, 10);
    (
        w.arena.actors[vlad].mon.mgoal.x,
        w.arena.actors[vlad].mon.mgoal.y,
    ) = (12, 10);
    assert_eq!(w.m_move(vlad, false, &mut Vec::new()), MMove::Moved);
    assert_ne!(w.arena.actors[vlad].coord, at(10, 10));
}

#[test]
fn the_hero_inside_an_engulfer() {
    // monmove.c:1851-1859
    let mut w = room();
    let vortex = spawn(&mut w, M::FOG_CLOUD, at(15, 10));
    let jackal = spawn(&mut w, M::JACKAL, at(14, 10));
    (w.plight.ustuck, w.plight.uswallow) = (Some(vortex), true);
    assert!(w.engulfing_u(vortex) && !w.engulfing_u(jackal));
    for _ in 0..20 {
        assert_eq!(w.m_move(jackal, false, &mut Vec::new()), MMove::Moved);
        assert_eq!(w.arena.actors[jackal].coord, at(14, 10), "it stays");
    }
    w.arena.actors[jackal].is_fleeing = true;
    assert_ne!(step_from(&mut w, jackal, at(14, 10)), at(14, 10));
    // the engulfer drifts
    let xs: std::collections::BTreeSet<_> = (0..100)
        .map(|_| step_from(&mut w, vortex, at(15, 10)).x)
        .collect();
    assert_eq!(xs.len(), 3);
    // held, but not inside: each goes for her
    w.plight.uswallow = false;
    w.arena.actors[jackal].is_fleeing = false;
    assert_eq!(step_from(&mut w, jackal, at(14, 12)).x, 15);
}

#[test]
fn the_hero_hides_or_is_held() {
    // monmove.c:1867, 2211
    let mut w = room();
    let m = spawn(&mut w, M::JACKAL, at(14, 10));
    let xs = |w: &mut SimulationWorld| -> std::collections::BTreeSet<_> {
        (0..100).map(|_| step_from(w, m, at(14, 10)).x).collect()
    };
    assert_eq!(xs(&mut w).len(), 1);
    w.plight.uundetected = true;
    assert_eq!(xs(&mut w).len(), 3, "it wanders");
    // one that holds her knows where she is
    grant(&mut w, Prop::Invis);
    w.plight.ustuck = Some(m);
    for _ in 0..50 {
        (w.arena.actors[m].mon.mux, w.arena.actors[m].mon.muy) = (1, 1);
        w.set_apparxy(m);
        assert_eq!(thinks(&w, m), here());
    }
}

#[test]
fn a_level_where_monsters_are_shortsighted() {
    // monmove.c:1936-1938: 144 in her sight, 36 out of it
    let mut w = room();
    w.level.shortsighted = true;
    let m = spawn(&mut w, M::JACKAL, at(14, 10));
    let goes = |w: &mut SimulationWorld, from: Coord| {
        let nearer = (0..40).filter(|_| step_from(w, m, from).x > from.x);
        nearer.count() == 40
    };
    assert!(goes(&mut w, at(14, 10)), "6 squares");
    assert!(!goes(&mut w, at(7, 10)), "13 squares");
    w.level.shortsighted = false;
    assert!(goes(&mut w, at(7, 10)));
}

#[test]
fn a_mail_daemon_is_late() {
    // monmove.c:1830-1838
    let mut w = room();
    let daemon = spawn(&mut w, M::MAIL_DAEMON, at(18, 10));
    let mut events = Vec::new();
    assert_eq!(w.m_move(daemon, false, &mut events), MMove::Died);
    let said =
        |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text == "\"I'm late!\"");
    assert!(events.iter().any(said), "{events:?}");
    assert!(!w.arena.actors.contains_key(daemon) || w.arena.actors[daemon].is_dead);
}

#[test]
fn a_shopkeeper_stays_until_m5c() {
    let mut w = room();
    let keeper = spawn(&mut w, M::SHOPKEEPER, at(10, 10));
    w.arena.actors[keeper].mon.isshk = true;
    assert_eq!(step_from(&mut w, keeper, at(10, 10)), at(10, 10));
}

#[test]
fn a_tengu_jumps() {
    // monmove.c:1842-1850: rn2(5)
    let mut w = room();
    let tengu = spawn(&mut w, M::TENGU, at(10, 10));
    let jumps = |w: &mut SimulationWorld| {
        let far = |c: Coord| c.chebyshev_distance(at(10, 10)) > 1;
        (0..300)
            .filter(|_| far(step_from(w, tengu, at(10, 10))))
            .count()
    };
    assert!((35..90).contains(&jumps(&mut w)));
    w.arena.actors[tengu].is_cancelled = true;
    assert_eq!(jumps(&mut w), 0);
    w.arena.actors[tengu].is_cancelled = false;
    w.level.no_teleport = true;
    assert_eq!(jumps(&mut w), 0);
}

#[test]
fn a_unicorn_keeps_off_her_lines() {
    // monmove.c:1940-1950, 2069-2073
    let mut w = room();
    let m = spawn(&mut w, M::WHITE_UNICORN, at(15, 11));
    let in_line = |c: Coord| {
        let (dx, dy) = (c.x.abs_diff(HERO.0), c.y.abs_diff(HERO.1));
        dx == 0 || dy == 0 || dx == dy
    };
    for no_teleport in [false, true] {
        w.level.no_teleport = no_teleport;
        for _ in 0..50 {
            assert!(!in_line(step_from(&mut w, m, at(15, 11))), "{no_teleport}");
        }
    }
    // shut in: it teleports, half of the time, where that works
    for c in [at(14, 10), at(14, 11), at(14, 12), at(15, 10)] {
        w.level.set_tile(c, Tile::Stone);
    }
    for c in [at(15, 12), at(16, 10), at(16, 11), at(16, 12)] {
        w.level.set_tile(c, Tile::Stone);
    }
    for _ in 0..20 {
        assert_eq!(step_from(&mut w, m, at(15, 11)), at(15, 11));
    }
    w.level.no_teleport = false;
    let gone = (0..100).filter(|_| step_from(&mut w, m, at(15, 11)) != at(15, 11));
    assert!((30..70).contains(&gone.count()));
    let jackal = spawn(&mut w, M::JACKAL, at(1, 1));
    w.arena.actors[m].coord = at(25, 12);
    w.arena.actors[jackal].coord = at(15, 11);
    assert_eq!(w.m_move(jackal, false, &mut Vec::new()), MMove::NoMoves);
}

#[test]
fn a_friend_keeps_off_the_kicked_square() {
    // monmove.c:1299-1323
    let mut w = room();
    let m = spawn(&mut w, M::JACKAL, at(18, 10));
    w.arena.actors[m].is_peaceful = true;
    w.kickedloc = Some(at(19, 10));
    assert!(w.m_avoid_kicked_loc(m, at(19, 10)) && !w.m_avoid_kicked_loc(m, at(19, 9)));
    for _ in 0..100 {
        assert_ne!(step_from(&mut w, m, at(18, 10)), at(19, 10));
    }
    let change: [fn(&mut SimulationWorld, ActorId); 4] = [
        |w, m| w.arena.actors[m].is_peaceful = false,
        |w, m| w.arena.actors[m].mon.mconf = true,
        |w, m| w.arena.actors[m].mon.mstun = true,
        |w, m| w.arena.actors[m].mon.mcansee = false,
    ];
    for f in change {
        let before = w.arena.actors[m].clone();
        f(&mut w, m);
        assert!(!w.m_avoid_kicked_loc(m, at(19, 10)));
        w.arena.actors[m] = before;
    }
    put_hero(&mut w, at(21, 10));
    assert!(!w.m_avoid_kicked_loc(m, at(19, 10)), "she went away");
}

#[test]
fn a_friend_keeps_from_behind_a_boulder_in_sokoban() {
    // monmove.c:1314-1324
    let mut w = room();
    let m = spawn(&mut w, M::JACKAL, at(17, 10));
    w.arena.actors[m].tameness = 5;
    drop_at(&mut w, at(19, 10), K::BOULDER);
    assert!(!w.m_avoid_soko_push_loc(m, at(18, 10)), "not in Sokoban");
    w.current_branch = BranchId::Sokoban;
    // the pit that is left keeps Sokoban's rules (trap.c maybe_finish_sokoban)
    assert!(w.maketrap(at(5, 5), TrapType::Pit, &mut Vec::new()));
    assert!(w.m_avoid_soko_push_loc(m, at(18, 10)));
    assert!(!w.m_avoid_soko_push_loc(m, at(22, 10)), "no boulder there");
    assert!(!w.m_avoid_soko_push_loc(m, at(17, 10)));
    w.arena.actors[m].tameness = 0;
    assert!(!w.m_avoid_soko_push_loc(m, at(18, 10)), "no friend");
}

#[test]
fn when_another_is_pushed_aside() {
    // monmove.c:1072-1106, 2268-2312
    use nethacked_sim::mon_types::MonSquare;
    use nethacked_sim::monmove::flags::{ALLOW_M, ALLOW_MDISP};
    let mut w = room();
    let m = spawn(&mut w, M::ANGEL, at(10, 10));
    let other = at(11, 10);
    spawn(&mut w, M::NEWT, other);
    let sq = |at, info| MonSquare { at, info };
    let (near, aside) = (sq(other, ALLOW_MDISP), sq(at(11, 11), 0));
    assert!(w.should_displace(m, &[near, aside], here()));
    assert!(
        !w.should_displace(m, &[near, aside], at(11, 14)),
        "a nearer square"
    );
    assert!(w.should_displace(m, &[near], here()), "the only square");
    assert!(!w.should_displace(m, &[aside], here()));
    assert!(!w.should_displace(m, &[sq(other, ALLOW_MDISP | ALLOW_M)], here()));
    assert!(
        !w.should_displace(m, &[sq(at(9, 9), ALLOW_MDISP)], here()),
        "nobody there"
    );
    // what it would not stand on
    assert!(!w.undesirable_disp(m, other));
    w.level.set_tile(other, Tile::Moat);
    assert!(w.undesirable_disp(m, other));
    w.level.set_tile(at(10, 10), Tile::Moat);
    assert!(!w.undesirable_disp(m, other), "from water to water");
    w.level.set_tile(at(10, 10), Tile::Room);
    w.level.set_tile(other, Tile::Room);
    set_trap(&mut w, other, TrapType::Web);
    assert!(!w.undesirable_disp(m, other), "a trap it does not know");
    w.mon_learns_traps(m, TrapType::Web);
    let avoids = (0..400).filter(|_| w.undesirable_disp(m, other)).count();
    assert!((375..400).contains(&avoids), "39 of 40: {avoids}");
}

#[test]
fn where_a_pet_does_not_push() {
    // monmove.c:2285-2292
    let mut w = room();
    let pet = spawn(&mut w, M::LITTLE_DOG, at(10, 10));
    w.arena.actors[pet].tameness = 10;
    let there = at(11, 10);
    let item = drop_at(&mut w, there, K::DAGGER);
    assert!(!w.undesirable_disp(pet, there));
    w.arena.items[item].buc = Buc::Cursed;
    assert!(w.undesirable_disp(pet, there));
    w.arena.destroy_item(item);
    set_trap(&mut w, there, TrapType::Web);
    w.mon_learns_traps(pet, TrapType::Web);
    assert!(!w.undesirable_disp(pet, there), "she has not seen it");
    w.level.traps.get_mut(&there).unwrap().tseen = true;
    let avoids = (0..400).filter(|_| w.undesirable_disp(pet, there)).count();
    assert!((375..400).contains(&avoids), "39 of 40: {avoids}");
}

#[test]
fn it_takes_the_pick_it_needs() {
    // monmove.c:1105-1136; NEED_PICK_AXE 4, NEED_PICK_OR_AXE 6
    let mut w = room();
    let (wall, door) = (at(10, 4), at(11, 4));
    w.level.set_tile(door, closed_door());
    let dwarf = spawn(&mut w, M::DWARF, at(10, 5));
    let pick = give(&mut w, dwarf, K::PICK_AXE);
    let wants = |w: &mut SimulationWorld, c: Coord| {
        let m = &mut w.arena.actors[dwarf].mon;
        (m.weapon_check, m.mw) = (0, None);
        w.m_digweapon_check(dwarf, c, &mut Vec::new());
        let m = &w.arena.actors[dwarf].mon;
        // either the stub of mon_wield_item left the wish, or it has the pick
        (m.weapon_check, m.mw == Some(pick))
    };
    assert!(matches!(wants(&mut w, wall), (4, false) | (_, true)));
    assert!(matches!(wants(&mut w, door), (6, false) | (_, true)));
    assert_eq!(wants(&mut w, at(10, 6)), (0, false), "the floor");
    w.arena.actors[dwarf].mon.mw = Some(pick);
    w.arena.actors[dwarf].mon.weapon_check = 0;
    assert!(!w.m_digweapon_check(dwarf, wall, &mut Vec::new()));
    assert_eq!(w.arena.actors[dwarf].mon.weapon_check, 0, "it has it");
    // a cursed weapon stays in its hand
    let sword = give(&mut w, dwarf, K::LONG_SWORD);
    w.arena.items[sword].buc = Buc::Cursed;
    w.arena.items[sword].obj.owornmask = WornMask::W_WEP.bits();
    w.arena.actors[dwarf].mon.mw = Some(sword);
    assert!(!w.m_digweapon_check(dwarf, wall, &mut Vec::new()));
    assert_eq!(w.arena.actors[dwarf].mon.weapon_check, 0);
    let mole = spawn(&mut w, M::ROCK_MOLE, at(10, 5));
    assert!(!w.m_digweapon_check(mole, wall, &mut Vec::new()));
}

#[test]
fn a_rider_breaks_the_boulder() {
    // monmove.c:2043-2046
    let mut w = room();
    for x in 8..14 {
        for y in [9, 11] {
            w.level.set_tile(at(x, y), Tile::Stone);
        }
    }
    let death = spawn(&mut w, M::DEATH, at(10, 10));
    drop_at(&mut w, at(11, 10), K::BOULDER);
    assert_eq!(w.m_move(death, false, &mut Vec::new()), MMove::Done);
    assert_eq!(w.arena.actors[death].coord, at(10, 10));
}

#[test]
fn one_hits_back() {
    // monmove.c:2091-2120
    let mut w = room();
    let orc = spawn(&mut w, M::HILL_ORC, at(10, 10));
    assert_eq!(
        w.m_move_aggress(orc, at(11, 10), &mut Vec::new()),
        MMove::Done,
        "nobody"
    );
    let ant = spawn(&mut w, M::SOLDIER_ANT, at(11, 10));
    let mut left = std::collections::BTreeSet::new();
    for movement in [24, 12] {
        for _ in 0..200 {
            for m in [orc, ant] {
                (w.arena.actors[m].hp, w.arena.actors[m].max_hp) = (500, 500);
            }
            // the orc's blow may knock it back (uhitm.c mhitm_knockback)
            w.arena.actors[ant].coord = at(11, 10);
            w.arena.actors[ant].movement = movement;
            let r = w.m_move_aggress(orc, at(11, 10), &mut Vec::new());
            assert_eq!(r, MMove::Done);
            left.insert((movement, w.arena.actors[ant].movement));
        }
    }
    // knocked back, it loses its movement (dothrow.c:1136 mhurtle)
    let all = [(12, 0), (12, 12), (24, 0), (24, 12), (24, 24)];
    assert_eq!(left.into_iter().collect::<Vec<_>>(), all);
    // it dies of the answer
    let dies = (0..300).any(|_| {
        let newt = spawn(&mut w, M::NEWT, at(12, 10));
        (w.arena.actors[newt].hp, w.arena.actors[newt].level) = (1, 30);
        (w.arena.actors[ant].movement, w.arena.actors[ant].hp) = (24, 500);
        let r = w.m_move_aggress(newt, at(11, 10), &mut Vec::new());
        w.arena.actors.remove(newt);
        r == MMove::Died
    });
    assert!(dies);
}

// monmove.c m_search_items

fn aim(goal: Coord, appr: i32) -> Aim {
    let range = (0, 0);
    Aim { goal, appr, range }
}

/// The goal of a monster at (10, 10) after `m_search_items`, and whether the
/// object is under it.
fn goal_of(w: &mut SimulationWorld, m: ActorId, appr: i32) -> (Coord, i32, bool) {
    let mut a = aim(thinks(w, m), appr);
    let under = w.m_search_items(m, &mut a);
    (a.goal, a.appr, under)
}

#[test]
fn it_looks_for_the_nearest_object() {
    // monmove.c:1343-1440
    let mut w = room();
    let orc = spawn(&mut w, M::HILL_ORC, at(10, 10));
    assert_eq!(goal_of(&mut w, orc, 1), (here(), 1, false));
    drop_at(&mut w, at(10, 15), K::DAGGER);
    assert_eq!(goal_of(&mut w, orc, 1).0, at(10, 15), "5 squares away");
    w.arena.actors[orc].coord = at(16, 10);
    assert_eq!(
        goal_of(&mut w, orc, 1).0,
        here(),
        "she is nearer: 4 squares"
    );
    w.arena.actors[orc].coord = at(10, 10);
    drop_at(&mut w, at(8, 10), K::ROCK);
    assert_eq!(goal_of(&mut w, orc, 1).0, at(10, 15), "not for a rock");
    drop_at(&mut w, at(12, 12), K::DAGGER);
    assert_eq!(goal_of(&mut w, orc, 1).0, at(12, 12));
    // of two as far, the last one
    drop_at(&mut w, at(12, 13), K::DAGGER);
    drop_at(&mut w, at(13, 10), K::DAGGER);
    assert_eq!(goal_of(&mut w, orc, 1).0, at(12, 12));
    drop_at(&mut w, at(12, 11), K::DAGGER);
    assert_eq!(goal_of(&mut w, orc, 1).0, at(12, 12));
    // one that keeps away comes for it, unless she is near
    assert_eq!(goal_of(&mut w, orc, -1), (at(12, 12), 1, false));
    put_hero(&mut w, at(13, 13));
    w.set_apparxy(orc);
    assert_eq!(goal_of(&mut w, orc, -1), (at(13, 13), -1, false));
    put_hero(&mut w, here());
    w.set_apparxy(orc);
    drop_at(&mut w, at(10, 10), K::DAGGER);
    assert_eq!(goal_of(&mut w, orc, 1), (at(10, 10), 1, true));
}

#[test]
fn what_it_does_not_go_for() {
    // monmove.c:1372-1406
    let mut w = room();
    let orc = spawn(&mut w, M::HILL_ORC, at(10, 10));
    let there = at(12, 10);
    let dagger = drop_at(&mut w, there, K::DAGGER);
    let goes = |w: &mut SimulationWorld, m: ActorId| goal_of(w, m, 1).0 == there;
    assert!(goes(&mut w, orc));
    // someone who sleeps, hides or does not move sits on it
    let other = spawn(&mut w, M::NEWT, there);
    assert!(goes(&mut w, orc));
    w.arena.actors[other].mon.msleeping = true;
    assert!(!goes(&mut w, orc));
    w.arena.actors[other].mon.msleeping = false;
    w.arena.actors[other].mon.mundetected = true;
    assert!(!goes(&mut w, orc));
    w.arena.actors[other].mon.mundetected = false;
    w.arena.actors[other].mon.mappearance = 1;
    assert!(!goes(&mut w, orc));
    w.arena.destroy_actor(other);
    let mold = spawn(&mut w, M::BROWN_MOLD, there);
    assert!(!goes(&mut w, orc));
    w.arena.destroy_actor(mold);
    // a trap that it knows; a goal there is given up
    set_trap(&mut w, there, TrapType::Web);
    assert!(goes(&mut w, orc));
    w.arena.actors[orc].mon.mtrapseen = 1 << (ttyp(TrapType::Web) - 1);
    assert!(!goes(&mut w, orc));
    let mut a = aim(there, 1);
    w.m_search_items(orc, &mut a);
    assert_eq!(a.goal, here());
    w.level.traps.clear();
    // a square that scares it, or where it cannot reach
    let scroll = drop_at(&mut w, there, K::SCR_SCARE_MONSTER);
    assert!(!goes(&mut w, orc));
    w.arena.destroy_item(scroll);
    let boulder = drop_at(&mut w, there, K::BOULDER);
    assert!(!goes(&mut w, orc));
    w.arena.destroy_item(boulder);
    // a soldier does not go far
    let soldier = spawn(&mut w, M::SOLDIER, at(10, 10));
    assert!(!goes(&mut w, soldier));
    w.arena.actors[soldier].coord = at(11, 10);
    assert!(goes(&mut w, soldier));
    w.arena.actors[soldier].coord = at(10, 10);
    w.arena.actors[soldier].is_peaceful = true;
    assert!(!goes(&mut w, soldier), "a peaceful one takes nothing");
    assert!(w.arena.items.contains_key(dagger));
}

#[test]
fn in_a_shop_it_seldom_looks() {
    // monmove.c:1355: rn2(25)
    use nethacked_dungeon::{Rect, Room, RoomType};
    let mut w = room();
    let orc = spawn(&mut w, M::HILL_ORC, at(10, 10));
    drop_at(&mut w, at(12, 10), K::DAGGER);
    w.level.sq.clear();
    w.level
        .set_rooms(vec![Room::new(Rect::new(8, 8, 6, 5), RoomType::Shop)]); // C topologize
    let goes = |w: &mut SimulationWorld| {
        let tries = (0..1000).filter(|_| goal_of(w, orc, 1).0 == at(12, 10));
        tries.count()
    };
    assert!((20..65).contains(&goes(&mut w)));
    w.arena.actors[orc].mon.isshk = true;
    assert_eq!(goes(&mut w), 0);
}

#[test]
fn what_each_one_likes() {
    // monmove.c:998-1038
    let mut w = room();
    let likes = |w: &mut SimulationWorld, species: M, kind: K| {
        let m = spawn(w, species, at(10, 10));
        let o = drop_at(w, at(12, 10), kind);
        let r = w.mon_would_take_item(m, o);
        w.arena.destroy_item(o);
        w.arena.destroy_actor(m);
        r
    };
    for (species, kind, takes) in [
        (M::JACKAL, K::DAGGER, false),
        (M::HILL_ORC, K::DAGGER, true),
        (M::HILL_ORC, K::APPLE, true),
        (M::HILL_ORC, K::RUBY, true),
        (M::DWARF, K::GOLD_PIECE, true),
        (M::DWARF, K::RUBY, true),
        (M::DWARF, K::ROCK, true),
        (M::DWARF, K::SPE_FIREBALL, false),
        (M::WHITE_UNICORN, K::RUBY, true),
        (M::WHITE_UNICORN, K::ROCK, false),
        (M::WHITE_UNICORN, K::WORTHLESS_RED_GLASS, false),
        (M::HILL_GIANT, K::BOULDER, true),
        (M::HILL_GIANT, K::RUBY, true),
        (M::GRAY_DRAGON, K::SPE_FIREBALL, true),
        (M::GRAY_DRAGON, K::RIN_CONFLICT, true),
        (M::GELATINOUS_CUBE, K::CHEST, true),
        (M::GELATINOUS_CUBE, K::BOULDER, false),
        (M::GELATINOUS_CUBE, K::HEAVY_IRON_BALL, false),
    ] {
        assert_eq!(likes(&mut w, species, kind), takes, "{species:?} {kind:?}");
    }
    w.current_branch = BranchId::Sokoban;
    // the pit that is left keeps Sokoban's rules (trap.c maybe_finish_sokoban)
    assert!(w.maketrap(at(5, 5), TrapType::Pit, &mut Vec::new()));
    assert!(!likes(&mut w, M::HILL_GIANT, K::BOULDER));
}

#[test]
fn a_loaded_or_tame_one_takes_less() {
    // monmove.c:1004, 1010-1030; pctload 75, 85, 95
    let mut w = room();
    let dwarf = spawn(&mut w, M::DWARF, at(10, 10));
    let dagger = drop_at(&mut w, at(12, 10), K::DAGGER);
    let gold = drop_at(&mut w, at(12, 10), K::GOLD_PIECE);
    let ruby = drop_at(&mut w, at(12, 10), K::RUBY);
    let load = give(&mut w, dwarf, K::ARROW);
    let max = nethacked_sim::monmove::carry::max_mon_load(
        w.ruleset.monster_by_id(M::DWARF).expect("a dwarf"),
    ) as u32;
    for (percent, takes) in [
        (74, [true, true, true]),
        (76, [false, true, true]),
        (86, [false, true, false]),
        (96, [false, false, false]),
    ] {
        // an arrow weighs 1
        w.arena.items[load].quantity = (max * percent).div_ceil(100);
        let r = [dagger, gold, ruby].map(|o| w.mon_would_take_item(dwarf, o));
        assert_eq!(r, takes, "{percent}");
    }
    w.arena.destroy_item(load);
    w.arena.items[dagger].buc = Buc::Cursed;
    assert!(w.mon_would_take_item(dwarf, dagger));
    w.arena.actors[dwarf].tameness = 5;
    assert!(!w.mon_would_take_item(dwarf, dagger));
}

#[test]
fn who_eats_a_corpse_where_it_lies() {
    // monmove.c:1046-1058
    let mut w = room();
    let corpse = drop_at(&mut w, at(12, 10), K::CORPSE);
    of(&mut w, corpse, "JACKAL");
    let ghoul = spawn(&mut w, M::GHOUL, at(10, 10));
    let orc = spawn(&mut w, M::HILL_ORC, at(10, 10));
    assert!(w.mon_would_consume_item(ghoul, corpse));
    assert!(!w.mon_would_consume_item(orc, corpse));
    of(&mut w, corpse, "COCKATRICE");
    assert!(!w.mon_would_consume_item(ghoul, corpse));
}

// muse.c searches_for_item

/// Whether `species` has a use for an object of `kind` after `change`.
fn uses(species: M, kind: K, change: impl Fn(&mut SimulationWorld, ActorId, ItemId)) -> bool {
    let mut w = room();
    let m = spawn(&mut w, species, at(10, 10));
    let o = drop_at(&mut w, at(12, 10), kind);
    w.arena.items[o].enchantment = 1;
    change(&mut w, m, o);
    w.searches_for_item(m, o)
}

#[test]
fn what_a_monster_has_a_use_for() {
    // muse.c:2706-2792
    let (orc, dog) = (M::HILL_ORC, M::JACKAL);
    for (species, kind, use_) in [
        (orc, K::WAN_DIGGING, true),
        (dog, K::WAN_DIGGING, false),
        (M::HUMAN_ZOMBIE, K::WAN_DIGGING, false),
        (M::GHOST, K::WAN_DIGGING, false),
        (M::FLOATING_EYE, K::WAN_DIGGING, false),
        (orc, K::WAN_POLYMORPH, true),
        (M::ETTIN, K::WAN_POLYMORPH, false),
        (orc, K::WAN_FIRE, true),
        (orc, K::WAN_STRIKING, true),
        (orc, K::WAN_UNDEAD_TURNING, true),
        (orc, K::WAN_TELEPORTATION, true),
        (orc, K::WAN_CREATE_MONSTER, true),
        (orc, K::WAN_LIGHT, false),
        (orc, K::WAN_MAKE_INVISIBLE, true),
        (M::UMBER_HULK, K::WAN_MAKE_INVISIBLE, false),
        (orc, K::POT_INVISIBILITY, true),
        (orc, K::POT_SPEED, true),
        (orc, K::WAN_SPEED_MONSTER, true),
        (orc, K::POT_HEALING, true),
        (orc, K::POT_EXTRA_HEALING, true),
        (orc, K::POT_FULL_HEALING, true),
        (orc, K::POT_POLYMORPH, true),
        (orc, K::POT_GAIN_LEVEL, true),
        (orc, K::POT_PARALYSIS, true),
        (orc, K::POT_SLEEPING, true),
        (orc, K::POT_ACID, true),
        (orc, K::POT_CONFUSION, true),
        (orc, K::POT_BLINDNESS, true),
        (M::UMBER_HULK, K::POT_BLINDNESS, false),
        (orc, K::POT_WATER, false),
        (orc, K::SCR_TELEPORTATION, true),
        (orc, K::SCR_CREATE_MONSTER, true),
        (orc, K::SCR_EARTH, true),
        (orc, K::SCR_FIRE, true),
        (orc, K::SCR_LIGHT, false),
        (orc, K::AMULET_OF_LIFE_SAVING, true),
        (M::VAMPIRE, K::AMULET_OF_LIFE_SAVING, false),
        (orc, K::AMULET_OF_REFLECTION, true),
        (orc, K::AMULET_OF_GUARDING, true),
        (orc, K::AMULET_OF_ESP, false),
        (M::DWARF, K::PICK_AXE, true),
        (orc, K::PICK_AXE, false),
        (orc, K::UNICORN_HORN, true),
        (M::KI_RIN, K::UNICORN_HORN, false),
        (orc, K::FROST_HORN, true),
        (orc, K::FIRE_HORN, true),
        (orc, K::CHEST, true),
        (orc, K::SACK, true),
        (orc, K::EXPENSIVE_CAMERA, true),
        (orc, K::TIN_WHISTLE, false),
        (orc, K::APPLE, false),
        (orc, K::DAGGER, false),
    ] {
        assert_eq!(
            uses(species, kind, |_, _, _| ()),
            use_,
            "{species:?} {kind:?}"
        );
    }
}

#[test]
fn what_spoils_the_use() {
    // muse.c:2714, 2723-2727, 2730, 2762-2772
    let orc = M::HILL_ORC;
    for kind in [
        K::WAN_DIGGING,
        K::FROST_HORN,
        K::FIRE_HORN,
        K::EXPENSIVE_CAMERA,
    ] {
        assert!(!uses(orc, kind, |w, _, o| w.arena.items[o].enchantment = 0));
    }
    let minvis = |w: &mut SimulationWorld, m: ActorId, _| w.arena.actors[m].mon.minvis = true;
    assert!(!uses(orc, K::POT_INVISIBILITY, minvis));
    let blocked = |w: &mut SimulationWorld, m: ActorId, _| w.arena.actors[m].mon.invis_blkd = true;
    assert!(!uses(orc, K::WAN_MAKE_INVISIBLE, blocked));
    let fast = |w: &mut SimulationWorld, m: ActorId, _| {
        w.arena.actors[m].mon.mspeed = nethacked_arena::MSpeed::Fast;
    };
    assert!(!uses(orc, K::POT_SPEED, fast));
    let cursed =
        |w: &mut SimulationWorld, _: ActorId, o: ItemId| w.arena.items[o].buc = Buc::Cursed;
    assert!(!uses(orc, K::UNICORN_HORN, cursed));
    assert!(!uses(orc, K::BAG_OF_HOLDING, cursed) && uses(orc, K::SACK, cursed));
    let locked = |w: &mut SimulationWorld, _: ActorId, o: ItemId| w.arena.items[o].locked = true;
    assert!(!uses(orc, K::CHEST, locked));
    // on its own square, with a scroll that scares it
    let scared = |w: &mut SimulationWorld, m: ActorId, _: ItemId| {
        w.arena.actors[m].coord = at(12, 10);
        drop_at(w, at(12, 10), K::SCR_SCARE_MONSTER);
    };
    assert!(!uses(orc, K::POT_HEALING, scared));
}

#[test]
fn food_against_stoning() {
    // muse.c:2774-2788, 2985-3027
    let orc = M::HILL_ORC;
    let gloves = |w: &mut SimulationWorld, m: ActorId| {
        w.arena.actors[m].mon.misc_worn_check = WornMask::W_ARMG.bits();
    };
    let lizard = |w: &mut SimulationWorld, _: ActorId, o: ItemId| of(w, o, "LIZARD");
    let acid = |w: &mut SimulationWorld, _: ActorId, o: ItemId| of(w, o, "ACID_BLOB");
    let newt = |w: &mut SimulationWorld, _: ActorId, o: ItemId| of(w, o, "NEWT");
    let rooster = |w: &mut SimulationWorld, _: ActorId, o: ItemId| of(w, o, "COCKATRICE");
    assert!(uses(orc, K::CORPSE, lizard) && uses(orc, K::CORPSE, acid));
    assert!(!uses(orc, K::CORPSE, newt) && !uses(orc, K::CORPSE, rooster));
    assert!(!uses(M::XORN, K::CORPSE, lizard), "resists stoning");
    assert!(uses(orc, K::CORPSE, |w, m, o| {
        gloves(w, m);
        rooster(w, m, o);
    }));
    assert!(uses(orc, K::EGG, rooster) && !uses(orc, K::EGG, newt));
    // a tin, with something to open it
    assert!(!uses(orc, K::TIN, lizard));
    for (kind, opens) in [
        (K::TIN_OPENER, true),
        (K::DAGGER, true),
        (K::KNIFE, true),
        (K::LONG_SWORD, false),
    ] {
        let tin = |w: &mut SimulationWorld, m: ActorId, o: ItemId| {
            give(w, m, kind);
            lizard(w, m, o);
        };
        assert_eq!(uses(orc, K::TIN, tin), opens, "{kind:?}");
    }
    let stuck = |w: &mut SimulationWorld, m: ActorId, o: ItemId| {
        give(w, m, K::TIN_OPENER);
        let sword = give(w, m, K::LONG_SWORD);
        w.arena.items[sword].buc = Buc::Cursed;
        w.arena.items[sword].obj.owornmask = WornMask::W_WEP.bits();
        w.arena.actors[m].mon.mw = Some(sword);
        lizard(w, m, o);
    };
    assert!(!uses(orc, K::TIN, stuck), "a cursed weapon in its hand");
}
