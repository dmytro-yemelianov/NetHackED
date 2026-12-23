//! The overview and a level's name over each transport: the question comes
//! with the observation, and the `answer` action gives the name.

use nethacked_agent::graphql::{create_schema, AppState};
use nethacked_agent::{handle_jsonrpc_request, handle_mcp_request, AgentSession};
use serde_json::{json, Value};

const ASKS: &str = "What do you want to call this dungeon level?";

/// Names the level and reads the overview through `step`, which returns the
/// whole reply of one action as text.
fn name_and_read(mut step: impl FnMut(&str, Option<&str>) -> String) {
    let asked = step("annotate", None);
    assert!(asked.contains(ASKS), "{asked}");
    step("answer", Some("home"));
    let overview = step("overview", None);
    assert!(overview.contains("home"), "{overview}");
}

fn session() -> AgentSession {
    AgentSession::new(1).expect("session")
}

#[test]
fn over_the_text_actions() {
    let mut s = session();
    name_and_read(|name, text| {
        let args = nethacked_agent::commands::ActionArgs {
            text: text.map(String::from),
            ..Default::default()
        };
        let obs = s.step_named(name, &args).expect(name);
        serde_json::to_string(&obs).unwrap()
    });
}

#[test]
fn over_json_rpc() {
    let mut s = session();
    name_and_read(|name, text| {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "nethacked.step",
            "params": {"action": name, "text": text}});
        let reply = handle_jsonrpc_request(&mut s, &request.to_string()).expect("a reply");
        assert!(reply.get("error").is_none(), "{reply}");
        reply.to_string()
    });
}

#[test]
fn over_mcp() {
    let mut s = session();
    name_and_read(|name, text| {
        let mut args = json!({"action": name});
        if let Some(text) = text {
            args["text"] = Value::from(text);
        }
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "nethacked_step", "arguments": args}});
        let reply = handle_mcp_request(&mut s, &request.to_string()).expect("a reply");
        assert_ne!(reply["result"]["isError"], true, "{reply}");
        reply.to_string()
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn over_graphql() {
    let schema = create_schema(AppState::new(1).unwrap());
    let runtime = tokio::runtime::Handle::current();
    name_and_read(|name, text| {
        let text = text.map_or(String::new(), |t| format!(", text: \"{t}\""));
        let query = format!(
            "mutation {{ stepAction(action: \"{name}\"{text}) {{ events questionJson }} }}"
        );
        let reply = tokio::task::block_in_place(|| {
            runtime.block_on(schema.execute(async_graphql::Request::new(query)))
        });
        assert!(reply.errors.is_empty(), "{:?}", reply.errors);
        reply.data.to_string()
    });
}
