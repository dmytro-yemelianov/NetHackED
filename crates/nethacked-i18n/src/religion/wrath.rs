//! What an angry god says and sends (pray.c `god_zaps_you`, `angrygods`, `desecrate_altar`,
//! `altar_wrath`).

use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::{Locale, Messages};

/// A line of a god's wrath that takes no words from the world; the words of a god are without
/// their quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrathLine {
    BoltAtEngulfer,
    BoltAtYou,
    SomehowUnaffected,
    BoltDoesNothing,
    BeamAtYou,
    BlackGlowBask,
    BelieveItNot,
    CannotEscape,
    Angered,
    RelearnLessons,
    BlackGlow,
    ChargedAir,
    HowDarest,
    ShaltPay,
    SufferInfidel,
}

impl WrathLine {
    /// The line in `locale`.
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::BoltAtEngulfer
            | Self::BoltAtYou
            | Self::SomehowUnaffected
            | Self::BoltDoesNothing
            | Self::BeamAtYou
            | Self::BlackGlowBask
            | Self::BlackGlow
            | Self::ChargedAir => self.seen(),
            _ => self.spoken(),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    fn seen(self) -> (&'static str, &'static str) {
        match self {
            Self::BoltAtEngulfer => (
                "Suddenly a bolt of lightning comes down at you from the heavens!",
                "Раптом з небес на вас падає блискавка!",
            ),
            Self::BoltAtYou => (
                "Suddenly, a bolt of lightning strikes you!",
                "Раптом у вас влучає блискавка!",
            ),
            Self::SomehowUnaffected => (
                "For some reason you're unaffected.",
                "Чомусь вам нічого не сталося.",
            ),
            Self::BoltDoesNothing => (
                "It seems not to affect you.",
                "Здається, вона вам не шкодить.",
            ),
            Self::BeamAtYou => (
                "A wide-angle disintegration beam hits you!",
                "У вас влучає широкий промінь розпаду!",
            ),
            Self::BlackGlowBask => (
                "You bask in its black glow for a minute...",
                "Якусь хвилю ви ніжитеся в його чорному сяйві...",
            ),
            Self::BlackGlow => ("A black glow surrounds you.", "Вас оточує чорне сяйво."),
            _ => (
                "You feel the air around you grow charged...",
                "Ви відчуваєте, як повітря довкола вас наелектризовується...",
            ),
        }
    }

    fn spoken(self) -> (&'static str, &'static str) {
        match self {
            Self::BelieveItNot => ("I believe it not!", "Не вірю!"),
            Self::CannotEscape => (
                "Thou cannot escape my wrath, mortal!",
                "Тобі не втекти від мого гніву, смертна істото!",
            ),
            Self::Angered => ("Thou hast angered me.", "Ти мене прогнівив."),
            Self::RelearnLessons => (
                "Thou must relearn thy lessons!",
                "Мусиш вивчити свої уроки наново!",
            ),
            Self::HowDarest => (
                "How darest thou desecrate my altar!",
                "Як смієш ти оскверняти мій вівтар!",
            ),
            Self::ShaltPay => ("Thou shalt pay, infidel!", "Ти заплатиш, невірний!"),
            _ => ("Suffer, infidel!", "Страждай, невірний!"),
        }
    }
}

/// What the god's ray does to the hero's engulfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngulferStruck {
    Lightning,
    Fried,
    Beam,
    Dust,
    Unaffected,
}

/// C's "mortal" or "creature", by the hero's form.
fn addressed(mortal: bool, locale: Locale) -> &'static str {
    match (locale, mortal) {
        (Locale::En, true) => "mortal",
        (Locale::En, false) => "creature",
        (Locale::Uk, true) => "смертна істото",
        (Locale::Uk, false) => "створіння",
    }
}

impl Messages {
    /// C `god_zaps_you` of a swallowed hero: what happens to `mon`, which swallowed her.
    pub fn engulfer_struck(mon: &MonsterView, how: EngulferStruck, locale: Locale) -> String {
        use EngulferStruck as S;
        let (nam, cap) = (mon_nam(mon, locale), monnam_cap(mon, locale));
        match (locale, how) {
            (Locale::En, S::Lightning) => format!("It strikes {nam}!"),
            (Locale::En, S::Fried) => format!("{cap} fries to a crisp!"),
            (Locale::En, S::Beam) => {
                format!("A wide-angle disintegration beam aimed at you hits {nam}!")
            }
            (Locale::En, S::Dust) => format!("{cap} disintegrates into a pile of dust!"),
            (Locale::En, S::Unaffected) => format!("{cap} seems unaffected."),
            (Locale::Uk, S::Lightning) => format!("Вона влучає в ціль: {nam}!"),
            (Locale::Uk, S::Fried) => format!("{cap} згорає на вугіль!"),
            (Locale::Uk, S::Beam) => {
                format!("Широкий промінь розпаду, націлений у вас, влучає в ціль: {nam}!")
            }
            (Locale::Uk, S::Dust) => format!("{cap} розсипається на купу пороху!"),
            (Locale::Uk, S::Unaffected) => format!("{cap} не зазнає шкоди."),
        }
    }

