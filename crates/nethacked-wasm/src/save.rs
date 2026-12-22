//! Save, restore and the engine's fixed UI lines for the browser. The page
//! keeps the bytes (one per name in `localStorage`); the engine owns the text.

use nethacked_agent::AgentSession;
use wasm_bindgen::prelude::*;

use crate::WasmGameSession;

/// A restored game and C's greeting lines; `take` hands out the session once.
#[wasm_bindgen]
pub struct WasmRestore {
    session: Option<AgentSession>,
    greeting: Vec<String>,
}

#[wasm_bindgen]
impl WasmRestore {
    /// The greeting lines as a JSON array of strings.
    #[wasm_bindgen(js_name = greetingJson)]
    pub fn greeting_json(&self) -> String {
        serde_json::to_string(&self.greeting).unwrap_or_default()
    }

    /// The restored session (once; an error after that).
    pub fn take(&mut self) -> Result<WasmGameSession, JsValue> {
        self.take_session().map_err(|e| JsValue::from_str(&e))
    }
}

impl WasmRestore {
    fn take_session(&mut self) -> Result<WasmGameSession, String> {
        let session = self.session.take().ok_or("already taken")?;
        Ok(session.into())
    }
}

fn restore_inner(bytes: &[u8]) -> Result<WasmRestore, String> {
    let (session, greeting) = AgentSession::restore(bytes)?;
    Ok(WasmRestore {
        session: Some(session),
        greeting,
    })
}

/// C `dorecover` on saved bytes (vanilla rules). The error is the engine's
/// localized message.
#[wasm_bindgen(js_name = restoreSave)]
pub fn restore_save(bytes: &[u8]) -> Result<WasmRestore, JsValue> {
    restore_inner(bytes).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
impl WasmGameSession {
    /// The save of this session (C `dosave0`), without ending it.
    #[wasm_bindgen(js_name = saveBytes)]
    pub fn save_bytes(&self) -> Vec<u8> {
        self.session.save_bytes()
    }

    /// C's new-game greeting as a JSON array of lines.
    #[wasm_bindgen(js_name = welcomeJson)]
    pub fn welcome_json(&self) -> String {
        serde_json::to_string(&self.session.welcome()).unwrap_or_default()
    }

    /// C's two lines around a save, in order: "Saving..." then "Be seeing you...".
    #[wasm_bindgen(js_name = saveLinesJson)]
    pub fn save_lines_json(&self) -> String {
        serde_json::to_string(&self.session.save_lines()).unwrap_or_default()
    }

    /// tty `--More--`, localized.
    #[wasm_bindgen(js_name = moreLabel)]
    pub fn more_label(&self) -> String {
        self.session.more_label()
    }

    /// Where the cursor of a position prompt starts, as `{x, y}` JSON.
    #[wasm_bindgen(js_name = cursorStartJson)]
    pub fn cursor_start_json(&self, prompt_id: &str) -> String {
        serde_json::to_string(&self.session.cursor_start(prompt_id)).unwrap_or_default()
    }

    /// C's text for an empty inventory, localized.
    #[wasm_bindgen(js_name = emptyInventoryText)]
    pub fn empty_inventory_text(&self) -> String {
        self.session.empty_inventory_text()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_restore_round_trip() {
        let mut s = WasmGameSession::new_with_character(7, "wizard", "human", "T").unwrap();
        let out: serde_json::Value =
            serde_json::from_str(&s.command_json("\"save\"", "[]", 80)).unwrap();
        assert!(out["reply"].to_string().contains("yn_function:save"));
        let out: serde_json::Value =
            serde_json::from_str(&s.command_json("\"save\"", r#"[{"YesNo":"y"}]"#, 80)).unwrap();
        let bytes: Vec<u8> =
            serde_json::from_value(out["reply"]["Saved"]["bytes"].clone()).unwrap();
        let mut r = restore_inner(&bytes).unwrap();
        assert!(!r.greeting_json().contains("[]"));
        let back = r.take_session().unwrap();
        assert_eq!(back.status_value(true, false)["name"], "T");
        assert!(r.take_session().is_err());
    }

    #[test]
    fn bad_bytes_give_the_engine_message() {
        let e = restore_inner(b"junk").err().unwrap();
        assert!(!e.is_empty());
    }

    #[test]
    fn fixed_lines_come_from_the_engine() {
        let s = WasmGameSession::new_with_character(7, "wizard", "human", "T").unwrap();
        assert_eq!(s.more_label(), "--More--");
        assert_eq!(s.empty_inventory_text(), "Not carrying anything.");
        assert!(s.welcome_json().contains('T'));
        let lines: Vec<String> = serde_json::from_str(&s.save_lines_json()).unwrap();
        assert_eq!(lines, ["Saving...", "Be seeing you..."]);
    }
}
