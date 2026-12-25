//! What `#invoke` tells (artifact.c) and what is told of the powers that end.

use crate::Messages;
use nethacked_types::Locale;

/// A line of `#invoke`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvokeLine {
    NothingSpecial,
    /// She pays for a tired artifact with her own energy.
    Drained,
    Better {
        slightly: bool,
    },
    ReEnergized,
    Disoriented,
    Portal {
        blind: bool,
    },
    Conflict(bool),
    Invisible {
        on: bool,
        halluc: bool,
    },
}

impl InvokeLine {
    /// `feel` is the opening of C's `You_feel`.
    // C: artifact.c arti_invoke
    pub fn text(self, feel: &str, locale: Locale) -> String {
        let en = locale == Locale::En;
        let rest = match self {
            Self::Portal { blind: false } => {
                return match locale {
                    Locale::En => "You are surrounded by a shimmering sphere!",
                    Locale::Uk => "Вас оточує мерехтлива сфера!",
                }
                .into()
            }
            Self::Invisible { on, halluc } => return invisible(on, halluc, locale).into(),
            Self::NothingSpecial if en => " a surge of power, but nothing seems to happen.",
            Self::NothingSpecial => " приплив сили, але, здається, нічого не відбувається.",
            Self::Drained if en => " drained...",
            Self::Drained => " виснаження...",
            Self::Better { slightly: false } if en => " better.",
            Self::Better { slightly: false } => ", що вам краще.",
            Self::Better { .. } if en => " slightly better.",
            Self::Better { .. } => ", що вам трохи краще.",
            Self::ReEnergized if en => " re-energized.",
            Self::ReEnergized => " новий приплив енергії.",
            Self::Disoriented if en => " very disoriented for a moment.",
            Self::Disoriented => " на мить повну втрату орієнтації.",
            Self::Portal { .. } if en => " weightless for a moment.",
            Self::Portal { .. } => " на мить невагомість.",
            Self::Conflict(true) if en => " like a rabble-rouser.",
            Self::Conflict(true) => " себе підбурювачем.",
            Self::Conflict(false) if en => " the tension decrease around you.",
            Self::Conflict(false) => ", як напруга навколо спадає.",
        };
        format!("{feel}{rest}")
    }
}

// C: part of artifact.c arti_invoke
fn invisible(on: bool, halluc: bool, locale: Locale) -> &'static str {
    match (locale, on, halluc) {
        (Locale::En, true, true) => "Your body takes on a normal transparency...",
        (Locale::En, true, false) => "Your body takes on a strange transparency...",
        (Locale::En, false, _) => "Your body seems to unfade...",
        (Locale::Uk, true, true) => "Ваше тіло набуває звичайної прозорості...",
        (Locale::Uk, true, false) => "Ваше тіло набуває дивної прозорості...",
        (Locale::Uk, false, _) => "Ваше тіло, здається, знову стає видимим...",
    }
}

impl Messages {
    /// `name` is C's `the(xname(obj))`; `feel` is the opening of `You_feel`.
    // C: artifact.c arti_invoke
    pub fn artifact_ignores_you(feel: &str, name: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, false) => format!("{feel} that {name} is ignoring you."),
            (Locale::En, true) => format!("{feel} that {name} are ignoring you."),
            (Locale::Uk, false) => format!("{feel}, що {name} не зважає на вас."),
            (Locale::Uk, true) => format!("{feel}, що {name} не зважають на вас."),
        }
    }

    /// `arrows` is C's `aobjnam(otmp, "fall")`.
    // C: artifact.c invoke_create_ammo
    pub fn suddenly_fall_out(arrows: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Suddenly {arrows} out."),
            Locale::Uk => format!("Раптом {arrows} назовні."),
        }
    }

    /// How many demons vanished, and how many of them stayed.
    // C: artifact.c invoke_banish
    pub fn demons_disappear(vanished: usize, stayed: usize, locale: Locale) -> String {
        let (one, most) = (vanished == 1, vanished > stayed);
        match locale {
            Locale::En => {
                let who = match (stayed, most) {
                    (0, _) => "The",
                    (_, true) => "Most of the",
                    (_, false) => "Some of the",
                };
                let what = if one {
                    "demon disappears"
                } else {
                    "demons disappear"
                };
                format!("{who} {what} in a cloud of brimstone!")
            }
            Locale::Uk => match (stayed, one, most) {
                (0, true, _) => "Демон зникає в хмарі сірки!",
                (0, false, _) => "Демони зникають у хмарі сірки!",
                (_, _, true) => "Більшість демонів зникає в хмарі сірки!",
                (_, _, false) => "Дехто з демонів зникає в хмарі сірки!",
            }
            .into(),
        }
    }

    // C: artifact.c invoke_blinding_ray
    pub fn it_is_lit_here_now(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It is lit here now.",
            Locale::Uk => "Тепер тут світло.",
        }
    }

    /// What a hostile player monster answers in the endgame.
    // C: mplayer.c mplayer_talk
    pub fn mplayer_talk(same_class: bool, n: usize, locale: Locale) -> String {
        const SAME: [(&str, &str); 3] = [
            (
                "I can't win, and neither will you!",
                "Мені не перемогти, але й тобі теж!",
            ),
            (
                "You don't deserve to win!",
                "Ти не заслуговуєш на перемогу!",
            ),
            (
                "Mine should be the honor, not yours!",
                "Ця честь має бути моєю, а не твоєю!",
            ),
        ];
        const OTHER: [(&str, &str); 3] = [
            (
                "The low-life wants to talk, eh?",
                "Нікчема хоче побалакати, га?",
            ),
            ("Fight, scum!", "Бийся, покидьку!"),
            ("Here is what I have to say!", "Ось що я маю сказати!"),
        ];
        let (en, uk) = if same_class { SAME[n] } else { OTHER[n] };
        match locale {
            Locale::En => format!("Talk? -- {en}"),
            Locale::Uk => format!("Балакати? -- {uk}"),
        }
    }
}
