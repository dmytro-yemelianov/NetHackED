//! The question of a heavy load (pickup.c `lift_object`): its state, its
//! prompt and its answer.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use serde::{Deserialize, Serialize};

use super::{LootRun, PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::pickup::{Lift, Pickup};
use crate::world::{say, SimulationWorld};

/// pickup.c `lift_object`: "You have ... lifting `<it>`.  Continue?" for
/// `count` of the floor object `item`; `rest` is what `pickup`'s loop
/// picks up after it, each with its count (0: all of it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiftQuestion {
    pub item: ItemId,
    pub count: u32,
    pub prompt: String,
    #[serde(default)]
    pub rest: Vec<(ItemId, u32)>,
    /// The container it comes out of, where `#loot` or `a` goes on with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loot: Option<LootRun>,
    /// The grappling hook that asked (apply.c `use_grapple`): the answer
    /// ends the apply and takes the move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grapple: Option<ItemId>,
}

impl LiftQuestion {
    /// Yes, no or quit.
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
    /// The answer to [`PendingQuestion::Lift`]: `y` lifts it, `n` leaves it,
    /// and both go on with the other picks; `q` ends the command.
    // C: pickup.c lift_object, pickup_object
    pub(crate) fn answer_lift(&mut self, reply: Reply, events: &mut Vec<GameEvent>) {
        let Some(PendingQuestion::Lift(LiftQuestion {
            item,
            count,
            prompt,
            rest,
            loot,
            grapple,
        })) = self.pending.take()
        else {
            return;
        };
        let there = self.arena.items.get(item).is_some_and(|i| {
            let hers = i.location == ItemLocation::CarriedBy(self.player_id);
            !hers && (1..=i.quantity).contains(&count)
        });
        let res = match reply {
            _ if !there => Pickup::Stop,
            Reply::Yes => self.lift(item, Lift::Take(count), events),
            Reply::No => {
                self.not_lifted(item);
                Pickup::Nothing
            }
            Reply::Quit => self.lift(item, Lift::Stop, events),
            Reply::Text(_) | Reply::Picks(_) | Reply::Position(_) => {
                // C yn_function waits for one of its answers
                say(events, &prompt);
                self.pending = Some(PendingQuestion::Lift(LiftQuestion {
                    item,
                    count,
                    prompt,
                    rest,
                    loot,
                    grapple,
                }));
                return;
            }
        };
        let rest = if res == Pickup::Stop {
            Vec::new()
        } else {
            rest
        };
        if let Some(hook) = grapple {
            self.applied(hook, true, events);
            return;
        }
        match loot {
            Some(run) => self.loot_out(run, rest, events),
            None => self.menu_pickup(rest, events),
        }
    }
}
