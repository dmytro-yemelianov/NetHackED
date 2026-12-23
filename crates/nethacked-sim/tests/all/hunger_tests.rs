//! The hero's hunger states (C eat.c newuhs, unfaint, is_fainted) and the
//! helplessness life saving leaves (C end.c savelife; hack.c unmul).

use nethacked_arena::ItemLocation;
use nethacked_sim::attributes::Attr;
use nethacked_sim::{
    ActionAst, Buc, CharacterConfig, EndHow, GameEvent, HungerState, ItemKindId, Killer, RoleId,
    SimulationWorld,
};
use nethacked_types::Locale;
use rand::SeedableRng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The hero alone on her level.
fn alone(seed: u64, role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(seed, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w.moveloop.debug_mongen = true;
    (w.level.flags.nfountains, w.level.flags.nsinks) = (0, 0);
    w
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn wait(w: &mut SimulationWorld) -> Vec<String> {
    lines(&w.step_player_action(ActionAst::Wait))
}

/// Eats a fresh `food` from the hero's pack; the step's lines.
fn eat(w: &mut SimulationWorld, food: &str) -> Vec<String> {
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w.ruleset.create_item_record(food, at, Buc::Uncursed);
    let id = w.arena.spawn_item(item.expect("food"));
    let pack = w.arena.items_carried_by(w.player_id);
    let idx = pack.iter().position(|&i| i == id).expect("carried");
    lines(&w.step_player_action(ActionAst::Eat(idx)))
}

/// C newuhs: hungrier than 150 "You are beginning to feel hungry."; a
/// Valkyrie at 50 "Valkyrie needs food, badly!".
#[test]
fn the_hungry_and_weak_lines_are_cs() {
    let mut w = alone(3, RoleId::Valkyrie);
    w.player_nutrition = 151;
    assert!(wait(&mut w).contains(&"You are beginning to feel hungry.".into()));
    w.player_nutrition = 51;
    assert!(wait(&mut w).contains(&"Valkyrie needs food, badly!".into()));
}

/// C newuhs: from WEAK the hero always faints at FAINTING, for `10 -
/// u.uhunger / 10` turns, "fainted from lack of food"; she comes round
/// with "You regain consciousness." and `unfaint` makes her FAINTING
/// again.
#[test]
fn from_weak_she_faints_and_comes_round() {
    let mut w = alone(11, RoleId::Valkyrie);
    w.player_nutrition = 1;
    assert!(!w.fainted());
    assert!(wait(&mut w).contains(&"You faint from lack of food.".into()));
    assert!(w.fainted());
    assert_eq!(w.multi_reason(), Some("fainted from lack of food"));
    let mut log = Vec::new();
    for _ in 0..11 {
        log.extend(wait(&mut w));
        if log.iter().any(|l| l == "You regain consciousness.") {
            break;
        }
    }
    assert!(log.contains(&"You regain consciousness.".into()), "{log:?}");
    assert!(!w.fainted());
    assert_eq!(w.multi_reason(), None);
}

/// C newuhs: below `-(100 + 10 * Con)` a hero who does not faint this turn
/// starves: "You die from starvation.", once.
#[test]
fn she_starves_when_she_does_not_faint() {
    for (locale, line) in [
        (Locale::En, "You die from starvation."),
        (Locale::Uk, "Ви помираєте від голоду."),
    ] {
        let mut w = alone(4243, RoleId::Valkyrie);
        w.set_locale(locale);
        w.player_nutrition = -1000;
        let mut log = Vec::new();
        for _ in 0..300 {
            log.extend(wait(&mut w));
            if w.game_end().is_some() {
                break;
            }
        }
        assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::Starving));
        assert_eq!(log.iter().filter(|l| *l == line).count(), 1, "{log:?}");
    }
}

/// C savelife: `multi = -1` with "You survived that attempt on your
/// life." and, for the killer's ", while ...", "attempting to cheat
/// Death" (a Tourist: "being toyed with by Fate").
#[test]
fn life_saving_leaves_her_helpless_for_the_turn() {
    for (role, reason) in [
        (RoleId::Valkyrie, "attempting to cheat Death"),
        (RoleId::Tourist, "being toyed with by Fate"),
    ] {
        let mut w = alone(7, role);
        let at = ItemLocation::CarriedBy(w.player_id);
        let amulet = w
            .ruleset
            .create_item_record_by_id(ItemKindId::AMULET_OF_LIFE_SAVING, at, Buc::Uncursed)
            .expect("amulet");
        let worn_id = w.arena.spawn_item(amulet);
        w.setworn(Some(worn_id), nethacked_sim::WornMask::W_AMUL);
        w.player_nutrition = 100;
        w.moveloop.fainted = true;
        let log = lines(&w.end_game(EndHow::Died, Killer::an("jackal")));
        assert_eq!(
            log.last().map(String::as_str),
            Some("The medallion crumbles to dust!")
        );
        assert_eq!(w.hero.afflictions.transient.helpless, 1);
        assert_eq!(w.multi_reason(), Some(reason));
        assert!(!w.fainted(), "C init_uhunger");
        let log = wait(&mut w);
        assert_eq!(
            log.first().map(String::as_str),
            Some("You survived that attempt on your life.")
        );
        assert_eq!(w.multi_reason(), None);
    }
}

