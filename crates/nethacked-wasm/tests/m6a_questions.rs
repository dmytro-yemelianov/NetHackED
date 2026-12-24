//! M6A A1: the page is asked the questions of waves 1 and 2 by `step`, and
//! answers them; `quaff`, `dip`, `sit` and `force` are its actions too.

use nethacked_wasm::WasmGameSession;
use serde_json::Value;

fn staged(stage: &str) -> WasmGameSession {
    let mut s = WasmGameSession::new(42).unwrap();
    s.set_dev(true);
    step(&mut s, "stage", Some(stage));
    s
}

fn step(s: &mut WasmGameSession, action: &str, arg: Option<&str>) -> String {
    let r = s.step(action, arg.map(String::from), None, None);
    assert!(!r.contains("\"error\""), "{action}: {r}");
    r
}

fn question(s: &WasmGameSession) -> Value {
    serde_json::from_str::<Value>(&s.pending_question_json()).unwrap()["text"].clone()
}

/// The index of the last carried item, the one a stage gave.
fn last(s: &WasmGameSession) -> String {
    let items: Value = serde_json::from_str(&s.inventory_json()).unwrap();
    (items.as_array().unwrap().len() - 1).to_string()
}

/// The question `trigger` raises says `text` and is gone once `answer` is given.
fn asked_and_answered(mut s: WasmGameSession, text: &str, answer: &str) {
    let asked = question(&s);
    assert!(asked.as_str().is_some_and(|q| q.contains(text)), "{asked}");
    step(&mut s, "answer", Some(answer));
    assert_ne!(question(&s), asked, "asked again");
}

/// The page asks what to charge as an item, by `command_json`, and its letter answers.
#[test]
fn what_to_charge_is_an_item_of_the_page() {
    let mut s = staged(
        r#"{"items":[{"name":"wand of light","spe":0},
            {"name":"scroll of charging","buc":"uncursed"}]}"#,
    );
    let scroll = last(&s);
    step(&mut s, "read", Some(&scroll));
    let asked: Value = serde_json::from_str(&s.command_json(r#""answer""#, "[]", 80)).unwrap();
    let wand = &asked["reply"]["Ask"]["kind"]["Item"]["candidates"][0]["letter"];
    let letter = wand.as_str().unwrap_or_else(|| panic!("{asked}"));
    let answer = format!(r#"[{{"Item":"{letter}"}}]"#);
    let said = s.command_json(r#""answer""#, &answer, 80);
    assert!(said.contains("Done"), "{said}");
    assert_eq!(question(&s), Value::Null);
}

#[test]
fn each_question_is_asked_and_answered_through_step() {
    let mut s = staged(r#"{"items":[{"name":"lock pick"}]}"#);
    let pick = last(&s);
    step(&mut s, "apply", Some(&pick));
    asked_and_answered(s, "In what direction?", ".");

    let mut s = staged(r#"{"terrain":[{"kind":"fountain"}]}"#);
    step(&mut s, "quaff", None);
    asked_and_answered(s, "Drink from the fountain?", "y");

    let box_here = r#""terrain":[{"kind":"box"}]"#;
    let dagger = r#""items":[{"name":"dagger","worn":"wield"}]"#;
    let mut s = staged(&format!("{{{dagger},{box_here}}}"));
    step(&mut s, "force", None);
    asked_and_answered(s, "force its lock?", "y");

    let mut s = staged(&format!("{{{box_here}}}"));
    let here: Value = serde_json::from_str(&s.get_observation_json()).unwrap();
    let at = |k: &str| here["player_coord"][k].as_u64().unwrap() as u32;
    let r = s.step("untrap", None, Some(at("x")), Some(at("y")));
    assert!(!r.contains("\"error\""), "{r}");
    asked_and_answered(s, "Check it for traps?", "n");

    let mut s = staged(r#"{"terrain":[{"kind":"hole","dx":1,"seen":true}]}"#);
    step(&mut s, "move", Some("east"));
    asked_and_answered(s, "hole", "n");

    let mut s = staged(
        r#"{"intrinsics":[{"prop":"Teleport_control"}],
        "items":[{"name":"scroll of teleportation","buc":"cursed"}]}"#,
    );
    let scroll = last(&s);
    step(&mut s, "read", Some(&scroll));
    asked_and_answered(s, "To what level", "1");
}

#[test]
fn dipping_underfoot_and_sitting_are_steps() {
    let mut s = staged(r#"{"terrain":[{"kind":"sink"}]}"#);
    step(&mut s, "dip", Some("0:here"));
    assert!(question(&s).as_str().is_some_and(|q| q.contains("sink")));
    step(&mut s, "answer", Some("n"));
    step(&mut s, "sit", None);
}

// C: cmd.c dotelecmd, teleport.c scrolltele
#[test]
fn the_square_of_a_teleport_is_asked_by_command_json() {
    let mut s = staged(
        r#"{"intrinsics":[{"prop":"Teleport_control"}],
        "items":[{"name":"scroll of teleportation","buc":"uncursed"}]}"#,
    );
    let run = |s: &mut WasmGameSession, cmd: &str, answers: &str| -> Value {
        let r: Value = serde_json::from_str(&s.command_json(cmd, answers, 80)).unwrap();
        r["reply"].clone()
    };
    let refused = run(&mut s, r#""teleport""#, "[]");
    assert_eq!(
        refused["Done"]["messages"][0], "You don't know that spell.",
        "{refused}"
    );
    let scroll = last(&s);
    step(&mut s, "read", Some(&scroll));
    let asked = run(&mut s, r#""answer""#, "[]");
    assert_eq!(asked["Ask"]["kind"], "Position", "{asked}");
    let here: Value = serde_json::from_str(&s.get_observation_json()).unwrap();
    let answers = format!(r#"[{{"Position":{}}}]"#, here["player_coord"]);
    let done = run(&mut s, r#""answer""#, &answers);
    assert!(done.get("Done").is_some(), "{done}");
    assert_eq!(s.pending_question_json(), "null");
    step(&mut s, "teleport", None);
}
