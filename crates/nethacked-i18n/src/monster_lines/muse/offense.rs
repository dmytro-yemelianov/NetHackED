//! The lines of the items monsters attack the hero with (card U2): C muse.c
//! `use_offensive`.

use nethacked_types::Locale;

use crate::grammar::an;
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::Messages;

/// C's `ceiling()` text in Ukrainian, nominative and capitalised.
pub(in crate::monster_lines) fn ceiling_uk(what: &str) -> &'static str {
    match what {
        "vault's ceiling" => "Стеля сховища",
        "temple's ceiling" => "Стеля храму",
        "shop's ceiling" => "Стеля крамниці",
        "water above" => "Вода вгорі",
        "sky" => "Небо",
        "flames above" => "Полум'я вгорі",
        "expanse above" => "Простір угорі",
        "water's surface" => "Поверхня води",
        "rock cavern" => "Кам'яне склепіння",
        _ => "Стеля",
    }
}

impl Messages {
    /// C `use_offensive` (muse.c:1902): `pline_The("%s rumbles %s %s!",
    /// ceiling(mx, my), blessed ? "around" : "above", mon_nam(mtmp))`;
    /// `what` is C's `ceiling()` text.
    pub fn ceiling_rumbles(what: &str, around: bool, mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => {
                let place = if around { "around" } else { "above" };
                format!("The {what} rumbles {place} {whom}!")
            }
            Locale::Uk => {
                let place = if around { "навколо" } else { "над" };
                format!("{} гуркоче {place} {whom}!", ceiling_uk(what))
            }
        }
    }

    /// C `use_offensive` (muse.c:1907): the scroll read by a monster the
    /// hero does not see on a square she sees.
    pub fn ceiling_rumbles_nowhere(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {what} rumbles in the middle of nowhere!"),
            Locale::Uk => format!("{} гуркоче посеред порожнечі!", ceiling_uk(what)),
        }
    }

    /// C `use_offensive` (muse.c:1941): `verbalize("Say cheese!")`, which
    /// adds the quotes.
    pub fn say_cheese(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Say cheese!\"",
            Locale::Uk => "\"Скажіть «сир»!\"",
        }
    }

    /// C `use_offensive` (muse.c:1943): `camera` is C `xname`.
    pub fn takes_a_picture(mon: &MonsterView, camera: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} takes a picture of you with {}!", an(camera)),
            Locale::Uk => format!("{who} фотографує вас: {camera}!"),
        }
    }

    /// C `use_offensive` (muse.c:1948).
    pub fn blinded_by_the_camera(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are blinded by the flash of light!",
            Locale::Uk => "Вас засліплює спалах світла!",
        }
    }

    /// C `use_offensive` (muse.c:2017): `potion` is C `singular(otmp,
    /// doname)`.
    pub fn mon_hurls(mon: &MonsterView, potion: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} hurls {potion}!"),
            Locale::Uk => format!("{who} жбурляє {potion}!"),
        }
    }
}
