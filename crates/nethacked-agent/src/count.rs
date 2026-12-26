//! C's repeat count (cmd.c parse, get_count; allmain.c moveloop_core):
//! digits typed before a command build a count, and the command then runs
//! up to that many times, a step each, in one `Done`.

use nethacked_data::mondata::notake;
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::LARGEST_INT;

use crate::command::{refuse, Answer, Command, Reply};
use crate::ending::game_over;
use crate::screen::hero_form;
use crate::session::AgentSession;

impl AgentSession {
    /// One digit of the count; no time passes. C echoes "Count: N" from the
    /// second digit on (`cnt > 9`) and keeps it out of the message history
    /// (`SUPPRESS_HISTORY`, `GC_NOFLAGS`).
    // C: cmd.c get_count
    pub(crate) fn count_digit(&mut self, digit: u8) -> Reply {
        if digit > 9 {
            return refuse("");
        }
        self.count = (self.count * 10 + u32::from(digit)).min(LARGEST_INT);
        let echo = self.count > 9;
        let text = echo.then(|| Messages::count_prompt(self.count, self.world().locale));
        refuse(text.unwrap_or_default())
    }

    /// The command again and again (C `parse` sets `multi` to the count;
    /// each step takes one off) until C's loop stops: the count is used up,
    /// `nomul(0)` cut it short (an attack, `stop_occupation`,
    /// `interrupt_multi`), the command took no time (`rhack` calls
    /// `reset_cmd_vars`) or the game ended. C's `lookaround` returns at once
    /// for a count (`context.run` is 0), and its `monster_nearby` check is
    /// the occupation's, inside the step. One `Done` carries every line.
    // C: allmain.c moveloop_core
    pub(crate) fn act_counted(&mut self, action: ActionAst, count: u32) -> Reply {
        let looks = matches!(action, ActionAst::PickUp) && only_looks(self.world());
        self.world_mut().moveloop.multi = count;
        let (mut events, mut messages) = (Vec::new(), Vec::new());
        loop {
            let before = clock(self.world());
            let from = matches!(action, ActionAst::Move(_))
                .then(|| self.player_coord())
                .flatten();
            messages.extend(self.step_lines(action.clone()));
            messages.extend(match looks {
                true => self.look_window(),
                false => self.check_here(from),
            });
            events.append(&mut self.last_events);
            if !repeat_due(self.world(), before) {
                break;
            }
        }
        self.world_mut().moveloop.multi = 0;
        self.set_last_events(events);
        self.remember_lines(&messages);
        Reply::Done {
            events: self.last_events.clone(),
            messages,
            observation: self.get_observation(),
        }
    }

    /// The window of the pile that C `check_here` shows a form that cannot
    /// pick up; the engine's look says the other lines.
    // C: pickup.c check_here
    fn look_window(&mut self) -> Vec<String> {
        let w = self.world_mut();
        let count = w.pickup_pile().len();
        w.here_window(count)
    }
}

/// Whether `,` only looks: the hero's form cannot pick up what lies at her
/// feet, which she can reach.
// C: pickup.c pickup, notake
fn only_looks(w: &SimulationWorld) -> bool {
    w.engulfer().is_none() && w.can_reach_floor_here() && hero_form(w).is_some_and(notake)
}

/// Whether a count applies to `cmd`. C's `dopickup`, `dopay`,
/// `doswapweapon`, `dowield`, `doquiver_core` and `ok_to_throw` (`t`, `f`:
/// the count is the shot limit) set `multi = 0`. A command that asked
/// something runs once: C would ask again for each repeat, and one call
/// has one set of answers.
pub(crate) fn repeats(cmd: &Command, answers: &[Answer]) -> bool {
    use Command::*;
    let once = matches!(cmd, Pickup | Pay | Swap | Wield | Quiver | Throw | Fire);
    answers.is_empty() && !once
}

/// Whether C's loop runs the command again after a step from `before`.
fn repeat_due(w: &SimulationWorld, before: (u64, u32)) -> bool {
    w.moveloop.multi > 0 && !w.interrupted() && clock(w) != before && !game_over(w)
}

/// The turn and the hero's energy: unchanged when a step took no time.
fn clock(w: &SimulationWorld) -> (u64, u32) {
    (w.scheduler.turn, w.scheduler.hero_energy)
}
