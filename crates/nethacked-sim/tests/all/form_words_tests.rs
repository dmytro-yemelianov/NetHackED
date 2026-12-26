//! Card Y2 of M7c: the parts of another form that the lines name.

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{ActionAst, Buc, Direction, SimulationWorld};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{act, carry_spe, index, lines};
use nethacked_sim::GameEvent;
use walk::{at, drop_at, set_trap, spawn};

fn said(
    w: &mut SimulationWorld,
    does: impl Fn(&mut SimulationWorld, &mut Vec<GameEvent>),
) -> Vec<String> {
    let mut events = Vec::new();
    does(w, &mut events);
    lines(&events)
}

// C: potion.c make_blinded
#[test]
fn one_eye_twitches() {
    let twitches = |pm| {
        let mut w = in_form(pm, (38, 40));
        w.hero_props.get_mut(Prop::Blinded).extrinsic = WornMask::W_TOOL.bits();
        said(&mut w, |w, e| w.make_blinded(50, true, e))
    };
    assert_eq!(
        twitches(M::FLOATING_EYE),
        ["Your cornea momentarily twitches."]
    );
    assert_eq!(twitches(M::JACKAL), ["Your eyes momentarily twitch."]);
}

// C: trap.c climb_pit
#[test]
fn the_limb_of_the_form_is_stuck_in_the_crevice() {
    let mut w = in_form(M::JACKAL, (38, 40));
    let here = w.hero_coord();
    set_trap(&mut w, here, nethacked_types::TrapType::Pit);
    drop_at(&mut w, here, K::BOULDER);
    w.plight.utrap = 1;
    w.plight.utraptype = UTrapType::Pit;
    w.attach_raw(vec![0; 64]);
    let said = act(&mut w, ActionAst::Move(Direction::East));
    let stuck = [
        "Your rear leg gets stuck in a crevice.",
        "You free your rear leg.",
    ];
    assert_eq!(said[..2], stuck);
}

// C: potion.c peffect_levitation
#[test]
fn a_blob_hits_its_cerebral_area() {
    let mut w = in_form(M::ACID_BLOB, (38, 40));
    let potion = carry_spe(&mut w, K::POT_LEVITATION, Buc::Cursed, 0);
    let quaff = ActionAst::Quaff(Some(index(&w, potion)));
    let said = act(&mut w, quaff);
    let hit = "You hit your cerebral area on the ceiling.";
    assert!(said.iter().any(|l| l == hit), "{said:?}");
}

// C: mondata.c can_blnd
#[test]
fn a_raven_spares_a_raven_and_what_has_no_eyes() {
    let blinded = |pm| {
        let mut w = in_form(pm, (4000, 4000));
        let raven = spawn(&mut w, M::RAVEN, at(11, 5));
        for _ in 0..40 {
            said(&mut w, |w, e| {
                w.mattacku(raven, e);
            });
        }
        w.hero.afflictions.transient.blinded > 0
    };
    assert!(blinded(M::JACKAL));
    assert!(!blinded(M::RAVEN));
    assert!(!blinded(M::ACID_BLOB));
}

// C: steal.c stealgold; sounds.c domonnoise
#[test]
fn a_thief_and_a_vampire_name_the_form_of_the_hero() {
    let mut w = in_form(M::PONY, (38, 40));
    let gold = drop_at(&mut w, at(10, 5), K::GOLD_PIECE);
    w.arena.items[gold].quantity = 50;
    let thief = spawn(&mut w, M::LEPRECHAUN, at(11, 5));
    let line = "The leprechaun quickly snatches some gold from between your hooves!";
    assert_eq!(said(&mut w, |w, e| w.stealgold(thief, e))[0], line);
    // the juices of a blob; a human of her own shape is a woman
    let heard = |pm: Option<M>, dice: u64| {
        let mut w = in_form(pm.unwrap_or(M::TROLL), (38, 40));
        if pm.is_none() {
            w.hero.umonnum = w.hero.umonster;
        }
        let vampire = spawn(&mut w, M::VAMPIRE, at(11, 5));
        w.attach_raw(vec![dice; 64]);
        said(&mut w, |w, e| {
            w.domonnoise(vampire, e);
        })
    };
    assert_eq!(
        heard(Some(M::ACID_BLOB), 0),
        ["\"I vant to suck your juices!\""]
    );
    let after = heard(None, 1);
    let after = after[0].as_str();
    assert_eq!(after, "\"I vill come after a woman without regret!\"");
}
