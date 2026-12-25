//! Card Y3 of M7c: what the markers of M7 still left out of play.

use nethacked_arena::{ActorId, ActorRecord, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::{ActionAst, Buc, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{Coord, Direction, Tile};

#[path = "support/asked.rs"]
mod asked;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, lines};
use asked::answer;
use walk::{at, spawn};

fn has(said: &[String], line: &str) -> bool {
    said.iter().any(|l| l == line)
}

/// The hero under water at (10, 5), with water to her east.
fn under_water() -> SimulationWorld {
    let mut w = hero();
    let here = w.hero_coord();
    assert_eq!(here, at(10, 5));
    for x in 10..13 {
        w.level.set_tile(at(x, 5), Tile::Pool);
    }
    w.plight.uinwater = true;
    w
}

/// One round of `mon`, which takes the hero to be at `guess`.
fn round(w: &mut SimulationWorld, mon: ActorId, guess: (i16, i16)) -> Vec<String> {
    let m = &mut w.arena.actors[mon].mon;
    (m.mux, m.muy) = guess;
    let mut events = Vec::new();
    assert!(!w.mattacku(mon, &mut events));
    lines(&events)
}

// C: mhitu.c mattacku: `Underwater && !is_swimmer(mtmp->data)`
#[test]
fn only_a_swimmer_attacks_the_hero_under_water() {
    let mut w = under_water();
    let jackal = spawn(&mut w, M::JACKAL, at(11, 5));
    let before = w.clone().rn2(1 << 20);
    assert!(round(&mut w, jackal, (10, 5)).is_empty());
    assert_eq!(w.rn2(1 << 20), before, "no roll is made");
}

// C: mhitu.c wildmiss: usubmerged
#[test]
fn an_eel_is_fooled_by_the_water() {
    let mut w = under_water();
    let eel = spawn(&mut w, M::GIANT_EEL, at(11, 5));
    let said = round(&mut w, eel, (10, 4));
    assert_eq!(
        said,
        ["The giant eel is fooled by water reflections and misses!"]
    );
}

// C: apply.c flip_coin: Underwater
#[test]
fn a_coin_flipped_under_water_tumbles_away() {
    let mut w = under_water();
    w.player_gold = 2;
    let flip = ActionAst::Gold(nethacked_sim::GoldUse::Flip);
    let said = act(&mut w, flip);
    assert!(has(&said, "It tumbles away."), "{said:?}");
    assert_eq!(w.player_gold, 1);
}

// C: dothrow.c throw_gold: `u.dz < 0 && !Underwater`
#[test]
fn gold_thrown_up_under_water_does_not_reach_the_ceiling() {
    let mut w = under_water();
    w.player_gold = 5;
    let said = act(
        &mut w,
        ActionAst::Gold(nethacked_sim::GoldUse::Throw {
            count: None,
            dir: Some(Direction::Up),
        }),
    );
    assert!(!said.iter().any(|l| l.contains("ceiling")), "{said:?}");
}

/// The corpse of a dead `species` at `c`, with its timer.
fn corpse(w: &mut SimulationWorld, species: M, c: Coord) -> ItemId {
    let dead = spawn(w, species, c);
    let body = w.make_corpse(dead, &mut Vec::new()).expect("a corpse");
    w.arena.actors.remove(dead);
    body
}

/// The turns to come until `id` revives.
fn revives_in(w: &SimulationWorld, id: ItemId) -> Option<u64> {
    let timer = w.object_timers.entries().iter().find(|t| {
        t.target == ObjectTimerTarget::Active(id) && t.kind == ObjectTimerKind::ReviveMonster
    })?;
    Some(timer.due - w.scheduler.turn)
}

fn living(w: &SimulationWorld, species: M) -> Option<ActorId> {
    let is = |a: &ActorRecord| w.ruleset.monster_for_actor(a).and_then(|d| d.id) == Some(species);
    let mut all = w.arena.actors.iter();
    all.find(|(_, a)| !a.is_dead && is(a)).map(|(id, _)| id)
}

// C: mkobj.c start_corpse_timeout, do.c revive_mon
#[test]
fn a_rider_rises_from_his_corpse_and_bumps_who_stands_on_it() {
    let mut w = hero();
    let body = corpse(&mut w, M::FAMINE, at(13, 5));
    let due = revives_in(&w, body).expect("a Rider's timer");
    assert!((12..=67).contains(&due), "{due}");
    let newt = spawn(&mut w, M::NEWT, at(13, 5));
    w.scheduler.turn += due - 1;
    let said = act(&mut w, ActionAst::Wait);
    let famine = living(&w, M::FAMINE).expect("he rises");
    assert_eq!(w.arena.actors[famine].coord, at(13, 5));
    assert_ne!(w.arena.actors[newt].coord, at(13, 5));
    let rises = "Famine rises from the dead in a ring of withered crops!";
    assert!(has(&said, rises), "{said:?}");
}

// C: do.c revive_mon: `is_rider(mptr) && rn2(99)`
#[test]
fn a_rider_who_did_not_rise_tries_again() {
    let mut w = hero();
    let body = corpse(&mut w, M::DEATH, at(13, 5));
    let due = revives_in(&w, body).unwrap();
    w.arena.items[body].corpse_no_revive = true;
    w.scheduler.turn += due - 1;
    act(&mut w, ActionAst::Wait);
    assert!(living(&w, M::DEATH).is_none());
    let next = revives_in(&w, body).expect("a next try");
    assert!((3..=67).contains(&next), "{next}");
}

// C: mon.c meatobj, meatcorpse: revive_corpse
#[test]
fn the_corpse_of_a_rider_rises_under_the_monster_that_would_eat_it() {
    for eater in [M::GELATINOUS_CUBE, M::PURPLE_WORM] {
        let mut w = hero();
        corpse(&mut w, M::PESTILENCE, at(13, 5));
        let mon = spawn(&mut w, eater, at(13, 5));
        let mut events = Vec::new();
        let ate = match eater {
            M::PURPLE_WORM => w.meatcorpse(mon, &mut events),
            _ => w.meatobj(mon, &mut events),
        };
        assert_eq!(ate, nethacked_sim::mgear::EatResult::Nothing);
        assert!(living(&w, M::PESTILENCE).is_some(), "{:?}", lines(&events));
        assert!(w.arena.items_at_floor(at(13, 5)).is_empty());
    }
}

// C: invent.c mergable: has_omid
#[test]
fn a_corpse_that_knows_whose_it_is_joins_no_other() {
    let mut w = hero();
    let one = corpse(&mut w, M::NEWT, at(13, 5));
    let other = corpse(&mut w, M::NEWT, at(14, 5));
    w.arena.items[one].enchantment = w.arena.items[other].enchantment; // the sex
    assert!(w.mergable(one, other));
    w.arena.items[one].obj.omid = Some(7);
    assert!(!w.mergable(one, other) && !w.mergable(other, one));
}

/// A glob of black pudding of `weight` at `c`.
fn glob(w: &mut SimulationWorld, weight: u32, c: Coord) -> ItemId {
    let id = walk::drop_at(w, c, K::GLOB_OF_BLACK_PUDDING);
    let item = &mut w.arena.items[id];
    (item.weight, item.quantity) = (weight, 1);
    id
}

// C: invent.c merged: pudding_merge_message, obj_absorb
#[test]
fn a_glob_picked_up_melts_into_the_one_in_the_pack() {
    let mut w = hero();
    let here = w.hero_coord();
    let kept = glob(&mut w, 40, here);
    w.arena
        .set_location(kept, ItemLocation::CarriedBy(w.player_id));
    glob(&mut w, 20, here);
    let said = act(&mut w, ActionAst::PickUp);
    let line = "The globs of black pudding coalesce inside your pack.";
    assert!(has(&said, line), "{said:?}");
    let left = &w.arena.items[kept];
    assert_eq!((left.weight, left.quantity), (60, 1));
    assert!(w.arena.items_at_floor(here).is_empty());
    assert_eq!(w.invent().len(), 1);
}

// C: invent.c mergable: `obj->globby`, whatever they were bitten or known
#[test]
fn a_dropped_glob_melts_into_one_that_was_bitten() {
    let mut w = hero();
    let here = w.hero_coord();
    let bitten = glob(&mut w, 40, here);
    w.arena.items[bitten].obj.oeaten = 30;
    let fresh = glob(&mut w, 20, here);
    w.arena
        .set_location(fresh, ItemLocation::CarriedBy(w.player_id));
    let index = w.invent().iter().position(|&i| i == fresh).unwrap();
    let said = act(&mut w, ActionAst::Drop(index));
    let pile = w.arena.items_at_floor(here);
    assert_eq!(pile.len(), 1, "{said:?}");
    assert_eq!(w.arena.items[pile[0]].obj.oeaten, 50);
}

/// Schroedinger's box under the hero, with the cat's corpse in it.
fn cat_box(w: &mut SimulationWorld) -> ItemId {
    let here = w.hero_coord();
    let bx = walk::drop_at(w, here, K::LARGE_BOX);
    let cat = corpse(w, M::HOUSECAT, here);
    w.cancel_object_timers(ObjectTimerTarget::Active(cat));
    w.arena.set_location(cat, ItemLocation::InContainer(bx));
    let item = &mut w.arena.items[bx];
    (item.enchantment, item.locked, item.trapped) = (1, false, false);
    bx
}

// C: pickup.c observe_quantum_cat, by use_container and tipcontainer_checks
#[test]
fn the_cat_in_the_box_lives_or_is_dead_once_the_box_is_open() {
    for action in [ActionAst::Loot, ActionAst::Tip] {
        let (mut alive, mut dead) = (0, 0);
        for seed in 0..12 {
            let mut w = hero();
            let bx = cat_box(&mut w);
            one_hero::dice(&mut w, seed);
            let exp = w.progress.exp;
            let mut said = act(&mut w, action.clone());
            if action == ActionAst::Tip {
                said.extend(answer(&mut w, Reply::Yes)); // "tip it?"
                let rows = w.pending_question().map(|q| q.rows).unwrap_or_default();
                if let Some(floor) = rows.iter().position(|r| r.letter == '-') {
                    said.extend(answer(&mut w, Reply::Picks(vec![(floor, 0)])));
                }
            }
            let gained = w.progress.exp - exp;
            assert_eq!(w.arena.items[bx].enchantment, 0);
            if let Some(cat) = living(&w, M::HOUSECAT) {
                alive += 1;
                let line = "The housecat inside the box is still alive!";
                assert!(has(&said, line), "{said:?}");
                let cat = &w.arena.actors[cat];
                assert!(cat.is_peaceful);
                assert_eq!(cat.mon.mgivenname.as_deref(), Some("Schroedinger's Cat"));
                assert!(w.arena.items_in_container(bx).is_empty());
                assert_eq!(
                    said.iter().any(|l| l.ends_with("box is now empty.")),
                    action == ActionAst::Tip,
                    "{said:?}"
                );
                assert_eq!(gained, 10);
            } else {
                dead += 1;
                let line = "The housecat inside the box is dead!";
                assert!(has(&said, line), "{said:?}");
                assert_eq!(gained, 20);
                let timers = w.object_timers.entries();
                assert!(timers.iter().any(|t| t.kind == ObjectTimerKind::RotCorpse));
            }
        }
        assert!(alive > 0 && dead > 0, "{alive} {dead}");
    }
}

/// The hero wields the burning Sunsword, or wears burning gold scales.
fn shining(armor: bool) -> SimulationWorld {
    let mut w = hero();
    let (kind, slot) = match armor {
        true => (K::GOLD_DRAGON_SCALES, WornMask::W_ARM),
        false => (K::ART_SUNSWORD, WornMask::W_WEP),
    };
    let light = carry_spe(&mut w, kind, Buc::Uncursed, 0);
    w.setworn(Some(light), slot);
    w.arena.items[light].obj.lamplit = true;
    w
}

// C: monmove.c flees_light, by distfleeck and monflee
#[test]
fn a_gremlin_flees_the_light_of_sunsword_and_of_gold_scales() {
    for (armor, light) in [
        (false, "Sunsword"),
        (true, "your set of gold dragon scales"),
    ] {
        let (mut brave, mut said) = (0, Vec::new());
        for seed in 0..60 {
            let mut w = shining(armor);
            let gremlin = spawn(&mut w, M::GREMLIN, at(11, 5));
            let m = &mut w.arena.actors[gremlin].mon;
            (m.mux, m.muy) = (10, 5);
            w.vision_recalc();
            one_hero::dice(&mut w, seed);
            let mut events = Vec::new();
            let reach = w.distfleeck(gremlin, &mut events);
            assert_eq!(reach.scared, w.arena.actors[gremlin].is_fleeing);
            brave += usize::from(!reach.scared);
            said.extend(lines(&events));
        }
        assert!((1..30).contains(&brave), "one in five is brave: {brave}");
        let flees = format!("The gremlin flees from the painful light of {light}.");
        assert!(
            has(&said, &flees) && has(&said, "\"Bright light!\""),
            "{said:?}"
        );
        assert!(!said.iter().any(|l| l.contains("turns to flee")));
    }
    // a hero without such a light scares none
    let mut w = hero();
    let gremlin = spawn(&mut w, M::GREMLIN, at(11, 5));
    assert!((0..20).all(|_| !w.distfleeck(gremlin, &mut Vec::new()).scared));
}

// C: allmain.c moveloop_core: `u.umovement` stays below zero while a monster asks
#[test]
fn a_monsters_question_does_not_forgive_what_the_hero_owes() {
    let after = |energy: u32| {
        let mut w = hero();
        w.player_gold = 1000;
        let demon = spawn(&mut w, M::ASMODEUS, at(11, 5));
        w.arena.actors[demon].is_peaceful = true;
        // who greets her is no more the covetous one that comes and goes
        for _ in 0..20 {
            w.arena.actors[demon].mon.mstrategy = 0;
            w.arena.actors[demon].movement = 12;
            w.scheduler.hero_energy = energy;
            act(&mut w, ActionAst::Wait);
            if w.monster_asks() {
                break;
            }
        }
        assert!(w.monster_asks());
        answer(&mut w, Reply::Text("1000".into()));
        w.scheduler.hero_energy
    };
    // the 7 she owed are paid by the energy of one more turn
    assert_eq!((after(12), after(5)), (12, 5 + 12));
}
