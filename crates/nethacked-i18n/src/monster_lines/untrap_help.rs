//! The lines of a monster helped out of a pit, and of one let go by magic
//! (trap.c; M6a T4).

use nethacked_types::Locale;

use super::untrap::parts_uk;
use crate::{capitalize_first, t_explain, Messages};

/// What holds the hero that a magic opening lets go (C `openholdingtrap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetGoBy<'a> {
    /// "your anchor".
    Anchor,
    /// Lava, the ground or a trap by name; it is her own trap or not.
    Named(&'a str, bool),
}

/// The name of what let her go, in Ukrainian.
fn holder_uk(what: &str) -> String {
    match what {
        "molten lava" => "розплавлена лава".into(),
        "ground" => "земля".into(),
        trap => t_explain(trap, Locale::Uk),
    }
}

impl Messages {
    /// C `help_monster_out`: `pline("%s isn't trapped.", Monnam(mtmp))`.
    pub fn isnt_trapped(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} isn't trapped."),
            Locale::Uk => format!("{who} не в пастці."),
        }
    }

    /// C `help_monster_out`: it does not trust her.
    pub fn backs_away(arms: &str, who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("You try to reach out your {arms}, but {who} backs away skeptically.")
            }
            Locale::Uk => format!(
                "Ви простягаєте {}, але {who} недовірливо відступає.",
                parts_uk(arms)
            ),
        }
    }

    /// C `help_monster_out`: a cockatrice in her bare hands.
    pub fn grab_trapped_bare(species: &str, hands: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You grab the trapped {species} using your bare {hands}."),
            Locale::Uk => format!(
                "Ви хапаєте голіруч того, хто в пастці: {}.",
                crate::t_monster(species, locale)
            ),
        }
    }

    /// C `help_monster_out`: a failed grab.
    pub fn no_firm_grasp(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You try to grab {who}, but cannot get a firm grasp."),
            Locale::Uk => format!("Ви намагаєтеся вхопити, але не втримуєте: {who}."),
        }
    }

    /// C `help_monster_out`: `pline("%s awakens.")`, or "stirs".
    pub fn awakens_or_stirs(who: &str, stirs: bool, locale: Locale) -> String {
        match (locale, stirs) {
            (Locale::En, false) => format!("{who} awakens."),
            (Locale::En, true) => format!("{who} stirs."),
            (Locale::Uk, false) => format!("{who} прокидається."),
            (Locale::Uk, true) => format!("{who} ворушиться."),
        }
    }

    /// C `help_monster_out`: `You("reach out your %s and grab %s.")`.
    pub fn reach_out_and_grab(arms: &str, who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You reach out your {arms} and grab {who}."),
            Locale::Uk => format!("Ви простягаєте {} і хапаєте: {who}.", parts_uk(arms)),
        }
    }

    /// C `try_lift`: alone, or with what it carries.
    pub fn too_heavy_to_lift(who: &str, stuff: bool, locale: Locale) -> String {
        match (locale, stuff) {
            (Locale::En, true) => format!("{who} is carrying too much for you to lift."),
            (Locale::En, false) => format!("{who} is too heavy for you to lift."),
            (Locale::Uk, true) => format!("{who} несе забагато, вам не підняти."),
            (Locale::Uk, false) => format!("{who} має завелику вагу, вам не підняти."),
        }
    }

    /// C `try_lift`: it turns peaceful.
    pub fn nice_of_you_to_try(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} thinks it was nice of you to try."),
            Locale::Uk => format!("{who} цінує вашу спробу допомогти."),
        }
    }

    /// C `help_monster_out`: `You("pull %s out of the pit.")`.
    pub fn pull_out_of_the_pit(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You pull {who} out of the pit."),
            Locale::Uk => format!("Ви витягуєте з ями: {who}."),
        }
    }

    /// C `openholdingtrap` of the hero; `steed` is `y_monnam` of hers under
    /// an anchor, else `noit_Monnam`.
    pub fn hero_is_released(steed: Option<&str>, from: LetGoBy<'_>, locale: Locale) -> String {
        match (locale, from) {
            (Locale::En, LetGoBy::Anchor) => match steed {
                Some(steed) => format!("You and {steed} are released from your anchor."),
                None => "You are released from your anchor.".into(),
            },
            (Locale::En, LetGoBy::Named(what, yours)) => {
                let which = if yours { "your" } else { "the" };
                match steed {
                    Some(steed) => format!("{steed} is released from {which} {what}."),
                    None => format!("You are released from {which} {what}."),
                }
            }
            (Locale::Uk, LetGoBy::Anchor) => match steed {
                Some(steed) => format!("Ви та {steed} вільні від вашого якоря."),
                None => "Ви вільні від вашого якоря.".into(),
            },
            (Locale::Uk, LetGoBy::Named(what, _)) => {
                let what = holder_uk(what);
                match steed {
                    Some(steed) => format!("{steed} на волі, більше не тримає {what}."),
                    None => format!("Ви на волі, вас більше не тримає {what}."),
                }
            }
        }
    }

    /// C `openholdingtrap` of a monster, or of `Something`; `owner` is
    /// whether the hero made the trap, `None` when she has not seen it.
    pub fn mon_is_released(
        who: Option<&str>,
        owner: Option<bool>,
        trap: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let which = match owner {
                    Some(true) => "your",
                    Some(false) => "the",
                    None => "a",
                };
                let who = who.unwrap_or("Something");
                format!("{who} is released from {which} {trap}.")
            }
            Locale::Uk => {
                let who = who.unwrap_or("Щось");
                format!("{who} на волі, більше не тримає {}.", holder_uk(trap))
            }
        }
    }

    /// C `openholdingtrap`: an unseen monster's bear trap.
    pub fn bear_trap_opens(yours: bool, trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} {trap} opens.", if yours { "Your" } else { "The" }),
            Locale::Uk => format!("{} розкривається.", capitalize_first(&holder_uk(trap))),
        }
    }
}
