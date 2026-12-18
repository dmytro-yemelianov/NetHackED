//! C attrib.c exerper's status checks, every fifth move: each term alone
//! with its own draw, the operands C reads (the intrinsic word alone, or
//! either), and their order.

use nethacked_data::props::intrinsic::{FROMFORM, FROMOUTSIDE};
use nethacked_data::{Prop, WornMask};
use nethacked_sim::{oracle, Attr, SimulationWorld};
use nethacked_types::MountState;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A hero on foot with no property and no affliction, on a fifth move that
/// is no tenth one: only the status checks can draw.
fn world() -> SimulationWorld {
    let mut w = one_hero::new(1);
    w.hero_props = Default::default();
    w.hero.afflictions = Default::default();
    w.progress.attr_base = [10; 6];
    w.progress.attr_max = w.progress.attr_base;
    w.progress.attr_exercise = [0; 6];
    w.scheduler.turn = 605;
    w
}

/// What `exerper` did to the six counters; `draws` is what C draws: `+` an
/// exercise (`rn2(19)`, above any attribute here), `-` an abuse (`rn2(2)`).
fn exerper(w: &mut SimulationWorld, draws: &str) -> [i8; 6] {
    let line = |c| match c {
        '+' => "rng rn2(19)=18 @exercise attrib.c:509\n",
        _ => "rng rn2(2)=1 @exercise attrib.c:509\n",
    };
    let tape: String = draws.chars().map(line).collect();
    w.attach_tape(oracle::draws(&oracle::parse(&tape).unwrap()).to_vec());
    w.exerper();
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    w.progress.attr_exercise
}

/// The counters with one changed.
fn only(a: Attr, by: i8) -> [i8; 6] {
    let mut all = [0; 6];
    all[a.index()] = by;
    all
}

// C: attrib.c exerper (attrib.c:572-575)
#[test]
fn clairvoyance_and_regeneration_exercise_by_the_intrinsic_word_alone() {
    for bits in [FROMOUTSIDE, 20] {
        let mut w = world();
        w.hero_props.get_mut(Prop::Clairvoyant).intrinsic = bits;
        assert_eq!(exerper(&mut w, "+"), only(Attr::Wis, 1));
        let mut w = world();
        w.hero_props.get_mut(Prop::Regeneration).intrinsic = bits;
        assert_eq!(exerper(&mut w, "+"), only(Attr::Str, 1));
    }

    // from a worn item neither counts
    let mut w = world();
    for p in [Prop::Clairvoyant, Prop::Regeneration] {
        w.hero_props.get_mut(p).extrinsic = WornMask::W_RINGL.bits();
    }
    assert_eq!(exerper(&mut w, ""), [0; 6]);

    // a cornuthaum on no Wizard blocks clairvoyance
    let blocked = w.hero_props.get_mut(Prop::Clairvoyant);
    (blocked.intrinsic, blocked.blocked) = (FROMOUTSIDE, WornMask::W_ARMH.bits());
    assert_eq!(exerper(&mut w, ""), [0; 6]);

    // HClairvoyant counts only INTRINSIC and TIMEOUT, HRegeneration any bit
    let mut w = world();
    w.hero_props.get_mut(Prop::Clairvoyant).intrinsic = FROMFORM;
    assert_eq!(exerper(&mut w, ""), [0; 6]);
    w.hero_props.get_mut(Prop::Regeneration).intrinsic = FROMFORM;
    assert_eq!(exerper(&mut w, "+"), only(Attr::Str, 1));
}

// C: attrib.c exerper (attrib.c:577-580)
#[test]
fn sickness_and_a_confused_mind_abuse_con_and_wis() {
    for p in [Prop::Sick, Prop::Vomiting] {
        let mut w = world();
        w.hero_props.get_mut(p).intrinsic = 14;
        assert_eq!(exerper(&mut w, "-"), only(Attr::Con, -1), "{p:?}");
    }
    let mut w = world();
    w.hero.afflictions.transient.confused = 3;
    assert_eq!(exerper(&mut w, "-"), only(Attr::Wis, -1));
    let mut w = world();
    w.hero.afflictions.transient.hallucinating = 3;
    assert_eq!(exerper(&mut w, "-"), only(Attr::Wis, -1));

    // Hallucination is HHallucination without Halluc_resistance
    let mut w = world();
    w.hero.afflictions.transient.hallucinating = 3;
    w.hero_props.get_mut(Prop::HallucRes).extrinsic = WornMask::W_ARMC.bits();
    assert_eq!(exerper(&mut w, ""), [0; 6]);
}

// C: attrib.c exerper (attrib.c:581-582)
#[test]
fn fumbling_legs_and_stun_abuse_dex_once() {
    let mut w = world();
    w.hero_props.get_mut(Prop::Fumbling).extrinsic = WornMask::W_ARMF.bits();
    assert_eq!(exerper(&mut w, "-"), only(Attr::Dex, -1), "worn boots");
    let mut w = world();
    w.hero_props.get_mut(Prop::Fumbling).intrinsic = 5;
    assert_eq!(exerper(&mut w, "-"), only(Attr::Dex, -1), "the timeout");
    let mut w = world();
    w.hero.afflictions.transient.stunned = 3;
    assert_eq!(exerper(&mut w, "-"), only(Attr::Dex, -1), "stun");

    // either word of Wounded_legs, and not while riding: they are the steed's
    let mut w = world();
    w.hero_props.get_mut(Prop::WoundedLegs).intrinsic = 10;
    assert_eq!(exerper(&mut w, "-"), only(Attr::Dex, -1), "HWounded_legs");
    let mut w = world();
    w.hero_props.get_mut(Prop::WoundedLegs).extrinsic = WornMask::W_RINGL.bits();
    assert_eq!(exerper(&mut w, "-"), only(Attr::Dex, -1), "EWounded_legs");
    let mut w = world();
    w.hero_props.get_mut(Prop::WoundedLegs).intrinsic = 10;
    w.hero.mount = Some(MountState {
        steed_id: w.player_id,
        saddle_equipped: true,
    });
    assert_eq!(exerper(&mut w, ""), [0; 6], "riding");

    // the three are one check
    let mut w = world();
    w.hero_props.get_mut(Prop::Fumbling).intrinsic = 5;
    w.hero_props.get_mut(Prop::WoundedLegs).intrinsic = 10;
    w.hero.afflictions.transient.stunned = 3;
    assert_eq!(exerper(&mut w, "-"), only(Attr::Dex, -1));
}

// C: attrib.c exerper (attrib.c:570-583)
#[test]
fn the_status_checks_run_in_cs_order_every_fifth_move() {
    let mut w = world();
    for p in [
        Prop::Clairvoyant,
        Prop::Regeneration,
        Prop::Sick,
        Prop::Fumbling,
    ] {
        w.hero_props.get_mut(p).intrinsic = FROMOUTSIDE;
    }
    w.hero.afflictions.transient.confused = 3;
    w.scheduler.turn = 604;
    assert_eq!(exerper(&mut w, ""), [0; 6], "no fifth move");
    w.scheduler.turn = 605;
    // Wis up, Str up, Con down, Wis down, Dex down
    let got = exerper(&mut w, "++---");
    let of = |a: Attr| got[a.index()];
    assert_eq!((of(Attr::Str), of(Attr::Wis)), (1, 0));
    assert_eq!((of(Attr::Con), of(Attr::Dex)), (-1, -1));
}
