//! The questions and lines of the hero's instruments (music.c), card U1.

use crate::{Locale, Messages};

impl Messages {
    // C: music.c do_play_instrument
    pub fn improvise(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Improvise?",
            Locale::Uk => "Імпровізувати?",
        }
    }

    // C: music.c do_play_instrument
    pub fn play_the_passtune(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Play the passtune?",
            Locale::Uk => "Зіграти мелодію-пароль?",
        }
    }

    // C: music.c do_play_instrument
    pub fn what_tune(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What tune are you playing? [5 notes, A-G]",
            Locale::Uk => "Яку мелодію ви граєте? [5 нот, A-G]",
        }
    }
}
