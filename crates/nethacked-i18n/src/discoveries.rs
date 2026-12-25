//! The texts of identification (C `invent.c` `identify_pack`), of the potions
//! that teach themselves (`potion.c` `dopotion`, `speed_up`) and of the
//! discoveries lists (C `o_init.c` `dodiscovered`, `doclassdisco`; D1): the
//! `ident` lane's. Its parts: reading, drinking, the glows and the lines that
//! name an object by its look.

mod ball;
mod detect;
mod glow;
mod lists;
mod objects;
mod potions;
mod quaff;
mod reading;
mod scrolls;
mod study;

pub use ball::{BallOops, BallPlace, BallSight, CrystalBallLine, LevelDistance};
pub use detect::{BrowseGoal, FoodSense, GoldLack};
pub use glow::{ArmorGlow, GlowColor, RechargeGlow};
pub use lists::DiscoClass;
pub(crate) use objects::candles;
pub use quaff::QuaffLine;
pub use reading::Unreadable;
pub use scrolls::{Amnesia, Coating, HandGlow};

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `identify_pack` (invent.c:2719): nothing is left to identify.
    /// `learning_id` is C's: the hero just read an unknown scroll of identify.
    pub fn already_identified(learning_id: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You have already identified {} of your possessions.",
                if learning_id { "the rest" } else { "all" }
            ),
            Locale::Uk => format!(
                "Ви вже розпізнали {}.",
                if learning_id {
                    "решту своїх речей"
                } else {
                    "усі свої речі"
                }
            ),
        }
    }

    /// C `dopotion` (potion.c:629): a potion that did nothing at all.
    pub fn peculiar_feeling(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "You have a normal feeling for a moment, then it passes.",
            (Locale::En, false) => "You have a peculiar feeling for a moment, then it passes.",
            (Locale::Uk, true) => "На мить ви почуваєтеся звичайно, та це минає.",
            (Locale::Uk, false) => "На мить вас охоплює дивне відчуття, та воно минає.",
        }
    }

    /// C `peffect_speed` (potion.c:1067): the potion's lasting speed.
    pub fn quickness_feels_natural(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your quickness feels very natural.",
            Locale::Uk => "Ваша швидкість здається цілком природною.",
        }
    }

    /// C `speed_up` (potion.c:2922); `fast`: C's `Fast`.
    pub fn suddenly_moving_faster(fast: bool, locale: Locale) -> &'static str {
        match (locale, fast) {
            (Locale::En, true) => "You are suddenly moving faster.",
            (Locale::En, false) => "You are suddenly moving much faster.",
            (Locale::Uk, true) => "Раптом ви рухаєтеся швидше.",
            (Locale::Uk, false) => "Раптом ви рухаєтеся значно швидше.",
        }
    }

    /// C `speed_up` (potion.c:2924) of a hero who is very fast already.
    pub fn legs_get_new_energy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your legs get new energy.",
            Locale::Uk => "Ваші ноги сповнюються новою силою.",
        }
    }

    /// C `seffect_charging` (read.c:1816).
    pub fn this_is_a_charging_scroll(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "This is a charging scroll.",
            Locale::Uk => "Це сувій заряджання.",
        }
    }

    /// C `seffect_genocide` (read.c:1732).
    pub fn found_a_scroll_of_genocide(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have found a scroll of genocide!",
            Locale::Uk => "Ви знайшли сувій геноциду!",
        }
    }
}
