//! What a monster's attack does to the hero, with the monster's name (`who` as
//! [`crate::monnam`] gives it): C uhitm.c `mhitm_ad_slee`, `mhitm_ad_curs`
//! and `mhitm_ad_blnd`. The other attacks' lines are in `monster_lines`.

use nethacked_types::Locale;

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
    /// C `mhitm_ad_slee` (uhitm.c:3506), the sleeping touch.
    pub fn put_to_sleep_by(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are put to sleep by {who}!"),
            Locale::Uk => format!("Вас присипляє {who}!"),
        }
    }

    /// C `mhitm_ad_curs` (uhitm.c:3048), the cursing touch.
    pub fn chuckles(who: &str, locale: Locale) -> String {
        line(who, ("chuckles.", "хихоче."), locale)
    }

    /// C `mhitm_ad_blnd` (uhitm.c:2980).
    pub fn blinds_you(who: &str, locale: Locale) -> String {
        line(who, ("blinds you!", "засліплює вас!"), locale)
    }
}
