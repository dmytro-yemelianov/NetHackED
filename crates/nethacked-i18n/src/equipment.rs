//! Texts of wearing, taking off and the worn properties (the `sim` lane).

use crate::{Locale, Messages};

impl Messages {
    /// The engine's answer to a command whose rules are not built yet. An
    /// engine line, not C's; it goes when the command's slice lands.
    pub fn not_yet(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That command is not available yet.",
            Locale::Uk => "Ця команда ще недоступна.",
        }
    }

    /// C `drop` (do.c:767, 775): `You("drop %s.", doname(obj))`.
    pub fn you_drop(doname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You drop {doname}."),
            Locale::Uk => format!("Ви викидаєте {doname}."),
        }
    }

    /// C `nh_timeout`, FAST runs out: `You_feel("yourself slow down%s.",
    /// Fast ? " a bit" : "")`.
    pub fn slow_down_timeout(still_fast: bool, locale: Locale) -> &'static str {
        match (locale, still_fast) {
            (Locale::En, false) => "You feel yourself slow down.",
            (Locale::En, true) => "You feel yourself slow down a bit.",
            (Locale::Uk, false) => "Ви відчуваєте, що сповільнюєтеся.",
            (Locale::Uk, true) => "Ви відчуваєте, що трохи сповільнюєтеся.",
        }
    }

    /// C `levitation_dialogue`, `levi_texts[0]` (timeout.c:348).
    pub fn float_slightly_lower(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You float slightly lower.",
            Locale::Uk => "Ви опускаєтеся трохи нижче.",
        }
    }

    /// C `levitation_dialogue`, `levi_texts[1]` (timeout.c:349): "You wobble
    /// unsteadily %s the %s.", over `danger` (C `surface`: water or lava)
    /// or in the air.
    pub fn wobble_unsteadily(danger: Option<&str>, locale: Locale) -> String {
        match (locale, danger) {
            (Locale::En, Some(surface)) => format!("You wobble unsteadily over the {surface}."),
            (Locale::En, None) => "You wobble unsteadily in the air.".into(),
            (Locale::Uk, Some("lava")) => "Ви непевно хитаєтеся над лавою.".into(),
            (Locale::Uk, Some(_)) => "Ви непевно хитаєтеся над водою.".into(),
            (Locale::Uk, None) => "Ви непевно хитаєтеся в повітрі.".into(),
        }
    }

    /// C `float_down`: `You("float gently to the %s.", surface(u.ux, u.uy))`.
    pub fn float_gently(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You float gently to the {surface}."),
            Locale::Uk => format!("Ви плавно опускаєтеся на {}.", surface_onto_uk(surface)),
        }
    }

    /// C `nh_timeout`, FUMBLING: `You("make a lot of noise!")`.
    pub fn lot_of_noise(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You make a lot of noise!",
            Locale::Uk => "Ви зчиняєте багато шуму!",
        }
    }

    /// C `slip_or_trip`: what a blind hero trips over, a rock or `rocks`
    /// of them (C `sobj_at(ROCK)`), else C's `something`.
    pub fn trip_unseen(rocks: Option<u32>, locale: Locale) -> &'static str {
        match (locale, rocks) {
            (Locale::En, None) => "something",
            (Locale::En, Some(1)) => "a rock",
            (Locale::En, Some(_)) => "some rocks",
            (Locale::Uk, None) => "щось",
            (Locale::Uk, Some(1)) => "камінь",
            (Locale::Uk, Some(_)) => "каміння",
        }
    }

    /// C `slip_or_trip`: `You("trip over %s.", what)`.
    pub fn trip_over(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You trip over {what}."),
            Locale::Uk => format!("Ви спотикаєтеся об {what}."),
        }
    }

    /// C `slip_or_trip`, hallucinating: "Egads!  %s bite%s your %s!" with
    /// `what` capitalised (C `highc`), one object biting the hero's foot.
    pub fn egads_bites(what: &str, one: bool, locale: Locale) -> String {
        let what = crate::capitalize_first(what);
        match (locale, one) {
            (Locale::En, true) => format!("Egads!  {what} bites your foot!"),
            (Locale::En, false) => format!("Egads!  {what} bite your foot!"),
            (Locale::Uk, true) => format!("Отакої!  {what} кусає вас за ногу!"),
            (Locale::Uk, false) => format!("Отакої!  {what} кусають вас за ногу!"),
        }
    }

    /// C `slip_or_trip` on ice: "%s %s %s the ice." for the hero on foot,
    /// "slip" or "slide" (`rn2(2)`), "on" or (just moved off it) "off".
    pub fn slip_on_ice(slip: bool, on: bool, locale: Locale) -> &'static str {
        match (locale, slip, on) {
            (Locale::En, true, true) => "You slip on the ice.",
            (Locale::En, true, false) => "You slip off the ice.",
            (Locale::En, false, true) => "You slide on the ice.",
            (Locale::En, false, false) => "You slide off the ice.",
            (Locale::Uk, true, true) => "Ви послизаєтеся на льоду.",
            (Locale::Uk, true, false) => "Ви зісковзуєте з льоду.",
            (Locale::Uk, false, true) => "Ви ковзаєте по льоду.",
            (Locale::Uk, false, false) => "Ви з'їжджаєте з льоду.",
        }
    }

    /// C `slip_or_trip` on foot with nothing to trip over, by its `rn2(4)`
    /// `case`: tripping over the hero's own feet (an elbow when
    /// hallucinating), slipping, floundering or stumbling.
    pub fn fumble_on_foot(case: u32, hallucinating: bool, locale: Locale) -> &'static str {
        match (locale, case, hallucinating) {
            (Locale::En, 1, false) => "You trip over your own feet.",
            (Locale::En, 1, true) => "You trip over your own elbow.",
            (Locale::En, 2, false) => "You slip and nearly fall.",
            (Locale::En, 2, true) => "You slip on a banana peel.",
            (Locale::En, 3, _) => "You flounder.",
            (Locale::En, _, _) => "You stumble.",
            (Locale::Uk, 1, false) => "Ви спотикаєтеся об власні ноги.",
            (Locale::Uk, 1, true) => "Ви спотикаєтеся об власний лікоть.",
            (Locale::Uk, 2, false) => "Ви послизаєтеся й ледь не падаєте.",
            (Locale::Uk, 2, true) => "Ви послизаєтеся на банановій шкірці.",
            (Locale::Uk, 3, _) => "Ви борсаєтеся.",
            (Locale::Uk, _, _) => "Ви спотикаєтеся.",
        }
    }
}

