//! What a monster's attack does to the hero, with the monster's name (`who` as
//! [`crate::monnam`] gives it). The English is the engine's own; C's lines of
//! these attacks come with M5b.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::{capitalize_first, Messages};

/// `who` at the start of a sentence, then `does`.
fn line(who: &str, (en, uk): (&str, &str), locale: Locale) -> String {
    let who = capitalize_first(who);
    match locale {
        Locale::En => format!("{who} {en}"),
        Locale::Uk => format!("{who} {uk}"),
    }
}

impl Messages {
    /// The sleeping touch (AD_SLEE).
    pub fn put_to_sleep_by(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are put to sleep by {who}!"),
            Locale::Uk => format!("Вас присипляє {who}!"),
        }
    }

    /// The diseased touch (AD_DISE).
    pub fn fever_and_chills_from(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel fever and chills from {who}!"),
            Locale::Uk => format!("Гарячку й озноб вам приносить {who}!"),
        }
    }

    /// The sticky touch (AD_STCK).
    pub fn you_stick_to(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You stick to {who}!"),
            Locale::Uk => format!("До вас прилипає {who}!"),
        }
    }

    /// AD_WRAP.
    pub fn coils_around_you(who: &str, locale: Locale) -> String {
        line(
            who,
            ("coils around you!", "обвивається навколо вас!"),
            locale,
        )
    }

    /// AD_STON.
    pub fn turns_you_to_stone(who: &str, locale: Locale) -> String {
        line(
            who,
            ("turns you to stone!", "обертає вас на камінь!"),
            locale,
        )
    }

    /// A lycanthrope's bite (AD_WERE).
    pub fn feverish_from_bite(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel feverish from {} bite!", s_suffix(who)),
            Locale::Uk => line(who, ("", "кусає вас, і вас охоплює гарячка!"), locale),
        }
    }

    /// The cursing touch (AD_CURS).
    pub fn chuckles(who: &str, locale: Locale) -> String {
        line(who, ("chuckles.", "хихоче."), locale)
    }

    /// Pestilence (AD_PEST).
    pub fn reaches_out_with_fever(who: &str, locale: Locale) -> String {
        let does = (
            "reaches out, and you feel fever and chills!",
            "простягає руку, і вас охоплює гарячка й озноб!",
        );
        line(who, does, locale)
    }

    /// AD_BLND.
    pub fn blinds_you(who: &str, locale: Locale) -> String {
        line(who, ("blinds you!", "засліплює вас!"), locale)
    }

    /// AD_SGLD.
    pub fn steals_gold(who: &str, gold: u32, locale: Locale) -> String {
        let (en, uk) = (
            format!("steals {gold} gold!"),
            format!("краде золото: {gold}!"),
        );
        line(who, (&en, &uk), locale)
    }

    /// AD_SAMU.
    pub fn steals_the_amulet(who: &str, locale: Locale) -> String {
        line(who, ("steals the Amulet!", "краде Амулет!"), locale)
    }

    /// A thief teleports away.
    pub fn vanishes(who: &str, locale: Locale) -> String {
        line(who, ("vanishes!", "зникає!"), locale)
    }
}
