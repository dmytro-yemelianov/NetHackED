//! Card A1: shops, temples and vaults staged, the questions of a shop, and the talk, travel
//! and bill commands on every API.

use nethacked_agent::jsonrpc::handle_jsonrpc_request;
use nethacked_agent::mcp::{handle_mcp_request, M5C_STEP_ACTIONS};
use nethacked_agent::{
    command_for_key, command_for_name, default_keymap, AgentSession, Answer, Command, PromptKind,
    Reply,
};
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE, VAULT};
use nethacked_sim::question::QuestionKind;
use nethacked_sim::{ActionAst, Coord, RunMode};
use nethacked_types::{Direction, ItemClass};
use serde_json::{json, Value};

fn staged(seed: u64, stage: Value) -> AgentSession {
    let mut s = AgentSession::new(seed).unwrap();
    s.set_dev(true);
    s.stage(&stage.to_string()).unwrap();
    s
}

fn shop(unpaid: bool) -> AgentSession {
    let mut room = json!({"type": "delicatessen"});
    if unpaid {
        room["unpaid"] = json!("dagger");
    }
    staged(5, json!({"room": {"shop": room}}))
}

fn keepers(s: &AgentSession) -> usize {
    let w = s.world();
    w.arena.actors.values().filter(|a| a.mon.isshk).count()
}

// C: shknam.c stock_room, shk.c addtobill
#[test]
fn a_staged_shop_has_its_keeper_goods_and_bill() {
    let s = shop(true);
    let w = s.world();
    assert_eq!(w.level.rooms[0].rtype, SHOPBASE + 5);
    assert_eq!(keepers(&s), 1);
    assert_ne!(w.hero_rooms.ushops[0], 0);
    let unpaid = s
        .inventory()
        .into_iter()
        .filter(|c| c.name.contains("unpaid"));
    assert_eq!(unpaid.count(), 1);
    assert!(s.messages().iter().any(|m| m.contains("delicatessen")));
}

#[test]
fn a_staged_room_checks_its_names_first() {
    let mut s = AgentSession::new(5).unwrap();
    s.set_dev(true);
    for bad in [
        json!({"room": {"shop": {"type": "bank"}}}),
        json!({"room": {"shop": {"type": "0", "unpaid": "no such thing"}}}),
        json!({"room": {"vault": {}}, "monsters": [{"name": "newt", "dx": 1, "dy": 0}]}),
    ] {
        assert!(s.stage(&bad.to_string()).is_err(), "{bad}");
    }
    assert_eq!(keepers(&s), 0);
}

/// A room staged over a level where a mimic holds the hero: the mimic is gone, so nothing
/// holds her and she can walk.
#[test]
fn a_staged_room_frees_a_held_hero() {
    let mut s = AgentSession::new(5).unwrap();
    s.set_dev(true);
    let held = json!({"monsters": [{"name": "giant mimic", "dx": 1, "dy": 0}]});
    let near = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(dx, dy)| {
            let mut held = held.clone();
            held["monsters"][0]["dx"] = json!(dx);
            held["monsters"][0]["dy"] = json!(dy);
            s.stage(&held.to_string()).is_ok()
        });
    assert!(near);
    let w = s.world_mut();
    let mimic = w.arena.actors.iter().find(|(_, a)| a.name == "giant mimic");
    let mimic = mimic.unwrap().0;
    w.set_ustuck(Some(mimic));
    s.stage(&json!({"room": {"temple": {}}}).to_string())
        .unwrap();
    assert_eq!(s.world().plight.ustuck, None);
    let from = s.world().arena.actors[s.world().player_id].coord;
    s.step(ActionAst::Move(Direction::North)).unwrap();
    let to = s.world().arena.actors[s.world().player_id].coord;
    assert_ne!(from, to);
}

