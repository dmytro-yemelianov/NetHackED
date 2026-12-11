//! C's canned command queue (`cmdq_add_ec(CQ_CANNED, ...)`) for the steps
//! one command sends in turn: `f`'s quiver question, then its fire-assist's
//! swap and wield, then the throw. The engine has no queue; `fireassist`
//! says what C would queue and this runs it.

use std::collections::VecDeque;

use nethacked_arena::ItemId;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::Direction;

use crate::arms::fired;
use crate::command::Reply;
use crate::ending::game_over;
use crate::getobj::carried_ids;
use crate::session::AgentSession;

impl AgentSession {
    /// Run `steps` in turn, in one `Done`. The first `Fire` runs C's
    /// fire-assist plan in its place when there is one (not for a wielded
    /// aklys); a `Fire` with a `shotlimit` (C's count prefix) is the throw
    /// of what `f` would throw. A step that failed clears the rest (C
    /// `rhack`'s `reset_cmd_vars`), and so does the game's end.
    // C: cmd.c rhack (CQ_CANNED); dothrow.c dofire
    pub(crate) fn act_queue(&mut self, steps: Vec<ActionAst>, shotlimit: Option<u32>) -> Reply {
        let mut queue: VecDeque<ActionAst> = steps.into();
        // C dofire's skip_fireassist: the wielded aklys is thrown as is
        let mut assisted = fired(self.world()).is_some_and(|id| self.world().uwep() == Some(id));
        let (mut events, mut messages) = (Vec::new(), Vec::new());
        while let Some(action) = queue.pop_front() {
            let action = match action {
                ActionAst::Fire(dir) if !assisted => {
                    assisted = true;
                    if let Some(plan) = self.world().fireassist(dir) {
                        plan.into_iter().rev().for_each(|a| queue.push_front(a));
                        continue;
                    }
                    limited_fire(self.world(), dir, shotlimit)
                }
                action => action,
            };
            let before = Slots::of(self.world());
            let goal = goal(self.world(), &action);
            messages.extend(self.step_lines(action));
            events.append(&mut self.last_events);
            if game_over(self.world()) || !before.reached(self.world(), goal) {
                break;
            }
        }
        self.last_events = events;
        self.remember_lines(&messages);
        Reply::Done {
            events: self.last_events.clone(),
            messages,
            observation: self.get_observation(),
        }
    }
}

/// `Fire(dir)`, or with a count prefix the throw of what `f` throws (the
/// engine's `Fire` has no `shotlimit`; its throw is `t`'s).
fn limited_fire(w: &SimulationWorld, dir: Direction, shotlimit: Option<u32>) -> ActionAst {
    let item = fired(w).and_then(|id| carried_ids(w).iter().position(|c| *c == id));
    match (item, shotlimit) {
        (Some(item), Some(_)) => ActionAst::Throw {
            item,
            shotlimit,
            dir,
        },
        _ => ActionAst::Fire(dir),
    }
}

/// What a queued step must leave for the next one to run.
#[derive(Clone, Copy)]
enum Goal {
    /// `x`: the wielded weapon changed.
    Swapped,
    /// `w`: this item is wielded.
    Wielded(ItemId),
    /// `Q`: the quiver holds something new.
    Readied,
    /// The last step: nothing follows.
    Any,
}

fn goal(w: &SimulationWorld, action: &ActionAst) -> Goal {
    match action {
        ActionAst::Swap => Goal::Swapped,
        ActionAst::Wield(i) => carried_ids(w)
            .get(*i)
            .map_or(Goal::Any, |id| Goal::Wielded(*id)),
        ActionAst::Quiver(_) | ActionAst::QuiverCount { .. } => Goal::Readied,
        _ => Goal::Any,
    }
}

/// The weapon slots before a step.
struct Slots {
    uwep: Option<ItemId>,
    uquiver: Option<ItemId>,
}

impl Slots {
    fn of(w: &SimulationWorld) -> Self {
        Self {
            uwep: w.uwep(),
            uquiver: w.uquiver(),
        }
    }

    fn reached(&self, w: &SimulationWorld, goal: Goal) -> bool {
        match goal {
            Goal::Swapped => w.uwep() != self.uwep,
            Goal::Wielded(id) => w.uwep() == Some(id),
            Goal::Readied => w.uquiver().is_some() && w.uquiver() != self.uquiver,
            Goal::Any => true,
        }
    }
}
