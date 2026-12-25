//! M7b Y1: slippery fingers let go of rings and weapons each turn
//! (do_wear.c glibr, called by allmain.c moveloop_core before nh_timeout).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, Prop, Ruleset, WornMask};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Handedness, Locale, TrapType};

#[path = "support/walk.rs"]
mod walk;
use walk::{at, give, room, set_trap, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const LEFT: WornMask = WornMask::W_RINGL;
const RIGHT: WornMask = WornMask::W_RINGR;

/// The hero alone, right-handed, with slippery fingers for 20 turns.
fn slippery() -> SimulationWorld {
    let mut w = room();
    w.moveloop.debug_mongen = true;
    w.set_locale(Locale::En);
    w.hero.uhandedness = Handedness::Right;
    w.set_itimeout(Prop::Glib, 20);
    w
}

fn worn(w: &mut SimulationWorld, kind: K, mask: WornMask) -> ItemId {
    let her = w.player_id;
    let obj = give(w, her, kind);
    w.setworn(Some(obj), mask);
    obj
}

/// Plays `act`; the lines of it that tell of something sliding.
fn slides(w: &mut SimulationWorld, act: ActionAst) -> Vec<String> {
    let line = |e: GameEvent| match e {
        GameEvent::LogMessage { text } if text.contains("slip") => Some(text),
        _ => None,
    };
    let events = w.step_player_action(act);
    events.into_iter().filter_map(line).collect()
}

fn turn(w: &mut SimulationWorld) -> Vec<String> {
    slides(w, ActionAst::Wait)
}

fn lies(w: &SimulationWorld, obj: ItemId) -> bool {
    w.arena.items[obj].location == ItemLocation::Floor(w.arena.actors[w.player_id].coord)
}

#[test]
fn both_rings_slip_off_slippery_fingers() {
    let mut w = slippery();
    let rings = [
        worn(&mut w, K::RIN_HUNGER, LEFT),
        worn(&mut w, K::RIN_STEALTH, RIGHT),
    ];
    assert_eq!(turn(&mut w), ["Your rings slip off your fingers."]);
    assert!(rings.iter().all(|&r| lies(&w, r)));
    assert_eq!((w.worn().slot(LEFT), w.worn().slot(RIGHT)), (None, None));
    assert_eq!(w.uprop(Prop::Hunger).extrinsic, 0);
    assert!(turn(&mut w).is_empty());
}

#[test]
fn a_cursed_ring_and_gloved_fingers_keep_theirs() {
    let mut w = slippery();
    let cursed = worn(&mut w, K::RIN_HUNGER, LEFT);
    w.arena.items[cursed].buc = Buc::Cursed;
    let ring = worn(&mut w, K::RIN_STEALTH, RIGHT);
    let mut gloved = w.clone();
    worn(&mut gloved, K::LEATHER_GLOVES, WornMask::W_ARMG);
    assert!(turn(&mut gloved).is_empty());
    assert_eq!(gloved.worn().slot(RIGHT), Some(ring));
    assert_eq!(turn(&mut w), ["Your ring slips off your finger."]);
    assert_eq!(
        (w.worn().slot(LEFT), w.worn().slot(RIGHT)),
        (Some(cursed), None)
    );
}

/// A welded two-handed weapon holds the ring of the hand that wields, and
/// stays itself.
#[test]
fn a_welded_two_hander_holds_the_ring_of_her_main_hand() {
    for (hand, held) in [(Handedness::Right, RIGHT), (Handedness::Left, LEFT)] {
        let mut w = slippery();
        w.hero.uhandedness = hand;
        let rings = [
            worn(&mut w, K::RIN_HUNGER, LEFT),
            worn(&mut w, K::RIN_STEALTH, RIGHT),
        ];
        let sword = worn(&mut w, K::TWO_HANDED_SWORD, WornMask::W_WEP);
        w.arena.items[sword].buc = Buc::Cursed;
        assert_eq!(turn(&mut w), ["Your ring slips off your finger."]);
        assert_eq!(lies(&w, rings[0]), held == RIGHT);
        assert_eq!(lies(&w, rings[1]), held == LEFT);
        assert_eq!(w.uwep(), Some(sword));
    }
}

#[test]
fn two_weapons_slip_from_the_two_hands() {
    for (first, second, hand, lines) in [
        (
            K::LONG_SWORD,
            K::SHORT_SWORD,
            Handedness::Right,
            [
                "Your sword slips from your left hand.",
                "Your other sword also slips from your right hand.",
            ],
        ),
        (
            K::LONG_SWORD,
            K::DAGGER,
            Handedness::Left,
            [
                "Your dagger slips from your right hand.",
                "Your sword also slips from your left hand.",
            ],
        ),
    ] {
        let mut w = slippery();
        w.hero.uhandedness = hand;
        let uwep = worn(&mut w, first, WornMask::W_WEP);
        let other = worn(&mut w, second, WornMask::W_SWAPWEP);
        w.set_twoweap(true);
        assert_eq!(turn(&mut w), lines);
        assert!(lies(&w, uwep) && lies(&w, other) && !w.worn().twoweap());
        assert_eq!((w.uwep(), w.uswapwep()), (None, None));
    }
}

#[test]
fn what_she_wields_is_named_by_its_kind() {
    for (kind, quan, line) in [
        (K::DAGGER, 3, "Your daggers slip from your hand."),
        (K::APPLE, 2, "Your food slips from your hand."),
        (K::CORPSE, 1, "The corpse slips from your hand."),
        (
            K::QUARTERSTAFF,
            1,
            "Your quarterstaff slips from your hands.",
        ),
    ] {
        let mut w = slippery();
        let obj = worn(&mut w, kind, WornMask::W_WEP);
        w.arena.items[obj].quantity = quan;
        assert_eq!(turn(&mut w), [line]);
        assert!(lies(&w, obj));
        assert_eq!(w.arena.items[obj].quantity, quan);
    }
    let mut w = slippery();
    let aklys = worn(&mut w, K::AKLYS, WornMask::W_WEP);
    assert!(turn(&mut w).is_empty(), "it is tied to her");
    assert_eq!(w.uwep(), Some(aklys));
}

/// Set down on a teleportation trap she controls, she is asked where to go;
/// the ring, the other ring and the weapon drop where she then is, and the
/// turn goes on after them.
#[test]
fn the_rest_slides_off_where_her_ring_of_levitation_let_her_down() {
    let mut w = slippery();
    w.set_intrinsic(Prop::TeleportControl, FROMOUTSIDE);
    set_trap(&mut w, at(HERO.0, HERO.1), TrapType::Teleport);
    let things = [
        worn(&mut w, K::RIN_LEVITATION, LEFT),
        worn(&mut w, K::RIN_STEALTH, RIGHT),
        worn(&mut w, K::MACE, WornMask::W_WEP),
    ];
    assert_eq!(turn(&mut w), ["Your rings slip off your fingers."]);
    assert!(matches!(w.pending, Some(PendingQuestion::Position(_))));
    assert_eq!(w.uprop(Prop::Glib).intrinsic, 20, "nh_timeout waits");
    let saved = w.to_save_json().expect("save");
    let mut w =
        SimulationWorld::from_save_json(&saved, Ruleset::vanilla(), &w.ruleset_ref).expect("load");
    let there = ActionAst::Answer(Reply::Position(at(8, 8)));
    assert_eq!(
        slides(&mut w, there),
        ["Your mace also slips from your hand."]
    );
    assert_eq!(w.arena.actors[w.player_id].coord, at(8, 8));
    assert!(things.iter().all(|&o| lies(&w, o)));
    assert_eq!(w.uprop(Prop::Glib).intrinsic, 19);
}

#[test]
fn what_slides_is_told_in_ukrainian() {
    let mut w = slippery();
    w.set_locale(Locale::Uk);
    worn(&mut w, K::RIN_HUNGER, LEFT);
    worn(&mut w, K::MACE, WornMask::W_WEP);
    let events = w.step_player_action(ActionAst::Wait);
    let said = |s: &str| {
        let is = |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text.contains(s));
        events.iter().any(is)
    };
    assert!(said("Ваша каблучка зісковзує з пальця."), "{events:?}");
    assert!(said("З руки також вислизає: "), "{events:?}");
}
