//! The texts of what the hero throws up and gets on her face (C
//! `dothrow.c` `toss_up`), and of the shopkeeper who snatches a pick.

use nethacked_types::Locale;

use crate::grammar::{an, the, vtense};
use crate::monnam::{monnam_cap, MonsterView};
use crate::objnam::{xname, ObjView};
use crate::Messages;

/// A line of `toss_up` about the hero's head.
#[derive(Debug, Clone, Copy)]
pub enum TossUpHead<'a> {
    DoesntHurt,
    HardHelmet,
    NoProtect(&'a str),
    /// The helmet that a stone hits, on a head it would pass through.
    Unfortunately(&'a str),
    SilverSears,
    /// `hit(thesimpleoname(obj), &youmonst, " but doesn't hurt.")`: "The flint".
    HitsHarmlessly(&'a str),
}

impl Messages {
    /// C `toss_up` (dothrow.c:1338, 1387, 1396, 1416).
    pub fn toss_up_head(line: TossUpHead<'_>, locale: Locale) -> String {
        match (locale, line) {
            (Locale::En, TossUpHead::DoesntHurt) => "It doesn't hurt.".into(),
            (Locale::En, TossUpHead::HardHelmet) => {
                "Fortunately, you are wearing a hard helmet.".into()
            }
            (Locale::En, TossUpHead::NoProtect(helm)) => {
                format!("Your {helm} does not protect you.")
            }
            (Locale::En, TossUpHead::Unfortunately(helm)) => {
                format!("Unfortunately, you are wearing {}.", an(helm))
            }
            (Locale::En, TossUpHead::SilverSears) => "The silver sears you!".into(),
            (Locale::En, TossUpHead::HitsHarmlessly(what)) => {
                format!("{what} {} you but doesn't hurt.", vtense(Some(what), "hit"))
            }
            (Locale::Uk, TossUpHead::DoesntHurt) => "Не боляче.".into(),
            (Locale::Uk, TossUpHead::HardHelmet) => "На щастя, на вас твердий шолом.".into(),
            (Locale::Uk, TossUpHead::NoProtect(helm)) => format!("{helm} вас не захищає."),
            (Locale::Uk, TossUpHead::Unfortunately(_)) => "На жаль, на вас шолом.".into(),
            (Locale::Uk, TossUpHead::SilverSears) => "Срібло обпікає вас!".into(),
            (Locale::Uk, TossUpHead::HitsHarmlessly(what)) => {
                format!("{what} влучає у вас, але не боляче.")
            }
        }
    }

    /// C `throwit` (dothrow.c:1811): "Asidonhopo snatches up the pick-axe."
    pub fn snatches_up(mon: &MonsterView, o: &ObjView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} snatches up {}.",
                monnam_cap(mon, locale),
                the(&xname(o, locale))
            ),
            Locale::Uk => format!("{} хапає {}.", monnam_cap(mon, locale), xname(o, locale)),
        }
    }

    /// C `toss_up` (dothrow.c:1319): "You've got it all over your face!"
    pub fn toss_up_face(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You've got it all over your face!",
            Locale::Uk => "Воно у вас по всьому обличчю!",
        }
    }

    /// C `toss_up` (dothrow.c:1322): "It blinds you!"
    pub fn toss_up_blinds(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It blinds you!",
            Locale::Uk => "Воно вас засліплює!",
        }
    }
}
