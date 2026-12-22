//! What falls onto a square: C do.c `boulder_hits_pool` and `flooreffects`.

use nethacked_types::Locale;

use super::WaterPlace;
use crate::grammar::{otense, vtense};
use crate::Messages;

/// What a boulder that lands fills (C `ttyp` in `flooreffects`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoulderPlugs {
    /// `TRAPDOOR`; one the hero has not seen is triggered first.
    TrapDoor { unseen: bool },
    /// `HOLE`.
    Hole,
    /// A pit.
    Pit,
}

impl Messages {
    /// C `boulder_hits_pool` (do.c:113): the hero pushes `the_boulder`.
    pub fn you_push_into(the_boulder: &str, what: WaterPlace, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You push {the_boulder} into the {}.", what.en()),
            Locale::Uk => format!("Ви зіштовхуєте {the_boulder} у {}.", what.acc()),
        }
    }

    /// C `boulder_hits_pool` (do.c:123).
    pub fn large_splash(
        the_boulder: &str,
        fills: bool,
        what: WaterPlace,
        locale: Locale,
    ) -> String {
        let en = if fills { "fills" } else { "falls into" };
        match locale {
            Locale::En => format!(
                "There is a large splash as {the_boulder} {en} the {}.",
                what.en()
            ),
            Locale::Uk if fills => {
                format!("Гучний сплеск: {the_boulder} заповнює {}.", what.acc())
            }
            Locale::Uk => format!("Гучний сплеск: {the_boulder} падає у {}.", what.acc()),
        }
    }

    /// C `boulder_hits_pool` (do.c:132), after the opening of `You_hear`.
    pub fn hears_splash(you_hear: &str, lava: bool, locale: Locale) -> String {
        match (locale, lava) {
            (Locale::En, true) => format!("{you_hear} a sizzling splash."),
            (Locale::En, false) => format!("{you_hear} a splash."),
            (Locale::Uk, true) => format!("{you_hear} шиплячий сплеск."),
            (Locale::Uk, false) => format!("{you_hear} сплеск."),
        }
    }

    /// C `boulder_hits_pool` (do.c:144).
    pub fn hit_by_molten_lava(resists: bool, locale: Locale) -> &'static str {
        match (locale, resists) {
            (Locale::En, true) => "You are hit by molten lava.",
            (Locale::En, false) => "You are hit by molten lava!",
            (Locale::Uk, true) => "На вас потрапляє розплавлена лава.",
            (Locale::Uk, false) => "На вас потрапляє розплавлена лава!",
        }
    }

    /// C `flooreffects` (do.c:205): `verb` is the caller's "fall" or "drop".
    pub fn boulder_into_pit(blind: bool, verb: &str, with_you: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} boulder {} into the pit{}.",
                if blind { "A" } else { "The" },
                vtense(None, verb),
                if with_you { " with you" } else { "" }
            ),
            Locale::Uk if with_you => "Валун падає в яму разом із вами.".into(),
            Locale::Uk => "Валун падає в яму.".into(),
        }
    }

    /// C `flooreffects` (do.c:266).
    pub fn boulder_plugs(what: BoulderPlugs, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, BoulderPlugs::TrapDoor { unseen: true }) => {
                "The boulder triggers and plugs a trap door."
            }
            (Locale::En, BoulderPlugs::TrapDoor { unseen: false }) => {
                "The boulder plugs a trap door."
            }
            (Locale::En, BoulderPlugs::Hole) => "The boulder plugs a hole.",
            (Locale::En, BoulderPlugs::Pit) => "The boulder fills a pit.",
            (Locale::Uk, BoulderPlugs::TrapDoor { unseen: true }) => {
                "Валун відкриває люк і затуляє його."
            }
            (Locale::Uk, BoulderPlugs::TrapDoor { unseen: false }) => "Валун затуляє люк.",
            (Locale::Uk, BoulderPlugs::Hole) => "Валун затуляє діру.",
            (Locale::Uk, BoulderPlugs::Pit) => "Валун заповнює яму.",
        }
    }

    /// C `flooreffects` (do.c:262, :274), after the opening of `You_hear`:
    /// the crash beneath the hero, or a boulder elsewhere.
    pub fn hears_boulder(you_hear: &str, beneath: bool, verb: &str, locale: Locale) -> String {
        match (locale, beneath) {
            (Locale::En, true) => format!("{you_hear} a CRASH! beneath you."),
            (Locale::En, false) => format!("{you_hear} a boulder {verb}."),
            (Locale::Uk, true) => format!("{you_hear} ГУРКІТ під собою."),
            (Locale::Uk, false) => format!("{you_hear}, як падає валун."),
        }
    }

    /// C `flooreffects` (do.c:312), after the opening of `You_hear`.
    pub fn hears_tumble(you_hear: &str, the_obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} {the_obj} tumble downwards."),
            Locale::Uk => format!("{you_hear}: {the_obj} котиться вниз."),
        }
    }

    /// C `flooreffects` (do.c:314): `tumbles` is `Tobjnam(obj, "tumble")`.
    pub fn tumbles_into_pit(tumbles: &str, yours: bool, locale: Locale) -> String {
        match (locale, yours) {
            (Locale::En, true) => format!("{tumbles} into your pit."),
            (Locale::En, false) => format!("{tumbles} into the pit."),
            (Locale::Uk, true) => format!("{tumbles} у вашу яму."),
            (Locale::Uk, false) => format!("{tumbles} у яму."),
        }
    }

    /// C `flooreffects` (do.c:354): `heats` is `Tobjnam(obj, "heat")`.
    pub fn heats_up(heats: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, true) => format!("{heats} up as they hit the hot ground."),
            (Locale::En, false) => format!("{heats} up as it hits the hot ground."),
            (Locale::Uk, _) => format!("{heats} від гарячої землі."),
        }
    }

    /// The verb of [`Self::heats_up`] and of [`Self::tumbles_into_pit`].
    pub fn verb_of_falling(heat: bool, plural: bool, locale: Locale) -> &'static str {
        match (locale, heat, plural) {
            (Locale::En, true, _) => "heat",
            (Locale::En, false, _) => "tumble",
            (Locale::Uk, true, true) => "нагріваються",
            (Locale::Uk, true, false) => "нагрівається",
            (Locale::Uk, false, true) => "котяться",
            (Locale::Uk, false, false) => "котиться",
        }
    }

    /// C `flooreffects` (do.c:368).
    pub fn shatters_from_heat(plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, _) => {
                let it = if plural { "They" } else { "It" };
                format!("{it} {} from the heat!", otense(plural, "shatter"))
            }
            (Locale::Uk, true) => "Вони розбиваються від жару!".into(),
            (Locale::Uk, false) => "Воно розбивається від жару!".into(),
        }
    }

    /// C `flooreffects` (do.c:371), after the opening of `You_hear`.
    pub fn hears_shattering(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} a shattering noise."),
            Locale::Uk => format!("{you_hear} дзвін скла."),
        }
    }
}
