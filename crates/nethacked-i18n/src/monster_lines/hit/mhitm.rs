//! The lines of a monster's attacks on another monster (card H2): C mhitm.c
//! `mattackm`, `missmm`, `hitmm`, `noises`, `mswingsm` and `explmm`
//! (its leash line waits for the leash, M7).

use nethacked_types::Locale;

use super::mhitu::his_en;
use super::SwingVerb;
use crate::grammar::s_suffix;
use crate::monnam::{monnam_cap, MonsterView};
use crate::{Messages, MonGender};

/// C `hitmm`'s verb of a blow seen between two monsters (mhitm.c:676-703).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MmVerb {
    /// `AT_BITE`: "bites".
    Bites,
    /// `AT_STNG`: "stings".
    Stings,
    /// `AT_BUTT`: "butts".
    Butts,
    /// `AT_TUCH`: "touches".
    Touches,
    /// `AT_TENT`: "tentacles suck", after the possessive name.
    Tentacles,
    /// `AT_HUGS` of one that does not hold the hero: "squeezes".
    Squeezes,
    /// Any other blow: "hits".
    Hits,
}

impl MmVerb {
    fn en(self) -> &'static str {
        match self {
            MmVerb::Bites => "bites",
            MmVerb::Stings => "stings",
            MmVerb::Butts => "butts",
            MmVerb::Touches => "touches",
            MmVerb::Tentacles => "tentacles suck",
            MmVerb::Squeezes => "squeezes",
            MmVerb::Hits => "hits",
        }
    }

    fn uk(self) -> &'static str {
        match self {
            MmVerb::Bites => "кусає",
            MmVerb::Stings => "жалить",
            MmVerb::Butts => "б'є рогами",
            MmVerb::Touches => "торкається",
            MmVerb::Tentacles => "висмоктує щупальцями",
            MmVerb::Squeezes => "стискає",
            MmVerb::Hits => "б'є",
        }
    }
}

