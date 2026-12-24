//! Writing with a magic marker (C write.c `dowrite`).

use nethacked_types::{ItemClass, Locale};

use crate::grammar::otense;
use crate::Messages;

/// What `dowrite` calls the paper: its `typeword`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    Scroll,
    Spellbook,
    Novel,
}

impl Paper {
    fn en(self) -> &'static str {
        match self {
            Paper::Scroll => "scroll",
            Paper::Spellbook => "spellbook",
            Paper::Novel => "book",
        }
    }
}

/// A line of `dowrite` that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerLine {
    NeedHands,
    CantWriteThat,
    Obscene,
    NoMereAdventurer,
    NotEnoughInformation,
    TooDry,
    DriesOut,
    BookLeftUnfinished,
    ScrollUseless,
    /// A failure, of one who wrote by the label or by the name.
    FailToWrite,
    DontKnowHow,
    MyDiary,
    FailBlind,
    GiveUp,
    TearItUp,
}

impl MarkerLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::NeedHands => (
                "You need hands to be able to write!",
                "Щоб писати, потрібні руки!",
            ),
            Self::CantWriteThat => ("You can't write that!", "Такого писати не можна!"),
            Self::Obscene => ("It's obscene!", "Це непристойно!"),
            Self::NoMereAdventurer => (
                "No mere dungeon adventurer could write that.",
                "Звичайному шукачеві пригод такого не написати.",
            ),
            Self::NotEnoughInformation => (
                "Unfortunately you don't have enough information to go on.",
                "На жаль, ви знаєте про це замало.",
            ),
            Self::TooDry => (
                "Your marker is too dry to write that!",
                "Ваш маркер надто сухий, щоб таке написати!",
            ),
            Self::DriesOut => ("Your marker dries out!", "Ваш маркер висихає!"),
            Self::BookLeftUnfinished => (
                "The spellbook is left unfinished and your writing fades.",
                "Книга заклять лишається незакінченою, і написане блякне.",
            ),
            Self::ScrollUseless => (
                "The scroll is now useless and disappears!",
                "Сувій тепер ні на що не годиться і зникає!",
            ),
            Self::FailToWrite => ("You fail to write that.", "Вам не вдається це написати."),
            Self::DontKnowHow => (
                "You don't know how to write that.",
                "Ви не знаєте, як це написати.",
            ),
            Self::MyDiary => (
                "You write in your best handwriting:  \"My Diary\", but it quickly fades.",
                "Ви пишете якнайкращим почерком:  \"Мій щоденник\", але напис швидко блякне.",
            ),
            Self::FailBlind => (
                "You fail to write the scroll correctly and it disappears.",
                "Вам не вдається правильно написати сувій, і він зникає.",
            ),
            Self::GiveUp => ("You give up on the idea.", "Ви полишаєте цю думку."),
            Self::TearItUp => ("You tear it up.", "Ви розриваєте її."),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

