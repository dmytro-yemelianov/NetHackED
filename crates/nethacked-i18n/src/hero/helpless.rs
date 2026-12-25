//! Hunger, fainting and coming round (C eat.c newuhs; hack.c unmul; end.c
//! savelife). Owned by the sim lane (M2).
use crate::{an, capitalize_first, t_monster, Messages};
use nethacked_types::Locale;

impl Messages {
    /// C `savelife`'s `gn.nomovemsg`.
    pub fn survived_attempt(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You survived that attempt on your life.",
            Locale::Uk => "Ви пережили цей замах на ваше життя.",
        }
    }

    /// C `newuhs`'s `gn.nomovemsg` after fainting.
    pub fn regain_consciousness(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You regain consciousness.",
            Locale::Uk => "Ви приходите до тями.",
        }
    }

    /// C `cpostfx`'s `ge.eatmbuf`; `name` is the C name of the form or race.
    pub fn prefer_mimicking(name: &str, orange: bool, locale: Locale) -> String {
        match (locale, orange) {
            (Locale::En, false) => format!("You now prefer mimicking {} again.", an(name)),
            (Locale::En, true) => format!(
                "You suddenly dread being peeled and mimic {} again!",
                an(name)
            ),
            (Locale::Uk, false) => {
                let name = t_monster(name, locale);
                format!("Тепер вам знову більше подобається вдавати: {name}.")
            }
            (Locale::Uk, true) => {
                let name = t_monster(name, locale);
                format!("Вам раптом страшно, що вас обчистять, і ви знову вдаєте: {name}!")
            }
        }
    }

    /// C `unmul` after life saving in a polymorphed form: `You("are %s.",
    /// an(pmname(...)))`; `form` is the C monster name.
    pub fn you_are_form(form: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are {}.", an(form)),
            Locale::Uk => format!("Ви — {}.", t_monster(form, locale)),
        }
    }

    /// C `newuhs`: `You("faint from lack of food.")`.
    pub fn faint_from_hunger(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You faint from lack of food.",
            Locale::Uk => "Ви непритомнієте від браку їжі.",
        }
    }

    /// C `newuhs`: `You("die from hunger and exhaustion.")`.
    pub fn die_from_exhaustion(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You die from hunger and exhaustion.",
            Locale::Uk => "Ви помираєте від голоду й виснаження.",
        }
    }

    /// C `newuhs` at HUNGRY: hallucinating, the munchies; else `incr`
    /// (hungrier) "feel hungry" below 145 nutrition (`low`), otherwise
    /// "are beginning to feel hungry"; not `incr`, "only feel hungry now".
    pub fn feel_hungry(hallu: bool, incr: bool, low: bool, locale: Locale) -> &'static str {
        match (locale, hallu, incr, low) {
            (Locale::En, true, false, _) => "You now have a lesser case of the munchies.",
            (Locale::En, true, true, _) => "You are getting the munchies.",
            (Locale::En, false, false, _) => "You only feel hungry now.",
            (Locale::En, false, true, true) => "You feel hungry.",
            (Locale::En, false, true, false) => "You are beginning to feel hungry.",
            (Locale::Uk, true, false, _) => "Вас трохи менше пробиває на хавчик.",
            (Locale::Uk, true, true, _) => "Вас пробиває на хавчик.",
            (Locale::Uk, false, false, _) => "Тепер ви лише голодні.",
            (Locale::Uk, false, true, true) => "Ви голодні.",
            (Locale::Uk, false, true, false) => "Ви починаєте відчувати голод.",
        }
    }

    /// C `newuhs` at WEAK: hallucinating, the munchies; `who` ("Wizard",
    /// "Valkyrie" or "Elf", only when `incr`) "needs food, badly!"; else
    /// "You are still weak." (not `incr`), "You feel weak." below 45
    /// nutrition (`low`), otherwise "You are beginning to feel weak.".
    pub fn feel_weak(
        hallu: bool,
        incr: bool,
        low: bool,
        who: Option<&str>,
        locale: Locale,
    ) -> &'static str {
        match (locale, hallu, incr, who) {
            (Locale::En, true, false, _) => "You still have the munchies.",
            (Locale::En, true, true, _) => {
                "The munchies are interfering with your motor capabilities."
            }
            (Locale::Uk, true, false, _) => "Вас досі пробиває на хавчик.",
            (Locale::Uk, true, true, _) => "Хавчик заважає вашій моториці.",
            (_, false, true, Some(who)) => needs_food(who, locale),
            (Locale::En, false, false, _) => "You are still weak.",
            (Locale::Uk, false, false, _) => "Ви досі слабкі.",
            (Locale::En, false, true, None) if low => "You feel weak.",
            (Locale::En, false, true, None) => "You are beginning to feel weak.",
            (Locale::Uk, false, true, None) if low => "Ви слабкі.",
            (Locale::Uk, false, true, None) => "Ви починаєте слабнути.",
        }
    }
}

