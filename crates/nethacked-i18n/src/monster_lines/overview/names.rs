//! The levels' names: the hero's own (`#annotate`) and those of the endgame.

use nethacked_types::Locale;

use crate::Messages;

/// The level C's `describe_level` tells of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelPlace<'a> {
    /// The hero's own: "this dungeon level".
    Here,
    /// Fort Ludios, by the name of its dungeon.
    Knox(&'a str),
    /// "Home %d" of the quest, with the dungeon seen from outside it.
    Home(i32, Option<&'a str>),
    /// A level of the endgame, by its depth; `short` keeps the element alone.
    Plane { depth: i32, short: bool },
    /// "level %d", with the dungeon seen from outside it.
    Level(i32, Option<&'a str>),
    /// A level of the tutorial, asked for from another level of it.
    Tutorial(i32),
}

/// What `query_annotation` asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskName<'a> {
    /// The level has this name.
    Replace(&'a str),
    New(LevelPlace<'a>),
}

/// C `describe_level(buf, dflgs)` as `query_annotation` trims it.
// C: botl.c describe_level
fn describe_level(place: LevelPlace<'_>, locale: Locale) -> String {
    use LevelPlace as P;
    let en = locale == Locale::En;
    // C: "The " of the dungeon's name becomes "the "
    let from = |dungeon: Option<&str>| match dungeon {
        Some(name) => format!(", {}", name.replacen("The ", "the ", 1)),
        None => String::new(),
    };
    match place {
        P::Here if en => "this dungeon level".into(),
        P::Here => "цей рівень підземелля".into(),
        P::Knox(name) => name.into(),
        P::Home(n, dungeon) if en => format!("Home {n}{}", from(dungeon)),
        P::Home(n, dungeon) => format!("Домівка {n}{}", from(dungeon)),
        P::Plane { depth, short } => {
            let name = Messages::endgame_level_name(depth, locale);
            match short && en {
                true => name.replacen("Plane of ", "", 1),
                false => name,
            }
        }
        P::Level(n, dungeon) if en => format!("level {n}{}", from(dungeon)),
        P::Level(n, dungeon) => format!("рівень {n}{}", from(dungeon)),
        P::Tutorial(n) if en => format!("Tutorial:{n}"),
        P::Tutorial(n) => format!("Навчання:{n}"),
    }
}

impl Messages {
    /// C `describe_level(buf, 1)` as the status line has it; an ordinary level
    /// is "Dlvl:n" there.
    // C: botl.c describe_level
    pub fn status_level(place: LevelPlace<'_>, locale: Locale) -> String {
        match place {
            LevelPlace::Level(n, _) => {
                format!("{}:{n:<2}", Messages::status_label("Dlvl", locale))
            }
            LevelPlace::Tutorial(n) if locale == Locale::En => format!("Tutorial:{n:<2}"),
            LevelPlace::Tutorial(n) => format!("Навчання:{n:<2}"),
            other => describe_level(other, locale),
        }
    }

    /// C `really_done`'s name of the dungeon for an end on the Astral Plane.
    // C: end.c really_done
    pub fn astral_where(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The Astral Plane",
            Locale::Uk => "Астральний План",
        }
    }

    /// C `endgamelevelname(outbuf, indx)`: the level of the endgame at depth `indx`.
    // C: dungeon.c endgamelevelname
    pub fn endgame_level_name(indx: i32, locale: Locale) -> String {
        let (en, uk) = match indx {
            -5 => ("Astral Plane", "Астральний План"),
            -4 => ("Plane of Water", "План Води"),
            -3 => ("Plane of Fire", "План Вогню"),
            -2 => ("Plane of Air", "План Повітря"),
            -1 => ("Plane of Earth", "План Землі"),
            _ if locale == Locale::En => return format!("unknown plane #{indx}"),
            _ => return format!("невідомий план №{indx}"),
        };
        if locale == Locale::En { en } else { uk }.to_owned()
    }

    /// C `print_level_annotation`: the level has a name of the hero's.
    pub fn remember_level_as(annotation: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You remember this level as {annotation}."),
            Locale::Uk => format!("Ви пам'ятаєте цей рівень як {annotation}."),
        }
    }

    /// C `query_annotation`: the question for the level's name; of an old one
    /// the first 30 characters.
    pub fn ask_level_name(ask: AskName<'_>, locale: Locale) -> String {
        match ask {
            AskName::Replace(old) => {
                let more = if old.chars().count() > 30 { "..." } else { "" };
                let old: String = old.chars().take(30).collect();
                match locale {
                    Locale::En => format!("Replace annotation \"{old}{more}\" with?"),
                    Locale::Uk => format!("Чим замінити напис \"{old}{more}\"?"),
                }
            }
            AskName::New(place) => {
                let level = describe_level(place, locale);
                match locale {
                    Locale::En => format!("What do you want to call {level}?"),
                    Locale::Uk => format!("Як ви хочете назвати {level}?"),
                }
            }
        }
    }
}
