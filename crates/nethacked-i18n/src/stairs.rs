//! What the hero knows of a stairway (C stairs.c `stairs_description`).

use nethacked_types::BranchId;

use crate::{t_branch, Locale, Messages};

/// Where a stairway leads, as far as the hero knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StairsTo {
    /// Not used yet.
    Unknown,
    /// Another level of this dungeon.
    Level(i32),
    /// Out of the dungeon, from its first level.
    OutOfDungeon,
    /// The same with the Amulet.
    Planes,
    EndGame,
    /// Another dungeon.
    Branch(BranchId),
}

/// C `dungeons[].dname`, with "The" as within a sentence.
fn dname(branch: BranchId) -> &'static str {
    match branch {
        BranchId::DungeonsOfDoom => "the Dungeons of Doom",
        BranchId::GnomishMines => "the Gnomish Mines",
        BranchId::Quest => "the Quest",
        BranchId::ElementalPlanes => "the Elemental Planes",
        BranchId::Tutorial => "the Tutorial",
        BranchId::Gehennom | BranchId::Sokoban | BranchId::FortLudios | BranchId::VladsTower => {
            t_branch(branch, Locale::En)
        }
    }
}

impl Messages {
    /// C `stairs_description(sway, outbuf, TRUE)`.
    pub fn stairs_description(ladder: bool, up: bool, to: StairsTo, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let stairs = if ladder { "ladder" } else { "staircase" };
                let updown = if up { "up" } else { "down" };
                match to {
                    StairsTo::Unknown => format!("{stairs} {updown}"),
                    StairsTo::Level(n) => format!("{stairs} {updown} to level {n}"),
                    StairsTo::OutOfDungeon => format!("{stairs} {updown} out of the dungeon"),
                    StairsTo::Planes => {
                        format!("branch {stairs} {updown} to the Elemental Planes")
                    }
                    StairsTo::EndGame => format!("branch {stairs} {updown} to the end game"),
                    StairsTo::Branch(b) => format!("branch {stairs} {updown} to {}", dname(b)),
                }
            }
            Locale::Uk => {
                let stairs = if ladder {
                    "драбина"
                } else {
                    "сходи"
                };
                let updown = if up { "нагору" } else { "вниз" };
                match to {
                    StairsTo::Unknown => format!("{stairs} {updown}"),
                    StairsTo::Level(n) => format!("{stairs} {updown} на рівень {n}"),
                    StairsTo::OutOfDungeon => format!("{stairs} {updown} геть із підземелля"),
                    StairsTo::Planes => format!("бічні {stairs} {updown} до Планів Стихій"),
                    StairsTo::EndGame => format!("бічні {stairs} {updown} до кінця гри"),
                    StairsTo::Branch(b) => {
                        format!("бічні {stairs} {updown}: {}", t_branch(b, locale))
                    }
                }
            }
        }
    }

    /// C potion.c: a cursed potion of gain level that leads nowhere.
    pub fn it_tasted_bad(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It tasted bad.",
            Locale::Uk => "На смак було гидко.",
        }
    }
}
