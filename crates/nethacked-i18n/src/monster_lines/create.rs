//! A new monster that the hero sees (C makemon.c `makemon`).

use nethacked_types::Locale;

use crate::grammar::vtense;
use crate::{an, capitalize_first, makeplural, tn, Messages};

/// How near to the hero a new monster stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Near {
    /// C `next2u`.
    NextToYou,
    /// Within a bolt's reach (C `BOLT_LIM`).
    CloseBy,
    Far,
}

impl Messages {
    /// makemon.c:1492: "A jackal suddenly appears next to you!". `what` is
    /// the monster, or what it is disguised as, with its article; `sudden` is
    /// C's `exclaim`.
    // C: makemon.c makemon
    pub fn monster_appears(
        what: &str,
        plural: bool,
        sudden: bool,
        near: Near,
        locale: Locale,
    ) -> String {
        let end = if sudden { '!' } else { '.' };
        let name = capitalize_first(what);
        match locale {
            Locale::En => {
                let suddenly = if sudden { " suddenly" } else { "" };
                let near = match near {
                    Near::NextToYou => " next to you",
                    Near::CloseBy => " close by",
                    Near::Far => "",
                };
                let appears = vtense(Some(&name), "appear");
                format!("{name}{suddenly} {appears}{near}{end}")
            }
            Locale::Uk => {
                let suddenly = if sudden { " раптом" } else { "" };
                let near = match near {
                    Near::NextToYou => " поруч із вами",
                    Near::CloseBy => " неподалік",
                    Near::Far => "",
                };
                // C vtense: "'what' might be 'gold pieces' so need plural verb"
                let appears = if plural {
                    "з'являються"
                } else {
                    "з'являється"
                };
                format!("{name}{suddenly} {appears}{near}{end}")
            }
        }
    }

    /// read.c:3011: "Sent in some jackals." or "Sent in a jackal.", by a
    /// cursed scroll of genocide.
    // C: read.c do_genocide
    pub fn sent_in(what: &str, several: bool, locale: Locale) -> String {
        match (locale, several) {
            (Locale::En, true) => format!("Sent in some {}.", makeplural(what)),
            (Locale::En, false) => format!("Sent in {}.", an(what)),
            (Locale::Uk, true) => format!("Прислано кілька таких: {}.", tn(what, locale)),
            (Locale::Uk, false) => format!("Прислано: {}.", tn(what, locale)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_of_a_new_monster() {
        let en = |what: &str, sudden, near| {
            Messages::monster_appears(what, false, sudden, near, Locale::En)
        };
        assert_eq!(
            en("a jackal", true, Near::NextToYou),
            "A jackal suddenly appears next to you!"
        );
        assert_eq!(en("a newt", true, Near::Far), "A newt suddenly appears!");
        // wizgenesis has no exclamation; "gold pieces" take the plural verb
        assert_eq!(
            en("gold pieces", false, Near::CloseBy),
            "Gold pieces appear close by."
        );
        assert_eq!(
            Messages::monster_appears("шакал", false, true, Near::CloseBy, Locale::Uk),
            "Шакал раптом з'являється неподалік!"
        );
        // makemon.c:1493: a mimic that plays at gold is "gold pieces", a plural subject
        // (the flag of `mimic_object`, not the name: any plural name takes the plural verb)
        let gold =
            Messages::monster_appears("золоті монети", true, false, Near::CloseBy, Locale::Uk);
        assert_eq!(gold, "Золоті монети з'являються неподалік.");
        let boots = Messages::monster_appears("чоботи", true, true, Near::Far, Locale::Uk);
        assert_eq!(boots, "Чоботи раптом з'являються!");
        // the coins' own name with the flag off is not plural: the flag decides
        let one = Messages::monster_appears("монета", false, false, Near::Far, Locale::Uk);
        assert_eq!(one, "Монета з'являється.");
    }

    #[test]
    fn the_line_of_those_sent_in() {
        let en = |what: &str, several| Messages::sent_in(what, several, Locale::En);
        assert_eq!(en("wolf", true), "Sent in some wolves.");
        assert_eq!(en("owlbear", false), "Sent in an owlbear.");
    }
}
