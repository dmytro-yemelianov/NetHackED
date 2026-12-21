//! A monster's name (C do_name.c `x_monnam` and its wrappers) over the facts of a
//! [`MonsterView`]. The sim builds the view (`SimulationWorld::monster_view`);
//! whoever asks chooses the article, the adjective and what to leave out.

use nethacked_types::Locale;

use crate::grammar::{just_an, s_suffix};
use crate::{capitalize_first, tn, Messages};

pub mod look;
mod naming;
mod pronoun;

pub use pronoun::{gender, mon_nam_too, monverbself, pronoun_gender, Sex};

/// C `ARTICLE_*` (hack.h:1010).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Article {
    None,
    The,
    A,
    /// "your" on pets, "the" on everything else.
    Your,
}

/// C `SUPPRESS_IT` (hack.h:1016): name a monster that is not spotted too.
pub const SUPPRESS_IT: u32 = 0x01;
/// C `SUPPRESS_INVISIBLE` (hack.h:1017): without "invisible".
pub const SUPPRESS_INVISIBLE: u32 = 0x02;
/// C `SUPPRESS_HALLUCINATION` (hack.h:1018): the true name.
pub const SUPPRESS_HALLUCINATION: u32 = 0x04;
/// C `SUPPRESS_SADDLE` (hack.h:1019): without "saddled".
pub const SUPPRESS_SADDLE: u32 = 0x08;
/// C `SUPPRESS_MAPPEARANCE` (hack.h:1020): what it is, not the monster it
/// poses as.
pub const SUPPRESS_MAPPEARANCE: u32 = 0x10;
/// C `EXACT_NAME` (hack.h:1021): all of the above.
pub const EXACT_NAME: u32 = 0x1F;
/// C `SUPPRESS_NAME` (hack.h:1022): without the name the hero gave it.
pub const SUPPRESS_NAME: u32 = 0x20;
/// C `AUGMENT_IT` (hack.h:1023): "someone" or "something" for "it".
pub const AUGMENT_IT: u32 = 0x40;

/// What the renderers need to know of a monster.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MonsterView {
    /// It is the hero herself: "you".
    pub hero: bool,
    /// The species' name by the monster's sex (C `mon_pmname`).
    pub name: String,
    /// The species it poses as (C `M_AP_MONSTER`).
    pub disguise: Option<String>,
    /// The name the hero gave it (C `MGIVENNAME`).
    pub given_name: Option<String>,
    /// A shopkeeper's own name (C `shkname`).
    pub keeper: Option<Keeper>,
    /// C `Hallucination`: the hero hallucinates (do_name.c:861).
    pub hallucinating: bool,
    /// The rank of a player monster (C `rank_of`); none in the endgame, where
    /// its role is named.
    pub rank: Option<String>,
    /// C `canspotmon`: the hero sees or senses it.
    pub spotted: bool,
    pub tame: bool,
    /// C `minvis`.
    pub invisible: bool,
    /// It wears a saddle, and the hero can see that.
    pub saddled: bool,
    /// It is the hero's steed.
    pub steed: bool,
    /// It has engulfed the hero.
    pub engulfer: bool,
    /// The game is over: every monster has its name.
    pub game_over: bool,
    /// C `ispriest` or `isminion`.
    pub priest: bool,
    /// C `is_mplayer`.
    pub player_monster: bool,
    /// C `type_is_pname`: the species' name is a proper one (Medusa).
    pub proper_name: bool,
    /// C `G_UNIQ`: there is one of them.
    pub unique: bool,
    pub wizard_of_yendor: bool,
    pub ghost: bool,
    /// C's `s_one` in `x_monnam`: unseen it is "someone", not "something".
    pub someone: bool,
    /// C `gender`.
    pub sex: Sex,
    /// "he" or "she" when spotted, not "it" (C `pronoun_gender`).
    pub gendered: bool,
    /// A high cleric on the Astral Plane seen from afar (C `distant_monnam`).
    pub concealed: bool,
}

