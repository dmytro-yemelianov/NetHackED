//! The lines of C do_wear.c `disintegrate_arm` (card Q2, F191): the worn
//! armor that a disintegration breath turns to dust.

use nethacked_types::Locale;

use crate::equipment::wear_word_uk;
use crate::grammar::vtense;
use crate::{capitalize_first, Messages};

/// The worn armor `disintegrate_arm` destroys, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmorDust {
    /// "Your cloak crumbles and turns to dust!"
    Cloak,
    /// "Your suit turns to dust and falls to the floor!"
    Suit,
    /// "Your shirt crumbles into tiny threads and falls apart!"
    Shirt,
    /// "Your helm turns to dust and is blown away!"
    Helm,
    /// "Your gloves vanish!"
    Gloves,
    /// "Your boots disintegrate!"
    Boots,
    /// "Your shield crumbles away!"
    Shield,
}

impl Messages {
    /// C `disintegrate_arm`'s `urgent_pline` (do_wear.c:3215-3243) for the
    /// armor `what` of simple name `name`; `surface` is C `surface(u.ux,
    /// u.uy)`, where a suit falls.
    pub fn armor_turns_to_dust(
        what: ArmorDust,
        name: &str,
        surface: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => match what {
                ArmorDust::Cloak => format!("Your {name} crumbles and turns to dust!"),
                ArmorDust::Suit => format!(
                    "Your {name} {} to dust and {} to the {surface}!",
                    vtense(Some(name), "turn"),
                    vtense(Some(name), "fall")
                ),
                ArmorDust::Shirt => {
                    format!("Your {name} crumbles into tiny threads and falls apart!")
                }
                ArmorDust::Helm => format!("Your {name} turns to dust and is blown away!"),
                ArmorDust::Gloves => format!("Your {name} vanish!"),
                ArmorDust::Boots => format!("Your {name} disintegrate!"),
                ArmorDust::Shield => format!("Your {name} crumbles away!"),
            },
            Locale::Uk => {
                let n = capitalize_first(wear_word_uk(name));
                let plural = vtense(Some(name), "turn") == "turn";
                match what {
                    ArmorDust::Cloak => format!("{n} розсипається на порох!"),
                    ArmorDust::Suit if plural => {
                        format!("{n} перетворюються на порох і падають додолу!")
                    }
                    ArmorDust::Suit => format!("{n} перетворюється на порох і падає додолу!"),
                    ArmorDust::Shirt => format!("{n} розлазиться на тонкі нитки!"),
                    ArmorDust::Helm => {
                        format!("{n} перетворюється на порох, і його розвіює вітер!")
                    }
                    ArmorDust::Gloves => format!("{n} зникають!"),
                    ArmorDust::Boots => format!("{n} розсипаються!"),
                    ArmorDust::Shield => format!("{n} розсипається!"),
                }
            }
        }
    }
}
