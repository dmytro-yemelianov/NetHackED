//! What the hero's form does on her way and to those who meet her (M7c Y2;
//! C hack.c `test_move`, pickup.c `pickup`, monmove.c `monflee`).

use nethacked_types::Locale;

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
}