/// C `dungeon.c surface` names after "на" (accusative, "onto").
pub(crate) fn surface_onto_uk(surface: &str) -> &'static str {
    match surface {
        "water" => "воду",
        "ice" => "лід",
        "lava" => "лаву",
        "bridge" => "міст",
        "altar" => "вівтар",
        "stairs" => "сходи",
        "wall" => "стіну",
        "doorway" => "поріг",
        "floor" => "підлогу",
        "maw" => "пащу",
        "husk" => "оболонку",
        _ => "землю",
    }
}

// Effects batch (M3 S5 property effects, S6 encumbrance).
impl Messages {
    /// C `sleep_dialogue` (timeout.c:273): `You("yawn.")`.
    pub fn you_yawn(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You yawn.",
            Locale::Uk => "Ви позіхаєте.",
        }
    }

    /// C `nh_timeout`, SLEEPY (timeout.c:788): `You("fall asleep.")`.
    pub fn you_fall_asleep(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You fall asleep.",
            Locale::Uk => "Ви засинаєте.",
        }
    }

    /// C `scrolltele` (teleport.c:855) on a no-teleport level.
    pub fn teleport_prevented(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "A mysterious force prevents you from teleporting!",
            Locale::Uk => "Таємнича сила не дає вам телепортуватися!",
        }
    }

    /// C `scrolltele` (teleport.c:866) with the Amulet:
    /// `You_feel("disoriented for a moment.")`.
    pub fn disoriented_moment(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel disoriented for a moment.",
            Locale::Uk => "На мить ви втрачаєте орієнтацію.",
        }
    }

    /// C `scrolltele` (teleport.c:875): teleport control while unconscious.
    pub fn cannot_control_teleport(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Being unconscious, you cannot control your teleport.",
            Locale::Uk => "Будучи непритомними, ви не можете керувати телепортацією.",
        }
    }

    /// C `scrolltele` (teleport.c:882): "Where do %s want to be
    /// teleported?" with C's `whobuf` "you", " and " the steed's name.
    pub fn where_teleported(steed: Option<&str>, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, None) => "Where do you want to be teleported?".into(),
            (Locale::En, Some(steed)) => {
                format!("Where do you and {steed} want to be teleported?")
            }
            (Locale::Uk, _) => "Куди ви хочете телепортуватися?".into(),
        }
    }

    /// C `teleds` (teleport.c:546): "You materialize in %s location!",
    /// "the same" or "a different".
    pub fn materialize(same: bool, locale: Locale) -> &'static str {
        match (locale, same) {
            (Locale::En, true) => "You materialize in the same location!",
            (Locale::En, false) => "You materialize in a different location!",
            (Locale::Uk, true) => "Ви матеріалізуєтеся там само!",
            (Locale::Uk, false) => "Ви матеріалізуєтеся деінде!",
        }
    }

    /// C `dosearch0` (detect.c:2051): `You("find a hidden door.")`.
    pub fn find_hidden_door(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You find a hidden door.",
            Locale::Uk => "Ви знаходите приховані двері.",
        }
    }

    /// C `dosearch0` (detect.c:2061): `You("find a hidden passage.")`.
    pub fn find_hidden_passage(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You find a hidden passage.",
            Locale::Uk => "Ви знаходите прихований прохід.",
        }
    }

    /// C `find_trap` (detect.c:1956): `You("find %s.", an(trapname))`.
    pub fn find_trap(trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You find {}.", crate::an(trap)),
            Locale::Uk => format!("Ви знаходите {}.", crate::t_explain(trap, locale)),
        }
    }

    /// C `doup` (do.c:1326): "Your load is too heavy to climb the %s.",
    /// the stairs or a ladder.
    pub fn load_too_heavy_to_climb(stairs: bool, locale: Locale) -> &'static str {
        match (locale, stairs) {
            (Locale::En, true) => "Your load is too heavy to climb the stairs.",
            (Locale::En, false) => "Your load is too heavy to climb the ladder.",
            (Locale::Uk, true) => "Ваша ноша надто важка, щоб піднятися сходами.",
            (Locale::Uk, false) => "Ваша ноша надто важка, щоб вилізти драбиною.",
        }
    }

    /// C `pickup_checks` (hack.c:3857): blind, `You("cannot reach anything
    /// here.")`.
    pub fn cannot_reach_anything(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot reach anything here.",
            Locale::Uk => "Ви не можете тут нічого дістати.",
        }
    }

    /// C `pickup_checks` (hack.c:3867): `You("cannot reach the %s.", surf)`
    /// with C `surface`.
    pub fn cannot_reach_surface(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot reach the {surface}."),
            Locale::Uk => format!("Ви не можете дістати до {}.", surface_to_uk(surface)),
        }
    }
}

