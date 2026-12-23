//! The hero in water or in lava: C trap.c `drown` and `lava_effects`,
//! hack.c `swim_move_danger`; zap.c `zap_over_floor` on a liquid.

use nethacked_types::Locale;

use super::WaterPlace;
use crate::grammar::cap_an;
use crate::{capitalize_first, Messages};

impl Messages {
    /// C `drown` (trap.c:5078): `safe` when she can live there.
    pub fn you_fall_into(plunge: bool, what: WaterPlace, safe: bool, locale: Locale) -> String {
        let end = if safe { '.' } else { '!' };
        match (locale, plunge) {
            (Locale::En, true) => format!("You plunge into the {}{end}", what.en()),
            (Locale::En, false) => format!("You fall into the {}{end}", what.en()),
            (Locale::Uk, true) => format!("Ви пірнаєте у {}{end}", what.acc()),
            (Locale::Uk, false) => format!("Ви падаєте у {}{end}", what.acc()),
        }
    }

    /// C `lava_effects` (trap.c:6863, :6888): `bursts` is
    /// `Yobjnam2(obj, "burst")`.
    pub fn bursts_into_flame(bursts: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{bursts} into flame!"),
            Locale::Uk => format!("{bursts}!"),
        }
    }

    /// The verb of [`Self::bursts_into_flame`].
    pub fn verb_burst(plural: bool, locale: Locale) -> &'static str {
        match (locale, plural) {
            (Locale::En, _) => "burst",
            (Locale::Uk, true) => "спалахують",
            (Locale::Uk, false) => "спалахує",
        }
    }

    /// C `lava_effects` (trap.c:6906): `gone` items burned, `told` of them by
    /// a line of their own.
    pub fn items_have_been_destroyed(gone: u32, told: u32, locale: Locale) -> String {
        let one = gone - told == 1;
        match locale {
            Locale::En => {
                let which = match (told > 0, one) {
                    (true, true) => "Another",
                    (true, false) => "Other",
                    // C tests burncount alone here, which is the same number
                    (false, true) => "An",
                    (false, false) => "Some",
                };
                let (s, have) = if one { ("", "has") } else { ("s", "have") };
                format!("{which} item{s} in your inventory {have} been destroyed.")
            }
            Locale::Uk => match (told > 0, one) {
                (true, true) => "Знищено ще один предмет із ваших речей.".into(),
                (true, false) => "Знищено й інші предмети з ваших речей.".into(),
                (false, true) => "Знищено предмет із ваших речей.".into(),
                (false, false) => "Знищено кілька предметів із ваших речей.".into(),
            },
        }
    }

    /// C `lava_effects` (trap.c:6961): `slightly` with fire resistance.
    pub fn sink_into_lava(what: WaterPlace, slightly: bool, locale: Locale) -> String {
        match (locale, slightly) {
            (Locale::En, true) => format!(
                "You sink into the {}, but it only burns slightly!",
                what.en()
            ),
            (Locale::En, false) => format!(
                "You sink into the {} and are about to be immolated!",
                what.en()
            ),
            (Locale::Uk, true) => {
                format!("Ви грузнете у {}, але вона лише злегка пече!", what.acc())
            }
            (Locale::Uk, false) => format!("Ви грузнете у {} і ось-ось згорите!", what.acc()),
        }
    }

    /// C `hurtle` (dothrow.c:1095): the trap that holds the hero.
    pub fn anchored_by(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are anchored by the {what}."),
            Locale::Uk => format!("Вас тримає: {}.", trap_uk(what)),
        }
    }

    /// C `floating_above` (fountain.c:28): the hero is stuck in the floor.
    pub fn trapped_in_the(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are trapped in the {what}."),
            Locale::Uk => format!("Ви застрягли: {}.", trap_uk(what)),
        }
    }

    /// C `swim_move_danger` (hack.c:1927): `stepping` is
    /// `ing_suffix(u_locomotion("step"))`.
    pub fn you_avoid_into(stepping: &str, what: WaterPlace, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You avoid {stepping} into the {}.", what.en()),
            Locale::Uk => format!("Ви остерігаєтеся ступати у {}.", what.acc()),
        }
    }

    /// C `melt_ice` (zap.c:5064): `boulder` is `xname(otmp)`.
    pub fn boulder_settles_as_ice_melts(boulder: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} settles...", cap_an(boulder)),
            Locale::Uk => format!("{} осідає...", capitalize_first(boulder)),
        }
    }

    /// C `zap_over_floor` (zap.c:5289): the moat a ray of cold passes.
    pub fn bridged_with_ice(what: WaterPlace, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {} is bridged with ice!", what.en()),
            Locale::Uk => format!("Крига вкриває {}!", what.acc()),
        }
    }

    /// C `zap_over_floor` (zap.c:5253): a wall of water or of lava.
    pub fn freezes_for_a_moment(lava: bool, locale: Locale) -> &'static str {
        match (locale, lava) {
            (Locale::En, true) => "The lava freezes for a moment.",
            (Locale::En, false) => "The water freezes for a moment.",
            (Locale::Uk, true) => "Лава на мить застигає.",
            (Locale::Uk, false) => "Вода на мить замерзає.",
        }
    }

    /// C `zap_over_floor` (zap.c:5256, :5293), after the opening of
    /// `You_hear`: a wall that does not freeze, or water that does.
    pub fn hears_crackling(you_hear: &str, soft: bool, locale: Locale) -> String {
        match (locale, soft) {
            (Locale::En, true) => format!("{you_hear} a soft crackling."),
            (Locale::En, false) => format!("{you_hear} a crackling sound."),
            (Locale::Uk, true) => format!("{you_hear} тихе потріскування."),
            (Locale::Uk, false) => format!("{you_hear} потріскування."),
        }
    }

    /// C `zap_over_floor` (zap.c:5354, :5361): the iron bars in acid or
    /// lightning, which some resist.
    pub fn iron_bars_melt(acid: bool, intact: bool, locale: Locale) -> &'static str {
        match (locale, acid, intact) {
            (Locale::En, true, true) => "The iron bars corrode somewhat but remain intact.",
            (Locale::En, false, true) => "The iron bars melt somewhat but remain intact.",
            (Locale::En, true, false) => "The iron bars corrode away.",
            (Locale::En, false, false) => "The iron bars melt.",
            (Locale::Uk, true, true) => "Залізні ґрати трохи роз'їдає, але вони цілі.",
            (Locale::Uk, false, true) => "Залізні ґрати трохи плавляться, але вони цілі.",
            (Locale::Uk, true, false) => "Залізні ґрати роз'їдає вщент.",
            (Locale::Uk, false, false) => "Залізні ґрати плавляться.",
        }
    }

    /// C `float_down` (trap.c:4035): `floor` is what holds her: "trap's
    /// jaws", "web", "chain", "lava" or "ground".
    pub fn no_longer_floats_up(floor: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are no longer trying to float up from the {floor}."),
            Locale::Uk => {
                let floor = match floor {
                    "trap's jaws" => "щелеп пастки",
                    "web" => "павутиння",
                    "chain" => "ланцюга",
                    "lava" => "лави",
                    _ => "землі",
                };
                format!("Ви більше не намагаєтеся злетіти з {floor}.")
            }
        }
    }

    /// C `dodown` (do.c:1209): a piercer comes out of hiding.
    pub fn drops_to_the(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You drop to the {surface}."),
            Locale::Uk => format!("Ви падаєте на: {}.", crate::surface_uk(surface)),
        }
    }
}

/// What holds the hero, in Ukrainian; a surface comes as it is.
fn trap_uk(what: &str) -> &str {
    match what {
        "web" => "павутина",
        "lava" => "лава",
        "buried ball" => "закопана куля",
        "trap" => "пастка",
        other => other,
    }
}
