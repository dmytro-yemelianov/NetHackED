//! M4 A4: the pending question on every transport. A question is staged with
//! the dev-only `stage` action; the engine gives every word of it. The command
//! API (terminal and browser) asks it as a yes/no, text or menu prompt; MCP
//! (and JSON-RPC, GraphQL) carry it in the observation and take `answer`.

use nethacked_agent::mcp::handle_mcp_request;
use nethacked_agent::{AgentSession, Answer, Command, Prompt, PromptKind, Reply};
use nethacked_i18n::Messages;
use nethacked_sim::question::QuestionKind;
use serde_json::{json, Value};

const KINDS: &[(&str, &str, QuestionKind)] = &[
    ("lift", "Continue lifting?", QuestionKind::YesNoQuit),
    ("wish", "For what do you wish?", QuestionKind::Text),
    (
        "identify",
        "What would you like to identify?",
        QuestionKind::Menu,
    ),
];

fn staged(kind: &str, prompt: &str) -> AgentSession {
    let mut s = AgentSession::new(42).unwrap();
    s.set_dev(true);
    let q = json!({"kind": kind, "prompt": prompt, "items": [0, 1]});
    s.stage(&json!({"items": [{"name": "dagger"}], "question": q}).to_string())
        .unwrap();
    s
}

fn ask(s: &mut AgentSession) -> Prompt {
    match s.command(Command::Answer, &[]) {
        Reply::Ask(p) => p,
        other => panic!("expected the question, got {other:?}"),
    }
}

fn not_yet(s: &AgentSession) -> String {
    Messages::not_yet(s.world().locale).into()
}

/// The engine took the answer to a `kind` question: the dagger is lifted, or
/// left without a line (K2), a wish is granted (Q2), and an object is
/// identified, or none is, without a line (D3).
fn assert_answered(s: &AgentSession, kind: &str, lines: &[String]) {
    if kind == "lift" {
        let w = s.world();
        let floor = w.arena.items_at_floor(w.hero_coord());
        let left = floor.iter().any(|id| w.arena.items[*id].name == "dagger");
        assert_eq!(lines.is_empty(), left, "{lines:?}");
        assert!(s.pending_question().is_none());
        return;
    }
    if kind == "wish" {
        assert!(
            !lines.is_empty() && !lines.contains(&not_yet(s)),
            "{lines:?}"
        );
        assert!(s.pending_question().is_none() && !s.world().conducts.wishless());
        return;
    }
    assert!(!lines.contains(&not_yet(s)), "{kind}: {lines:?}");
    assert!(s.pending_question().is_none(), "{kind}");
}

fn done_lines(r: Reply) -> Vec<String> {
    match r {
        Reply::Done { messages, .. } => messages,
        other => panic!("expected Done, got {other:?}"),
    }
}

/// The terminal and the browser run `Command::Answer` through their prompt code.
#[test]
fn each_kind_is_asked_as_its_prompt_and_answered_through_the_engine() {
    for (kind, text, qk) in KINDS {
        let mut s = staged(kind, text);
        let p = ask(&mut s);
        assert_eq!(p.text, *text, "{kind}: the engine's words");
        let answer = match (&p.kind, qk) {
            (PromptKind::YesNo { choices }, QuestionKind::YesNoQuit) => {
                assert_eq!(choices, "ynq");
                Answer::YesNo('y')
            }
            (PromptKind::Text, QuestionKind::Text) => Answer::Text("a blessed +2 axe".into()),
            (PromptKind::Menu { items, .. }, QuestionKind::Menu) => {
                assert!(items[0].heading, "the heading of the first class");
                let rows = || items.iter().enumerate().filter(|(_, i)| !i.heading);
                assert_eq!(rows().count(), 2);
                assert!(rows().all(|(_, i)| !i.text.is_empty() && i.keys.len() == 1));
                Answer::Menu(vec![rows().nth(1).unwrap().0])
            }
            other => panic!("{kind}: wrong prompt {other:?}"),
        };
        let lines = done_lines(s.command(Command::Answer, &[answer]));
        assert_answered(&s, kind, &lines);
        if *kind == "identify" {
            // the hero knows all of her kit: nothing is left to choose next
            assert!(lines[0].starts_with("b - "), "{lines:?}");
            assert_eq!(lines[1..], ["That was all."]);
        }
    }
}

