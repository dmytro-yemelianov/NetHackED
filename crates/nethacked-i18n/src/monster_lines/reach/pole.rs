//! The lines of apply.c `use_pole` and `use_grapple`.

use nethacked_types::Locale;

use crate::equipment::surface_to_uk;
use crate::grammar::the;
use crate::monnam::{mon_nam, MonsterView};
use crate::{surface_onto_uk, surface_uk, Messages};

/// What a pole-weapon or a grappling hook says that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachLine {
    /// Inside an engulfer.
    NoRoom,
    TooFar,
    TooClose,
    /// `f` with a polearm and nobody to hit.
    WhatToHit,
    CantSeeSpot,
    CantReach,
    /// Snickersnee, a second time in a turn.
    BladeTooShort,
    Shkinng,
    ThumpStatue,
    ThumpBoulder,
    NoOneThere,
    HookYourself,
    /// The menu of a skilled hand, and its row for a monster.
    AimForWhat,
    AimMonster,
}

/// What a grappling hook does to the surface it is cast at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEnd {
    Snag,
    Slices,
    Yanked,
}

impl Messages {
    /// C `where_to_hit`: the line before the cursor picks a square.
    pub fn where_to_hit(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Where do you want to hit?",
            Locale::Uk => "Куди ви хочете вдарити?",
        }
    }

    /// C `use_pole` (apply.c:3426), `use_grapple` (apply.c:3729).
    pub fn reach_line(line: ReachLine, locale: Locale) -> &'static str {
        use ReachLine as L;
        let (en, uk) = match line {
            L::NoRoom => (
                "There's not enough room here to use that.",
                "Тут замало місця, щоб цим скористатися.",
            ),
            L::TooFar => ("Too far!", "Задалеко!"),
            L::TooClose => ("Too close!", "Заблизько!"),
            L::WhatToHit => ("Don't know what to hit.", "Невідомо, кого бити."),
            L::CantSeeSpot => (
                "You won't hit anything if you can't see that spot.",
                "Ви нічого не влучите, якщо не бачите того місця.",
            ),
            L::CantReach => (
                "You can't reach that spot from here.",
                "Звідси вам туди не дістати.",
            ),
            L::BladeTooShort => ("The blade doesn't reach there!", "Лезо туди не дістає!"),
            L::Shkinng => ("Shkinng!", "Дзинь!"),
            L::ThumpStatue => (
                "Thump!  Your blow bounces harmlessly off the statue.",
                "Гуп!  Ваш удар марно відскакує від статуї.",
            ),
            L::ThumpBoulder => (
                "Thump!  Your blow bounces harmlessly off the boulder.",
                "Гуп!  Ваш удар марно відскакує від валуна.",
            ),
            L::NoOneThere => (
                "You miss; there is no one there to hit.",
                "Ви промахуєтеся: там нікого бити.",
            ),
            L::HookYourself => ("You hook yourself!", "Ви чіпляєте гаком самі себе!"),
            L::AimForWhat => ("Aim for what?", "У що цілити?"),
            L::AimMonster => ("a monster", "чудовисько"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `use_pole`: solid terrain by its `defsyms[]` explanation, `None`
    /// for what the map shows no symbol of.
    pub fn uselessly_attack(what: Option<&str>, locale: Locale) -> String {
        match (locale, what) {
            (Locale::En, Some("stone")) => "You uselessly attack stone.".into(),
            (Locale::En, Some(what)) => format!("You uselessly attack {}.", the(what)),
            (Locale::En, None) => "You uselessly attack an unknown obstacle.".into(),
            (Locale::Uk, Some(what)) => {
                format!("Ви марно атакуєте: {}.", crate::t_explain(what, locale))
            }
            (Locale::Uk, None) => "Ви марно атакуєте невідому перешкоду.".into(),
        }
    }

    /// The rows of `use_grapple`'s menu for an object there and for the
    /// surface itself.
    pub fn aim_row(object: bool, surface: &str, locale: Locale) -> String {
        match (locale, object) {
            (Locale::En, true) => format!("an object on the {surface}"),
            (Locale::En, false) => format!("the {surface}"),
            (Locale::Uk, true) => format!("предмет на {}", surface_uk(surface)),
            (Locale::Uk, false) => surface_onto_uk(surface).into(),
        }
    }

    /// C `use_grapple`: what the hook does at the `surface` it was cast at.
    pub fn hook_end(end: HookEnd, surface: &str, locale: Locale) -> String {
        match (locale, end) {
            (Locale::En, HookEnd::Snag) => format!("You snag an object from the {surface}!"),
            (Locale::En, HookEnd::Slices) => format!("The hook slices through the {surface}."),
            (Locale::En, HookEnd::Yanked) => format!("You are yanked toward the {surface}!"),
            (Locale::Uk, HookEnd::Snag) => {
                format!("Ви підчіплюєте предмет із {}!", surface_to_uk(surface))
            }
            (Locale::Uk, HookEnd::Slices) => {
                let through = match surface {
                    "air" => "повітря",
                    "cloud" => "хмару",
                    "air bubble" => "бульбашку повітря",
                    _ => surface_onto_uk(surface),
                };
                format!("Гак проходить крізь {through}.")
            }
            (Locale::Uk, HookEnd::Yanked) => {
                format!("Вас ривком тягне до {}!", surface_to_uk(surface))
            }
        }
    }

    /// C `use_grapple`: a very small monster comes to her.
    pub fn you_pull_in(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You pull in {who}!"),
            Locale::Uk => format!("Ви підтягуєте до себе: {who}!"),
        }
    }
}
