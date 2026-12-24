//! What the drawbridge does to those on it and under it (dbridge.c), card B1.

use crate::grammar::vtense;
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::{Locale, Messages};

/// What becomes of one who stands on the bridge or under its portcullis: C's
/// lines that start with `E_phrase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeFate {
    /// dbridge.c:601.
    CrushedUnderneath,
    /// dbridge.c:617.
    CrushedByPortcullis,
    /// dbridge.c:713; only of a monster.
    Behind,
    /// dbridge.c:733.
    FallsFromBridge,
    /// dbridge.c:744, a hallucinating hero's.
    DrinksUp { lava: bool },
    /// dbridge.c:747.
    FallsInto { lava: bool },
    /// dbridge.c:972.
    BlownApart,
    /// dbridge.c:994, a hallucinating hero's.
    IntoHeavyMetal,
    /// dbridge.c:997.
    HitByMetal,
}

impl BridgeFate {
    /// The verb C gives `E_phrase`, and the rest of the line.
    fn en(self) -> (&'static str, &'static str) {
        // not modelled: hliquid, a hallucinating hero's liquid, for "lava" (M7)
        match self {
            Self::CrushedUnderneath => ("are", "crushed underneath the drawbridge."),
            Self::CrushedByPortcullis => ("are", "crushed by the falling portcullis!"),
            Self::Behind => ("disappear", "behind the drawbridge."),
            Self::FallsFromBridge => ("fall", "from the bridge."),
            Self::DrinksUp { lava: true } => ("drink", "the lava and disappears."),
            Self::DrinksUp { lava: false } => ("drink", "the moat and disappears."),
            Self::FallsInto { lava: true } => ("fall", "into the lava."),
            Self::FallsInto { lava: false } => ("fall", "into the moat."),
            Self::BlownApart => ("are", "blown apart by flying debris."),
            Self::IntoHeavyMetal => ("get", "into some heavy metal!"),
            Self::HitByMetal => ("are", "hit by a huge chunk of metal!"),
        }
    }

    /// The line after the name of the hero, or of a monster.
    fn uk(self, is_u: bool) -> &'static str {
        match (self, is_u) {
            (Self::CrushedUnderneath, true) => "гинете під підйомним мостом.",
            (Self::CrushedUnderneath, false) => "гине під підйомним мостом.",
            (Self::CrushedByPortcullis, true) => "гинете під решіткою, що падає!",
            (Self::CrushedByPortcullis, false) => "гине під решіткою, що падає!",
            (Self::Behind, _) => "зникає за підйомним мостом.",
            (Self::FallsFromBridge, true) => "падаєте з мосту.",
            (Self::FallsFromBridge, false) => "падає з мосту.",
            (Self::DrinksUp { lava: true }, _) => "випиває лаву й зникає.",
            (Self::DrinksUp { lava: false }, _) => "випиває рів і зникає.",
            (Self::FallsInto { lava: true }, true) => "падаєте в лаву.",
            (Self::FallsInto { lava: true }, false) => "падає в лаву.",
            (Self::FallsInto { lava: false }, true) => "падаєте в рів.",
            (Self::FallsInto { lava: false }, false) => "падає в рів.",
            (Self::BlownApart, true) => "гинете від уламків, що розлітаються.",
            (Self::BlownApart, false) => "гине від уламків, що розлітаються.",
            (Self::IntoHeavyMetal, _) => "захоплюється важким металом!",
            (Self::HitByMetal, true) => "отримуєте удар величезним шматком металу!",
            (Self::HitByMetal, false) => "отримує удар величезним шматком металу!",
        }
    }
}

/// What the hero hears of a bridge she does not see move, or of who is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeSound {
    /// dbridge.c:621 and 1002.
    Crushing,
    /// dbridge.c:795.
    Raised,
    /// dbridge.c:818.
    Smashing,
    /// dbridge.c:857.
    Lowered,
}

impl Messages {
    /// C `E_phrase` and what follows it; `who` is `None` for the hero.
    // C: dbridge.c E_phrase
    pub fn bridge_fate(who: Option<&MonsterView>, fate: BridgeFate, locale: Locale) -> String {
        let (verb, rest) = fate.en();
        match (locale, who) {
            (Locale::En, None) => format!("You {verb} {rest}"),
            (Locale::En, Some(view)) => {
                format!("{} {} {rest}", monnam_cap(view, locale), vtense(None, verb))
            }
            (Locale::Uk, None) => format!("Ви {}", fate.uk(true)),
            (Locale::Uk, Some(view)) => {
                format!("{} {}", monnam_cap(view, locale), fate.uk(false))
            }
        }
    }

