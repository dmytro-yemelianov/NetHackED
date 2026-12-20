//! S9 (GR11-8, GR11-9): a line C says through `You_hear` (pline.c:436-452)
//! is said to a hero who hears, dreamed by one who is unaware, and not said
//! to a deaf one who is awake.

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_sim::helpless::NoMoveMsg;
use nethacked_sim::{Buc, SimulationWorld};

#[path = "support/gear.rs"]
mod gear;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack_hero.rs"]
mod pack_hero;
use gear::{blind_hero, give, monster, said};

/// How the hero is when the unseen gnome uses its item.
#[derive(Clone, Copy)]
enum Ears {
    Hearing,
    DeafAwake,
    DeafAsleep,
    ComingTo,
}

/// A blind heroine (she does not see the gnome) next to a gnome.
fn beside_a_gnome(ears: Ears) -> (SimulationWorld, ActorId) {
    let mut w = pack_hero::hero();
    blind_hero(&mut w);
    let gnome = monster(&mut w, "gnome", 11);
    if matches!(ears, Ears::DeafAwake | Ears::DeafAsleep) {
        w.set_itimeout(Prop::Deaf, 10);
    }
    match ears {
        Ears::DeafAsleep => {
            w.hero.afflictions.transient.helpless = 5;
            w.moveloop.usleep = true;
        }
        // trap.c:6784 unconscious: "You regain con..."
        Ears::ComingTo => {
            w.hero.afflictions.transient.helpless = 5;
            w.moveloop.nomovemsg = Some(NoMoveMsg::RegainConsciousness);
        }
        Ears::Hearing | Ears::DeafAwake => {}
    }
    (w, gnome)
}

// C: muse.c:176-178 mzapwand, :204-206 mplayhorn
#[test]
fn an_unseen_wand_and_horn_are_heard_dreamed_or_not_heard() {
    let cases = [
        (Ears::Hearing, "You hear"),
        (Ears::DeafAwake, ""),
        (Ears::DeafAsleep, "You dream that you hear"),
        (Ears::ComingTo, "You dream that you hear"),
    ];
    for (ears, you) in cases {
        let (mut w, gnome) = beside_a_gnome(ears);
        let wand = give(&mut w, gnome, K::WAN_STRIKING, Buc::Uncursed, 4);
        let zap = said(&mut w, |w, ev| w.mzapwand(gnome, wand, false, ev));
        let (mut w, gnome) = beside_a_gnome(ears);
        let horn = give(&mut w, gnome, K::FROST_HORN, Buc::Uncursed, 4);
        let play = said(&mut w, |w, ev| w.mplayhorn(gnome, horn, false, ev));
        let want = |what: &str| match you.is_empty() {
            true => Vec::new(),
            false => vec![format!("{you} {what}.")],
        };
        assert_eq!(zap, want("a nearby zap"));
        assert_eq!(play, want("a horn being played nearby"));
        // the charge is used, heard or not
        assert_eq!(w.arena.items[horn].enchantment, 3);
    }
}

// C: muse.c:296-302 mquaffmsg: !Deaf, then You_hear
#[test]
fn a_sleeper_dreams_of_a_chugging_sound() {
    let (mut w, gnome) = beside_a_gnome(Ears::ComingTo);
    let potion = give(&mut w, gnome, K::POT_HEALING, Buc::Uncursed, 0);
    let lines = said(&mut w, |w, ev| w.mquaffmsg(gnome, potion, ev));
    assert_eq!(lines, ["You dream that you hear a chugging sound."]);
}
