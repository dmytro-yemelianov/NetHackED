//! The lines of genocide (C read.c `do_genocide`, `do_class_genocide`) and of
//! the species that are gone (insight.c `list_genocided`).

use crate::counts::uk_n;
use crate::grammar::makeplural;
use crate::{capitalize_first, t_monster, Messages};
use nethacked_types::Locale;

/// What a class cannot be genocided for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSuchClass {
    AllGone,
    NotPermitted,
    /// What she typed is one character, or a word.
    Unknown {
        symbol: bool,
    },
}

/// C's `udeadinside()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadInside {
    Dead,
    Condemned,
    Empty,
}

/// The kinds of a species, in the plural where the language has one here.
fn kinds(name: &str, locale: Locale) -> String {
    match locale {
        Locale::En => makeplural(name),
        Locale::Uk => t_monster(name, locale),
    }
}

impl Messages {
    /// C `do_genocide` and `do_class_genocide`: nothing was typed; `last` when
    /// she has no try left.
    pub fn genocide_nothing_typed(class: bool, last: bool, locale: Locale) -> &'static str {
        match (locale, class, last) {
            (Locale::En, false, false) => "Type the name of a type of monster or 'none'.",
            (Locale::En, false, true) => "No type of monster specified.",
            (Locale::En, true, false) => {
                "Type letter (or punctuation) or name used for a class of monsters or 'none'."
            }
            (Locale::En, true, true) => "No class of monsters specified.",
            (Locale::Uk, false, false) => "Введіть назву виду монстрів або 'none'.",
            (Locale::Uk, false, true) => "Вид монстрів не вказано.",
            (Locale::Uk, true, false) => {
                "Введіть літеру (або розділовий знак) чи назву класу монстрів або 'none'."
            }
            (Locale::Uk, true, true) => "Клас монстрів не вказано.",
        }
    }

    /// C `do_genocide`: "Such creatures %s exist in this world."
    pub fn such_creatures(no_longer: bool, locale: Locale) -> &'static str {
        match (locale, no_longer) {
            (Locale::En, false) => "Such creatures do not exist in this world.",
            (Locale::En, true) => "Such creatures no longer exist in this world.",
            (Locale::Uk, false) => "Таких істот не існує в цьому світі.",
            (Locale::Uk, true) => "Таких істот більше не існує в цьому світі.",
        }
    }

    /// C `do_genocide`: the voice that refuses, and what it says.
    pub fn genocide_refused(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => [
                "A thunderous voice booms through the caverns:",
                "\"No, mortal!  That will not be done.\"",
            ],
            Locale::Uk => [
                "Громовий голос лунає печерами:",
                "\"Ні, смертна істото!  Цього не буде.\"",
            ],
        }
    }

    /// C `do_genocide`: "Wiped out %s%s."; `which` is C's "all ", "the " or
    /// nothing.
    pub fn wiped_out(which: &str, name: &str, locale: Locale) -> String {
        match locale {
            Locale::En if which.starts_with('a') => {
                format!("Wiped out {which}{}.", makeplural(name))
            }
            Locale::En => format!("Wiped out {which}{name}."),
            Locale::Uk => format!("Винищено: {}.", t_monster(name, locale)),
        }
    }

    /// C `do_class_genocide`: the class has nothing to genocide.
    pub fn no_such_class(why: NoSuchClass, locale: Locale) -> &'static str {
        use NoSuchClass::*;
        match (locale, why) {
            (Locale::En, AllGone) => "All such monsters are already nonexistent.",
            (Locale::En, NotPermitted) => "You aren't permitted to genocide such monsters.",
            (Locale::En, Unknown { symbol: true }) => "That symbol does not represent any monster.",
            (Locale::En, Unknown { symbol: false }) => {
                "That response does not represent any monster."
            }
            (Locale::Uk, AllGone) => "Усіх таких монстрів уже не існує.",
            (Locale::Uk, NotPermitted) => "Вам не дозволено винищувати таких монстрів.",
            (Locale::Uk, Unknown { symbol: true }) => "Цей символ не позначає жодного монстра.",
            (Locale::Uk, Unknown { symbol: false }) => "Ця відповідь не позначає жодного монстра.",
        }
    }

    /// C `do_class_genocide`: "%s are already nonexistent."
    pub fn already_nonexistent(name: &str, locale: Locale) -> String {
        let who = capitalize_first(&kinds(name, locale));
        match locale {
            Locale::En => format!("{who} are already nonexistent."),
            Locale::Uk => format!("{who}: цього виду вже не існує."),
        }
    }

    /// C `do_class_genocide`: "You aren't permitted to genocide %s%s."; a
    /// unique one or a name (`one`) stays in the singular.
    pub fn not_permitted(name: &str, the: bool, one: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let the = if the { "the " } else { "" };
                let who = if one { name.into() } else { makeplural(name) };
                format!("You aren't permitted to genocide {the}{who}.")
            }
            Locale::Uk => format!(
                "Вам не дозволено винищувати цей вид: {}.",
                t_monster(name, locale)
            ),
        }
    }

    /// C `You_feel("%s inside.", udeadinside())`; `feel` is `You_feel`'s
    /// start.
    pub fn dead_inside(feel: &str, how: DeadInside, locale: Locale) -> String {
        let how = match (locale, how) {
            (Locale::En, DeadInside::Dead) => "dead inside",
            (Locale::En, DeadInside::Condemned) => "condemned inside",
            (Locale::En, DeadInside::Empty) => "empty inside",
            (Locale::Uk, DeadInside::Dead) => "смерть усередині",
            (Locale::Uk, DeadInside::Condemned) => "приреченість усередині",
            (Locale::Uk, DeadInside::Empty) => "порожнечу всередині",
        };
        format!("{feel} {how}.")
    }

    /// C `do_class_genocide`: `urgent_pline("You die.")`.
    pub fn genocided_you_die(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You die.",
            Locale::Uk => "Ви гинете.",
        }
    }

    /// C `list_genocided` outside the end of the game; `yet` from the
    /// question of a genocide.
    pub fn none_genocided(yet: bool, locale: Locale) -> &'static str {
        match (locale, yet) {
            (Locale::En, false) => "No creatures have been genocided.",
            (Locale::En, true) => "No creatures have been genocided yet.",
            (Locale::Uk, false) => "Жодної істоти не винищено.",
            (Locale::Uk, true) => "Жодної істоти ще не винищено.",
        }
    }

    /// C `list_genocided`: the question at the end of the game.
    pub fn genocided_question(genocided: bool, extinct: bool, locale: Locale) -> &'static str {
        match (locale, genocided, extinct) {
            (Locale::En, true, true) => "Do you want a list of species genocided and extinct?",
            (Locale::En, false, true) => "Do you want a list of extinct species?",
            (Locale::En, ..) => "Do you want a list of species genocided?",
            (Locale::Uk, true, true) => "Бажаєте переглянути перелік винищених і вимерлих видів?",
            (Locale::Uk, false, true) => "Бажаєте переглянути перелік вимерлих видів?",
            (Locale::Uk, ..) => "Бажаєте переглянути перелік винищених видів?",
        }
    }

    /// C `list_genocided`: the title.
    pub fn genocided_title(genocided: bool, extinct: bool, locale: Locale) -> &'static str {
        match (locale, genocided, extinct) {
            (Locale::En, true, true) => "Genocided or extinct species:",
            (Locale::En, false, _) => "Extinct species:",
            (Locale::En, ..) => "Genocided species:",
            (Locale::Uk, true, true) => "Винищені або вимерлі види:",
            (Locale::Uk, false, _) => "Вимерлі види:",
            (Locale::Uk, ..) => "Винищені види:",
        }
    }

    /// C `list_genocided`: one species; `extinct` when it was not genocided.
    pub fn genocided_row(name: &str, extinct: bool, locale: Locale) -> String {
        let mark = match (locale, extinct) {
            (_, false) => "",
            (Locale::En, true) => " (extinct)",
            (Locale::Uk, true) => " (вимерлий вид)",
        };
        format!(" {}{mark}", kinds(name, locale))
    }

    /// C `list_genocided`: "%d species genocided." or "%d species extinct."
    pub fn genocided_total(n: usize, extinct: bool, locale: Locale) -> String {
        let n = n as i64;
        match (locale, extinct) {
            (Locale::En, false) => format!("{n} species genocided."),
            (Locale::En, true) => format!("{n} species extinct."),
            (Locale::Uk, false) => format!("Винищено {}.", uk_n(n, "вид", "види", "видів")),
            (Locale::Uk, true) => format!("Вимерло {}.", uk_n(n, "вид", "види", "видів")),
        }
    }
}