/// What a shopkeeper's name is made of (C `shkname`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keeper {
    pub name: String,
    /// It has a shopkeeper's shape.
    pub usual: bool,
}

/// What `x_monnam` has decided about a name before it is put into words.
struct Parts<'a> {
    view: &'a MonsterView,
    article: Article,
    adjective: Option<&'a str>,
    invisible: bool,
    saddled: bool,
    /// The type's name, by the monster's disguise if that counts.
    pm_name: &'a str,
    given: Option<&'a str>,
    called: bool,
}

/// C `x_monnam(mtmp, article, adjective, suppress, called)`: the monster-naming
/// function below all others; `suppress` is a sum of `SUPPRESS_*` and
/// [`AUGMENT_IT`].
// C: do_name.c x_monnam
pub fn x_monnam(
    view: &MonsterView,
    mut article: Article,
    adjective: Option<&str>,
    mut suppress: u32,
    called: bool,
    locale: Locale,
) -> String {
    if view.hero {
        return match locale {
            Locale::En => "you".into(),
            Locale::Uk => "ви".into(),
        };
    }
    if article == Article::Your && !view.tame {
        article = Article::The;
    }
    if view.engulfer {
        article = Article::The;
        suppress |= SUPPRESS_INVISIBLE;
    }
    let without = |bits: u32| suppress & bits != 0;
    let known = view.spotted || view.steed || view.engulfer || view.game_over;
    if !known && article != Article::Your && !without(SUPPRESS_IT) {
        return unseen(
            view.someone && without(AUGMENT_IT),
            without(AUGMENT_IT),
            locale,
        )
        .into();
    }
    // C do_hallu, under which no shopkeeper is seen; an ended game names truly (do_name.c:846-847)
    let hallu = view.hallucinating && !view.game_over && !without(SUPPRESS_HALLUCINATION);
    // not modelled: a hallucinating hero's names (rndmonnam, bogusmon), who
    // sees no given name either (M8)
    let disguise = view.disguise.as_deref();
    let disguise = disguise.filter(|_| !without(SUPPRESS_MAPPEARANCE));
    // not modelled: priestname, "the priest of Crom", "the guardian Angel of
    // Crom" (M5c): the type's name, which no given one replaces
    let priest = view.priest && disguise.is_none();
    let nameless = priest || (without(SUPPRESS_NAME) && !view.proper_name);
    let parts = Parts {
        view,
        article,
        adjective,
        invisible: view.invisible && !without(SUPPRESS_INVISIBLE),
        saddled: view.saddled && !without(SUPPRESS_SADDLE) && !priest,
        pm_name: disguise.unwrap_or(&view.name),
        given: view.given_name.as_deref().filter(|_| !nameless),
        called,
    };
    match (&view.keeper, locale) {
        (Some(keeper), _) if !hallu && disguise.is_none() => parts.shopkeeper(keeper, locale),
        (_, Locale::En) => parts.english(),
        (_, Locale::Uk) => parts.ukrainian(),
    }
}

/// C `x_monnam`'s "it" (do_name.c:880): a monster the hero does not spot.
/// Ukrainian says "щось", which keeps its form as a subject and as an object.
pub fn unseen_monster(locale: Locale) -> &'static str {
    match locale {
        Locale::En => "it",
        Locale::Uk => "щось",
    }
}

/// [`unseen_monster`], or where that is `augmented` "someone" for a humanoid
/// with a mind and "something" for the rest.
// C: part of `x_monnam` (do_name.c)
fn unseen(someone: bool, augmented: bool, locale: Locale) -> &'static str {
    match (locale, someone, augmented) {
        (_, _, false) => unseen_monster(locale),
        (Locale::En, true, true) => "someone",
        (Locale::En, false, true) => "something",
        (Locale::Uk, true, true) => "хтось",
        (Locale::Uk, false, true) => "щось",
    }
}

