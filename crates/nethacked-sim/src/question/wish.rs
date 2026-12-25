//! The question of a wish (zap.c `makewish`): its state, who gave the wish,
//! its prompt and its answer. The turn of the loop is `wish_for`
//! (`actions/wish.rs`).

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_i18n::Messages;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::engrave::Doengrave;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What gave the hero a wish: where C's `makewish` returns to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WishGiver {
    /// Nothing is left to do.
    #[default]
    Other,
    /// The debug mode's command (wizcmds.c `wiz_wish`): it takes no time.
    Debug,
    /// A zapped wand (zap.c `zapnodir`, `dozap`): it is learned, and dust if
    /// this was its last charge.
    Wand(ItemId),
    /// The djinni of a rubbed lamp (apply.c `dorub`): the magic lamp is known.
    Lamp,
    /// The throne at this place (sit.c `throne_sit_effect`): it may vanish.
    Throne(Coord),
    /// The demon of the fountain at this place (fountain.c `dowaterdemon`):
    /// it may dry up.
    Fountain(Coord),
    /// Vlad's throne (sit.c `special_throne_effect`): its power is spent.
    VladsThrone(Coord),
    /// A wand she engraves with (engrave.c `doengrave_sfx_item_WAN`): it is
    /// learned, and she goes on to write `text`.
    Engraving {
        wand: ItemId,
        writing: Box<Doengrave>,
        text: String,
    },
}

/// zap.c `makewish`: the tries so far (`tries` of MAXWISHTRY), and what
/// the command that gave the wish does after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WishQuestion {
    pub tries: u8,
    pub prompt: String,
    #[serde(default)]
    pub giver: WishGiver,
}

impl WishQuestion {
    /// A line of text.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Text,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// Not modelled: `resume_wish`, for a terminal that is gone.
    // C: zap.c makewish
    pub(crate) fn ask_wish(&mut self, tries: u8, giver: WishGiver) {
        self.pending = Some(PendingQuestion::Wish(WishQuestion {
            tries,
            prompt: Messages::what_wish(tries > 0, self.locale).into(),
            giver,
        }));
    }

    /// Whether the wand of `writing` left a wish to answer: then the rest of
    /// the engraving waits with it.
    // C: part of engrave.c doengrave_sfx_item_WAN
    pub(crate) fn wish_waits_with(&mut self, writing: &Doengrave, text: &str) -> bool {
        let Some(PendingQuestion::Wish(q)) = &mut self.pending else {
            return false;
        };
        if let WishGiver::Wand(wand) = q.giver {
            q.giver = WishGiver::Engraving {
                wand,
                writing: Box::new(writing.clone()),
                text: text.into(),
            };
        }
        true
    }

    /// The answer to the wish's question: Escape is an empty line, which is a
    /// wish for anything. An answer of another kind asks again.
    pub(crate) fn answer_wish(&mut self, reply: Reply) -> Vec<GameEvent> {
        match reply {
            Reply::Text(line) => self.wish_for(&line, self.wizard()),
            Reply::Quit => self.wish_for("", self.wizard()),
            Reply::Yes | Reply::No | Reply::Picks(_) | Reply::Position(_) => {
                let mut events = Vec::new();
                if let Some(view) = self.pending_question() {
                    say(&mut events, &view.text);
                }
                events
            }
        }
    }
}
