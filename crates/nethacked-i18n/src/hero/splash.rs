//! The lines of venom and pies that burst on a monster (uhitm.c).

use nethacked_types::Locale;

use crate::grammar::{an, s_suffix, the, vtense};
use crate::monnam::{mon_nam, MonsterView};
use crate::{capitalize_first, Messages};

/// How a splash is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Splash<'a> {
    /// She is blind, or it does not blind.
    Unseen {
        pie: bool,
    },
    Blinds {
        further: bool,
    },
    /// `what` is [`Messages::splashing`]; `face` is of a monster with eyes.
    Pie {
        what: &'a str,
        face: Option<&'a str>,
    },
    Harmless,
    Burns,
}

impl Messages {
    /// A splash on `mon`.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub fn splash(line: Splash<'_>, mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        let en = locale == Locale::En;
        match line {
            Splash::Unseen { pie: true } if en => "Splat!".into(),
            Splash::Unseen { pie: true } => "Шльоп!".into(),
            Splash::Unseen { pie: false } if en => "Splash!".into(),
            Splash::Unseen { pie: false } => "Бризь!".into(),
            Splash::Blinds { further } if en => {
                let further = if further { " further" } else { "" };
                format!("The venom blinds {who}{further}!")
            }
            Splash::Blinds { further: true } => format!("Отрута ще більше засліплює {who}!"),
            Splash::Blinds { further: false } => format!("Отрута засліплює {who}!"),
            Splash::Pie { what, face } if en => {
                let whom = match face {
                    Some(face) => format!("{} {face}", s_suffix(&who)),
                    None => who,
                };
                format!("{what} {} over {whom}!", vtense(Some(what), "splash"))
            }
            Splash::Pie { what, .. } => format!("{what} розляпується по {who}!"),
            Splash::Harmless if en => format!("Your venom hits {who} harmlessly."),
            Splash::Harmless => format!("Ваша отрута влучає в {who}, але не шкодить."),
            Splash::Burns if en => format!("Your venom burns {who}!"),
            Splash::Burns => format!("Ваша отрута обпікає {who}!"),
        }
    }

    /// `The(xname)` of a pie, or `An(singular)` of `one_of` several.
    pub fn splashing(name: &str, one_of: bool, locale: Locale) -> String {
        capitalize_first(&match (locale, one_of) {
            (Locale::En, true) => an(name),
            (Locale::En, false) => the(name),
            (Locale::Uk, _) => name.to_string(),
        })
    }
}
