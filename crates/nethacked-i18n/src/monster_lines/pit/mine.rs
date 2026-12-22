//! The lines of a land mine, of the trigger of a rolling boulder and of the
//! vibrating square.

use nethacked_types::Locale;

use super::{a_your, your_uk};
use crate::grammar::{makeplural, s_suffix};
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::Messages;

/// C `mbodypart(mon, FOOT)` (polyself.c), without the "rear " that
/// `trapeffect_vibrating_square` takes off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MonFoot {
    Foot,
    Paw,
    Claw,
    Tentacle,
    Hoof,
    Beam,
    AnalFin,
    PosteriorSegment,
    Region,
    LowerAppendage,
    PseudopodRoot,
    LowerCurrent,
    Root,
}

impl MonFoot {
    fn en(self) -> &'static str {
        match self {
            Self::Foot => "foot",
            Self::Paw => "paw",
            Self::Claw => "claw",
            Self::Tentacle => "tentacle",
            Self::Hoof => "hoof",
            Self::Beam => "beam",
            Self::AnalFin => "anal fin",
            Self::PosteriorSegment => "posterior segment",
            Self::Region => "region",
            Self::LowerAppendage => "lower appendage",
            Self::PseudopodRoot => "pseudopod root",
            Self::LowerCurrent => "lower current",
            Self::Root => "root",
        }
    }
}

/// What is above the vibration: `None` for a monster without limbs or in the
/// air, else its feet.
pub type FootUnder = Option<MonFoot>;

