//! What a potion tells as its effect works: C `potion.c` `peffect_*` and
//! `ghost_from_bottle`.
//!
//! Not modelled: `rndmonnam` for the ghost when hallucinating (M8).

use nethacked_types::Locale;

use crate::equipment::surface_onto_uk;
use crate::grammar::makeplural;
use crate::objnam::fruitname;
use crate::Messages;

/// A line of a potion without a word that changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuaffLine {
    /// `ghost_from_bottle`, no ghost came.
    BottleEmpty,
    /// `ghost_from_bottle` of a blind hero.
    SomethingEmerges,
    /// `ghost_from_bottle`.
    GhostEmerges,
    /// `peffect_hallucination`.
    PerceiveYourself,
    /// `peffect_hallucination`, after the enlightenment.
    AwarenessNormal,
    /// `peffect_booze`, cursed.
    PassOut,
    /// `gn.nomovemsg` of `peffect_booze`.
    AwakeWithHeadache,
    /// `peffect_see_invisible` of an invisible hero.
    ThroughYourselfButVisible,
    /// `peffect_paralysis`, floating.
    MotionlesslySuspended,
    /// `peffect_sleeping`.
    SuddenlyFallAsleep,
    /// `peffect_sickness` of a Healer.
    Immunized,
    /// `peffect_sickness` of a hallucinating hero.
    BackToYourSenses,
    /// `peffect_confusion`; `TrippyFeeling` when hallucinating.
    WhereAmI,
    /// `peffect_confusion`.
    TrippyFeeling,
    /// `peffect_gain_energy`.
    MagicalEnergies,
}

impl QuaffLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::BottleEmpty => (
                "This bottle turns out to be empty.",
                "Ця пляшка виявляється порожньою.",
            ),
            Self::SomethingEmerges => (
                "As you open the bottle, something emerges.",
                "Щойно ви відкорковуєте пляшку, щось виходить із неї.",
            ),
            Self::GhostEmerges => (
                "As you open the bottle, an enormous ghost emerges!",
                "Щойно ви відкорковуєте пляшку, із неї виходить величезний привид!",
            ),
            Self::PerceiveYourself => ("You perceive yourself...", "Ви сприймаєте себе..."),
            Self::AwarenessNormal => (
                "Your awareness re-normalizes.",
                "Ваша свідомість повертається до норми.",
            ),
            Self::PassOut => ("You pass out.", "Ви непритомнієте."),
            Self::AwakeWithHeadache => (
                "You awake with a headache.",
                "Ви прокидаєтеся з головним болем.",
            ),
            Self::ThroughYourselfButVisible => (
                "You can see through yourself, but you are visible!",
                "Ви бачите крізь себе, але ви видимі!",
            ),
            Self::MotionlesslySuspended => {
                ("You are motionlessly suspended.", "Ви нерухомо зависаєте.")
            }
            Self::SuddenlyFallAsleep => ("You suddenly fall asleep!", "Ви раптово засинаєте!"),
            Self::Immunized => (
                "Fortunately, you have been immunized.",
                "На щастя, ви маєте імунітет.",
            ),
            Self::BackToYourSenses => (
                "You are shocked back to your senses!",
                "Від потрясіння ви приходите до тями!",
            ),
            Self::WhereAmI => ("Huh, What?  Where am I?", "Га, що?  Де я?"),
            Self::TrippyFeeling => ("What a trippy feeling!", "Яке дивовижне відчуття!"),
            Self::MagicalEnergies => (
                "Magical energies course through your body.",
                "Магічна енергія струменить вашим тілом.",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

impl Messages {
    /// C `peffect_full_healing`, or of a cursed potion `peffect_gain_energy`
    /// (potion.c); `feels` is the opening of `You_feel`.
    pub fn healed_or_lackluster(feels: &str, healed: bool, locale: Locale) -> String {
        match (locale, healed) {
            (Locale::En, true) => format!("{feels} completely healed."),
            (Locale::En, false) => format!("{feels} lackluster."),
            (Locale::Uk, true) => format!("{feels}, що цілком зцілилися."),
            (Locale::Uk, false) => format!("{feels}, що змарніли."),
        }
    }

    /// C `peffect_paralysis` (potion.c): "Your feet are frozen to the floor!"
    pub fn feet_are_frozen(foot: &str, surface: &str, locale: Locale) -> String {
        let feet = makeplural(foot);
        match locale {
            Locale::En => format!("Your {feet} are frozen to the {surface}!"),
            Locale::Uk => {
                let feet = if feet == "feet" {
                    "ноги"
                } else {
                    "кінцівки"
                };
                format!("Ваші {feet} наче вмерзають у {}!", surface_onto_uk(surface))
            }
        }
    }

    /// C `peffect_sickness` (potion.c): what the potion was, when it did not
    /// harm her much; `stale` for a blessed one.
    pub fn in_fact_it_was(stale: bool, locale: Locale) -> String {
        let juice = fruitname(true);
        match (locale, stale) {
            (Locale::En, true) => format!("(But in fact it was mildly stale {juice}.)"),
            (Locale::En, false) => {
                format!("(But in fact it was biologically contaminated {juice}.)")
            }
            (Locale::Uk, _) => {
                let juice = crate::t_item(&juice, Locale::Uk);
                let how = match stale {
                    true => "трохи несвіжий",
                    false => "біологічно забруднений",
                };
                format!("(Та насправді це був {how} {juice}.)")
            }
        }
    }
}
