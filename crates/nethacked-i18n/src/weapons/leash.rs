//! The lines about a leash tied to a pet.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `canletgo` (do.c:702): a leash tied to a pet.
    pub fn leash_tied(hand: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The leash is tied around your {hand}."),
            Locale::Uk => "Повідець обвʼязано навколо вашої руки.".into(),
        }
    }

    /// C `in_container` (pickup.c:2592): `tobj` is `Tobjnam(obj, "are")`.
    pub fn attached_to_your_pet(tobj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{tobj} attached to your pet."),
            Locale::Uk => format!("{tobj} прив\u{2bc}язаний до вашого улюбленця."),
        }
    }
}
