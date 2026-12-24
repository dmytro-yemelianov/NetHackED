//! C do_wear.c `inaccessible_equipment`: what is worn under something else.

use nethacked_arena::ItemId;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Locale};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// What covers the worn `obj`, a cloak before a suit; with
    /// `only_if_known_cursed` only what she knows she cannot take off.
    // C: do_wear.c inaccessible_equipment
    fn covering(&self, obj: ItemId, only_if_known_cursed: bool) -> Vec<ItemId> {
        let blocks = |x: &ItemId| {
            let item = &self.arena.items[*x];
            !only_if_known_cursed || (item.buc == Buc::Cursed && item.obj.bknown)
        };
        let worn = &self.worn;
        let over = |slots: [Option<ItemId>; 2]| slots.into_iter().flatten().collect::<Vec<_>>();
        let over = if worn.uarm == Some(obj) {
            over([worn.uarmc, None])
        } else if worn.uarmu == Some(obj) {
            over([worn.uarmc, worn.uarm])
        } else if [worn.uleft, worn.uright].contains(&Some(obj)) {
            over([worn.uarmg, None])
        } else {
            Vec::new()
        };
        // one that blocks is enough, and the line names both
        match over.iter().any(blocks) {
            true => over,
            false => Vec::new(),
        }
    }

    /// C `inaccessible_equipment(obj, NULL, only_if_known_cursed)`.
    // C: do_wear.c inaccessible_equipment
    pub fn is_inaccessible(&self, obj: ItemId, only_if_known_cursed: bool) -> bool {
        !self.covering(obj, only_if_known_cursed).is_empty()
    }

    /// C `inaccessible_equipment(obj, verb, FALSE)`, with the line that she
    /// must take off what covers it; `verb` is "dip" or "grease".
    // C: do_wear.c inaccessible_equipment
    pub(crate) fn inaccessible_equipment(
        &mut self,
        obj: Option<ItemId>,
        verb: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(obj) = obj else {
            return false;
        };
        let over = self.covering(obj, false);
        let outer = match over[..] {
            [] => return false,
            [one] => self.yname_observe(one),
            // "your cloak and suit" (C `sameprefix`: one owner)
            [cloak, suit, ..] => {
                let same = self.shk_your(cloak) == self.shk_your(suit);
                let cloak = self.yname_observe(cloak);
                let suit = match same {
                    true => self.xname_observe(suit),
                    false => self.yname_observe(suit),
                };
                match self.locale {
                    Locale::En => format!("{cloak} and {suit}"),
                    Locale::Uk => format!("{cloak} і {suit}"),
                }
            }
        };
        let obj = self.yname_observe(obj);
        say(
            events,
            &Messages::take_off_outer_armor(&outer, verb, &obj, self.locale),
        );
        true
    }
}
