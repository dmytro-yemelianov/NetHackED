//! The quest leader catches what she throws him (C dothrow.c `thitmonst`, quest.c
//! `finish_quest`).

use nethacked_types::Locale;

use crate::grammar::{cap_the, s_suffix, the};
use crate::Messages;

/// The lines about a special object thrown at the leader; the object's bare name, the leader's
/// own at the start of a sentence.
#[derive(Debug, Clone, Copy)]
pub enum LeaderLine<'a> {
    /// "%s catches %s."
    Catches { who: &'a str, what: &'a str },
    /// "%s part in this is finished.", spoken.
    Finished { what: &'a str },
    /// "We will guard it in case it is ever needed again, %s forbid.", spoken.
    WeGuardIt { god: &'a str },
    /// "%s %s %s back to you.": hands it to her who stands next to him, else tosses.
    GivesBack {
        who: &'a str,
        next2u: bool,
        what: &'a str,
    },
    /// "Sorry to say, this is a mere imitation of the true Amulet of Yendor.", spoken.
    Imitation,
    /// "Ah, I see you've found %s.", spoken.
    YouFound { what: &'a str },
}

impl Messages {
    // C: dothrow.c thitmonst, quest.c finish_quest
    pub fn leader_line(line: LeaderLine<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => leader_line_en(line),
            Locale::Uk => leader_line_uk(line),
        }
    }
}

fn leader_line_en(line: LeaderLine<'_>) -> String {
    let said = |words: &str| Messages::verbalize(words, Locale::En);
    match line {
        LeaderLine::Catches { who, what } => format!("{who} catches {}.", the(what)),
        LeaderLine::Finished { what } => {
            let whose = s_suffix(&cap_the(what));
            said(&format!("{whose} part in this is finished."))
        }
        LeaderLine::WeGuardIt { god } => said(&format!(
            "We will guard it in case it is ever needed again, {god} forbid."
        )),
        LeaderLine::GivesBack { who, next2u, what } => {
            let how = if next2u { "hands" } else { "tosses" };
            format!("{who} {how} {} back to you.", the(what))
        }
        LeaderLine::Imitation => {
            said("Sorry to say, this is a mere imitation of the true Amulet of Yendor.")
        }
        LeaderLine::YouFound { what } => said(&format!("Ah, I see you've found {}.", the(what))),
    }
}

fn leader_line_uk(line: LeaderLine<'_>) -> String {
    let said = |words: &str| Messages::verbalize(words, Locale::Uk);
    match line {
        LeaderLine::Catches { who, what } => format!("{who} ловить: {what}."),
        LeaderLine::Finished { what } => said(&format!("Ця річ ({what}) уже зробила свою справу.")),
        LeaderLine::WeGuardIt { god } => said(&format!(
            "Ми берегтимемо її на випадок, якщо вона знову знадобиться, хай {god} боронить."
        )),
        LeaderLine::GivesBack { who, next2u, what } => {
            let how = if next2u { "віддає" } else { "кидає" };
            format!("{who} {how} вам назад: {what}.")
        }
        LeaderLine::Imitation => said("На жаль, це лише підробка справжнього Амулета Єндора."),
        LeaderLine::YouFound { what } => said(&format!("О, бачу, ви знайшли: {what}.")),
    }
}
