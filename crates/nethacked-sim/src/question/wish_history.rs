//! The debug mode's wish, and the wishes made before (wizcmds.c `wiz_wish`,
//! zap.c `wish_history`). Only the replay of a trace has the debug mode.

use nethacked_core::Reply;
use nethacked_i18n::Messages;

use super::{MagicAsk, WishGiver};
use crate::events::GameEvent;
use crate::wish::mungspaces;
use crate::world::SimulationWorld;

/// C `MAX_WISH_HISTORY` (zap.c).
const MAX_WISH_HISTORY: usize = 20;

impl SimulationWorld {
    /// C `wiz_wish()`; with the `m` prefix it offers the earlier wishes, the
    /// newest first.
    // C: wizcmds.c wiz_wish, zap.c makewish, wish_history_menu
    pub fn wiz_wish(&mut self, menu_requested: bool) {
        if !menu_requested || self.wish_history.is_empty() {
            return self.ask_wish(0, WishGiver::Debug);
        }
        let wishes: Vec<String> = self.wish_history.iter().rev().cloned().collect();
        let rows = Self::text_rows(wishes.iter().cloned());
        let title = Messages::wish_what(self.locale).into();
        self.ask_magic(MagicAsk::EarlierWishes { wishes }, title, rows);
    }

    /// The earlier wish she picked is the line she typed; none is an empty one.
    // C: zap.c wish_history_menu, makewish
    pub(super) fn answer_earlier_wish(
        &mut self,
        wishes: &[String],
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        let picked = match reply {
            Reply::Picks(picks) => picks.first().and_then(|(row, _)| wishes.get(*row)),
            _ => None,
        };
        self.ask_wish(0, WishGiver::Debug);
        let line = picked.map_or("", String::as_str);
        events.extend(self.wish_for(line, self.wizard()));
    }

    /// C `wish_history_add(buf)`: kept, unless an earlier wish begins it.
    // C: zap.c wish_history_add
    pub(crate) fn wish_history_add(&mut self, line: &str) {
        let buf = String::from_utf8_lossy(&mungspaces(line.bytes())).into_owned();
        let begins = |old: &String| {
            let head = buf.as_bytes().get(..old.len());
            head.is_some_and(|h| h.eq_ignore_ascii_case(old.as_bytes()))
        };
        if self.wish_history.iter().any(begins) {
            return;
        }
        if self.wish_history.len() == MAX_WISH_HISTORY {
            self.wish_history.remove(0);
        }
        self.wish_history.push(buf);
    }
}
