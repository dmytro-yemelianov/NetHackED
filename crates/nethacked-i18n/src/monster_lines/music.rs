//! The questions and lines of the hero's instruments (music.c), card U1.

use crate::{Locale, Messages};

mod effects; // what the music does (C awaken_monsters to do_earthquake)
mod notes; // how it sounds (C do_improvisation)

pub use effects::{ShakenPlace, Topples};
pub use notes::{PlayMode, Riff};

/// The line of the locale.
fn pick(locale: Locale, en: impl Into<String>, uk: impl Into<String>) -> String {
    match locale {
        Locale::En => en.into(),
        Locale::Uk => uk.into(),
    }
}

/// C `plur(n)`.
fn plur(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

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

    // C: music.c do_play_instrument
    pub fn cant_play_under_water(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't play music underwater!",
            Locale::Uk => "Під водою не заграєш!",
        }
    }

    // C: music.c do_play_instrument
    pub fn incapable_of_playing(instr: &str, locale: Locale) -> String {
        pick(
            locale,
            format!("You are incapable of playing {instr}."),
            format!("Ви не здатні грати на цьому: {instr}."),
        )
    }

    /// The tune is played; `deaf` she feels it.
    // C: music.c do_play_instrument
    pub fn strange_sound(instr: &str, deaf: bool, locale: Locale) -> String {
        match deaf {
            false => pick(
                locale,
                format!("You extract a strange sound from {instr}!"),
                format!("Ви видобуваєте дивний звук: {instr}!"),
            ),
            true => pick(
                locale,
                format!("You can feel {instr} emitting vibrations."),
                format!("Ви відчуваєте вібрації: {instr}."),
            ),
        }
    }

    /// The bridge's lock answers a wrong tune; one of the counts is not 0.
    /// `you` is the opening of `You_hear`.
    // C: music.c do_play_instrument
    pub fn tumblers_and_gears(you: &str, tumblers: usize, gears: usize, locale: Locale) -> String {
        let (t, g) = (plur(tumblers), plur(gears));
        match (tumblers, gears) {
            (_, 0) => pick(
                locale,
                format!("{you} {tumblers} tumbler{t} click."),
                format!("{you}, як клацають засувки: {tumblers}."),
            ),
            (0, _) => pick(
                locale,
                format!("{you} {gears} gear{g} turn."),
                format!("{you}, як обертаються шестерні: {gears}."),
            ),
            _ => pick(
                locale,
                format!("{you} {tumblers} tumbler{t} click and {gears} gear{g} turn."),
                format!("{you}, як клацають засувки: {tumblers}, і обертаються шестерні: {gears}."),
            ),
        }
    }
}
