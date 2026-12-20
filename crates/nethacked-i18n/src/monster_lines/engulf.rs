//! The lines of engulfing (card E1): C mhitu.c `expels`, `gulpmu`, mhitm.c
//! `gulpmm`, mon.c `newcham`'s hero who breaks out; `gaze` for the gazes,
//! `passive` for the passive answers, `hold` for uhitm.c `mhitm_ad_stck`,
//! `_wrap` and `_dgst`.

use nethacked_types::Locale;

use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::Messages;

mod gaze;
mod hold;
mod inside;
mod passive;

pub use inside::{Inside, Kept};
pub use passive::Felt;

/// How an engulfer holds what it took in: C `digests`, `enfolds`, else it
/// engulfs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engulfer {
    Digests,
    Enfolds,
    Engulfs,
}

/// What comes with the hero C `expels` spits out (mhitu.c:283-292).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blast {
    /// A whirly engulfer of another damage: nothing.
    None,
    /// `AD_ELEC`: " in a shower of sparks".
    Sparks,
    /// `AD_COLD`: " in a blast of frost".
    Frost,
    /// Not whirly: " with a squelch".
    Squelch,
}

/// What C `newcham` adds after the engulfer the hero breaks out of
/// (mon.c:5420-5428).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BreakTrail {
    None,
    /// "'s stomach".
    Stomach,
    /// " which was a shapeshifted %s", `noname_monnam(mtmp, ARTICLE_NONE)`.
    Shapeshifted(String),
}

/// The fixed lines of engulfing, gazes and passive answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngulfLine {
    /// C `expels` (mhitu.c:304).
    LandHard,
    /// C `gulpmu` (mhitu.c:1344): a web.
    ReleasedFromWeb,
    /// C `gulpmu` (mhitu.c:1344): another trap.
    ReleasedFromTrap,
    /// C `gulpmu`'s fog cloud (mhitu.c:1440-1446), by the hero's form.
    MoistureSmolder,
    MoistureUncomfortable,
    MoistureComforted,
    MoistureBarelyBreathe,
    /// C `gulpmu` (mhitu.c:1450): an enfolding engulfer.
    BeingSquashed,
    PummeledWithDebris,
    /// C `gulpmu` (mhitu.c:1457).
    HarmlessGoo,
    /// C `gulpmu` (mhitu.c:1464, 1466).
    SlimedHallu,
    SlimeBurns,
    /// C `gulpmu` (mhitu.c:1477).
    CantSeeInHere,
    /// C `gulpmu` (mhitu.c:1489-1526).
    AirCrackles,
    SeemUnhurt,
    MildlyChilly,
    FreezingToDeath,
    MildlyHot,
    BurningToCrisp,
    /// C `gazemu` (mhitu.c:1713).
    SerpentCut,
    /// C `gazemu` (mhitu.c:1772).
    MoreConfused,
    /// C `gazemu` (mhitu.c:1836).
    FireNotHot,
    /// C `passiveum` (mhitu.c:2527).
    YouExplode,
    /// C `gazemm` (mhitm.c:762).
    NothingHappens,
    /// C `mhitm_ad_stck` (uhitm.c:3327).
    BarbsStickToYou,
    /// C `mhitm_ad_dgst` (uhitm.c:4533), with `verbalize`'s quotes.
    Burp,
    /// C `mhitm_ad_dgst` (uhitm.c:4525): `You(brief_feeling, "queasy")`.
    Queasy,
    /// C `passive` (uhitm.c:5909).
    Splashed,
    /// C `passive` (uhitm.c:5985, 5987).
    HailMisses,
    HitByMissiles,
    /// C `passive` (uhitm.c:6070-6112).
    MildChill,
    VeryCold,
    MildlyWarm,
    VeryHot,
    MildTingle,
    Jolted,
}

