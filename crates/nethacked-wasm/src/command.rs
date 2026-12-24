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
    "apply",
    "light",
    "sacrifice",
    "cast_ask",
    "cast_at",
    "break_wand",
];
/// Actions whose argument is a direction.
const DIRECTION_ACTIONS: &[&str] = &[
    "chat",
    "run",
    "rush",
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
    if a == "engrave_with" {
        // one string, the item then what to write: "2 Elbereth"
        let arg = arg.unwrap_or_default();
        let (item, text) = arg.split_once(' ').unwrap_or((&arg, ""));
        args.index = item.parse().ok();
        args.text = Some(text.into());
    } else if INDEX_ACTIONS.contains(&a.as_str()) {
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
mod tests;

#[cfg(test)]
mod tests {
    use super::*;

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
}
