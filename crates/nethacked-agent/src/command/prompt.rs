//! What a command asks, and what it answers.

use nethacked_sim::GameEvent;
use nethacked_types::Coord;
use nethacked_types::Direction;
use serde::{Deserialize, Serialize};

use crate::observation::GameObservation;

/// A carried item as a prompt offers it, or the hero's gold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemChoice {
    pub letter: char,
    /// Carried index, as `ActionAst` item actions take it; none for the gold
    /// (`$`), which is no item (`ActionAst::Gold`).
    pub index: Option<usize>,
    /// The localized inventory line after `<letter> - `.
    pub name: String,
}

/// One line of a menu: `keys[0]` is shown; any key in `keys` selects it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MenuItem {
    pub text: String,
    pub keys: String,
    /// A class heading: shown, never selected (C `add_menu` with no
    /// selector).
    #[serde(default)]
    pub heading: bool,
    /// C gave the row no letter of its own (`add_menu` with the selector 0):
    /// the window letters such rows. `keys[0]` counts them from the first row
    /// of the menu; a client that pages starts again from `a` on each page.
    #[serde(default)]
    pub auto: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuMode {
    One,
    Any,
    /// C `PICK_NONE`: shown, nothing is picked; any answer ends it.
    None,
}

/// What a prompt asks for, after its C function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PromptKind {
    /// C `getobj`.
    Item {
        verb: String,
        candidates: Vec<ItemChoice>,
        all: Vec<ItemChoice>,
    },
    /// C `getdir`.
    Direction,
    /// C `getpos`.
    Position,
    /// C `yn_function`.
    YesNo { choices: String },
    /// C `getlin`.
    Text,
    /// C `select_menu`.
    Menu {
        items: Vec<MenuItem>,
        mode: MenuMode,
    },
    /// C text window (`NHW_TEXT`); any key answers [`Answer::Cancel`].
    Page { lines: Vec<String> },
}

/// A question to the player. `id` is `<C function>:<command>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prompt {
    pub id: String,
    pub text: String,
    pub kind: PromptKind,
}

/// The answer to one prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Item(char),
    Direction(Direction),
    Position(Coord),
    YesNo(char),
    Text(String),
    Menu(Vec<usize>),
    Cancel,
    /// An item letter with the count typed before it (C `getobj`'s
    /// digits); only an item prompt whose command allows a count takes it.
    ItemCount(char, u32),
    /// [`Answer::Menu`] with the count typed before each letter, 0 for none.
    MenuCounts(Vec<(usize, u32)>),
}

#[derive(Debug, Clone, Serialize)]
pub enum Reply {
    /// The world stepped once.
    Done {
        events: Vec<GameEvent>,
        messages: Vec<String>,
        observation: GameObservation,
    },
    /// The next answer is needed; nothing changed.
    Ask(Prompt),
    /// Nothing changed. `message` is empty when C says nothing.
    Refused { message: String },
    /// The game is saved; the session has ended (C `dosave`).
    Saved { bytes: Vec<u8> },
    /// The game is over (C `end.c done`).
    Ended(EndSummary),
}

/// How a game ended, as C `end.c done` tells it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndSummary {
    /// C `killer` text: how the hero died or left.
    pub how: String,
    pub score: i64,
    /// The hero's line of the record (C `topten.c outentry`).
    pub record_line: String,
    /// C `dumplog` text.
    pub dumplog: String,
}
