//! The lines of a hero who pushes a boulder (hack.c `moverock` and its
//! helpers). `the_boulder` is `the(xname())`, `steed` is `y_monnam()`.

use nethacked_types::Locale;

use super::surface_nom_uk;
use crate::{capitalize_first, Messages};

/// What the hero who cannot push a boulder does instead (`cannot_push`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PastBoulder {
    /// A giant's autopickup.
    PicksUp,
    /// A giant steps over it, and could carry it.
    ManeuversCould,
    Maneuvers,
    Squeezes,
}

/// Where a boulder is gone from the map (`moverock_core`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoulderPlug {
    TrapDoor,
    Hole,
}

/// The name with C's `next_boulder`: the second one of a pile is "the next
/// boulder".
pub fn next_boulder(name: &str, locale: Locale) -> String {
    match locale {
        Locale::En => name.replacen("boulder", "next boulder", 1),
        Locale::Uk if name.starts_with('В') => name.replacen("Валун", "Наступний валун", 1),
        Locale::Uk => name.replacen("валун", "наступний валун", 1),
    }
}

impl Messages {
    /// hack.c:194 and :200.
    pub fn boulder_moves(
        steed: Option<&str>,
        easy: bool,
        the_boulder: &str,
        locale: Locale,
    ) -> String {
        match (locale, steed) {
            (Locale::En, None) => {
                let effort = if easy { "little" } else { "great" };
                format!("With {effort} effort you move {the_boulder}.")
            }
            (Locale::En, Some(steed)) => {
                format!("{} moves {the_boulder}.", capitalize_first(steed))
            }
            (Locale::Uk, None) if easy => format!("Ви легко зрушуєте {the_boulder}."),
            (Locale::Uk, None) => format!("З великим зусиллям ви зрушуєте {the_boulder}."),
            (Locale::Uk, Some(steed)) => {
                format!("{} зрушує {the_boulder}.", capitalize_first(steed))
            }
        }
    }

