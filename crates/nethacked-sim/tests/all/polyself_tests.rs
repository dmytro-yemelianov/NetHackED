//! C1: the hero's change of form (C polyself.c).

use nethacked_arena::ItemLocation;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::props::intrinsic::{FROMFORM, FROMOUTSIDE, FROMRACE};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Buc, Locale};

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
    takes_shape(&mut w, M::FIRE_GIANT);
    assert!(from_form(&w, Prop::FireRes) && from_form(&w, Prop::Infravision));
    assert!(!from_form(&w, Prop::Flying));
    assert_eq!(w.scheduler.hero_speed, 12);
    takes_shape(&mut w, M::STALKER);
    assert!(from_form(&w, Prop::Stunned) && from_form(&w, Prop::Flying));
    assert!(!from_form(&w, Prop::FireRes));
    takes_shape(&mut w, M::BLUE_JELLY);
    assert_eq!(w.scheduler.hero_speed, 0);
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

/// One turn of `w`, the last of its form.
fn last_turn_of_form(mut w: SimulationWorld) -> (SimulationWorld, Vec<String>) {
    w.hero.mtimedone = 1;
    let said = pack_hero::act(&mut w, ActionAst::Wait);
    (w, said)
}

/// The time of a form runs out, unless the hero is unchanging.
#[test]
fn a_form_lasts_its_time() {
    let (w, said) = last_turn_of_form(polymorphed(M::STALKER, 5));
    assert!(!w.hero.upolyd());
    assert!(
        said.contains(&"You return to human form!".to_string()),
        "{said:?}"
    );
    let mut w = polymorphed(M::STALKER, 5);
    w.hero_props.get_mut(Prop::Unchanging).intrinsic = FROMOUTSIDE;
    let (w, _) = last_turn_of_form(w);
    assert!(w.hero.upolyd() && w.hero.mtimedone > 0);
}

/// Fire heals a golem of iron.
#[test]
fn fire_heals_an_iron_golem() {
    let mut w = polymorphed(M::IRON_GOLEM, 3);
    let mut events = Vec::new();
    // C ZT_FIRE, no class of object, EXPL_FIERY
    let here = w.arena.actors[w.player_id].coord;
    w.explode(here, 1, 12, 0, 6, &mut events);
    assert!(lines(&events).contains(&"Strangely, you feel better than before."));
    let you = &w.arena.actors[w.player_id];
    assert!(you.hp > 3 && you.hp as i32 == w.hero.mh);
}

/// A golem's flesh turns to stone, and she lives on as a stone golem.
#[test]
fn a_flesh_golem_becomes_a_stone_golem() {
    let mut w = polymorphed(M::FLESH_GOLEM, 5);
    let at = ItemLocation::CarriedBy(w.player_id);
    let corpse = w.ruleset.create_corpse_record("cockatrice", at).unwrap();
    let corpse = w.arena.spawn_item(corpse);
    let at = pack_hero::index(&w, corpse);
    w.step_player_action(ActionAst::Wield(at));
    assert_eq!(w.hero.umonnum, mndx(&w, M::STONE_GOLEM));
    assert!(w.ending.game.is_none());
}

/// A dragon's scales grow into her skin, stay there, and come out again.
#[test]
fn a_dragons_scales_are_her_skin_until_she_is_back() {
    let mut w = hero();
    w.set_locale(Locale::En);
    let scales = pack_hero::carry_spe(&mut w, K::RED_DRAGON_SCALES, Buc::Uncursed, 0);
    w.setworn(Some(scales), WornMask::W_ARM);
    w.hero_props.get_mut(Prop::PolymorphControl).intrinsic = FROMOUTSIDE;
    let potion = pack_hero::carry_spe(&mut w, K::POT_POLYMORPH, Buc::Uncursed, 0);
    let at = pack_hero::index(&w, potion);
    w.step_player_action(ActionAst::Quaff(Some(at)));
    let said = pack_hero::act(&mut w, ActionAst::Answer(Reply::Text("red dragon".into())));
    assert_eq!(said[0], "You merge with your scaly armor.");
    assert_eq!(w.hero.umonnum, mndx(&w, M::RED_DRAGON));
    assert!(w.doname(scales).ends_with("(embedded in your skin)"));
    let at = pack_hero::index(&w, scales);
    let said = pack_hero::act(&mut w, ActionAst::TakeOff(at));
    assert!(
        said[0].starts_with("The dragon scales are merged with your skin!"),
        "{said:?}"
    );
    let (w, _) = last_turn_of_form(w);
    assert!(!w.hero.upolyd());
    assert!(w.owornmask(scales).contains(WornMask::W_ARM));
    assert!(!w.doname(scales).contains("embedded"));
}

/// A sprig of wolfsbane takes the beast out of her, and her out of it.
#[test]
fn wolfsbane_cures_a_werewolf() {
    let mut w = polymorphed(M::HUMAN_WEREWOLF, 5);
    let were = mndx(&w, M::HUMAN_WEREWOLF);
    w.set_ulycn(Some(were));
    let sprig = pack_hero::carry_spe(&mut w, K::SPRIG_OF_WOLFSBANE, Buc::Uncursed, 0);
    let at = pack_hero::index(&w, sprig);
    let said = pack_hero::act(&mut w, ActionAst::Eat(at));
    let cured = ["You feel purified.", "You return to human form!"];
    assert!(said.windows(2).any(|two| two == cured), "{said:?}");
    assert!(!w.hero.upolyd() && w.plight.ulycn.is_none());
}
