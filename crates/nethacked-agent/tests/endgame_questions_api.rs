//! M6c F1: the endgame's questions (music.c `do_play_instrument`, apply.c
//! `use_candle`, do.c `doup`) through the command API, the text actions, MCP,
//! JSON-RPC and GraphQL; what `apply`, `read` and the altar offer; the look at
//! the endgame's squares; and the ascension through the command API.

use nethacked_agent::graphql::{create_schema, AppState, Authorized};
use nethacked_agent::jsonrpc::handle_jsonrpc_request;
use nethacked_agent::mcp::handle_mcp_request;
use nethacked_agent::{ActionArgs, AgentSession, Answer, Command, PromptKind, Reply};
use nethacked_i18n::Locale;
use nethacked_sim::Coord;
use nethacked_types::{Alignment, DbDir, DbUnder, Tile};
use serde_json::{json, Value};

const LOCALES: [Locale; 2] = [Locale::En, Locale::Uk];
const HORN: &str = r#"{"items":[{"name":"wooden flute"}]}"#;
const CANDLES: &str = r#"{"items":[{"name":"Candelabrum of Invocation","spe":0},
    {"name":"wax candle","qty":3}]}"#;
const CHARGING: &str = r#"{"items":[{"name":"wand of light","spe":0},
    {"name":"scroll of charging","buc":"uncursed"}]}"#;
const CLIMB: &str = r#"{}"#;
const CLIMB_WITH_IT: &str = r#"{"items":[{"name":"Amulet of Yendor"}]}"#;

fn staged(stage: &str, locale: Locale) -> AgentSession {
    let mut s = AgentSession::new(19).unwrap();
    s.set_dev(true);
    s.world_mut().locale = locale;
    s.stage(stage).unwrap();
    s
}

/// The command that raises a question, and the answers that see it through.
struct Case {
    stage: &'static str,
    action: &'static str,
    answers: &'static [&'static str],
}

const CASES: [Case; 6] = [
    // "Improvise?" n, then the five notes
    Case {
        stage: HORN,
        action: "apply",
        answers: &["n", "AAAAA"],
    },
    Case {
        stage: HORN,
        action: "apply",
        answers: &["y"],
    },
    // "Attach ... to ...?"
    Case {
        stage: CANDLES,
        action: "apply",
        answers: &["y"],
    },
    // "What do you want to charge?", the letter of the wand
    Case {
        stage: CHARGING,
        action: "read",
        answers: &["e"],
    },
    // "Beware, there will be no return!  Still climb?"
    Case {
        stage: CLIMB,
        action: "ascend",
        answers: &["y"],
    },
    Case {
        stage: CLIMB_WITH_IT,
        action: "ascend",
        answers: &["y"],
    },
];

/// The pack index the command takes: the last staged item, the candles.
fn index_of(s: &AgentSession) -> Option<usize> {
    Some(s.inventory().len() - 1)
}

type Step = fn(&mut AgentSession, &str, Value) -> Value;

fn by_name(s: &mut AgentSession, action: &str, args: Value) -> Value {
    let args = ActionArgs {
        index: args["index"].as_u64().map(|i| i as usize),
        text: args["text"].as_str().map(Into::into),
        ..Default::default()
    };
    json!(s.step_named(action, &args).unwrap())
}

fn with_action(action: &str, mut args: Value) -> Value {
    args["action"] = action.into();
    args
}

fn by_mcp(s: &mut AgentSession, action: &str, args: Value) -> Value {
    let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":
        {"name":"nethacked_step","arguments": with_action(action, args)}});
    let r = handle_mcp_request(s, &req.to_string()).unwrap();
    assert!(r.get("error").is_none(), "{r}");
    serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn by_jsonrpc(s: &mut AgentSession, action: &str, args: Value) -> Value {
    let req = json!({"jsonrpc":"2.0","id":1,"method":"nethacked.step",
        "params": with_action(action, args)});
    let r = handle_jsonrpc_request(s, &req.to_string()).unwrap();
    assert!(r.get("error").is_none(), "{r}");
    r["result"].clone()
}

