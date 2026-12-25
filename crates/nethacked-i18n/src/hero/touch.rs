//! The lines of artifacts and silver that the hero may not touch, and of
//! artifacts that speak and shine (artifact.c, wield.c).

use crate::grammar::s_suffix;
use crate::{ArtiLight, Messages};
use nethacked_types::Locale;

/// Why `touch_artifact` refuses the hero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WontBeHeld {
    /// She does not carry it.
    Evades,
    /// She does.
    BeyondControl,
}

impl WontBeHeld {
    /// The verb of C's `Tobjnam`.
    pub fn verb(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (Self::Evades, Locale::En) => "evade",
            (Self::Evades, Locale::Uk) => "вислизає",
            (Self::BeyondControl, Locale::En) => "are",
            (Self::BeyondControl, Locale::Uk) => "не кориться",
        }
    }
}

impl Messages {
    /// C `touch_artifact`: `obj` is C's `the(xname)`.
    // C: artifact.c touch_artifact
    pub fn blasted_by(obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are blasted by {} power!", s_suffix(obj)),
            Locale::Uk => format!("Вас вражає сила, що її має {obj}!"),
        }
    }

    /// C `touch_artifact`: `tobj` is `Tobjnam(obj, verb)`.
    // C: artifact.c touch_artifact
    pub fn will_not_be_held(tobj: &str, how: WontBeHeld, locale: Locale) -> String {
        match (how, locale) {
            (WontBeHeld::Evades, Locale::En) => format!("{tobj} your grasp!"),
            (WontBeHeld::Evades, Locale::Uk) => format!("{tobj} з ваших рук!"),
            (WontBeHeld::BeyondControl, Locale::En) => format!("{tobj} beyond your control!"),
            (WontBeHeld::BeyondControl, Locale::Uk) => format!("{tobj} вам!"),
        }
    }

    /// C `retouch_object`: `obj` is C's `yname`; `worn`, "anymore".
    // C: artifact.c retouch_object
    pub fn cannot_handle(obj: &str, worn: bool, locale: Locale) -> String {
        match (locale, worn) {
            (Locale::En, false) => format!("You can't handle {obj}!"),
            (Locale::En, true) => format!("You can't handle {obj} anymore!"),
            (Locale::Uk, false) => format!("Вам не втримати: {obj}!"),
            (Locale::Uk, true) => format!("Вам більше не втримати: {obj}!"),
        }
    }

    /// The verb of `Tobjnam(obj, "fall")`.
    pub fn fall_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "fall",
            Locale::Uk => "падає",
        }
    }

    /// C `retouch_object`: `tobj` is `Tobjnam(obj, "fall")`.
    // C: artifact.c retouch_object
    pub fn falls_to(tobj: &str, surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{tobj} to the {surface}."),
            Locale::Uk => format!("{tobj} додолу."),
        }
    }

    /// The verb of `Tobjnam(obj, "begin")`.
    pub fn begin_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "begin",
            Locale::Uk => "починає",
        }
    }

    /// C `ready_weapon`: `tobj` is `Tobjnam(wep, "begin")`.
    // C: wield.c ready_weapon
    pub fn begins_to_shine(tobj: &str, light: ArtiLight, locale: Locale) -> String {
        let how = light.word(locale);
        match locale {
            Locale::En => format!("{tobj} to shine {how}!"),
            Locale::Uk => format!("{tobj} {how} сяяти!"),
        }
    }

    /// C `known_hitum` with Stormbringer.
    // C: uhitm.c known_hitum
    pub fn bloodthirsty_blade_attacks(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your bloodthirsty blade attacks!",
            Locale::Uk => "Ваше кровожерне лезо нападає!",
        }
    }

    /// The verb of `Tobjnam(obj, "whisper")`.
    pub fn whisper_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "whisper",
            Locale::Uk => "шепоче",
        }
    }

    /// C `arti_speak` without a rumor.
    // C: artifact.c arti_speak
    pub fn rumors_closed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "NetHack rumors file closed for renovation.",
            Locale::Uk => "Файл чуток NetHack зачинено на ремонт.",
        }
    }
}
