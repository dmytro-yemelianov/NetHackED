//! The lines of zap.c `zap_map` and `zap_updown`: what a zap does to the
//! place it comes to.

use nethacked_types::Locale;

use super::pick;
use crate::grammar::{an, the};
use crate::{t_explain, Messages};

/// How the hero knows of the trap door that striking makes a hole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shatters {
    Felt,
    New,
    Known,
}

impl Messages {
    /// C `zap_updown` of probing: up to the ceiling, or down beneath `surf`.
    pub fn probe_towards(up: bool, surf: &str, locale: Locale) -> String {
        match (locale, up) {
            (Locale::En, true) => format!("You probe towards the {surf}."),
            (Locale::En, false) => format!("You probe beneath {surf}."),
            (Locale::Uk, true) => format!("Ви зондуєте вгору: {}.", t_explain(surf, locale)),
            (Locale::Uk, false) => format!("Ви зондуєте внизу: {}.", t_explain(surf, locale)),
        }
    }

    pub fn probe_reveals_nothing(locale: Locale) -> &'static str {
        pick(
            locale,
            "Your probe reveals nothing.",
            "Ваше зондування нічого не виявляє.",
        )
    }

    /// C `zap_updown`: the stairs of the quest's home that stay shut.
    pub fn stairs_ripple(locale: Locale) -> &'static str {
        pick(
            locale,
            "The stairs seem to ripple momentarily.",
            "Сходи на мить начебто беруться брижами.",
        )
    }

    /// C `zap_updown` of striking, upwards.
    pub fn rock_dislodged(ceiling: &str, head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("A rock is dislodged from the {ceiling} and falls on your {head}.")
            }
            Locale::Uk => "Згори відламується камінь і падає вам на голову.".into(),
        }
    }

    pub fn trapdoor_shatters(how: Shatters, locale: Locale) -> &'static str {
        match how {
            Shatters::Felt => pick(
                locale,
                "Something beneath you shatters.",
                "Щось під вами розлітається на друзки.",
            ),
            Shatters::New => pick(
                locale,
                "There's a trapdoor beneath you; it shatters.",
                "Під вами люк; він розлітається на друзки.",
            ),
            Shatters::Known => pick(
                locale,
                "The trapdoor beneath you shatters.",
                "Люк під вами розлітається на друзки.",
            ),
        }
    }

    /// C `zap_updown` of locking over a hole she does not see.
    pub fn swirls_beneath(ice: bool, locale: Locale) -> &'static str {
        match ice {
            true => pick(
                locale,
                "Some frost swirls beneath you.",
                "Під вами кружляє іній.",
            ),
            false => pick(
                locale,
                "Some dust swirls beneath you.",
                "Під вами кружляє порох.",
            ),
        }
    }

    pub fn trapdoor_appears(locale: Locale) -> &'static str {
        pick(
            locale,
            "A trapdoor appears beneath you.",
            "Під вами з'являється люк.",
        )
    }

    /// C `zap_updown` of stone to flesh, upwards.
    pub fn blood_drips(face: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Blood drips on your {face}."),
            Locale::Uk => "Кров капає вам на обличчя.".into(),
        }
    }

    /// C `zap_updown` of stone to flesh, downwards; `feet` is
    /// `makeplural(body_part(FOOT))`.
    pub fn blood_pools(lava: bool, floats: bool, feet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = if lava { "boils" } else { "pools" };
                let at = if floats { "beneath" } else { "at" };
                format!("Blood {verb} {at} your {feet}.")
            }
            Locale::Uk => {
                let verb = if lava {
                    "кипить"
                } else {
                    "збирається калюжею"
                };
                let at = if floats {
                    "під вами"
                } else {
                    "біля ваших ніг"
                };
                format!("Кров {verb} {at}.")
            }
        }
    }

    /// C `zap_map` of stone to flesh on what is engraved.
    pub fn floor_smoother(hallu: bool, locale: Locale) -> &'static str {
        match hallu {
            true => pick(
                locale,
                "The floor runs like butter!",
                "Підлога тече, мов масло!",
            ),
            false => pick(
                locale,
                "The edges on the floor get smoother.",
                "Краї на підлозі стають гладшими.",
            ),
        }
    }

    pub fn probing_reveals_door(locale: Locale) -> &'static str {
        pick(
            locale,
            "Probing reveals a secret door.",
            "Зондування виявляє потаємні двері.",
        )
    }

    pub fn probing_exposes_corridor(locale: Locale) -> &'static str {
        pick(
            locale,
            "Probing exposes a secret corridor.",
            "Зондування відкриває потаємний хід.",
        )
    }

    /// C `zap_map` of probing: the trap it finds; `sure` is C's `use_the`.
    pub fn probing_finds_trap(trap: &str, sure: bool, locale: Locale) -> String {
        match (locale, sure) {
            (Locale::En, true) => format!("You find {}!", the(trap)),
            (Locale::En, false) => format!("You find {}.", an(trap)),
            (Locale::Uk, _) => {
                let end = if sure { '!' } else { '.' };
                format!("Ви знаходите {}{end}", t_explain(trap, locale))
            }
        }
    }
}
