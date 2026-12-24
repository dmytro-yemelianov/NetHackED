//! Texts of the gods (C pray.c): the gift that lands at the hero's feet and
//! the voice that comes with it.

use crate::grammar::vtense;
use crate::{capitalize_first, Locale, Messages};

pub mod glow;
pub mod offering;
pub mod prayer;
pub mod wrath;

/// C `godvoices[]` (pray.c:60).
const GODVOICES: [(&str, &str); 4] = [
    ("booms out", "гучно лунає"),
    ("thunders", "гримить"),
    ("rings out", "дзвенить"),
    ("booms", "лунає"),
];

impl Messages {
    /// What a god gives, for `at_your_feet`: its simple name (`None` for a
    /// hallucinating hero's "doodad") and the artifact's own name.
    // C: pray.c bestow_artifact
    pub fn divine_gift(simple: Option<&str>, named: &str, locale: Locale) -> String {
        let (doodad, word) = match locale {
            Locale::En => ("a doodad", "named"),
            Locale::Uk => ("якась дрібничка", "на ім'я"),
        };
        format!("{} {word} {named}", simple.unwrap_or(doodad))
    }

    /// C `at_your_feet(str)`; `what` is `None` for a blind hero, `feet` her `body_part(FOOT)`s.
    // C: pray.c at_your_feet
    pub fn at_your_feet(
        what: Option<&str>,
        levitating: bool,
        feet: &str,
        locale: Locale,
    ) -> String {
        match (locale, what) {
            (Locale::En, what) => {
                let verb = if what.is_some() { "appear" } else { "land" };
                let place = if levitating { "beneath" } else { "at" };
                let what = capitalize_first(what.unwrap_or("something"));
                let verb = vtense(Some(&what), verb);
                format!("{what} {verb} {place} your {feet}!")
            }
            (Locale::Uk, what) => {
                let place = if levitating {
                    "Під вашими ногами"
                } else {
                    "Біля ваших ніг"
                };
                match what {
                    Some(what) => format!("{place} з'являється {what}!"),
                    None => format!("{place} щось падає!"),
                }
            }
        }
    }

    /// C `godvoice(align, words)` with the `voice`th of its four verbs; the caller says the rest
    /// itself when there are no `words`.
    // C: pray.c godvoice
    pub fn godvoice(god: &str, voice: usize, words: Option<&str>, locale: Locale) -> String {
        let (en, uk) = GODVOICES[voice % GODVOICES.len()];
        let quoted = |open, close| words.map_or(String::new(), |w| format!("{open}{w}{close}"));
        match locale {
            Locale::En => format!("The voice of {god} {en}: {}", quoted('"', '"')),
            Locale::Uk => format!("Голос божества {god} {uk}: {}", quoted('«', '»')),
        }
    }

    /// The words that come with a gift (pray.c:1817).
    pub fn use_my_gift_wisely(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Use my gift wisely!",
            Locale::Uk => "Користуйся моїм даром мудро!",
        }
    }
}
