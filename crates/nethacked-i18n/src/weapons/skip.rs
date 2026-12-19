//! A thrown rock skipping over water (C `zap.c bhit`). The rock is in
//! flight, not carried, so `yname` and `yname2` give it "the" (`shk_your`).

use nethacked_types::Locale;

use crate::grammar::otense;
use crate::objnam::{is_plural, yname, yname2, ObjView, Whose};
use crate::{Messages, Sense};

impl Messages {
    /// C `bhit` (zap.c:3950, 3953): "The rock skips.", "The rock skips
    /// again."; blind, "You hear the rock skip." (`You_hear`, whose dream
    /// form `dreams` is C `Unaware`)
    pub fn rock_skips(
        o: &ObjView,
        whose: Whose,
        again: bool,
        blind: bool,
        dreams: bool,
        locale: Locale,
    ) -> String {
        let you = Messages::you_sense(Sense::Hear, dreams, false, locale);
        match (locale, blind) {
            (Locale::En, false) => {
                let again = if again { " again" } else { "" };
                let skip = otense(is_plural(o, whose), "skip");
                format!("{} {skip}{again}.", yname2(o, whose, locale))
            }
            (Locale::En, true) => format!("{you} {} skip.", yname(o, whose, locale)),
            (Locale::Uk, false) => {
                let again = if again { " знову" } else { "" };
                format!("{} підстрибує{again}.", yname2(o, whose, locale))
            }
            (Locale::Uk, true) => {
                format!("{you}, як {} підстрибує.", yname(o, whose, locale))
            }
        }
    }

    /// C `bhit` (zap.c:3966): "The rock passes over the eel."
    pub fn rock_passes_over(o: &ObjView, whose: Whose, mon: &str, locale: Locale) -> String {
        let name = yname2(o, whose, locale);
        match locale {
            Locale::En => {
                let pass = otense(is_plural(o, whose), "pass");
                format!("{name} {pass} over {mon}.")
            }
            Locale::Uk => format!("{name} пролітає над {mon}."),
        }
    }
}