// C: shk.c dopay, menu_pick_pay_items; sellobj
#[test]
fn pay_is_a_menu_in_the_engines_order_and_a_drop_asks_the_offer() {
    let mut s = shop(true);
    s.stage(
        &json!({"items": [{"name": "food ration"}, {"name": "gold piece", "qty": 500}]})
            .to_string(),
    )
    .unwrap();
    let Reply::Done { .. } = s.command(Command::Pay, &[]) else {
        panic!("pay runs")
    };
    let q = s.pending_question().expect("the bill's menu");
    assert_eq!(q.kind, QuestionKind::Menu);
    let reply = s.command(Command::Answer, &[Answer::Menu(vec![1])]);
    assert!(matches!(reply, Reply::Done { .. }), "{reply:?}");
    assert!(!s.inventory().iter().any(|c| c.name.contains("unpaid")));
    let food = s
        .inventory()
        .iter()
        .find(|c| c.name.contains("food ration"))
        .unwrap()
        .letter;
    let reply = s.command(Command::Drop, &[Answer::Item(food)]);
    assert!(matches!(reply, Reply::Done { .. }), "{reply:?}");
    let q = s.pending_question().expect("the shopkeeper's offer");
    assert_eq!(q.kind, QuestionKind::YesNoQuit);
    let Reply::Ask(p) = s.command(Command::Answer, &[]) else {
        panic!("the offer is asked")
    };
    assert_eq!(p.text, q.text);
    assert!(matches!(p.kind, PromptKind::YesNo { ref choices } if choices == "ynq"));
}

// C: shk.c menu_pick_pay_items
#[test]
fn the_pay_menu_keeps_the_engines_rows_and_headings() {
    let mut s = shop(true);
    let items = json!([{"name": "gold piece", "qty": 500}, {"name": "potion of water"}]);
    s.stage(&json!({"items": items}).to_string()).unwrap();
    // a second thing on the bill, drunk up: the menu has two kinds of row
    let w = s.world_mut();
    let water = w
        .invent()
        .into_iter()
        .position(|o| w.arena.items[o].name.contains("water"));
    let index = water.expect("the potion");
    let id = w.invent()[index];
    w.addtobill(id, true, false, true, &mut Vec::new());
    s.step(ActionAst::Quaff(Some(index))).unwrap();
    s.command(Command::Pay, &[]);
    let q = s.pending_question().expect("the bill's menu");
    assert!(!q.heads.is_empty(), "{q:?}");
    let Reply::Ask(p) = s.command(Command::Answer, &[]) else {
        panic!("asked")
    };
    let PromptKind::Menu { items, .. } = p.kind else {
        panic!("a menu")
    };
    let mut want = Vec::new();
    for (i, row) in q.rows.iter().enumerate() {
        let own = q.heads.iter().filter(|(at, _)| *at == i);
        want.extend(own.map(|(_, t)| (true, t.clone())));
        want.push((false, row.text.clone()));
    }
    let got: Vec<_> = items.into_iter().map(|i| (i.heading, i.text)).collect();
    assert_eq!(got, want);
}

// C: mkroom.c mktemple; priest.c priestini
#[test]
fn a_staged_temple_is_aligned_or_not_and_tended_or_not() {
    for (aligned, tended) in [(true, true), (false, true), (true, false)] {
        let s = staged(
            5,
            json!({"room": {"temple": {"aligned": aligned, "tended": tended}}}),
        );
        let w = s.world();
        assert_eq!(w.level.rooms[0].rtype, TEMPLE);
        let priest = w.findpriest(3);
        assert_eq!(priest.is_some(), tended, "{aligned} {tended}");
        let mine = w.arena.actors[w.player_id].alignment;
        if let Some(p) = priest {
            let god = w.arena.actors[p].mon.epri.as_ref().unwrap().shralign;
            let lawful = if mine == nethacked_types::Alignment::Lawful {
                1
            } else {
                0
            };
            assert_eq!(god == lawful || god == 0 && lawful == 0, aligned);
        }
    }
}

// C: vault.c invault, vault_summon_gd
#[test]
fn a_staged_vault_holds_the_hero_and_its_guard_comes() {
    let mut s = staged(5, json!({"room": {"vault": {}}}));
    assert_eq!(s.world().level.rooms[0].rtype, VAULT);
    let guards = |s: &AgentSession| {
        s.world()
            .arena
            .actors
            .values()
            .filter(|a| a.mon.isgd)
            .count()
    };
    // C: mkroom.h FILL_NORMAL, sp_lev.c fill_special_room: gold on each of the 2x2 squares
    let w = s.world();
    let gold = w
        .arena
        .items
        .values()
        .filter(|i| i.class == ItemClass::Coin);
    assert_eq!(gold.count(), 4);
    assert_eq!(guards(&s), 0);
    s.step(ActionAst::Wait).unwrap();
    assert_eq!(guards(&s), 1);
}