fn tr(locale: Locale, en: String, uk: String) -> String {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// `who` is `Tobjnam(pen)`, `fingers` is `fingers_or_gloves`.
    pub fn slips_from_your(who: &str, plural: bool, fingers: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} {} from your {fingers}.", otense(plural, "slip")),
            format!("{who}: вислизає у вас із рук."),
        )
    }

    pub fn dont_know_if_blank(paper: Paper, locale: Locale) -> String {
        let uk = match paper {
            Paper::Scroll => "цей сувій порожній",
            _ => "ця книга порожня",
        };
        tr(
            locale,
            format!(
                "You don't know whether that {} is blank or not.",
                paper.en()
            ),
            format!("Ви не знаєте, чи {uk}."),
        )
    }

    /// `pen` is `ysimple_name`.
    pub fn no_braille(pen: &str, locale: Locale) -> String {
        let pen = crate::capitalize_first(pen);
        tr(
            locale,
            format!("{pen} can't create braille text."),
            format!("{pen} не пише шрифтом Брайля."),
        )
    }

    pub fn not_blank(paper: Paper, locale: Locale) -> String {
        let uk = match paper {
            Paper::Scroll => "Цей сувій не порожній!",
            _ => "Ця книга не порожня!",
        };
        tr(
            locale,
            format!("That {} is not blank!", paper.en()),
            uk.into(),
        )
    }

    pub fn no_such_paper(paper: Paper, locale: Locale) -> String {
        let uk = match paper {
            Paper::Scroll => "Такого сувою немає!",
            _ => "Такої книги немає!",
        };
        tr(
            locale,
            format!("There is no such {}!", paper.en()),
            uk.into(),
        )
    }

    /// The novel she would write, and does not.
    pub fn great_novel(tearup: bool, hallu: bool, locale: Locale) -> &'static str {
        match (locale, tearup, hallu) {
            (Locale::En, false, false) => {
                "You prepare to write the Great Yendorian Novel, but lack inspiration."
            }
            (Locale::En, false, true) => {
                "You prepare to write the Great Yendorian Novel, but have too much inspiration."
            }
            (Locale::En, true, false) => {
                "You try to write the Great Yendorian Novel, but lack inspiration."
            }
            (Locale::En, true, true) => {
                "You try to write the Great Yendorian Novel, but have too much inspiration."
            }
            (Locale::Uk, false, false) => {
                "Ви збираєтеся писати Великий єндорський роман, але вам бракує натхнення."
            }
            (Locale::Uk, false, true) => {
                "Ви збираєтеся писати Великий єндорський роман, але натхнення забагато."
            }
            (Locale::Uk, true, false) => {
                "Ви пробуєте писати Великий єндорський роман, але вам бракує натхнення."
            }
            (Locale::Uk, true, true) => {
                "Ви пробуєте писати Великий єндорський роман, але натхнення забагато."
            }
        }
    }

    pub fn fan_fiction(tearup: bool, hallu: bool, locale: Locale) -> &'static str {
        match (locale, tearup, hallu) {
            (Locale::En, false, false) => "You start to produce really lame fan-fiction.",
            (Locale::En, false, true) => "You start to produce really awesome fan-fiction.",
            (Locale::En, true, false) => "You produce really lame fan-fiction.",
            (Locale::En, true, true) => "You produce really awesome fan-fiction.",
            (Locale::Uk, false, false) => "Ви починаєте писати геть бездарний фанфік.",
            (Locale::Uk, false, true) => "Ви починаєте писати просто неймовірний фанфік.",
            (Locale::Uk, true, false) => "Ви пишете геть бездарний фанфік.",
            (Locale::Uk, true, true) => "Ви пишете просто неймовірний фанфік.",
        }
    }

    /// What a hero who does not know the scroll writes by its name.
    pub fn was_here(name: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{name} was here!"),
            format!("Тут був(-ла) {name}!"),
        )
    }

    pub fn scroll_disappears(text: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You write \"{text}\" and the scroll disappears."),
            format!("Ви пишете \"{text}\", і сувій зникає."),
        )
    }

    /// The new book's look; `into` is what it is made of.
    // C: write.c new_book_description
    pub fn spellbook_warps(descr: &str, locale: Locale) -> String {
        let into = matches!(descr, "parchment" | "vellum" | "cloth");
        tr(
            locale,
            format!(
                "The spellbook warps strangely, then turns {}{descr}.",
                if into { "into " } else { "" }
            ),
            format!(
                "Книга заклять дивно викривляється, а тоді набуває нового вигляду: {}.",
                crate::objnam::look_text_uk(ItemClass::Spellbook, descr)
            ),
        )
    }

    /// `the` is `The(aobjnam(new_obj, "slip"))`.
    pub fn slips_out_of_grasp(slips: &str, locale: Locale) -> String {
        tr(
            locale,
            format!(
                "Oops!  {} out of your grasp!",
                crate::grammar::cap_the(slips)
            ),
            format!("Ой!  {slips}: вислизає у вас із рук!"),
        )
    }
}
