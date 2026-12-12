//! Texts of the inventory list and of `#adjust` (C `invent.c`).

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// The title of the list that `?` shows at `#adjust`'s second prompt
    /// (invent.c:3508).
    pub fn inventory_letters_used(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Inventory letters used:",
            Locale::Uk => "Зайняті літери інвентаря:",
        }
    }
}
