//! The lines of what is buried, what falls to the level below, what is
//! scattered and what hits iron bars (dig.c, dokick.c, explode.c, mthrowu.c).

use nethacked_types::Locale;

use crate::grammar::{otense, s_suffix};
use crate::monnam::{monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

/// C `gg.gate_str` (dokick.c `down_gate`): how an object leaves the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateStr {
    Stairs,
    Ladder,
    TrapDoor,
    Hole,
}

impl GateStr {
    /// C's string.
    pub fn text(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Self::Stairs) => "down the stairs",
            (Locale::En, Self::Ladder) => "down the ladder",
            (Locale::En, Self::TrapDoor) => "through the trap door",
            (Locale::En, Self::Hole) => "through the hole",
            (Locale::Uk, Self::Stairs) => "униз сходами",
            (Locale::Uk, Self::Ladder) => "униз драбиною",
            (Locale::Uk, Self::TrapDoor) => "у люк",
            (Locale::Uk, Self::Hole) => "у діру",
        }
    }
}

/// How something breaks out of sight (`ship_object`, `container_impact_dmg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Muffled {
    Crash,
    Splat,
    Shatter,
    Cracking,
}

/// mthrowu.c `hit_bars`: what the bars sound like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarSound {
    Whang,
    Whap,
    Flapp,
    Clink,
    Clonk,
}

/// A falling or falling-apart object in Ukrainian: singular or plural.
fn uk_verb(plural: bool, one: &'static str, many: &'static str) -> &'static str {
    if plural {
        many
    } else {
        one
    }
}