    /// `you` is the opening of `You_hear`.
    // C: dbridge.c do_entity, close_drawbridge, open_drawbridge, destroy_drawbridge
    pub fn bridge_sound(you: &str, sound: BridgeSound, locale: Locale) -> String {
        let what = match (locale, sound) {
            (Locale::En, BridgeSound::Crushing) => "a crushing sound.",
            (Locale::En, BridgeSound::Raised) => "chains rattling and gears turning.",
            (Locale::En, BridgeSound::Smashing) => "smashing and crushing.",
            (Locale::En, BridgeSound::Lowered) => "gears turning and chains rattling.",
            (Locale::Uk, BridgeSound::Crushing) => "хрускіт.",
            (Locale::Uk, BridgeSound::Raised) => "брязкіт ланцюгів і скрегіт шестерень.",
            (Locale::Uk, BridgeSound::Smashing) => "тріск і хрускіт.",
            (Locale::Uk, BridgeSound::Lowered) => "скрегіт шестерень і брязкіт ланцюгів.",
        };
        format!("{you} {what}")
    }

    /// `you` is the opening of `You_see`; `coming` towards the hero.
    // C: dbridge.c close_drawbridge, open_drawbridge
    pub fn bridge_moves(you: &str, up: bool, coming: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let way = if coming { "coming" } else { "going" };
                let to = if up { "up" } else { "down" };
                format!("{you} a drawbridge {way} {to}!")
            }
            Locale::Uk => {
                let what = match up {
                    true => "підйомний міст піднімається",
                    false => "підйомний міст опускається",
                };
                format!("{you}: {what}!")
            }
        }
    }

    /// `who` is `None` for the hero (C `e_nam`).
    // C: dbridge.c do_entity (572)
    pub fn bridge_passes_through(
        portcullis: bool,
        who: Option<&MonsterView>,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let what = if portcullis {
                    "portcullis"
                } else {
                    "drawbridge"
                };
                format!("The {what} passes through {}!", e_nam(who, locale))
            }
            Locale::Uk => {
                let what = match portcullis {
                    true => "Решітка проходить",
                    false => "Підйомний міст проходить",
                };
                format!("{what} крізь ціль: {}!", e_nam(who, locale))
            }
        }
    }

    /// `who` is `None` for the hero (C `e_nam`).
    // C: dbridge.c do_entity (581)
    pub fn portcullis_misses(who: Option<&MonsterView>, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The portcullis misses {}!", e_nam(who, locale)),
            Locale::Uk => format!("Решітка не влучає: {}!", e_nam(who, locale)),
        }
    }

    // C: dbridge.c do_entity (707)
    pub fn tumble_towards_portcullis(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You tumble towards the closed portcullis!",
            Locale::Uk => "Ви котитеся до закритої решітки!",
        }
    }

    /// `passes`: the hero passes walls.
    // C: dbridge.c do_entity (709, 711)
    pub fn at_the_portcullis(passes: bool, locale: Locale) -> &'static str {
        match (locale, passes) {
            (Locale::En, true) => "You pass through it!",
            (Locale::En, false) => "The drawbridge closes in...",
            (Locale::Uk, true) => "Ви проходите крізь неї!",
            (Locale::Uk, false) => "Підйомний міст змикається...",
        }
    }

    // C: dbridge.c e_died (425)
    pub fn force_teleports_you(hallucinating: bool, locale: Locale) -> &'static str {
        match (locale, hallucinating) {
            (Locale::En, true) => "A normal force teleports you away...",
            (Locale::En, false) => "A strange force teleports you away...",
            (Locale::Uk, true) => "Звичайна сила телепортує вас геть...",
            (Locale::Uk, false) => "Дивна сила телепортує вас геть...",
        }
    }

    /// `he` is `mhe`.
    // C: dbridge.c e_died (463)
    pub fn still_crushed(view: &MonsterView, he: &str, locale: Locale) -> String {
        let who = mon_nam(view, locale);
        match locale {
            Locale::En => format!("Unfortunately for {who}, {he} is still crushed."),
            Locale::Uk => format!("На жаль, {he} все одно гине: {who}."),
        }
    }

    /// `you_hear` is the opening of C `You_hear`.
    // C: zap.c bhito (2285)
    pub fn hears_crumbling(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} a crumbling sound."),
            Locale::Uk => format!("{you_hear} звук кришіння."),
        }
    }
}

/// C `e_nam(etmp)`.
// C: dbridge.c e_nam
fn e_nam(who: Option<&MonsterView>, locale: Locale) -> String {
    match (who, locale) {
        (Some(view), _) => mon_nam(view, locale),
        (None, Locale::En) => "you".into(),
        (None, Locale::Uk) => "ви".into(),
    }
}
