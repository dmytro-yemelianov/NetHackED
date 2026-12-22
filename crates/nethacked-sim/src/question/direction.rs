//! The question where to dig (cmd.c `getdir` for dig.c `use_pick_axe`): its
//! state, its prompt and its answer, a movement key as text.

use nethacked_arena::ItemId;
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::dig::DIR_KEYS;
use crate::events::GameEvent;
use crate::monmove::flags::nodiag;
use crate::trap::pits::DIRS;
use crate::world::SimulationWorld;

/// dig.c `use_pick_axe`: in what direction does the hero dig?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectionQuestion {
    /// C's `qbuf`, with the keys of the likely directions.
    pub prompt: String,
    /// The pick or the axe.
    pub obj: ItemId,
}

impl DirectionQuestion {
    /// One key: `h` `j` `k` `l` `y` `u` `b` `n`, `<`, `>`, `.` or `s`.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Text,
            rows: Vec::new(),
            heads: Vec::new(),
        }
    }
}

/// C `movecmd` and getdir's own keys: `u.dx`, `u.dy` and `u.dz`.
fn direction_of(key: &str) -> Option<(i32, i32, i32)> {
    Some(match key.trim() {
        "." | "s" => (0, 0, 0),
        ">" => (0, 0, 1),
        "<" => (0, 0, -1),
        key => {
            let nth = DIR_KEYS.iter().position(|k| key == k.to_string())?;
            (DIRS[nth].0, DIRS[nth].1, 0)
        }
    })
}

impl SimulationWorld {
    /// The answer to where she digs: a key that is no direction, or no
    /// answer, ends the command and takes no time.
    // not modelled: getdir's help window for a wrong key, and its mouse (M8)
    // C: cmd.c getdir; dig.c use_pick_axe
    pub(crate) fn answer_direction(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Direction(q)) = self.pending.take() else {
            return events;
        };
        let Reply::Text(key) = reply else {
            return events;
        };
        let Some((mut dx, mut dy, dz)) = direction_of(&key) else {
            return events;
        };
        if dx != 0 && dy != 0 && self.youmonst_data().is_some_and(nodiag) {
            let line = nethacked_i18n::Messages::cant_orient_yourself(self.locale);
            crate::world::say(&mut events, line);
            return events;
        }
        if dz == 0 && self.hero_moves_at_random() {
            let (x, y) = self.confdir().delta();
            (dx, dy) = (x as i32, y as i32);
        }
        if self.uwep() == Some(q.obj) && self.use_pick_axe2(q.obj, (dx, dy, dz), &mut events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }
}