#[test]
fn the_text_transports_answer_each_question() {
    let transports: [Step; 3] = [by_name, by_mcp, by_jsonrpc];
    for (step, locale) in transports.into_iter().zip(LOCALES.into_iter().cycle()) {
        for case in &CASES {
            let mut s = staged(case.stage, locale);
            let args = match case.action {
                "apply" | "read" => json!({ "index": index_of(&s) }),
                _ => json!({}),
            };
            let mut obs = step(&mut s, case.action, args);
            for answer in case.answers {
                let asked = obs["question"]["text"].as_str().expect(case.action);
                assert!(!asked.is_empty());
                obs = step(&mut s, "answer", json!({ "text": answer }));
            }
            assert!(obs["question"].is_null(), "{}: {obs}", case.action);
        }
    }
}

#[test]
fn the_command_api_answers_each_question() {
    for locale in LOCALES {
        for case in &CASES {
            let mut s = staged(case.stage, locale);
            let args = ActionArgs {
                index: matches!(case.action, "apply" | "read")
                    .then(|| index_of(&s))
                    .flatten(),
                ..Default::default()
            };
            s.step_named(case.action, &args).unwrap();
            for answer in case.answers {
                let Reply::Ask(p) = s.command(Command::Answer, &[]) else {
                    panic!("{}: not asked", case.action);
                };
                let answer = match p.kind {
                    PromptKind::YesNo { .. } => Answer::YesNo(answer.chars().next().unwrap()),
                    PromptKind::Text => Answer::Text(answer.to_string()),
                    PromptKind::Item { .. } => Answer::Item(answer.chars().next().unwrap()),
                    other => panic!("{other:?}"),
                };
                let r = s.command(Command::Answer, &[answer]);
                assert!(matches!(r, Reply::Done { .. }), "{r:?}");
            }
            assert!(s.pending_question().is_none(), "{}", case.action);
        }
    }
}

async fn gql(schema: &nethacked_agent::graphql::NetHackEDSchema, args: Value) -> Value {
    let list: Vec<String> = args
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect();
    let q = format!(
        "mutation {{ stepAction({}) {{ questionJson }} }}",
        list.join(", ")
    );
    let res = schema
        .execute(async_graphql::Request::new(q).data(Authorized(true)))
        .await;
    assert!(res.is_ok(), "{:?}", res.errors);
    res.data.into_json().unwrap()["stepAction"].clone()
}

#[tokio::test]
async fn graphql_answers_each_question() {
    std::env::set_var("NETHACKED_DEV", "1");
    for case in &CASES {
        // the same seed and stage give the same pack
        let index = index_of(&staged(case.stage, Locale::En));
        let schema = create_schema(AppState::new(19).unwrap());
        gql(&schema, json!({"action": "stage", "text": case.stage})).await;
        let args = match case.action {
            "apply" | "read" => json!({"action": case.action, "index": index}),
            other => json!({ "action": other }),
        };
        let mut said = gql(&schema, args).await;
        for answer in case.answers {
            assert!(said["questionJson"].is_string(), "{}: {said}", case.action);
            said = gql(&schema, json!({"action": "answer", "text": answer})).await;
        }
        assert!(said["questionJson"].is_null(), "{}: {said}", case.action);
    }
}