/// Monster hits that slow, freeze, starve or heal the hero (C mhitu.c
/// u_slow_down; uhitm.c mhitm_ad_plys, mhitm_ad_famn, mhitm_ad_heal).
impl Messages {
    /// C `mhitm_ad_plys`: `You("are frozen!")` when blind (`who` is
    /// `None`), else `You("are frozen by %s!", mon_nam(magr))`.
    pub fn frozen_by(who: Option<&str>, locale: Locale) -> String {
        match (who, locale) {
            (None, Locale::En) => "You are frozen!".into(),
            (None, Locale::Uk) => "Вас знерухомлено!".into(),
            (Some(name), Locale::En) => format!("You are frozen by {name}!"),
            (Some(name), Locale::Uk) => format!("Вас знерухомлює {name}!"),
        }
    }

    /// C `mhitm_ad_plys` with `Free_action`: `You("momentarily stiffen.")`.
    pub fn momentarily_stiffen(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You momentarily stiffen.",
            Locale::Uk => "Ви на мить ціпенієте.",
        }
    }

    /// C `u_slow_down`: "You slow down.", or with speed left "Your
    /// quickness feels less natural.".
    pub fn slow_down(still_fast: bool, locale: Locale) -> &'static str {
        match (still_fast, locale) {
            (false, Locale::En) => "You slow down.",
            (true, Locale::En) => "Your quickness feels less natural.",
            (false, Locale::Uk) => "Ви сповільнюєтеся.",
            (true, Locale::Uk) => "Ваша швидкість здається менш природною.",
        }
    }

    /// C `mhitm_ad_famn`: "%s reaches out, and your body shrivels."
    pub fn body_shrivels(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} reaches out, and your body shrivels."),
            Locale::Uk => format!("{who} простягає руку, і ваше тіло зсихається."),
        }
    }

    /// C `mhitm_ad_deth`: "%s reaches out with its deadly touch."
    pub fn deadly_touch(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} reaches out with its deadly touch."),
            Locale::Uk => format!("{who} простягає свій смертельний дотик."),
        }
    }

    /// C `mhitm_ad_deth` on an undead hero: "Was that the touch of death?"
    pub fn touch_of_death_doubt(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Was that the touch of death?",
            Locale::Uk => "Невже це був дотик смерті?",
        }
    }

    /// C `mhitm_ad_deth`: `You_feel("your life force draining away...")`.
    pub fn life_force_draining(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel your life force draining away...",
            Locale::Uk => "Ви відчуваєте, як ваша життєва сила витікає...",
        }
    }

    /// C `mhitm_ad_deth`: "Lucky for you, it didn't work!"
    pub fn death_touch_failed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Lucky for you, it didn't work!",
            Locale::Uk => "На ваше щастя, це не спрацювало!",
        }
    }

    /// C `touch_of_death`: `You_feel("drained...")`.
    pub fn feel_drained(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel drained...",
            Locale::Uk => "Ви відчуваєте виснаження...",
        }
    }

    /// C `mhitm_ad_heal`: "%s hits!  (I hope you don't mind.)"
    pub fn nurse_hits(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} hits!  (I hope you don't mind.)"),
            Locale::Uk => format!("{who} б'є!  (Сподіваюся, ви не проти.)"),
        }
    }

    /// C `mhitm_ad_heal` to an armed Healer: `verbalize(...)`.
    pub fn doc_cooperate(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Doc, I can't help you unless you cooperate.\"",
            Locale::Uk => "\"Лікарю, я не можу вам допомогти, якщо ви не співпрацюєте.\"",
        }
    }
}

/// C `newuhs`: "%s needs food, badly!" with the role's or race's name.
fn needs_food(who: &str, locale: Locale) -> &'static str {
    match (locale, who) {
        (Locale::En, "Wizard") => "Wizard needs food, badly!",
        (Locale::En, "Valkyrie") => "Valkyrie needs food, badly!",
        (Locale::En, _) => "Elf needs food, badly!",
        (Locale::Uk, "Wizard") => "Чарівник конче потребує їжі!",
        (Locale::Uk, "Valkyrie") => "Валькірія конче потребує їжі!",
        (Locale::Uk, _) => "Ельф конче потребує їжі!",
    }
}
