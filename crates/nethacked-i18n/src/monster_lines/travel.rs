//! Monsters that go elsewhere, wake and hide (C dog.c `keepdogs`, teleport.c
//! `rloc_to_core`, mon.c `wakeup`, `setmangry`, `hideunder`).

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

impl Messages {
    /// dog.c:834: "Fido is still eating." A pet that stays behind when the
    /// hero leaves the level; `eating`, else it is trapped.
    // C: dog.c keepdogs
    pub fn still_busy(mon: &str, eating: bool, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match (locale, eating) {
            (Locale::En, true) => format!("{mon} is still eating."),
            (Locale::En, false) => format!("{mon} is still trapped."),
            (Locale::Uk, true) => format!("{mon} досі їсть."),
            (Locale::Uk, false) => format!("{mon} досі в пастці."),
        }
    }

    /// dog.c:839: a follower that carries the Amulet stays behind.
    // C: dog.c keepdogs
    pub fn seems_disoriented(mon: &str, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match locale {
            Locale::En => format!("{mon} seems very disoriented for a moment."),
            Locale::Uk => format!("{mon} на мить здається зовсім розгубленим."),
        }
    }

    /// teleport.c:1711: an engulfer teleports with the hero inside.
    // C: teleport.c rloc_to_core
    pub fn teleport_together(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You and {mon} teleport together."),
            Locale::Uk => format!("Ви й {mon} телепортуєтеся разом."),
        }
    }
}
