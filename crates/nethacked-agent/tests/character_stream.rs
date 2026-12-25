//! A character that an API draws for `random` is drawn on the stream its world goes on with
//! (C `options.c` seeds `rn2` once; role.c draws; `newgame` follows).

use nethacked_agent::graphql::{create_schema, AppState};
use nethacked_agent::mcp::handle_mcp_request;
use nethacked_agent::{AgentSession, Chooser, ChooserStep};
use nethacked_data::choice::{CharacterPicks, Pick};
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_data::PetType;
use nethacked_types::Locale;
use serde_json::{json, Value};

fn chooser_game(seed: u64, picks: CharacterPicks, keys: &str) -> AgentSession {
    let mut c = Chooser::new(seed, "Hero", PetType::Any, picks, Locale::En);
    let step = keys.chars().fold(c.step(), |_, k| c.key(k));
    assert_eq!(step, ChooserStep::Done);
    let session = c.into_session(Ruleset::vanilla(), RulesetRef::vanilla());
    session.expect("done").expect("a game")
}

/// C's `-@`: all four options random.
fn all_random() -> CharacterPicks {
    CharacterPicks {
        initrole: Pick::Random,
        initrace: Pick::Random,
        initgend: Pick::Random,
        initalign: Pick::Random,
        ..Default::default()
    }
}

fn mcp_game(seed: u64) -> AgentSession {
    let mut session = AgentSession::new(1).unwrap();
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
        "name": "nethacked_reset_with_character",
        "arguments": {"seed": seed, "role": "random"}}});
    let reply = handle_mcp_request(&mut session, &call.to_string()).expect("a reply");
    assert!(reply.get("error").is_none(), "{reply}");
    session
}

/// The first level, the hero and her kit, and the stream where they left it.
fn whole(session: &AgentSession) -> Value {
    serde_json::to_value(session.world()).unwrap()
}

fn who(session: &AgentSession) -> String {
    let w = session.world();
    let align = w.arena.actors[w.player_id].alignment;
    format!(
        "{:?} {:?} {:?} {align:?}",
        w.role_id, w.hero_race, w.arena.actors[w.player_id].sex
    )
}

#[test]
fn mcp_random_is_the_choosers_game_with_all_random() {
    for seed in 0..6 {
        let (api, keys) = (mcp_game(seed), chooser_game(seed, all_random(), ""));
        assert!(whole(&api) == whole(&keys), "seed {seed}");
    }
}

/// `a` draws gender before alignment, the options' checks the other way round, so the two
/// give one character for some seeds only; where they do, the game is the same.
#[test]
fn mcp_random_is_the_game_of_the_answer_a_for_the_same_character() {
    let same = (0..64u64).find_map(|seed| {
        let a = chooser_game(seed, Default::default(), "a");
        let api = mcp_game(seed);
        (who(&a) == who(&api)).then_some((seed, a, api))
    });
    let (seed, a, api) = same.expect("a seed with one character both ways");
    assert!(whole(&api) == whole(&a), "seed {seed}");
}

#[tokio::test]
async fn graphql_random_is_the_choosers_game() {
    let schema = create_schema(AppState::new(1).unwrap());
    let reset = r#"mutation { resetWithCharacter(seed: 7, role: "random") { success } }"#;
    for query in [reset, "{ observationJson inventory }"] {
        let res = schema.execute(query).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        if query != reset {
            let data = res.data.into_json().unwrap();
            let obs = data["observationJson"].as_str().unwrap();
            let obs: Value = serde_json::from_str(obs).unwrap();
            let keys = chooser_game(7, all_random(), "");
            assert_eq!(obs["ascii_map"], keys.get_observation().ascii_map);
            let kit = serde_json::to_value(keys.inventory_rows()).unwrap();
            assert_eq!(data["inventory"], kit);
        }
    }
}
