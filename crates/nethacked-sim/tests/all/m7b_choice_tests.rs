//! M7b X2: the choice of a character before there is a world.

use nethacked_core::Reply;
use nethacked_data::choice::{CharacterPicks, Pick};
use nethacked_data::{CharacterConfig, Gender, PetType, RaceId, RoleId};
use nethacked_sim::oracle::{parse, replay_role_init};
use nethacked_sim::{CharacterChoice, ChoiceAsk, SimulationWorld};
use nethacked_types::{Alignment, Locale};
use rand::Rng;

use crate::m7b_new_game_tests::config_of;

/// A full character skips the choice and draws nothing: `newgame` is the one a
/// seed and a config make.
#[test]
fn a_full_config_draws_nothing_before_newgame() {
    let config = CharacterConfig {
        role: RoleId::Wizard,
        ..Default::default()
    };
    let mut choice = CharacterChoice::from_config(7, config.clone());
    let json = |c: &CharacterConfig| serde_json::to_string(c).ok();
    assert_eq!(choice.config().as_ref().and_then(json), json(&config));
    assert!(choice.pending_question().is_none());
    let mut fresh = CharacterChoice::new(7, "a".into(), PetType::Any, Default::default());
    assert_eq!(
        choice.rng.random_range(0..1000u32),
        fresh.rng.random_range(0..1000u32)
    );
    let choice = CharacterChoice::from_config(7, config.clone());
    let game = choice.newgame().expect("all picked");
    let same = SimulationWorld::new_with_character(7, config);
    assert_eq!((game.seed, game.rng), (same.seed, same.rng));
    assert_eq!(game.level.tiles, same.level.tiles);
}

/// `newgame` goes on with the stream where the choice left it.
#[test]
fn newgame_goes_on_with_the_choices_stream() {
    let config = CharacterConfig::default();
    let mut choice = CharacterChoice::from_config(7, config.clone());
    choice.rng.random_range(0..1000u32);
    let game = choice.newgame().expect("all picked");
    let same = SimulationWorld::new_with_character(7, config);
    assert_eq!(game.seed, same.seed);
    assert_ne!(game.rng, same.rng);
}

/// An open or random pick leaves no character; the question is saved with the
/// choice, and its answer takes it.
#[test]
fn an_open_choice_keeps_its_picks_and_its_question() {
    let picks = CharacterPicks {
        initrole: Pick::Random,
        ..Default::default()
    };
    let mut choice = CharacterChoice::new(3, "a".into(), PetType::Any, picks.clone());
    assert!(choice.config().is_none());
    choice.ask(ChoiceAsk::Race, "Pick a race".into(), vec!["human".into()]);
    let json = serde_json::to_string(&choice).unwrap();
    let mut back: CharacterChoice = serde_json::from_str(&json).unwrap();
    assert_eq!((&back.picks, &back.question), (&picks, &choice.question));
    let view = back.pending_question().expect("asked");
    assert_eq!((view.text.as_str(), view.rows.len()), ("Pick a race", 1));
    back.answer(&Reply::Text("h".into()), Locale::En);
    assert!(back.question.is_some(), "another kind of reply");
    back.answer(&Reply::Picks(vec![(0, 0)]), Locale::En);
    assert_ne!(back.question, choice.question, "another question");
    assert!(back.newgame().is_none());
}

/// What the options leave to chance is drawn with C's numbers, and is what C's hero was.
// C: role.c role_init, randrole_filtered, randrace, randalign
#[test]
fn role_init_draws_what_the_options_leave_open() {
    let all = CharacterPicks {
        initrole: Pick::Random,
        initrace: Pick::Random,
        initgend: Pick::Random,
        initalign: Pick::Random,
        filter: Default::default(),
    };
    let wizard = CharacterPicks {
        initrole: Pick::Is(RoleId::Wizard),
        ..all.clone()
    };
    let monk = CharacterPicks {
        initrole: Pick::Is(RoleId::Monk),
        initrace: Pick::Is(RaceId::Human),
        initgend: Pick::Is(Gender::Female),
        ..all.clone()
    };
    let numbered = (1..=6).map(|n| (n.to_string(), all.clone()));
    let named = [("race".into(), wizard), ("align".into(), monk)];
    for (name, picks) in numbered.chain(named) {
        let path = format!("../../tests/oracle/traces/r-random-{name}.trace");
        let trace = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let choice = replay_role_init(&trace, picks).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            parts(&choice.config()),
            parts(&Some(config_of(&trace))),
            "{name}"
        );
    }
}

pub(crate) fn parts(c: &Option<CharacterConfig>) -> Option<(RoleId, RaceId, Gender, Alignment)> {
    let c = c.as_ref()?;
    Some((c.role, c.race, c.gender, c.alignment))
}
