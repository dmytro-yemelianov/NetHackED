//! C `iflags.last_msg` (flag.h:282): what the last line the hero was told is
//! about. C's `pline` resets it to `PLNMSG_UNKNOWN` for every line
//! (pline.c:281), and the caller that wants it sets it after its own line.
//! Here the world keeps the line that set it: any other line said after it,
//! in the same events or in a later command, clears it.

use crate::attack_state::PlnMsg;
use crate::world::{say, SimulationWorld};
use crate::GameEvent;

/// The text of the last line in `events`, if there is one.
fn last_line(events: &[GameEvent]) -> Option<&str> {
    events.iter().rev().find_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.as_str()),
        _ => None,
    })
}

impl SimulationWorld {
    /// C `pline(line)` and then `iflags.last_msg = flag`.
    // C: pline.c pline
    pub(crate) fn say_flagged(&mut self, events: &mut Vec<GameEvent>, line: &str, flag: PlnMsg) {
        say(events, line);
        self.attack.last_msg = flag;
        self.attack.last_msg_line = Some(line.to_string());
    }

    /// C `iflags.last_msg`: the flag of the last line, `PLNMSG_UNKNOWN` once
    /// a line other than the one that set it is said. `events` are the lines
    /// of the deed under way; with none, the flag stands as the last command
    /// left it.
    // C: pline.c pline (pline.c:281)
    pub(crate) fn last_msg(&self, events: &[GameEvent]) -> PlnMsg {
        match last_line(events) {
            None => self.attack.last_msg,
            Some(line) if self.attack.last_msg_line.as_deref() == Some(line) => {
                self.attack.last_msg
            }
            Some(_) => PlnMsg::Unknown,
        }
    }

    /// The lines a command told the hero: one said after the flagged line
    /// clears `iflags.last_msg`, as C's `pline` does (pline.c:281).
    // not modelled: the `vision_recalc` of a view left dirty before a line
    // (pline.c:266-272): the engine's lines are told after the deed (M8)
    // C: pline.c pline
    pub(crate) fn lines_told(&mut self, events: &[GameEvent]) {
        if self.last_msg(events) == PlnMsg::Unknown {
            self.attack.last_msg = PlnMsg::Unknown;
            self.attack.last_msg_line = None;
        }
    }
}
