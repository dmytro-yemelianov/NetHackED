//! Tests of the page's commands.

use super::*;
use nethacked_types::{Coord, Tile};
use serde_json::Value;

fn wizard() -> WasmGameSession {
    wizard_of(7)
}

fn wizard_of(seed: u64) -> WasmGameSession {
    WasmGameSession::new_with_character(seed, "wizard", "human", "").unwrap()
}

fn run(s: &mut WasmGameSession, cmd: &str, answers: &str) -> Value {
    serde_json::from_str(&s.command_json(cmd, answers, 80)).unwrap()
}

/// A wizard who is asked `kind` of question about her first object.
fn staged(kind: &str) -> WasmGameSession {
    let mut s = wizard();
    s.session.set_dev(true);
    let q = format!(r#"{{"question":{{"kind":"{kind}","prompt":"Staged?","items":[0]}}}}"#);
    let r = s.step("stage", Some(q), None, None);
    assert!(!r.contains("\"error\""), "{kind}: {r}");
    s
}

/// M4 A4: a staged question of each kind is asked by `command_json`, shown
/// by `pendingQuestionJson`, answered by `Answer` and by the `answer` text
/// action; the engine's words come through.
#[test]
fn a_pending_question_is_asked_and_answered_for_each_kind() {
    let kinds = [
        ("lift", "YesNo", r#"[{"YesNo":"y"}]"#, "y"),
        ("wish", "Text", r#"[{"Text":"axe"}]"#, "axe"),
        // row 0 of the menu is the heading of the class
        ("identify", "Menu", r#"[{"Menu":[1]}]"#, "0"),
    ];
    for (kind, prompt_kind, answers, text) in kinds {
        let mut s = staged(kind);
        let q: Value = serde_json::from_str(&s.pending_question_json()).unwrap();
        assert_eq!(q["text"], "Staged?", "{kind}");
        // another command shows the question as a refusal
        let r = run(&mut s, "\"search\"", "[]");
        assert_eq!(r["reply"]["Refused"]["message"], "Staged?", "{kind}");
        let r = run(&mut s, "\"answer\"", "[]");
        let ask = &r["reply"]["Ask"];
        assert_eq!(ask["text"], "Staged?", "{kind}");
        let k = &ask["kind"];
        assert!(
            k == prompt_kind || k.get(prompt_kind).is_some(),
            "{kind}: {k}"
        );
        let r = run(&mut s, "\"answer\"", answers);
        assert!(r["reply"].get("Done").is_some(), "{kind}: {r}");
        assert_eq!(s.pending_question_json(), "null", "{kind}: answered");
        // the text action answers the same question
        let mut s = staged(kind);
        let r = s.step("wait", None, None, None);
        assert!(
            r.contains("Staged?"),
            "{kind}: the observation carries the question"
        );
        let r = s.step("answer", Some(text.into()), None, None);
        assert!(!r.contains("\"error\""), "{kind}: {r}");
        assert_eq!(s.pending_question_json(), "null", "{kind}: answered");
    }
}

/// A cursed levitation on the up stairs of the first level asks C's
/// question (do.c `doup`) as any other, with "yn" for the page's keys.
#[test]
fn the_way_out_of_the_dungeon_is_asked_yes_or_no() {
    for (answer, leaves) in [(r#"[{"YesNo":"n"}]"#, false), (r#"[{"YesNo":"y"}]"#, true)] {
        let mut s = wizard();
        s.session.set_dev(true);
        let potion = r#"{"items":[{"name":"potion of levitation","buc":"cursed"}]}"#;
        s.step("stage", Some(potion.into()), None, None);
        let letter = s.session.inventory().last().unwrap().letter;
        run(&mut s, "\"quaff\"", &format!(r#"[{{"Item":"{letter}"}}]"#));
        let q: Value = serde_json::from_str(&s.pending_question_json()).unwrap();
        assert_eq!(q["kind"], "YesNo");
        let r = run(&mut s, "\"answer\"", "[]");
        assert_eq!(r["reply"]["Ask"]["kind"]["YesNo"]["choices"], "yn");
        let r = run(&mut s, "\"answer\"", answer);
        let over = &r["reply"]["Done"]["observation"]["is_game_over"];
        assert_eq!(over, leaves, "{r}");
    }
}

#[test]
fn m4_actions_are_text_actions() {
    // M4 A0: every `M4_STEP_ACTIONS` name carries its argument as text.
    let mut s = wizard();
    for name in nethacked_agent::mcp::M4_STEP_ACTIONS {
        let arg = match *name {
            "drop_count" => "0 1",
            "pickup_some" => "0:1",
            "adjust" => "a b 2",
            "call_floor" => "odd",
            _ => "0 odd",
        };
        let r = s.step(name, Some(arg.into()), None, None);
        assert!(!r.contains("\"error\""), "{name}: {r}");
    }
}

#[test]
fn equipment_steps_take_their_item() {
    // Valkyrie (u_init.c): a spear (0), a dagger (1), a worn small shield
    // (2). C's T, W, R and Q act on the item the player names.
    let mut s = WasmGameSession::new_with_character(7, "valkyrie", "human", "T").unwrap();
    let carried = |s: &WasmGameSession| {
        let w = s.session.world();
        w.invent()
    };
    let (dagger, shield) = (carried(&s)[1], carried(&s)[2]);
    let worn = |s: &WasmGameSession| s.session.world().owornmask(shield).0 != 0;
    assert!(!s
        .step("takeoff", Some("2".into()), None, None)
        .contains("error"));
    assert!(!worn(&s), "takeoff 2 takes the shield off");
    s.step("wear", Some("2".into()), None, None);
    assert!(worn(&s), "wear 2 puts it on");
    s.step("remove", Some("2".into()), None, None);
    assert!(!worn(&s), "remove 2 takes it off");
    assert!(!s
        .step("quiver", Some("1".into()), None, None)
        .contains("error"));
    assert_eq!(s.session.world().uquiver(), Some(dagger), "quiver 1");
    s.step("quiverempty", None, None, None);
    s.step("quivercount", Some("1 1".into()), None, None);
    assert!(s.session.world().uquiver().is_some(), "quivercount 1 1");
}

#[test]
fn zap_round_trip() {
    const WAND: &str = r#"[{"Item":"c"}]"#;
    // a wizard whose wand asks for a direction
    let asks = |s: &str| s.contains("getdir:zap");
    let seed = (0..40).find(|&n| asks(&wizard_of(n).command_json("\"zap\"", WAND, 80)));
    let mut s = wizard_of(seed.expect("a wand with a direction"));
    let v = run(&mut s, "\"zap\"", "[]");
    let ask = v["reply"].to_string();
    assert!(
        ask.contains("getobj:zap") && ask.contains("[c or ?*]"),
        "{ask}"
    );
    assert!(asks(&s.command_json("\"zap\"", WAND, 80)));
    let v = run(&mut s, "\"zap\"", r#"[{"Item":"c"},{"Direction":"East"}]"#);
    assert!(v["reply"].get("Done").is_some());
    assert!(v["pages"].is_array());
}

#[test]
fn effects_json_is_an_empty_list_until_a_ray_is_drawn() {
    let s = wizard();
    assert_eq!(s.effects_json(), "[]");
}

#[test]
fn screen_json_has_kinds() {
    let s = wizard();
    let v: Value = serde_json::from_str(&s.screen_json()).unwrap();
    let rows = v.as_array().unwrap();
    assert_eq!(rows.len(), 21);
    assert!(rows.iter().all(|r| r.as_array().unwrap().len() == 80));
    let hero = s
        .session
        .screen()
        .rows
        .iter()
        .flatten()
        .find(|c| c.kind == CellKind::Hero)
        .copied()
        .unwrap();
    let want = serde_json::json!(["@", "Hero", hero.color, false]);
    assert!(rows
        .iter()
        .flat_map(|r| r.as_array().unwrap())
        .any(|c| *c == want));
}

#[test]
fn quivercount_carries_its_count_and_token_as_text() {
    let args = action_args_for("quivercount", Some("2 {\"slot\":1}".into()), None, None);
    assert_eq!(args.text.as_deref(), Some("2 {\"slot\":1}"));
    assert_eq!(args.index, None);
}

#[test]
fn cancel_is_refused() {
    let mut s = wizard();
    let v = run(&mut s, "\"zap\"", r#"["Cancel"]"#);
    assert_eq!(
        v["reply"],
        serde_json::json!({"Refused":{"message":"Never mind."}})
    );
    assert_eq!(v["pages"], serde_json::json!(["Never mind."]));
}

#[test]
fn direction_keys_come_from_the_engine() {
    let d = |k: &str| serde_json::from_str::<Value>(&direction_for_key_json(k)).unwrap();
    assert_eq!(d("h"), serde_json::json!(["West", -1, 0]));
    assert_eq!(d("<"), serde_json::json!(["Up", 0, 0]));
    assert_eq!(d("."), serde_json::json!(["None", 0, 0]));
    assert_eq!(d("s"), serde_json::json!(["None", 0, 0]));
    assert!(d("z").is_null());
}

#[test]
fn count_digits_repeat_a_command() {
    let mut s = wizard();
    // alone and with nothing to find (SDOOR, SCORR), or the search stops
    let mut w = s.session.world().clone();
    for at in (0..80 * 21).map(|n| Coord::new_unchecked(n % 80, n / 80)) {
        if matches!(w.level.get_tile(at).typ(), 14 | 15) {
            w.level.set_tile(at, Tile::Stone);
        }
    }
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.moveloop.debug_mongen = true;
    s.session = nethacked_agent::AgentSession::new_with_world(w).unwrap();
    let key = |k: &str| command_for_key_json(k);
    assert_eq!(key("s"), "\"search\"");
    assert!(key("z").contains("zap"));
    assert_eq!(key("Escape"), "null");
    let turn = |s: &WasmGameSession| s.session.world().scheduler.turn;
    let t0 = turn(&s);
    for d in ["2", "0"] {
        assert_eq!(key(d), format!("{{\"count\":{d}}}"));
        let v = run(&mut s, &key(d), "[]");
        assert!(v["reply"].get("Refused").is_some(), "{v}");
    }
    run(&mut s, &key("s"), "[]");
    assert!(turn(&s) >= t0 + 20, "{} -> {}", t0, turn(&s));
}

#[test]
fn packs_a_long_greeting_into_pages() {
    let mut s = wizard();
    s.session.set_locale(Locale::Uk).unwrap();
    let hello = s.welcome_json();
    let full: Vec<String> = serde_json::from_str(&hello).unwrap();
    assert!(full[0].chars().count() > 80, "{full:?}");
    let pages: Vec<String> = serde_json::from_str(&s.pack_json(&hello, 80)).unwrap();
    assert!(pages.len() > 1, "{pages:?}");
    assert!(pages.iter().all(|p| p.chars().count() <= 80), "{pages:?}");
    let words = |t: &str| {
        t.split_whitespace()
            .filter(|w| !w.starts_with("--"))
            .count()
    };
    assert_eq!(words(&pages.join(" ")), words(&full[0]));
}

#[test]
fn keymap_has_c_keys() {
    let k = keymap_json();
    assert!(k.contains("\"z\":\"zap\""), "{k}");
    assert!(k.contains("\"\\u0010\":\"prevmsg\""), "{k}");
}

#[test]
fn the_magic_actions_take_their_arguments() {
    let args = action_args_for("engrave_with", Some("2 ad aerarium".into()), None, None);
    assert_eq!(args.index, Some(2));
    assert_eq!(args.text.as_deref(), Some("ad aerarium"));
    for name in ["cast_ask", "cast_at", "break_wand"] {
        let args = action_args_for(name, Some("1".into()), None, None);
        assert_eq!(args.index, Some(1), "{name}");
    }
    let mut s = WasmGameSession::new(7).unwrap();
    let said = s.step("spells", None, None, None);
    assert!(said.contains("know any spells"), "{said}");
}
