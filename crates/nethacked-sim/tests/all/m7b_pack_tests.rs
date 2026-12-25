//! M7b Y1: the pack of a monster on its way to another level (GR30-7): its
//! timers go on, a lamp in it burns, what is used up is gone (timeout.c
//! mon_is_local, obj_is_local; dog.c discard_migrations).

use nethacked_arena::{ActorId, CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Ruleset};
use nethacked_sim::ObjectTimerTarget as Target;
use nethacked_sim::{ActionAst, GameEvent, ObjectTimer, ObjectTimerKind, SimulationWorld};

#[allow(dead_code)]
#[path = "support/bill.rs"]
mod support_bill;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/walk.rs"]
mod walk;
use walk::{at, give, room, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn loaded(w: &SimulationWorld) -> SimulationWorld {
    let saved = w.to_save_json().expect("save");
    SimulationWorld::from_save_json(&saved, Ruleset::vanilla(), &w.ruleset_ref).expect("load")
}

fn timers(w: &SimulationWorld) -> Vec<ObjectTimer> {
    w.object_timers.entries().to_vec()
}

fn timer_of(w: &SimulationWorld, obj: ItemId) -> Option<ObjectTimer> {
    let is = |t: &ObjectTimer| t.target == Target::Active(obj);
    timers(w).into_iter().find(is)
}

fn wait(w: &mut SimulationWorld, turns: usize) {
    for _ in 0..turns {
        w.step_player_action(ActionAst::Wait);
    }
}

/// The hero alone, a gnome in sight, and a candle she lit in its pack: it has
/// `fuel` turns to burn.
fn gnome_with_a_lit_candle(fuel: i64) -> (SimulationWorld, ActorId, ItemId) {
    let mut w = room();
    w.moveloop.debug_mongen = true;
    let gnome = spawn(&mut w, M::GNOME, at(25, 12));
    w.arena.actors[gnome].mon.m_id = 901;
    let candle = lit_candle(&mut w, fuel);
    w.arena.items[candle].location = ItemLocation::CarriedBy(gnome);
    (w, gnome, candle)
}

fn lit_candle(w: &mut SimulationWorld, fuel: i64) -> ItemId {
    let her = w.player_id;
    let candle = give(w, her, K::TALLOW_CANDLE);
    w.arena.items[candle].obj.age = fuel;
    let idx = w.invent().iter().position(|&i| i == candle);
    w.step_player_action(ActionAst::Apply(idx.expect("in her pack")));
    assert!(w.arena.items[candle].obj.lamplit);
    candle
}

/// `mon` falls to the level below.
fn falls(w: &mut SimulationWorld, mon: ActorId) {
    let below = (w.current_branch, w.depth + 1);
    w.migrate_to_level(mon, below, (0, None), &mut Vec::new());
    assert_eq!(w.migrating.len(), 1);
}

/// The hero follows; the gnome of [`gnome_with_a_lit_candle`] there.
fn she_follows(w: &mut SimulationWorld) -> ActorId {
    let here = w.hero_coord();
    support_made::stairs_at(w, here, false);
    w.level.stairs_down = here;
    w.step_player_action(ActionAst::Descend);
    assert!(w.migrating.is_empty());
    let all = w.fmon();
    let gnome = all.into_iter().find(|&m| w.arena.actors[m].mon.m_id == 901);
    gnome.expect("the gnome arrived")
}

/// timeout.c mon_is_local: the timer of a candle that goes to another level
/// keeps its place among those of the same turn, over a save too; the candle
/// arrives lit, and she can snuff it out.
#[test]
fn a_candle_burns_on_in_the_pack_of_a_migrant() {
    let (mut w, gnome, candle) = gnome_with_a_lit_candle(400);
    let due = timer_of(&w, candle).expect("it burns").due;
    let delay = due - w.scheduler.turn;
    let her = w.player_id;
    for _ in 0..2 {
        let egg = give(&mut w, her, K::EGG);
        w.start_object_timer(Target::Active(egg), ObjectTimerKind::HatchEgg, delay)
            .expect("a timer");
    }
    let before = timers(&w);
    assert_eq!(before.len(), 3);
    falls(&mut w, gnome);
    assert_eq!(timers(&w), before);
    // restore.c restore_timers puts each before those of its turn
    let mut w = loaded(&w);
    let before: Vec<_> = before.into_iter().rev().collect();
    assert_eq!(timers(&w), before);
    wait(&mut w, 3);
    assert_eq!(timers(&w), before);

    let gnome = she_follows(&mut w);
    assert_eq!(timers(&w), before);
    let has = w.arena.items_carried_by(gnome);
    assert!(has.contains(&candle), "{has:?}");
    assert!(w.arena.items[candle].obj.lamplit);

    w.arena.items[candle].location = ItemLocation::CarriedBy(w.player_id);
    let idx = w.invent().iter().position(|&i| i == candle);
    w.step_player_action(ActionAst::Apply(idx.expect("in her pack")));
    let item = &w.arena.items[candle];
    assert!(!item.obj.lamplit && item.obj.age > 300, "{}", item.obj.age);
    assert_eq!(timer_of(&w, candle), None);
}

/// timeout.c burn_object: a candle burns down on the way; nobody sees it.
#[test]
fn a_candle_burns_out_on_the_way() {
    let (mut w, gnome, candle) = gnome_with_a_lit_candle(20);
    let knife = give(&mut w, gnome, K::KNIFE);
    falls(&mut w, gnome);
    assert_eq!(w.migrating[0].pack.len(), 2);
    let mut lines = Vec::new();
    for _ in 0..25 {
        lines.extend(w.step_player_action(ActionAst::Wait));
    }
    let told =
        |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text.contains("candle"));
    assert!(!lines.iter().any(told), "{lines:?}");
    assert!(!w.arena.items.contains_key(candle));
    assert_eq!(w.migrating[0].pack, [knife]);
    assert_eq!(timers(&w), []);
    let gnome = she_follows(&mut w);
    assert_eq!(w.arena.items_carried_by(gnome), [knife]);
}

