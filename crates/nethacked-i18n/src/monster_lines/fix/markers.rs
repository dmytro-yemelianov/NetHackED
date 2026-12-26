//! The lines of the markers card Q2 ported: a cockatrice corpse felt for (C
//! invent.c `feel_cockatrice`), a monster turned to stone (trap.c
//! `minstapetrify`, mon.c `vamp_stone`).

use nethacked_types::Locale;

use crate::equipment::surface_uk;
use crate::monnam::{
    a_monnam_cap, monnam_cap, x_monnam, Article, MonsterView, SUPPRESS_HALLUCINATION,
    SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_SADDLE,
};
use crate::Messages;

/// How a shapeshifter that would turn to stone falls (C `vamp_stone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lapidify {
    /// `amorphous`: "coalesces on the".
    Coalesces,
    /// `is_flyer`: "drops to the".
    Drops,
    /// Else "writhes on the".
    Writhes,
}

impl Messages {
    /// C `feel_cockatrice`: "You touched the cockatrice corpse with your bare
    /// hands." for a form that turns to a stone golem (`poly_when_stoned`),
    /// else "Touching the cockatrice corpse is a fatal mistake...".
    pub fn touched_cockatrice(corpse: &str, golem: Option<&str>, locale: Locale) -> String {
        match (locale, golem) {
            (Locale::En, Some(hands)) => format!("You touched {corpse} with your bare {hands}."),
            (Locale::En, None) => format!("Touching {corpse} is a fatal mistake..."),
            (Locale::Uk, Some(_)) => format!("Ви торкнулися голіруч ({corpse})."),
            (Locale::Uk, None) => format!("Торкнутися голіруч ({corpse}) — фатальна помилка..."),
        }
    }

    /// C `look_here` of a pile too big to list (invent.c:4267): "Including a
    /// cockatrice corpse, unfortunately." of one of several objects, "They're"
    /// of a stack, "It's" of one; no ", unfortunately" for a form that turns
    /// to a stone golem.
    pub fn felt_cockatrice_in_pile(
        obj_cnt: usize,
        stack: bool,
        corpse: &str,
        golem: bool,
        locale: Locale,
    ) -> String {
        let lead = match (locale, obj_cnt > 1, stack) {
            (Locale::En, true, _) => "Including",
            (Locale::En, false, true) => "They're",
            (Locale::En, false, false) => "It's",
            (Locale::Uk, true, _) => "Серед них",
            (Locale::Uk, false, _) => "Це",
        };
        let sad = match (locale, golem) {
            (_, true) => "",
            (Locale::En, false) => ", unfortunately",
            (Locale::Uk, false) => ", на жаль",
        };
        format!("{lead} {corpse}{sad}.")
    }

    /// C `minstapetrify` (trap.c:3874): "The newt turns to stone."
    pub fn mon_turns_to_stone_quietly(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} turns to stone."),
            Locale::Uk => format!("{who} обертається на камінь."),
        }
    }

    /// C `vamp_stone` (mon.c:3801): "The lapidifying fog cloud coalesces on
    /// the floor!", named before it changes.
    pub fn lapidifying(mon: &MonsterView, how: Lapidify, surface: &str, locale: Locale) -> String {
        let suppress = SUPPRESS_SADDLE | SUPPRESS_HALLUCINATION | SUPPRESS_INVISIBLE | SUPPRESS_IT;
        let name = x_monnam(mon, Article::None, None, suppress, false, locale);
        match locale {
            Locale::En => {
                let verb = match how {
                    Lapidify::Coalesces => "coalesces on the",
                    Lapidify::Drops => "drops to the",
                    Lapidify::Writhes => "writhes on the",
                };
                format!("The lapidifying {name} {verb} {surface}!")
            }
            Locale::Uk => {
                let verb = match how {
                    Lapidify::Coalesces => "згущується на",
                    Lapidify::Drops => "падає на",
                    Lapidify::Writhes => "корчиться на",
                };
                format!("Скам'янілий {name} {verb} {}!", surface_uk(surface))
            }
        }
    }

    /// C `vamp_stone` (mon.c:3810): "A vampire rises from the floor with
    /// renewed agility!"
    pub fn rises_with_renewed_agility(mon: &MonsterView, surface: &str, locale: Locale) -> String {
        let who = a_monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} rises from the {surface} with renewed agility!"),
            Locale::Uk => format!(
                "{who} знову спритно підводиться на {}!",
                surface_uk(surface)
            ),
        }
    }
}