/// The letters the command's item prompt suggests; asking takes nothing.
fn suggested(s: &mut AgentSession, command: Command) -> Vec<char> {
    match s.command(command, &[]) {
        Reply::Ask(p) => match p.kind {
            PromptKind::Item { candidates, .. } => candidates.iter().map(|c| c.letter).collect(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

#[test]
fn apply_read_and_the_altar_offer_the_endgames_things() {
    let things = r#"{"items":[{"name":"wooden flute"},{"name":"Bell of Opening"},
        {"name":"Candelabrum of Invocation"},{"name":"wax candle","qty":7},
        {"name":"Book of the Dead"}]}"#;
    let mut s = staged(things, Locale::En);
    let pack = s.inventory();
    let mine: Vec<char> = pack[pack.len() - 5..].iter().map(|r| r.letter).collect();
    let applies = suggested(&mut s, Command::Apply);
    assert!(
        mine.iter().all(|l| applies.contains(l)),
        "{mine:?} {applies:?}"
    );
    assert!(suggested(&mut s, Command::Read).contains(&mine[4]));

    let amulet = r#"{"goto":"astral","items":[{"name":"Amulet of Yendor"}]}"#;
    let mut s = staged(amulet, Locale::En);
    s.stage(r#"{"terrain":[{"kind":"high_altar"}]}"#).unwrap();
    assert!(s.actions().contains(&"offer"), "{:?}", s.actions());
    let letter = s.inventory().last().unwrap().letter;
    assert_eq!(suggested(&mut s, Command::Offer), [letter]);
}

/// The look (C `do_screen_description`) at a square laid beside the hero.
fn looked(locale: Locale, tile: Tile) -> String {
    let mut s = staged("{}", locale);
    let at = s.world().hero_coord();
    let w = s.world_mut();
    let there = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter_map(|(dx, dy)| Coord::new((at.x as i32 + dx) as usize, (at.y as i32 + dy) as usize))
        .find(|&c| {
            *w.level.get_tile(c) == Tile::Room && w.arena.actors.values().all(|a| a.coord != c)
        })
        .expect("a floor beside her");
    w.level.set_tile(there, tile);
    w.vision_recalc();
    s.farlook(there)
}

#[test]
fn the_endgames_squares_have_a_word_in_both_languages() {
    let bridge = |open| Tile::Drawbridge {
        open,
        dir: DbDir::East,
        under: DbUnder::Moat,
    };
    let tiles = [
        (bridge(true), "lowered drawbridge"),
        (Tile::DrawbridgeWall, "raised drawbridge"),
        (bridge(false), "water"),
        (Tile::Water, "water"),
        (Tile::Cloud, "cloud"),
        (Tile::Air, "air"),
        (Tile::high_altar(Alignment::Lawful), "altar"),
    ];
    for (tile, word) in tiles {
        let en = looked(Locale::En, tile.clone());
        assert!(en.contains(word), "{tile:?}: {en}");
        let uk = looked(Locale::Uk, tile.clone());
        assert!(
            uk.chars().any(|c| ('а'..='я').contains(&c)),
            "{tile:?}: {uk}"
        );
    }
}

/// C `dosacrifice` on the Astral high altar of her own alignment, then C
/// `really_done`: the words of an ascension and its line in the record.
#[test]
fn the_offering_ends_the_game_ascended() {
    for locale in LOCALES {
        let amulet = r#"{"goto":"astral","items":[{"name":"Amulet of Yendor"}]}"#;
        let mut s = staged(amulet, locale);
        s.stage(r#"{"terrain":[{"kind":"high_altar"}]}"#).unwrap();
        s.set_end_context(2026, 20261224, Vec::new());
        let letter = s.inventory().last().unwrap().letter;
        let Reply::Done { observation, .. } = s.command(Command::Offer, &[Answer::Item(letter)])
        else {
            panic!("not offered");
        };
        assert!(observation.is_game_over);
        let mut answers = Vec::new();
        let ended = loop {
            match s.command(Command::Disclose, &answers) {
                Reply::Ask(p) => answers.push(match p.kind {
                    PromptKind::YesNo { .. } => Answer::YesNo('n'),
                    _ => Answer::Cancel,
                }),
                Reply::Ended(summary) => break summary,
                other => panic!("{other:?}"),
            }
        };
        assert!(
            ended.record_line.contains(",ascended"),
            "{}",
            ended.record_line
        );
        let words = match locale {
            Locale::En => "You went to your reward with",
            Locale::Uk => "Ви отримали свою нагороду з",
        };
        assert!(ended.dumplog.contains(words), "{}", ended.dumplog);
    }
}
