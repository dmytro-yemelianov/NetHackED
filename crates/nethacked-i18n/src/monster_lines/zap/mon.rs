//! The lines of zap.c `bhitm` and `release_hold`: what a zap does to a
//! monster. `who` is C's `Monnam`.

use nethacked_types::Locale;

use super::pick;
use crate::grammar::cap_the;
use crate::monster_lines::GasLook;
use crate::{capitalize_first, Messages};

/// What stone to flesh does to a golem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fleshier {
    /// The stone golem is a flesh golem now.
    Turns,
    /// It was a flesh golem.
    Fleshier,
    Moment,
}

impl Messages {
    /// C `bhitm`: a monster made invisible that the hero still sees.
    pub fn turns_transparent(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} turns transparent!"),
            Locale::Uk => format!("{who} стає прозорим!"),
        }
    }

    /// C `bhitm`: made invisible, it is out of her sight.
    pub fn mon_vanishes(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} vanishes!"),
            Locale::Uk => format!("{who} зникає!"),
        }
    }

    /// C `bhitm` of knock, on a small monster (`true`) or one that stays.
    pub fn knocked_back(who: &str, moves: bool, locale: Locale) -> String {
        match (locale, moves) {
            (Locale::En, true) => format!("{who} is knocked back!"),
            (Locale::En, false) => format!("{who} doesn't budge."),
            (Locale::Uk, true) => format!("{who} відлітає назад!"),
            (Locale::Uk, false) => format!("{who} не зрушує з місця."),
        }
    }

    /// C `bhitm` of opening: the saddle comes off; `surf` is what it falls
    /// to, `None` when the hero does not see the place.
    pub fn saddle_falls(saddle: &str, surf: Option<&str>, locale: Locale) -> String {
        match (locale, surf) {
            (Locale::En, Some(surf)) => format!("{saddle} falls to the {surf}."),
            (Locale::En, None) => format!("{saddle} falls off."),
            (Locale::Uk, Some(surf)) => {
                format!("{saddle} падає ({}).", crate::t_explain(surf, locale))
            }
            (Locale::Uk, None) => format!("{saddle} спадає."),
        }
    }

    pub fn mon_looks_better(who: &str, much: bool, locale: Locale) -> String {
        match (locale, much) {
            (Locale::En, true) => format!("{who} looks much better."),
            (Locale::En, false) => format!("{who} looks better."),
            (Locale::Uk, true) => format!("{who} виглядає значно краще."),
            (Locale::Uk, false) => format!("{who} виглядає краще."),
        }
    }

    /// C `mimic_hit_msg`: `what` a healed mimic plays, of `c_obj_colors[color]`.
    pub fn mimic_more_vivid(what: &str, color: u32, locale: Locale) -> String {
        let (en, uk) = match color {
            8 => ("transparent", "прозорого"), // not rndcolor's "colorless"
            _ => GasLook::Color(color).text(),
        };
        match locale {
            Locale::En => format!("{} seems a more vivid {en} than before.", cap_the(what)),
            Locale::Uk => {
                let what = capitalize_first(what);
                format!("{what} здається яскравішого {uk} кольору, ніж раніше.")
            }
        }
    }

    /// C `bhitm` of stone to flesh, on a golem.
    pub fn golem_fleshier(who: &str, how: Fleshier, locale: Locale) -> String {
        let rest = match how {
            Fleshier::Turns => pick(locale, "turns to flesh!", "перетворюється на плоть!"),
            Fleshier::Fleshier => pick(locale, "seems fleshier...", "здається м'ясистішим..."),
            Fleshier::Moment => pick(
                locale,
                "looks rather fleshy for a moment.",
                "на мить здається досить м'ясистим.",
            ),
        };
        format!("{who} {rest}")
    }

    pub fn suddenly_weaker(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} suddenly seems weaker!"),
            Locale::Uk => format!("{who} раптом здається слабшим!"),
        }
    }

    /// C `release_hold`: `whose` is `s_suffix(mon_nam)` of a holder with
    /// hands, else `mon_nam`.
    pub fn you_are_released(whose: &str, hands: bool, locale: Locale) -> String {
        match (locale, hands) {
            (Locale::En, true) => format!("You are released from {whose} grasp."),
            (Locale::En, false) => format!("You are released by {whose}."),
            (Locale::Uk, _) => format!("Вас відпускає {whose}."),
        }
    }
}
