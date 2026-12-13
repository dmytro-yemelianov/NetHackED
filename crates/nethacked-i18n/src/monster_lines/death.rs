//! The lines of a monster's death, its saved life, its growth and its change
//! of shape (C mon.c, makemon.c, worn.c).

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{mon_nam, monnam_cap, noit_mon_nam, MonsterView};
use crate::Messages;

/// What a pet golem's death did to it (C `monkilled`, mon.c:3410).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GolemEnd {
    /// It burned up.
    Roast,
    /// It rusted away.
    Rust,
    /// It rotted away.
    Rot,
}

impl Messages {
    /// C `corpse_chance` (mon.c:3194): a lich or Vlad leaves no corpse.
    pub fn body_crumbles(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{} body crumbles into dust.", s_suffix(&who)),
            Locale::Uk => format!("Тіло, яким був {who}, розсипається на порох."),
        }
    }

    /// C `lifesaved_monster` (mon.c:2850): "But wait...".
    pub fn but_wait(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But wait...",
            Locale::Uk => "Але зачекайте...",
        }
    }

    /// C `lifesaved_monster` (mon.c:2851): "The orc's medallion begins to glow!"
    pub fn mon_medallion_glows(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{} medallion begins to glow!", s_suffix(&who)),
            Locale::Uk => format!("Медальйон, що його носить {who}, починає світитися!"),
        }
    }

    /// C `lifesaved_monster` (mon.c:2857, 2859): "The gas spore
    /// reconstitutes!", "The orc looks much better!"
    pub fn mon_lifesaved(mon: &MonsterView, explodes: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, explodes) {
            (Locale::En, true) => format!("{who} reconstitutes!"),
            (Locale::En, false) => format!("{who} looks much better!"),
            (Locale::Uk, true) => format!("{who} відновлюється!"),
            (Locale::Uk, false) => format!("{who} має значно кращий вигляд!"),
        }
    }

    /// C `lifesaved_monster` (mon.c:2861): "The medallion crumbles to dust!"
    pub fn medallion_crumbles(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The medallion crumbles to dust!",
            Locale::Uk => "Медальйон розсипається на порох!",
        }
    }

    /// C `lifesaved_monster` (mon.c:2879).
    pub fn mon_still_genocided(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("Unfortunately, {who} is still genocided..."),
            Locale::Uk => format!("На жаль, {who} усе ще під геноцидом..."),
        }
    }

    /// C `xkilled` (mon.c:3559): an unseen monster was saved.
    pub fn maybe_not(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Maybe not...",
            Locale::Uk => "Можливо, й ні...",
        }
    }

    /// C `xkilled` (mon.c:3660).
    pub fn you_murderer(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You murderer!",
            Locale::Uk => "Ви вбивця!",
        }
    }

    /// C `xkilled` (mon.c:3668): a unicorn of the hero's own alignment.
    pub fn you_feel_guilty(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel guilty...",
            Locale::Uk => "Ви почуваєтеся винними...",
        }
    }

    /// C `xkilled` (mon.c:3695): a guardian killed by a hallucinating hero.
    pub fn whoopsie_daisy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Whoopsie-daisy!",
            Locale::Uk => "Ой-йой!",
        }
    }

    /// C `xkilled` (mon.c:3711): a pet killed by a hallucinating hero.
    pub fn studio_audience(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You hear the studio audience applaud!",
            Locale::Uk => "Ви чуєте оплески глядачів у студії!",
        }
    }

    /// C `monkilled` (mon.c:3386): "The newt is killed!", "The straw golem
    /// is destroyed by the fire!"; `fltxt` is what killed it, "" for none.
    pub fn is_killed_by(destroy: bool, who: &MonsterView, fltxt: &str, locale: Locale) -> String {
        let line = Messages::is_killed(destroy, &mon_nam(who, locale), locale);
        if fltxt.is_empty() {
            return line;
        }
        let line = line.trim_end_matches('!');
        match locale {
            Locale::En => format!("{line} by the {fltxt}!"),
            Locale::Uk => format!("{line} від: {fltxt}!"),
        }
    }

    /// C `monkilled` (mon.c:3415): "May the paper golem roast in peace."
    pub fn rest_in_peace(mon: &MonsterView, end: GolemEnd, locale: Locale) -> String {
        let who = noit_mon_nam(mon, locale);
        match locale {
            Locale::En => {
                let rxt = match end {
                    GolemEnd::Roast => "roast",
                    GolemEnd::Rust => "rust",
                    GolemEnd::Rot => "rot",
                };
                format!("May {who} {rxt} in peace.")
            }
            Locale::Uk => {
                let rxt = match end {
                    GolemEnd::Roast => "згоріти",
                    GolemEnd::Rust => "заіржавіти",
                    GolemEnd::Rot => "зотліти",
                };
                format!("Хай {who} спочиває, встигнувши {rxt}.")
            }
        }
    }
}
