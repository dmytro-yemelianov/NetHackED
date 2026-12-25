//! The choice of a character for the page: the engine's questions over keys, then the game.

use nethacked_agent::{Chooser, ChooserStep};
use nethacked_data::choice::{CharacterPicks, Pick};
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_types::Locale;
use wasm_bindgen::prelude::*;

use crate::packs::WasmPack;
use crate::WasmGameSession;

#[wasm_bindgen]
pub struct WasmChoice {
    chooser: Chooser,
    locale: Locale,
}

fn step_name(step: ChooserStep) -> String {
    let name = match step {
        ChooserStep::Asking => "asking",
        ChooserStep::Done => "done",
        ChooserStep::Quit => "quit",
    };
    name.into()
}

#[wasm_bindgen]
impl WasmChoice {
    /// Starts the choice. `pet` as for `new_with_pet`; `role`, if not empty, is chosen already,
    /// as C's `-p` does.
    #[wasm_bindgen(constructor)]
    pub fn new(
        seed: u64,
        name: &str,
        pet: &str,
        lang: &str,
        role: &str,
    ) -> Result<WasmChoice, JsValue> {
        let locale = Locale::parse(lang);
        let mut picks = CharacterPicks::default();
        if !role.is_empty() {
            picks.initrole = match nethacked_agent::role_of(role) {
                Pick::Is(r) => Pick::Is(r),
                _ => return Err(JsValue::from_str(&format!("unknown role '{role}'"))),
            };
        }
        let chooser = Chooser::new(seed, name, pettype(pet)?, picks, locale);
        Ok(WasmChoice { chooser, locale })
    }

    /// The question to draw, `{ prompt, lines: [{ key, text, on }], pick_any }`; `null` once the
    /// choice is over.
    #[wasm_bindgen(js_name = viewJson)]
    pub fn view_json(&self) -> String {
        serde_json::to_string(&self.chooser.view()).unwrap_or_else(|_| "null".into())
    }

    /// One key (`\n` for Enter, `\x1b` for Escape): `asking`, `done` or `quit`.
    pub fn key(&mut self, key: &str) -> String {
        let step = match key.chars().next() {
            Some(c) => self.chooser.key(c),
            None => self.chooser.step(),
        };
        step_name(step)
    }

    /// `asking`, `done` or `quit`.
    pub fn step(&self) -> String {
        step_name(self.chooser.step())
    }

    #[wasm_bindgen(js_name = setPet)]
    pub fn set_pet(&mut self, pet: &str) -> Result<(), JsValue> {
        self.chooser.set_pet(pettype(pet)?);
        Ok(())
    }

    /// The lines the engine said, as a JSON array.
    #[wasm_bindgen(js_name = messagesJson)]
    pub fn messages_json(&mut self) -> String {
        serde_json::to_string(&self.chooser.take_messages()).unwrap_or_else(|_| "[]".into())
    }

    /// The chosen character's game; an error unless the choice is done.
    #[wasm_bindgen(js_name = intoSession)]
    pub fn into_session(self) -> Result<WasmGameSession, JsValue> {
        self.start(Ruleset::vanilla(), RulesetRef::vanilla())
    }

    /// [`into_session`](Self::into_session) on a rule pack's ruleset.
    #[wasm_bindgen(js_name = intoPackSession)]
    pub fn into_pack_session(self, pack: &WasmPack) -> Result<WasmGameSession, JsValue> {
        let (ruleset, rref) = pack.ruleset_and_ref();
        self.start(ruleset, rref)
    }
}

impl WasmChoice {
    fn start(
        self,
        ruleset: std::sync::Arc<Ruleset>,
        ruleset_ref: RulesetRef,
    ) -> Result<WasmGameSession, JsValue> {
        let locale = self.locale;
        let session = self.chooser.into_session(ruleset, ruleset_ref);
        let session = session.ok_or_else(|| JsValue::from_str("no character chosen"))?;
        let mut session = session.map_err(|e| JsValue::from_str(&e))?;
        let _ = session.set_locale(locale);
        Ok(session.into())
    }
}

fn pettype(pet: &str) -> Result<nethacked_data::PetType, JsValue> {
    let pet = Some(pet).filter(|p| !p.is_empty());
    nethacked_agent::parse_pettype(pet).map_err(|e| JsValue::from_str(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn view(c: &WasmChoice) -> Value {
        serde_json::from_str(&c.view_json()).unwrap()
    }

    /// The page asks in its language and starts the game it chose.
    #[test]
    fn the_page_chooses_and_starts_a_game() {
        let mut c = WasmChoice::new(7, "Ann", "none", "uk", "wizard").unwrap();
        let prompt = view(&c)["prompt"].as_str().unwrap().to_string();
        assert!(prompt.starts_with("Обрати за вас"), "{prompt}");
        assert_eq!(c.key("a"), "done");
        assert_eq!(view(&c), Value::Null);
        let session = c.into_session().unwrap();
        assert_eq!(session.get_locale(), "uk");
    }
}
