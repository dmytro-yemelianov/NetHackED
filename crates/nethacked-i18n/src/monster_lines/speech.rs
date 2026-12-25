//! What a gremlin does in the light (C monmove.c `monflee`), and what a
//! prisoner says who is set free (quest.c `prisoner_speaks`).

use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

impl Messages {
    /// C `monflee` (monmove.c:497): a gremlin and the light it flees. `what`
    /// is where the light comes from, `None` for a hero who is unconscious.
    pub fn gremlin_flees_light(mon: &MonsterView, what: Option<&str>, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, what) {
            (Locale::En, None) => format!("{who} is frightened."),
            (Locale::En, Some(what)) => {
                format!("{who} flees from the painful light of {what}.")
            }
            (Locale::Uk, None) => format!("{who} лякається."),
            (Locale::Uk, Some(what)) => format!("{who} тікає від болючого світла: {what}."),
        }
    }

    /// C `monflee` (monmove.c:514): what the gremlin says.
    pub fn bright_light(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Bright light!\"",
            Locale::Uk => "\"Яскраве світло!\"",
        }
    }

    /// C `prisoner_speaks` (quest.c:457).
    pub fn prisoner_speaks(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} speaks:"),
            Locale::Uk => format!("{who} каже:"),
        }
    }

    /// C `prisoner_speaks` (quest.c:459).
    pub fn prisoner_is_free(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"I'm finally free!\"",
            Locale::Uk => "\"Нарешті я на волі!\"",
        }
    }
}
