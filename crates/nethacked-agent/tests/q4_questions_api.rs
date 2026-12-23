//! M5c Z2: the priest's offer and the guard's name are `Text` questions on every API
//! (priest.c `priest_talk`, minion.c `bribe`, vault.c `invault`).

use nethacked_agent::graphql::{create_schema, AppState, Authorized};
use nethacked_agent::jsonrpc::handle_jsonrpc_request;
use nethacked_agent::mcp::handle_mcp_request;
use nethacked_agent::{ActionArgs, AgentSession, Answer, Command, PromptKind, Reply};
use nethacked_i18n::Locale;
use nethacked_sim::question::QuestionKind;
use nethacked_types::Direction;
use serde_json::{json, Value};

#[path = "support/made.rs"]
mod support_made;

const TEMPLE: &str = r#"{"room":{"temple":{}},"items":[{"name":"gold piece","qty":5000}]}"#;
const VAULT: &str = r#"{"room":{"vault":{}}}"#;
const LOCALES: [Locale; 2] = [Locale::En, Locale::Uk];

fn name_prompt() -> String {
    "\"Hello stranger, who are you?\" -".into()
}

fn staged(stage: &str, locale: Locale) -> AgentSession {
    let mut s = AgentSession::new(19).unwrap();
    s.set_dev(true);
    s.world_mut().locale = locale;
    s.stage(stage).unwrap();
    s
}

/// The direction from the hero to the priest, two steps north of where she was staged.
fn towards_the_priest(s: &AgentSession) -> (Direction, &'static str) {
    let w = s.world();
    let priest = w.findpriest(3).expect("the priest");
    let (me, him) = (w.hero_coord(), w.arena.actors[priest].coord);
    let step = (him.x as i32 - me.x as i32, him.y as i32 - me.y as i32);
    let all = [
        (Direction::North, "north"),
        (Direction::South, "south"),
        (Direction::East, "east"),
        (Direction::West, "west"),
        (Direction::NorthEast, "northeast"),
        (Direction::NorthWest, "northwest"),
        (Direction::SouthEast, "southeast"),
        (Direction::SouthWest, "southwest"),
    ];
    all.into_iter()
        .find(|(d, _)| (d.delta().0 as i32, d.delta().1 as i32) == step)
        .expect("next to her")
}

fn lines(r: Reply) -> Vec<String> {
    match r {
        Reply::Done { messages, .. } => messages,
        other => panic!("expected Done, got {other:?}"),
    }
}

/// The larger of the two sums the priest suggests.
fn suggested(text: &str) -> u32 {
    let sums = text.split(|c: char| !c.is_ascii_digit());
    sums.filter_map(|n| n.parse().ok()).max().expect("a sum")
}

fn walk_up(s: &mut AgentSession) {
    for _ in 0..2 {
        s.step(nethacked_sim::ActionAst::Move(Direction::North))
            .unwrap();
    }
}

/// The command API of the terminal and the page: the priest asks, after `Command::Chat`.
fn at_the_offer(locale: Locale) -> (AgentSession, String) {
    let mut s = staged(TEMPLE, locale);
    walk_up(&mut s);
    let (dir, _) = towards_the_priest(&s);
    lines(s.command(Command::Chat, &[Answer::Direction(dir)]));
    let q = s.pending_question().expect("the priest asks");
    assert_eq!(q.kind, QuestionKind::Text);
    (s, q.text)
}

fn at_the_name(locale: Locale) -> AgentSession {
    let mut s = staged(VAULT, locale);
    s.step(nethacked_sim::ActionAst::Wait).unwrap();
    let q = s.pending_question().expect("the guard asks");
    assert_eq!(q.kind, QuestionKind::Text);
    if locale == Locale::En {
        assert_eq!(q.text, name_prompt());
    }
    s
}

fn gold(s: &AgentSession) -> u32 {
    s.world().player_gold
}

#[test]
fn the_command_api_takes_a_donation_and_escape() {
    for locale in LOCALES {
        let (mut s, asked) = at_the_offer(locale);
        let Reply::Ask(p) = s.command(Command::Answer, &[]) else {
            panic!("a line");
        };
        assert_eq!(
            (p.text.as_str(), p.kind),
            (asked.as_str(), PromptKind::Text)
        );
        let high = suggested(&asked);
        let said = lines(s.command(Command::Answer, &[Answer::Text(high.to_string())]));
        assert!(!said.is_empty() && s.pending_question().is_none());
        assert_eq!(gold(&s), 5000 - high);
        let (mut s, _) = at_the_offer(locale);
        lines(s.command(Command::Answer, &[Answer::Cancel]));
        assert_eq!(gold(&s), 5000);
        assert!(s.pending_question().is_none());
    }
}

#[test]
fn the_command_api_answers_the_guard_and_asks_again_for_an_empty_name() {
    for locale in LOCALES {
        let mut s = at_the_name(locale);
        let asked = s.pending_question().unwrap();
        lines(s.command(Command::Answer, &[Answer::Text(" ".into())]));
        assert_eq!(s.pending_question(), Some(asked));
        let said = lines(s.command(Command::Answer, &[Answer::Text("Croesus".into())]));
        assert!(!said.is_empty() && s.pending_question().is_none());
        assert!(s.world_mut().findgd().is_none(), "the guard goes");
        let mut s = at_the_name(locale);
        lines(s.command(Command::Answer, &[Answer::Cancel]));
        assert!(s.pending_question().is_none() && s.world_mut().findgd().is_some());
    }
}

