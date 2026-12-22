//! The status lines for the browser: C `botl.c`, fitted and localized by the
//! engine. The page draws them and holds no status text.

use wasm_bindgen::prelude::*;

use crate::WasmGameSession;

/// C `COLNO`: the width the status lines are fitted to.
pub(crate) const WIDTH: usize = 80;

impl WasmGameSession {
    /// `{"lines": [l1, l2], "status": <Status>, "name", "depth", "nutrition"}`.
    pub(crate) fn status_value(&self, show_time: bool, show_exp: bool) -> serde_json::Value {
        let w = self.session.world();
        let name = w.arena.actors.get(w.player_id).map(|p| p.name.clone());
        serde_json::json!({
            "lines": self.session.status_lines(WIDTH, show_time, show_exp),
            "status": self.session.status(),
            "name": name.unwrap_or_default(),
            "depth": w.shown_level(),
            "nutrition": w.player_nutrition,
        })
    }
}

#[wasm_bindgen]
impl WasmGameSession {
    /// The status as JSON: C's two lines (`show_time` is the `time` option,
    /// `show_exp` is `showexp`) and the numbers behind them.
    #[wasm_bindgen(js_name = statusJson)]
    pub fn status_json(&self, show_time: bool, show_exp: bool) -> String {
        self.status_value(show_time, show_exp).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_lines_and_numbers() {
        let s = WasmGameSession::new_with_character(7, "valkyrie", "human", "Brynhild").unwrap();
        let v = s.status_value(true, false);
        let lines = v["lines"].as_array().unwrap();
        assert!(lines[0].as_str().unwrap().starts_with("Brynhild the "));
        assert!(lines[1].as_str().unwrap().contains("T:1"), "{lines:?}");
        assert!(lines.iter().all(|l| l.as_str().unwrap().len() <= WIDTH));
        assert_eq!(v["status"]["hp"], 16); // C u_init: Valkyrie 14 + human 2
        assert_eq!(v["name"], "Brynhild");
        let off = s.status_value(false, false);
        assert!(!off["lines"][1].as_str().unwrap().contains("T:"));
    }
}
