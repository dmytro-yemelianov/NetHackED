//! The lines of pits, holes and what is dug up (dig.c `dig_check`,
//! `digactualhole`, `dighole`, `dig_up_grave`, `adj_pit_checks`).

use nethacked_types::Locale;

use super::{liquid, surface_nom_uk};
use crate::equipment::surface_uk;
use crate::grammar::{an, cap_the, s_suffix};
use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

/// C `digcheck_fail_message`: why nothing is dug here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigFail<'a> {
    Air,
    Altar,
    Boulder,
    Ladder,
    Stairs,
    Throne,
    /// C `surface(x, y)`.
    TooHard(&'a str),
    Water,
}

/// C `dig_up_grave`: what the hero of a role feels, and what she finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraveFind {
    /// The Archeologist, the Samurai and any lawful hero.
    Robber,
    Honorable,
    Sanctity,
    Corpse,
    /// The lines of a hallucinating hero.
    Zombie(bool),
    Mummy(bool),
    Empty,
}

/// C `adj_pit_checks`: what stops a pit dug from the pit beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjPit {
    Foundation,
    Roots,
    Rock,
    Bars,
    Plumbing,
    Ladder,
    /// "fountain", "throne", "altar", "stairs" or "drawbridge".
    Supporting(&'static str),
}

impl Messages {
    /// C `digcheck_fail_message`; `chopping` with an axe.
    pub fn dig_fail(why: DigFail<'_>, chopping: bool, locale: Locale) -> String {
        let verb = if chopping { "chop" } else { "dig in" };
        match (locale, why) {
            (Locale::En, DigFail::Air) => format!("You cannot {verb} thin air."),
            (Locale::En, DigFail::Altar) => "The altar is too hard to break apart.".into(),
            (Locale::En, DigFail::Boulder) => {
                format!("There isn't enough room to {verb} here.")
            }
            (Locale::En, DigFail::Ladder) => "The ladder resists your effort.".into(),
            (Locale::En, DigFail::Stairs) => format!("The stairs are too hard to {verb}."),
            (Locale::En, DigFail::Throne) => "The throne is too hard to break apart.".into(),
            (Locale::En, DigFail::TooHard(surface)) => {
                format!("The {surface} here is too hard to {verb}.")
            }
            (Locale::En, DigFail::Water) => "The water splashes and subsides.".into(),
            (Locale::Uk, DigFail::Air) => "Повітря не копають.".into(),
            (Locale::Uk, DigFail::Altar) => "Вівтар надто міцний, щоб його розбити.".into(),
            (Locale::Uk, DigFail::Boulder) => "Тут замало місця, щоб копати.".into(),
            (Locale::Uk, DigFail::Ladder) => "Драбина не піддається.".into(),
            (Locale::Uk, DigFail::Stairs) => "Сходи надто міцні.".into(),
            (Locale::Uk, DigFail::Throne) => "Трон надто міцний, щоб його розбити.".into(),
            (Locale::Uk, DigFail::TooHard(surface)) => {
                format!(
                    "Тут не копнути: надто твердо ({}).",
                    surface_nom_uk(surface)
                )
            }
            (Locale::Uk, DigFail::Water) => "Вода хлюпає й заспокоюється.".into(),
        }
    }

