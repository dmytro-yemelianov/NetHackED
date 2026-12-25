//! The menu of the shop bill (shk.c `menu_pick_pay_items`): its state, its prompt and its
//! answer.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionRow, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `enum billitem_status` (shk.c:22), in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BillStatus {
    FullyUsedUp,
    PartlyUsedUp,
    PartlyIntact,
    FullyIntact,
    KnownContainer,
    UndisclosedContainer,
}

/// C `Bill` (`struct sortbill_item`): an entry of the itemized bill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortBillItem {
    /// The object, or the outermost container of one.
    pub obj: ItemId,
    pub cost: i64,
    pub quan: i64,
    /// The index into the shopkeeper's bill; `None` for the hero's own container.
    pub bidx: Option<usize>,
    pub usedup: BillStatus,
    /// Chosen from the menu.
    pub queuedpay: bool,
}

/// shk.c `dopay` in its menu: what `pay_billed_items` and the thanks still need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayQuestion {
    pub shkp: ActorId,
    /// `ibill`, whose entries are the rows.
    pub ibill: Vec<SortBillItem>,
    pub rows: Vec<QuestionRow>,
    /// The headings, each with the row it stands before.
    pub heads: Vec<(usize, String)>,
    pub prompt: String,
    /// A debt was paid before the menu came.
    pub paid: bool,
    /// The energy of the move that ran into the shopkeeper; none for the command `p`.
    pub spent: u32,
}

impl PayQuestion {
    /// A menu of the entries of the bill.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Menu,
            rows: self.rows.clone(),
            heads: self.heads.clone(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// The answer to the menu: pays for the rows picked, then the thanks and the time of the
    /// command. Escape and an empty choice pay for nothing. A count of a row is not used, as in
    /// C (its FIXME in `menu_pick_pay_items`).
    // C: shk.c menu_pick_pay_items, dopay
    pub(crate) fn answer_pay(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Pay(mut q)) = self.pending.take() else {
            return events;
        };
        let picks = match reply {
            Reply::Picks(picks) if picks.iter().all(|&(i, _)| i < q.ibill.len()) => picks,
            Reply::No | Reply::Quit => Vec::new(),
            _ => {
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Pay(q));
                return events;
            }
        };
        for &(i, _) in &picks {
            q.ibill[i].queuedpay = true;
        }
        let mut paid = q.paid;
        let done =
            picks.is_empty() || self.pay_queued(q.shkp, &mut q.ibill, &mut paid, &mut events);
        self.pay_thanks(q.shkp, done && paid, &mut events);
        if q.spent > 0 {
            self.scheduler.hero_act(q.spent);
        } else if paid {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }
}
