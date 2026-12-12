//! M4 A0: the wiring of the identification commands. C's keys reach their
//! commands, each M4 text action reaches its `ActionAst` and, until its rules
//! are built, says "not yet" in no time, every protocol takes every name of
//! `M4_STEP_ACTIONS`, and the `stage` action sets the knowledge bits.
//!
//! C reference: `cmd.c extcmdlist[]` (`known` cmd.c:1750, `knownclass`
//! cmd.c:1752, `call` cmd.c:1687, `name` cmd.c:1773, `adjust` cmd.c:1673,
//! `inventtype` cmd.c:1742).

use nethacked_agent::commands::action_args_from_json;
use nethacked_agent::graphql::{create_schema, AppState};
use nethacked_agent::jsonrpc::handle_jsonrpc_request;
use nethacked_agent::mcp::{handle_mcp_request, M4_STEP_ACTIONS};
use nethacked_agent::{
    command_for_key, command_for_name, default_keymap, ActionArgs, AgentSession, Command, Reply,
};
use nethacked_data::ObjIdx;
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, Coord, GameEvent};
use nethacked_types::Locale;
use serde_json::json;

const KEYS: &[(char, &str, Command)] = &[
    ('\\', "known", Command::Discoveries),
    ('`', "knownclass", Command::ClassDiscoveries),
    ('C', "call", Command::Call),
    ('\u{ee}', "name", Command::Name),
    ('\u{e1}', "adjust", Command::Adjust),
    ('I', "inventtype", Command::InventType),
];

#[test]
fn each_key_resolves_to_its_command() {
    let bound = default_keymap();
    for (key, name, cmd) in KEYS {
        assert_eq!(command_for_key(*key), Some(cmd.clone()), "key {key:?}");
        assert_eq!(command_for_name(name), Some(cmd.clone()), "name {name}");
        assert!(bound.contains(&(*key, cmd.clone())), "{name} is unbound");
    }
}

fn args(index: Option<usize>, text: &str) -> ActionArgs {
    ActionArgs {
        index,
        text: Some(text.into()),
        ..ActionArgs::default()
    }
}

/// Each text name, its arguments, and the action it reaches.
fn cases() -> Vec<(&'static str, ActionArgs, ActionAst)> {
    let s = String::from;
    vec![
        (
            "drop_count",
            args(Some(1), "3"),
            ActionAst::DropCount { item: 1, count: 3 },
        ),
        (
            "drop_count",
            args(None, "2 5"),
            ActionAst::DropCount { item: 2, count: 5 },
        ),
        (
            "pickup_some",
            args(None, "0:2 3"),
            ActionAst::PickUpSome {
                picks: vec![(0, 2), (3, 0)],
            },
        ),
        (
            "call_type",
            args(Some(0), "shiny thing"),
            ActionAst::CallType {
                item: 0,
                name: s("shiny thing"),
            },
        ),
        (
            "name_item",
            args(None, "1 Sting"),
            ActionAst::NameItem {
                item: 1,
                name: s("Sting"),
            },
        ),
        (
            "call_floor",
            args(None, "odd"),
            ActionAst::CallFloor {
                name: s("odd"),
                at: None,
            },
        ),
        (
            "rename_discovery",
            args(None, "7 bad"),
            ActionAst::RenameDiscovery {
                obj: 7,
                name: s("bad"),
            },
        ),
        (
            "adjust",
            args(None, "a b"),
            ActionAst::Adjust {
                from: 'a',
                to: 'b',
                count: None,
            },
        ),
        (
            "adjust",
            args(None, "ab"),
            ActionAst::Adjust {
                from: 'a',
                to: 'b',
                count: None,
            },
        ),
    ]
}

