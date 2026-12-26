//! Monsters that go elsewhere, wake and hide (C dog.c `keepdogs`, teleport.c
//! `rloc_to_core`, mon.c `wakeup`, `setmangry`, `hideunder`).

use nethacked_types::Locale;

use crate::monnam::{m_monnam, mon_nam, MonsterView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// dog.c:834: "Fido is still eating." A pet that stays behind when the
    /// hero leaves the level; `eating`, else it is trapped.
    // C: dog.c keepdogs
    pub fn still_busy(mon: &str, eating: bool, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match (locale, eating) {
            (Locale::En, true) => format!("{mon} is still eating."),
            (Locale::En, false) => format!("{mon} is still trapped."),
            (Locale::Uk, true) => format!("{mon} досі їсть."),
            (Locale::Uk, false) => format!("{mon} досі в пастці."),
        }
    }

    /// dog.c:839: a follower that carries the Amulet stays behind.
    // C: dog.c keepdogs
    pub fn seems_disoriented(mon: &str, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match locale {
            Locale::En => format!("{mon} seems very disoriented for a moment."),
            Locale::Uk => format!("{mon} на мить здається зовсім розгубленим."),
        }
    }

    /// teleport.c:1711: an engulfer teleports with the hero inside.
    // C: teleport.c rloc_to_core
    pub fn teleport_together(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You and {mon} teleport together."),
            Locale::Uk => format!("Ви й {mon} телепортуєтеся разом."),
        }
    }

    /// mon.c:4325: "The jackal wakes up." for a sleeper the hero sees;
    /// `interesting` ends it with "!"; a flesh golem is alive.
    // C: mon.c wake_msg
    pub fn wakes_up(mon: &str, interesting: bool, golem: bool, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        let end = if interesting { "!" } else { "." };
        match locale {
            Locale::En => {
                let alive = if golem { " It's alive!" } else { "" };
                format!("{mon} wakes up{end}{alive}")
            }
            Locale::Uk => {
                let alive = if golem { " Воно живе!" } else { "" };
                format!("{mon} прокидається{end}{alive}")
            }
        }
    }

    /// mon.c:4192-4196: a peaceful who sees the hero strike gasps, or
    /// exclaims what it says (`exclaims`). The caller ends the sentence.
    // C: mon.c peacefuls_respond
    pub fn peaceful_gasps(mon: &str, exclaims: Option<&str>, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match (locale, exclaims) {
            (Locale::En, None) => format!("{mon} gasps"),
            (Locale::En, Some(what)) => format!("{mon} exclaims \"{what}\""),
            (Locale::Uk, None) => format!("{mon} охає"),
            (Locale::Uk, Some(what)) => format!("{mon} вигукує «{what}»"),
        }
    }

    /// mon.c:4209: a shopkeeper or a priest only gasps.
    // C: mon.c peacefuls_respond
    pub fn then_shrugs(gasp: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{gasp} then shrugs."),
            Locale::Uk => format!("{gasp}, а потім знизує плечима."),
        }
    }

    /// mon.c:4221: one that gasped flees.
    // C: mon.c peacefuls_respond
    pub fn and_turns_to_flee(gasp: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{gasp} and then turns to flee."),
            Locale::Uk => format!("{gasp} і кидається тікати."),
        }
    }

    /// mon.c:4252: an animal that growled flees.
    // C: mon.c peacefuls_respond
    pub fn and_then_starts_to_flee(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "And then starts to flee.",
            Locale::Uk => "А потім кидається тікати.",
        }
    }

    /// mon.c:4757: where an eel hides.
    // C: mon.c hideunder
    pub fn the_water(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "the water",
            Locale::Uk => "воду",
        }
    }

    /// mon.c:4758: how an eel hides.
    // C: mon.c hideunder
    pub fn dives(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "dive",
            Locale::Uk => "пірнає",
        }
    }

    /// mon.c:4794: "You see your kitten hide under a dagger."
    // C: mon.c hideunder
    pub fn you_see_hide(mon: &str, how: &str, under: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You see {mon} {how} under {under}."),
            Locale::Uk => format!("Ви бачите, як {mon} ховається під {under}."),
        }
    }

    /// hack.c:1720: "You see a jackal." or "You notice a jackal." when the
    /// hero spots a monster (option `mon_notices`).
    // C: hack.c notice_mon
    pub fn you_notice(mon: &str, see: bool, locale: Locale) -> String {
        match (locale, see) {
            (Locale::En, true) => format!("You see {mon}."),
            (Locale::En, false) => format!("You notice {mon}."),
            (Locale::Uk, true) => format!("Ви бачите: {mon}."),
            (Locale::Uk, false) => format!("Ви помічаєте: {mon}."),
        }
    }

    /// C `domove_bump_mon` (hack.c:1942): "Pardon me, kitten." to a peaceful
    /// monster, or "You move right into the jackal."
    pub fn move_right_into(mon: &MonsterView, pardon: bool, locale: Locale) -> String {
        match (locale, pardon) {
            (Locale::En, true) => format!("Pardon me, {}.", m_monnam(mon, locale)),
            (Locale::En, false) => format!("You move right into {}.", mon_nam(mon, locale)),
            (Locale::Uk, true) => format!("Перепрошую, {}.", m_monnam(mon, locale)),
            (Locale::Uk, false) => format!("Ви наштовхуєтеся: {}.", mon_nam(mon, locale)),
        }
    }
}