impl Messages {
    /// C `mattackm` (mhitm.c:340): the hero, asleep, dreams of the monster
    /// that came out of hiding; `what` is C's `montype`.
    pub fn you_dream_of(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You dream of {what}."),
            Locale::Uk => format!("Вам сниться: {what}."),
        }
    }

    /// C `mattackm` (mhitm.c:344): the monster that just hid comes out.
    pub fn emerges_from_hiding(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} emerges from hiding."),
            Locale::Uk => format!("{who} виходить зі схованки."),
        }
    }

    /// C `mattackm` (mhitm.c:348): a hidden monster is attacked; `whom` is
    /// C's `a_monnam`.
    pub fn suddenly_notice(whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Suddenly, you notice {whom}."),
            Locale::Uk => format!("Раптом ви помічаєте: {whom}."),
        }
    }

    /// C `mattackm` (mhitm.c:465): a pudding hit with iron divides; `magr`
    /// is C's `mon_nam`.
    pub fn divides_as_hits(mdef: &MonsterView, magr: &str, locale: Locale) -> String {
        let who = monnam_cap(mdef, locale);
        match locale {
            Locale::En => format!("{who} divides as {magr} hits it!"),
            Locale::Uk => format!("{who} розділяється від удару: {magr}!"),
        }
    }

    /// C `mattackm` (mhitm.c:513): a shade cannot be engulfed.
    pub fn engulf_futile(magr: &MonsterView, mdef: &str, locale: Locale) -> String {
        let who = monnam_cap(magr, locale);
        match locale {
            Locale::En => format!("{} attempt to engulf {mdef} is futile.", s_suffix(&who)),
            Locale::Uk => format!("{who} марно намагається поглинути: {mdef}."),
        }
    }

    /// C `missmm` (mhitm.c:84): "The jackal misses the newt."; `friendly`
    /// for a seducer's miss, `whom` is C's `mon_nam_too`.
    pub fn mon_misses_mon(
        magr: &MonsterView,
        friendly: bool,
        whom: &str,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(magr, locale);
        match (locale, friendly) {
            (Locale::En, false) => format!("{who} misses {whom}."),
            (Locale::En, true) => format!("{who} pretends to be friendly to {whom}."),
            (Locale::Uk, false) => format!("{who} промахується повз: {whom}."),
            (Locale::Uk, true) => format!("{who} вдає з себе друга: {whom}."),
        }
    }

    /// C `noises` (mhitm.c:34): a fight the hero does not see; `you` is the
    /// opening of C `You_hear`.
    pub fn you_hear_a_fight(you: &str, explosion: bool, far: bool, locale: Locale) -> String {
        let what = match (locale, explosion, far) {
            (Locale::En, false, false) => "some noises",
            (Locale::En, false, true) => "some noises in the distance",
            (Locale::En, true, false) => "an explosion",
            (Locale::En, true, true) => "an explosion in the distance",
            (Locale::Uk, false, false) => "якийсь шум",
            (Locale::Uk, false, true) => "якийсь шум удалині",
            (Locale::Uk, true, false) => "вибух",
            (Locale::Uk, true, true) => "вибух удалині",
        };
        format!("{you} {what}.")
    }

    /// C `hitmm` (mhitm.c:670): a seducer's hit on a monster; `sees` is the
    /// defender's `mcansee`, `engagingly` C's `compat == 2`, `whom` its
    /// `mon_nam`.
    pub fn seducer_hits_mon(
        magr: &MonsterView,
        sees: bool,
        whom: &str,
        engagingly: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(magr, locale);
        match locale {
            Locale::En => {
                let verb = if sees { "smiles at" } else { "talks to" };
                let how = if engagingly {
                    "engagingly"
                } else {
                    "seductively"
                };
                format!("{who} {verb} {whom} {how}.")
            }
            Locale::Uk => {
                let verb = if sees {
                    "усміхається"
                } else {
                    "розмовляє з"
                };
                let how = if engagingly {
                    "привабливо"
                } else {
                    "спокусливо"
                };
                format!("{who} {how} {verb}: {whom}.")
            }
        }
    }

    /// C `hitmm` (mhitm.c:704): "The jackal bites the newt."; `whom` is
    /// C's `mon_nam_too`.
    pub fn mon_blow_at_mon(magr: &MonsterView, verb: MmVerb, whom: &str, locale: Locale) -> String {
        let who = monnam_cap(magr, locale);
        match locale {
            Locale::En if verb == MmVerb::Tentacles => {
                format!("{} {} {whom}.", s_suffix(&who), verb.en())
            }
            Locale::En => format!("{who} {} {whom}.", verb.en()),
            Locale::Uk => format!("{who} {}: {whom}.", verb.uk()),
        }
    }

    /// C `hitmm` (mhitm.c:724): "The jackal's silver saber sears the
    /// imp's flesh!"; `weapon` is C's `simpleonames`, `whom` its
    /// `mon_nam_too`; `flesh` unless the defender is noncorporeal or
    /// amorphous, `itself` when it struck itself.
    pub fn silver_sears_mon(
        magr: &MonsterView,
        weapon: &str,
        whom: &str,
        (flesh, itself): (bool, bool),
        locale: Locale,
    ) -> String {
        let who = monnam_cap(magr, locale);
        match locale {
            Locale::En => {
                let whose = match (flesh, itself) {
                    (false, _) => whom.to_string(),
                    (true, false) => format!("{} flesh", s_suffix(whom)),
                    (true, true) => {
                        let own = whom
                            .replace("himself", "his own")
                            .replace("herself", "her own")
                            .replace("itself", "its own");
                        format!("{own} flesh")
                    }
                };
                format!("{} {weapon} sears {whose}!", s_suffix(&who))
            }
            Locale::Uk if flesh => format!("{weapon} ({who}) пече плоть: {whom}!"),
            Locale::Uk => format!("{weapon} ({who}) пече: {whom}!"),
        }
    }

    /// C `mswingsm` (mhitm.c:1293): "The kobold thrusts her orcish dagger
    /// at the newt."; `one_of` for a stack, `his` is C's `mhis`.
    pub fn mon_swings_at_mon(
        magr: &MonsterView,
        verb: SwingVerb,
        one_of: bool,
        his: MonGender,
        obj: &str,
        whom: &str,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(magr, locale);
        let verb = verb.text(locale);
        match locale {
            Locale::En => {
                let one_of = if one_of { "one of " } else { "" };
                format!("{who} {verb} {one_of}{} {obj} at {whom}.", his_en(his))
            }
            Locale::Uk => {
                let one_of = if one_of { "одним із: " } else { "" };
                format!("{who} {verb} {one_of}{obj} на {whom}.")
            }
        }
    }

    /// C `explmm` (mhitm.c:978): a monster explodes by another.
    pub fn mon_explodes(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} explodes!"),
            Locale::Uk => format!("{who} вибухає!"),
        }
    }

    /// C `explmm` (mhitm.c:1007, `brief_feeling` of mhitm.c:9): a pet
    /// exploded.
    pub fn melancholy_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have a melancholy feeling for a moment, then it passes.",
            Locale::Uk => "На мить вам стає сумно, та це минає.",
        }
    }
}
