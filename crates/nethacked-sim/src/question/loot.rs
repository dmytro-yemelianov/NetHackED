//! The questions about a container (pickup.c `doloot_core`, `use_container`,
//! `menu_loot`): their state and their menus. Their answers are in
//! `pickup/loot.rs`.

use nethacked_arena::{ActorId, ItemId};
use serde::{Deserialize, Serialize};

use super::{QuestionKind, QuestionRow, QuestionView};

/// What the hero does with the container she opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LootStep {
    /// `menu_loot(0, FALSE)`.
    Out,
    /// `menu_loot(0, TRUE)`.
    In,
    /// `getobj("stash")`: one thing.
    Stash,
}

/// `use_container` between its questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootRun {
    /// C `gc.current_container`.
    pub container: ItemId,
    /// The containers chosen with it, still to be looted.
    pub more: Vec<ItemId>,
    /// A cursed bag of holding may have lost something: "now empty".
    pub changed: bool,
    /// C `used`: this container took time.
    pub used: bool,
    /// C `timepassed`: one before it did.
    pub took: bool,
    /// What she still wants to do; the first is asked about.
    pub steps: Vec<LootStep>,
}

/// What a sale into a shop's container goes on with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashRest {
    pub run: LootRun,
    pub was_unpaid: bool,
    /// The picks after it; `None`: the hero's gold.
    pub rest: Vec<(Option<ItemId>, u32)>,
}

/// Which question it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LootStage {
    /// `doloot_core`: which of these.
    Which(Vec<ItemId>),
    /// `in_or_out_menu`: the letter of a row is C's choice.
    Do(LootRun),
    /// What to take out, put in or stash.
    Step(LootRun),
    /// `loot_mon`: whether to take this one's saddle off.
    Saddle(ActorId),
}

/// A menu about a container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootQuestion {
    pub prompt: String,
    pub stage: LootStage,
    /// The rows of the menu; the item of `in_or_out_menu`'s is the container,
    /// and that of the hero's gold is none there is.
    pub rows: Vec<QuestionRow>,
}

impl LootQuestion {
    /// Not the yes or no about a saddle.
    pub(crate) fn is_menu(&self) -> bool {
        !matches!(self.stage, LootStage::Saddle(_))
    }

    pub(super) fn view(&self) -> QuestionView {
        let last = self.rows.len();
        QuestionView {
            text: self.prompt.clone(),
            kind: match self.is_menu() {
                true => QuestionKind::Menu,
                false => QuestionKind::YesNoQuit,
            },
            rows: self.rows.clone(),
            heads: match self.stage {
                // the blank line before what ends it
                LootStage::Do(_) => {
                    let end = self.rows.iter().position(|r| matches!(r.letter, 'n' | 'q'));
                    vec![(end.unwrap_or(last), String::new())]
                }
                // no headings, C's: one after the last row is never shown
                LootStage::Which(_) => vec![(last, String::new())],
                LootStage::Step(_) | LootStage::Saddle(_) => Vec::new(),
            },
            browse: None,
        }
    }
}
