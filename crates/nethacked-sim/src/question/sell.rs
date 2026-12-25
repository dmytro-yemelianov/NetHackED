//! The shopkeeper's offer for what the hero dropped (shk.c `sellobj`): its state, its prompt
//! and its answer.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView, StashRest};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What `sellobj` needs to end a sale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sale {
    pub shkp: ActorId,
    pub obj: ItemId,
    /// The gold, or the credit, for it.
    pub offer: i64,
    /// The shopkeeper has no money: the offer is credit.
    pub credit: bool,
    /// She dropped it on purpose (`sell_how` is not `SELL_NORMAL`).
    pub deliberate: bool,
    /// The shopkeeper trades in it.
    pub saleitem: bool,
    /// Only some items of the shop's container, or of one he does not buy.
    pub some_inside: bool,
}

/// shk.c `sellobj` at its question, inside do.c `dropz`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SellQuestion {
    pub sale: Sale,
    pub prompt: String,
    /// The energy of the drop.
    pub spent: u32,
    /// The sale is of what goes into a shop's container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stash: Option<StashRest>,
}

impl SellQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::YesNoQuit,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// The answer to the offer: the sale, then the end of `dropz` and the time of the drop.
    // not modelled: `a` and what `q` keeps, the answers for the rest of a `D` or a container
    // that is emptied, which the engine drops one by one (M8)
    // C: shk.c sellobj, do.c dropz
    pub(crate) fn answer_sell(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Sell(q)) = self.pending.take() else {
            return events;
        };
        let yes = match reply {
            Reply::Yes => true,
            Reply::No | Reply::Quit => false,
            _ => {
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Sell(q));
                return events;
            }
        };
        self.settle_sale(&q.sale, yes, &mut events);
        if let Some(rest) = q.stash {
            self.stash_sold(q.sale.obj, rest, &mut events);
            return events;
        }
        self.stackobj(q.sale.obj, &mut events);
        self.encumber_msg(&mut events);
        self.scheduler.hero_act(q.spent);
        events
    }
}
