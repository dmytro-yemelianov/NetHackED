//! The line of a monster's death (C `mon.c`).

use nethacked_types::Locale;

use crate::{capitalize_first, tn, Messages};

/// C `x_monnam` of a pet the hero kills (mon.c:3510): "the poor little dog".
pub fn poor_pet(name: &str, locale: Locale) -> String {
    let n = tn(name, locale);
    match locale {
        Locale::En => format!("the poor {n}"),
        Locale::Uk => format!("бідолаха {n}"),
    }
}

impl Messages {
    /// C `xkilled` (mon.c:3506): "You kill the jackal!", "You destroy it!"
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