/// One `step` of a text transport: the observation's JSON.
type Step = fn(&mut AgentSession, &str, Option<&str>) -> Value;

fn by_name(s: &mut AgentSession, action: &str, text: Option<&str>) -> Value {
    let args = ActionArgs {
        text: text.map(Into::into),
        ..Default::default()
    };
    json!(s.step_named(action, &args).unwrap())
}

fn by_mcp(s: &mut AgentSession, action: &str, text: Option<&str>) -> Value {
    let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":
        {"name":"nethacked_step","arguments":{"action": action, "text": text.unwrap_or("")}}});
    let r = handle_mcp_request(s, &req.to_string()).unwrap();
    assert!(r.get("error").is_none(), "{r}");
    serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn by_jsonrpc(s: &mut AgentSession, action: &str, text: Option<&str>) -> Value {
    let req = json!({"jsonrpc":"2.0","id":1,"method":"nethacked.step",
        "params":{"action": action, "text": text.unwrap_or("")}});
    let r = handle_jsonrpc_request(s, &req.to_string()).unwrap();
    assert!(r.get("error").is_none(), "{r}");
    r["result"].clone()
}

#[test]
fn the_text_transports_answer_both_questions() {
    let transports: [Step; 3] = [by_name, by_mcp, by_jsonrpc];
    for step in transports {
        let (mut s, asked) = at_the_offer(Locale::En);
        let high = suggested(&asked);
        let obs = step(&mut s, "answer", Some(&high.to_string()));
        assert!(obs["question"].is_null(), "{obs}");
        assert_eq!(gold(&s), 5000 - high);
        let (mut s, _) = at_the_offer(Locale::En);
        assert!(step(&mut s, "answer_quit", None)["question"].is_null());
        assert_eq!(gold(&s), 5000);
        let mut s = at_the_name(Locale::En);
        let obs = step(&mut s, "answer", Some(""));
        assert_eq!(obs["question"]["text"], name_prompt(), "asked again");
        assert!(step(&mut s, "answer", Some("Croesus"))["question"].is_null());
        assert!(s.world_mut().findgd().is_none());
        let mut s = at_the_name(Locale::En);
        assert!(step(&mut s, "answer_quit", None)["question"].is_null());
        assert!(s.world_mut().findgd().is_some());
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
        "mutation {{ stepAction({}) {{ questionJson events }} }}",
        list.join(", ")
    );
    let res = schema
        .execute(async_graphql::Request::new(q).data(Authorized(true)))
        .await;
    assert!(res.is_ok(), "{:?}", res.errors);
    res.data.into_json().unwrap()["stepAction"].clone()
}

fn question_of(step: &Value) -> Option<Value> {
    let q = step["questionJson"].as_str()?;
    Some(serde_json::from_str(q).unwrap())
}

#[tokio::test]
async fn graphql_answers_both_questions() {
    std::env::set_var("NETHACKED_DEV", "1");
    // the seed and stage of `staged` give the same temple
    let mut same = staged(TEMPLE, Locale::En);
    walk_up(&mut same);
    let dir = towards_the_priest(&same).1;
    for quit in [false, true] {
        let schema = create_schema(AppState::new(19).unwrap());
        gql(&schema, json!({"action": "stage", "text": TEMPLE})).await;
        for _ in 0..2 {
            gql(&schema, json!({"action": "move", "direction": "north"})).await;
        }
        let asked = gql(&schema, json!({"action": "chat", "direction": dir})).await;
        let q = question_of(&asked).expect("the priest asks");
        assert_eq!(q["kind"], "Text");
        let high = suggested(q["text"].as_str().unwrap()).to_string();
        let args = if quit {
            json!({"action": "answer_quit"})
        } else {
            json!({"action": "answer", "text": high})
        };
        let said = gql(&schema, args).await;
        assert!(question_of(&said).is_none());
        assert_eq!(said["events"].to_string().contains("You refuse."), quit);
    }
    for reply in [
        json!({"action": "answer", "text": "Croesus"}),
        json!({"action": "answer_quit"}),
    ] {
        let schema = create_schema(AppState::new(19).unwrap());
        gql(&schema, json!({"action": "stage", "text": VAULT})).await;
        let asked = gql(&schema, json!({"action": "wait"})).await;
        assert_eq!(question_of(&asked).unwrap()["text"], name_prompt());
        let again = gql(&schema, json!({"action": "answer", "text": ""})).await;
        assert_eq!(question_of(&again).unwrap()["text"], name_prompt());
        assert!(question_of(&gql(&schema, reply).await).is_none());
    }
}

// C: apply.c dorub (:1806-1812): the wield and the rub follow one command
#[test]
fn a_lamp_not_in_hand_is_rubbed_by_one_command() {
    let mut s = staged(r#"{"items":[{"name":"oil lamp"}]}"#, Locale::En);
    support_made::open_floor(s.world_mut()); // no pet to be heard
    let lamp = s.inventory().last().expect("the lamp").letter;
    let turn = s.world().scheduler.turn;
    let said = lines(s.command(Command::Rub, &[Answer::Item(lamp)]));
    assert!(said[0].starts_with("You now wield "), "{said:?}");
    assert_eq!(said[1..], ["Nothing happens."]);
    assert_eq!(s.world().scheduler.turn, turn + 2);
}
