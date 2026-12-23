//! What the hero is told when she comes to a level (M6b card C3).

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `goto_level` (do.c:1863).
    pub fn arrive_at_valley(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You arrive at the Valley of the Dead...",
            Locale::Uk => "Ви прибуваєте до Долини Мертвих...",
        }
    }

    /// C `goto_level` (do.c:1864).
    pub fn odor_of_burnt_flesh(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The odor of burnt flesh and decay pervades the air.",
            Locale::Uk => "Повітря просякнуте смородом горілої плоті й тліну.",
        }
    }

    /// C `goto_level` (do.c:1869); `hear` is the opening of C's `You_hear`.
    pub fn hear_groans_and_moans(hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hear} groans and moans everywhere."),
            Locale::Uk => format!("{hear} стогони й зойки звідусіль."),
        }
    }

    /// C `goto_level` (do.c:1896).
    pub fn penetrated_high_security(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have penetrated a high security area!",
            Locale::Uk => "Ви проникли в зону суворої охорони!",
        }
    }

    /// C `goto_level` (do.c:1913).
    pub fn older_primitive_world(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You enter what seems to be an older, more primitive world.",
            Locale::Uk => "Ви входите в світ, що здається давнішим і примітивнішим.",
        }
    }
}
