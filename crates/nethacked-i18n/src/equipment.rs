//! Texts of wearing, taking off and the worn properties (the `sim` lane).

use crate::{Locale, Messages};

impl Messages {
    /// The engine's answer to a command whose rules are not built yet. An
    /// engine line, not C's; it goes when the command's slice lands.
    pub fn not_yet(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That command is not available yet.",
            Locale::Uk => "Ця команда ще недоступна.",
        }
    }
}
