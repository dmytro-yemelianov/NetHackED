//! The menu of the scroll of identify (invent.c `menu_identify`): its state,
//! its prompt and its answer.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_i18n::Messages;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionRow, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// invent.c `identify_pack`: `remaining` objects still to identify, chosen
/// from `rows`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentifyQuestion {
    pub remaining: u32,
    pub rows: Vec<QuestionRow>,
    pub prompt: String,
    /// C `!first`: some are identified already.
    #[serde(default)]
    pub next: bool,
    /// The empty choices so far; the fifth ends it.
    #[serde(default)]
    pub tries: u8,
    /// The energy of the command that asked.
    #[serde(default)]
    pub spent: u32,
    /// The throne that asked (sit.c `throne_sit_effect`): it may vanish after
    /// the last menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub throne: Option<Coord>,
}

/// C `menu_identify`'s `tryct`.
const TRYCT: u8 = 5;

/// C `menu_identify`'s loop between two menus.
pub(crate) struct Identifying {
    /// C `id_limit`: how many objects are left to identify.
    pub(crate) id_limit: u32,
    /// C `!first`: some are identified already.
    pub(crate) next: bool,
    /// The empty choices so far, C `5 - tryct`.
    pub(crate) tries: u8,
}

impl IdentifyQuestion {
    /// A menu of the rows.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Menu,
            rows: self.rows.clone(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// The next menu of `menu_identify`'s loop, or its end: no eligible
    /// items are left.
    pub(crate) fn ask_identify(&mut self, now: Identifying, events: &mut Vec<GameEvent>) {
        let rows = self.unidentified_rows();
        if rows.is_empty() {
            say(events, Messages::that_was_all(self.locale));
            return;
        }
        self.pending = Some(PendingQuestion::Identify(IdentifyQuestion {
            remaining: now.id_limit,
            rows,
            prompt: Messages::what_to_identify(now.next, self.locale).into(),
            next: now.next,
            tries: now.tries,
            spent: 0,
            throne: None,
        }));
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
        let Some(PendingQuestion::Identify(IdentifyQuestion {
            remaining,
            rows,
            next,
            tries,
            spent,
            throne,
            ..
        })) = self.pending.take()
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
        self.identify_goes_on(spent, throne, &mut events);
        events
    }

    /// What the next menu keeps of the last one, or, when there is none, the
    /// end of the command that asked: its throne may vanish, its time passes.
    fn identify_goes_on(&mut self, spent: u32, throne: Option<Coord>, events: &mut Vec<GameEvent>) {
        if let Some(PendingQuestion::Identify(q)) = &mut self.pending {
            (q.spent, q.throne) = (spent, throne);
            return;
        }
        if let Some(at) = throne {
            self.throne_may_vanish(at, events);
        }
        self.scheduler.hero_act(spent);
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
