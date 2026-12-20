//! The lines of the hero's passage by stairs or ladder to another level (C
//! do.c `goto_level`), which card Q1 ported.
use crate::Messages;
use nethacked_types::Locale;

/// How the hero went by stairs or ladder (do.c:1757-1801).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StairPassage {
    /// Up: "You climb up the stairs."; `verb` is `u_locomotion("climb")`
    /// ("climb", "fly", "float"), `great` the effort of a Punished hero.
    Up { verb: &'static str, great: bool },
    /// Down while flying: "You fly down the stairs."
    FlyDown,
    /// Down burdened, Punished or fumbling: "You fall down the stairs."
    FallDown,
    /// Down: "You descend the stairs."
    Down,
}

impl Messages {
    /// C `goto_level`'s line of the passage; `ladder` is `ga.at_ladder`.
    pub fn stair_passage(how: StairPassage, ladder: bool, locale: Locale) -> String {
        let (en_way, uk_way) = if ladder {
            ("ladder", "драбиною")
        } else {
            ("stairs", "сходами")
        };
        match (locale, how) {
            (Locale::En, StairPassage::Up { verb, great }) => {
                let who = if great {
                    "With great effort, you"
                } else {
                    "You"
                };
                let along = if verb == "fly" && ladder {
                    " along"
                } else {
                    ""
                };
                format!("{who} {verb} up{along} the {en_way}.")
            }
            (Locale::En, StairPassage::FlyDown) if ladder => {
                "You fly down along the ladder.".into()
            }
            (Locale::En, StairPassage::FlyDown) => "You fly down the stairs.".into(),
            (Locale::En, StairPassage::FallDown) => format!("You fall down the {en_way}."),
            (Locale::En, StairPassage::Down) if ladder => "You climb down the ladder.".into(),
            (Locale::En, StairPassage::Down) => "You descend the stairs.".into(),
            (Locale::Uk, StairPassage::Up { verb, great }) => {
                let who = if great {
                    "Із великим зусиллям ви"
                } else {
                    "Ви"
                };
                let verb = match verb {
                    "fly" => "злітаєте",
                    "float" => "підпливаєте",
                    _ => "піднімаєтеся",
                };
                format!("{who} {verb} вгору {uk_way}.")
            }
            (Locale::Uk, StairPassage::FlyDown) => format!("Ви злітаєте вниз {uk_way}."),
            (Locale::Uk, StairPassage::FallDown) => format!("Ви падаєте вниз {uk_way}."),
            (Locale::Uk, StairPassage::Down) => format!("Ви спускаєтеся {uk_way}."),
        }
    }
}
