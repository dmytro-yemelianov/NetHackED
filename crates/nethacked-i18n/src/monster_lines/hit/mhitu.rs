//! The lines of a monster's attacks on the hero (card H1): C mhitu.c
//! `missmu`, `mswings`, `wildmiss`, `mattacku`, `hitmu`, `explmu` and
//! `assess_dmg`; mhitm.c `failed_grab`; uhitm.c `mhitm_ad_phys`.

use nethacked_types::Locale;

use super::SwingVerb;
use crate::grammar::s_suffix;
use crate::monnam::{a_monnam_cap, mon_nam, monnam_cap, some_mon_nam, MonsterView};
use crate::{tn, Messages, MonGender};

/// C `wildmiss`'s verb for a blow at the wrong square (mhitu.c:212).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lunge {
    /// "snaps": a bite.
    Snaps,
    /// "kicks".
    Kicks,
    /// "lunges": a sting, a butt, or a form without limbs.
    Lunges,
    /// "swings".
    Swings,
}

/// C `wildmiss` (mhitu.c:216-243): how a monster misses a hero it does
/// not see, or her displaced image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WildMiss {
    /// "tries to touch you and misses!": a seducer.
    TriesToTouch,
    /// "snaps wildly and misses!".
    Wildly(Lunge),
    /// "attacks a spot beside you.".
    SpotBeside,
    /// "strikes at thin air!".
    ThinAir,
    EmptyWater,
    /// "smiles seductively at your displaced image...".
    SmilesAtImage {
        /// C `compat == 2`.
        engagingly: bool,
        /// The hero is invisible too.
        invisible: bool,
    },
    /// "reaches towards your distorted image.": a seducer, the hero under
    /// water.
    ReachesInWater,
    /// "is fooled by water reflections and misses!".
    FooledByWater,
    /// "strikes at your displaced image and misses you!".
    StrikesAtImage {
        /// The hero is invisible too.
        invisible: bool,
    },
}

/// What a monster hid under, in `hitmu` (mhitu.c:1170-1175).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenUnder<'a> {
    /// "something": the hero is blind and has not seen the object.
    Something,
    /// "the water".
    Water,
    /// The object, as `doname` names it.
    Obj(&'a str),
}

/// Whom a grab fails to hold, in `failed_grab` (mhitm.c:621-628).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrabTarget<'a> {
    /// "you".
    You,
    /// A monster the grab passes through.
    Mon(&'a MonsterView),
    /// A long worm's tail, which the grab fails to hold.
    Tail(&'a MonsterView),
}

pub(super) fn his_en(his: MonGender) -> &'static str {
    match his {
        MonGender::Male => "his",
        MonGender::Female => "her",
        MonGender::Neuter => "its",
        MonGender::Group => "their",
    }
}

