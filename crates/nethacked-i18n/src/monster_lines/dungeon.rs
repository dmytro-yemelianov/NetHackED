//! What the hero feels of the dungeon under her (M6b card D1).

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
}
