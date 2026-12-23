//! What the hero feels of the dungeon under her (M6b card D1), and the dead that a book raises,
//! and the fall of a drawbridge.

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

    /// C `destroy_drawbridge` (dbridge.c:913, 919, 934), seen: `raised` is the portcullis, `into`
    /// the moat or `hliquid("lava")`, `None` where nothing is beneath.
    pub fn drawbridge_falls(raised: bool, into: Option<&str>, locale: Locale) -> String {
        match (locale, into) {
            (Locale::En, None) => "The drawbridge disintegrates!".into(),
            (Locale::Uk, None) => "Підйомний міст розсипається!".into(),
            (Locale::En, Some(into)) if raised => {
                format!("The portcullis of the drawbridge falls into the {into}!")
            }
            (Locale::En, Some(into)) => format!("The drawbridge collapses into the {into}!"),
            (Locale::Uk, Some(into)) if raised => {
                format!("Решітка підйомного мосту падає вниз: {into}!")
            }
            (Locale::Uk, Some(into)) => format!("Підйомний міст валиться вниз: {into}!"),
        }
    }

    /// C `destroy_drawbridge` (dbridge.c:916, 922, 936), unseen; `you` is the opening of
    /// `You_hear`.
    pub fn drawbridge_heard(you: &str, splash: bool, locale: Locale) -> String {
        match (locale, splash) {
            (Locale::En, true) => format!("{you} a loud *SPLASH*!"),
            (Locale::En, false) => format!("{you} a loud *CRASH*!"),
            (Locale::Uk, true) => format!("{you} гучний *ПЛЮСК*!"),
            (Locale::Uk, false) => format!("{you} гучний *ГУРКІТ*!"),
        }
    }
}
