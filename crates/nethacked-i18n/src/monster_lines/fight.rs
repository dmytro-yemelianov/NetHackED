//! Monsters against monsters (C mhitm.c `fightm`, `mdisplacem`): a holder
//! under conflict lets the hero go, one monster pushes another aside.

use nethacked_types::Locale;

use crate::monnam::{mon_nam, monnam_cap, pronoun_gender, MonsterView};
use crate::Messages;

/// C `mhis(magr)` of "out of %s way", or "the" for a Rider (mhitm.c:233).
fn whose_way(magr: &MonsterView, rider: bool) -> &'static str {
    match rider {
        true => "the",
        false => pronoun_gender(magr, false).his(Locale::En),
    }
}

impl Messages {
    /// C `fightm` (mhitm.c:135): the monster that held the hero lets her go
    /// to fight its neighbour.
    pub fn releases_you(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} releases you!"),
            Locale::Uk => format!("{who} відпускає вас!"),
        }
    }

    /// C `mdisplacem` (mhitm.c:260): `magr` takes the square of `mdef`;
    /// `rider` is C's `is_rider(pa)`.
    pub fn moves_out_of_way(
        magr: &MonsterView,
        mdef: &MonsterView,
        rider: bool,
        locale: Locale,
    ) -> String {
        let (who, whom) = (monnam_cap(magr, locale), mon_nam(mdef, locale));
        match (locale, rider) {
            (Locale::En, _) => format!("{who} moves {whom} out of {} way!", whose_way(magr, rider)),
            (Locale::Uk, false) => format!("{who} відсуває {whom} зі свого шляху!"),
            (Locale::Uk, true) => format!("{who} відсуває {whom} з дороги!"),
        }
    }

    /// C `mdisplacem` (mhitm.c:232): `magr` tries to push a cockatrice
    /// aside with bare hands.
    pub fn tries_to_move_out_of_way(
        magr: &MonsterView,
        mdef: &MonsterView,
        rider: bool,
        locale: Locale,
    ) -> String {
        let (who, whom) = (monnam_cap(magr, locale), mon_nam(mdef, locale));
        match (locale, rider) {
            (Locale::En, _) => {
                format!(
                    "{who} tries to move {whom} out of {} way.",
                    whose_way(magr, rider)
                )
            }
            (Locale::Uk, false) => format!("{who} намагається відсунути {whom} зі свого шляху."),
            (Locale::Uk, true) => format!("{who} намагається відсунути {whom} з дороги."),
        }
    }

    /// C `mdisplacem` (mhitm.c:241, `brief_feeling` of mhitm.c:9): a pet
    /// turned to stone out of the hero's sight.
    pub fn peculiarly_sad_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have a peculiarly sad feeling for a moment, then it passes.",
            Locale::Uk => "На мить вам стає дивно сумно, та це минає.",
        }
    }
}
