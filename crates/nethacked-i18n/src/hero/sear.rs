//! The words of what a hit of the hero does besides its damage (uhitm.c).

use crate::grammar::{makeplural, s_suffix, vtense};
use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;
use nethacked_types::Locale;

/// Whom silver or light sears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seared {
    /// C `mon_nam`, `None` for one the hero cannot spot.
    pub whom: Option<String>,
    /// Neither noncorporeal nor amorphous.
    pub flesh: bool,
}

impl Seared {
    /// "the imp's flesh", or `Err` with the whole line of an unseen one.
    fn whom(&self, locale: Locale) -> Result<String, String> {
        match (&self.whom, self.flesh, locale) {
            (Some(w), true, Locale::En) => Ok(format!("{} flesh", s_suffix(w))),
            (Some(w), true, Locale::Uk) => Ok(format!("плоть {w}")),
            (Some(w), false, _) => Ok(w.clone()),
            (None, true, Locale::En) => Err("Its flesh is seared!".into()),
            (None, false, Locale::En) => Err("It is seared!".into()),
            (None, true, Locale::Uk) => Err("Його плоть обпечено!".into()),
            (None, false, Locale::Uk) => Err("Його обпечено!".into()),
        }
    }
}

impl Messages {
    /// C `hmon_hitmon_msg_silver` of a silver ring on a bare hand.
    // C: uhitm.c hmon_hitmon_msg_silver
    pub fn silver_ring_sears(on: &Seared, locale: Locale) -> String {
        match (on.whom(locale), locale) {
            (Err(line), _) => line,
            (Ok(whom), Locale::En) => format!("Your silver ring sears {whom}!"),
            (Ok(whom), Locale::Uk) => format!("Ваш срібний перстень обпікає {whom}!"),
        }
    }

    /// C `hmon_hitmon_msg_silver` of the silver `obj`, C's `cxname`; empty
    /// for no name.
    // C: uhitm.c hmon_hitmon_msg_silver
    pub fn your_silver_sears(obj: &str, on: &Seared, locale: Locale) -> String {
        let whom = match on.whom(locale) {
            Ok(whom) => whom,
            Err(line) => return line,
        };
        match locale {
            Locale::En if obj.is_empty() => format!("The silver sears {whom}!"),
            Locale::En => {
                let silver = match obj.to_lowercase().contains("silver") {
                    true => "",
                    false => "silver ",
                };
                let sear = vtense(Some(obj), "sear");
                format!("Your {silver}{obj} {sear} {whom}!")
            }
            Locale::Uk => format!("Срібло обпікає {whom}!"),
        }
    }

    /// C `hmon_hitmon_msg_lightobj` of the shining artifact `obj`.
    // C: uhitm.c hmon_hitmon_msg_lightobj
    pub fn radiance_penetrates(obj: &str, on: &Seared, locale: Locale) -> String {
        let whom = match on.whom(locale) {
            Ok(whom) => whom,
            Err(line) => return line,
        };
        match locale {
            Locale::En if obj.is_empty() => format!("The light sears {whom}!"),
            Locale::En => format!("{} radiance penetrates deep into {whom}!", s_suffix(obj)),
            Locale::Uk if obj.is_empty() => format!("Світло обпікає {whom}!"),
            Locale::Uk => format!("Сяйво ({obj}) глибоко пронизує {whom}!"),
        }
    }

    /// C `hmon_hitmon_poison` of a Samurai.
    // C: uhitm.c hmon_hitmon_poison
    pub fn dishonorably_poison(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You dishonorably use a poisoned weapon!",
            Locale::Uk => "Ви безчесно вдаєтеся до отруєної зброї!",
        }
    }

    /// C `hmon_hitmon_poison` of a lawful hero.
    // C: uhitm.c hmon_hitmon_poison
    pub fn evil_coward(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel like an evil coward for using a poisoned weapon.",
            Locale::Uk => "Ви почуваєтеся підлим боягузом через отруєну зброю.",
        }
    }

    /// C `hmon_hitmon`: `obj` (C's `cxname`) has lost its poison.
    // C: uhitm.c hmon_hitmon
    pub fn no_longer_poisoned(obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Your {obj} {} no longer poisoned.",
                vtense(Some(obj), "are")
            ),
            Locale::Uk => format!("На вашій зброї ({obj}) більше немає отрути."),
        }
    }

    /// C `hmon_hitmon`: `who` (C's `Monnam`) after the touch of her hands.
    // C: uhitm.c hmon_hitmon
    pub fn appears_confused(who: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!("{who} appears confused."),
            Locale::Uk => format!("{who} має спантеличений вигляд."),
        }
    }

    /// C `hmon_hitmon_weapon_melee`: `obj_shatters` is C's `Yobjnam2(monwep,
    /// "shatter")`.
    // C: uhitm.c hmon_hitmon_weapon_melee
    pub fn shatters_from_blow(obj_shatters: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{obj_shatters} from the force of your blow!"),
            Locale::Uk => format!("{obj_shatters} від сили вашого удару!"),
        }
    }

    /// C `hmon_hitmon_weapon_melee`: "Its weapon shatters from the force of
    /// your blow!" of a foe the hero does not see; `many` weapons in a stack.
    // C: uhitm.c hmon_hitmon_weapon_melee
    pub fn its_weapon_shatters(who: &MonsterView, many: bool, locale: Locale) -> String {
        let who = monnam_cap(who, locale);
        let weapon = match (locale, many) {
            (Locale::En, false) => format!("{} weapon shatters", s_suffix(&who)),
            (Locale::En, true) => format!("{} weapons shatter", s_suffix(&who)),
            (Locale::Uk, _) => format!("{who}: зброя розлітається на друзки"),
        };
        Messages::shatters_from_blow(&weapon, locale)
    }

    /// C `nohandglow`: her `hand`s that confuse; `last` for the last of the
    /// hits, `felt` when she sees no glow.
    // C: uhitm.c nohandglow
    pub fn hands_stop_glowing(hand: &str, last: bool, felt: bool, locale: Locale) -> String {
        let hands = makeplural(hand);
        match (locale, last, felt) {
            (Locale::En, true, true) => format!("Your {hands} stop tingling."),
            (Locale::En, true, false) => format!("Your {hands} stop glowing red."),
            (Locale::En, false, true) => format!("The tingling in your {hands} lessens."),
            (Locale::En, false, false) => {
                format!("Your {hands} no longer glow so brightly red.")
            }
            (Locale::Uk, true, true) => "Ваші руки більше не поколює.".into(),
            (Locale::Uk, true, false) => "Ваші руки більше не світяться червоним.".into(),
            (Locale::Uk, false, true) => "Поколювання у ваших руках слабшає.".into(),
            (Locale::Uk, false, false) => "Ваші руки вже не так яскраво світяться червоним.".into(),
        }
    }
}
