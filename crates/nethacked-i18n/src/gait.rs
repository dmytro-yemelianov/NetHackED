//! How a monster moves and reels, as a verb (C mondata.c `locomotion`,
//! `stagger`).

use nethacked_types::Locale;

use crate::Messages;

/// The row of C's `locoverbs` tables that a monster's type picks (the sim
/// asks the type: `SimulationWorld` `monmove::gait`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    /// `levitate`.
    Floats,
    /// `flys`: a small one that flies.
    Flutters,
    /// `flyl`: a large one that flies.
    Flies,
    /// `slither`.
    Slithers,
    /// `ooze`.
    Oozes,
    /// `immobile`.
    Immobile,
    /// `crawl`.
    Crawls,
    /// None of them: the caller's own verb.
    Walks,
}

impl Messages {
    /// C `locomotion(ptr, def)`: the verb for how it moves, `def` for one
    /// that walks. It takes the case of `def`'s first letter. Ukrainian gives
    /// the third person ("пливе"), as its sentences need no `vtense`; its
    /// `def` is one too.
    // C: mondata.c locomotion
    pub fn locomotion(gait: Gait, def: &str, locale: Locale) -> String {
        let verb = match (locale, gait) {
            (_, Gait::Walks) => return def.to_string(),
            (Locale::En, Gait::Floats) => "float",
            (Locale::En, Gait::Flutters | Gait::Flies) => "fly",
            (Locale::En, Gait::Slithers) => "slither",
            (Locale::En, Gait::Oozes) => "ooze",
            (Locale::En, Gait::Immobile) => "wiggle",
            (Locale::En, Gait::Crawls) => "crawl",
            (Locale::Uk, Gait::Floats) => "пливе",
            (Locale::Uk, Gait::Flutters | Gait::Flies) => "летить",
            (Locale::Uk, Gait::Slithers) => "плазує",
            (Locale::Uk, Gait::Oozes) => "сочиться",
            (Locale::Uk, Gait::Immobile) => "звивається",
            (Locale::Uk, Gait::Crawls) => "повзе",
        };
        like(def, verb)
    }

    /// C `stagger(ptr, def)`: the verb for how it reels, `def` for one that
    /// walks. The case and the Ukrainian form are as in [`Self::locomotion`].
    // C: mondata.c stagger
    pub fn stagger(gait: Gait, def: &str, locale: Locale) -> String {
        let verb = match (locale, gait) {
            (_, Gait::Walks) => return def.to_string(),
            (Locale::En, Gait::Floats) => "wobble",
            (Locale::En, Gait::Flutters) => "flutter",
            (Locale::En, Gait::Flies) => "stagger",
            (Locale::En, Gait::Slithers | Gait::Crawls) => "falter",
            (Locale::En, Gait::Oozes) => "tremble",
            (Locale::En, Gait::Immobile) => "pulsate",
            (Locale::Uk, Gait::Floats) => "гойдається",
            (Locale::Uk, Gait::Flutters) => "тріпоче",
            (Locale::Uk, Gait::Flies) => "хитається",
            (Locale::Uk, Gait::Slithers | Gait::Crawls) => "похитується",
            (Locale::Uk, Gait::Oozes) => "тремтить",
            (Locale::Uk, Gait::Immobile) => "пульсує",
        };
        like(def, verb)
    }
}

/// `verb` with a capital when `def` has one (C `*def != highc(*def)`).
fn like(def: &str, verb: &str) -> String {
    if def.starts_with(char::is_lowercase) {
        verb.to_string()
    } else {
        crate::capitalize_first(verb)
    }
}
