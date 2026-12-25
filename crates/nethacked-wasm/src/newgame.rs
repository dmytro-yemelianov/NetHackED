//! The character of a new game, from the fields the page sends.

use nethacked_data::choice::Pick;
use nethacked_data::choice_ok::stats_of;
use nethacked_data::ruleset::Ruleset;
use nethacked_data::RaceId;
use nethacked_i18n::Messages;
use nethacked_sim::CharacterChoice;
use nethacked_types::Locale;
use wasm_bindgen::prelude::*;

use crate::WasmGameSession;

/// A new game's character: `pet` is `dog`, `cat`, `horse`, `none` or
/// `random`; empty is C's default. The one parser is the agent's.
// C: options.c optfn_pettype
pub(crate) fn new_game_choice(
    seed: u64,
    role: &str,
    race: &str,
    name: &str,
    pet: &str,
) -> Result<CharacterChoice, JsValue> {
    let field = |key: &str| match key {
        "role" => Some(role),
        "race" => Some(race),

        "pettype" => Some(pet).filter(|p| !p.is_empty()),
        _ => None,
    };
    let name = Some(name).filter(|n| !n.is_empty());
    nethacked_agent::choose_new_game(seed, name, field).map_err(|e| JsValue::from_str(&e))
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

#[wasm_bindgen]
impl WasmGameSession {
    /// The roles and races in JSON: each role with the races C allows it, and the
    /// Ukrainian names.
    #[wasm_bindgen]
    pub fn get_roles_json() -> String {
        let rs = Ruleset::vanilla();
        let race = |id: RaceId| {
            serde_json::json!({
                "id": format!("{id:?}"),
                "name": rs.races.iter().find(|r| r.id == id).map(|r| &r.name),
                "name_uk": Messages::race_row(id, Locale::Uk),
            })
        };
        let data = serde_json::json!({
            "roles": rs.roles.iter().map(|r| serde_json::json!({
                "id": format!("{:?}", r.id),
                "name": r.name,
                // C's spelling, for a button: "Archeologist"
                "title": stats_of(r.id).name,
                "name_uk": Messages::role_name(r.id, Pick::None, Locale::Uk),
                "races": r.id.allowed().races.iter().map(|&id| race(id)).collect::<Vec<_>>(),
                "base_hp": r.base_hp,
                "ac": r.ac,
                "speed": r.speed,
                "default_alignment": format!("{:?}", r.default_alignment),
            })).collect::<Vec<_>>(),
            "races": rs.races.iter().map(|r| race(r.id)).collect::<Vec<_>>()
        });
        serde_json::to_string(&data).unwrap_or_default()
    }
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

    /// `random` draws on the stream the world goes on with, on a pack's ruleset too: the game
    /// is the chooser's with all four random.
    #[test]
    fn random_is_the_choosers_game() {
        use nethacked_data::choice::{CharacterPicks, Pick};
        use nethacked_data::ruleset::{Ruleset, RulesetRef};
        let p = crate::packs::WasmPack::vanilla();
        let picks = CharacterPicks {
            initrole: Pick::Random,
            initrace: Pick::Random,
            initgend: Pick::Random,
            initalign: Pick::Random,
            ..Default::default()
        };
        let pet = nethacked_data::PetType::Any;
        let locale = nethacked_types::Locale::En;
        let chooser = nethacked_agent::Chooser::new(7, "T", pet, picks, locale);
        let keys = chooser.into_session(Ruleset::vanilla(), RulesetRef::vanilla());
        let keys = serde_json::to_value(keys.unwrap().unwrap().world()).unwrap();
        let api = WasmGameSession::new_with_character(7, "random", "random", "T").unwrap();
        assert!(serde_json::to_value(api.session.world()).unwrap() == keys);
        let packed = WasmGameSession::new_with_pack(7, "random", "random", "T", &p).unwrap();
        let (api, packed) = (api.get_observation_json(), packed.get_observation_json());
        assert_eq!(api, packed);
    }
}