    /// C `god_zaps_you`, after the lightning.
    pub fn god_is_not_deterred(god: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{god} is not deterred..."),
            Locale::Uk => format!("{god} на цьому не спиняється..."),
        }
    }

    /// C `god_zaps_you` on a high altar's level: the words to the minions, with C's `uhim()`.
    pub fn destroy_my_servants(female: bool, locale: Locale) -> &'static str {
        match (locale, female) {
            (Locale::En, false) => "Destroy him, my servants!",
            (Locale::En, true) => "Destroy her, my servants!",
            (Locale::Uk, false) => "Знищіть його, мої слуги!",
            (Locale::Uk, true) => "Знищіть її, мої слуги!",
        }
    }

    /// C `angrygods` cases 0 and 1.
    pub fn god_is_displeased(god: &str, hallucinating: bool, locale: Locale) -> String {
        match (locale, hallucinating) {
            (Locale::En, false) => format!("You feel that {god} is displeased."),
            (Locale::En, true) => format!("You feel that {god} is bummed."),
            (Locale::Uk, false) => format!("Ви відчуваєте, що {god} невдоволено."),
            (Locale::Uk, true) => format!("Ви відчуваєте, що {god} в печалі."),
        }
    }

    /// C `angrygods` cases 2 and 3, in quotes: her own god says she strayed.
    pub fn thou_art_arrogant(strayed: bool, mortal: bool, locale: Locale) -> String {
        let who = addressed(mortal, locale);
        match (locale, strayed) {
            (Locale::En, true) => format!("\"Thou hast strayed from the path, {who}.\""),
            (Locale::En, false) => format!("\"Thou art arrogant, {who}.\""),
            (Locale::Uk, true) => format!("«Ти збочуєш зі шляху, {who}.»"),
            (Locale::Uk, false) => format!("«Ти зухвалишся, {who}.»"),
        }
    }

    /// C `angrygods` cases 7 and 8: `scorned` on the altar of another god.
    pub fn thou_durst(scorned: bool, locale: Locale) -> &'static str {
        match (locale, scorned) {
            (Locale::En, true) => "Thou durst scorn me?",
            (Locale::En, false) => "Thou durst call upon me?",
            (Locale::Uk, true) => "Ти смієш зневажати мене?",
            (Locale::Uk, false) => "Ти смієш взивати до мене?",
        }
    }

    /// C `angrygods` cases 7 and 8, in quotes.
    pub fn then_die(mortal: bool, locale: Locale) -> String {
        let who = addressed(mortal, locale);
        match locale {
            Locale::En => format!("\"Then die, {who}!\""),
            Locale::Uk => format!("«Тоді помри, {who}!»"),
        }
    }

    /// C `desecrate_altar`.
    pub fn god_has_noticed_you(god: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Suddenly, you realize that {god} has noticed you..."),
            Locale::Uk => format!("Раптом ви усвідомлюєте, що {god} вас помічає..."),
        }
    }

    /// C `desecrate_altar`'s words of the god.
    pub fn you_dare_desecrate(high: bool, locale: Locale) -> &'static str {
        match (locale, high) {
            (Locale::En, true) => "So, mortal!  You dare desecrate my High Temple!",
            (Locale::En, false) => "So, mortal!  You dare desecrate my altar!",
            (Locale::Uk, true) => "То ти, смертна істото, смієш оскверняти мій Високий Храм!",
            (Locale::Uk, false) => "То ти, смертна істото, смієш оскверняти мій вівтар!",
        }
    }

    /// C `altar_wrath` of another god than hers: who speaks before the threat.
    pub fn altar_voice(god: &str, deaf: bool, locale: Locale) -> String {
        match (locale, deaf) {
            (Locale::En, false) => format!("A voice (could it be {god}?) whispers:"),
            (Locale::En, true) => {
                format!("Despite your deafness, you seem to hear {god} say:")
            }
            (Locale::Uk, false) => format!("Голос (невже це {god}?) шепоче:"),
            (Locale::Uk, true) => {
                format!("Попри глухоту, ви, здається, чуєте слова божества {god}:")
            }
        }
    }
}