#[test]
fn each_text_name_reaches_its_action() {
    let s = AgentSession::new(42).unwrap();
    for (name, a, want) in cases() {
        assert_eq!(s.parse_named(name, &a).unwrap(), want, "{name}");
    }
    for n in M4_STEP_ACTIONS {
        assert!(cases().iter().any(|(c, ..)| c == n), "{n} has no case");
    }
    assert!(s.parse_named("adjust", &args(None, "a")).is_err());
    // the optional wire fields: a split count and a map square
    assert_eq!(
        s.parse_named("adjust", &args(None, "a b 2")).unwrap(),
        ActionAst::Adjust {
            from: 'a',
            to: 'b',
            count: Some(2)
        }
    );
    assert!(s.parse_named("adjust", &args(None, "a b 0")).is_err());
    let mut at = args(None, "odd");
    at.target = Some((14, 5));
    assert_eq!(
        s.parse_named("call_floor", &at).unwrap(),
        ActionAst::CallFloor {
            name: "odd".into(),
            at: Coord::new(14, 5)
        }
    );
    // both stay off the wire when absent
    let none = serde_json::to_string(&ActionAst::CallFloor {
        name: "x".into(),
        at: None,
    })
    .unwrap();
    assert!(!none.contains("at"), "{none}");
    let none = serde_json::to_string(&ActionAst::Adjust {
        from: 'a',
        to: 'b',
        count: None,
    })
    .unwrap();
    assert!(!none.contains("count"), "{none}");
    let old: ActionAst = serde_json::from_str(r#"{"Adjust":{"from":"a","to":"b"}}"#).unwrap();
    assert_eq!(
        old,
        ActionAst::Adjust {
            from: 'a',
            to: 'b',
            count: None
        }
    );
    assert!(s.parse_named("drop_count", &args(Some(0), "0")).is_err());
}

/// The names whose rules are built: K1, K3, V2, D2.
const BUILT: [&str; 7] = [
    "drop_count",
    "pickup_some",
    "adjust",
    "call_type",
    "name_item",
    "call_floor",
    "rename_discovery",
];

#[test]
fn new_actions_and_commands_say_not_yet_in_no_time() {
    let mut s = AgentSession::new(42).unwrap();
    let not_yet = Messages::not_yet(Locale::En);
    let turn = s.get_observation().turn;
    for (name, a, _) in cases() {
        if BUILT.contains(&name) {
            continue;
        }
        let obs = s.step_named(name, &a).unwrap();
        assert_eq!(obs.turn, turn, "{name} took time");
        let said = |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text == not_yet);
        assert!(obs.last_events.iter().any(said), "{name}: no not-yet line");
    }
    // A2 built `#adjust`
    let wired = |(_, _, cmd): &&(char, &str, Command)| *cmd != Command::Adjust;
    for (_, _, cmd) in KEYS.iter().filter(wired) {
        match s.command(cmd.clone(), &[]) {
            Reply::Done { messages, .. } => assert_eq!(messages, [not_yet], "{cmd:?}"),
            other => panic!("{cmd:?}: {other:?}"),
        }
    }
}

#[test]
fn mcp_and_jsonrpc_accept_every_m4_name() {
    for (name, a, _) in cases() {
        let mut call = json!({"action": name, "text": a.text});
        if let Some(i) = a.index {
            call["index"] = json!(i);
        }
        let mut s = AgentSession::new(42).unwrap();
        let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
            "params":{"name":"nethacked_step","arguments":call}});
        let r = handle_mcp_request(&mut s, &req.to_string()).unwrap();
        assert!(r.get("result").is_some(), "mcp {name}: {r}");
        let req = json!({"jsonrpc":"2.0","id":2,"method":"nethacked.step","params":call});
        let r = handle_jsonrpc_request(&mut s, &req.to_string()).unwrap();
        assert!(r.get("result").is_some(), "jsonrpc {name}: {r}");
    }
    let mut s = AgentSession::new(42).unwrap();
    let list = json!({"jsonrpc":"2.0","id":3,"method":"tools/list"});
    let r = handle_mcp_request(&mut s, &list.to_string()).unwrap();
    let text = r.to_string();
    for n in M4_STEP_ACTIONS {
        assert!(text.contains(&format!("\"{n}\"")), "enum misses {n}");
    }
}

