//! The question on the first level's up stairs (do.c `doup`): its state, its
//! prompt and its answer.

use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// do.c `doup` on the first level, which a cursed potion of levitation calls
/// (potion.c `peffect_levitation`): climb out of the dungeon?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClimbQuestion {
    pub prompt: String,
    /// C `otmp->dknown`: she saw the potion, so the answer teaches its type.
    pub seen: bool,
    /// The energy of the command that asked.
    pub spent: u32,
}

impl ClimbQuestion {
    /// Yes or no.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::YesNo,
            rows: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// The answer to the question on the first level's stairs: `y` takes her
    /// out of the dungeon, any other leaves her on the level. Then the rest of
    /// the potion, which has shown itself either way.
    // C: do.c doup; potion.c peffect_levitation, dopotion
    pub(crate) fn answer_climb(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Climb(ClimbQuestion {
            prompt,
            seen,
            spent,
        })) = self.pending.take()
        else {
            return events;
        };
        if matches!(reply, Reply::Text(_) | Reply::Picks(_)) {
            // C yn_function waits for one of its answers
            say(&mut events, &prompt);
            self.pending = Some(PendingQuestion::Climb(ClimbQuestion {
                prompt,
                seen,
                spent,
            }));
            return events;
        }
        if reply == Reply::Yes {
            // not modelled: next_to_u, a pet on a leash (M5)
            events.extend(self.handle_ascend());
        }
        if self.ending.game.is_none() {
            self.float_vs_flight(); // levitating blocks flying
            self.potion_shown(Some(K::POT_LEVITATION).filter(|_| seen));
            self.scheduler.hero_act(spent);
        }
        events
    }
}
