//! What a beam of digging says (dig.c `zap_dig`).

use crate::hero::ceiling_uk;
use crate::monster_lines::zap::pick;
use crate::{Locale, Messages};

use super::reach_uk;

impl Messages {
    /// C `zap_dig` on stairs, or on a `ladder`.
    pub fn beam_bounces(ladder: bool, ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = if ladder { "ladder" } else { "stairs" };
                format!("The beam bounces off the {what} and hits the {ceiling}.")
            }
            Locale::Uk => {
                let what = if ladder {
                    "драбини"
                } else {
                    "сходів"
                };
                format!(
                    "Промінь відбивається від {what} й б'є в {}.",
                    ceiling_uk(ceiling)
                )
            }
        }
    }

    /// C `zap_dig` upwards.
    pub fn loosen_a_rock(ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You loosen a rock from the {ceiling}."),
            Locale::Uk => format!("Ви відколюєте камінь від {}.", reach_uk(ceiling)),
        }
    }

    /// C `zap_dig` upwards: the rock comes down.
    pub fn falls_on_your_head(head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("It falls on your {head}!"),
            Locale::Uk => "Він падає вам на голову!".into(),
        }
    }

    pub fn door_is_razed(locale: Locale) -> &'static str {
        pick(locale, "The door is razed!", "Двері знесено!")
    }

    /// C `zap_dig` on a level of mazes: a `wall`, a `tree` or rock that is
    /// not to be dug.
    pub fn beam_is_resisted(wall: bool, tree: bool, locale: Locale) -> &'static str {
        if wall {
            pick(
                locale,
                "The wall glows then fades.",
                "Стіна спалахує й гасне.",
            )
        } else if tree {
            pick(
                locale,
                "The tree shudders but is unharmed.",
                "Дерево здригається, але лишається неушкодженим.",
            )
        } else {
            pick(
                locale,
                "The rock glows then fades.",
                "Скеля спалахує й гасне.",
            )
        }
    }
}
