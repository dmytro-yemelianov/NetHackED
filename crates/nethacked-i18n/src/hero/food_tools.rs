//! The lines of the pie, the royal jelly, the unicorn horn, the cursed bell
//! and the book flipped through: C apply.c `use_cream_pie`,
//! `use_royal_jelly`, `use_unicorn_horn`, `use_bell`, `flip_through_book`.

use nethacked_types::Locale;

use crate::grammar::{makeplural, otense, the};
use crate::{capitalize_first, Messages};

/// The lines that name nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FoodToolLine {
    SuddenlyTrippy,
    SuddenlyConfused,
    Facial,
    /// Goop on a face without a pie on it, or on one with.
    Goop,
    MoreGoop,
    CantSeeThroughGoop,
    SoggyPages,
    PagesTremble,
    PagesFreshlyPicked,
    PagesRough,
    BlankNoPlot,
    BlankBook,
    AnimatedInitials,
    NovelInteresting,
}

impl FoodToolLine {
    /// The line in the player's language.
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = self.both();
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// The line in English and in Ukrainian.
    fn both(self) -> (&'static str, &'static str) {
        match self {
            Self::SuddenlyTrippy => ("You suddenly feel trippy.", "Вас раптом починає торкати."),
            Self::SuddenlyConfused => (
                "You suddenly feel confused.",
                "Ви раптом відчуваєте розгубленість.",
            ),
            Self::Facial => (
                "You give yourself a facial.",
                "Ви робите собі маску для обличчя.",
            ),
            Self::Goop => (
                "There's sticky goop all over your face.",
                "Усе ваше обличчя в липкій гидоті.",
            ),
            Self::MoreGoop => (
                "There's more sticky goop all over your face.",
                "На вашому обличчі ще більше липкої гидоти.",
            ),
            Self::CantSeeThroughGoop => (
                "You can't see through all the sticky goop on your face.",
                "Ви нічого не бачите крізь липку гидоту на обличчі.",
            ),
            Self::SoggyPages => (
                "You don't want to get the pages even more soggy, do you?",
                "Ви ж не хочете, щоб сторінки розмокли ще більше?",
            ),
            Self::PagesTremble => (
                "You feel the pages tremble.",
                "Ви відчуваєте, як тремтять сторінки.",
            ),
            Self::PagesFreshlyPicked => (
                "The pages feel freshly picked.",
                "Сторінки на дотик ніби щойно зірвані.",
            ),
            Self::PagesRough => (
                "The pages feel rough and dry.",
                "Сторінки на дотик шорсткі й сухі.",
            ),
            Self::BlankNoPlot => (
                "This spellbook doesn't have much of a plot.",
                "Сюжет у цієї книги заклинань так собі.",
            ),
            Self::BlankBook => (
                "This spellbook has nothing written in it.",
                "У цій книзі заклинань нічого не написано.",
            ),
            Self::AnimatedInitials => (
                "You enjoy the animated initials.",
                "Ви милуєтеся рухливими буквицями.",
            ),
            Self::NovelInteresting => (
                "This looks like it might be interesting to read.",
                "Схоже, це було б цікаво почитати.",
            ),
        }
    }
}

impl Messages {
    /// C use_cream_pie: "You immerse your face in one of the cream pies.";
    /// `pie` is `xname` of the one.
    pub fn immerse_face(pie: &str, several: bool, locale: Locale) -> String {
        match (locale, several) {
            (Locale::En, true) => {
                let pies = makeplural(&the(pie));
                format!("You immerse your face in one of {pies}.")
            }
            (Locale::En, false) => format!("You immerse your face in {}.", the(pie)),
            (Locale::Uk, _) => format!("Ви занурюєте обличчя: {pie}."),
        }
    }

    /// C use_royal_jelly: "You smear royal jelly all over your egg."
    pub fn smear_royal_jelly(yname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You smear royal jelly all over {yname}."),
            Locale::Uk => format!("Ви обмазуєте маточним молочком: {yname}."),
        }
    }

    /// C use_royal_jelly: "The egg quivers briefly." or "feebly.".
    pub fn egg_quivers(xname: &str, many: bool, feebly: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = otense(many, "quiver");
                let how = if feebly { "feebly" } else { "briefly" };
                format!("The {xname} {verb} {how}.")
            }
            Locale::Uk => {
                let how = if feebly {
                    "ледь здригається"
                } else {
                    "на мить здригається"
                };
                capitalize_first(&format!("{xname} {how}."))
            }
        }
    }

    /// C flip_through_book: "You flip through the pages of the spellbook."
    pub fn flip_through_pages(book: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You flip through the pages of {book}."),
            Locale::Uk => format!("Ви гортаєте сторінки: {book}."),
        }
    }

    /// C flip_through_book, after `You_hear`'s `you_hear`: the sound of the
    /// Book of the Dead.
    pub fn hears_pages(you_hear: &str, halluc: bool, locale: Locale) -> String {
        match (locale, halluc) {
            (Locale::En, true) => {
                format!("{you_hear} the pages make an unpleasant chuckling sound.")
            }
            (Locale::En, false) => {
                format!("{you_hear} the pages make an unpleasant rustling sound.")
            }
            (Locale::Uk, true) => format!("{you_hear}, як сторінки неприємно хихочуть."),
            (Locale::Uk, false) => format!("{you_hear}, як сторінки неприємно шелестять."),
        }
    }

    /// C flip_through_book: the Book of the Dead glows for a deaf hero.
    pub fn pages_glow_red(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You see the pages glow faintly red.",
            Locale::Uk => "Ви бачите, як сторінки ледь світяться червоним.",
        }
    }

    /// C flip_through_book: how faded the ink is, `fade` of C's `fadeness[]`.
    pub fn book_ink(magical: bool, fade: usize, locale: Locale) -> String {
        const FADENESS: [(&str, &str); 5] = [
            ("fresh", "свіже"),
            ("slightly faded", "трохи вицвіле"),
            ("very faded", "дуже вицвіле"),
            ("extremely faded", "украй вицвіле"),
            ("barely visible", "ледь видиме"),
        ];
        let (en, uk) = FADENESS[fade.min(4)];
        match locale {
            Locale::En => {
                let magical = if magical { " magical" } else { "" };
                format!("The{magical} ink in this spellbook is {en}.")
            }
            Locale::Uk => {
                let ink = if magical {
                    "Магічне чорнило"
                } else {
                    "Чорнило"
                };
                format!("{ink} в цій книзі заклинань {uk}.")
            }
        }
    }

    /// C use_bell: "You summon a water nymph!"
    pub fn you_summon(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You summon {who}!"),
            Locale::Uk => format!("Ви прикликали: {who}!"),
        }
    }

    /// C use_bell: `Tobjnam(obj, "have")` with "shattered!".
    pub fn bell_shattered(bell_has: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{bell_has} shattered!"),
            Locale::Uk => format!("{bell_has} розлітається на друзки!"),
        }
    }
}