impl Parts<'_> {
    /// A shopkeeper has his own name; an unusual one his looks too:
    /// "Asidonhopo the invisible shopkeeper".
    // C: part of `x_monnam` (do_name.c)
    fn shopkeeper(&self, keeper: &Keeper, locale: Locale) -> String {
        let name = &keeper.name;
        match (self.adjective, locale) {
            (Some(adjective), Locale::En) if self.article == Article::The => {
                return format!("the {adjective} {name}");
            }
            (Some(adjective), Locale::Uk) if self.article == Article::The => {
                return with_state_uk(name, adjective);
            }
            _ if keeper.usual && !self.invisible => return name.clone(),
            _ => {}
        }
        match locale {
            Locale::En => {
                let invisible = if self.invisible { "invisible " } else { "" };
                format!("{name} the {invisible}{}", self.pm_name)
            }
            Locale::Uk if self.invisible => {
                format!("{name} ({}, невидиме)", tn(self.pm_name, locale))
            }
            Locale::Uk => format!("{name} ({})", tn(self.pm_name, locale)),
        }
    }

    /// The adjectives, then the name, then the article.
    // C: part of `x_monnam` (do_name.c)
    fn english(&self) -> String {
        let words = [
            self.adjective,
            self.invisible.then_some("invisible"),
            self.saddled.then_some("saddled"),
        ];
        let mut buf: String = words
            .into_iter()
            .flatten()
            .map(|w| format!("{w} "))
            .collect();
        let has_adjectives = !buf.is_empty();
        let mut article = self.article;
        let (name, name_at_start) = self.english_name();
        // "<name> the <adjective> <invisible> <saddled> <rank>"
        let titled = self.view.player_monster && self.given.is_some() && !self.called;
        match split_title(&name).filter(|_| titled) {
            Some((who, rank)) => {
                buf = format!("{who}{buf}{rank}");
                article = Article::None;
            }
            None => buf += &name,
        }
        if name_at_start && (article == Article::Your || !has_adjectives) {
            article = match self.view.wizard_of_yendor {
                true => Article::The,
                false => Article::None,
            };
        } else if self.view.unique && article == Article::A {
            article = Article::The;
        }
        let head = match article {
            Article::None => "",
            Article::The => "the ",
            Article::A => just_an(&buf),
            Article::Your => "your ",
        };
        format!("{head}{buf}")
    }

    /// The name without adjectives, and whether it starts with a proper one.
    fn english_name(&self) -> (String, bool) {
        let (view, pm_name) = (self.view, self.pm_name);
        match (self.given, &view.rank) {
            (Some(name), _) if view.ghost => (format!("{} ghost", s_suffix(name)), true),
            (Some(name), _) if self.called => {
                (format!("{pm_name} called {name}"), view.proper_name)
            }
            (Some(name), _) => (name.into(), true),
            (None, Some(rank)) => (rank.to_lowercase(), false),
            (None, None) => (pm_name.into(), view.proper_name),
        }
    }

    /// Without articles; the gender of a name is not known here, so what
    /// state a monster is in stands behind the name in the neuter.
    fn ukrainian(&self) -> String {
        let (view, loc) = (self.view, Locale::Uk);
        let pm_name = tn(self.pm_name, loc);
        let mut name = match (self.given, &view.rank) {
            (Some(name), _) if view.ghost || self.called => format!("{pm_name} на ім'я {name}"),
            (Some(name), _) => name.into(),
            (None, Some(rank)) => Messages::rank_title(rank, loc).to_lowercase(),
            (None, None) => pm_name,
        };
        let states = [
            self.invisible.then_some("invisible"),
            self.saddled.then_some("saddled"),
        ];
        for state in self
            .adjective
            .into_iter()
            .chain(states.into_iter().flatten())
        {
            name = with_state_uk(&name, state);
        }
        name
    }
}

