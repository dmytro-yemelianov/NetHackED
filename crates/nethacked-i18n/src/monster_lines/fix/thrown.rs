//! The lines of gold thrown at a monster that card Q2 ported (C dokick.c
//! `ghitm`): one that cannot move, one that sleeps.

use nethacked_types::Locale;

use crate::grammar::{cap_the, vtense};
use crate::objnam::{xname, ObjView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// C `ghitm` (dokick.c:305): "The gold pieces harmlessly hit the newt.";
    /// `who` is `mon_nam`.
    pub fn gold_hits_harmlessly(gold: &ObjView, who: &str, locale: Locale) -> String {
        let gold = xname(gold, locale);
        match locale {
            Locale::En => format!(
                "{} harmlessly {} {who}.",
                cap_the(&gold),
                vtense(Some(&gold), "hit")
            ),
            Locale::Uk => format!(
                "{}: нешкідливо влучає в ціль ({who}).",
                capitalize_first(&gold)
            ),
        }
    }

    /// C `ghitm` (dokick.c:321) of a monster that slept: "The soldier
    /// awakens and catches the gold."; `who` is `mon_nam`.
    pub fn awakens_and_catches_the_gold(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} awakens and catches the gold."),
            Locale::Uk => format!("{who} прокидається й ловить золото."),
        }
    }
}
