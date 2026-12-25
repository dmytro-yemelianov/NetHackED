//! The lines of zap.c `bhito`: what a zap does to the objects of a pile.

use nethacked_types::Locale;

use crate::Messages;
use crate::{capitalize_first, grammar::an};

impl Messages {
    /// C `bhito` of probing: "The chest is trapped!", "The chest is empty.";
    /// `it` is `Tobjnam(obj, "are")`, bare in Ukrainian.
    pub fn box_trapped(it: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{it} trapped!"),
            Locale::Uk => format!("{it}: тут пастка!"),
        }
    }

    pub fn box_empty(it: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{it} empty."),
            Locale::Uk => format!("{it}: усередині порожньо."),
        }
    }

    /// C `bhito` of probing: Schroedinger's box stays closed to it.
    pub fn cat_or_corpse(the_box: &str, cat: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You aren't sure whether {the_box} has {} or its corpse inside.",
                an(cat)
            ),
            Locale::Uk => {
                format!("Ви не певні, що всередині ({the_box}): кішка чи її труп.")
            }
        }
    }

    /// C `bhito` of striking: a statue she sees break.
    pub fn statue_shatters(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {what} shatters."),
            Locale::Uk => "Статуя розлітається на друзки.".into(),
        }
    }

    /// C `break_statue`; `feels` is the opening of C `You_feel`.
    pub fn guilty_of_statue(feels: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feels} guilty about damaging such a historic statue."),
            Locale::Uk => format!("{feels} провину за пошкодження такої історичної статуї."),
        }
    }

    /// C `bhito` of undead turning.
    pub fn is_resurrected(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} is resurrected!"),
            Locale::Uk => format!("{who} воскресає!"),
        }
    }

    pub fn corpse_is_gone(corpse: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{corpse} disappears."),
            Locale::Uk => format!("{corpse} зникає."),
        }
    }

    pub fn raised_appears(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} appears."),
            Locale::Uk => format!("{who} з'являється."),
        }
    }

    /// A Healer hears it; `corpse` is none when she hallucinates.
    pub fn hears_reviving(you_hear: &str, corpse: Option<&str>, locale: Locale) -> String {
        match (locale, corpse) {
            (Locale::En, Some(corpse)) => format!("{you_hear} {corpse} reviving."),
            (Locale::En, None) => format!("{you_hear} a defibrillator."),
            (Locale::Uk, Some(corpse)) => format!("{you_hear}, як оживає {corpse}."),
            (Locale::Uk, None) => format!("{you_hear} дефібрилятор."),
        }
    }
}
