//! The lines of a spider web: who comes into it, tears it or cuts it.

use nethacked_types::Locale;

use super::{a_your, your_uk};
use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

/// How the hero comes into a web (trap.c `trapeffect_web`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebWay<'a> {
    /// "are caught by".
    Caught,
    /// "lead %s into".
    LeadSteed(&'a str),
    /// C's `u_locomotion("stumble")`.
    Moves(&'a str),
}

impl Messages {
    /// C `mu_maybe_destroy_web` (trap.c:989): `who`, or the hero, `burn`s or
    /// dissolves the web.
    pub fn web_is_destroyed(
        who: Option<&MonsterView>,
        burn: bool,
        yours: bool,
        locale: Locale,
    ) -> String {
        let (a, uk) = (a_your(yours), your_uk(yours));
        match (locale, who) {
            (Locale::En, None) => {
                let verb = if burn { "burn" } else { "dissolve" };
                format!("You {verb} {a} spider web!")
            }
            (Locale::En, Some(who)) => {
                let verb = if burn { "burns" } else { "dissolves" };
                format!("{} {verb} {a} spider web!", monnam_cap(who, locale))
            }
            (Locale::Uk, None) => {
                let verb = if burn {
                    "спалюєте"
                } else {
                    "розчиняєте"
                };
                format!("Ви {verb} {uk}павутину!")
            }
            (Locale::Uk, Some(who)) => {
                let verb = if burn {
                    "спалює"
                } else {
                    "розчиняє"
                };
                format!("{} {verb} {uk}павутину!", monnam_cap(who, locale))
            }
        }
    }

    /// C `mu_maybe_destroy_web` (trap.c:1005).
    pub fn flows_through_web(who: Option<&MonsterView>, yours: bool, locale: Locale) -> String {
        let (a, uk) = (a_your(yours), your_uk(yours));
        match (locale, who) {
            (Locale::En, None) => format!("You flow through {a} spider web."),
            (Locale::En, Some(who)) => {
                format!("{} flows through {a} spider web.", monnam_cap(who, locale))
            }
            (Locale::Uk, None) => format!("Ви протікаєте крізь {uk}павутину."),
            (Locale::Uk, Some(who)) => {
                format!("{} протікає крізь {uk}павутину.", monnam_cap(who, locale))
            }
        }
    }

    /// C `trapeffect_web` (trap.c:2142): a hero who spins webs herself.
    pub fn webmaker_on_web(yours: bool, locale: Locale) -> &'static str {
        match (locale, yours) {
            (Locale::En, true) => "You take a walk on your web.",
            (Locale::En, false) => "There is a spider web here.",
            (Locale::Uk, true) => "Ви прогулюєтеся своєю павутиною.",
            (Locale::Uk, false) => "Тут є павутина.",
        }
    }

    /// C `trapeffect_web` (trap.c:2159).
    pub fn into_the_web(how: WebWay<'_>, yours: bool, locale: Locale) -> String {
        let (a, uk) = (a_your(yours), your_uk(yours));
        match (locale, how) {
            (Locale::En, WebWay::Caught) => format!("You are caught by {a} spider web!"),
            (Locale::En, WebWay::LeadSteed(steed)) => {
                format!("You lead {steed} into {a} spider web!")
            }
            (Locale::En, WebWay::Moves(verb)) => format!("You {verb} into {a} spider web!"),
            (Locale::Uk, WebWay::Caught) => format!("Ви втрапляєте в {uk}павутину!"),
            (Locale::Uk, WebWay::LeadSteed(steed)) => {
                format!("Ви разом із вашим скакуном ({steed}) потрапляєте в {uk}павутину!")
            }
            (Locale::Uk, WebWay::Moves(_)) => format!("Ви потрапляєте в {uk}павутину!"),
        }
    }

    /// C `trapeffect_web` (trap.c:2222).
    pub fn you_tear_the_web(yours: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You tear through {} web!", a_your(yours)),
            Locale::Uk => format!("Ви розриваєте {}павутину!", your_uk(yours)),
        }
    }

    /// C `trapeffect_web` (trap.c:2247): `You_hear`'s opening `you_hear`.
    pub fn roaring_of_a_confused_bear(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} the roaring of a confused bear!"),
            Locale::Uk => format!("{you_hear} рев спантеличеного ведмедя!"),
        }
    }

    /// C `trapeffect_web` (trap.c:2261).
    pub fn mon_caught_in_web(who: &MonsterView, yours: bool, locale: Locale) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!("{who} is caught in {} spider web.", a_your(yours)),
            Locale::Uk => format!("{who} потрапляє в {}павутину.", your_uk(yours)),
        }
    }

    /// C `trapeffect_web` (trap.c:2288).
    pub fn mon_tears_the_web(who: &MonsterView, yours: bool, locale: Locale) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!("{who} tears through {} spider web!", a_your(yours)),
            Locale::Uk => format!("{who} розриває {}павутину!", your_uk(yours)),
        }
    }

    /// C `domove_fight_web` (hack.c:2039): `weapon` is Sting, which `cuts`, or
    /// Fire Brand.
    pub fn artifact_through_web(weapon: &str, cuts: bool, locale: Locale) -> String {
        match (locale, cuts) {
            (Locale::En, true) => format!("{weapon} cuts through the web!"),
            (Locale::En, false) => format!("{weapon} burns through the web!"),
            (Locale::Uk, true) => format!("{weapon} розтинає павутину!"),
            (Locale::Uk, false) => format!("{weapon} пропалює павутину!"),
        }
    }

    /// C `domove_fight_web` (hack.c:2073): `what` she wields has no blade, nor
    /// the second weapon.
    pub fn cant_cut_a_web(what: &str, second: Option<&str>, locale: Locale) -> String {
        match (locale, second) {
            (Locale::En, None) => format!("You can't cut a web with {what}!"),
            (Locale::En, Some(second)) => format!("You can't cut a web with {what} or {second}!"),
            (Locale::Uk, None) => format!("Цим ({what}) павутину не розрізати!"),
            (Locale::Uk, Some(second)) => {
                format!("Цим ({what}, {second}) павутину не розрізати!")
            }
        }
    }

    /// C `domove_fight_web` (hack.c:2083).
    pub fn web_ineffectually(armed: bool, locale: Locale) -> &'static str {
        match (locale, armed) {
            (Locale::En, true) => "You hack ineffectually at some of the strands.",
            (Locale::En, false) => "You thrash ineffectually at some of the strands.",
            (Locale::Uk, true) => "Ви марно рубаєте кілька ниток.",
            (Locale::Uk, false) => "Ви марно лупцюєте кілька ниток.",
        }
    }

    /// C `domove_fight_web` (hack.c:2089).
    pub fn you_cut_through_web(armed: bool, locale: Locale) -> &'static str {
        match (locale, armed) {
            (Locale::En, true) => "You cut through the web.",
            (Locale::En, false) => "You punch through the web.",
            (Locale::Uk, true) => "Ви прорізаєте павутину.",
            (Locale::Uk, false) => "Ви пробиваєте павутину.",
        }
    }
}
