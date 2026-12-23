//! E2: the hero inside an engulfer or held, in her own commands (C detect.c
//! `dosearch0`; hack.c `pickup_checks`; do.c `drop`, `dropz`,
//! `engulfer_digests_food`, `u_stuck_cannot_go`; dothrow.c `throw_gold`,
//! `throwit`, `thitmonst`; trap.c `float_up`, `float_down`), and a gas spore
//! that bursts inside its engulfer (mon.c `corpse_chance`, F167).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, Buc, GameEvent, GoldUse, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType, Direction, ItemClass, RingHand};

use walk::{at, give, room, spawn, HERO};

fn lines(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn said(events: &[GameEvent], line: &str) -> bool {
    lines(events).iter().any(|l| l == line)
}

/// The lit room of `walk`, the hero strong enough to stay a while inside
/// `species`, which has just engulfed her.
fn inside(species: M) -> (SimulationWorld, ActorId) {
    let mut w = room();
    w.vision_recalc();
    let here = w.hero_coord();
    let mon = spawn(&mut w, species, here);
    w.set_ustuck(Some(mon));
    w.plight.uswallow = true;
    w.plight.uswldtim = 20;
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (200, 200);
    (w, mon)
}

/// An object in the hero's pack, seen and not known.
fn carry(w: &mut SimulationWorld, kind: K) -> ItemId {
    let mut rec = create_item_record(kind, ItemLocation::CarriedBy(w.player_id), Buc::Uncursed);
    (rec.obj.known, rec.obj.bknown, rec.obj.dknown) = (false, false, true);
    w.arena.spawn_item(rec)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn throw_east(w: &mut SimulationWorld, id: ItemId) -> Vec<GameEvent> {
    w.step_player_action(ActionAst::Throw {
        item: index(w, id),
        dir: Some(Direction::East),
        count: None,
        shotlimit: None,
    })
}

#[test]
fn a_swallowed_hero_searches_for_the_exit() {
    let (mut w, _) = inside(M::FOG_CLOUD);
    let events = w.step_player_action(ActionAst::Search);
    // C dosearch0, detect.c:2024
    assert!(
        said(&events, "What are you looking for?  The exit?"),
        "{:?}",
        lines(&events)
    );
}

#[test]
fn an_empty_engulfer_has_nothing_to_pick_up() {
    let (mut w, _) = inside(M::PURPLE_WORM);
    let events = w.step_player_action(ActionAst::PickUp);
    assert!(
        said(&events, "You pick up the purple worm's tongue."),
        "{:?}",
        lines(&events)
    );
    assert!(said(&events, "But it's kind of slimy, so you drop it."));
    let (mut w, _) = inside(M::FOG_CLOUD);
    let events = w.step_player_action(ActionAst::PickUp);
    let line = "You don't see anything in here to pick up.";
    assert!(said(&events, line), "{:?}", lines(&events));
}

#[test]
fn the_hero_picks_up_what_her_engulfer_carries() {
    let (mut w, fog) = inside(M::FOG_CLOUD);
    let dagger = give(&mut w, fog, K::DAGGER);
    let worn = give(&mut w, fog, K::AMULET_OF_STRANGULATION);
    w.arena.items[worn].obj.owornmask = nethacked_data::WornMask::W_AMUL.bits();
    let dagger_at = w.pickup_pile().iter().position(|&id| id == dagger).unwrap();
    let events = w.step_player_action(ActionAst::PickUpSome {
        picks: vec![(dagger_at, 0)],
    });
    let pid = w.player_id;
    assert_eq!(
        w.arena.items[dagger].location,
        ItemLocation::CarriedBy(pid),
        "{:?}",
        lines(&events)
    );
    // what it wears stays on it (pickup.c:1184-1188)
    let worn_at = w.pickup_pile().iter().position(|&id| id == worn).unwrap();
    let events = w.step_player_action(ActionAst::PickUpSome {
        picks: vec![(worn_at, 0)],
    });
    let refused = lines(&events);
    assert!(
        refused.iter().any(|l| l.starts_with("You can't pick ")),
        "{refused:?}"
    );
    assert_eq!(w.arena.items[worn].location, ItemLocation::CarriedBy(fog));
}

#[test]
fn a_drop_goes_into_the_engulfer() {
    let (mut w, fog) = inside(M::FOG_CLOUD);
    let dagger = carry(&mut w, K::DAGGER);
    let events = w.step_player_action(ActionAst::Drop(index(&w, dagger)));
    assert!(
        said(&events, "You drop a dagger into the fog cloud."),
        "{:?}",
        lines(&events)
    );
    assert_eq!(w.arena.items[dagger].location, ItemLocation::CarriedBy(fog));
}

#[test]
fn a_purple_worm_digests_the_meat_dropped_inside() {
    let (mut w, _) = inside(M::PURPLE_WORM);
    let meat = carry(&mut w, K::MEATBALL);
    let events = w.step_player_action(ActionAst::Drop(index(&w, meat)));
    let line = "You drop a meatball into the purple worm's stomach.";
    assert!(said(&events, line), "{:?}", lines(&events));
    // do.c:870
    assert!(
        said(&events, "The meatball is instantly digested!"),
        "{:?}",
        lines(&events)
    );
    assert!(w.arena.items.get(meat).is_none());
}

#[test]
fn thrown_gold_disappears_into_the_entrails() {
    let (mut w, worm) = inside(M::PURPLE_WORM);
    w.player_gold = 100;
    let events = w.step_player_action(ActionAst::Gold(GoldUse::Throw {
        count: Some(10),
        dir: Some(Direction::East),
    }));
    let line = "The gold disappears into the purple worm's entrails.";
    assert!(said(&events, line), "{:?}", lines(&events));
    let coins = w.minvent(worm).into_iter().map(|id| &w.arena.items[id]);
    let carried: u32 = coins
        .filter(|i| i.class == ItemClass::Coin)
        .map(|i| i.quantity)
        .sum();
    assert_eq!((carried, w.player_gold), (10, 90));
}

#[test]
fn a_thrown_towel_vanishes_into_the_currents() {
    let (mut w, fog) = inside(M::FOG_CLOUD);
    let towel = carry(&mut w, K::TOWEL);
    let events = throw_east(&mut w, towel);
    // dothrow.c:2298, a sure hit
    let line = "The towel vanishes into the fog cloud's currents.";
    assert!(said(&events, line), "{:?}", lines(&events));
    assert_eq!(w.arena.items[towel].location, ItemLocation::CarriedBy(fog));
}

#[test]
fn the_stairs_do_not_take_an_engulfed_or_held_hero() {
    let (mut w, _) = inside(M::FOG_CLOUD);
    assert!(!w.can_reach_floor(true));
    let here = w.hero_coord();
    support_made::stairs_at(&mut w, here, true);
    let events = w.step_player_action(ActionAst::Ascend);
    assert!(
        said(&events, "You are engulfed, and cannot go up."),
        "{:?}",
        lines(&events)
    );
    let (mut w, _) = inside(M::PURPLE_WORM);
    let events = w.step_player_action(ActionAst::Descend);
    assert!(
        said(&events, "You are swallowed, and cannot go down."),
        "{:?}",
        lines(&events)
    );
    let mut w = room();
    w.vision_recalc();
    let bear = spawn(&mut w, M::OWLBEAR, at(HERO.0 + 1, HERO.1));
    w.set_ustuck(Some(bear));
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (200, 200);
    assert!(!w.can_reach_floor(true), "its hug pins her arms");
    let events = w.step_player_action(ActionAst::Descend);
    let line = "You are being held, and cannot go down.";
    assert!(said(&events, line), "{:?}", lines(&events));
}

#[test]
fn levitation_starts_and_ends_inside_a_vortex() {
    let (mut w, _) = inside(M::FOG_CLOUD);
    let ring = carry(&mut w, K::RIN_LEVITATION);
    let events = w.step_player_action(ActionAst::PutOn {
        item: index(&w, ring),
        hand: Some(RingHand::Left),
    });
    assert!(
        said(&events, "You spiral up into the fog cloud."),
        "{:?}",
        lines(&events)
    );
    let events = w.step_player_action(ActionAst::Remove(index(&w, ring)));
    let line = "You float down, but you are still engulfed.";
    assert!(said(&events, line), "{:?}", lines(&events));
}

/// F167: a gas spore digested by a purple worm bursts inside it, and the
/// worm holds the blast (mon.c:3209-3229).
#[test]
fn a_gas_spore_bursts_inside_its_engulfer() {
    let mut w = room();
    w.vision_recalc();
    let worm = spawn(&mut w, M::PURPLE_WORM, at(HERO.0 + 3, HERO.1));
    let spore = spawn(&mut w, M::GAS_SPORE, at(HERO.0 + 4, HERO.1));
    let hp = 500;
    (w.arena.actors[worm].hp, w.arena.actors[worm].max_hp) = (hp, hp);
    let mattk = Attack {
        at: AttackType::Engulf,
        ad: DamageType::Digest,
        n: 1,
        d: 10,
    };
    let mut events = Vec::new();
    w.gulpmm(worm, &mattk, spore, &mut events);
    assert!(
        said(&events, "You hear an explosion."),
        "{:?}",
        lines(&events)
    );
    let line = "The purple worm seems to have indigestion.";
    assert!(said(&events, line), "{:?}", lines(&events));
    assert!(w.arena.actors[worm].hp < hp, "the blast hurts the worm");
    assert!(!lines(&events).iter().any(|l| l.contains("explodes")));
}
