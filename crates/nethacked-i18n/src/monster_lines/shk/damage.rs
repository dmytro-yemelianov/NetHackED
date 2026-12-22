//! The lines of a shop's damage (card S2): C shk.c `shk_fixes_damage` and `repair_damage`,
//! dig.c `watch_dig`.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `shk_fixes_damage` (shk.c:4567): "%s whispers %s.", "an incantation" near the hero,
    /// else "something".
    pub fn shk_whispers(shk: &str, closeby: bool, locale: Locale) -> String {
        match (locale, closeby) {
            (Locale::En, true) => format!("{shk} whispers an incantation."),
            (Locale::En, false) => format!("{shk} whispers something."),
            (Locale::Uk, true) => format!("{shk} шепоче закляття."),
            (Locale::Uk, false) => format!("{shk} щось шепоче."),
        }
    }

    /// C `shk_fixes_damage` (shk.c:4571): "You hear someone muttering an incantation." `you`
    /// is [`Messages::you_sense`].
    pub fn shk_mutters_unseen(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} someone muttering an incantation."),
            Locale::Uk => format!("{you}, як хтось бурмоче закляття."),
        }
    }

    /// C `repair_damage` (shk.c:4773, 4777): "The %s is filled in." of a pit, "The %s
    /// vanishes." of another trap.
    pub fn shk_trap_mended(trap: &str, filled: bool, locale: Locale) -> String {
        match (locale, filled) {
            (Locale::En, true) => format!("The {trap} is filled in."),
            (Locale::En, false) => format!("The {trap} vanishes."),
            (Locale::Uk, true) => format!("Пастку ({trap}) засипано."),
            (Locale::Uk, false) => format!("Пастка ({trap}) зникає."),
        }
    }

    /// C `repair_damage`: "Asidonhopo untraps a bear trap."
    pub fn shk_untraps(shk: &str, trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} untraps {trap}."),
            Locale::Uk => format!("{shk} знешкоджує пастку ({trap})."),
        }
    }

    /// C `repair_damage` (shk.c:4825).
    pub fn shk_wall_closes_up(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Suddenly, a section of the wall closes up!",
            Locale::Uk => "Раптом частина стіни затягується!",
        }
    }

    /// C `repair_damage` (shk.c:4827).
    pub fn shk_door_reappears(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Suddenly, the shop door reappears!",
            Locale::Uk => "Раптом двері крамниці з'являються знову!",
        }
    }

    /// C `repair_damage` (shk.c:4832).
    pub fn shk_claustrophobic(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel more claustrophobic than before.",
            Locale::Uk => "Вам стає тісніше, ніж раніше.",
        }
    }

    /// C `repair_damage` (shk.c:4834).
    pub fn shk_acoustics_change(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The dungeon acoustics noticeably change.",
            Locale::Uk => "Акустика підземелля помітно змінюється.",
        }
    }

    /// C `watch_dig` (dig.c:1390), with the quotes of `verbalize`.
    pub fn watch_halt_vandal(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Halt, vandal!  You're under arrest!\"",
            Locale::Uk => "«Стій, вандале! Тебе заарештовано!»",
        }
    }

    /// C `watch_dig` (dig.c:1403): "Hey, stop damaging that %s!", a door or a wall.
    pub fn watch_stop_damaging(door: bool, locale: Locale) -> &'static str {
        match (locale, door) {
            (Locale::En, true) => "\"Hey, stop damaging that door!\"",
            (Locale::En, false) => "\"Hey, stop damaging that wall!\"",
            (Locale::Uk, true) => "«Гей, не псуй ці двері!»",
            (Locale::Uk, false) => "«Гей, не псуй цю стіну!»",
        }
    }
}
