//! M5c Z2: the page answers the priest's offer and the guard's name (priest.c `priest_talk`,
//! vault.c `invault`), by its commands and by the text action.

use nethacked_wasm::WasmGameSession;
use serde_json::Value;

fn staged(stage: &str, locale: &str) -> WasmGameSession {
    let mut s = WasmGameSession::new(4).unwrap();
    s.set_dev(true);
    s.set_locale(locale).unwrap();
    let r = s.step("stage", Some(stage.into()), None, None);
    assert!(!r.contains("\"error\""), "{r}");
    s
}

fn run(s: &mut WasmGameSession, cmd: &str, answers: &str) -> Value {
    let out: Value = serde_json::from_str(&s.command_json(cmd, answers, 80)).unwrap();
    assert!(out["reply"].is_object(), "{out}");
    out["reply"].clone()
}

fn question(s: &WasmGameSession) -> Value {
    serde_json::from_str(&s.pending_question_json()).unwrap()
}

fn gold(s: &WasmGameSession) -> u64 {
    let obs: Value = serde_json::from_str(&s.get_observation_json()).unwrap();
    obs["player_gold"].as_u64().unwrap()
}

/// The hero two steps north of where she was staged chats with the priest beside her.
fn at_the_offer(locale: &str) -> (WasmGameSession, u64) {
    let room = r#"{"room":{"temple":{}},"items":[{"name":"gold piece","qty":5000}]}"#;
    let mut s = staged(room, locale);
    for _ in 0..2 {
        s.step("move", Some("north".into()), None, None);
    }
    // the priest is beside her: the first direction that gets an offer asked
    let asks = |s: &mut WasmGameSession, dir: &str| {
        run(s, "\"chat\"", &format!(r#"[{{"Direction":"{dir}"}}]"#));
        question(s) != Value::Null
    };
    let dirs = ["North", "West", "East", "NorthWest", "NorthEast"];
    assert!(dirs.iter().any(|d| asks(&mut s, d)), "the priest asks");
    let q = question(&s);
    assert_eq!(q["kind"], "Text", "{q}");
    let text = q["text"].as_str().unwrap();
    let sums = text.split(|c: char| !c.is_ascii_digit());
    let high = sums.filter_map(|n| n.parse().ok()).max().unwrap();
    (s, high)
}

#[test]
fn the_priests_offer_is_given_or_refused() {
    for locale in ["en", "uk"] {
        let (mut s, high) = at_the_offer(locale);
        let asked = run(&mut s, "\"answer\"", "[]");
        assert_eq!(asked["Ask"]["kind"], "Text");
        run(&mut s, "\"answer\"", &format!(r#"[{{"Text":"{high}"}}]"#));
        assert_eq!((question(&s), gold(&s)), (Value::Null, 5000 - high));
        let (mut s, _) = at_the_offer(locale);
        run(&mut s, "\"answer\"", r#"["Cancel"]"#);
        assert_eq!((question(&s), gold(&s)), (Value::Null, 5000));
        let (mut s, high) = at_the_offer(locale);
        s.step("answer", Some(high.to_string()), None, None);
        assert_eq!((question(&s), gold(&s)), (Value::Null, 5000 - high));
    }
}

#[test]
fn the_guard_is_answered_and_asks_an_empty_name_again() {
    for locale in ["en", "uk"] {
        for reply in [r#"[{"Text":"Croesus"}]"#, r#"["Cancel"]"#] {
            let mut s = staged(r#"{"room":{"vault":{}}}"#, locale);
            s.step("wait", None, None, None);
            let asked = question(&s);
            assert_eq!(asked["kind"], "Text", "{asked}");
            run(&mut s, "\"answer\"", r#"[{"Text":""}]"#);
            assert_eq!(question(&s), asked, "asked again");
            run(&mut s, "\"answer\"", reply);
            assert_eq!(question(&s), Value::Null);
        }
    }
}
