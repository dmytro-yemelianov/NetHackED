//! A thrown rock skipping over water (C `zap.c bhit`). The rock is in
//! flight, not carried, so C's `yname`/`Yname2` read "the" (`shk_your`).

use nethacked_types::Locale;

use super::objnam::otense;
use crate::objnam::{xname, ObjView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// C `bhit` (zap.c:3950, 3953): "The rock skips.", "The rock skips
    /// again."; blind, "You hear the rock skip."
    pub fn rock_skips(o: &ObjView, again: bool, blind: bool, locale: Locale) -> String {
        let name = xname(o, locale);
        match (locale, blind) {
            (Locale::En, false) => {
                let again = if again { " again" } else { "" };
                format!("The {name} {}{again}.", otense(o.quan, "skip"))
            }
            (Locale::En, true) => format!("You hear the {name} skip."),
            (Locale::Uk, false) => {
                let again = if again { " знову" } else { "" };
                format!("{} підстрибує{again}.", capitalize_first(&name))
            }
            (Locale::Uk, true) => format!("Ви чуєте, як {name} підстрибує."),
        }
    }

    /// C `bhit` (zap.c:3966): "The rock passes over the eel."
    pub fn rock_passes_over(o: &ObjView, mon: &str, locale: Locale) -> String {
        let name = xname(o, locale);
        match locale {
            Locale::En => format!("The {name} {} over {mon}.", otense(o.quan, "pass")),
            Locale::Uk => format!("{} пролітає над {mon}.", capitalize_first(&name)),
        }
    }
}
