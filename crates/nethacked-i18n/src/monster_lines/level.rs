//! The words a new level is made with (card L3).

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `stock_room` (shknam.c:761): the notice in the dust before a locked shop.
    pub fn closed_for_inventory(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Closed for inventory",
            Locale::Uk => "Зачинено на переоблік",
        }
    }
}
