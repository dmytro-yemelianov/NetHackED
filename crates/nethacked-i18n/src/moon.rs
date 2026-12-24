//! The moon, the night and Friday the 13th: C's lines at the start of a
//! session and at the end of the game.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `moveloop_preamble` (allmain.c:59): the session starts at full moon.
    pub fn full_moon_tonight(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are lucky!  Full moon tonight.",
            Locale::Uk => "Вам щастить!  Сьогодні повня.",
        }
    }

    /// C `moveloop_preamble` (allmain.c:62): the session starts at new moon.
    pub fn new_moon_tonight(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Be careful!  New moon tonight.",
            Locale::Uk => "Обережно!  Сьогодні новий місяць.",
        }
    }

    /// C `moveloop_preamble` (allmain.c:66): the session starts on a Friday the 13th.
    pub fn friday_the_13th(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Watch out!  Bad things can happen on Friday the 13th.",
            Locale::Uk => "Стережіться!  У п'ятницю, 13-го, може статися лихе.",
        }
    }

    /// C `background_enlightenment` (insight.c:648, 650), the game over.
    pub fn enl_night(midnight: bool, locale: Locale) -> String {
        match (locale, midnight) {
            (Locale::En, true) => " It was the midnight hour.",
            (Locale::En, false) => " It was nighttime.",
            (Locale::Uk, true) => " Була опівнічна година.",
            (Locale::Uk, false) => " Була ніч.",
        }
        .to_string()
    }

    /// C `background_enlightenment` (insight.c:660), the game over.
    pub fn enl_moon(full: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let phase = if full { "full" } else { "new" };
                format!(" There was a {phase} moon in effect when your adventure ended.")
            }
            Locale::Uk => {
                let phase = if full {
                    "повня"
                } else {
                    "новий місяць"
                };
                format!(" Коли ваша пригода скінчилася, діяли чари: {phase}.")
            }
        }
    }

    /// C `background_enlightenment` (insight.c:678), the game over.
    pub fn enl_friday13(alive: bool, locale: Locale) -> String {
        match (locale, alive) {
            (Locale::En, true) => " Bad things could have happened on Friday the 13th.",
            (Locale::En, false) => " Bad things happened on Friday the 13th.",
            (Locale::Uk, true) => " У п'ятницю, 13-го, могло статися лихе.",
            (Locale::Uk, false) => " У п'ятницю, 13-го, сталося лихе.",
        }
        .to_string()
    }
}
