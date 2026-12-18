//! The character of a new game, from the fields the page sends.

use nethacked_data::roles::CharacterConfig;
use wasm_bindgen::JsValue;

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
}
