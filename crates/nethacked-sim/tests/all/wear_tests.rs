//! M3 S3: wearing and taking off armor (C do_wear.c `dowear`, `dotakeoff`,
//! `doddoremarm`, `canwearobj`, `accessory_or_armor_on`,
//! `armor_or_accessory_off`, `armoroff`, the `_on`/`_off` callbacks), at the
//! public API, and the `wear-plate` and `wear-cursed` traces replayed.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{CharacterConfig, ItemKindId as K, Prop, RaceId, RoleId};
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::{ActionAst, Attr, Buc, GameEvent, SimulationWorld, ALL_WORN};
use nethacked_sim::{Coord, Gender, Tile};
use nethacked_types::{Alignment, Locale};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A Valkyrie alone with nothing worn or wielded, on C's draws from a seed.
fn naked() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(11, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    w.find_ac();
    one_hero::dice(&mut w, 11);
    w
}

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w.ruleset.create_item_record_by_id(kind, at, buc).unwrap();
    w.arena.spawn_item(item)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn helpless(w: &SimulationWorld) -> u32 {
    w.hero.afflictions.transient.helpless
}

/// `W` (or `T`), then waits while the hero is busy: every event.
fn act_and_finish(w: &mut SimulationWorld, action: ActionAst) -> Vec<GameEvent> {
    let mut events = w.step_player_action(action);
    while helpless(w) > 0 {
        events.extend(w.step_player_action(ActionAst::Wait));
    }
    events
}

fn wear(w: &mut SimulationWorld, id: ItemId) -> Vec<GameEvent> {
    let idx = index(w, id);
    act_and_finish(w, ActionAst::Wear(idx))
}

fn remove_it(w: &mut SimulationWorld, id: ItemId) -> Vec<GameEvent> {
    let idx = index(w, id);
    act_and_finish(w, ActionAst::Remove(idx))
}

fn ac(w: &SimulationWorld) -> i32 {
    w.arena.actors[w.player_id].ac
}

#[test]
fn body_armor_under_cloak_refused() {
    // Review Focus 1: do_wear.c armor_or_accessory_off, no time passes.
    let mut w = naked();
    let suit = carry(&mut w, K::LEATHER_ARMOR, Buc::Uncursed);
    let cloak = carry(&mut w, K::LEATHER_CLOAK, Buc::Uncursed);
    wear(&mut w, suit);
    wear(&mut w, cloak);
    let (turn, rng) = (w.scheduler.turn, w.rng.clone());
    let events = w.step_player_action(ActionAst::Remove(index(&w, suit)));
    let why = "You can't take that off without taking off your cloak first.";
    assert_eq!(lines(&events), [why]);
    assert_eq!((w.scheduler.turn, &w.rng), (turn, &rng));
    assert_eq!(w.worn_in(ArmorSlot::Suit), Some(suit));
    // And a suit cannot go on over the cloak (canwearobj).
    let mail = carry(&mut w, K::RING_MAIL, Buc::Uncursed);
    w.setworn(None, nethacked_sim::worn::armor_mask(ArmorSlot::Suit));
    let events = w.step_player_action(ActionAst::Wear(index(&w, mail)));
    assert_eq!(lines(&events), ["You cannot wear armor over a cloak."]);
    assert_eq!(w.scheduler.turn, turn);
}

#[test]
fn plate_mail_delay() {
    // objects.h PLATE_MAIL delay 5: busy for five turns, then the line.
    let mut w = naked();
    let mail = carry(&mut w, K::PLATE_MAIL, Buc::Uncursed);
    let turn = w.scheduler.turn;
    let first = w.step_player_action(ActionAst::Wear(index(&w, mail)));
    assert!(lines(&first).is_empty());
    assert_eq!(w.worn_in(ArmorSlot::Suit), Some(mail));
    assert_eq!(w.dressing().unwrap().turns_left, 4);
    let mut said = Vec::new();
    for n in 2..=5 {
        let events = w.step_player_action(ActionAst::Wait);
        said.push((n, lines(&events)));
    }
    let done = "You finish your dressing maneuver.".to_string();
    assert_eq!(said[3], (5, vec![done]));
    assert!(said[..3].iter().all(|(_, l)| l.is_empty()));
    assert_eq!(w.scheduler.turn - turn, 5);
    assert!(w.dressing().is_none());
    assert_eq!(ac(&w), 3);
}

#[test]
fn plate_mail_half_on_survives_a_save() {
    // Review Focus 3: saved while plate mail is half on, the restored game
    // plays on exactly as the unsaved one.
    let mut w = naked();
    let mail = carry(&mut w, K::PLATE_MAIL, Buc::Uncursed);
    w.step_player_action(ActionAst::Wear(index(&w, mail)));
    w.step_player_action(ActionAst::Wait);
    let json = w.to_save_json().unwrap();
    let mut back =
        SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    for _ in 0..4 {
        let a = w.step_player_action(ActionAst::Wait);
        assert_eq!(a, back.step_player_action(ActionAst::Wait));
    }
    let state = |w: &SimulationWorld| -> serde_json::Value {
        serde_json::from_str(&w.to_save_json().unwrap()).unwrap()
    };
    assert_eq!(state(&back), state(&w));
    assert!(back.dressing().is_none());
}

#[test]
fn cursed_helmet_stays() {
    let mut w = naked();
    let helm = carry(&mut w, K::ORCISH_HELM, Buc::Cursed);
    wear(&mut w, helm);
    let (turn, rng) = (w.scheduler.turn, w.rng.clone());
    let events = w.step_player_action(ActionAst::Remove(index(&w, helm)));
    assert_eq!(lines(&events), ["You can't.  It is cursed."]);
    assert_eq!((w.scheduler.turn, &w.rng), (turn, &rng));
    assert_eq!(w.worn_in(ArmorSlot::Helmet), Some(helm));
}

