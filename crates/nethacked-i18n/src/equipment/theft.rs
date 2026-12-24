//! Texts of a thief taking off what the hero wears (C steal.c
//! `worn_item_removal`).

use crate::{Locale, Messages};

impl Messages {
    /// C `worn_item_removal`'s object: `doname` with "a "/"an "/"the "
    /// turned into "your ", " (being worn)" and " (alternate weapon; not
    /// wielded)" dropped, and "(on left hand)" turned into "(from left
    /// hand)".
    pub fn stolen_worn_name(doname: &str, chain: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let your = if chain { "the" } else { "your" };
                let bare = ["the ", "an ", "a "]
                    .iter()
                    .find_map(|a| doname.strip_prefix(a))
                    .map_or_else(|| doname.to_string(), |rest| format!("{your} {rest}"));
                bare.replace(" (being worn)", "")
                    .replace(" (alternate weapon; not wielded)", "")
                    .replace(" (on left ", " (from left ")
                    .replace(" (on right ", " (from right ")
            }
            Locale::Uk => doname
                .replace(" (вдягнено)", "")
                .replace(" (запасна зброя; не в руках)", "")
                .replace(" (на лівій руці)", " (з лівої руки)")
                .replace(" (на правій руці)", " (з правої руки)"),
        }
    }

    /// C `worn_item_removal`: "%s %s %s." (`Some_Monnam`; "disarms" for a
    /// weapon slot, "removes" for an accessory, else "takes off"; the
    /// object from [`Messages::stolen_worn_name`]).
    pub fn mon_removes_worn(
        monnam: &str,
        weapon: bool,
        accessory: bool,
        obj: &str,
        locale: Locale,
    ) -> String {
        match (locale, weapon, accessory) {
            (Locale::En, true, _) => format!("{monnam} disarms {obj}."),
            (Locale::En, false, true) => format!("{monnam} removes {obj}."),
            (Locale::En, false, false) => format!("{monnam} takes off {obj}."),
            (Locale::Uk, true, _) => format!("{monnam} обеззброює вас: {obj}."),
            (Locale::Uk, false, _) => format!("{monnam} знімає з вас: {obj}."),
        }
    }
}
