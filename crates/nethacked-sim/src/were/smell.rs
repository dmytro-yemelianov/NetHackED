//! What the hero smells of a monster she cannot see (C mon.c `usmellmon`,
//! mondata.c `olfaction`).

use nethacked_data::mondata::{is_golem, is_orc};
use nethacked_data::monster_def::MonsterDef;
use nethacked_data::symbols::MONSTER_CLASS_SYMS;
use nethacked_data::{MonsterSpeciesId as M, RaceId};
use nethacked_i18n::Messages;
use nethacked_types::Locale;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::world::{say, SimulationWorld};

/// The symbol of C's monster class `S_<name>` (`def_monsyms`).
pub(crate) fn class_is(def: &MonsterDef, name: &str) -> bool {
    MONSTER_CLASS_SYMS
        .iter()
        .any(|s| s.class == name && s.symbol == def.glyph)
}

/// C `olfaction(mdat)`: false for a form with no sense of smell: a golem,
/// a sphere, a jelly, a pudding, a blob, a vortex, an elemental, a fungus
/// or a light.
// C: mondata.c olfaction
pub(crate) fn olfaction(def: &MonsterDef) -> bool {
    let none = [
        "eye",
        "jelly",
        "pudding",
        "blob",
        "vortex",
        "elemental",
        "fungus",
        "light",
    ];
    !(is_golem(def) || none.iter().any(|c| class_is(def, c)))
}

impl SimulationWorld {
    /// C `usmellmon(mdat)`: the hero smells a monster of species `mdat` she
    /// cannot see: true when she was told something.
    // C: mon.c usmellmon
    pub fn usmellmon(&mut self, mdat: Option<Mndx>, events: &mut Vec<GameEvent>) -> bool {
        let Some(mdat) = mdat else {
            return false;
        };
        if !self.youmonst_data().is_some_and(olfaction) {
            return false;
        }
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = &rules.monsters[mdat];
        let l = self.locale;
        let line = match def.id {
            Some(M::ROTHE | M::MINOTAUR) => Some(Messages::bovine_smell(l)),
            Some(M::CAVE_DWELLER | M::BARBARIAN | M::NEANDERTHAL) => Some(Messages::body_odor(l)),
            Some(
                M::HORNED_DEVIL | M::BALROG | M::ASMODEUS | M::DISPATER | M::YEENOGHU | M::ORCUS,
            ) => None,
            Some(
                M::HUMAN_WEREJACKAL
                | M::HUMAN_WERERAT
                | M::HUMAN_WEREWOLF
                | M::WEREJACKAL
                | M::WERERAT
                | M::WEREWOLF
                | M::OWLBEAR,
            ) => Some(Messages::animal_den_odor(l)),
            Some(M::STEAM_VORTEX) => Some(Messages::steam_smell(l)),
            Some(M::GREEN_SLIME) => Some(Messages::something_stinks(l)),
            Some(M::VIOLET_FUNGUS | M::SHRIEKER) => Some(Messages::mushroom_smell(l)),
            // here so that they are not smelled by their class below
            Some(M::WHITE_UNICORN | M::GRAY_UNICORN | M::BLACK_UNICORN | M::JELLYFISH) => None,
            _ => self.class_smell(def, l),
        };
        if let Some(line) = line {
            say(events, line);
        }
        line.is_some()
    }

    /// `usmellmon`'s smell of a species it does not name, by its class.
    // C: mon.c usmellmon
    fn class_smell(&self, def: &MonsterDef, l: Locale) -> Option<&'static str> {
        let class = MONSTER_CLASS_SYMS.iter().find(|s| s.symbol == def.glyph)?;
        Some(match class.class {
            "dog" => Messages::dog_smell(l),
            "dragon" => Messages::dragon_smell(l),
            "fungus" => Messages::something_moldy(l),
            "unicorn" => Messages::stable_odor(def.id == Some(M::PONY), l),
            "zombie" => Messages::rotting_flesh_smell(l),
            "eel" => Messages::fish_smell(l),
            "orc" => {
                // C maybe_polyd(is_orc(youmonst.data), Race_if(PM_ORC))
                let orc = match self.hero.polymorph.is_some() {
                    true => self.youmonst_data().is_some_and(is_orc),
                    false => self.hero_race == RaceId::Orc,
                };
                match orc {
                    true => Messages::attractive_smell(l),
                    false => Messages::foul_stench(l),
                }
            }
            _ => return None,
        })
    }
}
