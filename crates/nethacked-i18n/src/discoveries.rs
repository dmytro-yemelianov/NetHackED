//! The texts of identification (C `invent.c` `identify_pack`) and the
//! discoveries lists (C `o_init.c` `dodiscovered`, `doclassdisco`; D1): the
//! `ident` lane's.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `identify_pack` (invent.c:2719): nothing is left to identify.
    /// `learning_id` is C's: the hero just read an unknown scroll of identify.
    pub fn already_identified(learning_id: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You have already identified {} of your possessions.",
                if learning_id { "the rest" } else { "all" }
            ),
            Locale::Uk => format!(
                "Ви вже розпізнали {}.",
                if learning_id {
                    "решту своїх речей"
                } else {
                    "усі свої речі"
                }
            ),
        }
    }
}
