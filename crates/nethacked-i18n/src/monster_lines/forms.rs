//! What the hero's form does on her way and to those who meet her (M7c Y2;
//! C hack.c `test_move`, pickup.c `pickup`, monmove.c `monflee`).

use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

impl Messages {
    /// C `test_move`: an amorphous hero at a closed door; `fits` when what
    /// she carries goes under it too.
    // C: hack.c test_move
    pub fn ooze_under_door(fits: bool, locale: Locale) -> &'static str {
        match (locale, fits) {
            (Locale::En, true) => "You ooze under the door.",
            (Locale::En, false) => {
                "You try to ooze under the door, but can't squeeze your possessions through."
            }
            (Locale::Uk, true) => "Ви просочуєтеся під дверима.",
            (Locale::Uk, false) => {
                "Ви намагаєтеся просочитися під дверима, але ваші речі не пролазять."
            }
        }
    }

    /// C `pickup(1)` of a form that cannot pick up (`notake`).
    // C: pickup.c pickup
    pub fn incapable_of_picking_up(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are physically incapable of picking anything up.",
            Locale::Uk => "Ви фізично не здатні нічого підняти.",
        }
    }

    /// C `monflee` of a gremlin before the light of `source`; `None` is an
    /// unconscious hero, who is told all the same.
    // C: monmove.c monflee
    pub fn mon_flees_light(mon: &MonsterView, source: Option<&str>, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, source) {
            (Locale::En, None) => format!("{who} is frightened."),
            (Locale::En, Some(it)) => format!("{who} flees from the painful light of {it}."),
            (Locale::Uk, None) => format!("{who} лякається."),
            (Locale::Uk, Some(it)) => format!("{who} тікає від болісного світла: {it}."),
        }
    }

    /// C `monflee`: `verbalize("Bright light!")`.
    // C: monmove.c monflee
    pub fn bright_light(locale: Locale) -> String {
        match locale {
            Locale::En => Self::verbalize("Bright light!", locale),
            Locale::Uk => Self::verbalize("Яскраве світло!", locale),
        }
    }
}
