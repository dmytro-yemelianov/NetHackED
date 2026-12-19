//! The command API for the browser: `AgentSession::command` and the key map,
//! as JSON. The page holds no key table and no game text.

use nethacked_agent::{
    command_for_key, command_for_name, command_help, default_keymap, pack_messages,
    unknown_command_text, ActionArgs, Answer, CellKind, Command, Reply,
};
use nethacked_types::{Coord, Locale};
use wasm_bindgen::prelude::*;

use crate::WasmGameSession;

/// Actions whose argument is an inventory/spell index or amount.
pub(crate) const INDEX_ACTIONS: &[&str] = &[
    "drop",
    "wield",
    "wear",
    "remove",
    "takeoff",
    "quiver",
    "eat",
    "quaff",
    "read",
    "rub",
    "price_check",
    "appraise",
    "apply",
    "light",
    "sacrifice",
    "donate",
];
/// Actions whose argument is a direction.
const DIRECTION_ACTIONS: &[&str] = &[
    "move",
    "cast",
    "zap",
    "fire",
    "kick",
    "open_door",
    "close_door",
    "untrap",
];
/// Actions whose argument is free text. M3's take their item and the rest in
/// one string (`wieldcount` "2 5", `throw` "2 east"; see `parse_action`);
/// `quivercount` "2 5" or "2 <token JSON>" adds the item after the count;
/// `wieldhands`, `quiverempty`, `swap` and `twoweapon` take none.
const TEXT_ACTIONS: &[&str] = &[
    "wish",
    "stage",
    "answer",
    "engrave",
    "dip",
    "puton",
    "takeoffall",
    "wieldcount",
    "quivercount",
    "throw",
    "enhance",
    "drop_count",
    "pickup_some",
    "call_type",
    "name_item",
    "call_floor",
    "rename_discovery",
    "adjust",
];

/// Map a raw string argument onto the shared [`ActionArgs`] fields for `action`.
pub(crate) fn action_args_for(
    action: &str,
    arg: Option<String>,
    player: Option<Coord>,
    target: Option<(usize, usize)>,
) -> ActionArgs {
    let a = action.trim().to_lowercase();
    let mut args = ActionArgs {
        player,
        target,
        ..ActionArgs::default()
    };
    if INDEX_ACTIONS.contains(&a.as_str()) {
        args.index = arg.and_then(|s| s.trim().parse::<usize>().ok());
    } else if DIRECTION_ACTIONS.contains(&a.as_str()) {
        args.direction = arg;
    } else if TEXT_ACTIONS.contains(&a.as_str()) {
        args.text = arg;
    }
    args
}

fn error_json(msg: impl std::fmt::Display) -> String {
    serde_json::json!({ "error": msg.to_string() }).to_string()
}

/// The top-line pages of a reply: `Done` messages, or a non-empty `Refused`
/// message, else none (C: `update_topl` packing, `pack_messages`).
fn pages_of(reply: &Reply, width: usize, locale: Locale) -> Vec<String> {
    match reply {
        Reply::Done { messages, .. } => pack_messages(messages, width, locale),
        Reply::Refused { message } if !message.is_empty() => {
            pack_messages(std::slice::from_ref(message), width, locale)
        }
        Reply::Ask(_) | Reply::Saved { .. } | Reply::Ended(_) | Reply::Refused { .. } => Vec::new(),
    }
}

#[wasm_bindgen]
impl WasmGameSession {
    /// Run a command with its answers: `{"reply": <Reply>, "pages": [..]}`.
    /// `command` is the JSON of `Command`, `answers` a JSON array of `Answer`.
    pub fn command_json(&mut self, command: &str, answers: &str, width: u32) -> String {
        let cmd: Command = match serde_json::from_str(command) {
            Ok(c) => c,
            Err(e) => return error_json(format!("bad command: {e}")),
        };
        let answers: Vec<Answer> = match serde_json::from_str(answers) {
            Ok(a) => a,
            Err(e) => return error_json(format!("bad answers: {e}")),
        };
        let reply = self.session.command(cmd, &answers);
        let locale = self.session.world().get_locale();
        let pages = pages_of(&reply, width as usize, locale);
        serde_json::json!({ "reply": reply, "pages": pages }).to_string()
    }

    /// The question the engine waits on, as JSON (`QuestionView`), or `null`.
    #[wasm_bindgen(js_name = pendingQuestionJson)]
    pub fn pending_question_json(&self) -> String {
        serde_json::to_string(&self.session.pending_question()).unwrap_or_else(|_| "null".into())
    }