/// Escape is `Answer::Cancel`, which is `Reply::Quit` of the engine.
#[test]
fn escape_is_quit_for_every_kind() {
    for (kind, text, _) in KINDS {
        let mut s = staged(kind, text);
        let lines = done_lines(s.command(Command::Answer, &[Answer::Cancel]));
        assert_answered(&s, kind, &lines);
    }
    use nethacked_agent::question_reply_for_test as reply;
    use nethacked_core::Reply as R;
    for (_, _, qk) in KINDS {
        assert_eq!(reply(*qk, &Answer::Cancel), Some(R::Quit));
    }
}

/// While a question is pending no other command runs.
#[test]
fn another_command_is_refused_with_the_question() {
    let mut s = staged("lift", "Continue lifting?");
    let turn = s.world().scheduler.turn;
    for cmd in [Command::Search, Command::Save, Command::Quit] {
        match s.command(cmd, &[]) {
            Reply::Refused { message } => assert_eq!(message, "Continue lifting?"),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(s.world().scheduler.turn, turn);
}

/// An answer that does not fit the question is refused and the question stays.
#[test]
fn a_wrong_kind_of_answer_is_refused() {
    let mut s = staged("wish", "For what do you wish?");
    assert!(matches!(
        s.command(Command::Answer, &[Answer::YesNo('y')]),
        Reply::Refused { .. }
    ));
    assert!(s.pending_question().is_some());
    let mut s = AgentSession::new(42).unwrap();
    assert!(matches!(
        s.command(Command::Answer, &[]),
        Reply::Refused { .. }
    ));
}

fn mcp(s: &mut AgentSession, args: Value) -> Value {
    let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"nethacked_step","arguments":args}});
    let r = handle_mcp_request(s, &req.to_string()).unwrap();
    assert!(r.get("error").is_none(), "{r}");
    let text = r["result"]["content"][0]["text"].as_str().unwrap_or("{}");
    serde_json::from_str(text).unwrap_or(r)
}

/// MCP: the observation carries the question and the `answer` action takes it.
#[test]
fn mcp_carries_each_kind_and_takes_its_answer() {
    std::env::set_var("NETHACKED_DEV", "1");
    for (kind, text, qk) in KINDS {
        let mut s = staged(kind, text);
        let obs = mcp(&mut s, json!({"action": "wait"}));
        let q = &obs["question"];
        assert_eq!(q["text"], *text, "{kind}: wait shows the question");
        assert_eq!(q["kind"], format!("{qk:?}"));
        assert_eq!(
            q["rows"].as_array().unwrap().len(),
            if *kind == "identify" { 2 } else { 0 }
        );
        let answer = match qk {
            QuestionKind::YesNo | QuestionKind::YesNoQuit => "y",
            QuestionKind::Text => "an axe",
            QuestionKind::Menu => "1:0 0",
            QuestionKind::Position => "3,4",
        };
        let obs = mcp(&mut s, json!({"action": "answer", "text": answer}));
        assert!(obs["question"].is_null(), "{kind}: answered");
        if *kind == "identify" {
            assert!(obs["last_events"].to_string().contains("b - "), "{obs}");
        }
        let mut s = staged(kind, text);
        let obs = mcp(&mut s, json!({"action": "answer_quit"}));
        assert!(obs["question"].is_null(), "{kind}: quit");
    }
}

#[test]
fn a_bad_answer_text_is_an_error() {
    let mut s = staged("lift", "Continue lifting?");
    let a = nethacked_agent::ActionArgs {
        text: Some("maybe".into()),
        ..Default::default()
    };
    assert!(s.step_named("answer", &a).is_err());
    let mut s = staged("identify", "x");
    let a = nethacked_agent::ActionArgs {
        text: Some("one".into()),
        ..Default::default()
    };
    assert!(s.step_named("answer", &a).is_err());
    let mut s = AgentSession::new(42).unwrap();
    // nobody asked: no error, no event, no time
    let turn = s.world().scheduler.turn;
    let obs = s.step_named("answer", &Default::default()).unwrap();
    assert!(obs.last_events.is_empty() && obs.question.is_none());
    assert_eq!(s.world().scheduler.turn, turn);
}

/// A saved game keeps what the engine waits on.
#[test]
fn a_saved_game_reopens_its_question() {
    for (kind, text, qk) in KINDS {
        let s = staged(kind, text);
        let before = s.pending_question().unwrap();
        let (mut back, _) = AgentSession::restore(&s.save_bytes()).unwrap();
        assert_eq!(back.pending_question(), Some(before), "{kind}");
        assert_eq!(back.get_observation().question.unwrap().kind, *qk);
        assert_eq!(ask(&mut back).text, *text);
    }
}

