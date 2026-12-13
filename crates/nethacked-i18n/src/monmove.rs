//! What a monster says while it moves (C monmove.c).

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `m_move` (monmove.c:1833): a mail daemon that found the hero too late.
    // C: monmove.c m_move
    pub fn mail_is_late(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"I'm late!\"",
            Locale::Uk => "«Я запізнився!»",
        }
    }
}
