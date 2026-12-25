//! The questions of `#tip` (pickup.c `dotip`, `choose_tip_container_menu`,
//! `tipcontainer_gettarget`): their state and their menus. Their answers are
//! in `pickup/tip.rs`.

use nethacked_arena::ItemId;
use serde::{Deserialize, Serialize};

use super::{QuestionKind, QuestionRow, QuestionView};

/// Which question it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipStage {
    /// `ynq("There is a chest here, tip it?")`.
    Here(ItemId),
    /// `choose_tip_container_menu`; the row after the containers is what the
    /// hero carries.
    Which(Vec<ItemId>),
    /// `getobj("tip")`: one thing of the pack.
    What,
    /// `tipcontainer_gettarget`: where the contents of this one go.
    Into(ItemId),
}

/// A question of `#tip`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TipQuestion {
    pub prompt: String,
    pub stage: TipStage,
    /// The rows of the menu; the item of a row that is no object is none
    /// there is.
    pub rows: Vec<QuestionRow>,
    /// Its lines that cannot be picked, each with the row it stands before.
    pub heads: Vec<(usize, String)>,
}

impl TipQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: match self.stage {
                TipStage::Here(_) => QuestionKind::YesNoQuit,
                _ => QuestionKind::Menu,
            },
            rows: self.rows.clone(),
            heads: self.heads.clone(),
            browse: None,
        }
    }
}
