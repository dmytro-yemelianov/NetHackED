//! `print_dungeon`: the dungeons, their special levels and branches.

use nethacked_types::{Coord, Locale};

use crate::Messages;

/// The levels of a dungeon, in C's heading of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DungeonSpan {
    /// Fort Ludios without its portal: C counts "depth"s, not "level"s.
    pub unplaced: bool,
    /// The depth of its first level, and how many it has.
    pub first: i32,
    pub levels: i32,
    pub entrance: Option<EntranceAt>,
}

/// An entrance that is not on the first level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntranceAt {
    Below,
    Level(i32),
}

/// C `br_string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchWay {
    Portal,
    Connection,
    OneWayStair,
    Stair,
}

impl BranchWay {
    fn text(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (BranchWay::Portal, Locale::En) => "Portal",
            (BranchWay::Connection, Locale::En) => "Connection",
            (BranchWay::OneWayStair, Locale::En) => "One way stair",
            (BranchWay::Stair, Locale::En) => "Stair",
            (BranchWay::Portal, Locale::Uk) => "Портал",
            (BranchWay::Connection, Locale::Uk) => "Сполучення",
            (BranchWay::OneWayStair, Locale::Uk) => "Сходи в один бік",
            (BranchWay::Stair, Locale::Uk) => "Сходи",
        }
    }
}

impl Messages {
    /// C `print_dungeon`: "%s: levels %d to %d", with the entrance.
    pub fn dungeon_span(dungeon: &str, span: DungeonSpan, locale: Locale) -> String {
        let last = span.first + span.levels - 1;
        let first = span.first;
        let levels = match (span.levels > 1, span.unplaced, locale) {
            (true, false, Locale::En) => format!("levels {first} to {last}"),
            (true, true, Locale::En) => format!("depths {first} to {last}"),
            (false, false, Locale::En) => format!("level {first}"),
            (false, true, Locale::En) => format!("depth {first}"),
            (true, false, Locale::Uk) => format!("рівні від {first} до {last}"),
            (true, true, Locale::Uk) => format!("глибини від {first} до {last}"),
            (false, false, Locale::Uk) => format!("рівень {first}"),
            (false, true, Locale::Uk) => format!("глибина {first}"),
        };
        let entrance = match (span.entrance, locale) {
            (None, _) => String::new(),
            (Some(EntranceAt::Below), Locale::En) => ", entrance from below".into(),
            (Some(EntranceAt::Level(n)), Locale::En) => format!(", entrance on {n}"),
            (Some(EntranceAt::Below), Locale::Uk) => ", вхід знизу".into(),
            (Some(EntranceAt::Level(n)), Locale::Uk) => format!(", вхід на рівні {n}"),
        };
        format!("{dungeon}: {levels}{entrance}")
    }

    /// C `print_branch`: "%s to %s: %d".
    pub fn dungeon_branch(way: BranchWay, to: &str, depth: i32, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} to {to}: {depth}", way.text(locale)),
            Locale::Uk => format!("{} до: {to}: {depth}", way.text(locale)),
        }
    }

    /// C `print_dungeon`: " (tune %s)", the castle's.
    pub fn dungeon_tune(tune: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(" (tune {tune})"),
            Locale::Uk => format!(" (мелодія {tune})"),
        }
    }

    /// C `print_dungeon`: "Floating branches".
    pub fn floating_branches(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Floating branches",
            Locale::Uk => "Незакріплені гілки",
        }
    }

    /// C `print_dungeon`: a branch without a place, "   %s to %s".
    pub fn floating_branch(way: BranchWay, to: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("   {} to {to}", way.text(locale)),
            Locale::Uk => format!("   {} до: {to}", way.text(locale)),
        }
    }

    /// C `print_dungeon`: "Invocation position @ (%d,%d), hero @ (%d,%d)".
    pub fn invocation_at(at: Coord, hero: Coord, locale: Locale) -> String {
        let (x, y, ux, uy) = (at.x, at.y, hero.x, hero.y);
        match locale {
            Locale::En => format!("Invocation position @ ({x},{y}), hero @ ({ux},{uy})"),
            Locale::Uk => format!("Місце заклику @ ({x},{y}), герой @ ({ux},{uy})"),
        }
    }

    /// C `print_dungeon`: "Portal @ (%d,%d), hero @ (%d,%d)", or that the
    /// level has none.
    pub fn portal_at(at: Option<Coord>, hero: Coord, locale: Locale) -> String {
        let (ux, uy) = (hero.x, hero.y);
        match (at, locale) {
            (Some(at), Locale::En) => {
                format!("Portal @ ({},{}), hero @ ({ux},{uy})", at.x, at.y)
            }
            (Some(at), Locale::Uk) => {
                format!("Портал @ ({},{}), герой @ ({ux},{uy})", at.x, at.y)
            }
            (None, Locale::En) => "No portal found.".into(),
            (None, Locale::Uk) => "Порталу не знайдено.".into(),
        }
    }
}
