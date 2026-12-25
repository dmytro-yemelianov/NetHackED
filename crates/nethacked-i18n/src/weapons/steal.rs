//! The lines of a hero who steals in the form of a thief (C `uhitm.c`
//! `steal_it`).

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

impl Messages {
    /// C `steal_it` of a nymph's form and one of her own sex: `he` and `his`
    /// are the victim's pronouns, `gold` what it keeps.
    // C: uhitm.c steal_it
    pub fn you_charm(whom: &str, he: &str, his: &str, gold: bool, locale: Locale) -> String {
        let he = capitalize_first(he);
        match locale {
            Locale::En => {
                let most = if gold { "most of " } else { "" };
                format!("You charm {whom}.  {he} gladly hands over {most}{his} possessions.")
            }
            Locale::Uk => {
                let most = if gold { "майже все" } else { "усе" };
                format!("Ви зачаровуєте {whom}.  {he} радо віддає {most} своє добро.")
            }
        }
    }

    /// C `steal_it` of another seducer.
    // C: uhitm.c steal_it
    pub fn you_seduce(whom: &str, he: &str, his: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You seduce {whom} and {he} starts to take off {his} clothes."),
            Locale::Uk => format!("Ви зваблюєте {whom}, і {he} починає роздягатися."),
        }
    }

    /// C `steal_it`: `who` (C's `Monnam`) has given up the armor.
    // C: uhitm.c steal_it
    pub fn finishes_taking_off(who: &str, his: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} finishes taking off {his} suit."),
            Locale::Uk => format!("{who} знімає обладунок."),
        }
    }

    /// C `steal_it`'s `hold_another_object`: she could not hold `what`.
    // C: uhitm.c steal_it
    pub fn snatched_but_dropped(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You snatched but dropped {what}."),
            Locale::Uk => format!("Ви вихопили, але впустили: {what}."),
        }
    }

    /// C `steal_it`'s `hold_another_object`, before the inventory line.
    // C: uhitm.c steal_it
    pub fn you_steal(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You steal: ",
            Locale::Uk => "Ви крадете: ",
        }
    }
}
