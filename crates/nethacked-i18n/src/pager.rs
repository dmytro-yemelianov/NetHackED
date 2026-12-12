//! Texts of the far look at an object (C `pager.c` `look_at_object`).

use nethacked_types::Locale;

/// What an object on the map is stuck in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuckIn {
    Stone,
    Wall,
    Door,
    Water,
    Lava,
}

impl StuckIn {
    /// What follows the name of the object.
    pub fn after_name(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::Stone => (" embedded in stone", " (у камені)"),
            Self::Wall => (" embedded in a wall", " (у стіні)"),
            Self::Door => (" embedded in a door", " (у дверях)"),
            Self::Water => (" in water", " (у воді)"),
            Self::Lava => (" in molten lava", " (у розплавленій лаві)"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}
