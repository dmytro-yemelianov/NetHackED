//! The lines of the poisoned hero (C attrib.c `poisoned`, `poisontell`) in
//! both languages, ported by card Q2: the attacks' poison spoke English only.

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

impl Messages {
    /// C `poisoned` (attrib.c:334) of a missile, `name` as `xname` gives it:
    /// "The dart was poisoned!"; no "The" before a capital, "were" after a
    /// final 's'.
    pub fn missile_was_poisoned(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let upper = name.starts_with(|c: char| c.is_ascii_uppercase());
                let the = if upper { "" } else { "The " };
                let verb = if name.ends_with('s') { "were" } else { "was" };
                format!("{the}{name} {verb} poisoned!")
            }
            Locale::Uk => format!("{}: отрута!", capitalize_first(name)),
        }
    }

    /// C `poisoned` (attrib.c:341).
    pub fn poison_doesnt_affect_you(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The poison doesn't seem to affect you.",
            Locale::Uk => "Отрута, здається, на вас не діє.",
        }
    }

    /// C `poisontell` (attrib.c:294) of the attribute `typ` (`A_STR` 0 to
    /// `A_CHA` 5), `poiseff[]`; `fixed` when worn or wielded gear holds
    /// strength or constitution at its maximum ("innately weaker", "sick
    /// inside").
    pub fn poisontell(typ: usize, fixed: bool, exclaim: bool, locale: Locale) -> String {
        let (en, uk) = match (typ, fixed) {
            (0, false) => ("You feel weaker", "Ви слабшаєте"),
            (0, true) => (
                "You feel innately weaker",
                "Ви відчуваєте вроджену слабкість",
            ),
            (1, _) => ("Your brain is on fire", "Ваш мозок палає"),
            (2, _) => ("Your judgement is impaired", "Ваше судження затьмарене"),
            (3, _) => (
                "Your muscles won't obey you",
                "Ваші м'язи вас не слухаються",
            ),
            (4, false) => ("You feel very sick", "Вам дуже зле"),
            (4, true) => ("You feel sick inside", "Вам зле всередині"),
            _ => ("You break out in hives", "У вас висипає кропив'янка"),
        };
        let end = if exclaim { '!' } else { '.' };
        match locale {
            Locale::En => format!("{en}{end}"),
            Locale::Uk => format!("{uk}{end}"),
        }
    }
}
