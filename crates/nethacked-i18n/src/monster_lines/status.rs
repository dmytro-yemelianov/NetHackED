//! The one line about a monster or the hero that a stethoscope and a wand of
//! probing give (C insight.c).

use crate::ending::ordin;
use crate::monnam::look::{hidden_text, Hidden};
use crate::{t_align, Locale, Messages};
use nethacked_types::Alignment;

/// What `mstatusline` and `ustatusline` add, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusNote {
    Tame,
    Peaceful,
    SingleSegment,
    /// The segment she touches and how many there are, the head too.
    Segment(i32, i32),
    Shapechanger,
    Eating,
    Hidden(Hidden),
    Cancelled,
    Confused,
    Blind,
    /// The hero, by a cream pie: blinded by it, or only covered.
    Creamed {
        cover: bool,
    },
    Stunned,
    Asleep,
    CantMove,
    Meditating,
    Scared,
    Trapped,
    Fast,
    VeryFast,
    Slow,
    Invisible,
    DigestingYou,
    SwallowingYou,
    EngulfingYou,
    HoldingYou,
    HeldByYou,
    CarryingYou,
    /// "leg", "legs", or the word for them in its form.
    Injured(String),
    Leashed,
    /// Of food poisoning, of illness.
    Dying {
        food: bool,
        illness: bool,
    },
    Solidifying,
    Slimy,
    Strangled,
    Nauseated,
    /// Her fingers or gloves.
    Slippery(String),
    Concealed,
    Disguised,
    /// `a_monnam` of the one that has her or that she has.
    DigestedBy(String),
    EngulfedBy(String),
    HeldBy(String),
    Holding(String),
    /// In a cloud: of poison gas.
    Cloud(bool),
}

/// The figures of a status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusFigures {
    pub level: i32,
    pub hp: i32,
    pub hp_max: i32,
    pub ac: i32,
}

/// C `size_str`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodySize {
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
    Gigantic,
}

impl Messages {
    /// `who` is `x_monnam`; `align` is C `align_str`, `None` for "unaligned".
    // C: insight.c mstatusline
    pub fn monster_status(
        who: &str,
        align: Option<Alignment>,
        size: BodySize,
        figures: StatusFigures,
        notes: &[StatusNote],
        locale: Locale,
    ) -> String {
        let align = align.map_or(
            if locale == Locale::En {
                "unaligned"
            } else {
                "без світогляду"
            }
            .into(),
            |a| align_word(a, locale),
        );
        let size = size_word(size, locale);
        status(who, &format!("{align}, {size}"), figures, notes, locale)
    }

    /// `record` is C `u.ualign.record`.
    // C: insight.c ustatusline
    pub fn hero_status(
        who: &str,
        align: Alignment,
        record: i32,
        figures: StatusFigures,
        notes: &[StatusNote],
        locale: Locale,
    ) -> String {
        let align = align_word(align, locale);
        let pious = match piously(record, locale) {
            "" => align,
            how => format!("{how} {align}"),
        };
        status(who, &pious, figures, notes, locale)
    }
}

/// C `piousness(FALSE, ...)`: the adverb before the alignment.
// C: insight.c piousness
fn piously(record: i32, locale: Locale) -> &'static str {
    let (en, uk) = match record {
        20.. => ("piously", "благочестиво"),
        14.. => ("devoutly", "віддано"),
        9.. => ("fervently", "палко"),
        4.. => ("stridently", "голосно"),
        3 => ("", ""),
        1.. => ("haltingly", "нерішуче"),
        0 => ("nominally", "номінально"),
        _ => ("insufficiently", "недостатньо"),
    };
    pick(locale, en, uk)
}

/// C `align_str`.
// C: insight.c align_str
fn align_word(align: Alignment, locale: Locale) -> String {
    t_align(align, locale).to_lowercase()
}

/// C `size_str`.
// C: insight.c size_str
fn size_word(size: BodySize, locale: Locale) -> &'static str {
    match size {
        BodySize::Tiny => pick(locale, "tiny", "крихітний розмір"),
        BodySize::Small => pick(locale, "small", "малий розмір"),
        BodySize::Medium => pick(locale, "medium", "середній розмір"),
        BodySize::Large => pick(locale, "large", "великий розмір"),
        BodySize::Huge => pick(locale, "huge", "величезний розмір"),
        BodySize::Gigantic => pick(locale, "gigantic", "гігантський розмір"),
    }
}