/// The English and the Ukrainian of `line`: those of gazes and passive
/// answers here, those of engulfing in `gulp_texts`.
fn line_texts(line: EngulfLine) -> (&'static str, &'static str) {
    use EngulfLine::*;
    match line {
        SerpentCut => (
            "Someone seems overdue for a serpent cut.",
            "Комусь, схоже, давно пора підстригти змій.",
        ),
        MoreConfused => (
            "You are getting more and more confused.",
            "Ви дедалі більше спантеличені.",
        ),
        FireNotHot => ("The fire doesn't feel hot!", "Вогонь зовсім не пече!"),
        YouExplode => ("You explode!", "Ви вибухаєте!"),
        NothingHappens => ("but nothing happens.", "але нічого не стається."),
        BarbsStickToYou => ("The barbs stick to you!", "Колючки впиваються у вас!"),
        Burp => ("\"Burrrrp!\"", "\"Бу-у-урп!\""),
        Queasy => (
            "You have a queasy feeling for a moment, then it passes.",
            "На мить вас занудило, потім це минає.",
        ),
        Splashed => ("You are splashed!", "Вас забризкало!"),
        HailMisses => (
            "A hail of magic missiles narrowly misses you!",
            "Град магічних снарядів ледь минає вас!",
        ),
        HitByMissiles => (
            "You are hit by magic missiles appearing from thin air!",
            "У вас влучають магічні снаряди, що з'являються нізвідки!",
        ),
        MildChill => ("You feel a mild chill.", "Ви відчуваєте легкий холодок."),
        VeryCold => ("You are suddenly very cold!", "Вам раптом дуже холодно!"),
        MildlyWarm => ("You feel mildly warm.", "Вам трохи тепло."),
        VeryHot => ("You are suddenly very hot!", "Вам раптом дуже гаряче!"),
        MildTingle => (
            "You feel a mild tingle.",
            "Ви відчуваєте легке поколювання.",
        ),
        Jolted => ("You are jolted with electricity!", "Вас б'є струмом!"),
        _ => gulp_texts(line),
    }
}

/// The lines of engulfing (gulpmu, expels).
fn gulp_texts(line: EngulfLine) -> (&'static str, &'static str) {
    use EngulfLine::*;
    match line {
        LandHard => (
            "Brrooaa...  You land hard at some distance.",
            "Бррууа...  Ви важко падаєте десь віддалік.",
        ),
        ReleasedFromWeb => (
            "You are released from the web!",
            "Ви вивільняєтеся з павутини!",
        ),
        ReleasedFromTrap => (
            "You are released from the trap!",
            "Ви вивільняєтеся з пастки!",
        ),
        MoistureSmolder => (
            "You are laden with moisture and are smoldering out!",
            "Ви просякаєте вологою і згасаєте!",
        ),
        MoistureUncomfortable => (
            "You are laden with moisture and find it mildly uncomfortable.",
            "Ви просякаєте вологою, і вам трохи незатишно.",
        ),
        MoistureComforted => (
            "You are laden with moisture and feel comforted.",
            "Ви просякаєте вологою, і вам стає затишно.",
        ),
        MoistureBarelyBreathe => (
            "You are laden with moisture and can barely breathe!",
            "Ви просякаєте вологою і ледве можете дихати!",
        ),
        BeingSquashed => ("You are being squashed!", "Вас розплющує!"),
        PummeledWithDebris => ("You are pummeled with debris!", "Вас лупцюють уламки!"),
        HarmlessGoo => (
            "You are covered with a seemingly harmless goo.",
            "Вас вкриває на вигляд нешкідливий слиз.",
        ),
        SlimedHallu => ("Ouch!  You've been slimed!", "Ой!  Вас обслинили!"),
        SlimeBurns => (
            "You are covered in slime!  It burns!",
            "Вас вкриває слиз!  Він пече!",
        ),
        CantSeeInHere => ("You can't see in here!", "Тут нічого не видно!"),
        AirCrackles => (
            "The air around you crackles with electricity.",
            "Повітря навколо вас тріщить від електрики.",
        ),
        SeemUnhurt => ("You seem unhurt.", "Ви, здається, неушкоджені."),
        MildlyChilly => ("You feel mildly chilly.", "Вам трохи прохолодно."),
        FreezingToDeath => ("You are freezing to death!", "Ви замерзаєте на смерть!"),
        MildlyHot => ("You feel mildly hot.", "Вам трохи спекотно."),
        BurningToCrisp => ("You are burning to a crisp!", "Ви згоряєте дотла!"),
        _ => unreachable!("line_texts has the lines of gazes and passive answers"),
    }
}

