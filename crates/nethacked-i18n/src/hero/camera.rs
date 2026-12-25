//! The lines of the camera and of what flashes: C apply.c `use_camera` and
//! `doapply`, dothrow.c `release_camera_demon`, uhitm.c `flash_hits_mon`.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// C `doapply`: a form without hands.
    pub fn cant_apply_tools(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You aren't able to use or apply tools in your current form.",
            Locale::Uk => "У теперішній подобі ви не можете користуватися знаряддям.",
        }
    }

    /// C `dorub`: a form without hands.
    pub fn cant_rub_without_hands(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You aren't able to rub anything without hands.",
            Locale::Uk => "Без рук ви нічого не можете потерти.",
        }
    }

    /// C `doapply`: a hallucinating hero and a banana.
    pub fn banana_rings(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It rings! ... But no-one answers.",
            Locale::Uk => "Дзвонить! ... Але ніхто не відповідає.",
        }
    }

    /// C `doapply`: `blindfold` is false for lenses, `None` for a towel.
    pub fn already_on_your_eyes(blindfold: Option<bool>, locale: Locale) -> &'static str {
        match (locale, blindfold) {
            (Locale::En, None) => "You are already covered by a towel.",
            (Locale::En, Some(true)) => "You are already wearing a blindfold.",
            (Locale::En, Some(false)) => "You are already wearing lenses.",
            (Locale::Uk, None) => "Ваше обличчя вже закрите рушником.",
            (Locale::Uk, Some(true)) => "На вас уже є пов'язка на очі.",
            (Locale::Uk, Some(false)) => "На вас уже є лінзи.",
        }
    }

    pub fn camera_under_water(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Using your camera underwater would void the warranty.",
            Locale::Uk => "Якщо знімати під водою, гарантія на камеру пропаде.",
        }
    }

    /// `whose` is `mon_nam` of the engulfer.
    pub fn picture_of_insides(whose: &str, stomach: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You take a picture of {} {stomach}.", s_suffix(whose)),
            Locale::Uk => format!("Ви фотографуєте нутрощі: {whose}."),
        }
    }

    /// `what` is C's `surface` or `ceiling`.
    pub fn picture_of_the(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You take a picture of the {what}."),
            Locale::Uk => format!("Ви робите знімок: {}.", crate::t_explain(what, locale)),
        }
    }

    pub fn camera_demon_released(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The picture-painting demon is released!",
            Locale::Uk => "Демон, що малював знімки, вирвався на волю!",
        }
    }

    /// C `hmon_hitmon_misc_obj`: `camera` is `ysimple_name`.
    pub fn camera_destroyed(camera: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You succeed in destroying {camera}.  Congratulations!"),
            Locale::Uk => "Вам вдалося знищити камеру.  Вітаємо!".into(),
        }
    }

    /// `what` is `mhidden_description`; `who` is `y_monnam` of a pet,
    /// else `a_monnam`.
    pub fn flash_reveals(what: &str, who: &str, tame: bool, locale: Locale) -> String {
        let end = if tame { '.' } else { '!' };
        match locale {
            Locale::En => format!("That {what} is really {who}{end}"),
            Locale::Uk => format!("{} насправді — {who}{end}", capitalize_first(what)),
        }
    }

    pub fn flash_awakens(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The flash awakens {who}."),
            Locale::Uk => format!("{} прокидається від спалаху.", capitalize_first(who)),
        }
    }

    pub fn flash_blinds_it(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is blinded by the flash!"),
            Locale::Uk => format!("Спалах засліплює: {who}!"),
        }
    }

    /// A monster that the flash does not blind, on a lit square or not.
    pub fn flash_shines(who: &MonsterView, lit: bool, locale: Locale) -> String {
        match (locale, lit) {
            (Locale::En, true) => {
                format!("The flash of light shines on {}.", mon_nam(who, locale))
            }
            (Locale::En, false) => format!("{} is illuminated.", monnam_cap(who, locale)),
            (Locale::Uk, true) => format!("Спалах світла осяває: {}.", mon_nam(who, locale)),
            (Locale::Uk, false) => format!("{} осяяно світлом.", monnam_cap(who, locale)),
        }
    }
}