impl Messages {
    /// C `bury_objs` (dig.c:2078).
    pub fn you_owe_for_burying(shk: &str, loss: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You owe {shk} {loss} {unit} for burying merchandise."),
            Locale::Uk => format!("Ви винні {shk} {loss} {unit} за закопаний товар."),
        }
    }

    /// C `rot_corpse` (dig.c:2160): `cname` is `corpse_xname`.
    pub fn your_corpse_rots(cname: &str, wielded: bool, plural: bool, locale: Locale) -> String {
        let end = if wielded { '!' } else { '.' };
        match locale {
            Locale::En => {
                let held = if wielded { "wielded " } else { "" };
                format!("Your {held}{cname} {} away{end}", otense(plural, "rot"))
            }
            Locale::Uk => {
                let rots = uk_verb(plural, "зогниває", "зогнивають");
                let held = if wielded {
                    " у ваших руках"
                } else {
                    ""
                };
                format!("{} {rots}{held}{end}", capitalize_first(cname))
            }
        }
    }

    /// C `xkilled` (mon.c:3627): `mon` is `Monnam()`.
    pub fn corpse_ends_up_buried(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let whose = s_suffix(&monnam_cap(mon, locale));
                format!("{whose} corpse ends up buried.")
            }
            Locale::Uk => {
                let name = monnam_cap(mon, locale);
                format!("{name} гине, і яма ховає труп.")
            }
        }
    }

    /// C `seffect_remove_curse` (read.c:1602).
    // not modelled: body_part(LEG) of a polymorphed hero (M7)
    pub fn clasp_vanishes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The clasp on your leg vanishes.",
            Locale::Uk => "Кільце на вашій нозі зникає.",
        }
    }

    /// C `use_bell` (apply.c:1292), of the ball she was chained to.
    pub fn something_opens(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Something opens...",
            Locale::Uk => "Щось відкривається...",
        }
    }

    /// C `otransit_msg` (dokick.c:1936): `obj` hits `num` other objects and,
    /// with a `gate`, falls.
    pub fn object_in_transit(
        obj: &str,
        plural: bool,
        (num, chainthere): (i64, bool),
        gate: Option<GateStr>,
        locale: Locale,
    ) -> Option<String> {
        let tense = |verb| otense(plural, verb);
        let uk_falls = uk_verb(plural, "падає", "падають");
        let gate = gate.map(|g| g.text(locale));
        let line = match (locale, num, gate) {
            (_, 0, None) if !chainthere => return None,
            (Locale::En, 0, Some(gate)) if !chainthere => {
                format!("{obj} {} {gate}.", tense("fall"))
            }
            (Locale::En, _, _) => {
                let what = if num == 0 {
                    "your chain"
                } else if num == 1 {
                    "another object"
                } else {
                    "other objects"
                };
                let falls = gate.map(|gate| format!(" and {} {gate}", tense("fall")));
                format!(
                    "{obj} {} {what}{}.",
                    tense(if num == 0 { "rattle" } else { "hit" }),
                    falls.unwrap_or_default()
                )
            }
            (Locale::Uk, 0, Some(gate)) if !chainthere => format!("{obj} {uk_falls} {gate}."),
            (Locale::Uk, 0, _) => {
                let shakes = uk_verb(plural, "брязкає", "брязкають");
                let falls = gate.map(|gate| format!(" і {uk_falls} {gate}"));
                format!(
                    "{obj} {shakes} вашим ланцюгом{}.",
                    falls.unwrap_or_default()
                )
            }
            (Locale::Uk, _, _) => {
                let what = if num == 1 {
                    "інший предмет"
                } else {
                    "інші предмети"
                };
                let hits = uk_verb(plural, "влучає", "влучають");
                let falls = gate.map(|gate| format!(" і {uk_falls} {gate}"));
                format!("{obj} {hits} в {what}{}.", falls.unwrap_or_default())
            }
        };
        Some(line)
    }

    /// C `ship_object` (dokick.c:1737), `container_impact_dmg`
    /// (dokick.c:456), after the opening of `You_hear`.
    pub fn hears_muffled(you_hear: &str, what: Muffled, locale: Locale) -> String {
        let sound = match (locale, what) {
            (Locale::En, Muffled::Crash) => "a muffled crash",
            (Locale::En, Muffled::Splat) => "a muffled splat",
            (Locale::En, Muffled::Shatter) => "a muffled shatter",
            (Locale::En, Muffled::Cracking) => "a muffled cracking",
            (Locale::Uk, Muffled::Crash) => "приглушений тріск",
            (Locale::Uk, Muffled::Splat) => "приглушений ляпас",
            (Locale::Uk, Muffled::Shatter) => "приглушений дзенькіт",
            (Locale::Uk, Muffled::Cracking) => "приглушене хрускотіння",
        };
        format!("{you_hear} {sound}.")
    }

    /// C `container_impact_dmg` (dokick.c:478).
    pub fn you_caused_damage(loss: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You caused {loss} {unit} worth of damage!"),
            Locale::Uk => format!("Ви завдали збитків на {loss} {unit}!"),
        }
    }

    /// C `container_impact_dmg` (dokick.c:481).
    pub fn you_owe_for_destroyed(shk: &str, loss: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You owe {shk} {loss} {unit} for objects destroyed."),
            Locale::Uk => format!("Ви винні {shk} {loss} {unit} за знищені речі."),
        }
    }

    /// C `scatter` (explode.c:778, :796): `name` is `Tobjnam(otmp, 0)`, a
    /// boulder or a statue.
    pub fn stone_falls_apart(name: &str, boulder: bool, plural: bool, locale: Locale) -> String {
        match (locale, boulder) {
            (Locale::En, true) => format!("{name} {} apart.", otense(plural, "break")),
            (Locale::En, false) => format!("{name} {}.", otense(plural, "crumble")),
            (Locale::Uk, true) => format!("{name} розколюється."),
            (Locale::Uk, false) => format!("{name} розсипається."),
        }
    }

    /// C `scatter` (explode.c:781, :799), after the opening of `You_hear`.
    pub fn hears_stone(you_hear: &str, boulder: bool, locale: Locale) -> String {
        match (locale, boulder) {
            (Locale::En, true) => format!("{you_hear} stone breaking."),
            (Locale::En, false) => format!("{you_hear} stone crumbling."),
            (Locale::Uk, true) => format!("{you_hear}, як колеться камінь."),
            (Locale::Uk, false) => format!("{you_hear}, як кришиться камінь."),
        }
    }

    /// C `hit_bars` (mthrowu.c:1437).
    pub fn iron_bars_dissolved(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The iron bars are dissolved!",
            Locale::Uk => "Залізні ґрати розчинилися!",
        }
    }

    /// C `hit_bars` (mthrowu.c:1440), after the opening of `You_hear`.
    pub fn hears_hissing(you_hear: &str, hallucinating: bool, locale: Locale) -> String {
        match (locale, hallucinating) {
            (Locale::En, true) => format!("{you_hear} angry snakes!"),
            (Locale::En, false) => format!("{you_hear} a hissing noise."),
            (Locale::Uk, true) => format!("{you_hear} розлючених змій!"),
            (Locale::Uk, false) => format!("{you_hear} шипіння."),
        }
    }

    /// C `hit_bars` (mthrowu.c:1467).
    pub fn bars_ring(sound: BarSound, locale: Locale) -> &'static str {
        match (locale, sound) {
            (Locale::En, BarSound::Whang) => "Whang!",
            (Locale::En, BarSound::Whap) => "Whap!",
            (Locale::En, BarSound::Flapp) => "Flapp!",
            (Locale::En, BarSound::Clink) => "Clink!",
            (Locale::En, BarSound::Clonk) => "Clonk!",
            (Locale::Uk, BarSound::Whang) => "Бам!",
            (Locale::Uk, BarSound::Whap) => "Хлоп!",
            (Locale::Uk, BarSound::Flapp) => "Ляп!",
            (Locale::Uk, BarSound::Clink) => "Дзень!",
            (Locale::Uk, BarSound::Clonk) => "Брязь!",
        }
    }

    /// C `hit_bars` (mthrowu.c:1486).
    pub fn you_break_the_bars(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You break the bars apart!",
            Locale::Uk => "Ви розламуєте ґрати!",
        }
    }
}