    /// C `dighole`: "The %s %shere is too hard to dig in.", `there` for
    /// another square than the hero's.
    pub fn hole_too_hard(surface: &str, there: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let t = if there { "t" } else { "" };
                format!("The {surface} {t}here is too hard to dig in.")
            }
            Locale::Uk => {
                let here = if there { "Там" } else { "Тут" };
                format!(
                    "{here} не копнути: надто твердо ({}).",
                    surface_nom_uk(surface)
                )
            }
        }
    }

    /// C `dighole` into water or lava.
    pub fn liquid_sloshes(lava: bool, locale: Locale) -> String {
        let what = liquid(lava, locale);
        match locale {
            Locale::En => {
                format!("The {what} sloshes furiously for a moment, then subsides.")
            }
            Locale::Uk => {
                let what = crate::capitalize_first(what);
                format!("{what} мить люто хлюпоче, а тоді заспокоюється.")
            }
        }
    }

    /// C `dighole` of a pit on a drawbridge.
    pub fn drawbridge_too_hard(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The drawbridge seems too hard to dig through.",
            Locale::Uk => "Звідний міст, здається, надто міцний, щоб його прокопати.",
        }
    }

    /// C `dighole`: a boulder settles into the pit, "adjacent" to the hero.
    pub fn boulder_settles(adjacent: bool, locale: Locale) -> &'static str {
        match (locale, adjacent) {
            (Locale::En, false) => "The boulder settles into the pit.",
            (Locale::En, true) => "The boulder settles into the adjacent pit.",
            (Locale::Uk, false) => "Валун осідає в яму.",
            (Locale::Uk, true) => "Валун осідає в сусідню яму.",
        }
    }

    /// C `dighole`: a boulder fills the hole.
    pub fn kadoom(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "KADOOM!  The boulder falls in!",
            Locale::Uk => "ГУРКІТ!  Валун падає всередину!",
        }
    }

    /// C `dighole`'s `fillmsg` to `liquid_flow`.
    pub fn hole_fills(lava: bool, locale: Locale) -> String {
        let what = liquid(lava, locale);
        match locale {
            Locale::En => format!("As you dig, the hole fills with {what}!"),
            Locale::Uk => format!("Ви копаєте, і яму заповнює {what}!"),
        }
    }

    /// C `pit_flow`'s `fillmsg` to `liquid_flow`.
    pub fn flows_from_the_adjacent_pit(lava: bool, locale: Locale) -> String {
        let what = liquid(lava, locale);
        match locale {
            Locale::En => format!("Suddenly {what} flows in from the adjacent pit!"),
            Locale::Uk => format!("Раптом із сусідньої ями ринула {what}!"),
        }
    }

    /// C `digactualhole` of the hero: a pit in, or a hole through, the
    /// `surface`; `None` beside her.
    pub fn you_dig(hole: bool, surface: Option<&str>, locale: Locale) -> String {
        match (locale, surface, hole) {
            (Locale::En, None, false) => "You dig an adjacent pit.".into(),
            (Locale::En, None, true) => "You dig an adjacent hole.".into(),
            (Locale::En, Some(s), false) => format!("You dig a pit in the {s}."),
            (Locale::En, Some(s), true) => format!("You dig a hole through the {s}."),
            (Locale::Uk, None, false) => "Ви викопуєте сусідню яму.".into(),
            (Locale::Uk, None, true) => "Ви прокопуєте діру поруч.".into(),
            (Locale::Uk, Some(s), false) => format!("Ви викопуєте яму в {}.", surface_uk(s)),
            (Locale::Uk, Some(s), true) => format!("Ви прокопуєте діру в {}.", surface_uk(s)),
        }
    }

    /// C `digactualhole` of a monster the hero sees.
    pub fn mon_digs(mon: &MonsterView, hole: bool, surface: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, hole) {
            (Locale::En, false) => format!("{who} digs a pit in the {surface}."),
            (Locale::En, true) => format!("{who} digs a hole through the {surface}."),
            (Locale::Uk, false) => format!("{who} викопує яму в {}.", surface_uk(surface)),
            (Locale::Uk, true) => format!("{who} прокопує діру в {}.", surface_uk(surface)),
        }
    }

    /// C `digactualhole` of nobody: a wall or rock `crumbles`, or the trap
    /// appears.
    pub fn hole_appears(crumbles: bool, hole: bool, surface: &str, locale: Locale) -> String {
        let tname = if hole { "hole" } else { "pit" };
        match (locale, crumbles) {
            (Locale::En, true) => format!("The {surface} crumbles into {}.", an(tname)),
            (Locale::En, false) => {
                format!(
                    "{} appears in the {surface}.",
                    crate::capitalize_first(&an(tname))
                )
            }
            (Locale::Uk, true) => {
                let into = if hole { "діру" } else { "яму" };
                let what = crate::capitalize_first(surface_nom_uk(surface));
                format!("{what} осипається в {into}.")
            }
            (Locale::Uk, false) => {
                let what = if hole { "діра" } else { "яма" };
                format!("У {} з'являється {what}.", surface_uk(surface))
            }
        }
    }

    /// C `digactualhole`: what stood there falls in; an altar's `align` is
    /// said before it.
    pub fn furniture_falls(
        (align, what): (Option<&str>, &str),
        hole: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let align = align.map_or(String::new(), |a| format!("{a} "));
                let tname = if hole { "hole" } else { "pit" };
                format!(
                    "{} falls into the {tname}!",
                    cap_the(&format!("{align}{what}"))
                )
            }
            Locale::Uk => {
                let what = crate::capitalize_first(surface_nom_uk(what));
                let into = if hole { "діру" } else { "яму" };
                format!("{what} падає в {into}!")
            }
        }
    }

    /// C `digactualhole`: `You("fall through...")`.
    pub fn you_fall_through(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You fall through...",
            Locale::Uk => "Ви провалюєтеся...",
        }
    }

    /// C `dig_up_grave`.
    pub fn grave_find(what: GraveFind, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, GraveFind::Robber) => "You feel like a despicable grave-robber!",
            (Locale::En, GraveFind::Honorable) => "You disturb the honorable dead!",
            (Locale::En, GraveFind::Sanctity) => "You have violated the sanctity of this grave!",
            (Locale::En, GraveFind::Corpse) => "You unearth a corpse.",
            (Locale::En, GraveFind::Zombie(false)) => "The grave's owner is very upset!",
            (Locale::En, GraveFind::Zombie(true)) => "Dude!  The living dead!",
            (Locale::En, GraveFind::Mummy(false)) => "You've disturbed a tomb!",
            (Locale::En, GraveFind::Mummy(true)) => "I want my mummy!",
            (Locale::En, GraveFind::Empty) => "The grave is unoccupied.  Strange...",
            (Locale::Uk, GraveFind::Robber) => "Ви почуваєтеся мерзенним грабіжником могил!",
            (Locale::Uk, GraveFind::Honorable) => "Ви турбуєте шляхетних померлих!",
            (Locale::Uk, GraveFind::Sanctity) => "Ви осквернили святість цієї могили!",
            (Locale::Uk, GraveFind::Corpse) => "Ви викопуєте труп.",
            (Locale::Uk, GraveFind::Zombie(false)) => "Власник могили дуже невдоволений!",
            (Locale::Uk, GraveFind::Zombie(true)) => "Чувак!  Живі мерці!",
            (Locale::Uk, GraveFind::Mummy(false)) => "Ви потривожили гробницю!",
            (Locale::Uk, GraveFind::Mummy(true)) => "Хочу до мумії!",
            (Locale::Uk, GraveFind::Empty) => "Могила порожня.  Дивно...",
        }
    }

    /// C `adj_pit_checks`' `msg`.
    pub fn adj_pit(why: AdjPit, locale: Locale) -> String {
        match (locale, why) {
            (Locale::En, AdjPit::Foundation) => {
                "The foundation is too hard to dig through from this angle.".into()
            }
            (Locale::En, AdjPit::Roots) => "The tree's roots glow then fade.".into(),
            (Locale::En, AdjPit::Rock) => "The rock glows then fades.".into(),
            (Locale::En, AdjPit::Bars) => "The bars go much deeper than your pit.".into(),
            (Locale::En, AdjPit::Plumbing) => {
                "A tangled mass of plumbing remains below the sink.".into()
            }
            (Locale::En, AdjPit::Ladder) => "The ladder is unaffected.".into(),
            (Locale::En, AdjPit::Supporting(what)) => {
                format!(
                    "The {} supporting structures remain intact.",
                    s_suffix(what)
                )
            }
            (Locale::Uk, AdjPit::Foundation) => {
                "Під таким кутом фундамент надто твердий, щоб його прокопати.".into()
            }
            (Locale::Uk, AdjPit::Roots) => "Коріння дерева спалахує й гасне.".into(),
            (Locale::Uk, AdjPit::Rock) => "Скеля спалахує й гасне.".into(),
            (Locale::Uk, AdjPit::Bars) => "Ґрати сягають значно глибше за вашу яму.".into(),
            (Locale::Uk, AdjPit::Plumbing) => "Під раковиною лишається плутанина труб.".into(),
            (Locale::Uk, AdjPit::Ladder) => "Драбина ціла.".into(),
            (Locale::Uk, AdjPit::Supporting(_)) => "Опорні конструкції лишаються цілі.".into(),
        }
    }
}
