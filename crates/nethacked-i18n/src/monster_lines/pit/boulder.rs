//! The lines of an object that rolls or flies over the level: a rolling
//! boulder trap's boulder (trap.c `launch_obj`).

use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::{an, Messages};

/// What the hero makes of a boulder that starts to roll and that she does
/// not see (trap.c `launch_obj`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rumbling {
    /// A hallucinating hero's "someone bowling".
    Bowling,
    /// "nearby".
    Nearby,
    /// "in the distance".
    Distant,
}

/// What a boulder does to another in its way, as the hero sees it (trap.c
/// `launch_obj`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crash {
    /// She only hears it.
    Unseen,
    /// "sets another in motion".
    SetsInMotion,
    /// "hits another".
    Hits,
}

impl Messages {
    /// C `launch_obj` (trap.c:3322): `sees` is the opening of `You_see`,
    /// `what` the boulder's `xname`.
    pub fn boulder_starts_to_roll(sees: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{sees} {} start to roll.", an(what)),
            Locale::Uk => format!("{sees}, як {what} починає котитися."),
        }
    }

    /// C `launch_obj` (trap.c:3325): `hears` is the opening of `You_hear`.
    pub fn rumbling(hears: &str, what: Rumbling, locale: Locale) -> String {
        let what = match (locale, what) {
            (Locale::En, Rumbling::Bowling) => "someone bowling",
            (Locale::En, Rumbling::Nearby) => "rumbling nearby",
            (Locale::En, Rumbling::Distant) => "rumbling in the distance",
            (Locale::Uk, Rumbling::Bowling) => "як хтось грає в боулінг",
            (Locale::Uk, Rumbling::Nearby) => "гуркіт неподалік",
            (Locale::Uk, Rumbling::Distant) => "гуркіт удалині",
        };
        // Ukrainian puts a comma before a clause
        let comma = match what.starts_with("як") {
            true => ",",
            false => "",
        };
        format!("{hears}{comma} {what}.")
    }

    /// C `launch_obj` (trap.c:3399): a giant catches the boulder.
    pub fn snatches_the_boulder(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} snatches the boulder."),
            Locale::Uk => format!("{who} перехоплює валун."),
        }
    }

    /// C `launch_obj` (trap.c:3441): the boulder rolls onto a land mine.
    pub fn boulder_triggers_a_mine(seen: bool, locale: Locale) -> &'static str {
        match (locale, seen) {
            (Locale::En, true) => "KAABLAMM!!!  The rolling boulder triggers a land mine.",
            (Locale::En, false) => "KAABLAMM!!!",
            (Locale::Uk, true) => "БА-БАХ!!!  Валун, що котиться, підриває міну.",
            (Locale::Uk, false) => "БА-БАХ!!!",
        }
    }

    /// C `launch_obj` (trap.c:3471): a teleporter takes the boulder.
    pub fn rolling_boulder_disappears(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Suddenly the rolling boulder disappears!",
            Locale::Uk => "Раптом валун, що котився, зникає!",
        }
    }

    /// C `launch_obj` (trap.c:3474): the same, only heard.
    pub fn rumbling_stops(hears: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hears} a rumbling stop abruptly."),
            Locale::Uk => format!("{hears}, як гуркіт раптово стихає."),
        }
    }

    /// C `launch_obj` (trap.c:3522): a boulder hits another.
    pub fn boulders_crash(hears: &str, how: Crash, locale: Locale) -> String {
        let how = match (locale, how) {
            (_, Crash::Unseen) => "",
            (Locale::En, Crash::SetsInMotion) => " as one boulder sets another in motion",
            (Locale::En, Crash::Hits) => " as one boulder hits another",
            (Locale::Uk, Crash::SetsInMotion) => ": один валун зрушує з місця інший",
            (Locale::Uk, Crash::Hits) => ": один валун ударяє в інший",
        };
        match locale {
            Locale::En => format!("{hears} a loud crash{how}!"),
            Locale::Uk => format!("{hears} гучний гуркіт{how}!"),
        }
    }

    /// C `launch_obj` (trap.c:3536): the boulder breaks a door.
    pub fn boulder_crashes_through_a_door(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The boulder crashes through a door.",
            Locale::Uk => "Валун проламує двері.",
        }
    }

    /// C `launch_obj` (trap.c:3560): the object hits a wall or a tree.
    pub fn thump(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Thump!",
            Locale::Uk => "Гуп!",
        }
    }
}
