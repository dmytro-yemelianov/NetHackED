//! What a crystal ball says (C `detect.c` `use_crystal_ball`).

use nethacked_types::Locale;

use crate::Messages;

/// How a ball turns on who looks into it, `rnd(4)` or `rnd(5)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallOops {
    TooMuch,
    Confuses,
    DamagesVision,
    AssaultsVision,
    ZapsMind,
    Explodes,
    /// A cancelled ball.
    Implodes,
}

impl BallOops {
    /// The verb of `Tobjnam`.
    pub fn verb(self) -> &'static str {
        match self {
            Self::TooMuch => "are",
            Self::Confuses => "confuse",
            Self::DamagesVision => "damage",
            Self::AssaultsVision => "assault",
            Self::ZapsMind => "zap",
            Self::Explodes => "explode",
            Self::Implodes => "implode",
        }
    }
}

/// A line of a ball without a word that changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrystalBallLine {
    FunkyHaze,
    GroovyGlobs,
    WhoaBabe,
    WhoaDude,
    SinisterLight,
    Kaleidoscope,
    MayLookFor,
    WhatDoYouLookFor,
    Unclear,
    Unaffected,
}

impl CrystalBallLine {
    // not modelled: hcolor's random color of a hallucination, for "ultraviolet"
    // (display RNG, M8)
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::FunkyHaze => (
                "All you see is funky ultraviolet haze.",
                "Ви бачите лише химерний ультрафіолетовий серпанок.",
            ),
            Self::GroovyGlobs => (
                "You grok some groovy globs of incandescent lava.",
                "Ви вловлюєте кльові краплі розжареної лави.",
            ),
            Self::WhoaBabe => (
                "Whoa!  Psychedelic colors, babe!",
                "Ого!  Психоделічні кольори, крихітко!",
            ),
            Self::WhoaDude => (
                "Whoa!  Psychedelic colors, dude!",
                "Ого!  Психоделічні кольори, чуваче!",
            ),
            Self::SinisterLight => (
                "The crystal pulses with sinister ultraviolet light!",
                "Кристал пульсує зловісним ультрафіолетовим світлом!",
            ),
            Self::Kaleidoscope => (
                "Oh wow... like a kaleidoscope!",
                "Ого... просто калейдоскоп!",
            ),
            Self::MayLookFor => (
                "You may look for an object, monster, or special map symbol.",
                "Ви можете шукати предмет, монстра або особливий символ мапи.",
            ),
            Self::WhatDoYouLookFor => ("What do you look for?", "Що ви шукаєте?"),
            Self::Unaffected => ("You are unaffected!", "На вас це не діє!"),
            Self::Unclear => ("The vision is unclear.", "Видіння нечітке."),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

/// What the hero sees in a ball, after "You see ".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallSight {
    Goldfish,
    Snowflakes,
    /// The Wizard of Yendor.
    WizardGazing,
}

/// The places of `level_detects[]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallPlace {
    Delphi,
    MedusasLair,
    Castle,
    WizardsTower,
}

/// How far `level_distance` says a level is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelDistance {
    FarAway,
    FarBelow,
    AwayBelow,
    Below,
    InTheDistance,
    JustBelow,
    FarAbove,
    AwayAbove,
    Above,
    JustAbove,
    Near,
}

impl LevelDistance {
    fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::FarAway => ("far away", "дуже далеко"),
            Self::FarBelow => ("far below", "далеко внизу"),
            Self::AwayBelow => ("away below you", "десь під вами"),
            Self::Below => ("below you", "під вами"),
            Self::InTheDistance => ("in the distance", "вдалині"),
            Self::JustBelow => ("just below", "просто внизу"),
            Self::FarAbove => ("far above", "далеко вгорі"),
            Self::AwayAbove => ("away above you", "десь над вами"),
            Self::Above => ("above you", "над вами"),
            Self::JustAbove => ("just above", "просто вгорі"),
            Self::Near => ("near you", "поруч із вами"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

impl Messages {
    /// `who` is C's `Tobjnam(obj, verb)`; bare in Ukrainian.
    pub fn ball_oops(who: &str, oops: BallOops, locale: Locale) -> String {
        let (en, uk) = match oops {
            BallOops::TooMuch => (" too much to comprehend!", " понад ваше розуміння!"),
            BallOops::Confuses => (" you!", " збиває вас з пантелику!"),
            BallOops::DamagesVision => (" your vision!", " шкодить вашому зору!"),
            BallOops::AssaultsVision => (" your vision.", " б'є вам у вічі."),
            BallOops::ZapsMind => (" your mind!", " вражає ваш розум!"),
            BallOops::Explodes => ("!", " вибухає!"),
            BallOops::Implodes => ("!", " провалюється в себе!"),
        };
        match locale {
            Locale::En => format!("{who}{en}"),
            Locale::Uk => format!("{who}{uk}"),
        }
    }

    /// C `use_crystal_ball`: `see` is "You see".
    pub fn ball_shows(see: &str, sight: BallSight, locale: Locale) -> String {
        let (en, uk) = match sight {
            BallSight::Goldfish => (
                "goldfish swimming above fluorescent rocks",
                "золотих рибок, що плавають над світними каменями",
            ),
            BallSight::Snowflakes => (
                "tiny snowflakes spinning around a miniature farmhouse",
                "крихітні сніжинки, що кружляють довкола мініатюрної ферми",
            ),
            BallSight::WizardGazing => (
                "the Wizard of Yendor gazing out at you",
                "Чарівника Єндора, що дивиться на вас",
            ),
        };
        match locale {
            Locale::En => format!("{see} {en}."),
            Locale::Uk => format!("{see} {uk}."),
        }
    }

    /// C `use_crystal_ball` (detect.c:1364): "You see Medusa's lair, far below."
    pub fn ball_place(see: &str, place: BallPlace, how: LevelDistance, locale: Locale) -> String {
        let (en, uk) = match place {
            BallPlace::Delphi => ("Delphi", "Дельфи"),
            BallPlace::MedusasLair => ("Medusa's lair", "лігво Медузи"),
            BallPlace::Castle => ("a castle", "замок"),
            BallPlace::WizardsTower => ("the Wizard of Yendor's tower", "вежу Чарівника Єндора"),
        };
        let place = match locale {
            Locale::En => en,
            Locale::Uk => uk,
        };
        format!("{see} {place}, {}.", how.text(locale))
    }

    /// C `use_crystal_ball` of a blind hero; `it` is `the(xname(obj))`.
    pub fn too_bad_cannot_see(it: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Too bad you can't see {it}."),
            Locale::Uk => format!("Шкода, що ви цього не бачите: {it}."),
        }
    }

    /// C `use_crystal_ball`: she looks.
    pub fn peer_into(it: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You peer into {it}..."),
            Locale::Uk => format!("Ви вдивляєтеся: {it}..."),
        }
    }
}