/// Starving with life saving: C prints the survived line before the
/// hero's next command.
#[test]
fn the_survived_line_follows_the_saved_death() {
    let mut w = alone(7, RoleId::Valkyrie);
    let at = ItemLocation::CarriedBy(w.player_id);
    let amulet = w
        .ruleset
        .create_item_record_by_id(ItemKindId::AMULET_OF_LIFE_SAVING, at, Buc::Uncursed)
        .expect("amulet");
    let worn_id = w.arena.spawn_item(amulet);
    w.setworn(Some(worn_id), nethacked_sim::WornMask::W_AMUL);
    w.player_nutrition = -1000;
    for _ in 0..300 {
        let log = wait(&mut w);
        if let Some(at) = log
            .iter()
            .position(|l| l == "The medallion crumbles to dust!")
        {
            assert_eq!(
                log[at + 1],
                "You survived that attempt on your life.",
                "{log:?}"
            );
            return;
        }
    }
    panic!("she never starved");
}

/// The new MoveLoop fields load from saves made before them.
#[test]
fn a_save_without_the_helplessness_fields_loads() {
    let mut w = alone(5, RoleId::Valkyrie);
    w.moveloop.fainted = true;
    let mut json: serde_json::Value = serde_json::from_str(&w.to_save_json().unwrap()).unwrap();
    let ml = json["moveloop"].as_object_mut().expect("moveloop");
    for key in ["nomovemsg", "multi_reason", "fainted"] {
        assert!(ml.remove(key).is_some(), "{key} is saved");
    }
    let back =
        SimulationWorld::from_save_json(&json.to_string(), w.ruleset.clone(), &w.ruleset_ref);
    let back = back.expect("loads");
    assert!(!back.fainted() && back.multi_reason().is_none());
}

/// C newuhs: a fainted hero who starves gets `u.uhs = STARVED` (so
/// `is_fainted()` is false) before "You die from starvation."; the
/// helplessness stays for the death record, its reason in end.c
/// fixup_death's word, "fainted".
#[test]
fn starving_while_fainted_ends_starved_not_fainted() {
    let faints = |seed| {
        let mut w = alone(6, RoleId::Valkyrie);
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        w.moveloop.debug_hunger = false;
        w.player_nutrition = -400;
        assert!(wait(&mut w).contains(&"You faint from lack of food.".into()));
        // she faints again when she comes to, until the die says she starves
        (w.fainted() && wait(&mut w).contains(&"You die from starvation.".into())).then_some(w)
    };
    let w = (0..50).find_map(faints).expect("one who starves fainted");
    assert!(!w.fainted());
    assert_eq!(w.hunger_state(), HungerState::Starved);
    assert_eq!(w.multi_reason(), Some("fainted"));
}

/// C u.uhs is STARVED only on the death path: a hero who lives below
/// `-(100 + 10 * Con)` (her faint roll passed) is Fainting.
#[test]
fn a_live_hero_below_the_starvation_line_is_fainting() {
    let lived = (0..100).any(|seed| turns_below_the_line(seed) > 0);
    assert!(lived, "she never lived below the line unfainted");
}

/// How many turns a starving hero is on her feet below C's line.
fn turns_below_the_line(seed: u64) -> usize {
    let mut w = alone(3, RoleId::Valkyrie);
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    w.moveloop.debug_hunger = false;
    w.progress.attr_base = [68, 7, 9, 14, 18, 10];
    w.player_nutrition = -262;
    let mut below = 0;
    for _ in 0..200 {
        w.step_player_action(ActionAst::Search);
        if w.game_end().is_some() {
            break;
        }
        assert_ne!(w.hunger_state(), HungerState::Starved);
        below += usize::from(w.player_nutrition < -280 && !w.fainted());
    }
    below
}

/// C newuhs: becoming Weak takes a point of Str (`ATEMP(A_STR) = -1`); a
/// meal gives it back at its end, where `done_eating`'s `newuhs(FALSE)`
/// compares the state the meal began in: "You only feel hungry now.".
#[test]
fn weak_takes_a_point_of_str_until_she_eats() {
    let mut w = alone(3, RoleId::Valkyrie);
    let strength = w.acurr(Attr::Str);
    w.player_nutrition = 51;
    assert!(wait(&mut w).contains(&"Valkyrie needs food, badly!".into()));
    assert_eq!(w.acurr(Attr::Str), strength - 1);
    let log = eat(&mut w, "apple");
    assert!(log.contains(&"You only feel hungry now.".into()), "{log:?}");
    assert_eq!(w.hunger_state(), HungerState::Hungry);
    assert_eq!(w.acurr(Attr::Str), strength);

    // Weak again, then a whole ration: Str is back when it is eaten.
    w.player_nutrition = 51;
    wait(&mut w);
    assert_eq!(w.acurr(Attr::Str), strength - 1);
    let log = eat(&mut w, "food ration");
    assert!(log.contains(&"You finish eating the food ration.".into()));
    assert_eq!(w.acurr(Attr::Str), strength);
}

/// C init_uhunger: life saving from starvation gives Weak's Str back.
#[test]
fn life_saving_from_starvation_gives_str_back() {
    let mut w = alone(7, RoleId::Valkyrie);
    let strength = w.acurr(Attr::Str);
    let at = ItemLocation::CarriedBy(w.player_id);
    let amulet = w
        .ruleset
        .create_item_record_by_id(ItemKindId::AMULET_OF_LIFE_SAVING, at, Buc::Uncursed)
        .expect("amulet");
    let worn_id = w.arena.spawn_item(amulet);
    w.setworn(Some(worn_id), nethacked_sim::WornMask::W_AMUL);
    w.player_nutrition = 51;
    wait(&mut w);
    w.player_nutrition = -1000;
    for _ in 0..300 {
        if wait(&mut w)
            .iter()
            .any(|l| l == "The medallion crumbles to dust!")
        {
            break;
        }
        assert_eq!(w.acurr(Attr::Str), strength - 1);
    }
    assert_eq!(w.player_nutrition, 900);
    assert_eq!(w.hunger_state(), HungerState::Normal);
    assert_eq!(w.acurr(Attr::Str), strength);
}
