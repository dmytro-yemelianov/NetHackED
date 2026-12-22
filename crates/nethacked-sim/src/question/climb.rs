//! The question on the first level's up stairs (do.c `doup`): its state, its
//! prompt and its answer.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Tile};
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// do.c `doup` on the first level: climb out of the dungeon? She asked for it
/// herself, or a cursed potion of levitation takes her up (potion.c
/// `peffect_levitation`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClimbQuestion {
    pub prompt: String,
    /// The potion that takes her up: whether she saw it (C `otmp->dknown`), so
    /// that the answer teaches its type. `None` when she climbs by herself.
    pub potion: Option<bool>,
    /// The energy of the potion's command. The stairs take theirs when she
    /// climbs, and a refusal is free (C `ECMD_OK`).
    pub spent: u32,
}

impl ClimbQuestion {
    /// Yes or no.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::YesNo,
            rows: Vec::new(),
            heads: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// Whether the stairs up here lead out of the dungeon (C
    /// `ledger_no(&u.uz) == 1`).
    pub(crate) fn on_first_level(&self) -> bool {
        self.depth == 1 && self.current_branch == BranchId::DungeonsOfDoom
    }

    /// The command `<`. On the first level C asks before she leaves for good,
    /// once the load lets her climb.
    // not modelled: dungeon.c's `prev_level` with its stairways (the
    // engine's handle_ascend reads the level off the tile) (M6b)
    // C: do.c doup
    pub(crate) fn doup(&mut self, events: &mut Vec<GameEvent>) {
        self.set_move_cmd(b'<' as i32, 0);
        if self.u_rooted(events) {
            self.scheduler.hero_act(NORMAL_SPEED);
            return;
        }
        // "up" to get out of a pit...
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit {
            self.climb_pit(events);
            self.scheduler.hero_act(NORMAL_SPEED);
            return;
        }
        let tile = self.level.get_tile(self.hero_coord()).clone();
        let out = self.on_first_level() && matches!(tile, Tile::Stairs { up: true });
        if !out {
            events.extend(self.handle_ascend());
        } else if !self.doup_too_heavy(&tile, events) {
            self.ask_climb(None);
        }
    }

    /// Asks whether to leave the dungeon; [`Self::answer_climb`] goes on.
    pub(crate) fn ask_climb(&mut self, potion: Option<bool>) {
        self.pending = Some(PendingQuestion::Climb(ClimbQuestion {
            prompt: Messages::no_return(self.locale).into(),
            potion,
            spent: 0,
        }));
    }

    /// The answer to the question on the first level's stairs: `y` takes her
    /// out of the dungeon, any other leaves her on the level. Then the rest of
    /// the potion, if one took her up, which has shown itself either way.
    // C: do.c doup; potion.c peffect_levitation, dopotion
    pub(crate) fn answer_climb(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Climb(q)) = self.pending.take() else {
            return events;
        };
        if matches!(reply, Reply::Text(_) | Reply::Picks(_)) {
            // C yn_function waits for one of its answers
            say(&mut events, &q.prompt);
            self.pending = Some(PendingQuestion::Climb(q));
            return events;
        }
        if reply == Reply::Yes {
            // not modelled: next_to_u, a pet on a leash (M7)
            events.extend(self.handle_ascend());
        }
        if let Some(seen) = q.potion.filter(|_| self.ending.game.is_none()) {
            self.float_vs_flight(); // levitating blocks flying
            self.potion_shown(Some(K::POT_LEVITATION).filter(|_| seen));
            self.scheduler.hero_act(q.spent);
        }
        events
    }
}
