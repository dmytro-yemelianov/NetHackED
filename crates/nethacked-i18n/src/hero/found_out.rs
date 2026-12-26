//! A monster finds out the hero who hides or mimics (C mhitu.c `mattacku`).
use super::ceiling_uk;
use crate::grammar::{an, s_suffix};
use crate::monnam::{m_monnam, mon_nam, monnam_cap, MonsterView};
use crate::{t_monster, Messages};
use nethacked_types::Locale;

/// What a hero found out turns out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeroFound<'a> {
    /// A trapper, or an eel in the water.
    Hidden,
    /// Under the object of this whole name.
    Under(&'a str),
    /// A mimic.
    Mimic,
    /// She posed as the object of this name.
    Posed(&'a str),
}

impl Messages {
    /// C `mattacku`: "Wait, newt!  There's a hidden trapper named Ann there!"
    /// `form` is C's `pmname` of the hero.
    pub fn wait_there_is(
        mon: &MonsterView,
        what: HeroFound,
        (form, plname): (&str, &str),
        locale: Locale,
    ) -> String {
        let who = m_monnam(mon, locale);
        if locale == Locale::Uk {
            let form = t_monster(form, locale);
            let rest = match what {
                HeroFound::Hidden => format!("Там ховається {form} на ім'я {plname}!"),
                HeroFound::Under(obj) => {
                    format!("Під предметом ({obj}) ховається {form} на ім'я {plname}!")
                }
                HeroFound::Mimic => format!("Це {form} на ім'я {plname}!"),
                HeroFound::Posed(obj) => {
                    format!("Насправді це не {obj}, а {form} на ім'я {plname}!")
                }
            };
            return format!("Стривай, {who}!  {rest}");
        }
        let rest = match what {
            HeroFound::Hidden => format!("There's a hidden {form} named {plname} there!"),
            HeroFound::Under(obj) => format!("There's a {form} named {plname} hiding under {obj}!"),
            HeroFound::Mimic => format!("That's a {form} named {plname}!"),
            HeroFound::Posed(obj) => {
                format!("That {obj} is really {} named {plname}!", an(form))
            }
        };
        format!("Wait, {who}!  {rest}")
    }

    /// C `mattacku`: an unseen monster comes where the surface hider is.
    pub const fn tries_to_move_where_you_hide(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It tries to move where you are hiding.",
            Locale::Uk => "Щось намагається ступити туди, де ви ховаєтеся.",
        }
    }

    /// C `mattacku`: an unseen monster touches the mimic she is.
    pub const fn it_gets_stuck_on_you(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It gets stuck on you.",
            Locale::Uk => "Щось прилипає до вас.",
        }
    }

    /// C `mattacku`: an unseen monster touches the object she poses as;
    /// `gold` when it likes gold and she is a pile of it.
    pub const fn something_disturbs_you(gold: bool, locale: Locale) -> &'static str {
        match (locale, gold) {
            (Locale::En, true) => "Something tries to pick you up!",
            (Locale::En, false) => "Something disturbs you!",
            (Locale::Uk, true) => "Щось намагається вас підняти!",
            (Locale::Uk, false) => "Щось вас турбує!",
        }
    }

    /// C `mattacku`: "You appear to be a newt again.", `None` for her own
    /// form.
    pub fn you_appear_again(form: Option<&str>, locale: Locale) -> String {
        match (locale, form) {
            (Locale::En, Some(form)) => format!("You appear to be {} again.", an(form)),
            (Locale::En, None) => "You appear to be yourself again.".into(),
            (Locale::Uk, Some(form)) => {
                format!("Ви знову маєте свій вигляд: {}.", t_monster(form, locale))
            }
            (Locale::Uk, None) => "Ви знову схожі на себе.".into(),
        }
    }

    /// C `mattacku`: the ceiling hider lets go; `ceiling` is C's.
    pub fn you_fall_from_the(ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You fall from the {ceiling}!"),
            Locale::Uk => format!("Ви падаєте згори, покинувши {}!", ceiling_uk(ceiling)),
        }
    }

    /// C `mattacku`: no place for the hero who falls.
    pub fn draws_back_as_you_drop(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} draws back as you drop!"),
            Locale::Uk => format!("{who} відсахується, коли ви падаєте!"),
        }
    }

    /// C `mattacku`: "Your blow glances off the gnome's helmet."
    pub fn your_blow_glances_off(mon: &MonsterView, helm: &str, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("Your blow glances off {} {helm}.", s_suffix(&whom)),
            Locale::Uk => format!("Ваш удар ковзає по шолому: {whom}."),
        }
    }

    /// C `mattacku`: the piercer she is falls on `mon`, or beside it.
    pub fn hit_by_falling_you(mon: &MonsterView, hit: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, hit) {
            (Locale::En, true) => format!("{who} is hit by a falling piercer (you)!"),
            (Locale::En, false) => format!("{who} is almost hit by a falling piercer (you)!"),
            (Locale::Uk, true) => format!("На голову падає пронизувач (це ви): {who}!"),
            (Locale::Uk, false) => format!("Пронизувач (це ви) падає зовсім поруч: {who}!"),
        }
    }

    /// C `mimic_obj_name`'s own words: "gold", or no object at all.
    // C: objnam.c mimic_obj_name
    pub const fn mimic_obj_word(gold: bool, locale: Locale) -> &'static str {
        match (locale, gold) {
            (Locale::En, true) => "gold",
            (Locale::En, false) => "whatcha-may-callit",
            (Locale::Uk, true) => "золото",
            (Locale::Uk, false) => "казна-що",
        }
    }
}
