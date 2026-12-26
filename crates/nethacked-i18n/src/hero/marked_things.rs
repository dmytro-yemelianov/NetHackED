//! What is written on the odd things C read.c `doread` reads: the cookie, the
//! conical hats, the credit card, the marker, the Orb of Fate, the candy bar.

use nethacked_types::generated::grammar::CANDY_WRAPPERS;
use nethacked_types::Locale;

use crate::Messages;

/// C `card_msgs[]`; the last is the artifact's.
const CARD_MSGS: [&str; 14] = [
    "Leprechaun Gold Tru$t - Shamrock Card",
    "Magic Memory Vault Charge Card",
    "Larn National Bank",
    "First Bank of Omega",
    "Bank of Zork - Frobozz Magic Card",
    "Ankh-Morpork Merchant's Guild Barter Card",
    "Ankh-Morpork Thieves' Guild Unlimited Transaction Card",
    "Ransmannsby Moneylenders Association",
    "Bank of Gehennom - 99% Interest Card",
    "Yendorian Express - Copper Card",
    "Yendorian Express - Silver Card",
    "Yendorian Express - Gold Card",
    "Yendorian Express - Mithril Card",
    "Yendorian Express - Platinum Card",
];

/// The lines of `doread` that name nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MarkedLine {
    CookieBroken,
    EmbossedNumbers,
    EngravedSignature,
    ItIsSigned,
    Odin,
    WrapperBlank,
}

impl MarkedLine {
    /// The line in the player's language.
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::CookieBroken => (
                "You break up the cookie and throw away the pieces.",
                "Ви розламуєте печиво й викидаєте шматочки.",
            ),
            Self::EmbossedNumbers => (
                "You feel the embossed numbers:",
                "Ви намацуєте витиснені цифри:",
            ),
            Self::EngravedSignature => (
                "You feel the engraved signature:",
                "Ви намацуєте вирізьблений підпис:",
            ),
            Self::ItIsSigned => ("It is signed:", "Тут підпис:"),
            Self::Odin => ("\"Odin.\"", "\"Одін.\""),
            Self::WrapperBlank => (
                "The candy bar's wrapper is blank.",
                "На обгортці батончика нічого не написано.",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

impl Messages {
    /// C doread of a hat with nothing on it; `hat` is `simpleonames`.
    pub fn nothing_to_read_on(hat: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't find anything to read on this {hat}."),
            Locale::Uk => format!("Ви не знаходите, що тут читати: {hat}."),
        }
    }

    /// C doread of a hat with its word; "wizzard" is so written.
    pub fn hat_reads(hat: &str, dunce: bool, blind: bool, locale: Locale) -> String {
        let word = if dunce { "DUNCE" } else { "WIZZARD" };
        match (locale, blind) {
            (Locale::En, false) => format!("There is writing on the {hat}.  It reads:  {word}."),
            (Locale::En, true) => format!("You feel lettering on the {hat}.  It reads:  {word}."),
            (Locale::Uk, false) => format!("Тут є напис ({hat}).  Він каже:  {word}."),
            (Locale::Uk, true) => format!("Ви намацуєте літери ({hat}).  Напис:  {word}."),
        }
    }

    /// C doread: whose credit card `o_id` is, in quotation marks.
    pub fn card_issuer(o_id: u32, artifact: bool) -> String {
        let last = CARD_MSGS.len() - 1;
        let i = if artifact { last } else { o_id as usize % last };
        format!("\"{}\"", CARD_MSGS[i])
    }

    /// C doread: the number of the credit card `o_id`. C reads `o_id` as an
    /// `int` but for the long product.
    pub fn card_number(o_id: u32) -> String {
        let id = i64::from(o_id as i32);
        format!(
            "\"{}0{} {}{}1 0{}{}0\".",
            id % 89 + 10,
            id % 4,
            (i64::from(o_id) * 499) % 899_999 + 100_000,
            id % 10,
            i64::from(id % 3 == 0),
            i64::from((o_id as i32).wrapping_mul(7)) % 10,
        )
    }

    /// C doread of a can of grease; `can` is `singular(scroll, xname)`.
    pub fn has_no_label(can: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("This {can} has no label."),
            Locale::Uk => format!("Етикетки немає: {can}."),
        }
    }

    /// C doread of a magic marker; `monster` is its red one, by `pmname`.
    pub fn marker_label(monster: &str) -> String {
        let upwords: Vec<String> = monster.split(' ').map(crate::capitalize_first).collect();
        let red = upwords.join(" ");
        format!("\"Magic Marker(TM) {red} Red Ink Marker Pen.  Water Soluble.\"")
    }

    /// C doread of a candy bar: what its wrapper says; `None` when that is
    /// nothing.
    pub fn wrapper_reads(spe: i32, locale: Locale) -> Option<String> {
        let i = usize::try_from(spe).unwrap_or(0) % CANDY_WRAPPERS.len();
        let text = Some(CANDY_WRAPPERS[i]).filter(|t| !t.is_empty())?;
        Some(match locale {
            Locale::En => format!("The wrapper reads: \"{text}\"."),
            Locale::Uk => format!("На обгортці написано: «{text}»."),
        })
    }
}