/// GR1-24: half a position is an error, and the schema lists both fields.
#[test]
fn call_floor_takes_a_whole_position_or_none() {
    let call = |args: serde_json::Value| action_args_from_json(&args, None);
    for half in [
        json!({"action":"call_floor","text":"odd","x":14}),
        json!({"action":"call_floor","text":"odd","y":9}),
        json!({"action":"call_floor","text":"odd","target_x":14}),
    ] {
        assert!(call(half.clone()).is_err(), "{half}");
    }
    let whole = call(json!({"action":"call_floor","text":"odd","x":14,"y":9})).unwrap();
    assert_eq!(whole.target, Some((14, 9)));
    assert_eq!(
        call(json!({"action":"call_floor","text":"odd"}))
            .unwrap()
            .target,
        None
    );
    let mut s = AgentSession::new(42).unwrap();
    let list = json!({"jsonrpc":"2.0","id":3,"method":"tools/list"});
    let r = handle_mcp_request(&mut s, &list.to_string()).unwrap();
    let tools = r["result"]["tools"].as_array().unwrap();
    let step = tools
        .iter()
        .find(|t| t["name"] == "nethacked_step")
        .unwrap();
    for field in ["x", "y"] {
        assert_eq!(step["inputSchema"]["properties"][field]["type"], "integer");
    }
}

/// GR1-23: the number of `rename_discovery` is an `ObjIdx`, as the text says.
#[test]
fn rename_discovery_says_which_number_it_takes() {
    let s = AgentSession::new(42).unwrap();
    let spear = ObjIdx::from_c_otyp(27).unwrap();
    assert_eq!(spear.index(), 9);
    let named = s
        .parse_named("rename_discovery", &args(None, "9 pointy"))
        .unwrap();
    assert_eq!(
        named,
        ActionAst::RenameDiscovery {
            obj: 9,
            name: "pointy".into()
        }
    );
    let mut s = AgentSession::new(42).unwrap();
    let list = json!({"jsonrpc":"2.0","id":3,"method":"tools/list"});
    let r = handle_mcp_request(&mut s, &list.to_string()).unwrap();
    let text = r["result"]["tools"].to_string();
    assert!(
        text.contains("ObjIdx") && text.contains("minus 18"),
        "{text}"
    );
    assert!(!text.contains("objects-index"), "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn graphql_accepts_every_m4_name() {
    for (name, a, _) in cases() {
        let schema = create_schema(AppState::new(42).unwrap());
        let index = a.index.map_or(String::new(), |i| format!(", index: {i}"));
        let text = serde_json::to_string(a.text.as_deref().unwrap()).unwrap();
        let q = format!(
            r#"mutation {{ stepAction(action: "{name}"{index}, text: {text}) {{ success }} }}"#
        );
        let res = schema.execute(q).await;
        assert!(res.is_ok(), "graphql {name}: {:?}", res.errors);
    }
}

#[test]
fn stage_sets_the_knowledge_bits() {
    let mut s = AgentSession::new(42).unwrap();
    s.set_dev(true);
    let staged = r#"{"items":[
        {"name":"scroll of identify","known":false,"dknown":false,"bknown":false,"type_known":false},
        {"name":"dagger"}]}"#;
    s.stage(staged).unwrap();
    let w = s.world();
    let ids = w.arena.items_carried_by(w.player_id);
    let (scroll, dagger) = (
        &w.arena.items[ids[ids.len() - 2]],
        &w.arena.items[ids[ids.len() - 1]],
    );
    let bits = |i: &nethacked_arena::ItemRecord| (i.obj.known, i.obj.dknown, i.obj.bknown);
    assert_eq!(bits(scroll), (false, false, false));
    assert_eq!(bits(dagger), (true, true, true), "unset bits stay staged");
    assert!(!w.oc_name_known(nethacked_data::ItemKindId::SCR_IDENTIFY));
    assert!(w.oc_name_known(nethacked_data::ItemKindId::DAGGER));
}

/// GR1-25: an omitted `type_known` is true, as the contract says, also for a
/// type that init_objects made unknown.
#[test]
fn stage_knows_the_type_unless_told_otherwise() {
    use nethacked_data::ItemKindId as K;
    let mut s = AgentSession::new(42).unwrap();
    s.set_dev(true);
    assert!(!s.world().oc_name_known(K::SCR_IDENTIFY), "a new game");
    s.stage(r#"{"items":[{"name":"scroll of identify"}]}"#)
        .unwrap();
    let w = s.world();
    assert!(w.oc_name_known(K::SCR_IDENTIFY));
    let id = *w.arena.items_carried_by(w.player_id).last().unwrap();
    assert_eq!(w.doname(id), "an uncursed scroll of identify");
}
