//! The lines of a statue that comes to life (trap.c `animate_statue`).

use nethacked_types::Locale;

use crate::monnam::{a_monnam, MonsterView};
use crate::{capitalize_first, Messages};

/// C `comes_to_life` (trap.c `animate_statue`): what the statue does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Awakes {
    /// The hero does not sense the monster.
    Disappears,
    /// A golem's statue under stone to flesh.
    TurnsIntoFlesh,
    /// The undead and other things that do not live.
    Moves,
    /// Anything else.
    ComesToLife,
}

impl Awakes {
    fn line(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Self::Disappears) => "disappears",
            (Locale::En, Self::TurnsIntoFlesh) => "turns into flesh",
            (Locale::En, Self::Moves) => "moves",
            (Locale::En, Self::ComesToLife) => "comes to life",
            (Locale::Uk, Self::Disappears) => "зникає",
            (Locale::Uk, Self::TurnsIntoFlesh) => "перетворюється на плоть",
            (Locale::Uk, Self::Moves) => "ворушиться",
            (Locale::Uk, Self::ComesToLife) => "оживає",
        }
    }
}

/// `what` of `whose` (C `shk_your`, with its space), or a plain "statue".
fn owned(whose: &str, what: Option<&str>, locale: Locale) -> String {
    match locale {
        Locale::En => format!("{whose}{}", what.unwrap_or("statue")),
        // the owner's name has no adjective in Ukrainian
        Locale::Uk => what.unwrap_or("статуя").to_string(),
    }
}

impl Messages {
    /// C `animate_statue` (trap.c:834): the statue under the hero or under
    /// her spell; `what` is its `xname` if C tells more than "statue".
    pub fn statue_awakes(whose: &str, what: Option<&str>, how: Awakes, locale: Locale) -> String {
        let statue = capitalize_first(&owned(whose, what, locale));
        format!("{statue} {}!", how.line(locale))
    }

    /// C `animate_statue` (trap.c:836): a hallucinating hero does not know
    /// that it is a statue; `what` she takes it for, without an article.
    pub fn suddenly_seems_more_animated(what: Option<&str>, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "The {} suddenly seems more animated.",
                what.unwrap_or("statue")
            ),
            Locale::Uk => {
                let what = capitalize_first(what.unwrap_or("статуя"));
                format!("{what} раптом здається жвавішою.")
            }
        }
    }

    /// C `animate_statue` (trap.c:843): the hero or a monster hits it;
    /// `seen` is whose statue it is and its `xname`.
    pub fn instead_of_shattering(
        seen: Option<(&str, &str)>,
        how: Awakes,
        locale: Locale,
    ) -> String {
        let how = how.line(locale);
        match (locale, seen) {
            (Locale::En, Some((whose, what))) => {
                format!("Instead of shattering, {whose}{what} suddenly {how}!")
            }
            (Locale::En, None) => format!("Instead of shattering, a statue suddenly {how}!"),
            (Locale::Uk, seen) => {
                let what = seen.map_or("статуя", |(_, what)| what);
                format!("Замість того щоб розбитися, {what} раптом {how}!")
            }
        }
    }

    /// C `animate_statue` (trap.c:847): `mon` is `None` if the hero does not
    /// sense it.
    pub fn posing_as_a_statue(mon: Option<&MonsterView>, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let who = mon.map_or("something".into(), |m| a_monnam(m, locale));
                format!("You find {who} posing as a statue.")
            }
            Locale::Uk => {
                let who = mon.map_or("щось".into(), |m| a_monnam(m, locale));
                format!("Ви виявляєте: {who} вдає статую.")
            }
        }
    }

    /// C `animate_statue` (trap.c:871, 876): what an archeologist feels;
    /// `feels` is the opening of `You_feel`, `guilty` when she did it.
    pub fn historic_statue_is_gone(feels: &str, guilty: bool, locale: Locale) -> String {
        match (locale, guilty) {
            (Locale::En, _) => {
                let how = if guilty { "guilty" } else { "regret" };
                format!("{feels} {how} that the historic statue is now gone.")
            }
            (Locale::Uk, true) => {
                format!("{feels} провину, бо історичної статуї більше немає.")
            }
            (Locale::Uk, false) => {
                format!("{feels} жаль, бо історичної статуї більше немає.")
            }
        }
    }
}