impl Messages {
    /// C `mattacku` (mhitu.c:746): the hero's holder while a god hears her.
    pub fn loosens_its_grip(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} loosens its grip slightly."),
            Locale::Uk => format!("{who} трохи послаблює хватку."),
        }
    }

    /// C `mattacku` (mhitu.c:749-752): an attack on a hero at prayer; `None`
    /// when she does not notice whose.
    pub fn pulls_back_from_prayer(mon: Option<&MonsterView>, locale: Locale) -> String {
        match (locale, mon.map(|m| monnam_cap(m, locale))) {
            (Locale::En, Some(who)) => format!("{who} starts to attack you, but pulls back."),
            (Locale::Uk, Some(who)) => format!("{who} починає атаку на вас, але відступає."),
            (Locale::En, None) => "You feel something move nearby.".into(),
            (Locale::Uk, None) => "Ви відчуваєте, як щось ворухнулося поруч.".into(),
        }
    }

    /// C `missmu` (mhitu.c:96): "The jackal misses!"; `near` is C's
    /// `nearmiss && flags.verbose` ("just ").
    pub fn monster_misses(mon: &MonsterView, near: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, near) {
            (Locale::En, true) => format!("{who} just misses!"),
            (Locale::En, false) => format!("{who} misses!"),
            (Locale::Uk, true) => format!("{who} ледь не влучає!"),
            (Locale::Uk, false) => format!("{who} промахується!"),
        }
    }

    /// C `missmu` (mhitu.c:94): a seducer that misses.
    pub fn pretends_friendly(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} pretends to be friendly."),
            Locale::Uk => format!("{who} вдає з себе друга."),
        }
    }

    /// C `mswings` (mhitu.c:136): "The kobold thrusts her orcish dagger.";
    /// `one_of` for a stack of more than one, `his` is C's `mhis`.
    pub fn monster_swings(
        mon: &MonsterView,
        verb: SwingVerb,
        one_of: bool,
        his: MonGender,
        obj: &str,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        let verb = verb.text(locale);
        match locale {
            Locale::En => {
                let one_of = if one_of { "one of " } else { "" };
                format!("{who} {verb} {one_of}{} {obj}.", his_en(his))
            }
            Locale::Uk => {
                let one_of = if one_of { "одним із: " } else { "" };
                format!("{who} {verb} {one_of}{obj}.")
            }
        }
    }

    /// C `wildmiss` (mhitu.c:216-243): a monster misses where it guesses
    /// the hero is.
    pub fn wild_miss(mon: &MonsterView, how: WildMiss, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => wild_miss_en(&who, how),
            Locale::Uk => wild_miss_uk(&who, how),
        }
    }

    /// C `mattacku` (mhitu.c:942): a hit wakes the sleeping hero.
    pub fn combat_awakens(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The combat suddenly awakens you.",
            Locale::Uk => "Бій раптово вас будить.",
        }
    }

    /// C `mattacku` (mhitu.c:857): an engulfer that digests misses.
    pub fn gulps_some_air(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} gulps some air!"),
            Locale::Uk => format!("{who} ковтає повітря!"),
        }
    }

    /// C `mattacku` (mhitu.c:860): an engulfer misses, seen.
    pub fn lunges_and_recoils(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} lunges forward and recoils!"),
            Locale::Uk => format!("{who} кидається вперед і відсахується!"),
        }
    }

    /// C `mattacku` (mhitu.c:866): an engulfer misses, unseen; `opening`
    /// is `You_hear`'s, `whirly` a whirling form ("rushing noise").
    pub fn engulfer_heard(opening: &str, whirly: bool, locale: Locale) -> String {
        match (locale, whirly) {
            (Locale::En, true) => format!("{opening} a rushing noise nearby."),
            (Locale::En, false) => format!("{opening} a splat nearby."),
            (Locale::Uk, true) => format!("{opening} поблизу шум вихору."),
            (Locale::Uk, false) => format!("{opening} поблизу хлюпання."),
        }
    }

    /// C `hitmu` (mhitu.c:1180): "A giant eel was hidden under the water!";
    /// `None` for a monster the hero cannot name ("Something").
    pub fn hidden_under(
        mon: Option<&MonsterView>,
        what: HiddenUnder<'_>,
        locale: Locale,
    ) -> String {
        let who = match (mon, locale) {
            (Some(m), _) => a_monnam_cap(m, locale),
            (None, Locale::En) => "Something".to_owned(),
            (None, Locale::Uk) => "Щось".to_owned(),
        };
        match (locale, what) {
            (Locale::En, HiddenUnder::Something) => format!("{who} was hidden under something!"),
            (Locale::En, HiddenUnder::Water) => format!("{who} was hidden under the water!"),
            (Locale::En, HiddenUnder::Obj(o)) => format!("{who} was hidden under {o}!"),
            (Locale::Uk, HiddenUnder::Something) => format!("{who} ховалося під чимось!"),
            (Locale::Uk, HiddenUnder::Water) => format!("{who} ховалося під водою!"),
            (Locale::Uk, HiddenUnder::Obj(o)) => format!("{who} ховалося під: {o}!"),
        }
    }

    /// C `explmu` (mhitu.c:1607): an exploder misses where it guesses the
    /// hero is; `None` for one the hero does not see ("It").
    pub fn explodes_at_a_spot(mon: Option<&MonsterView>, water: bool, locale: Locale) -> String {
        let who = match (mon, locale) {
            (Some(m), _) => monnam_cap(m, locale),
            (None, Locale::En) => "It".to_owned(),
            (None, Locale::Uk) => "Воно".to_owned(),
        };
        match (locale, water) {
            (Locale::En, true) => format!("{who} explodes at a spot in empty water!"),
            (Locale::En, false) => format!("{who} explodes at a spot in thin air!"),
            (Locale::Uk, true) => format!("{who} вибухає в порожній воді!"),
            (Locale::Uk, false) => format!("{who} вибухає в порожнечі!"),
        }
    }

    /// C `explmu` (mhitu.c:1628-1633): a blinding explosion; `None` for
    /// "You get the impression it was not terribly bright.".
    pub fn blast_of_light(blinded: Option<bool>, locale: Locale) -> &'static str {
        match (locale, blinded) {
            (Locale::En, Some(true)) => "You are blinded by a blast of light!",
            (Locale::En, Some(false)) => "Your vision quickly clears.",
            (Locale::En, None) => "You get the impression it was not terribly bright.",
            (Locale::Uk, Some(true)) => "Вас засліплює спалах світла!",
            (Locale::Uk, Some(false)) => "Ваш зір швидко прояснюється.",
            (Locale::Uk, None) => "Здається, спалах був не дуже яскравим.",
        }
    }

    /// C `explmu` (mhitu.c:1643-1649): a hallucinogenic explosion; `None`
    /// is "You are caught in a blast of kaleidoscopic light!", then
    /// `Some(changed)`: "You are freaked out." or "You seem unaffected.".
    pub fn kaleidoscopic_light(changed: Option<bool>, locale: Locale) -> &'static str {
        match (locale, changed) {
            (Locale::En, None) => "You are caught in a blast of kaleidoscopic light!",
            (Locale::En, Some(true)) => "You are freaked out.",
            (Locale::En, Some(false)) => "You seem unaffected.",
            (Locale::Uk, None) => "Вас накриває спалах калейдоскопічного світла!",
            (Locale::Uk, Some(true)) => "Вас нестямно лякає.",
            (Locale::Uk, Some(false)) => "Здається, на вас це не діє.",
        }
    }

    /// C `explmu` (mhitu.c:1657): the explosion does not affect the hero.
    pub fn unaffected_by_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You seem unaffected by it.",
            Locale::Uk => "Здається, вас це не зачепило.",
        }
    }

    /// C `assess_dmg` (mhitu.c:2358): "The floating eye dies!".
    pub fn monster_dies(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} dies!"),
            Locale::Uk => format!("{who} гине!"),
        }
    }

    /// C `failed_grab` (mhitm.c:633): a hold on an unsolid target, or on a
    /// worm's tail; `magr` `None` is the hero ("Your"); `verb` is "gulp",
    /// "adhere" or "grab".
    pub fn failed_grab(
        magr: Option<&MonsterView>,
        verb: &str,
        target: GrabTarget<'_>,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let whose = magr.map_or("Your".to_owned(), |m| s_suffix(&monnam_cap(m, locale)));
                let (how, whom) = match target {
                    GrabTarget::You => ("passes right through", "you".to_owned()),
                    GrabTarget::Mon(m) => ("passes right through", mon_nam(m, locale)),
                    GrabTarget::Tail(m) => (
                        "fails to hold",
                        format!("{} tail", s_suffix(&some_mon_nam(m, locale))),
                    ),
                };
                format!("{whose} {verb} attempt {how} {whom}!")
            }
            Locale::Uk => {
                let who = magr.map_or("Ви".to_owned(), |m| monnam_cap(m, locale));
                match target {
                    GrabTarget::You => {
                        format!("{who} намагається схопити вас, але проходить крізь вас!")
                    }
                    GrabTarget::Mon(m) => {
                        format!("{who}: хватка проходить крізь {}!", mon_nam(m, locale))
                    }
                    GrabTarget::Tail(m) => {
                        format!("{who}: хвіст ({}) не втримати!", some_mon_nam(m, locale))
                    }
                }
            }
        }
    }

    /// C `mhitm_ad_phys` (uhitm.c:4030): a hug takes hold of the hero.
    pub fn grabs_you(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} grabs you!"),
            Locale::Uk => format!("{who} хапає вас!"),
        }
    }

    /// C `mhitm_ad_phys` (uhitm.c:4035): the hold tightens; `choked` for a
    /// rope golem.
    pub fn being_squeezed(choked: bool, locale: Locale) -> &'static str {
        match (locale, choked) {
            (Locale::En, true) => "You are being choked.",
            (Locale::En, false) => "You are being crushed.",
            (Locale::Uk, true) => "Вас душать.",
            (Locale::Uk, false) => "Вас розчавлюють.",
        }
    }

    /// C `mhitm_ad_phys` (uhitm.c:4050): "The orc hits you with the
    /// cockatrice corpse."; `species` is C's `pmnames[NEUTRAL]`.
    pub fn hits_you_with_corpse(mon: &MonsterView, species: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} hits you with the {species} corpse."),
            Locale::Uk => format!("{who} б'є вас трупом ({}).", tn(species, locale)),
        }
    }

    /// C `mhitm_ad_phys` (uhitm.c:4077): a silver weapon on a hero who
    /// hates silver.
    pub fn silver_sears_flesh(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The silver sears your flesh!",
            Locale::Uk => "Срібло обпікає вашу плоть!",
        }
    }

    /// C `mhitm_ad_phys` (uhitm.c:4104): a pudding-form hero divides.
    pub fn you_divide(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You divide as {whom} hits you!"),
            Locale::Uk => format!("Ви розділяєтеся від удару: {whom}!"),
        }
    }

    /// C `mhitm_ad_phys` (uhitm.c:4167): an artifact blow seen between two
    /// monsters; `whom` is C's `mon_nam_too`.
    pub fn mon_hits_mon(magr: &MonsterView, whom: &str, locale: Locale) -> String {
        let who = monnam_cap(magr, locale);
        match locale {
            Locale::En => format!("{who} hits {whom}."),
            Locale::Uk => format!("{who} влучає: {whom}."),
        }
    }
}

