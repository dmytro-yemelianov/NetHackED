//! What `;` says of a monster (C pager.c `look_at_monster`, `lookat`,
//! `do_screen_description`). The sim decides the parts; the words are here.

use nethacked_types::Locale;

use crate::{an, makeplural, surface_uk, t_explain, tn, Messages};

/// "tame " or "peaceful " before the name (pager.c:440).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attitude {
    /// Neither word: a hostile monster, or one a hallucinating hero cannot
    /// tell.
    Neither,
    Tame,
    Peaceful,
}

/// The monster and the hero hold each other (pager.c:444-451).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// It has swallowed her and digests.
    Swallowing,
    /// It has engulfed her.
    Engulfing,
    /// She, in a sticky form, holds it.
    BeingHeld,
    HoldingYou,
}

/// Why it does not move (pager.c:455-465).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Still {
    CantMove,
    Asleep,
    /// C `STRAT_WAITMASK`.
    Meditating,
}

/// C `mhidden_description` of a monster seen as itself (pager.c:186).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hidden {
    /// The furniture or object it plays, with its article.
    Mimicking(String),
    /// The monster it plays, with its article (C `MHID_ALTMON`).
    Masquerading(String),
    Hiding,
    /// Under the object the map remembers there, with its article;
    /// `None`: "something".
    Under(Option<String>),
    /// On the ceiling (`None`) or on `surface(x, y)`.
    On(Option<&'static str>),
    /// An eel in a pool.
    MurkyWater,
}

/// The parts of `look_at_monster`'s line, in C's order (pager.c:433-482).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonsterLook {
    /// A long worm's tail: whether it is a shopkeeper's ("tail of ").
    pub tail: Option<bool>,
    pub attitude: Attitude,
    /// C `distant_monnam(mtmp, ARTICLE_NONE)`.
    pub name: String,
    pub held: Option<Held>,
    pub still: Option<Still>,
    pub leashed: bool,
    /// C `trapname(tt, FALSE)`.
    pub trapped_in: Option<&'static str>,
    pub hidden: Option<Hidden>,
    /// The cloud it is in, C `mhidden_description` with `MHID_REGION`:
    /// whether it is poison gas.
    pub in_cloud: Option<bool>,
}

/// One way the hero perceives a monster (pager.c:489-551).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeenBy {
    Normal,
    SeeInvisible,
    Infravision,
    Telepathy,
    /// C `MONSEEN_XRAYVIS`.
    Astral,
    Detection,
    /// Warned of it while hallucinating.
    Paranoid,
    /// The species she is warned of, singular.
    WarnedOf(String),
    /// Bits C does not know (`impossible`).
    Unknown(u32),
}

impl Messages {
    /// C `look_at_monster`'s `buf` (pager.c:433-482). C's `monhealthdescr`
    /// is compiled out (pager.c:140) and adds nothing.
    pub fn look_at_monster(look: &MonsterLook, locale: Locale) -> String {
        let mut line = match locale {
            Locale::En => {
                let tail = look
                    .tail
                    .map(|shk| if shk { "tail of " } else { "tail of a " });
                let attitude = match look.attitude {
                    Attitude::Tame => "tame ",
                    Attitude::Peaceful => "peaceful ",
                    Attitude::Neither => "",
                };
                format!("{}{attitude}{}", tail.unwrap_or_default(), look.name)
            }
            Locale::Uk => {
                let tail = if look.tail.is_some() {
                    "хвіст: "
                } else {
                    ""
                };
                let attitude = match look.attitude {
                    Attitude::Tame => " (ручна істота)",
                    Attitude::Peaceful => " (мирна істота)",
                    Attitude::Neither => "",
                };
                format!("{tail}{}{attitude}", look.name)
            }
        };
        line.push_str(look.held.map_or("", |held| held_text(held, locale)));
        line.push_str(look.still.map_or("", |still| still_text(still, locale)));
        if look.leashed {
            line.push_str(pick(locale, ", leashed to you", ", на вашому повідку"));
        }
        if let Some(trap) = look.trapped_in {
            line.push_str(&match locale {
                Locale::En => format!(", trapped in {}", an(trap)),
                Locale::Uk => format!(", у пастці: {}", t_explain(trap, locale)),
            });
        }
        if let Some(hidden) = &look.hidden {
            line.push_str(&hidden_text(hidden, locale));
        }
        if let Some(poison) = look.in_cloud {
            line.push_str(Messages::in_a_cloud(poison, locale));
        }
        line
    }

