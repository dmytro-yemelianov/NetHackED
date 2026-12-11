//! The end of the game for the browser: the year, the date and the record the
//! engine ranks the hero against, and the record file's text. The page keeps
//! the record in `localStorage`; the engine owns its format.

use nethacked_agent::{insert_entry, parse_record, record_text};
use wasm_bindgen::prelude::*;

use crate::WasmGameSession;

/// The record after adding `line` (the `record_line` of `Reply::Ended`) to
/// `old`. A missing or garbled `old` counts as empty (C `readentry` skips
/// what it cannot parse); a line that is no entry (a 0-point game) leaves
/// the list as it was.
pub(crate) fn updated_record(old: &str, line: &str) -> String {
    let mut list = parse_record(old);
    for e in parse_record(line) {
        insert_entry(&mut list, e);
    }
    record_text(&list)
}

#[wasm_bindgen]
impl WasmGameSession {
    /// The tombstone year, the date (yyyymmdd) and the record file's text
    /// this game's end is ranked against (`AgentSession::set_end_context`).
    #[wasm_bindgen(js_name = setEndContext)]
    pub fn set_end_context(&mut self, year: i32, date: u32, record: &str) {
        self.session
            .set_end_context(year, date, parse_record(record));
    }

    /// The local time the end flow starts, as hh*10000 + mm*100 + ss (C
    /// `hhmmss`); an invalid time clears it (`AgentSession::set_end_time`).
    #[wasm_bindgen(js_name = setEndTime)]
    pub fn set_end_time(&mut self, hhmmss: u32) {
        self.session.set_end_time(hhmmss);
    }
}

/// The record text with this game's line added (C `topten`'s rewrite).
#[wasm_bindgen(js_name = recordUpdate)]
pub fn record_update(old: &str, line: &str) -> String {
    updated_record(old, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str =
        "3.7.0 500 0 1 1 0 12 0 20261210 20261210 501 Val Hum Fem Neu Hero,killed by a newt\n";

    #[test]
    fn garbled_record_is_replaced_by_a_fresh_list() {
        let list = updated_record("\u{0}\u{1}not a record\n\n???", LINE);
        assert_eq!(parse_record(&list).len(), 1);
        assert_eq!(parse_record(&list)[0].points, 500);
    }

    #[test]
    fn empty_record_and_zero_point_line() {
        assert_eq!(updated_record("", LINE).lines().count(), 1);
        assert_eq!(updated_record("", ""), "");
        let kept = updated_record(&updated_record("", LINE), "garbage");
        assert_eq!(kept.lines().count(), 1);
    }

    #[test]
    fn higher_score_ranks_first() {
        let low = updated_record("", LINE);
        let both = updated_record(&low, &LINE.replace(" 500 ", " 900 "));
        let pts: Vec<i64> = parse_record(&both).iter().map(|e| e.points).collect();
        assert_eq!(pts, [900, 500]);
    }

    #[test]
    fn a_finished_game_through_the_wasm_session() {
        let mut s = WasmGameSession::new_with_character(7, "valkyrie", "human", "T").unwrap();
        s.set_end_context(2026, 20261210, "garbage");
        s.set_end_time(142305);
        let run = |s: &mut WasmGameSession, a: &str| -> serde_json::Value {
            serde_json::from_str(&s.command_json("\"quit\"", a, 80)).unwrap()
        };
        assert!(run(&mut s, "[]")["reply"]
            .to_string()
            .contains("yn_function:quit"));
        let done = run(&mut s, r#"[{"YesNo":"y"}]"#);
        assert!(done["reply"]["Done"]["observation"]["is_game_over"]
            .as_bool()
            .unwrap());
        let mut answers = Vec::new();
        let ended = loop {
            let out: serde_json::Value = serde_json::from_str(&s.command_json(
                "\"disclose\"",
                &serde_json::to_string(&answers).unwrap(),
                80,
            ))
            .unwrap();
            if let Some(e) = out["reply"].get("Ended") {
                break e.clone();
            }
            answers.push(serde_json::json!(
                if out["reply"].to_string().contains("yn_function") {
                    serde_json::json!({"YesNo": "n"})
                } else {
                    serde_json::json!("Cancel")
                }
            ));
        };
        assert!(ended["how"].as_str().unwrap().contains("quit"));
        assert!(ended["dumplog"]
            .as_str()
            .unwrap()
            .contains("ended 2026-12-10 14:23:05."));
        let rec = updated_record("garbage", ended["record_line"].as_str().unwrap());
        assert!(rec.lines().count() <= 1);
    }
}
