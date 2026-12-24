//! The lines of a wand that is broken: apply.c `do_break_wand`.

use nethacked_types::Locale;

use super::pick;
use crate::grammar::makeplural;
use crate::Messages;

impl Messages {
    /// `yname` is the wand's, with its owner.
    pub fn break_without_hands(yname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't break {yname} without hands!"),
            Locale::Uk => format!("Без рук ви не можете зламати {yname}!"),
        }
    }

    /// `hand` is C's `body_part(HAND)`.
    pub fn hands_are_occupied(hand: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {} are occupied!", makeplural(hand)),
            Locale::Uk => "Ваші руки зайняті!".into(),
        }
    }

    pub fn no_strength_to_break(yname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You don't have the strength to break {yname}!"),
            Locale::Uk => format!("Вам бракує сили зламати {yname}!"),
        }
    }

    /// C's question's prefix, and the name that fits when the wand's is too
    /// long.
    pub fn sure_to_break(locale: Locale) -> (&'static str, &'static str) {
        match locale {
            Locale::En => ("Are you really sure you want to break ", "the wand"),
            Locale::Uk => ("Ви справді хочете зламати ", "паличку"),
        }
    }

    /// `head` is C's `body_part(HEAD)`.
    pub fn breaks_in_two(yname: &str, head: &str, fragile: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = if fragile { "snap" } else { "break" };
                format!("Raising {yname} high above your {head}, you {verb} it in two!")
            }
            Locale::Uk => format!("Піднявши {yname} високо над собою, ви ламаєте навпіл!"),
        }
    }

    pub fn but_nothing_else_happens(locale: Locale) -> &'static str {
        pick(
            locale,
            "But nothing else happens...",
            "Але більше нічого не стається...",
        )
    }

    pub fn wall_of_force_smashes(locale: Locale) -> &'static str {
        pick(
            locale,
            "A wall of force smashes down around you!",
            "Стіна сили обвалюється довкола вас!",
        )
    }

    pub fn holes_quickly_filled(lava: bool, locale: Locale) -> &'static str {
        match lava {
            true => pick(
                locale,
                "Some holes are quickly filled with lava!",
                "Кілька дір швидко заповнює лава!",
            ),
            false => pick(
                locale,
                "Some holes are quickly filled with water!",
                "Кілька дір швидко заповнює вода!",
            ),
        }
    }
}
