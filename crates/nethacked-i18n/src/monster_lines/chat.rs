//! The lines of the hero's running and travel (card R1: hack.c `lookaround`,
//! `findtravelpath`, `u_rooted`; cmd.c `do_rush`, `do_run`, `dotravel_target`)
//! and of `#chat` and the level's sounds (card C1).

use nethacked_types::Locale;

use crate::Messages;

mod level; // the level's sounds
mod speech; // what a monster does or says
mod talk; // the lines of #chat

pub use level::{LevelSound, VaultSound};
pub use speech::{MonDoes, MonSays};

impl Messages {
    /// hack.c:3908: a grid bug that runs diagonally stops.
    // C: hack.c lookaround
    pub fn cannot_move_diagonally(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot move diagonally.",
            Locale::Uk => "Ви не можете рухатися навскіс.",
        }
    }

    /// hack.c:1411: the travel path leads back to a square it has been on.
    // C: hack.c findtravelpath
    pub fn stop_unsure_which_way(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You stop, unsure which way to go.",
            Locale::Uk => "Ви зупиняєтеся, не знаючи, куди йти.",
        }
    }

    /// hack.c:1697: a hero in a form that cannot move; `in_place` while she
    /// levitates.
    // C: hack.c u_rooted
    pub fn rooted(in_place: bool, locale: Locale) -> &'static str {
        match (locale, in_place) {
            (Locale::En, true) => "You are rooted in place.",
            (Locale::En, false) => "You are rooted to the ground.",
            (Locale::Uk, true) => "Ви вкорінені на місці.",
            (Locale::Uk, false) => "Ви вкорінені в землю.",
        }
    }

    /// cmd.c:1593 and :1609: a second `g` (rush) or `G` (run) prefix.
    // C: cmd.c do_rush, do_run
    pub fn double_run_prefix(rush: bool, locale: Locale) -> &'static str {
        match (locale, rush) {
            (Locale::En, true) => "Double rush prefix, canceled.",
            (Locale::En, false) => "Double run prefix, canceled.",
            (Locale::Uk, true) => "Подвійний префікс кидка, скасовано.",
            (Locale::Uk, false) => "Подвійний префікс бігу, скасовано.",
        }
    }

    /// cmd.c:5352: `_` again with no destination.
    // C: cmd.c dotravel_target
    pub fn no_travel_destination(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "No travel destination set.",
            Locale::Uk => "Місце призначення не задано.",
        }
    }

    /// cmd.c:5357: travel to where the hero stands.
    // C: cmd.c dotravel_target
    pub fn already_here(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are already here.",
            Locale::Uk => "Ви вже тут.",
        }
    }

    /// sounds.c:1292: `dochat`'s direction question.
    // C: sounds.c dochat
    pub fn talk_to_whom(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Talk to whom? (in what direction)",
            Locale::Uk => "З ким говорити? (у якому напрямку)",
        }
    }

    /// cmd.c:5333: `_`'s prompt before the cursor.
    // C: cmd.c dotravel
    pub fn travel_prompt(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Where do you want to travel to?",
            Locale::Uk => "Куди ви хочете вирушити?",
        }
    }

    /// cmd.c:3782: a grid bug's diagonal step.
    // C: cmd.c rhack
    pub fn cant_get_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't get there from here...",
            Locale::Uk => "Звідси туди не дістатися...",
        }
    }
}
