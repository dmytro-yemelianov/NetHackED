//! C's occupations: a meal (eat.c doeat, start_eating, bite, eatfood,
//! done_eating) and a counted search (cmd.c timed_occupation) run inside one
//! step a move at a time; an attack (mhitu.c hitmu, missmu) or a monster next
//! to the hero (hack.c monster_nearby) stops them with C's line
//! (allmain.c stop_occupation), and a death ends the step at once.

#[path = "support/turn.rs"]
mod turn;

use nethacked_arena::ItemLocation;
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, Buc, Coord, GameEvent, MonsterSpeciesId, SimulationWorld, Tile};
use nethacked_types::Locale;
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(10, 10);
const EAST: Coord = Coord::new_unchecked(11, 10);

/// The hero alone in a room, at full HP and Pw, with C's quiet debug flags.
fn world() -> SimulationWorld {
    let mut w = one_hero::new(413);
    w.set_locale(Locale::En);
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.arena.items.clear();
    w.set_uwep(None);
    w.level.traps.clear();
    w.level.engravings.clear();
    for (x, y) in (6..=14).flat_map(|x| (6..=14).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.arena.actors.get_mut(w.player_id).unwrap().coord = HERE;
    w.player_nutrition = 900;
    w.rng = ChaCha8Rng::seed_from_u64(0);
    turn::quiet(&mut w);
    w
}

/// Puts the catalogue's `name` in the hero's pack; its inventory index.
fn carry(w: &mut SimulationWorld, name: &str) -> usize {
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w
        .ruleset
        .create_item_record(name, at, Buc::Uncursed)
        .unwrap();
    let id = w.arena.spawn_item(item);
    let pack = w.arena.items_carried_by(w.player_id);
    pack.iter().position(|&i| i == id).unwrap()
}

/// A hostile `species` at `at`, ready to move (`movement`) or not.
fn monster(w: &mut SimulationWorld, species: MonsterSpeciesId, at: Coord, movement: u32) {
    let id = w.spawn_monster_near(species, at).unwrap();
    let m = w.arena.actors.get_mut(id).unwrap();
    (m.coord, m.is_peaceful, m.is_tame, m.movement) = (at, false, false, movement);
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

#[test]
fn meal_takes_c_turns() {
    let mut w = world();
    w.player_nutrition = 500;
    let idx = carry(&mut w, "food ration");
    let moves = w.scheduler.turn;
    let mut control = w.rng.clone();
    let events = w.step_player_action(ActionAst::Eat(idx));
    // C doeat: reqtime = oc_delay 5, nmod = -(800 / 5). start_eating takes
    // the first bite, eatfood four more, and the sixth move finishes.
    turn::hero_turns(&mut control, &w, moves, 6);
    assert_eq!(w.scheduler.turn, moves + 6);
    assert_eq!(w.player_nutrition, 1300);
    let want = [
        "This satiates your stomach!",
        "You finish eating the food ration.",
    ];
    assert_eq!(lines(&events), want);
    assert!(w.arena.items_carried_by(w.player_id).is_empty());
    assert_eq!((w.occupation(), w.interrupted()), (None, false));
    assert_eq!(w.rng.next_u64(), control.next_u64(), "C's draws, six turns");
}

#[test]
fn hit_interrupts_eating() {
    let mut w = world();
    let idx = carry(&mut w, "food ration");
    // Ready to attack in the first monster pass: C hitmu or missmu ends
    // with stop_occupation, before the meal's next bite.
    monster(&mut w, MonsterSpeciesId::JACKAL, EAST, 12);
    let events = w.step_player_action(ActionAst::Eat(idx));
    let l = lines(&events);
    let stop = "You stop eating the food ration.";
    let at = l.iter().position(|m| m == stop).expect("C's line");
    assert!(at > 0 && l[at - 1].contains("jackal"), "{l:?}");
    assert_eq!(l.iter().filter(|m| *m == stop).count(), 1, "{l:?}");
    assert!(w.interrupted());
    assert_eq!(w.player_nutrition, 900 + 160, "one bite");
    // Back at the same ration, the meal resumes where it stopped; past
    // 1500 nutrition C lesshungry warns once and the meal ends "finally".
    w.arena.actors.retain(|id, _| id == w.player_id);
    let events = w.step_player_action(ActionAst::Eat(idx));
    let want = [
        "You resume your meal.",
        "You're having a hard time getting all of it down.",
        "You're finally finished.",
    ];
    assert_eq!(lines(&events), want);
    assert_eq!(w.player_nutrition, 900 + 800);
    assert!(w.arena.items_carried_by(w.player_id).is_empty());
}

#[test]
fn monster_nearby_stops_the_meal_after_its_bite() {
    let mut w = world();
    let idx = carry(&mut w, "food ration");
    // Out of movement: it cannot attack in the first pass. C's next pass
    // runs eatfood first and then monster_nearby: a second bite, then stop.
    monster(&mut w, MonsterSpeciesId::JACKAL, EAST, 0);
    let events = w.step_player_action(ActionAst::Eat(idx));
    let l = lines(&events);
    assert_eq!(
        l.first().map(String::as_str),
        Some("You stop eating the food ration.")
    );
    assert_eq!(w.player_nutrition, 900 + 2 * 160, "two bites");
    assert_eq!(w.occupation(), None);
}

#[test]
fn death_during_meal_ends_once() {
    let mut w = world();
    w.arena.actors[w.player_id].hp = 1;
    let idx = carry(&mut w, "food ration");
    // A soldier ant (level 3) always hits an unarmoured hero.
    monster(&mut w, MonsterSpeciesId::SOLDIER_ANT, EAST, 12);
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Eat(idx));
    let l = lines(&events);
    let die = Messages::you_die(Locale::En);
    assert_eq!(l.iter().filter(|m| *m == die).count(), 1, "{l:?}");
    assert!(!l.iter().any(|m| m.starts_with("You stop")), "{l:?}");
    assert!(w.ending.game.is_some());
    assert_eq!(w.scheduler.turn, turn, "no further turn");
    assert!(w.step_player_action(ActionAst::Eat(idx)).is_empty());
}

#[test]
fn death_during_counted_search_ends_once() {
    let mut w = world();
    w.arena.actors[w.player_id].hp = 1;
    monster(&mut w, MonsterSpeciesId::SOLDIER_ANT, EAST, 12);
    w.moveloop.multi = 20;
    let events = w.step_player_action(ActionAst::Search);
    let die = Messages::you_die(Locale::En);
    assert_eq!(lines(&events).iter().filter(|m| *m == die).count(), 1);
    assert!(w.ending.game.is_some());
    assert!(w.step_player_action(ActionAst::Search).is_empty());
}

#[test]
fn counted_search_stops_when_a_monster_is_next_to_the_hero() {
    let mut w = world();
    let moves = w.scheduler.turn;
    monster(&mut w, MonsterSpeciesId::JACKAL, EAST, 0);
    // C "20s": parse leaves 19, rhack searches and sets the timed
    // occupation; the next move searches, counts down, then stops.
    w.moveloop.multi = 20;
    let events = w.step_player_action(ActionAst::Search);
    let l = lines(&events);
    assert_eq!(l.first().map(String::as_str), Some("You stop searching."));
    assert_eq!(l.iter().filter(|m| m.starts_with("You stop")).count(), 1);
    assert_eq!(w.scheduler.turn, moves + 2);
    assert_eq!((w.moveloop.multi, w.interrupted()), (0, true));
}

#[test]
fn monster_nearby_matches_c() {
    let mut w = world();
    assert!(!w.monster_nearby(), "alone");
    monster(&mut w, MonsterSpeciesId::JACKAL, EAST, 0);
    let jackal = w
        .arena
        .actors
        .iter()
        .find(|(id, _)| *id != w.player_id)
        .unwrap()
        .0;
    assert!(w.monster_nearby(), "a hostile jackal next to her");
    let set = |w: &mut SimulationWorld, f: &dyn Fn(&mut nethacked_arena::ActorRecord)| {
        f(w.arena.actors.get_mut(jackal).unwrap());
        w.monster_nearby()
    };
    assert!(!set(&mut w, &|m| m.is_peaceful = true), "peaceful");
    w.hero.afflictions.transient.hallucinating = 5;
    assert!(set(&mut w, &|_| {}), "C: any monster when hallucinating");
    w.hero.afflictions.transient.hallucinating = 0;
    assert!(
        !set(&mut w, &|m| (m.is_peaceful, m.is_tame) = (true, true)),
        "tame"
    );
    assert!(set(&mut w, &|m| (m.is_peaceful, m.is_tame) = (false, false)));
    assert!(
        !set(&mut w, &|m| m.coord = Coord::new_unchecked(12, 10)),
        "two squares off"
    );
    assert!(
        set(&mut w, &|m| m.coord = Coord::new_unchecked(9, 11)),
        "diagonal"
    );
    w.level
        .set_engraving(HERE, Engraving::new("Elbereth", EngravingMedium::Burned));
    assert!(!w.monster_nearby(), "C onscary: Elbereth under the hero");
    w.level.engravings.clear();
    assert!(!set(&mut w, &|m| m.is_dead = true), "dead");
    // C noattacks: an acid blob's only attack is passive.
    w.arena.actors.retain(|id, _| id == w.player_id);
    monster(&mut w, MonsterSpeciesId::ACID_BLOB, EAST, 0);
    assert!(!w.monster_nearby(), "no attacks");
}

#[test]
fn occupation_state_is_saved_and_old_saves_load_without_it() {
    let mut w = world();
    let idx = carry(&mut w, "food ration");
    monster(&mut w, MonsterSpeciesId::JACKAL, EAST, 12);
    w.step_player_action(ActionAst::Eat(idx));
    assert!(w.moveloop.victual.piece.is_some(), "a meal left off");
    let back: SimulationWorld = serde_json::from_value(serde_json::to_value(&w).unwrap()).unwrap();
    assert_eq!(back.moveloop, w.moveloop);
    let mut v = serde_json::to_value(&w).unwrap();
    let ml = v["moveloop"].as_object_mut().unwrap();
    for key in ["occupation", "victual", "interrupted"] {
        assert!(ml.remove(key).is_some(), "{key}");
    }
    let old: SimulationWorld = serde_json::from_value(v).unwrap();
    assert_eq!(old.moveloop.victual, Default::default());
    assert_eq!(
        (old.moveloop.occupation.clone(), old.moveloop.interrupted),
        (None, false)
    );
}

#[test]
fn partly_eaten_food_keeps_what_is_left_of_it() {
    // eat.c doeat: reqtime = rounddiv(5 * 400, 800) = 3, nmod = -(400 / 3).
    let mut w = world();
    w.player_nutrition = 500;
    let idx = carry(&mut w, "food ration");
    let id = w.invent()[idx];
    w.arena.items[id].obj.oeaten = 400;
    let moves = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Eat(idx));
    let want = [
        "You begin eating an uncursed partly eaten food ration.",
        "You finish eating the food ration.",
    ];
    assert_eq!(lines(&events), want);
    assert_eq!(w.player_nutrition, 500 + 3 * 133);
    assert_eq!(w.scheduler.turn, moves + 4);
    assert!(w.invent().is_empty());
}

#[test]
fn one_of_a_stack_is_split_off_to_be_eaten() {
    // eat.c touchfood: the piece has a letter and a weight of its own, and
    // the rest of the stack stays whole.
    let mut w = world();
    let idx = carry(&mut w, "food ration");
    let stack = w.invent()[idx];
    w.arena.items[stack].quantity = 3;
    monster(&mut w, MonsterSpeciesId::JACKAL, EAST, 12);
    w.step_player_action(ActionAst::Eat(idx));
    let pack = w.invent();
    let items: Vec<_> = pack.iter().map(|id| &w.arena.items[*id]).collect();
    let of = |whole: bool| {
        let found = items.iter().find(|i| (i.obj.oeaten == 0) == whole);
        found.expect("the stack and the piece")
    };
    assert_eq!(items.len(), 2);
    assert_eq!((of(true).quantity, of(true).weight), (2, 40));
    assert_eq!((of(false).quantity, of(false).obj.oeaten), (1, 640));
    assert_eq!(of(false).weight, 16, "eaten_stat: 20 * 640 / 800");
    assert_ne!(of(true).obj.invlet, of(false).obj.invlet);
}
