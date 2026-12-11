//! The hero's hunger states (C eat.c newuhs, unfaint, is_fainted) and the
//! helplessness life saving leaves (C end.c savelife; hack.c unmul).

use nethacked_arena::ItemLocation;
use nethacked_sim::{
    ActionAst, Buc, CharacterConfig, EndHow, GameEvent, ItemKindId, Killer, RoleId, SimulationWorld,
};
use nethacked_types::Locale;

/// The hero alone on her level.
fn alone(seed: u64, role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(seed, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w.moveloop.debug_mongen = true;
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
        w.equipment.amulet = Some(w.arena.spawn_item(amulet));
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
    w.equipment.amulet = Some(w.arena.spawn_item(amulet));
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