fn status(who: &str, what: &str, f: StatusFigures, notes: &[StatusNote], locale: Locale) -> String {
    let StatusFigures {
        level,
        hp,
        hp_max,
        ac,
    } = f;
    let info: String = notes.iter().map(|n| note(n, locale)).collect();
    match locale {
        Locale::En => {
            format!("Status of {who} ({what}):  Level {level}  HP {hp}({hp_max})  AC {ac}{info}.")
        }
        Locale::Uk => {
            format!("Стан: {who} ({what}):  Рівень {level}  HP {hp}({hp_max})  AC {ac}{info}.")
        }
    }
}

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

fn note(note: &StatusNote, locale: Locale) -> String {
    use StatusNote::*;
    let en = locale == Locale::En;
    match note {
        Segment(n, of) if en => format!(", {n}{} of {of} segments", ordin(i64::from(*n))),
        Segment(n, of) => format!(", {n}-й сегмент із {of}"),
        Hidden(hidden) => hidden_text(hidden, locale),
        Creamed { cover: true } => pick(
            locale,
            ", covered by sticky goop",
            ", обличчя в липкій гидоті",
        )
        .into(),
        Creamed { cover: false } => pick(locale, "ed by sticky goop", " від липкої гидоти").into(),
        Injured(legs) if en => format!(", injured {legs}"),
        Injured(_) => ", поранені ноги".into(),
        Dying { food, illness } => dying(*food, *illness, locale),
        Slippery(hands) if en => format!(", slippery {hands}"),
        Slippery(_) => ", слизькі руки".into(),
        DigestedBy(who) if en => format!(", being digested by {who}"),
        EngulfedBy(who) if en => format!(", engulfed by {who}"),
        HeldBy(who) if en => format!(", held by {who}"),
        Holding(who) if en => format!(", holding {who}"),
        DigestedBy(who) => format!(", вас перетравлює {who}"),
        EngulfedBy(who) => format!(", вас поглинає {who}"),
        HeldBy(who) => format!(", вас тримає {who}"),
        Holding(who) => format!(", ви тримаєте: {who}"),
        Cloud(poison) => Messages::in_a_cloud(*poison, locale).into(),
        plain => plain_note(plain, locale).into(),
    }
}

fn plain_note(note: &StatusNote, locale: Locale) -> &'static str {
    use StatusNote::*;
    let (en, uk) = match note {
        Tame => (", tame", ", приручено"),
        Peaceful => (", peaceful", ", мирний"),
        SingleSegment => (", single segment", ", один сегмент"),
        Shapechanger => (", shapechanger", ", перевертень"),
        Eating => (", eating", ", їсть"),
        Cancelled => (", cancelled", ", позбавлено сили"),
        Confused => (", confused", ", спантеличення"),
        Blind => (", blind", ", сліпота"),
        Stunned => (", stunned", ", приголомшення"),
        Asleep => (", asleep", ", спить"),
        CantMove => (", can't move", ", не може рухатися"),
        Meditating => (", meditating", ", медитує"),
        Scared => (", scared", ", налякано"),
        Trapped => (", trapped", ", у пастці"),
        Fast => (", fast", ", швидкість"),
        VeryFast => (", very fast", ", велика швидкість"),
        Slow => (", slow", ", повільність"),
        Invisible => (", invisible", ", невидимість"),
        DigestingYou => (", digesting you", ", перетравлює вас"),
        SwallowingYou => (", swallowing you", ", ковтає вас"),
        EngulfingYou => (", engulfing you", ", поглинає вас"),
        HoldingYou => (", holding you", ", тримає вас"),
        HeldByYou => (", held by you", ", утримується вами"),
        CarryingYou => (", carrying you", ", везе вас"),
        Leashed => (", leashed", ", на повідку"),
        Solidifying => (", solidifying", ", кам\u{2bc}яніння"),
        Slimy => (", becoming slimy", ", перетворення на слиз"),
        Strangled => (", being strangled", ", задуха"),
        Nauseated => (", nauseated", ", нудота"),
        Concealed => (", concealed", ", у схованці"),
        Disguised => (", disguised", ", у маскуванні"),
        _ => ("", ""), // with a word of its own: `note`
    };
    pick(locale, en, uk)
}

fn dying(food: bool, illness: bool, locale: Locale) -> String {
    let from = [
        (food, pick(locale, " food poisoning", " харчового отруєння")),
        (illness, pick(locale, " illness", " хвороби")),
    ];
    let from: Vec<&str> = from
        .iter()
        .filter(|(is, _)| *is)
        .map(|(_, what)| *what)
        .collect();
    let head = pick(locale, ", dying from", ", смерть від");
    format!("{head}{}", from.join(pick(locale, " and", " та")))
}