    /// Lines packed into top-line pages of `width`, `--More--` on all but the
    /// last (C `update_topl`); `lines` is a JSON array of strings.
    #[wasm_bindgen(js_name = packJson)]
    pub fn pack_json(&self, lines: &str, width: u32) -> String {
        let lines: Vec<String> = serde_json::from_str(lines).unwrap_or_default();
        let locale = self.session.world().get_locale();
        serde_json::to_string(&pack_messages(&lines, width as usize, locale)).unwrap_or_default()
    }

    /// The `^P` ring, oldest first.
    pub fn messages_json(&self) -> String {
        serde_json::to_string(&self.session.messages()).unwrap_or_default()
    }

    /// The screen as 21 rows of 80 `[ch, kind, color, pet]` cells (C
    /// `display.c`); `pet` is C's `MG_PET`, which the page draws with
    /// `hilite_pet`.
    pub fn screen_json(&self) -> String {
        let rows: Vec<Vec<(String, CellKind, u8, bool)>> = self
            .session
            .screen()
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|c| (c.ch.to_string(), c.kind, c.color, c.pet))
                    .collect()
            })
            .collect();
        serde_json::to_string(&rows).unwrap_or_default()
    }

    /// What the last step drew over the map for a moment, as the agent
    /// crate's `ScreenEffect` list: a ray's squares in flight order, each
    /// `[x, y]` with a cell as in `screen_json`.
    pub fn effects_json(&self) -> String {
        serde_json::to_string(&self.session.effects()).unwrap_or_default()
    }

    /// The carried items, lettered.
    pub fn inventory_json(&self) -> String {
        serde_json::to_string(&self.session.inventory()).unwrap_or_default()
    }
}

/// The default key map as `{"z":"zap", "\u0010":"prevmsg", ...}`: a key to
/// the JSON of its `Command` (C `cmd.c` bindings).
#[wasm_bindgen]
pub fn keymap_json() -> String {
    let map: serde_json::Map<String, serde_json::Value> = default_keymap()
        .into_iter()
        .filter_map(|(k, c)| Some((k.to_string(), serde_json::to_value(c).ok()?)))
        .collect();
    serde_json::Value::Object(map).to_string()
}

/// The `Command` a key is bound to as JSON, count digits included (C `parse`
/// and `get_count`), or `null` when the key is bound to nothing.
#[wasm_bindgen(js_name = commandForKey)]
pub fn command_for_key_json(key: &str) -> String {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => command_for_key(c).map_or("null".into(), |cmd| {
            serde_json::to_string(&cmd).unwrap_or_default()
        }),
        _ => "null".into(),
    }
}

/// What a key answers at a direction prompt (C `getdir`): `["West", -1, 0]`,
/// or `null` when the key is no direction. `.` and `s` give `["None", 0, 0]`.
#[wasm_bindgen(js_name = directionForKey)]
pub fn direction_for_key_json(key: &str) -> String {
    let dir = key
        .chars()
        .next()
        .filter(|_| key.chars().count() == 1)
        .and_then(nethacked_agent::direction_for_key);
    match dir {
        Some(d) => {
            let (dx, dy) = d.delta();
            serde_json::json!([d, dx, dy]).to_string()
        }
        None => "null".into(),
    }
}

/// The `Command` of a C command name as JSON, or `{"Unknown": <engine text>}`.
#[wasm_bindgen]
pub fn command_for_name_json(name: &str, locale: &str) -> String {
    match command_for_name(name.trim()) {
        Some(cmd) => serde_json::to_string(&cmd).unwrap_or_default(),
        None => serde_json::json!({
            "Unknown": unknown_command_text(name.trim(), Locale::parse(locale))
        })
        .to_string(),
    }
}

/// `[[key, text], ...]`: C's description of every bound key, localized.
#[wasm_bindgen]
pub fn help_json(locale: &str) -> String {
    let locale = Locale::parse(locale);
    let rows: Vec<(String, String)> = default_keymap()
        .into_iter()
        .map(|(k, c)| (k.to_string(), command_help(&c, locale)))
        .collect();
    serde_json::to_string(&rows).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn wizard() -> WasmGameSession {
        WasmGameSession::new_with_character(7, "wizard", "human", "").unwrap()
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
        let mut s = wizard();
        let v = run(&mut s, "\"zap\"", "[]");
        let ask = v["reply"].to_string();
        assert!(
            ask.contains("getobj:zap") && ask.contains("[c or ?*]"),
            "{ask}"
        );
        let v = run(&mut s, "\"zap\"", r#"[{"Item":"c"}]"#);
        assert!(v["reply"].to_string().contains("getdir:zap"));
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
        // alone, or a monster that comes near stops the search
        let mut w = s.session.world().clone();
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
}
