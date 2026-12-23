//! Floor Engravings and Elbereth Wards.
//!
//! Modeled in Lean 4 (`NetMechanics.Engraving`).
//! Models medium durability, smudge degradation, and monster ward repulsion.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EngravingMedium {
    Burned,
    Carved(u32),
    Marked(u32),
    Dust(u32),
    /// C `HEADSTONE` (engrave.h): a grave's text; nothing wipes it.
    Headstone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Engraving {
    pub text: String,
    pub medium: EngravingMedium,
    /// C `guardobjects`: an Elbereth that scares while an object lies on it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guardobjects: bool,
    /// C `nowipeout`: the engraving does not degrade.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nowipeout: bool,
}

impl Engraving {
    pub fn new(text: impl Into<String>, medium: EngravingMedium) -> Self {
        Self {
            text: text.into(),
            medium,
            guardobjects: false,
            nowipeout: false,
        }
    }

    /// Degrades engraving through trampling/smudging.
    // C: engrave.c wipe_engr_at
    pub fn smudge(&self) -> Option<Self> {
        if self.nowipeout {
            return Some(self.clone());
        }
        match self.medium {
            EngravingMedium::Burned | EngravingMedium::Headstone => Some(self.clone()),
            EngravingMedium::Carved(d) => {
                if d == 0 {
                    None
                } else {
                    Some(Self {
                        medium: EngravingMedium::Carved(d - 1),
                        ..self.clone()
                    })
                }
            }
            EngravingMedium::Marked(d) => {
                if d == 0 {
                    None
                } else {
                    Some(Self {
                        medium: EngravingMedium::Marked(d - 1),
                        ..self.clone()
                    })
                }
            }
            EngravingMedium::Dust(d) => {
                if d == 0 {
                    None
                } else {
                    Some(Self {
                        medium: EngravingMedium::Dust(d - 1),
                        ..self.clone()
                    })
                }
            }
        }
    }
}

/// The monster-specific exemptions of NetHack 5.0 C `onscary(x, y, mtmp)`
/// (`src/monmove.c:240-302`) for a written Elbereth:
/// - `mlet == S_HUMAN` (class `@`, :260; covers shopkeepers, temple priests and
///   watchmen, so the priest-in-own-temple rule :266-267 adds nothing here);
/// - minotaurs (:301);
/// - shopkeepers anywhere and vault guards (`isshk || isgd`, :299);
/// - the Riders (:251-252).
///
/// Uniques (`unique_corpstat`, :260) are the `monster_unique` argument of
/// [`is_elbereth_ward_active`]; peaceful and blind monsters are its own arguments.
#[inline]
pub fn onscary_exempt(
    is_s_human: bool,
    is_minotaur: bool,
    is_shopkeeper_or_guard: bool,
    is_rider: bool,
) -> bool {
    is_s_human || is_minotaur || is_shopkeeper_or_guard || is_rider
}

/// Whether a written Elbereth under the hero scares a monster (NetHack 5.0 C
/// `onscary`, `monmove.c:240-302`):
/// - the engraving text is "Elbereth" (:295);
/// - the monster can see (`!mtmp->mcansee`, :299);
/// - it is not unique (`unique_corpstat`, :260; also covers the Wizard, `iswiz` :251);
/// - it is not peaceful (:300);
/// - it is not otherwise exempt ([`onscary_exempt`]).
///
/// The Gehennom / endgame suppression (`Inhell || In_endgame`, :302) and the
/// Angel / lawful-minion immunity (:251) are not modelled.
pub fn is_elbereth_ward_active(
    engraving: Option<&Engraving>,
    monster_blind: bool,
    monster_unique: bool,
    monster_peaceful: bool,
    monster_exempt: bool,
) -> bool {
    match engraving {
        None => false,
        Some(e) => {
            if monster_blind || monster_unique || monster_peaceful || monster_exempt {
                false
            } else {
                e.text == "Elbereth"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_burned_engraving_is_permanent() {
        let e = Engraving::new("Elbereth", EngravingMedium::Burned);
        let smudged = e.smudge();
        assert_eq!(smudged, Some(e));
    }

    #[test]
    fn test_dust_engraving_depletes() {
        let e = Engraving::new("Elbereth", EngravingMedium::Dust(1));
        let step1 = e.smudge().expect("Should have 0 durability left");
        assert_eq!(step1.medium, EngravingMedium::Dust(0));
        let step2 = step1.smudge();
        assert_eq!(step2, None, "0-durability dust must be completely erased");
    }

    #[test]
    fn test_onscary_exemptions() {
        // S_HUMAN class (@)
        assert!(onscary_exempt(true, false, false, false));
        // Minotaur
        assert!(onscary_exempt(false, true, false, false));
        // Shopkeeper/vault guard
        assert!(onscary_exempt(false, false, true, false));
        // Rider
        assert!(onscary_exempt(false, false, false, true));
        // Normal monster (e.g. goblin, dragon)
        assert!(!onscary_exempt(false, false, false, false));
    }

    #[test]
    fn test_elbereth_ward_conditions() {
        let elbereth = Engraving::new("Elbereth", EngravingMedium::Burned);
        let random_txt = Engraving::new("Hello World", EngravingMedium::Burned);

        // Active vs normal monster
        assert!(is_elbereth_ward_active(
            Some(&elbereth),
            false,
            false,
            false,
            false
        ));

        // Inactive if monster is blind
        assert!(!is_elbereth_ward_active(
            Some(&elbereth),
            true,
            false,
            false,
            false
        ));

        // Inactive if monster is unique (unique_corpstat, e.g. Rodney, quest nemeses)
        assert!(!is_elbereth_ward_active(
            Some(&elbereth),
            false,
            true,
            false,
            false
        ));

        // Inactive if monster is peaceful
        assert!(!is_elbereth_ward_active(
            Some(&elbereth),
            false,
            false,
            true,
            false
        ));

        // Inactive if monster is exempt (S_HUMAN, minotaur, shopkeeper/guard, rider)
        assert!(!is_elbereth_ward_active(
            Some(&elbereth),
            false,
            false,
            false,
            true
        ));

        // Inactive if non-Elbereth
        assert!(!is_elbereth_ward_active(
            Some(&random_txt),
            false,
            false,
            false,
            false
        ));

        // Inactive if none
        assert!(!is_elbereth_ward_active(None, false, false, false, false));
    }
}
