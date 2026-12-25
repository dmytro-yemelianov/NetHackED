//! M7a F1: the questions of magic through the text actions, MCP, JSON-RPC and
//! GraphQL: cast, jump, engrave (and add to it), dip, break a wand, write with
//! the marker, the spell list.

use nethacked_agent::graphql::{create_schema, AppState, Authorized};
use nethacked_agent::jsonrpc::handle_jsonrpc_request;
use nethacked_agent::mcp::handle_mcp_request;
use nethacked_agent::{parse_new_game, ActionArgs, AgentSession};
use serde_json::{json, Value};

struct Case {
    role: &'static str,
    stage: &'static str,
    /// The action and its arguments; `$0`, `$1` are the staged items' indices
    /// and `@1` the letter of the second.
    steps: &'static [(&'static str, &'static str)],
    /// How many of the steps are asked a question before the next one.
    asks: &'static [usize],
}

const CASES: [Case; 7] = [
    // "In what direction?"
    Case {
        role: "wizard",
        stage: "{}",
        steps: &[
            ("cast_ask", r#"{"index":0}"#),
            ("answer", r#"{"text":"l"}"#),
        ],
        asks: &[0],
    },
    // "Where do you want to jump?"
    Case {
        role: "knight",
        stage: "{}",
        steps: &[("jump", "{}"), ("answer_quit", "{}")],
        asks: &[0],
    },
    // "Do you want to add to the current engraving?"
    Case {
        role: "valkyrie",
        stage: "{}",
        steps: &[
            ("engrave", r#"{"text":"Elbereth"}"#),
            ("engrave", r#"{"text":" x"}"#),
            ("answer", r#"{"text":"y"}"#),
        ],
        asks: &[1],
    },
    // "Are you really sure you want to break ...?"
    Case {
        role: "valkyrie",
        stage: r#"{"items":[{"name":"wand of light","spe":3}]}"#,
        steps: &[("apply", r#"{"index":$0}"#), ("answer", r#"{"text":"n"}"#)],
        asks: &[0],
    },
    // the marker: what to write on, then what to write
    Case {
        role: "wizard",
        stage: r#"{"items":[{"name":"magic marker","spe":90},
            {"name":"scroll of blank paper"}]}"#,
        steps: &[
            ("apply", r#"{"index":$0}"#),
            ("answer", r#"{"text":"@1"}"#),
            ("answer", r#"{"text":"light"}"#),
        ],
        asks: &[0, 1],
    },
    // the known spells
    Case {
        role: "wizard",
        stage: "{}",
        steps: &[("spells", "{}"), ("answer_quit", "{}")],
        asks: &[0],
    },
    // no question: turning, an engraving with an item, a dip into a potion
    Case {
        role: "knight",
        stage: r#"{"items":[{"name":"dagger"},{"name":"potion of water"}]}"#,
        steps: &[
            ("turn", "{}"),
            ("engrave_with", r#"{"index":$0,"text":"a"}"#),
            ("dip", r#"{"text":"$0:$1"}"#),
        ],
        asks: &[],
    },
];

fn session(case: &Case) -> AgentSession {
    let config = parse_new_game(1, None, |k| (k == "role").then_some(case.role)).unwrap();
    let mut s = AgentSession::new_with_character(19, config).unwrap();
    s.set_dev(true);
    s.stage(case.stage).unwrap();
    s
}

/// The arguments with the staged items' places filled in.
fn filled(case: &Case, s: &AgentSession, args: &str) -> Value {
    let count = case.stage.matches("\"name\"").count();
    let mut args = args.to_string();
    for i in 0..count {
        let at = s.inventory().len() - count + i;
        args = args.replace(&format!("${i}"), &at.to_string());
        let rows = s.inventory_rows();
        let row = rows.iter().find(|r| r.index == Some(at)).expect("row");
        let letter = row.letter.clone().unwrap_or_default();
        args = args.replace(&format!("@{i}"), &letter);
    }
    serde_json::from_str(&args).unwrap()
}

type Step = fn(&mut AgentSession, &str, Value) -> Value;

fn with_action(action: &str, mut args: Value) -> Value {
    args["action"] = action.into();
    args
}

fn by_name(s: &mut AgentSession, action: &str, args: Value) -> Value {
    let args = ActionArgs {
        index: args["index"].as_u64().map(|i| i as usize),
        text: args["text"].as_str().map(Into::into),
        ..Default::default()
    };
    json!(s.step_named(action, &args).unwrap())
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
fn the_text_transports_ask_and_answer() {
    for step in [by_name as Step, by_mcp, by_jsonrpc] {
        for case in &CASES {
            let mut s = session(case);
            for (i, (action, args)) in case.steps.iter().enumerate() {
                let args = filled(case, &s, args);
                let obs = step(&mut s, action, args);
                let asked = !obs["question"].is_null();
                assert_eq!(asked, case.asks.contains(&i), "{action}: {obs}");
            }
        }
    }
}

#[tokio::test]
async fn graphql_asks_and_answers() {
    std::env::set_var("NETHACKED_DEV", "1");
    // GraphQL's session is made with the default character: the cases any
    // character can do
    for case in CASES.iter().filter(|c| c.role == "valkyrie") {
        let schema = create_schema(AppState::new(19).unwrap());
        gql(&schema, "stage", &json!({"text": case.stage})).await;
        let mut twin = AgentSession::new(19).unwrap();
        twin.set_dev(true);
        twin.stage(case.stage).unwrap();
        for (i, (action, args)) in case.steps.iter().enumerate() {
            let args = filled(case, &twin, args);
            let asked = gql(&schema, action, &args).await;
            assert_eq!(!asked.is_null(), case.asks.contains(&i), "{action}");
        }
    }
}

/// `stepAction`'s question, as JSON.
async fn gql(
    schema: &nethacked_agent::graphql::NetHackEDSchema,
    action: &str,
    args: &Value,
) -> Value {
    let mut list = vec![format!("action: {}", json!(action))];
    let fields = args.as_object().unwrap().iter();
    list.extend(fields.map(|(k, v)| format!("{k}: {v}")));
    let q = format!(
        "mutation {{ stepAction({}) {{ questionJson }} }}",
        list.join(", ")
    );
    let res = schema
        .execute(async_graphql::Request::new(q).data(Authorized(true)))
        .await;
    assert!(res.is_ok(), "{:?}", res.errors);
    let data = res.data.into_json().unwrap();
    let text = data["stepAction"]["questionJson"].as_str();
    text.map_or(Value::Null, |t| serde_json::from_str(t).unwrap())
}