fn wild_miss_en(who: &str, how: WildMiss) -> String {
    let invis = |i: bool| if i { "invisible " } else { "" };
    match how {
        WildMiss::TriesToTouch => format!("{who} tries to touch you and misses!"),
        WildMiss::Wildly(l) => {
            let swings = match l {
                Lunge::Snaps => "snaps",
                Lunge::Kicks => "kicks",
                Lunge::Lunges => "lunges",
                Lunge::Swings => "swings",
            };
            format!("{who} {swings} wildly and misses!")
        }
        WildMiss::SpotBeside => format!("{who} attacks a spot beside you."),
        WildMiss::ThinAir => format!("{who} strikes at thin air!"),
        WildMiss::EmptyWater => format!("{who} strikes at empty water!"),
        WildMiss::ReachesInWater => format!("{who} reaches towards your distorted image."),
        WildMiss::FooledByWater => format!("{who} is fooled by water reflections and misses!"),
        WildMiss::SmilesAtImage {
            engagingly,
            invisible,
        } => {
            let how = if engagingly {
                "engagingly"
            } else {
                "seductively"
            };
            format!(
                "{who} smiles {how} at your {}displaced image...",
                invis(invisible)
            )
        }
        WildMiss::StrikesAtImage { invisible } => {
            format!(
                "{who} strikes at your {}displaced image and misses you!",
                invis(invisible)
            )
        }
    }
}