impl Messages {
    /// C `trapeffect_landmine` (trap.c:2553): the hero floats above the
    /// trigger.
    pub fn mine_trigger_below(known: bool, yours: bool, locale: Locale) -> &'static str {
        match (locale, known, yours) {
            (Locale::En, true, true) => {
                "There is the trigger of your mine in a pile of soil below you."
            }
            (Locale::En, true, false) => "There is a trigger in a pile of soil below you.",
            (Locale::En, false, true) => {
                "You discover the trigger of your mine in a pile of soil below you."
            }
            (Locale::En, false, false) => "You discover a trigger in a pile of soil below you.",
            (Locale::Uk, true, true) => "Під вами в купці землі детонатор вашої міни.",
            (Locale::Uk, true, false) => "Під вами в купці землі якийсь детонатор.",
            (Locale::Uk, false, true) => {
                "Ви помічаєте під собою в купці землі детонатор вашої міни."
            }
            (Locale::Uk, false, false) => "Ви помічаєте під собою в купці землі детонатор.",
        }
    }

    /// C `trapeffect_landmine` (trap.c:2560): `known` is whose the mine is
    /// when she has seen it; `bungled` by a failed attempt to disarm it.
    pub fn mine_set_off(bungled: bool, known: Option<bool>, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = match known {
                    Some(yours) => format!("{} land mine", a_your(yours)),
                    None => "it".into(),
                };
                let who = match bungled {
                    true => "Your inept attempt sets",
                    false => "The air currents set",
                };
                format!("KAABLAMM!!!  {who} {what} off!")
            }
            Locale::Uk => {
                let what = known.map_or("її".into(), |yours| format!("{}міну", your_uk(yours)));
                match bungled {
                    true => format!("БАБАХ!!!  Ваша невміла спроба підриває {what}!"),
                    false => format!("БАБАХ!!!  Рух повітря підриває {what}!"),
                }
            }
        }
    }

    /// C `trapeffect_landmine` (trap.c:2576).
    pub fn you_trigger_a_mine(yours: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("KAABLAMM!!!  You triggered {} land mine!", a_your(yours)),
            Locale::Uk => format!("БАБАХ!!!  Ви підриваєте {}міну!", your_uk(yours)),
        }
    }

    /// C `trapeffect_landmine` (trap.c:2624).
    pub fn mine_trigger_below_mon(who: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(who, locale);
        match locale {
            Locale::En => format!("A trigger appears in a pile of soil below {who}."),
            Locale::Uk => format!("У купці землі з'являється детонатор; над ним {who}."),
        }
    }

    /// C `trapeffect_landmine` (trap.c:2633).
    pub fn air_sets_mine_off(known: bool, locale: Locale) -> &'static str {
        match (locale, known) {
            (Locale::En, true) => "The air currents set a land mine off!",
            (Locale::En, false) => "The air currents set it off!",
            (Locale::Uk, true) => "Рух повітря підриває міну!",
            (Locale::Uk, false) => "Рух повітря підриває її!",
        }
    }

    /// C `trapeffect_landmine` (trap.c:2638).
    pub fn mon_triggers_a_mine(
        who: &MonsterView,
        deaf: bool,
        yours: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!(
                "{}{who} triggers {} land mine!",
                if deaf { "" } else { "KAABLAMM!!!  " },
                a_your(yours)
            ),
            Locale::Uk => format!(
                "{}{who} підриває {}міну!",
                if deaf { "" } else { "БАБАХ!!!  " },
                your_uk(yours)
            ),
        }
    }

    /// C `trapeffect_landmine` (trap.c:2643), for a hero who is not deaf.
    pub fn explosion_in_the_distance(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Kaablamm!  You hear an explosion in the distance!",
            Locale::Uk => "Бабах!  Ви чуєте вибух удалині!",
        }
    }

    /// C `trapeffect_landmine` (trap.c:2664): `gn.nomovemsg`.
    pub fn explosion_awakens(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The explosion awakens you!",
            Locale::Uk => "Вас будить вибух!",
        }
    }

    /// C `blow_up_landmine` (trap.c:3203): the `fillmsg` of `liquid_flow`,
    /// where `%s` is the liquid.
    pub fn hole_fills_with(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The hole fills with %s!",
            Locale::Uk => "Яму заповнює %s!",
        }
    }

    /// C `trapeffect_rolling_boulder_trap` (trap.c:2683).
    pub fn you_trigger_a_boulder(deaf: bool, locale: Locale) -> &'static str {
        match (locale, deaf) {
            (Locale::En, false) => "Click!  You trigger a rolling boulder trap!",
            (Locale::En, true) => "You trigger a rolling boulder trap!",
            (Locale::Uk, false) => "Клац!  Ви зачіпаєте пастку з валуном!",
            (Locale::Uk, true) => "Ви зачіпаєте пастку з валуном!",
        }
    }

    /// C `trapeffect_rolling_boulder_trap` (trap.c:2691).
    pub fn no_boulder_released(known: bool, locale: Locale) -> &'static str {
        match (locale, known) {
            (Locale::En, true) => "No boulder was released.",
            (Locale::En, false) => "Fortunately for you, no boulder was released.",
            (Locale::Uk, true) => "Жоден валун не покотився.",
            (Locale::Uk, false) => "На ваше щастя, жоден валун не покотився.",
        }
    }

    /// C `trapeffect_rolling_boulder_trap` (trap.c:2706): `known` when the
    /// hero has seen the trap.
    pub fn mon_triggers_a_boulder(
        who: &MonsterView,
        deaf: bool,
        known: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(who, locale);
        let (click, verb, what) = match (locale, known) {
            (Locale::En, true) => ("Click!  ", "triggers", "a rolling boulder trap"),
            (Locale::En, false) => ("Click!  ", "triggers", "something"),
            (Locale::Uk, true) => ("Клац!  ", "зачіпає", "пастку з валуном"),
            (Locale::Uk, false) => ("Клац!  ", "зачіпає", "щось"),
        };
        format!("{}{who} {verb} {what}.", if deaf { "" } else { click })
    }

    /// C `trapeffect_vibrating_square` (trap.c:2771): `You_see`'s opening
    /// `you_see`.
    pub fn vibration_beneath(
        you_see: &str,
        who: &MonsterView,
        foot: FootUnder,
        locale: Locale,
    ) -> String {
        let who = mon_nam(who, locale);
        match (locale, foot) {
            (Locale::En, None) => format!("{you_see} a strange vibration beneath {who}."),
            (Locale::En, Some(foot)) => format!(
                "{you_see} a strange vibration beneath {} {}.",
                s_suffix(&who),
                makeplural(foot.en())
            ),
            (Locale::Uk, _) => format!("{you_see} дивну вібрацію там, де стоїть {who}."),
        }
    }

    /// C `trapeffect_vibrating_square` (trap.c:2775).
    pub fn ground_vibrates(you_see: &str, near: bool, locale: Locale) -> String {
        match (locale, near) {
            (Locale::En, true) => format!("{you_see} the ground vibrate nearby."),
            (Locale::En, false) => format!("{you_see} the ground vibrate in the distance."),
            (Locale::Uk, true) => format!("{you_see}, як поблизу вібрує земля."),
            (Locale::Uk, false) => format!("{you_see}, як удалині вібрує земля."),
        }
    }
}
