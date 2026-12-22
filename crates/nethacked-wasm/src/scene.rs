//! The scene of the first-person view (`nethacked-scene`): what the hero knows,
//! for the view's module that the play page loads (web/play/fp.js).

use wasm_bindgen::prelude::*;

use crate::WasmGameSession;
use nethacked_types::Locale;

/// C `COLNO`: the width the status lines are fitted to.
const WIDTH: usize = 80;

#[wasm_bindgen]
impl WasmGameSession {
    /// The scene now, as JSON of the contract, with C's two status lines
    /// (options as in `statusJson`). Each call is a scene of its own: `seq`
    /// goes up by one, and starts at 1 in a new or restored game. The page
    /// draws the messages itself. The lines are English in every language:
    /// the view's font has ASCII only.
    #[wasm_bindgen(js_name = sceneJson)]
    pub fn scene_json(&mut self, show_time: bool, show_exp: bool) -> String {
        let shown = self.session.world().locale;
        self.session.world_mut().set_locale(Locale::En);
        let status = self.session.status_lines(WIDTH, show_time, show_exp);
        self.session.world_mut().set_locale(shown);
        let scene = self.scenes.translate_session(&self.session, &[], &status);
        serde_json::to_string(&scene).unwrap_or_default()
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
    fn a_scene_leaves_the_language_as_it_was() {
        let mut s = WasmGameSession::new_with_character(7, "valkyrie", "human", "B").unwrap();
        s.set_locale("uk").unwrap();
        let before = s.status_value(true, false).to_string();
        assert!(s.scene_json(true, false).contains("Dlvl:1"));
        assert_eq!(s.get_locale(), "uk");
        assert_eq!(s.status_value(true, false).to_string(), before);
    }
}
