//! C's canned command queue (`cmdq_add_ec(CQ_CANNED, ...)`) for the steps
//! one command sends in turn: `f`'s quiver refill, then its fire-assist's
//! swap and wield, then the throw. The engine has no queue; `fireassist`
//! says what C would queue and this runs it.

use nethacked_arena::ItemId;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::Direction;

use crate::arms::fired;
use crate::command::Reply;
use crate::ending::game_over;
use crate::getobj::carried_ids;
use crate::messages::step_messages;
use crate::session::AgentSession;

impl AgentSession {
    /// Run `steps` in turn, in one `Done`. A `Fire` is the throw of what
    /// `f` throws, at most `shotlimit` (C's count prefix: `rhack` runs the
    /// queued `f` without `parse`, so its `ok_to_throw` reads the same
    /// `command_count`). A step that failed clears the rest (C `rhack`'s
    /// `reset_cmd_vars`), and so does the game's end.
    // C: cmd.c rhack (CQ_CANNED); dothrow.c dofire
    pub(crate) fn act_queue(&mut self, steps: Vec<ActionAst>, shotlimit: Option<u32>) -> Reply {
        let locale = self.world().locale;
        let (mut events, mut messages) = (Vec::new(), Vec::new());
        for action in steps {
            let action = match action {
                ActionAst::Fire(dir) => limited_fire(self.world(), dir, shotlimit),
                action => action,
            };
            let (mut step, go_on) = queued_step(self.world_mut(), action);
            messages.extend(step_messages(&step, self.world().player_id, locale));
            events.append(&mut step);
            if !go_on {
                break;
            }
        }
        self.set_last_events(events);
        self.remember_lines(&messages);
        Reply::Done {
            events: self.last_events.clone(),
            messages,
            observation: self.get_observation(),
        }
    }
}

/// What `f` sends before its throw, run on a copy of the world: C's quiver
/// refill (`FireRefill` without a direction: `doquiver_core("fire")`),
/// then fire-assist's swap and wield (C queues them and `f` again, whose
/// `throw_obj` asks the direction).
pub(crate) struct Ahead {
    pub(crate) steps: Vec<ActionAst>,
    /// Their lines: C prints them before "In what direction?".
    pub(crate) lines: Vec<String>,
    /// Each step left what the next needs and the game goes on, so the
    /// throw asks its direction.
    pub(crate) asks: bool,
}

/// [`Ahead`] of `steps` (the refill, if any); `assist` adds fire-assist's
/// plan for the quiver they leave (C `skip_fireassist` is its negation).
// C: dothrow.c dofire
pub(crate) fn ahead(w: &SimulationWorld, mut steps: Vec<ActionAst>, assist: bool) -> Ahead {
    let mut lines = Vec::new();
    if steps.is_empty() && !(assist && w.fireassist(Direction::None).is_some()) {
        return Ahead {
            steps,
            lines,
            asks: true,
        };
    }
    let mut sim = w.clone();
    let mut run = |sim: &mut SimulationWorld, action: &ActionAst| {
        let (events, go_on) = queued_step(sim, action.clone());
        lines.extend(step_messages(&events, sim.player_id, sim.locale));
        go_on
    };
    let mut asks = steps.iter().all(|step| run(&mut sim, step));
    if asks && assist {
        let mut plan = sim.fireassist(Direction::None).unwrap_or_default();
        plan.pop(); // fire-assist's `f`: the throw below
        for step in plan {
            steps.push(step.clone());
            if !run(&mut sim, &step) {
                asks = false;
                break;
            }
        }
    }
    Ahead { steps, lines, asks }
}

/// Step `w` once: the events, and whether the next queued step runs.
fn queued_step(w: &mut SimulationWorld, action: ActionAst) -> (Vec<GameEvent>, bool) {
    let before = Slots::of(w);
    let goal = goal(w, &action);
    let events = w.step_player_action(action);
    let go_on = !game_over(w) && before.reached(w, goal);
    (events, go_on)
}

/// `Fire(dir)`, or with a count prefix the throw of what `f` throws (the
/// engine's `Fire` has no `shotlimit`; its throw is `t`'s).
fn limited_fire(w: &SimulationWorld, dir: Direction, shotlimit: Option<u32>) -> ActionAst {
    let item = fired(w).and_then(|id| carried_ids(w).iter().position(|c| *c == id));
    match (item, shotlimit) {
        (Some(item), Some(_)) => ActionAst::Throw {
            item,
            count: None,
            shotlimit,
            dir: Some(dir),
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
        ActionAst::Quiver(_) | ActionAst::QuiverCount { .. } | ActionAst::FireRefill { .. } => {
            Goal::Readied
        }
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
