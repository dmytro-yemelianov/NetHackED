//! What a gremlin does in the light (C monmove.c `monflee`), and what a
//! prisoner says who is set free (quest.c `prisoner_speaks`).

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{monnam_cap, y_monnam_cap, MonsterView};
use crate::Messages;

/// What a hero near her death is told (C hack.c `maybe_wail`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wail {
    AboutToDie,
    PowersLost,
    LifeForce,
    Banshee,
    CwnAnnwn,
}

impl Messages {
    /// C `maybe_wail` (hack.c:4229-4241). `who` is her role or "Elf", or the
    /// opening of `You_hear`.
    pub fn wail(who: &str, what: Wail, locale: Locale) -> String {
        let en = locale == Locale::En;
        let name = match who {
            _ if en => who,
            "Wizard" => "Чарівник",
            "Valkyrie" => "Валькірія",
            "Elf" => "Ельф",
            other => other,
        };
        match what {
            Wail::AboutToDie if en => format!("{name} is about to die."),
            Wail::AboutToDie => format!("{name} на межі смерті."),
            Wail::PowersLost if en => format!("{name}, all your powers will be lost..."),
            Wail::PowersLost => format!("{name}, усі ваші сили буде втрачено..."),
            Wail::LifeForce if en => format!("{name}, your life force is running out."),
            Wail::LifeForce => format!("{name}, ваша життєва сила вичерпується."),
            Wail::Banshee if en => format!("{who} the wailing of the Banshee..."),
            Wail::Banshee => format!("{who} ридання Банші..."),
            Wail::CwnAnnwn if en => format!("{who} the howling of the CwnAnnwn..."),
            Wail::CwnAnnwn => format!("{who} виття Кун Аннун..."),
        }
    }

    /// C `fracture_rock` (zap.c:5549): she breaks a shopkeeper's boulder.
    pub fn you_fracture(shk: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You fracture {} {what}.", s_suffix(shk)),
            Locale::Uk => format!("Ви розколюєте {what} (власність: {shk})."),
        }
    }

    /// C `domove_core` (hack.c:2899): a displacer beast she walked into;
    /// `None` for one she did not notice.
    pub fn swaps_places_with_you(mon: Option<&MonsterView>, locale: Locale) -> String {
        let who = mon.map(|m| y_monnam_cap(m, locale));
        match locale {
            Locale::En => {
                let who = who.unwrap_or_else(|| "Something".into());
                format!("{who} swaps places with you...")
            }
            Locale::Uk => {
                let who = who.unwrap_or_else(|| "Щось".into());
                format!("{who} міняється з вами місцями...")
            }
        }
    }

    /// C `monflee` (monmove.c:497): a gremlin and the light it flees. `what`
    /// is where the light comes from, `None` for a hero who is unconscious.
    pub fn gremlin_flees_light(mon: &MonsterView, what: Option<&str>, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, what) {
            (Locale::En, None) => format!("{who} is frightened."),
            (Locale::En, Some(what)) => {
                format!("{who} flees from the painful light of {what}.")
            }
            (Locale::Uk, None) => format!("{who} лякається."),
            (Locale::Uk, Some(what)) => format!("{who} тікає від болючого світла: {what}."),
        }
    }

    /// C `monflee` (monmove.c:514): what the gremlin says.
    pub fn bright_light(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Bright light!\"",
            Locale::Uk => "\"Яскраве світло!\"",
        }
    }

    /// C `prisoner_speaks` (quest.c:457).
    pub fn prisoner_speaks(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} speaks:"),
            Locale::Uk => format!("{who} каже:"),
        }
    }

    /// C `prisoner_speaks` (quest.c:459).
    pub fn prisoner_is_free(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"I'm finally free!\"",
            Locale::Uk => "\"Нарешті я на волі!\"",
        }
    }
}
