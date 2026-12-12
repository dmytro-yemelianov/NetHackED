//! A3: a row of the discoveries list reaches every transport with the
//! number that `rename_discovery` takes (C `o_init.c dodiscovered`,
//! `rename_disco`: the place in `disco[]`, which tells no type).

use nethacked_agent::{handle_jsonrpc_request, handle_mcp_request, AgentSession};
use nethacked_data::ItemKindId as K;
use serde_json::{json, Value};

fn session() -> AgentSession {
    let mut s = AgentSession::new(7).unwrap();
    s.world_mut().makeknown(K::POT_HEALING);
    s
}

fn rows_of(rows: &Value) -> Vec<(String, Option<u64>)> {
    rows.as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "row")
        .map(|r| {
            (
                r["text"].as_str().unwrap().to_string(),
                r["number"].as_u64(),
            )
        })
        .collect()
}

#[test]
fn a_discovered_type_is_listed_with_its_number_by_mcp_and_json_rpc() {
    let mut s = session();
    let direct = s.discovery_rows(None);
    let row = direct.iter().find(|r| r.text.contains("healing")).unwrap();
    let idx = row.number.expect("a row has its number") as u64;
    assert_eq!(row.kind, "row");
    assert!(direct
        .iter()
        .filter(|r| r.kind != "row")
        .all(|r| r.number.is_none()));

    let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"nethacked_get_discoveries","arguments":{}}});
    let reply = handle_mcp_request(&mut s, &call.to_string()).unwrap();
    let text = reply["result"]["content"][0]["text"].as_str().unwrap();
    let mcp: Value = serde_json::from_str(text).unwrap();
    assert!(rows_of(&mcp).contains(&(row.text.clone(), Some(idx))));

    let call = json!({"jsonrpc":"2.0","id":2,"method":"nethacked.getDiscoveries"});
    let reply = handle_jsonrpc_request(&mut s, &call.to_string()).unwrap();
    assert!(rows_of(&reply["result"]).contains(&(row.text.clone(), Some(idx))));

    // the number is the one rename_discovery takes
    let args = nethacked_agent::ActionArgs {
        text: Some(format!("{idx} quaffy")),
        ..Default::default()
    };
    assert!(s.parse_named("rename_discovery", &args).is_ok());
}

#[test]
fn a_class_list_takes_the_class_symbol() {
    let mut s = session();
    let potions = s.discovery_rows(Some('!'));
    assert!(potions
        .iter()
        .any(|r| r.kind == "row" && r.text.contains("healing")));
    assert!(s.discovery_rows(Some('/')).is_empty());
}

#[tokio::test]
async fn graphql_carries_the_inventory_and_the_discoveries() {
    use nethacked_agent::graphql::{create_schema, AppState};
    let schema = create_schema(AppState::new(42).unwrap());
    let res = schema.execute("{ inventory discoveries }").await;
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    let data = res.data.into_json().unwrap();
    let inv = data["inventory"].as_array().unwrap();
    assert!(inv.iter().any(|r| r["heading"] == true));
    assert!(inv
        .iter()
        .any(|r| r["index"].is_u64() && r["glyph"].is_string()));
    for r in data["discoveries"].as_array().unwrap() {
        assert_eq!(r["number"].is_u64(), r["kind"] == "row");
    }
}
