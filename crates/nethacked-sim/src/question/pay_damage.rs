//! The shopkeeper's question about the damage to his shop (shk.c `pay_for_damage`): its state
//! and its prompt. `shk/damage/pay.rs` asks it and takes the answer.

use nethacked_arena::{ActorId, ItemId};
use serde::{Deserialize, Serialize};

use super::{QuestionKind, QuestionView};

/// shk.c `pay_for_damage`: "You did %ld %s worth of damage!  Pay?"
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayDamageQuestion {
    pub prompt: String,
    pub shkp: ActorId,
    /// C `cost_of_damage`.
    pub cost: i64,
    /// The energy of the command that did the damage.
    pub spent: u32,
    /// The rest of the zap that did it, which C runs after the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zap: Option<ZapRest>,
}

/// What C `weffects` and `dozap` still do after `bhit` or `zap_dig`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZapRest {
    pub wand: ItemId,
    /// `disclose`: she learns the wand.
    pub disclose: bool,
}

impl PayDamageQuestion {
    /// Yes or no.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::YesNo,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}
