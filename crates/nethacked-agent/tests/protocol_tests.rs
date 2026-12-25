//! Protocol-level hardening tests for session, rpc helpers and stdio loop.

use nethacked_agent::jsonrpc::{handle_jsonrpc_line, handle_jsonrpc_request};
use nethacked_agent::mcp::{handle_mcp_line, handle_mcp_request};
use nethacked_agent::rpc::{
    parse_direction, parse_request, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR,
};
use nethacked_agent::stdio::serve_lines;
use nethacked_agent::{ActionArgs, AgentSession};
use nethacked_sim::{ActionAst, Direction};
use serde_json::json;
use std::io::Cursor;

#[test]
fn inspect_tile_out_of_bounds_is_error_not_panic() {
    let session = AgentSession::new(42).unwrap();
    assert!(session.inspect_tile(1000, 0).is_err());
    assert!(session.inspect_tile(0, 21).is_err());
    assert!(session.inspect_tile(5, 5).is_ok());
}

#[test]
fn parse_request_classifies_errors() {
    let e = parse_request(Ok("{not json")).unwrap_err();
    assert_eq!(e["error"]["code"], PARSE_ERROR);
    assert!(e["id"].is_null());

    let e = parse_request(Err(())).unwrap_err();
    assert_eq!(e["error"]["code"], PARSE_ERROR);

    let e = parse_request(Ok(r#"{"jsonrpc":"2.0","id":7}"#)).unwrap_err();
    assert_eq!(e["error"]["code"], INVALID_REQUEST);
    assert_eq!(e["id"], 7);

    let e = parse_request(Ok(r#"[1,2]"#)).unwrap_err();
    assert_eq!(e["error"]["code"], INVALID_REQUEST);

    let r = parse_request(Ok(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#)).unwrap();
    assert_eq!(r.id, Some(serde_json::json!(0)));
    assert_eq!(r.method, "ping");

    let r = parse_request(Ok(
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    ))
    .unwrap();
    assert!(r.id.is_none());
}

#[test]
fn parse_direction_covers_eight_ways() {
    assert_eq!(parse_direction("northeast"), Some(Direction::NorthEast));
    assert_eq!(parse_direction("b"), Some(Direction::SouthWest));
    assert_eq!(parse_direction("up"), None);
}

#[test]
fn serve_lines_survives_invalid_utf8() {
    let mut input: Vec<u8> = vec![0xff, 0xfe, b'\n'];
    input.extend_from_slice(b"hello\n\n");
    let mut out = Vec::new();
    serve_lines(Cursor::new(input), &mut out, |line| match line {
        Ok(s) => Some(format!("ok:{s}")),
        Err(()) => Some("bad".to_string()),
    })
    .unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), "bad\nok:hello\n");
}

fn mcp(session: &mut AgentSession, v: serde_json::Value) -> Option<serde_json::Value> {
    handle_mcp_request(session, &v.to_string())
}

#[test]
fn mcp_malformed_input_gets_errors() {
    let mut s = AgentSession::new(42).unwrap();
    let r = handle_mcp_request(&mut s, "{oops").unwrap();
    assert_eq!(r["error"]["code"], PARSE_ERROR);
    let r = handle_mcp_line(&mut s, Err(())).unwrap();
    assert_eq!(r["error"]["code"], PARSE_ERROR);
    let r = mcp(&mut s, json!({"jsonrpc":"2.0","id":"a"})).unwrap();
    assert_eq!(r["error"]["code"], INVALID_REQUEST);
    assert_eq!(r["id"], "a");
}

#[test]
fn mcp_notifications_never_answered() {
    let mut s = AgentSession::new(42).unwrap();
    assert!(mcp(
        &mut s,
        json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{}})
    )
    .is_none());
    assert!(mcp(&mut s, json!({"jsonrpc":"2.0","method":"no/such"})).is_none());
}

#[test]
fn mcp_ping_and_unknown_method() {
    let mut s = AgentSession::new(42).unwrap();
    let r = mcp(&mut s, json!({"jsonrpc":"2.0","id":0,"method":"ping"})).unwrap();
    assert_eq!(r["id"], 0);
    assert_eq!(r["result"], json!({}));
    let r = mcp(&mut s, json!({"jsonrpc":"2.0","id":1,"method":"no/such"})).unwrap();
    assert_eq!(r["error"]["code"], METHOD_NOT_FOUND);
}

#[test]
fn mcp_invalid_params_paths() {
    let mut s = AgentSession::new(42).unwrap();
    let call = |name: &str, args: serde_json::Value| json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":name,"arguments":args}});
    let r = mcp(
        &mut s,
        json!({"jsonrpc":"2.0","id":9,"method":"tools/call"}),
    )
    .unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
    let r = mcp(&mut s, call("nope", json!({}))).unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
    let r = mcp(&mut s, call("nethacked_step", json!({"action":"dance"}))).unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
    let r = mcp(&mut s, call("nethacked_step", json!({}))).unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
    let r = mcp(
        &mut s,
        call("nethacked_inspect_tile", json!({"x":1000,"y":0})),
    )
    .unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
    let r = mcp(&mut s, call("nethacked_inspect_tile", json!({"x":5}))).unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
}

#[test]
fn mcp_kick_off_map_is_invalid_params() {
    let mut world = nethacked_sim::SimulationWorld::new_with_seed(42);
    let pid = world.player_id;
    world.arena.actors.get_mut(pid).unwrap().coord = nethacked_sim::Coord::new(79, 20).unwrap();
    let mut s = AgentSession::new_with_world(world).unwrap();
    let r = mcp(&mut s, json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nethacked_step","arguments":{"action":"kick_east"}}})).unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
}

#[test]
fn mcp_step_enum_matches_accepted_actions() {
    let mut s = AgentSession::new(42).unwrap();
    let r = mcp(
        &mut s,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    )
    .unwrap();
    let tools = r["result"]["tools"].as_array().unwrap();
    let step = tools
        .iter()
        .find(|t| t["name"] == "nethacked_step")
        .unwrap();
    let actions: Vec<String> = step["inputSchema"]["properties"]["action"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    // `apply` and `read`: the invocation needs them
    for a in [
        "descend",
        "ascend",
        "eat",
        "cast",
        "kick_east",
        "apply",
        "read",
    ] {
        assert!(actions.contains(&a.to_string()), "enum missing {a}");
    }
    for a in &actions {
        let mut fresh = AgentSession::new(42).unwrap();
        // A1 (findings A5): the equipment actions read the arguments the
        // tool's description names.
        let w = fresh.world();
        let token = serde_json::to_value(w.arena.items_carried_by(w.player_id)[0]).unwrap();
        let mut args = match a.as_str() {
            "wieldcount" => json!({"index": 0, "text": "1"}),
            "quivercount" => json!({"text": "1", "expected_item": token}),
            "quiver" => json!({"index": 1}),
            "throw" | "fire" | "chat" | "run" | "rush" => json!({"direction": "east"}),
            "open_door" | "close_door" | "untrap" => json!({"direction": "east"}),
            "zap_selected" => json!({"index": 0, "direction": "east"}),
            "travel" => json!({"x": 3, "y": 3}),
            "enhance" => json!({"text": "dagger"}),
            "dip" => json!({"index": 0}),
            "cast_at" => json!({"direction": "east"}),
            "engrave_with" | "break_wand" | "cast_ask" | "invoke" => json!({"index": 0}),
            // M4's text actions (`commands/m4.rs`)
            "drop_count" => json!({"index": 0, "text": "1"}),
            "pickup_some" => json!({"text": "0:1"}),
            "call_type" | "name_item" => json!({"index": 0, "text": "odd"}),
            "call_floor" => json!({"text": "odd"}),
            "rename_discovery" => json!({"text": "7 odd"}),
            "adjust" => json!({"text": "a b"}),
            _ => json!({}),
        };
        args["action"] = json!(a);
        let r = mcp(&mut fresh, json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nethacked_step","arguments":args}})).unwrap();
        assert!(r.get("result").is_some(), "enum action {a} rejected: {r}");
    }
    for a in [
        "wield",
        "takeoff",
        "puton",
        "takeoffall",
        "throw",
        "enhance",
    ] {
        assert!(actions.contains(&a.to_string()), "enum missing {a}");
    }
}

#[test]
fn mcp_null_id_is_a_request_and_errors_carry_jsonrpc() {
    let mut s = AgentSession::new(42).unwrap();
    let r = mcp(&mut s, json!({"jsonrpc":"2.0","id":null,"method":"ping"})).unwrap();
    assert!(r["id"].is_null());
    assert_eq!(r["result"], json!({}));
    let r = mcp(
        &mut s,
        json!({"jsonrpc":"2.0","id":null,"method":"no/such"}),
    )
    .unwrap();
    assert_eq!(r["jsonrpc"], "2.0");
    assert!(r["id"].is_null());
    assert_eq!(r["error"]["code"], METHOD_NOT_FOUND);
}

#[test]
fn mcp_step_schema_declares_index_and_direction() {
    let mut s = AgentSession::new(42).unwrap();
    let r = mcp(
        &mut s,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    )
    .unwrap();
    let step = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "nethacked_step")
        .unwrap();
    assert_eq!(
        step["inputSchema"]["properties"]["index"]["type"],
        "integer"
    );
    assert_eq!(
        step["inputSchema"]["properties"]["direction"]["type"],
        "string"
    );
}

#[test]
fn jsonrpc_robustness() {
    let mut s = AgentSession::new(42).unwrap();
    let r = handle_jsonrpc_request(&mut s, "nope").unwrap();
    assert_eq!(r["error"]["code"], PARSE_ERROR);
    let r = handle_jsonrpc_line(&mut s, Err(())).unwrap();
    assert_eq!(r["error"]["code"], PARSE_ERROR);
    assert!(handle_jsonrpc_request(
        &mut s,
        r#"{"jsonrpc":"2.0","method":"nethacked.step","params":{"action":"wait"}}"#
    )
    .is_none());
    let r = handle_jsonrpc_request(
        &mut s,
        r#"{"jsonrpc":"2.0","id":1,"method":"nethacked.inspectTile","params":{"x":1000,"y":0}}"#,
    )
    .unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
    let r = handle_jsonrpc_request(
        &mut s,
        r#"{"jsonrpc":"2.0","id":2,"method":"nethacked.step","params":{"action":"dance"}}"#,
    )
    .unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
    let r = handle_jsonrpc_request(
        &mut s,
        r#"{"jsonrpc":"2.0","id":3,"method":"nethacked.step","params":{"action":"northeast"}}"#,
    )
    .unwrap();
    assert!(r.get("result").is_some());
}

#[test]
fn quiver_takes_a_carried_index_over_the_text_apis() {
    // C wield.c dowieldquiver (`Q`) readies the carried object the player
    // names; the text APIs name it by index, as every other M3 action does.
    let dagger = |s: &AgentSession| {
        let w = s.world();
        w.arena.items_carried_by(w.player_id)[1]
    };
    let mut s = AgentSession::new(42).unwrap();
    let step = json!({"name":"nethacked_step","arguments":{"action":"quiver","index":1}});
    let r = mcp(
        &mut s,
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":step}),
    );
    assert!(r.as_ref().unwrap().get("result").is_some(), "{r:?}");
    assert_eq!(s.world().uquiver(), Some(dagger(&s)), "MCP");
    let mut s = AgentSession::new(42).unwrap();
    let r = handle_jsonrpc_request(
        &mut s,
        r#"{"jsonrpc":"2.0","id":1,"method":"nethacked.step","params":{"action":"quiver","index":1}}"#,
    )
    .unwrap();
    assert!(r.get("result").is_some(), "{r}");
    assert_eq!(s.world().uquiver(), Some(dagger(&s)), "JSON-RPC");
    // quivercount by index too; an index past the pack is refused.
    let args = ActionArgs {
        index: Some(1),
        text: Some("1".into()),
        ..ActionArgs::default()
    };
    let count = ActionAst::QuiverCount {
        item: dagger(&s),
        count: 1,
    };
    assert_eq!(s.parse_named("quivercount", &args), Ok(count));
    let far = ActionArgs {
        index: Some(99),
        ..ActionArgs::default()
    };
    let err = s.parse_named("quiver", &far).unwrap_err();
    assert_eq!(err, "quiver: no carried item at index 99");
}

#[test]
fn mcp_index_must_be_a_number() {
    let mut s = AgentSession::new(42).unwrap();
    let r = mcp(&mut s, json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"nethacked_step","arguments":{"action":"eat","index":"3"}}})).unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
}

#[test]
fn mcp_cast_accepts_diagonal_and_rejects_garbage() {
    let mut s = AgentSession::new(42).unwrap();
    let ok = mcp(&mut s, json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"nethacked_step","arguments":{"action":"cast","direction":"northwest"}}})).unwrap();
    assert!(ok.get("result").is_some());
    let bad = mcp(&mut s, json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"nethacked_step","arguments":{"action":"cast","direction":"sideways"}}})).unwrap();
    assert_eq!(bad["error"]["code"], INVALID_PARAMS);
}

