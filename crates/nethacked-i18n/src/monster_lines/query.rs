//! The lines of the shop and town questions (card H0): C mon.c
//! `angry_guards`, the watch that turns on the hero.

use nethacked_types::Locale;

use crate::grammar::vtense;
use crate::Messages;

/// C's "guard%s" with `plur(n)`.
fn guards(n: u32) -> &'static str {
    if n == 1 {
        "guard"
    } else {
        "guards"
    }
}

impl Messages {
    /// C `angry_guards` (mon.c:5740): "The guard wakes up." or "The guards
    /// wake up."
    pub fn guards_wake_up(n: u32, locale: Locale) -> String {
        let buf = guards(n);
        match (locale, n) {
            (Locale::En, _) => format!("The {buf} {} up.", vtense(Some(buf), "wake")),
            (Locale::Uk, 1) => "Вартовий прокидається.".into(),
            (Locale::Uk, _) => "Вартові прокидаються.".into(),
        }
    }

    /// C `angry_guards` (mon.c:5745): "The guard gets angry!"
    pub fn guards_get_angry(n: u32, locale: Locale) -> String {
        let buf = guards(n);
        match (locale, n) {
            (Locale::En, _) => format!("The {buf} {} angry!", vtense(Some(buf), "get")),
            (Locale::Uk, 1) => "Вартовий розлютився!".into(),
            (Locale::Uk, _) => "Вартові розлютилися!".into(),
        }
    }

    /// C `angry_guards` (mon.c:5748): "An angry guard is approaching!" or
    /// "Angry guards are approaching!"
    pub fn angry_guards_approach(n: u32, locale: Locale) -> String {
        let buf = guards(n);
        match (locale, n) {
            (Locale::En, _) => {
                let angry = if n == 1 { "An angry" } else { "Angry" };
                format!("{angry} {buf} {} approaching!", vtense(Some(buf), "are"))
            }
            (Locale::Uk, 1) => "Наближається розлючений вартовий!".into(),
            (Locale::Uk, _) => "Наближаються розлючені вартові!".into(),
        }
    }

    /// C `angry_guards` (mon.c:5754): `opening` (C `You_hear`) "the shrill
    /// sound of a guard's whistle." or "of guards' whistles."
    pub fn guards_whistle(opening: &str, n: u32, locale: Locale) -> String {
        match (locale, n) {
            (Locale::En, 1) => format!("{opening} the shrill sound of a guard's whistle."),
            (Locale::En, _) => format!("{opening} the shrill sound of guards' whistles."),
            (Locale::Uk, 1) => format!("{opening} пронизливий свисток вартового."),
            (Locale::Uk, _) => format!("{opening} пронизливі свистки вартових."),
        }
    }
}