impl Messages {
    /// The fixed line `line` of engulfing, gazes and passive answers.
    pub fn engulf_line(line: EngulfLine, locale: Locale) -> &'static str {
        let (en, uk) = line_texts(line);
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `expels` (mhitu.c:272) and `gulpmu` (mhitu.c:1578): "You get
    /// regurgitated!", "released", "expelled".
    pub fn you_get_out(how: Engulfer, locale: Locale) -> &'static str {
        match (locale, how) {
            (Locale::En, Engulfer::Digests) => "You get regurgitated!",
            (Locale::En, Engulfer::Enfolds) => "You get released!",
            (Locale::En, Engulfer::Engulfs) => "You get expelled!",
            (Locale::Uk, Engulfer::Digests) => "Вас відригують!",
            (Locale::Uk, Engulfer::Enfolds) => "Вас відпускають!",
            (Locale::Uk, Engulfer::Engulfs) => "Вас викидають назовні!",
        }
    }

    /// C `expels` (mhitu.c:274): "The trapper unfolds and you are released!"
    pub fn unfolds_and_releases(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} unfolds and you are released!"),
            Locale::Uk => format!("{who} розгортається, і ви на волі!"),
        }
    }

    /// C `expels` (mhitu.c:295): "You get expelled from the fog cloud with
    /// a squelch!"
    pub fn expelled_from(mon: &MonsterView, blast: Blast, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        let (en, uk) = match blast {
            Blast::None => ("", ""),
            Blast::Sparks => (" in a shower of sparks", " у снопі іскор"),
            Blast::Frost => (" in a blast of frost", " у поривах морозу"),
            Blast::Squelch => (" with a squelch", " з чвакання"),
        };
        match locale {
            Locale::En => format!("You get expelled from {whom}{en}!"),
            Locale::Uk => format!("Вас викидає з {whom}{uk}!"),
        }
    }

    /// C `gulpmu` (mhitu.c:1335-1338): "The purple worm swallows you whole!"
    pub fn engulfs_you(mon: &MonsterView, how: Engulfer, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let (en, uk) = match how {
            Engulfer::Digests => ("swallows you whole", "ковтає вас цілком"),
            Engulfer::Enfolds => ("folds itself around you", "обгортається навколо вас"),
            Engulfer::Engulfs => ("engulfs you", "поглинає вас"),
        };
        match locale {
            Locale::En => format!("{who} {en}!"),
            Locale::Uk => format!("{who} {uk}!"),
        }
    }

    /// C `gulpmu` (mhitu.c:1426, 1431-1433): "The purple worm totally
    /// digests you!" when `uswldtim` is 0, else "thoroughly" at 2, "utterly"
    /// at 1, nothing above.
    pub fn digests_you(mon: &MonsterView, uswldtim: u32, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let (en, uk) = match uswldtim {
            0 => (" totally", " повністю"),
            1 => (" utterly", " остаточно"),
            2 => (" thoroughly", " ретельно"),
            _ => ("", ""),
        };
        match locale {
            Locale::En => format!("{who}{en} digests you!"),
            Locale::Uk => format!("{who}{uk} перетравлює вас!"),
        }
    }

    /// C `gulpmu` (mhitu.c:1568): a petrifying hero is spat out.
    pub fn hurriedly_expels(mon: &MonsterView, how: Engulfer, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let (en, uk) = match how {
            Engulfer::Digests => ("regurgitates", "відригує"),
            Engulfer::Enfolds => ("releases", "відпускає"),
            Engulfer::Engulfs => ("expels", "викидає"),
        };
        match locale {
            Locale::En => format!("{who} very hurriedly {en} you!"),
            Locale::Uk => format!("{who} дуже квапливо {uk} вас!"),
        }
    }

    /// C `gulpmu` (mhitu.c:1583): a hero of slow digestion.
    pub fn doesnt_like_your_taste(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("Obviously {whom} doesn't like your taste."),
            Locale::Uk => format!("Вочевидь, ви не до смаку для {whom}."),
        }
    }

    /// C `newcham` (mon.c:5428-5431): the hero inside a form that no longer
    /// engulfs: "You break out of the fog cloud!"; `oldname` is C's
    /// `l_oldname`.
    pub fn break_out_of(emerge: bool, oldname: &str, trail: &BreakTrail, locale: Locale) -> String {
        let trail = match (locale, trail) {
            (_, BreakTrail::None) => String::new(),
            (Locale::En, BreakTrail::Stomach) => "'s stomach".into(),
            (Locale::Uk, BreakTrail::Stomach) => " (зі шлунка)".into(),
            (Locale::En, BreakTrail::Shapeshifted(n)) => format!(" which was a shapeshifted {n}"),
            (Locale::Uk, BreakTrail::Shapeshifted(n)) => format!(", що був перевертнем ({n})"),
        };
        match (locale, emerge) {
            (Locale::En, true) => format!("You emerge from {oldname}{trail}!"),
            (Locale::En, false) => format!("You break out of {oldname}{trail}!"),
            (Locale::Uk, true) => format!("Ви виринаєте з {oldname}{trail}!"),
            (Locale::Uk, false) => format!("Ви прориваєтеся з {oldname}{trail}!"),
        }
    }

    /// C `gulpmm` (mhitm.c:862-866): "The fog cloud engulfs the newt."
    pub fn engulfs_mon(
        magr: &MonsterView,
        mdef: &MonsterView,
        how: Engulfer,
        locale: Locale,
    ) -> String {
        let (who, whom) = (monnam_cap(magr, locale), mon_nam(mdef, locale));
        let (en, uk) = match how {
            Engulfer::Digests => ("swallows", "ковтає"),
            Engulfer::Enfolds => ("encloses", "обгортає"),
            Engulfer::Engulfs => ("engulfs", "поглинає"),
        };
        match locale {
            Locale::En => format!("{who} {en} {whom}."),
            Locale::Uk => format!("{who} {uk} {whom}."),
        }
    }

    /// C `gulpmm` (mhitm.c:878): the vampire it took in changed back;
    /// "it" when the hero spots it, else "something".
    pub fn expels_it(magr: &MonsterView, spotted: bool, locale: Locale) -> String {
        let who = monnam_cap(magr, locale);
        match (locale, spotted) {
            (Locale::En, true) => format!("{who} expels it."),
            (Locale::En, false) => format!("{who} expels something."),
            (Locale::Uk, true) => format!("{who} викидає його."),
            (Locale::Uk, false) => format!("{who} щось викидає."),
        }
    }

    /// C `gulpmm` (mhitm.c:881): "It turns into a vampire."; `a_name` is
    /// `x_monnam(mdef, ARTICLE_A, ...)`.
    pub fn it_turns_into(a_name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("It turns into {a_name}."),
            Locale::Uk => format!("Воно перетворюється на: {a_name}."),
        }
    }

    /// C `gulpmm` (mhitm.c:953): both live and the engulfer lets go.
    pub fn mon_is_expelled(mdef: &MonsterView, how: Engulfer, locale: Locale) -> String {
        let who = monnam_cap(mdef, locale);
        let (en, uk) = match how {
            Engulfer::Digests => ("regurgitated", "відригнуто"),
            Engulfer::Enfolds => ("released", "відпущено"),
            Engulfer::Engulfs => ("expelled", "викинуто"),
        };
        match locale {
            Locale::En => format!("{who} is {en}!"),
            Locale::Uk => format!("{who}: {uk}!"),
        }
    }
}