#[test]
fn gauntlets_of_power_str_25() {
    let mut w = naked();
    let gop = carry(&mut w, K::GAUNTLETS_OF_POWER, Buc::Uncursed);
    assert!(w.acurr(Attr::Str) < 125);
    wear(&mut w, gop);
    assert_eq!(w.acurr(Attr::Str), 125);
    remove_it(&mut w, gop);
    assert!(w.acurr(Attr::Str) < 125);
}

#[test]
fn speed_boots_fast() {
    let mut w = naked();
    let boots = carry(&mut w, K::SPEED_BOOTS, Buc::Uncursed);
    let events = wear(&mut w, boots);
    let feel = "You feel yourself speed up.";
    assert!(lines(&events).iter().any(|l| l == feel), "{events:?}");
    assert!(w.very_fast());
    let events = remove_it(&mut w, boots);
    assert!(lines(&events)
        .iter()
        .any(|l| l == "You feel yourself slow down."));
    assert!(!w.very_fast());
}

#[test]
fn fumble_boots_arm_fumbling() {
    // Boots_on: incr_itimeout(&HFumbling, rnd(20)); Boots_off clears it.
    let mut w = naked();
    let boots = carry(&mut w, K::FUMBLE_BOOTS, Buc::Uncursed);
    wear(&mut w, boots);
    let fumbling = w.uprop(Prop::Fumbling);
    assert!(fumbling.extrinsic != 0);
    assert!(fumbling.intrinsic & TIMEOUT > 0);
    remove_it(&mut w, boots);
    let fumbling = w.uprop(Prop::Fumbling);
    assert_eq!((fumbling.extrinsic, fumbling.intrinsic & TIMEOUT), (0, 0));
}

#[test]
fn takeoff_all_order() {
    // C takeoff_order: shield, gloves, cloak, helmet, suit, boots, whatever
    // order they were picked in.
    let mut w = naked();
    let kinds = [
        K::LOW_BOOTS,
        K::LEATHER_ARMOR,
        K::HELMET,
        K::LEATHER_CLOAK,
        K::LEATHER_GLOVES,
        K::SMALL_SHIELD,
    ];
    let ids: Vec<_> = kinds
        .iter()
        .map(|k| carry(&mut w, *k, Buc::Uncursed))
        .collect();
    for id in &ids {
        wear(&mut w, *id);
    }
    let picked: Vec<_> = ids.iter().map(|id| index(&w, *id)).collect();
    // `A` takes no time; the occupation (take_off, one item a move) runs on
    // in the same step: shield 1, gloves 1, cloak 1, helmet 1, suit 3,
    // boots 2 moves (oc_delay, less the first move).
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::TakeOffAll(picked));
    assert_eq!(w.scheduler.turn - turn, 9);
    assert!(w.moveloop.occupation.is_none());
    let off: Vec<_> = lines(&events)
        .into_iter()
        .filter_map(|l| l.strip_prefix("You were wearing ").map(str::to_owned))
        .collect();
    let want = [
        "an uncursed +0 small shield.",
        "an uncursed +0 pair of leather gloves.",
        "an uncursed +0 leather cloak.",
        "an uncursed +0 helmet.",
        "an uncursed +0 leather armor.",
        "an uncursed +0 pair of low boots.",
    ];
    assert_eq!(off, want);
    assert_eq!(lines(&events).last().unwrap(), "You finish disrobing.");
    assert_eq!(w.worn().armor().count(), 0);
    assert_eq!(ac(&w), 10);
}

/// The trace's Valkyrie, her starting kit, at (10,5) on a lit floor.
fn trace_world(t: &Trace) -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    };
    let mut w = SimulationWorld::new_with_character(1, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    let here = Coord::new_unchecked(10, 5);
    for (x, y) in (9..=11).flat_map(|x| (4..=6).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = here;
    oracle::hero_from_header(&mut w, t);
    w
}

/// "Your armor class is N." from the trace's `^X` pages.
fn trace_acs(t: &Trace) -> Vec<i32> {
    let ac = |e: &TraceEvent| match e {
        TraceEvent::Menu(m) => m
            .trim()
            .strip_prefix("Your armor class is ")?
            .strip_suffix('.')?
            .parse()
            .ok(),
        _ => None,
    };
    t.events.iter().filter_map(ac).collect()
}

#[test]
fn wear_plate_replays_the_trace() {
    let t = oracle::load("wear-plate");
    let mut w = trace_world(&t);
    let mail = carry(&mut w, K::PLATE_MAIL, Buc::Uncursed);
    w.attach_tape(oracle::draws(&t));
    let mut events = wear(&mut w, mail);
    assert_eq!(trace_acs(&t), [ac(&w)]);
    events.extend(remove_it(&mut w, mail));
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t));
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
    assert_eq!(w.worn_in(ArmorSlot::Suit), None);
}

#[test]
fn wear_cursed_replays_the_trace() {
    let t = oracle::load("wear-cursed");
    let mut w = trace_world(&t);
    let helm = carry(&mut w, K::ORCISH_HELM, Buc::Cursed);
    w.attach_tape(oracle::draws(&t));
    let mut events = wear(&mut w, helm);
    events.extend(w.step_player_action(ActionAst::Remove(index(&w, helm))));
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t));
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
    assert_eq!(w.worn_in(ArmorSlot::Helmet), Some(helm));
}
