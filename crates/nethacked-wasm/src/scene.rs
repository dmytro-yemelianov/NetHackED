//! The scene of the first-person view (`nethacked-scene`): what the hero knows,
//! for the view's module that the play page loads (web/play/fp.js).

use wasm_bindgen::prelude::*;

use crate::status::WIDTH;
use crate::WasmGameSession;

#[wasm_bindgen]
impl WasmGameSession {
    /// The scene now, as JSON of the contract, with C's two status lines
    /// (options as in `statusJson`). Each call is a scene of its own: `seq`
    /// goes up by one, and starts at 1 in a new or restored game. The page
    /// draws the messages itself.
    #[wasm_bindgen(js_name = sceneJson)]
    pub fn scene_json(&mut self, show_time: bool, show_exp: bool) -> String {
        let status = self.session.status_lines(WIDTH, show_time, show_exp);
        let scene = self.scenes.translate_session(&self.session, &[], &status);
        serde_json::to_string(&scene).unwrap_or_default()
    }

    /// The names of the commands that fit now (`command_for_name_json` takes
    /// them), as a JSON list: the page's panel of buttons.
    #[wasm_bindgen(js_name = actionsJson)]
    pub fn actions_json(&self) -> String {
        serde_json::to_string(&self.session.actions()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_follow_one_another() {
        let mut s = WasmGameSession::new_with_character(7, "valkyrie", "human", "B").unwrap();
        let read = |s: &mut WasmGameSession| -> serde_json::Value {
            serde_json::from_str(&s.scene_json(true, false)).unwrap()
        };
        let one = read(&mut s);
        s.step("wait", None, None, None);
        let two = read(&mut s);
        assert_eq!(
            (one["seq"].as_u64(), two["seq"].as_u64()),
            (Some(1), Some(2))
        );
        assert_eq!(one["hero"]["face"]["key"], "hero:valkyrie:human");
        assert!(two["turn"].as_u64() > one["turn"].as_u64());
        let status = two["hud"]["status"].to_string();
        assert!(
            status.contains("Dlvl:1") && status.contains("T:"),
            "{status}"
        );
    }

    #[test]
    fn the_status_is_in_the_games_language() {
        let mut s = WasmGameSession::new_with_character(7, "valkyrie", "human", "B").unwrap();
        s.set_locale("uk").unwrap();
        let scene: serde_json::Value = serde_json::from_str(&s.scene_json(true, false)).unwrap();
        assert_eq!(scene["hud"]["status"], s.status_value(true, false)["lines"]);
    }
}
