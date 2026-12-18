//! The line of a monster's death (C `mon.c`).

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

impl Messages {
    /// C `xkilled` (mon.c:3506): "You kill the jackal!", "You destroy it!";
    /// `who` is [`crate::monnam::victim_nam`].
    pub fn you_kill(destroy: bool, who: &str, locale: Locale) -> String {
        match (locale, destroy) {
            (Locale::En, false) => format!("You kill {who}!"),
            (Locale::En, true) => format!("You destroy {who}!"),
            (Locale::Uk, false) => format!("Ви вбиваєте: {who}!"),
            (Locale::Uk, true) => format!("Ви знищуєте: {who}!"),
        }
    }

    /// C `monkilled` (mon.c:3386) without its "by the": "The newt is
    /// killed!", "The straw golem is destroyed!"
    pub fn is_killed(destroy: bool, who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match (locale, destroy) {
            (Locale::En, false) => format!("{who} is killed!"),
            (Locale::En, true) => format!("{who} is destroyed!"),
            (Locale::Uk, false) => format!("{who} гине!"),
            (Locale::Uk, true) => format!("{who} розсипається!"),
        }
    }

    /// C `mondead` (mon.c:3101): her pet died out of her sight.
    pub fn sad_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have a sad feeling for a moment, then it passes.",
            Locale::Uk => "На мить вам стає сумно, та це минає.",
        }
    }
}