/// "<who> the " and the rest of the name of a player monster in the endgame.
fn split_title(name: &str) -> Option<(&str, &str)> {
    let the = " the ";
    let at = name.to_ascii_lowercase().find(the)?;
    Some(name.split_at(at + the.len()))
}

/// An adjective C gives `x_monnam`, with a Ukrainian `name`: "бідолаха" before
/// it, the rest behind it in brackets.
fn with_state_uk(name: &str, adjective: &str) -> String {
    let state = match adjective {
        "poor" => return format!("бідолаха {name}"),
        "angry" => "сердите",
        "beautiful" => "прекрасне",
        "big" => "велике",
        "bite-covered" => "покусане",
        "blind" | "blinded" => "засліплене",
        "falling" => "що падає",
        "hurtling" => "що летить",
        "immobile" => "нерухоме",
        "invisible" => "невидиме",
        "peaceful" => "мирне",
        "plain" => "непоказне",
        "saddled" => "осідлане",
        "seemingly dead" => "на вигляд мертве",
        "sleeping" => "спить",
        other => other,
    };
    format!("{name} ({state})")
}

/// The saddle is left out beside a given name.
fn no_saddle(view: &MonsterView) -> u32 {
    match view.given_name {
        Some(_) => SUPPRESS_SADDLE,
        None => 0,
    }
}

/// C `l_monnam(mon)`: "newt", "it", "invisible orc", "dog called Fido".
// C: do_name.c l_monnam
pub fn l_monnam(view: &MonsterView, locale: Locale) -> String {
    x_monnam(view, Article::None, None, no_saddle(view), true, locale)
}

/// C `mon_nam(mon)`: "the newt", "it", "the invisible orc", "Fido".
// C: do_name.c mon_nam
pub fn mon_nam(view: &MonsterView, locale: Locale) -> String {
    x_monnam(view, Article::The, None, no_saddle(view), false, locale)
}

/// C `noit_mon_nam(mon)`: "your newt" or "the newt", spotted or not.
// C: do_name.c noit_mon_nam
pub fn noit_mon_nam(view: &MonsterView, locale: Locale) -> String {
    let suppress = no_saddle(view) | SUPPRESS_IT;
    x_monnam(view, Article::Your, None, suppress, false, locale)
}

/// C `some_mon_nam(mon)`: [`mon_nam`] with "someone" or "something" for "it".
// C: do_name.c some_mon_nam
pub fn some_mon_nam(view: &MonsterView, locale: Locale) -> String {
    let suppress = no_saddle(view) | AUGMENT_IT;
    x_monnam(view, Article::The, None, suppress, false, locale)
}

/// C `Monnam(mon)`: [`mon_nam`] at the start of a sentence.
// C: do_name.c Monnam
pub fn monnam_cap(view: &MonsterView, locale: Locale) -> String {
    capitalize_first(&mon_nam(view, locale))
}

/// C `noit_Monnam(mon)`: [`noit_mon_nam`] at the start of a sentence.
// C: do_name.c noit_Monnam
pub fn noit_monnam_cap(view: &MonsterView, locale: Locale) -> String {
    capitalize_first(&noit_mon_nam(view, locale))
}

/// C `Some_Monnam(mon)`: [`some_mon_nam`] at the start of a sentence.
// C: do_name.c Some_Monnam
pub fn some_monnam_cap(view: &MonsterView, locale: Locale) -> String {
    capitalize_first(&some_mon_nam(view, locale))
}

/// C `xkilled`'s name of whom the hero kills (mon.c:3507): "it", "the jackal",
/// "the poor kitten", "poor Fido".
// C: part of `xkilled` (mon.c)
pub fn victim_nam(view: &MonsterView, locale: Locale) -> String {
    if !view.spotted && !view.engulfer {
        return unseen_monster(locale).into();
    }
    if !view.tame {
        return mon_nam(view, locale);
    }
    let article = match view.given_name {
        Some(_) => Article::None,
        None => Article::The,
    };
    x_monnam(view, article, Some("poor"), no_saddle(view), false, locale)
}

