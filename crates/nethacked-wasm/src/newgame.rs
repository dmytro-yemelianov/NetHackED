//! The character of a new game, from the fields the page sends.

use nethacked_data::roles::CharacterConfig;
use wasm_bindgen::prelude::*;

use crate::WasmGameSession;

/// A new game's character: `pet` is `dog`, `cat`, `horse`, `none` or
/// `random`; empty is C's default. The one parser is the agent's.
// C: options.c optfn_pettype
pub(crate) fn new_game_config(
    role: &str,
    race: &str,
    name: &str,
    pet: &str,
) -> Result<CharacterConfig, JsValue> {
    let field = |key: &str| match key {
        "role" => Some(role),
        "race" => Some(race),
        "gender" => Some("female"),
        "pettype" => Some(pet).filter(|p| !p.is_empty()),
        _ => None,
    };
    let name = Some(name).filter(|n| !n.is_empty());
    nethacked_agent::parse_new_game(name, field).map_err(|e| JsValue::from_str(&e))
}

#[cfg(test)]
mod tests {
    use crate::WasmGameSession;
    use serde_json::Value;

    fn pets_of(s: &WasmGameSession) -> Vec<Value> {
        let v: Value = serde_json::from_str(&s.screen_json()).unwrap();
        let cells = v
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|r| r.as_array().unwrap());
        cells.filter(|c| c[3] == true).cloned().collect()
    }

    #[test]
    fn screen_json_marks_the_pet_the_form_chose() {
        // C: options.c optfn_pettype, display.c MG_PET
        let kitten = WasmGameSession::new_with_character(7, "wizard", "human", "").unwrap();
        let kitten = pets_of(&kitten);
        assert_eq!(kitten.len(), 1);
        assert_eq!(kitten[0][0], "f");
        assert_eq!(kitten[0][1], "Monster");
        let dog = WasmGameSession::new_with_pet(7, "valkyrie", "human", "", "dog").unwrap();
        assert_eq!(pets_of(&dog)[0][0], "d");
        let none = WasmGameSession::new_with_pet(7, "valkyrie", "human", "", "none").unwrap();
        assert!(pets_of(&none).is_empty());
    }

    /// Noon of 2026-12-24, a full moon (calendar.c `phase_of_the_moon`).
    const FULL_MOON_NOON: f64 = 1_798_113_600.0;

    #[test]
    fn the_page_gives_the_time_at_the_start() {
        let mut s = WasmGameSession::new(12).unwrap();
        let lines: Vec<String> = serde_json::from_str(&s.start_clock_json(FULL_MOON_NOON)).unwrap();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(s.session.world().clock.now.is_some());
    }
}

#[wasm_bindgen]
impl WasmGameSession {
    /// The session starts at the host's time `now`, local seconds since
    /// 1970-01-01 00:00 of its zone: a JSON array of the lines C says of the
    /// moon and of Friday the 13th.
    #[wasm_bindgen(js_name = startClockJson)]
    pub fn start_clock_json(&mut self, now: f64) -> String {
        let lines = self.session.start_clock(now as i64);
        serde_json::to_string(&lines).unwrap_or_else(|_| "[]".into())
    }
}
