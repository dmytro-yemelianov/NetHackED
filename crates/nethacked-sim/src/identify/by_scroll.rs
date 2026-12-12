//! The scroll of identify (C `read.c` `seffect_identify`) and the menu that
//! asks which objects to identify (`invent.c` `menu_identify`).

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::Reply;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::{PendingQuestion, QuestionRow};
use crate::world::{say, SimulationWorld};

/// C `menu_identify`'s `tryct`.
const TRYCT: u8 = 5;

/// C `menu_identify`'s loop between two menus.
struct Identifying {
    /// C `id_limit`: how many objects are left to identify.
    id_limit: u32,
    /// C `!first`: some are identified already.
    next: bool,
    /// The empty choices so far, C `5 - tryct`.
    tries: u8,
}

impl SimulationWorld {
    /// The effect of `sobj`, a scroll of identify the engine has used up.
    // C: read.c seffect_identify
    pub(crate) fn seffect_identify(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        // seffects, read.c:2200, just for trying; the other scrolls' draw
        // comes with their effects (M7)
        self.exercise(Attr::Wis, true, events);
        // not modelled: the spell of identify, SPE_IDENTIFY (M7)
        let (blessed, cursed) = (sobj.buc == Buc::Blessed, sobj.buc == Buc::Cursed);
        let already_known = self.oc_name_known(K::SCR_IDENTIFY);
        // scroll just identifies itself for any scroll read while confused
        // or for cursed scroll read without knowing identify yet
        let only_itself = self.confusion() || (cursed && !already_known);
        if only_itself || !already_known {
            say(
                events,
                Messages::scroll_of_identify(only_itself, self.locale),
            );
        }
        self.learnscrolltyp(K::SCR_IDENTIFY);
        if only_itself {
            return;
        }
        if self.invent().is_empty() && self.player_gold == 0 {
            say(events, Messages::nothing_else_to_identify(self.locale));
            return;
        }
        let mut cval = 1;
        if blessed || (!cursed && self.rn2(5) == 0) {
            cval = self.rn2(5);
            // note: if cval==0, identify all items
            // not modelled: u.moreluck, a luckstone's part of Luck (M5)
            if cval == 1 && blessed && self.player_luck > 0 {
                cval += 1;
            }
        }
        self.identify_pack(cval as usize, !already_known, events);
    }

    /// Asks which of the unidentified objects to identify, `id_limit` at
    /// most. The answer comes to [`Self::answer_identify`].
    // C: invent.c menu_identify
    pub(super) fn menu_identify(&mut self, id_limit: u32, events: &mut Vec<GameEvent>) {
        self.ask_identify(
            Identifying {
                id_limit,
                next: false,
                tries: 0,
            },
            events,
        );
    }

    /// The next menu of `menu_identify`'s loop, or its end: no eligible
    /// items are left.
    fn ask_identify(&mut self, now: Identifying, events: &mut Vec<GameEvent>) {
        let rows = self.unidentified_rows();
        if rows.is_empty() {
            say(events, Messages::that_was_all(self.locale));
            return;
        }
        self.pending = Some(PendingQuestion::Identify {
            remaining: now.id_limit,
            rows,
            prompt: Messages::what_to_identify(now.next, self.locale).into(),
            next: now.next,
            tries: now.tries,
            spent: 0,
        });
    }

    /// The menu's rows: the objects not fully identified, by class in the
    /// pack's order, and by letter in each class. Its names observe them.
    // C: part of `query_objlist` (pickup.c)
    fn unidentified_rows(&mut self) -> Vec<QuestionRow> {
        // not modelled: the sortloot option (ROGUE-like orders, M8)
        let mut pack = self.unidentified_pack();
        self.sort_by_invlet(&mut pack);
        let classes = DEF_INV_ORDER.iter().copied();
        let sorted: Vec<ItemId> = classes
            .flat_map(|class| {
                let of_class = |id: &ItemId| self.arena.items[*id].class == class;
                pack.iter().copied().filter(of_class).collect::<Vec<_>>()
            })
            .collect();
        let row = |id| QuestionRow {
            item: id,
            letter: self.arena.items[id].obj.invlet,
            text: self.doname_observe(id),
        };
        sorted.into_iter().map(row).collect()
    }

    /// The answer to `menu_identify`'s question: more picks than the limit
    /// are cut to it, and they are identified in the order the player's
    /// window gives them. An empty choice asks again, five times at most;
    /// Escape ends it, and then the command that asked takes its time.
    // C: invent.c menu_identify
    pub(crate) fn answer_identify(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Identify {
            remaining,
            rows,
            next,
            tries,
            spent,
            ..
        }) = self.pending.take()
        else {
            return events;
        };
        if let Reply::Picks(picks) = reply {
            let picked = picked_rows(&rows, &picks);
            let mut now = Identifying {
                id_limit: remaining,
                next,
                tries,
            };
            if picked.is_empty() {
                now.tries += 1;
                if now.tries < TRYCT {
                    say(&mut events, Messages::choose_or_decline(self.locale));
                    self.ask_identify(now, &mut events);
                } else {
                    say(&mut events, Messages::no_more_choosing(self.locale));
                }
            } else {
                for id in picked.into_iter().take(remaining as usize) {
                    self.identify(id, &mut events);
                    now.id_limit -= 1;
                }
                now.next = true;
                if now.id_limit > 0 {
                    self.ask_identify(now, &mut events);
                }
            }
        }
        match &mut self.pending {
            Some(PendingQuestion::Identify { spent: held, .. }) => *held = spent,
            _ => self.scheduler.hero_act(spent),
        }
        events
    }
}

/// The objects of the picked rows, each once. A count means nothing here.
fn picked_rows(rows: &[QuestionRow], picks: &[(usize, u32)]) -> Vec<ItemId> {
    let mut picked = Vec::new();
    for row in picks.iter().filter_map(|(i, _)| rows.get(*i)) {
        if !picked.contains(&row.item) {
            picked.push(row.item);
        }
    }
    picked
}
