//! Texts of stacks: merging them (C invent.c `merged`).

use crate::{Locale, Messages};

impl Messages {
    /// C `merged` (invent.c:941): two stacks that differed only in what was
    /// known of them.
    pub fn learn_by_comparing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You learn more about your items by comparing them.",
            Locale::Uk => "Порівнявши свої речі, ви дізнаєтеся про них більше.",
        }
    }
}