/// dig.c rot_corpse and timeout.c hatch_egg of what is on no level: the corpse
/// is gone, the egg stays an egg and its timer is spent.
#[test]
fn a_corpse_rots_and_an_egg_does_not_hatch_on_the_way() {
    let mut w = room();
    w.moveloop.debug_mongen = true;
    let gnome = spawn(&mut w, M::GNOME, at(25, 12));
    w.arena.actors[gnome].mon.m_id = 901;
    let corpse = give(&mut w, gnome, K::CORPSE);
    let egg = give(&mut w, gnome, K::EGG);
    for (obj, name) in [(corpse, "NEWT"), (egg, "COCKATRICE")] {
        let item = &mut w.arena.items[obj];
        item.corpse_species = Some(CorpseSpecies::Vanilla(name.into()));
    }
    for (obj, kind) in [
        (corpse, ObjectTimerKind::RotCorpse),
        (egg, ObjectTimerKind::HatchEgg),
    ] {
        w.start_object_timer(Target::Active(obj), kind, 4)
            .expect("a timer");
    }
    falls(&mut w, gnome);
    let mut w = loaded(&w);
    wait(&mut w, 6);
    assert_eq!(timers(&w), []);
    assert_eq!(w.migrating[0].pack, [egg]);
    assert_eq!(w.fmon(), [], "no cockatrice here");
    let gnome = she_follows(&mut w);
    assert_eq!(w.arena.items_carried_by(gnome), [egg]);
}

/// What lies in a box goes along in it, with its timers.
#[test]
fn a_box_goes_with_a_migrant_and_keeps_what_is_in_it() {
    let mut w = room();
    let gnome = spawn(&mut w, M::GNOME, at(25, 12));
    w.arena.actors[gnome].mon.m_id = 901;
    let sack = give(&mut w, gnome, K::SACK);
    let egg = give(&mut w, gnome, K::EGG);
    w.arena.items[egg].location = ItemLocation::InContainer(sack);
    w.start_object_timer(Target::Active(egg), ObjectTimerKind::HatchEgg, 90)
        .expect("a timer");
    falls(&mut w, gnome);
    assert_eq!(w.migrating[0].pack, [sack]);
    let gnome = she_follows(&mut w);
    assert_eq!(w.arena.items_carried_by(gnome), [sack]);
    assert_eq!(w.arena.items_in_container(sack), [egg]);
    assert!(timer_of(&w, egg).is_some());
}

/// dog.c discard_migrations: into the endgame nothing of those left behind
/// goes on, neither an object nor its timer.
#[test]
fn the_packs_of_those_left_behind_are_gone() {
    let (mut w, gnome, candle) = gnome_with_a_lit_candle(400);
    falls(&mut w, gnome);
    w.discard_migrations();
    assert!(w.migrating.is_empty());
    assert!(!w.arena.items.contains_key(candle));
    assert_eq!(timers(&w), []);
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
}

/// shk.c setpaid, find_oid: what a migrant carries off is found by its number
/// and is paid with the rest.
#[test]
fn what_a_migrant_carries_off_is_paid_with_the_rest() {
    let mut w = room();
    let shk = support_bill::shopkeeper(&mut w, at(21, 10));
    support_bill::in_shop(&mut w, shk);
    let gnome = spawn(&mut w, M::GNOME, at(25, 12));
    let ring = give(&mut w, gnome, K::RIN_HUNGER);
    support_bill::on_bill(&mut w, shk, ring, 100);
    falls(&mut w, gnome);
    assert_eq!(w.find_oid(w.arena.items[ring].obj.o_id), Some(ring));
    w.setpaid(shk, &mut Vec::new());
    assert!(!w.arena.items[ring].obj.unpaid);
}
