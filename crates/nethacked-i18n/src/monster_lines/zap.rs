//! The lines of the hero's zaps: zap.c `dozap`, `zapyourself` and
//! `lightdamage`.

mod arise;
mod broken;
mod found;
mod jump;
mod map;
mod mon;
mod pile;
mod scrolls;
mod spells;

pub use found::{DoorMagic, LitField, Revealed};
pub use jump::{JumpLine, LegWork};
pub use map::Shatters;
pub use mon::Fleshier;
pub use spells::{CasterLine, ThrowLine};

use nethacked_types::Locale;

use crate::grammar::cap_the;
use crate::{capitalize_first, Messages};

pub(super) fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// C `dozap`: a form without hands.
    pub fn cannot_zap_in_form(locale: Locale) -> &'static str {
        pick(
            locale,
            "You aren't able to zap anything in your current form.",
            "У вашій теперішній подобі ви не можете нічого застосувати.",
        )
    }

    /// C `zappable`: `You("wrest one last charge from the worn-out wand.")`.
    pub fn wrest_last_charge(locale: Locale) -> &'static str {
        pick(
            locale,
            "You wrest one last charge from the worn-out wand.",
            "Ви видираєте останній заряд зі зношеної палички.",
        )
    }

    /// C `dozap`: a wand whose direction was not given; `xname` names it.
    pub fn glows_and_fades(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} glows and fades.", cap_the(xname)),
            Locale::Uk => format!("{} спалахує і згасає.", capitalize_first(xname)),
        }
    }

    /// C `zapwrapup`: `You_feel("shuddering vibrations.")`; `feels` is
    /// `You_feel`'s opening.
    pub fn shuddering_vibrations(feels: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feels} shuddering vibrations."),
            Locale::Uk => format!("{feels} тремтливі вібрації."),
        }
    }

    pub fn bash_yourself(locale: Locale) -> &'static str {
        pick(locale, "You bash yourself!", "Ви б'єте самі себе!")
    }

    /// C `zapyourself` of lightning; `resists` with `Shock_resistance`.
    pub fn shock_yourself(resists: bool, locale: Locale) -> &'static str {
        match resists {
            false => pick(locale, "You shock yourself!", "Вас б'є власний струм!"),
            true => pick(
                locale,
                "You zap yourself, but seem unharmed.",
                "Ви вражаєте себе, та, здається, неушкоджені.",
            ),
        }
    }

    pub fn fireball_on_yourself(locale: Locale) -> &'static str {
        pick(
            locale,
            "You explode a fireball on top of yourself!",
            "Ви підриваєте вогняну кулю просто на собі!",
        )
    }

    /// C `zapyourself` of magic missiles; `resists` with `Antimagic`.
    pub fn missiles_at_yourself(resists: bool, locale: Locale) -> &'static str {
        match resists {
            true => pick(locale, "The missiles bounce!", "Стріли відскакують!"),
            false => pick(
                locale,
                "Idiot!  You've shot yourself!",
                "Бовдур!  Ви влучили в себе!",
            ),
        }
    }

    /// C `zapyourself`: a mummy wrapping takes the invisibility; `cloak` is
    /// its `yname`.
    pub fn itchy_under(feels: &str, cloak: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feels} rather itchy under {cloak}."),
            Locale::Uk => format!("{feels} свербіж під цим: {cloak}."),
        }
    }

    pub fn dont_feel_sleepy(locale: Locale) -> &'static str {
        pick(locale, "You don't feel sleepy!", "Вам не хочеться спати!")
    }

    /// C `zapyourself` of sleep: `ordinary` for a zap, not for a broken wand.
    pub fn sleep_hits_you(ordinary: bool, locale: Locale) -> &'static str {
        match ordinary {
            true => pick(
                locale,
                "The sleep ray hits you!",
                "Промінь сну влучає у вас!",
            ),
            false => pick(locale, "You fall asleep!", "Ви засинаєте!"),
        }
    }

    /// C `zapyourself` of death, for a hero that does not live.
    pub fn no_deader(wand: bool, locale: Locale) -> &'static str {
        match wand {
            true => pick(
                locale,
                "The wand shoots an apparently harmless beam at you.",
                "Паличка випускає у вас начебто нешкідливий промінь.",
            ),
            false => pick(
                locale,
                "You seem no deader than before.",
                "Здається, ви не мертвіші, ніж були.",
            ),
        }
    }

    /// C `zapyourself` of death: its two lines.
    pub fn irradiate_yourself(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => ["You irradiate yourself with pure energy!", "You die."],
            Locale::Uk => ["Ви опромінюєте себе чистою енергією!", "Ви помираєте."],
        }
    }

    /// C `zapyourself` of healing: `You_feel("%sbetter.")`.
    pub fn feel_better_by_spell(feels: &str, much: bool, locale: Locale) -> String {
        match (locale, much) {
            (Locale::En, true) => format!("{feels} much better."),
            (Locale::En, false) => format!("{feels} better."),
            (Locale::Uk, true) => format!("{feels}, що вам значно краще."),
            (Locale::Uk, false) => format!("{feels}, що вам краще."),
        }
    }

    /// C `lightdamage`: a gremlin in the light.
    pub fn light_hurts(badly: bool, locale: Locale) -> &'static str {
        match badly {
            true => pick(locale, "Ow, that light hurts!", "Ой, це світло пече!"),
            false => pick(locale, "Ow, that light hurts.", "Ой, це світло пече."),
        }
    }
}