#[test]
fn mcp_reset_with_unknown_role_is_invalid_params() {
    let mut s = AgentSession::new(42).unwrap();
    let r = mcp(&mut s, json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"nethacked_reset_with_character","arguments":{"role":"convict"}}})).unwrap();
    assert_eq!(r["error"]["code"], INVALID_PARAMS);
}

#[test]
fn jsonrpc_accepts_move_prefixed_names() {
    let mut s = AgentSession::new(42).unwrap();
    let r = handle_jsonrpc_request(
        &mut s,
        r#"{"jsonrpc":"2.0","id":1,"method":"nethacked.step","params":{"action":"move_north"}}"#,
    )
    .unwrap();
    assert!(r.get("result").is_some());
}

#[test]
fn mcp_get_roles_returns_thirteen_roles_and_five_races() {
    let mut s = AgentSession::new(42).unwrap();
    let r = mcp(
        &mut s,
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"nethacked_get_roles","arguments":{}}}),
    )
    .unwrap();
    assert!(r.get("result").is_some());
    let text = r["result"]["content"][0]["text"].as_str().unwrap();
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["roles"].as_array().unwrap().len(), 13);
    assert_eq!(val["races"].as_array().unwrap().len(), 5);
}

#[test]
fn mcp_initialize_negotiates_the_protocol_version() {
    let mut s = AgentSession::new(42).unwrap();
    let mut answer = |asked: &str| {
        let req = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                         "params": {"protocolVersion": asked}});
        let r = handle_mcp_request(&mut s, &req.to_string()).unwrap();
        r["result"]["protocolVersion"].as_str().unwrap().to_string()
    };
    for known in ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"] {
        assert_eq!(answer(known), known);
    }
    assert_eq!(answer("2026-07-28"), "2025-11-25");
    assert_eq!(answer("1999-01-01"), "2025-11-25");
}