    /// C `look_at_monster`'s `monbuf` (pager.c:489-551): how the hero
    /// perceives it.
    pub fn seen_by(ways: &[SeenBy], locale: Locale) -> String {
        let text = |way: &SeenBy| -> String {
            let (en, uk) = match way {
                SeenBy::Normal => ("normal vision", "звичайний зір"),
                SeenBy::SeeInvisible => ("see invisible", "бачення невидимого"),
                SeenBy::Infravision => ("infravision", "інфрачервоний зір"),
                SeenBy::Telepathy => ("telepathy", "телепатія"),
                SeenBy::Astral => ("astral vision", "астральний зір"),
                SeenBy::Detection => ("monster detection", "виявлення монстрів"),
                SeenBy::Paranoid => ("paranoid delusion", "параноїдальне марення"),
                SeenBy::WarnedOf(whom) => {
                    return match locale {
                        Locale::En => format!("warned of {}", makeplural(whom)),
                        Locale::Uk => format!("попередження про: {}", tn(whom, locale)),
                    }
                }
                SeenBy::Unknown(bits) => return format!("({bits})"),
            };
            pick(locale, en, uk).into()
        };
        ways.iter().map(text).collect::<Vec<_>>().join(", ")
    }

    /// `do_screen_description` after the name (pager.c:1619).
    pub fn seen_note(seen: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(" [seen: {seen}]"),
            Locale::Uk => format!(" [сприйняття: {seen}]"),
        }
    }

    /// `lookat` of a square around a hero who is swallowed (pager.c:706).
    pub fn interior_of(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("interior of {who}"),
            Locale::Uk => format!("нутрощі: {who}"),
        }
    }

    /// C `invisexplain` (pager.c:63), the mark `I`.
    pub fn unseen_creature_mark(locale: Locale) -> &'static str {
        pick(
            locale,
            "remembered, unseen, creature",
            "запам'ятована, невидима, істота",
        )
    }
}

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

fn held_text(held: Held, locale: Locale) -> &'static str {
    match held {
        Held::Swallowing => pick(locale, ", swallowing you", ", ковтає вас"),
        Held::Engulfing => pick(locale, ", engulfing you", ", поглинає вас"),
        Held::BeingHeld => pick(locale, ", being held", ", утримується вами"),
        Held::HoldingYou => pick(locale, ", holding you", ", тримає вас"),
    }
}

fn still_text(still: Still, locale: Locale) -> &'static str {
    match still {
        Still::CantMove => pick(
            locale,
            ", can't move (paralyzed or sleeping or busy)",
            ", не може рухатися (параліч, сон або зайнятість)",
        ),
        Still::Asleep => pick(locale, ", asleep", ", спить"),
        Still::Meditating => pick(locale, ", meditating", ", медитує"),
    }
}

/// C `mhidden_description` with `MHID_PREFIX | MHID_ARTICLE` (pager.c:204-260).
pub(crate) fn hidden_text(hidden: &Hidden, locale: Locale) -> String {
    match (locale, hidden) {
        (Locale::En, Hidden::Mimicking(what)) => format!(", mimicking {what}"),
        (Locale::Uk, Hidden::Mimicking(what)) => format!(", прикидається: {what}"),
        (Locale::En, Hidden::Masquerading(what)) => format!(", masquerading as {what}"),
        (Locale::Uk, Hidden::Masquerading(what)) => format!(", удає: {what}"),
        (_, Hidden::Hiding) => pick(locale, ", hiding", ", ховається").into(),
        (Locale::En, Hidden::Under(what)) => {
            format!(", hiding under {}", what.as_deref().unwrap_or("something"))
        }
        (Locale::Uk, Hidden::Under(Some(what))) => format!(", ховається під: {what}"),
        (Locale::Uk, Hidden::Under(None)) => ", ховається під чимось".into(),
        (Locale::En, Hidden::On(on)) => format!(", hiding on the {}", on.unwrap_or("ceiling")),
        (Locale::Uk, Hidden::On(on)) => {
            format!(", ховається на {}", on.map_or("стелі", surface_uk))
        }
        (_, Hidden::MurkyWater) => pick(
            locale,
            ", hiding in murky water",
            ", ховається в каламутній воді",
        )
        .into(),
    }
}