/// C `domove_swap_with_pet`'s name of a `peaceful` monster that the hero swaps
/// places with (hack.c:2169): "your kitten", "the peaceful gnome".
// C: part of `domove_swap_with_pet` (hack.c)
pub fn swapped_nam(view: &MonsterView, peaceful: bool, locale: Locale) -> String {
    let article = match (view.tame, &view.given_name, view.proper_name) {
        (true, ..) => Article::Your,
        (false, None, false) => Article::The,
        _ => Article::None,
    };
    let adjective = (peaceful && !view.tame).then_some("peaceful");
    x_monnam(view, article, adjective, no_saddle(view), false, locale)
}

/// [`mon_nam`] under the name of X1's seam.
// C: do_name.c mon_nam
pub fn monnam(view: &MonsterView, locale: Locale) -> String {
    mon_nam(view, locale)
}

/// C `noname_monnam(mon, article)`: "a dog" rather than "Fido".
// C: do_name.c noname_monnam
pub fn noname_monnam(view: &MonsterView, article: Article, locale: Locale) -> String {
    x_monnam(view, article, None, SUPPRESS_NAME, false, locale)
}

/// C `m_monnam(mon)`: "newt", "Fido", whether the hero sees it or not.
// C: do_name.c m_monnam
pub fn m_monnam(view: &MonsterView, locale: Locale) -> String {
    x_monnam(view, Article::None, None, EXACT_NAME, false, locale)
}

/// C `y_monnam(mon)`: "your kitten", "the newt", "Fido".
// C: do_name.c y_monnam
pub fn y_monnam(view: &MonsterView, locale: Locale) -> String {
    let article = match view.tame {
        true => Article::Your,
        false => Article::The,
    };
    // "saddled" is redundant when mounted
    let suppress = match view.steed {
        true => SUPPRESS_SADDLE,
        false => no_saddle(view),
    };
    x_monnam(view, article, None, suppress, false, locale)
}

/// C `YMonnam(mon)`: [`y_monnam`] at the start of a sentence.
// C: do_name.c YMonnam
pub fn y_monnam_cap(view: &MonsterView, locale: Locale) -> String {
    capitalize_first(&y_monnam(view, locale))
}

/// C `Adjmonnam(mon, adj)`: "The poor newt", "The poor Fido".
// C: do_name.c Adjmonnam
pub fn adjmonnam_cap(view: &MonsterView, adjective: &str, locale: Locale) -> String {
    let adjective = Some(adjective);
    let name = x_monnam(
        view,
        Article::The,
        adjective,
        no_saddle(view),
        false,
        locale,
    );
    capitalize_first(&name)
}

/// C `a_monnam(mon)`: "a newt", "an invisible orc", "Fido".
// C: do_name.c a_monnam
pub fn a_monnam(view: &MonsterView, locale: Locale) -> String {
    x_monnam(view, Article::A, None, no_saddle(view), false, locale)
}

/// C `Amonnam(mon)`: [`a_monnam`] at the start of a sentence.
// C: do_name.c Amonnam
pub fn a_monnam_cap(view: &MonsterView, locale: Locale) -> String {
    capitalize_first(&a_monnam(view, locale))
}

/// C `distant_monnam(mon, article, buf)`: for looking at and naming a monster;
/// on the Astral Plane a priest does not show from afar whose he is.
// C: do_name.c distant_monnam
pub fn distant_monnam(view: &MonsterView, article: Article, locale: Locale) -> String {
    if !view.concealed {
        return x_monnam(view, article, None, 0, true, locale);
    }
    match (locale, article) {
        (Locale::En, Article::The) => format!("the {}", view.name),
        _ => tn(&view.name, locale),
    }
}