fn wild_miss_uk(who: &str, how: WildMiss) -> String {
    let invis = |i: bool, dat: bool| match (i, dat) {
        (false, _) => "",
        (true, true) => "невидимому ",
        (true, false) => "невидимий ",
    };
    match how {
        WildMiss::TriesToTouch => format!("{who} намагається торкнутися вас і промахується!"),
        WildMiss::Wildly(l) => {
            let swings = match l {
                Lunge::Snaps => "клацає зубами",
                Lunge::Kicks => "брикається",
                Lunge::Lunges => "кидається",
                Lunge::Swings => "замахується",
            };
            format!("{who} навмання {swings} і промахується!")
        }
        WildMiss::SpotBeside => format!("{who} атакує місце поруч із вами."),
        WildMiss::ThinAir => format!("{who} б'є в порожнечу!"),
        WildMiss::EmptyWater => format!("{who} б'є в порожню воду!"),
        WildMiss::ReachesInWater => format!("{who} тягнеться до вашого спотвореного образу."),
        WildMiss::FooledByWater => {
            format!("{who} обманюється відблисками у воді й промахується!")
        }
        WildMiss::SmilesAtImage {
            engagingly,
            invisible,
        } => {
            let how = if engagingly {
                "привабливо"
            } else {
                "спокусливо"
            };
            format!(
                "{who} {how} усміхається вашому {}зміщеному образу...",
                invis(invisible, true)
            )
        }
        WildMiss::StrikesAtImage { invisible } => {
            format!(
                "{who} б'є ваш {}зміщений образ і не влучає у вас!",
                invis(invisible, false)
            )
        }
    }
}
