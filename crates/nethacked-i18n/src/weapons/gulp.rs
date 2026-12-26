//! The lines of a hero who takes a monster in (C `uhitm.c` `gulpum` and
//! `start_engulf`).

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monster_lines::Engulfer;
use crate::{capitalize_first, Messages};

/// What the hero's inside does to `Monnam` or `mon_nam` (C `gulpum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GulpLine {
    /// A fog cloud's.
    Laden,
    Unharmed,
    /// `enfolds`, else debris.
    Squashed,
    Pummeled,
    Goo,
    GooHarmless,
    CantSee,
    Crackles,
    Unhurt,
    Chilly,
    Freezing,
    Hot,
    Burning,
    /// C `gulpum`'s digestion.
    Digest,
    TotallyDigest,
    DislikeTaste,
}

impl GulpLine {
    /// English and Ukrainian; `{}` is the monster.
    fn texts(self) -> (&'static str, &'static str) {
        use GulpLine::*;
        match self {
            Laden => (
                "{} is laden with your moisture.",
                "{} просякає вашою вологою.",
            ),
            Unharmed => ("{} seems unharmed.", "{}: схоже, без ушкоджень."),
            Squashed => ("{} is being squashed!", "{}: ви розчавлюєте!"),
            Pummeled => (
                "{} is pummeled with your debris!",
                "{}: ваше сміття б'є з усіх боків!",
            ),
            Goo => (
                "{} is covered with your goo!",
                "{}: з голови до п'ят у вашому слизу!",
            ),
            GooHarmless => ("It seems harmless to {}.", "Для {} це, схоже, нешкідливо."),
            CantSee => ("{} can't see in there!", "{} нічого там не бачить!"),
            Crackles => (
                "The air around {} crackles with electricity.",
                "Повітря навколо {} потріскує від електрики.",
            ),
            Unhurt => ("{} seems unhurt.", "{}: схоже, неушкоджено."),
            Chilly => ("{} seems mildly chilly.", "{}: схоже, трохи холодно."),
            Freezing => ("{} is freezing to death!", "{} замерзає на смерть!"),
            Hot => ("{} seems mildly hot.", "{}: схоже, трохи жарко."),
            Burning => ("{} is burning to a crisp!", "{} згоряє дотла!"),
            Digest => ("You digest {}.", "Ви перетравлюєте {}."),
            TotallyDigest => ("You totally digest {}.", "Ви повністю перетравлюєте {}."),
            DislikeTaste => (
                "Obviously, you didn't like {} taste.",
                "Очевидно, смак {} вам не сподобався.",
            ),
        }
    }
}

/// "swallow", "enclose", "engulf"; "regurgitate", "release", "expel".
fn verbs(how: Engulfer, locale: Locale) -> (&'static str, &'static str) {
    match (locale, how) {
        (Locale::En, Engulfer::Digests) => ("swallow", "regurgitate"),
        (Locale::En, Engulfer::Enfolds) => ("enclose", "release"),
        (Locale::En, Engulfer::Engulfs) => ("engulf", "expel"),
        (Locale::Uk, Engulfer::Digests) => ("ковтаєте", "відригуєте"),
        (Locale::Uk, Engulfer::Enfolds) => ("огортаєте", "відпускаєте"),
        (Locale::Uk, Engulfer::Engulfs) => ("поглинаєте", "виштовхуєте"),
    }
}

impl Messages {
    /// C `start_engulf`: "You swallow the newt whole!"
    // C: uhitm.c start_engulf
    pub fn you_take_in(how: Engulfer, whom: &str, locale: Locale) -> String {
        let (take, whole) = (verbs(how, locale).0, how == Engulfer::Digests);
        match locale {
            Locale::En => format!("You {take} {whom}{}!", if whole { " whole" } else { "" }),
            Locale::Uk => format!("Ви {take} {whom}{}!", if whole { " цілком" } else { "" }),
        }
    }

    /// C `gulpum`: a vampire out of its other shape.
    // C: uhitm.c gulpum
    pub fn you_take_in_then_out(how: Engulfer, locale: Locale) -> String {
        let (take, out) = verbs(how, locale);
        match locale {
            Locale::En => format!("You {take} it, then {out} it."),
            Locale::Uk => format!("Ви {take} це, а тоді {out}."),
        }
    }

    /// C `gulpum`: both live, and she lets go.
    // C: uhitm.c gulpum
    pub fn you_let_out(how: Engulfer, whom: &str, locale: Locale) -> String {
        let out = verbs(how, locale).1;
        match locale {
            Locale::En => format!("You {out} {whom}!"),
            Locale::Uk => format!("Ви {out} {whom}!"),
        }
    }

    /// C `gulpum`: what turns her to stone from within.
    // C: uhitm.c gulpum
    pub fn you_englut(digests: bool, whom: &str, locale: Locale) -> String {
        match (locale, digests) {
            (Locale::En, true) => format!("You englut {whom}."),
            (Locale::En, false) => format!("You engulf {whom}."),
            (Locale::Uk, true) => format!("Ви заковтуєте {whom}."),
            (Locale::Uk, false) => format!("Ви поглинаєте {whom}."),
        }
    }

    /// C `gulpum`: a Rider.
    // C: uhitm.c gulpum
    pub fn digesting_is_fatal(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Unfortunately, digesting any of it is fatal.",
            Locale::Uk => "На жаль, перетравити з цього хоч щось — смертельно.",
        }
    }

    /// C `gulpum`: its life was saved in her `stomach`.
    // C: uhitm.c gulpum
    pub fn regurgitate_sizzling(stomach: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You hurriedly regurgitate the sizzling in your {stomach}."),
            Locale::Uk => "Ви поспіхом відригуєте те, що шкварчить у вас усередині.".to_string(),
        }
    }

    /// C `gulpum`'s `msgbuf` of a green slime, `The(pmname)`.
    // C: uhitm.c gulpum
    pub fn isnt_sitting_well(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{what} isn't sitting well with you."),
            Locale::Uk => format!("{what}: щось воно вам недобре пішло."),
        }
    }

    /// One of [`GulpLine`] about `whom`, C's `mon_nam`.
    // C: uhitm.c gulpum
    pub fn gulp_line(line: GulpLine, whom: &str, locale: Locale) -> String {
        let (en, uk) = line.texts();
        let taste = line == GulpLine::DislikeTaste;
        let text = match locale {
            Locale::En if taste => en.replace("{}", &s_suffix(whom)),
            Locale::En => en.replace("{}", whom),
            Locale::Uk => uk.replace("{}", whom),
        };
        capitalize_first(&text)
    }
}
