//! What the hero feels of the dungeon under her (M6b card D1), and the dead that a book raises.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `earth_sense` (dungeon.c:1562); `feet` is `makeplural(body_part(FOOT))`.
    pub fn sense_something_below(feet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You sense something below your {feet}."),
            // only a dwarf in her own shape has the sense
            Locale::Uk => "Ви відчуваєте щось під ногами.".into(),
        }
    }

    /// C `deadbook` (spell.c:299); its `something`.
    pub fn something_is_amiss(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have a feeling that something is amiss...",
            Locale::Uk => "Ви відчуваєте, що щось не так...",
        }
    }

    /// C `deadbook` (spell.c:309).
    pub fn you_raised_the_dead(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You raised the dead!",
            Locale::Uk => "Ви підняли мертвих!",
        }
    }
}
