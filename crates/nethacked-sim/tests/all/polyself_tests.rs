//! C1: the hero's change of form (C polyself.c).

use nethacked_data::props::intrinsic::{FROMFORM, FROMOUTSIDE, FROMRACE};
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::Locale;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::hero;

/// The number of species `pm` in `mons[]`.
fn mndx(w: &SimulationWorld, pm: M) -> usize {
    let at = w.ruleset.monsters.iter().position(|d| d.id == Some(pm));
    at.expect("a species of C")
}

/// The hero in the shape of `pm`, through `set_uasmon`.
fn takes_shape(w: &mut SimulationWorld, pm: M) {
    (w.hero.umonnum, w.hero.mh, w.hero.mhmax) = (mndx(w, pm), 5, 5);
    w.set_ulycn(None);
}

fn from_form(w: &SimulationWorld, p: Prop) -> bool {
    w.uprop(p).intrinsic & FROMFORM != 0
}

/// A form's powers come with it and go with it, and its speed is hers.
#[test]
fn a_form_gives_its_powers_and_takes_them_back() {
    let mut w = hero();
    w.scheduler.hero_energy = 12;
    takes_shape(&mut w, M::FIRE_GIANT);
    assert!(from_form(&w, Prop::FireRes) && from_form(&w, Prop::Infravision));
    assert!(!from_form(&w, Prop::Flying));
    assert_eq!(w.scheduler.hero_speed, 12);
    takes_shape(&mut w, M::STALKER);
    assert!(from_form(&w, Prop::Stunned) && from_form(&w, Prop::Flying));
    assert!(!from_form(&w, Prop::FireRes));
    // a slower form gets no extra moves of the last one
    takes_shape(&mut w, M::BLUE_JELLY);
    assert_eq!((w.scheduler.hero_speed, w.scheduler.hero_energy), (0, 0));
    assert!(from_form(&w, Prop::Blinded) && from_form(&w, Prop::ColdRes));
}

/// A vampire is warned of humans and elves, and stays one as a bat.
#[test]
fn a_vampire_keeps_her_own_kind_in_the_shapes_it_takes() {
    let mut w = hero();
    let vampire = mndx(&w, M::VAMPIRE);
    takes_shape(&mut w, M::VAMPIRE);
    assert_eq!(w.hero.mcham, Some(vampire));
    assert_ne!(w.uprop(Prop::WarnOfMon).intrinsic & FROMRACE, 0);
    takes_shape(&mut w, M::VAMPIRE_BAT);
    assert_eq!(w.hero.mcham, Some(vampire));
    assert_eq!(w.uprop(Prop::WarnOfMon).intrinsic & FROMRACE, 0);
    takes_shape(&mut w, M::NEWT);
    assert_eq!(w.hero.mcham, None);
}

/// Her own attributes, sex and hit points, kept while `takes_shape` holds.
fn polymorphed(pm: M, hp: i32) -> SimulationWorld {
    let mut w = hero();
    w.set_locale(Locale::En);
    (w.hero.macurr, w.hero.mamax) = (w.progress.attr_base, w.progress.attr_max);
    (w.hero.base_hp, w.hero.base_max_hp, w.hero.mfemale) = (14, 16, true);
    w.progress.attr_base[0] = 18;
    takes_shape(&mut w, pm);
    let you = w.player_id;
    (w.arena.actors[you].hp, w.arena.actors[you].max_hp) = (hp as u32, 9);
    w
}

fn lines(events: &[GameEvent]) -> Vec<&str> {
    let text = |e| match e {
        &GameEvent::LogMessage { ref text } => Some(text.as_str()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

/// The blow that ends a form is not the hero's: she is as she was.
#[test]
fn a_form_that_dies_gives_the_hero_back() {
    let mut w = polymorphed(M::STALKER, 5);
    let own = w.hero.macurr;
    let mut events = Vec::new();
    w.hero_exploding_wand_losehp(30, &mut events);
    assert_eq!(lines(&events), ["You return to human form!"]);
    let you = &w.arena.actors[w.player_id];
    assert_eq!((you.hp, you.max_hp, you.is_dead), (14, 16, false));
    assert_eq!((w.hero.upolyd(), w.progress.attr_base), (false, own));
    assert!(!from_form(&w, Prop::Flying));
    assert!(w.ending.game.is_none());
}

/// Unchanging, the form's death is hers.
#[test]
fn a_form_that_dies_unchanging_kills() {
    let mut w = polymorphed(M::STALKER, 5);
    w.hero_props.get_mut(Prop::Unchanging).intrinsic = FROMOUTSIDE;
    let mut events = Vec::new();
    w.hero_exploding_wand_losehp(5, &mut events);
    assert!(w.hero.upolyd() && w.ending.game.is_some());
    assert!(!lines(&events).contains(&"You return to human form!"));
}

/// An old form without hit points does not survive the return.
#[test]
fn an_unhealthy_old_form_does_not_survive() {
    let mut w = polymorphed(M::STALKER, 5);
    w.hero.base_hp = 0;
    let mut events = Vec::new();
    w.hero_exploding_wand_losehp(5, &mut events);
    let said = lines(&events);
    assert_eq!(said[1], "Your old form was not healthy enough to survive.");
    assert!(w.ending.game.is_some());
}