#[test]
fn the_new_commands_go_by_name_and_by_key() {
    for (name, key, cmd) in [
        ("chat", Some('\u{e3}'), Command::Chat),
        ("run", Some('G'), Command::Run),
        ("rush", Some('g'), Command::Rush),
        ("travel", Some('_'), Command::Travel),
        ("retravel", Some('\u{1f}'), Command::Retravel),
        ("inventorybill", None, Command::InventoryBill),
    ] {
        assert_eq!(command_for_name(name), Some(cmd.clone()), "{name}");
        if let Some(key) = key {
            assert_eq!(command_for_key(key), Some(cmd), "{name}");
        }
    }
}

// C: cmd.c reset_commands (number_pad off: `highc` of a walk key runs)
#[test]
fn the_shifted_walk_keys_are_the_run_moves() {
    for (name, key, dir) in [
        ("runwest", 'H', Direction::West),
        ("runnorthwest", 'Y', Direction::NorthWest),
        ("runnorth", 'K', Direction::North),
        ("runnortheast", 'U', Direction::NorthEast),
        ("runeast", 'L', Direction::East),
        ("runsoutheast", 'N', Direction::SouthEast),
        ("runsouth", 'J', Direction::South),
        ("runsouthwest", 'B', Direction::SouthWest),
    ] {
        let cmd = Command::ShiftMove(dir);
        assert_eq!(command_for_name(name), Some(cmd.clone()), "{name}");
        assert_eq!(command_for_key(key), Some(cmd.clone()), "{name}");
        assert!(default_keymap().contains(&(key, cmd)), "{name}");
    }
}

// C: cmd.c do_rush, do_run, do_run_east: run 2, 3 and 1; each moves the hero
#[test]
fn rush_run_and_the_shifted_move_run_the_hero() {
    let east = vec![Answer::Direction(Direction::East)];
    for (cmd, answers) in [
        (Command::Rush, east.clone()),
        (Command::Run, east),
        (Command::ShiftMove(Direction::East), vec![]),
    ] {
        let mut s = staged(5, json!({"room": {"vault": {}}}));
        let hero = |s: &AgentSession| {
            let w = s.world();
            w.arena.actors[w.player_id].coord
        };
        let start = hero(&s);
        let reply = s.command(cmd.clone(), &answers);
        assert!(matches!(reply, Reply::Done { .. }), "{cmd:?}: {reply:?}");
        assert_ne!(hero(&s), start, "{cmd:?}");
    }
}

// C: sounds.c dochat, cmd.c do_run, dotravel, doretravel
#[test]
fn the_new_commands_ask_their_direction_or_goal() {
    let mut s = AgentSession::new(5).unwrap();
    for (cmd, id) in [
        (Command::Chat, "getdir:chat"),
        (Command::Run, "getdir:run"),
        (Command::Rush, "getdir:rush"),
    ] {
        let Reply::Ask(p) = s.command(cmd, &[]) else {
            panic!("a direction is asked")
        };
        assert_eq!((p.id.as_str(), p.kind), (id, PromptKind::Direction));
    }
    let Reply::Ask(p) = s.command(Command::Travel, &[]) else {
        panic!("a goal is asked")
    };
    assert_eq!(p.kind, PromptKind::Position);
    for (cmd, answers) in [
        (Command::Chat, vec![Answer::Direction(Direction::East)]),
        (Command::Run, vec![Answer::Direction(Direction::East)]),
        (
            Command::Travel,
            vec![Answer::Position(Coord::new_unchecked(3, 3))],
        ),
        (Command::Retravel, vec![]),
        (Command::InventoryBill, vec![]),
    ] {
        let reply = s.command(cmd.clone(), &answers);
        assert!(matches!(reply, Reply::Done { .. }), "{cmd:?}: {reply:?}");
    }
}