/// C `dungeon.c surface` names after "на" (locative).
pub(crate) fn surface_uk(surface: &str) -> &'static str {
    match surface {
        "water" => "воді",
        "ice" => "льоду",
        "lava" => "лаві",
        "bridge" => "мосту",
        "altar" => "вівтарі",
        "stairs" => "сходах",
        "wall" => "стіні",
        "doorway" => "порозі",
        "floor" => "підлозі",
        "maw" => "пащі",
        "husk" => "оболонці",
        _ => "землі",
    }
}

/// C `dungeon.c surface` names after "до" (genitive, "to").
pub(crate) fn surface_to_uk(surface: &str) -> &'static str {
    match surface {
        "water" => "води",
        "ice" => "льоду",
        "lava" => "лави",
        "bridge" => "мосту",
        "altar" => "вівтаря",
        "stairs" => "сходів",
        "wall" => "стіни",
        "doorway" => "порогу",
        "floor" => "підлоги",
        "maw" => "пащі",
        "husk" => "оболонки",
        "bottom of the pit" => "дна ями",
        "edge of the hole" => "краю діри",
        "trap door" => "люка",
        _ => "землі",
    }
}

// ---- Wear batch (M3 S3, S4): wearing and taking off, C do_wear.c ----
mod accessories;
mod kick;
mod loot;
mod loot_mon; // #loot towards a direction
mod stacks;
mod stash;
mod theft;
mod tip;
pub(crate) mod wear;
pub(crate) use wear::wear_word_uk;
mod wear_effects;
mod wear_form;
pub use wear_form::FormRefusal;

pub use kick::{CannotKick, Evasion, KickLine, WoundedLeg};
pub use loot::{CannotLoot, LootRow, QuantumCat};
pub use loot_mon::{LootAt, LootBack};
pub use stacks::{Fixture, LiftFrom};
pub use tip::{HornGift, SpillEnd, Spillage};
