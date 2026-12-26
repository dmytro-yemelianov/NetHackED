//! What to charge with a scroll of charging (read.c `seffect_charging`): the
//! question's state and who asks. `actions/items/charging.rs` takes the answer.

use nethacked_types::Buc;
use serde::{Deserialize, Serialize};

use super::getobj::Getobj;
use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::untrap::GetobjOk;
use crate::world::SimulationWorld;

/// read.c `seffect_charging`'s getobj, an inventory letter as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeQuestion {
    pub prompt: String,
    /// The scroll's own, which is used up: C `scursed`, `sblessed`.
    pub scroll: Buc,
    /// The energy of the read that asks.
    pub spent: u32,
}

/// C `getobj("charge", charge_ok, GETOBJ_PROMPT | GETOBJ_ALLOWCNT)`.
pub(crate) const CHARGE: Getobj = Getobj {
    word: "charge",
    ok: SimulationWorld::charge_ok,
    gold: GetobjOk::ExcludeSelectable,
    hands: GetobjOk::Exclude,
    allowcnt: true,
};

impl ChargeQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Text,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// Asks what the scroll of blessing `scroll` is to charge.
    // C: read.c seffect_charging
    pub(crate) fn ask_charge(&mut self, scroll: Buc) {
        self.pending = Some(PendingQuestion::Charge(ChargeQuestion {
            prompt: self.getobj_question(&CHARGE),
            scroll,
            spent: 0,
        }));
    }
}