fn args_of(name: &str) -> Value {
    match name {
        "travel" => json!({"action": name, "x": 3, "y": 3}),
        _ => json!({"action": name, "direction": "east"}),
    }
}

#[test]
fn mcp_and_json_rpc_know_the_same_names() {
    let mut s = AgentSession::new(5).unwrap();
    let list = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
    let tools = handle_mcp_request(&mut s, &list.to_string()).unwrap();
    let text = tools.to_string();
    for name in M5C_STEP_ACTIONS {
        assert!(text.contains(&format!("\"{name}\"")), "{name} in the enum");
        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"nethacked_step","arguments": args_of(name)}});
        let r = handle_mcp_request(&mut s, &call.to_string()).unwrap();
        assert!(
            r.get("error").is_none() && r["result"]["isError"] != json!(true),
            "{r}"
        );
        let step =
            json!({"jsonrpc":"2.0","id":3,"method":"nethacked.step","params": args_of(name)});
        let r = handle_jsonrpc_request(&mut s, &step.to_string()).unwrap();
        assert!(r.get("error").is_none(), "{name}: {r}");
    }
    let run = s.parse_named("run", &Default::default());
    assert!(run.is_err(), "a run takes a direction");
    let args = nethacked_agent::ActionArgs {
        direction: Some("east".into()),
        ..Default::default()
    };
    let run = s.parse_named("run", &args).unwrap();
    assert_eq!(run, ActionAst::Run(Direction::East, RunMode::Run));
}

#[tokio::test]
async fn graphql_knows_the_same_names() {
    use nethacked_agent::graphql::{create_schema, AppState, Authorized};
    let schema = create_schema(AppState::new(5).unwrap());
    for name in M5C_STEP_ACTIONS {
        let q = format!(
            "mutation {{ stepAction(action: \"{name}\", direction: \"east\", targetX: 3, targetY: 3) {{ success }} }}"
        );
        let r = schema
            .execute(async_graphql::Request::new(q).data(Authorized(true)))
            .await;
        assert!(r.errors.is_empty(), "{name}: {:?}", r.errors);
    }
}

// C: invent.c dotypeinv, shk.c doinvbill(1)
#[test]
fn the_used_up_goods_of_the_bill_are_shown_in_a_window() {
    use nethacked_i18n::{Locale, Messages};
    for locale in [Locale::En, Locale::Uk] {
        let stage =
            json!({"room": {"shop": {"type": "delicatessen", "unpaid": "potion of water"}}});
        let mut s = staged(5, stage);
        s.world_mut().locale = locale;
        let potion = s.inventory().into_iter().next_back();
        let letter = potion.expect("the potion").letter;
        s.command(Command::Quaff, &[Answer::Item(letter)]);
        let Reply::Ask(kinds) = s.command(Command::InventType, &[]) else {
            panic!("which type");
        };
        let PromptKind::Menu { items, .. } = kinds.kind else {
            panic!("a menu");
        };
        let x = items
            .iter()
            .position(|i| i.keys.contains('x'))
            .expect("used up");
        let Reply::Ask(window) = s.command(Command::InventType, &[Answer::Menu(vec![x])]) else {
            panic!("the window");
        };
        let PromptKind::Page { lines } = window.kind else {
            panic!("a page: {:?}", window.kind);
        };
        assert_eq!(lines[0], Messages::used_up_title(locale));
        assert!(lines.iter().any(|l| l.starts_with("x - ")), "{lines:?}");
        let closed = [Answer::Menu(vec![x]), Answer::Cancel];
        assert!(matches!(
            s.command(Command::InventType, &closed),
            Reply::Done { .. }
        ));
    }
}

// C: mkobj.c mksobj, shk.c bp_to_obj: each staged object has a number of its own
#[test]
fn a_stage_with_items_and_an_unpaid_one_bills_that_one() {
    let stage = json!({"room": {"shop": {"type": "delicatessen", "unpaid": "dagger"}},
        "items": [{"name": "food ration"}, {"name": "gold piece", "qty": 500}]});
    let mut s = staged(5, stage);
    s.command(Command::Pay, &[]);
    let q = s.pending_question().expect("the bill's menu");
    let rows: Vec<&str> = q.rows.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("dagger"), "{rows:?}");
}