/// GraphQL: the step result carries the question (none here: GraphQL cannot
/// stage one); `answer` with nothing pending says nothing.
#[tokio::test]
async fn graphql_step_result_has_no_question_when_none_is_pending() {
    use nethacked_agent::graphql::{create_schema, AppState};
    let schema = create_schema(AppState::new(42).unwrap());
    for action in ["answer", "wait"] {
        let q = format!(
            r#"mutation {{ stepAction(action: "{action}", text: "y") {{ questionJson }} }}"#
        );
        let res = schema.execute(q).await;
        assert!(res.is_ok(), "{action}: {:?}", res.errors);
        assert!(res.data.into_json().unwrap()["stepAction"]["questionJson"].is_null());
    }
}

const NO_RETURN: &str = "Beware, there will be no return!  Still climb?";
const FLOAT: &str = "You start to float in the air!";

/// The hero on the up stairs of the first level drinks an unknown cursed
/// potion of levitation by `Command::Quaff`.
fn quaffed_on_the_first_stairs() -> AgentSession {
    let mut s = AgentSession::new(42).unwrap();
    s.set_dev(true);
    let potion = json!({"name": "potion of levitation", "buc": "cursed", "type_known": false});
    s.stage(&json!({"items": [potion]}).to_string()).unwrap();
    let up = s.world().level.stairs_up;
    assert_eq!(
        (s.world().depth, s.world().hero_coord()),
        (1, up),
        "she starts there"
    );
    let potion = s.inventory().last().unwrap().letter;
    let lines = done_lines(s.command(Command::Quaff, &[Answer::Item(potion)]));
    assert_eq!(lines, [FLOAT], "what C says before doup asks");
    assert!(s.world().game_end().is_none());
    s
}

// C: do.c:1330 doup: a client of the text actions is asked too
#[test]
fn the_text_action_asks_before_it_leaves_the_dungeon() {
    let first = || {
        let mut s = AgentSession::new(42).unwrap();
        assert_eq!(s.world().hero_coord(), s.world().level.stairs_up);
        let obs = mcp(&mut s, json!({"action": "ascend"}));
        assert_eq!(obs["question"]["text"], NO_RETURN);
        assert_eq!(obs["turn"], 1);
        s
    };
    let mut s = first();
    let obs = mcp(&mut s, json!({"action": "answer", "text": "n"}));
    assert!(obs["question"].is_null() && s.world().game_end().is_none());
    let mut s = first();
    mcp(&mut s, json!({"action": "answer", "text": "y"}));
    assert!(s.world().game_end().is_some());
}

// C: do.c:1330 doup, potion.c peffect_levitation
#[test]
fn a_potion_asks_before_it_takes_her_out_of_the_dungeon() {
    // (the answer, whether she leaves); Escape is C's 'n' for "yn"
    for (answer, leaves) in [
        (Answer::YesNo('n'), false),
        (Answer::Cancel, false),
        (Answer::YesNo('y'), true),
    ] {
        let mut s = quaffed_on_the_first_stairs();
        let p = ask(&mut s);
        let yn = PromptKind::YesNo {
            choices: "yn".into(),
        };
        assert_eq!((p.text.as_str(), p.kind), (NO_RETURN, yn));
        assert!(matches!(
            s.command(Command::Answer, &[Answer::YesNo('q')]),
            Reply::Refused { .. }
        ));
        done_lines(s.command(Command::Answer, &[answer]));
        assert!(s.pending_question().is_none());
        assert_eq!(s.world().game_end().is_some(), leaves);
    }
    // MCP shows it in the observation and takes `answer`
    for (args, leaves) in [
        (json!({"action": "answer", "text": "n"}), false),
        (json!({"action": "answer_quit"}), false),
        (json!({"action": "answer", "text": "y"}), true),
    ] {
        let mut s = quaffed_on_the_first_stairs();
        let obs = mcp(&mut s, json!({"action": "wait"}));
        assert_eq!(obs["question"]["text"], NO_RETURN);
        assert_eq!(obs["question"]["kind"], "YesNo");
        let obs = mcp(&mut s, args);
        assert!(obs["question"].is_null());
        assert_eq!(s.world().game_end().is_some(), leaves);
    }
}