    /// hack.c:253 and :256.
    pub fn boulder_stays(steed: Option<&str>, the_boulder: &str, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, None) => format!("You try to move {the_boulder}, but in vain."),
            (Locale::En, Some(steed)) => format!(
                "{} tries to move {the_boulder}, but cannot.",
                capitalize_first(steed)
            ),
            (Locale::Uk, None) => {
                format!("Ви намагаєтеся зрушити {the_boulder}, але марно.")
            }
            (Locale::Uk, Some(steed)) => format!(
                "{} намагається зрушити {the_boulder}, але не може.",
                capitalize_first(steed)
            ),
        }
    }

    /// hack.c:279: a giant who rides badly.
    pub fn unskilled_from_steed(
        picks_up: bool,
        the_boulder: &str,
        steed: &str,
        locale: Locale,
    ) -> String {
        match (locale, picks_up) {
            (Locale::En, _) => {
                let what = if picks_up { "pick up" } else { "push aside" };
                format!("You aren't skilled enough to {what} {the_boulder} from {steed}.")
            }
            (Locale::Uk, true) => {
                format!("Вам бракує вправності, щоб підняти {the_boulder} верхи ({steed}).")
            }
            (Locale::Uk, false) => {
                format!("Вам бракує вправності, щоб відсунути {the_boulder} верхи ({steed}).")
            }
        }
    }

    /// hack.c:289 and :305.
    pub fn past_the_boulder(how: PastBoulder, locale: Locale) -> &'static str {
        match (locale, how) {
            (Locale::En, PastBoulder::PicksUp) => "However, you easily pick it up.",
            (Locale::En, PastBoulder::ManeuversCould) => {
                "However, you maneuver over it and could pick it up."
            }
            (Locale::En, PastBoulder::Maneuvers) => "However, you maneuver over it.",
            (Locale::En, PastBoulder::Squeezes) => {
                "However, you can squeeze yourself into a small opening."
            }
            (Locale::Uk, PastBoulder::PicksUp) => "Проте ви легко його піднімаєте.",
            (Locale::Uk, PastBoulder::ManeuversCould) => {
                "Проте ви перебираєтеся через нього і могли б його підняти."
            }
            (Locale::Uk, PastBoulder::Maneuvers) => "Проте ви перебираєтеся через нього.",
            (Locale::Uk, PastBoulder::Squeezes) => "Проте ви можете протиснутися у вузьку шпарину.",
        }
    }

    /// hack.c:318 and :321.
    pub fn boulder_disappears(steed: Option<&str>, the_boulder: &str, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, None) => {
                format!("You push {the_boulder} and suddenly it disappears!")
            }
            (Locale::En, Some(steed)) => format!(
                "{} pushes {the_boulder} and suddenly it disappears!",
                capitalize_first(steed)
            ),
            (Locale::Uk, None) => {
                format!("Ви штовхаєте {the_boulder}, і раптом він зникає!")
            }
            (Locale::Uk, Some(steed)) => format!(
                "{} штовхає {the_boulder}, і раптом він зникає!",
                capitalize_first(steed)
            ),
        }
    }

    /// hack.c:359.
    pub fn feels_like_a_boulder(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That feels like a boulder.",
            Locale::Uk => "На дотик це валун.",
        }
    }

    /// hack.c:396, a giant's `m<dir>`: `step` is `u_locomotion("step")`.
    pub fn step_over_a_boulder(step: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You {step} over a boulder here."),
            Locale::Uk => "Ви переступаєте через валун.".into(),
        }
    }

    /// hack.c:401.
    pub fn squeeze_by_the_boulder(over: bool, locale: Locale) -> &'static str {
        match (locale, over) {
            (Locale::En, true) => "You squeeze yourself over the boulder.",
            (Locale::En, false) => "You squeeze yourself against the boulder.",
            (Locale::Uk, true) => "Ви протискуєтеся над валуном.",
            (Locale::Uk, false) => "Ви протискуєтеся повз валун.",
        }
    }

    /// hack.c:406.
    pub fn boulder_in_your_way(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "There is a boulder in your way.",
            Locale::Uk => "На вашому шляху валун.",
        }
    }

    /// hack.c:422.
    pub fn no_leverage(the_boulder: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You don't have enough leverage to push {the_boulder}."),
            Locale::Uk => format!("Вам нема на що обпертися, щоб штовхати {the_boulder}."),
        }
    }

    /// hack.c:429: `boulder` is `xname()`.
    pub fn too_small_to_push(boulder: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You're too small to push that {boulder}."),
            Locale::Uk => format!("Ви замалі, щоб штовхати {boulder}."),
        }
    }

    /// hack.c:445: `surface` is C's `surface()`.
    pub fn no_diagonal_roll(the_boulder: &str, surface: &str, locale: Locale) -> String {
        let name = capitalize_first(the_boulder);
        match locale {
            Locale::En => format!("{name} won't roll diagonally on this {surface}."),
            Locale::Uk => format!("{name} не котиться навскіс ({}).", surface_nom_uk(surface)),
        }
    }

    /// hack.c:577, `revive_nasty`'s line.
    pub fn sense_movement_beyond(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You sense movement on the other side.",
            Locale::Uk => "Ви відчуваєте рух по той бік.",
        }
    }

    /// hack.c:462: `mon` is `a_monnam()`.
    pub fn on_the_other_side(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("There's {mon} on the other side."),
            Locale::Uk => format!("По той бік {mon}."),
        }
    }

    /// hack.c:466, after the opening of `You_hear`.
    pub fn hears_monster_behind(you_hear: &str, the_boulder: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} a monster behind {the_boulder}."),
            Locale::Uk => format!("{you_hear} чудовисько по той бік ({the_boulder})."),
        }
    }

    /// hack.c:476: `why` when she was just told of the monster.
    pub fn that_is_why(
        why: bool,
        steed: Option<&str>,
        the_boulder: &str,
        locale: Locale,
    ) -> String {
        match (locale, why) {
            (Locale::En, true) => {
                let who = steed.unwrap_or("you");
                format!("Perhaps that's why {who} cannot move it.")
            }
            (Locale::En, false) => {
                let who = capitalize_first(steed.unwrap_or("you"));
                format!("{who} cannot move {the_boulder}.")
            }
            (Locale::Uk, true) => match steed {
                None => "Мабуть, тому ви й не можете його зрушити.".into(),
                Some(steed) => format!("Мабуть, тому {steed} і не може його зрушити."),
            },
            (Locale::Uk, false) => match steed {
                None => format!("Ви не можете зрушити {the_boulder}."),
                Some(steed) => {
                    format!("{} не може зрушити {the_boulder}.", capitalize_first(steed))
                }
            },
        }
    }

    /// hack.c:510: `loud` when the hero hears or sees the explosion.
    pub fn boulder_kaablamm(loud: bool, the_boulder: &str, yours: bool, locale: Locale) -> String {
        let name = capitalize_first(the_boulder);
        match locale {
            Locale::En => {
                let bang = if loud { "KAABLAMM!!" } else { "Gadzooks" };
                let whose = if yours { "your" } else { "a" };
                format!("{bang}!  {name} triggers {whose} land mine.")
            }
            Locale::Uk => {
                let bang = if loud {
                    "БА-БАХ!!!"
                } else {
                    "Отакої!"
                };
                let whose = if yours { " вашу" } else { "" };
                format!("{bang}  {name} зачіпає{whose} міну.")
            }
        }
    }

    /// hack.c:548, a blind hero's.
    pub fn kerplunk(the_boulder: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Kerplunk!  You no longer feel {the_boulder}."),
            Locale::Uk => format!("Гуп!  Ви більше не відчуваєте {the_boulder}."),
        }
    }

    /// hack.c:551: `surface` is C's `surface()`.
    pub fn boulder_plugs_hole(
        what: BoulderPlug,
        the_boulder: &str,
        surface: &str,
        locale: Locale,
    ) -> String {
        let name = capitalize_first(the_boulder);
        match (locale, what) {
            (Locale::En, BoulderPlug::TrapDoor) => {
                format!("{name} triggers and plugs a trap door in the {surface}!")
            }
            (Locale::En, BoulderPlug::Hole) => {
                format!("{name} falls into and plugs a hole in the {surface}!")
            }
            (Locale::Uk, BoulderPlug::TrapDoor) => format!("{name} відкриває люк і затуляє його!"),
            (Locale::Uk, BoulderPlug::Hole) => format!("{name} падає в діру і затуляє її!"),
        }
    }

    /// hack.c:609.
    pub fn boulder_rolls_away(the_boulder: &str, locale: Locale) -> String {
        let name = capitalize_first(the_boulder);
        match locale {
            Locale::En => format!("{name} suddenly rolls away from you!"),
            Locale::Uk => format!("{name} раптом котиться геть від вас!"),
        }
    }
}
