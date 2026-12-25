//! M7b Y1: the repairs of gate 1's findings on food (GR30-1 to GR30-6).

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, Ruleset};
use nethacked_sim::{ActionAst, Buc, GameEvent, HungerState, SimulationWorld};
use nethacked_types::{Locale, SlimingState};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn said(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn play(w: &mut SimulationWorld, act: ActionAst) -> Vec<String> {
    said(&w.step_player_action(act))
}

fn leave_her_alone(w: &mut SimulationWorld) {
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w.moveloop.debug_mongen = true;
}

fn alone() -> SimulationWorld {
    alone_on(5)
}

fn alone_on(seed: u64) -> SimulationWorld {
    let mut w = one_hero::new(seed);
    w.set_locale(Locale::En);
    leave_her_alone(&mut w);
    w
}

fn mndx(w: &SimulationWorld, pm: M) -> usize {
    let is = |d: &nethacked_data::MonsterDef| d.id == Some(pm);
    w.ruleset.monsters.iter().position(is).expect("species")
}

fn thing(w: &mut SimulationWorld, name: &str, at: ItemLocation) -> ItemId {
    let item = w.ruleset.create_item_record(name, at, Buc::Uncursed);
    w.arena.spawn_item(item.expect("a thing"))
}

fn letter(w: &SimulationWorld, id: ItemId) -> usize {
    w.invent().iter().position(|&i| i == id).expect("carried")
}

fn loaded(w: &SimulationWorld) -> SimulationWorld {
    let saved = w.to_save_json().expect("save");
    SimulationWorld::from_save_json(&saved, Ruleset::vanilla(), &w.ruleset_ref).expect("load")
}

/// She goes down the stairs she stands on.
fn down(w: &mut SimulationWorld) {
    let depth = w.depth;
    play(w, ActionAst::Descend);
    assert_eq!(w.depth, depth + 1);
    leave_her_alone(w);
}

fn up(w: &mut SimulationWorld) {
    let depth = w.depth;
    play(w, ActionAst::Ascend);
    assert_eq!(w.depth, depth - 1);
    leave_her_alone(w);
}

fn on_the_stairs() -> (SimulationWorld, ItemLocation) {
    let mut w = alone();
    let way = w.level.stairs_down;
    w.arena.actors[w.player_id].coord = way;
    let lying: Vec<_> = w.arena.items_at_floor(way);
    for id in lying {
        w.arena.destroy_item(id);
    }
    (w, ItemLocation::Floor(way))
}

/// save.c saveobjchn, restore.c restobjchn: the meal she left on a level goes
/// on when she is back; it is no new one. Her tin and her book are found
/// again too.
#[test]
fn a_meal_left_on_a_level_is_resumed() {
    let (mut w, here) = on_the_stairs();
    thing(&mut w, "food ration", here.clone());
    let tin = thing(&mut w, "tin", here.clone());
    let book = thing(&mut w, "spellbook of force bolt", here);
    w.moveloop.tin.tin = Some(tin);
    w.spells.spbook.book = Some(book);
    (w.player_nutrition, w.uhs) = (1450, HungerState::Satiated);
    play(&mut w, ActionAst::EatHere);
    while w.pending_question().expect("a question").text != "Continue eating?" {
        let text = w.pending_question().expect("a question").text;
        let ration = text.contains("food ration");
        play(
            &mut w,
            ActionAst::Answer(if ration { Reply::Yes } else { Reply::No }),
        );
    }
    play(&mut w, ActionAst::Answer(Reply::No));
    let (meal, eaten) = (w.moveloop.victual.clone(), w.conducts.food);
    assert!(meal.usedtime > 0 && !meal.eating, "{meal:?}");

    down(&mut w);
    let kept = w.moveloop.victual.piece;
    assert_eq!(kept, meal.piece, "it stands for C's o_id");
    let mut w = loaded(&w);
    up(&mut w);
    let name = |id: Option<ItemId>| w.arena.items.get(id.expect("kept")).map(|i| i.name.clone());
    assert_eq!(
        name(w.moveloop.victual.piece).as_deref(),
        Some("food ration")
    );
    assert_eq!(name(w.moveloop.tin.tin).as_deref(), Some("tin"));
    assert!(name(w.spells.spbook.book).is_some());
    assert_eq!(w.moveloop.victual.usedtime, meal.usedtime);

    w.player_nutrition = 500;
    play(&mut w, ActionAst::EatHere);
    let mut lines = Vec::new();
    while let Some(asked) = w.pending_question() {
        let ration = asked.text.contains("food ration");
        lines = play(
            &mut w,
            ActionAst::Answer(if ration { Reply::Yes } else { Reply::No }),
        );
    }
    assert!(lines.contains(&"You resume your meal.".into()), "{lines:?}");
    assert_eq!(w.conducts.food, eaten);
}

/// restore.c restobjchn (`spbook.o_id`): the spellbook she began and left on a
/// level is the one she goes on with.
#[test]
fn a_book_left_on_a_level_is_studied_on() {
    let (mut w, here) = on_the_stairs();
    let book = thing(&mut w, "spellbook of force bolt", here);
    w.spells.spbook.book = Some(book);
    w.spells.spbook.delay = -3;
    down(&mut w);
    let mut w = loaded(&w);
    up(&mut w);
    let book = w.spells.spbook.book.expect("kept");
    assert!(w.arena.items.get(book).is_some(), "the book that is there");
    play(&mut w, ActionAst::PickUp);
    let at = letter(&w, book);
    let lines = play(&mut w, ActionAst::Read(at));
    let on = "You continue your efforts to memorize the spell.";
    assert!(lines.contains(&on.into()), "{lines:?}");
}

/// eat.c cpostfx: the tin left on another level is not the one she eats, and
/// a shapeshifter's flesh feeds her no more for it.
#[test]
fn a_tin_on_another_level_is_not_eaten() {
    let (mut w, here) = on_the_stairs();
    w.moveloop.tin.tin = Some(thing(&mut w, "tin", here));
    down(&mut w);
    let corpse = corpse_of(&mut w, M::CHAMELEON);
    w.player_nutrition = 500;
    let gives = w.ruleset.monsters[mndx(&w, M::CHAMELEON)].corpse_nutrition as i32;
    let idx = letter(&w, corpse);
    let lines = play(&mut w, ActionAst::Eat(idx));
    let gained = w.player_nutrition - 500;
    assert!(w.moveloop.victual.piece.is_none(), "eaten up: {lines:?}");
    assert!(
        (1..=gives).contains(&gained),
        "{gained} of {gives}: {lines:?}"
    );
}

/// A fresh corpse of `pm` in her pack.
fn corpse_of(w: &mut SimulationWorld, pm: M) -> ItemId {
    let name = w.ruleset.monsters[mndx(w, pm)].name.to_uppercase();
    let corpse = w.mksobj(K::CORPSE, false, false);
    let item = &mut w.arena.items[corpse];
    item.corpse_species = Some(CorpseSpecies::Vanilla(name.replace(' ', "_")));
    w.addinv(corpse, &mut Vec::new())
}

/// She takes on the shape of `pm`.
fn become_a(w: &mut SimulationWorld, pm: M) {
    (w.hero.umonnum, w.hero.mh, w.hero.mhmax) = (mndx(w, pm), 30, 30);
}

/// A xorn in a game where that ring is of metal.
fn eats_rings_of_protection() -> SimulationWorld {
    let xorn = |seed| {
        let mut w = alone_on(seed);
        become_a(&mut w, M::XORN);
        let ring = w.mksobj(K::RIN_PROTECTION, false, false);
        w.is_edible(ring).then_some(w)
    };
    (1..20).find_map(xorn).expect("a metal ring")
}

/// eat.c eataccessory, do_wear.c find_ac: a ring of negative protection makes
/// her armor class worse than none would, and a save keeps it so.
#[test]
fn an_eaten_ring_may_take_protection_below_none() {
    let mut w = eats_rings_of_protection();
    w.find_ac();
    let ac = w.arena.actors[w.player_id].ac;
    assert_eq!(w.divine_protection, 0);
    for _ in 0..40 {
        let ring = w.mksobj(K::RIN_PROTECTION, false, false);
        w.arena.items[ring].enchantment = -3;
        let ring = w.addinv(ring, &mut Vec::new());
        w.player_nutrition = 500;
        let idx = letter(&w, ring);
        let lines = play(&mut w, ActionAst::Eat(idx));
        if lines.iter().any(|l| l.starts_with("Magic spreads")) {
            break; // two of three rings have an effect
        }
    }
    assert_eq!(w.divine_protection, -3);
    w = loaded(&w);
    w.find_ac();
    assert_eq!(w.arena.actors[w.player_id].ac, ac + 3);
}

/// eat.c edibility_prompts: her nose warns of green slime though she turns
/// into slime already; the warning is hers once.
#[test]
fn slime_is_warned_of_while_she_turns_into_slime() {
    let mut w = alone();
    w.hero.afflictions.sliming = Some(SlimingState { turns_remaining: 9 });
    assert!(w.slimed_left() > 0);
    w.hero.uedibility = true;
    let glob = w.mksobj(K::GLOB_OF_GREEN_SLIME, false, false);
    let glob = w.addinv(glob, &mut Vec::new());
    let idx = letter(&w, glob);
    play(&mut w, ActionAst::Eat(idx));
    let asked = w.pending_question().expect("a warning").text;
    assert!(asked.contains("something very dangerous"), "{asked}");
    play(&mut w, ActionAst::Answer(Reply::No));
    assert!(!w.hero.uedibility);
    assert!(w.arena.items.contains_key(glob));
}

/// Satiated, one bite from choking, and hungry by nature: what she eats now
/// comes up again and leaves her with 60.
fn too_full(w: &mut SimulationWorld) {
    for prop in [Prop::MagicalBreathing, Prop::Hunger] {
        w.set_intrinsic(prop, FROMOUTSIDE);
    }
    (w.player_nutrition, w.uhs) = (1990, HungerState::Satiated);
}

/// eat.c bite, newuhs: the hunger of a first bite that comes up again is told
/// at the end of the meal, against the state the meal began in.
#[test]
fn a_first_bite_that_comes_up_is_told_of_at_the_end() {
    let mut w = alone();
    too_full(&mut w);
    let ration = w.mksobj(K::FOOD_RATION, false, false);
    let ration = w.addinv(ration, &mut Vec::new());
    let idx = letter(&w, ration);
    let lines = play(&mut w, ActionAst::Eat(idx));
    let hungry: Vec<_> = lines.iter().filter(|l| l.contains("hungry")).collect();
    assert_eq!(hungry, ["You only feel hungry now."], "{lines:?}");
    assert!(w.moveloop.save_hs.is_none());
}

/// eat.c eatspecial: its `occupation` keeps the hunger of what is no food
/// quiet too, until the next look at it, which is after the ring's effect.
#[test]
fn what_is_no_food_comes_up_quietly() {
    let mut w = eats_rings_of_protection();
    for _ in 0..40 {
        let ring = w.mksobj(K::RIN_PROTECTION, false, false);
        let ring = w.addinv(ring, &mut Vec::new());
        play(&mut w, ActionAst::Wait); // she is done with vomiting
        too_full(&mut w);
        let idx = letter(&w, ring);
        let lines = play(&mut w, ActionAst::Eat(idx));
        assert!(w.player_nutrition <= 60, "{lines:?}");
        let at = |part: &str| lines.iter().position(|l| l.contains(part));
        if let Some(magic) = at("Magic spreads") {
            let hungry = at("hungry").unwrap_or(usize::MAX);
            return assert!(magic < hungry, "{lines:?}");
        }
    }
    panic!("no ring had an effect");
}

/// eat.c eatcorpse: old cockatrice that made her sick still tastes like
/// chicken to her, and how other meat tastes she is not told then.
#[test]
fn old_cockatrice_tastes_like_chicken_to_the_sick() {
    for (pm, chicken) in [(M::COCKATRICE, true), (M::JACKAL, false)] {
        let sick = (0..60).find_map(|seed| {
            let mut w = alone();
            w.set_intrinsic(Prop::StoneRes, FROMOUTSIDE);
            let corpse = corpse_of(&mut w, pm);
            w.arena.items[corpse].corpse_age = 60;
            w.player_nutrition = 500;
            let idx = letter(&w, corpse);
            one_hero::dice(&mut w, seed);
            let lines = play(&mut w, ActionAst::Eat(idx));
            lines.contains(&"You feel sick.".into()).then_some(lines)
        });
        let lines = sick.expect("old enough to make her sick");
        let tastes = |l: &&String| l.contains("tastes") || l.contains("chicken");
        let tastes: Vec<_> = lines.iter().filter(tastes).collect();
        match chicken {
            true => assert_eq!(tastes, ["This tastes just like chicken!"], "{lines:?}"),
            false => assert!(tastes.is_empty(), "{lines:?}"),
        }
    }
}
