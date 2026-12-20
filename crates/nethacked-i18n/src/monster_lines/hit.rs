//! The lines of the helpers that the handlers of the monsters' attacks share
//! (card H0): C mhitu.c `hitmsg`, `mswings_verb`, `u_slip_free`, uhitm.c
//! `mhitm_mgc_atk_negated`, mhitm.c `slept_monst` and `xdrainenergym`.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

mod mhitm;
mod mhitu;
pub use mhitm::MmVerb;
pub use mhitu::{GrabTarget, HiddenUnder, Lunge, WildMiss};

/// C `hitmsg`'s verb of the attack (mhitu.c:43-71), by `aatyp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitVerb {
    /// `AT_BITE`: "bites".
    Bites,
    /// `AT_KICK`: "kicks".
    Kicks,
    /// `AT_STNG`: "stings".
    Stings,
    /// `AT_BUTT`: "butts".
    Butts,
    /// `AT_TUCH`: "touches you".
    TouchesYou,
    /// `AT_TENT`: "tentacles suck your brain", after the possessive name.
    Tentacles,
    /// `AT_EXPL`, `AT_BOOM`: "explodes".
    Explodes,
    /// Any other attack: "hits".
    Hits,
}

impl HitVerb {
    fn en(self) -> &'static str {
        match self {
            HitVerb::Bites => "bites",
            HitVerb::Kicks => "kicks",
            HitVerb::Stings => "stings",
            HitVerb::Butts => "butts",
            HitVerb::TouchesYou => "touches you",
            HitVerb::Tentacles => "tentacles suck your brain",
            HitVerb::Explodes => "explodes",
            HitVerb::Hits => "hits",
        }
    }

    fn uk(self) -> &'static str {
        match self {
            HitVerb::Bites => "кусає",
            HitVerb::Kicks => "б'є ногою",
            HitVerb::Stings => "жалить",
            HitVerb::Butts => "б'є рогами",
            HitVerb::TouchesYou => "торкається вас",
            HitVerb::Tentacles => "висмоктує щупальцями ваш мозок",
            HitVerb::Explodes => "вибухає",
            HitVerb::Hits => "б'є",
        }
    }
}

/// How a seducer greets the hero in `hitmsg` (mhitu.c:40): `!Blind`,
/// else `!Deaf`, else neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Smile {
    /// "smiles at".
    SmilesAt,
    /// "talks to".
    TalksTo,
    /// "touches".
    Touches,
}

/// C `mswings_verb(mwep, bash)` (mhitu.c:118): how a monster strikes with
/// its weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingVerb {
    /// "bashes with": a polearm used too close.
    BashesWith,
    /// "lashes": a whip.
    Lashes,
    /// "thrusts": a piercing weapon.
    Thrusts,
    /// "swings".
    Swings,
}

impl SwingVerb {
    /// The verb as C writes it, or its Ukrainian.
    pub fn text(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (SwingVerb::BashesWith, Locale::En) => "bashes with",
            (SwingVerb::Lashes, Locale::En) => "lashes",
            (SwingVerb::Thrusts, Locale::En) => "thrusts",
            (SwingVerb::Swings, Locale::En) => "swings",
            (SwingVerb::BashesWith, Locale::Uk) => "б'є",
            (SwingVerb::Lashes, Locale::Uk) => "шмагає",
            (SwingVerb::Thrusts, Locale::Uk) => "колить",
            (SwingVerb::Swings, Locale::Uk) => "замахується",
        }
    }
}

impl Messages {
    /// C `hitmsg` (mhitu.c:39): a seducer's hit; `engagingly` is C's
    /// `compat == 2`.
    pub fn seducer_hits(mon: &MonsterView, how: Smile, engagingly: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                let verb = match how {
                    Smile::SmilesAt => "smiles at",
                    Smile::TalksTo => "talks to",
                    Smile::Touches => "touches",
                };
                let adverb = if engagingly {
                    "engagingly"
                } else {
                    "seductively"
                };
                format!("{who} {verb} you {adverb}.")
            }
            Locale::Uk => {
                let verb = match how {
                    Smile::SmilesAt => "усміхається вам",
                    Smile::TalksTo => "розмовляє з вами",
                    Smile::Touches => "торкається вас",
                };
                let adverb = if engagingly {
                    "привабливо"
                } else {
                    "спокусливо"
                };
                format!("{who} {adverb} {verb}.")
            }
        }
    }

    /// C `hitmsg` (mhitu.c:77): "The jackal bites!"; `again` for the next
    /// attack of the same kind, `thick` for a kick at a thick-skinned hero
    /// (".").
    pub fn monster_hits(
        mon: &MonsterView,
        verb: HitVerb,
        again: bool,
        thick: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        let punct = if thick { "." } else { "!" };
        match locale {
            Locale::En => {
                let who = if verb == HitVerb::Tentacles {
                    s_suffix(&who)
                } else {
                    who
                };
                let again = if again { " again" } else { "" };
                format!("{who} {}{again}{punct}", verb.en())
            }
            Locale::Uk => {
                let again = if again { " знову" } else { "" };
                format!("{who}{again} {}{punct}", verb.uk())
            }
        }
    }

    /// C `mhitm_mgc_atk_negated` (uhitm.c:92): magic cancellation saved
    /// the hero.
    pub fn avoid_harm(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You avoid harm.",
            Locale::Uk => "Ви уникаєте шкоди.",
        }
    }

    /// C `mhitm_mgc_atk_negated` (uhitm.c:94): it saved a monster.
    pub fn avoids_harm(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} avoids harm."),
            Locale::Uk => format!("{who} уникає шкоди."),
        }
    }

    /// C `u_slip_free` (mhitu.c:1067): a grab slips off a greased or
    /// oilskin garment; `wrap` is `AD_WRAP`, `what` the garment's name.
    pub fn slips_free(
        mon: &MonsterView,
        wrap: bool,
        greased: bool,
        what: &str,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                let verb = if wrap {
                    "slips off of"
                } else {
                    "grabs you, but cannot hold onto"
                };
                let adj = if greased { "greased" } else { "slippery" };
                format!("{who} {verb} your {adj} {what}!")
            }
            Locale::Uk => {
                let adj = if greased {
                    "змащене"
                } else {
                    "слизьке"
                };
                match wrap {
                    true => format!("{who} зісковзує з вашого одягу ({adj}: {what})!"),
                    false => format!("{who} хапає вас, але не втримує ({adj}: {what})!"),
                }
            }
        }
    }

    /// C `u_slip_free` (mhitu.c:1078).
    pub fn grease_wears_off(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The grease wears off.",
            Locale::Uk => "Мастило стирається.",
        }
    }

    /// C `slept_monst` (mhitm.c:1254): the monster that held the hero fell
    /// asleep.
    pub fn grip_relaxes(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{} grip relaxes.", s_suffix(&who)),
            Locale::Uk => format!("{who} послаблює хватку."),
        }
    }

    /// C `xdrainenergym` (mhitm.c:1468): its spells and breath must wait.
    pub fn seems_lethargic(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems lethargic."),
            Locale::Uk => format!("{who} здається млявим."),
        }
    }
}
