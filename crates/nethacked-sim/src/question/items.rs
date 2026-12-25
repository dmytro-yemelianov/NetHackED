//! The questions of M7b's commands and items: what each asks and keeps, and the
//! stub of the port card that its answer goes to. The card that ports the
//! asking function words the question (`Messages`) and opens it with
//! [`SimulationWorld::ask_items`].

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionRow, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod answer;
mod pick;
mod tools;

pub use pick::FloorStep;
pub(crate) use pick::{DESTROY_ARMOR, FLOOR_EAT, FLOOR_TIN, OPEN_TIN};

/// What is asked, with what its answer needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemsAsk {
    /// artifact.c `invoke_create_portal`: the menu of dungeons; `dungeons` is
    /// the dungeon of each row.
    InvokePortal { obj: ItemId, dungeons: Vec<usize> },
    /// artifact.c `invoke_fling_poison`, `invoke_blinding_ray` -> `getdir`.
    InvokeDirection { obj: ItemId },
    /// artifact.c `invoke_untrap` -> trap.c `untrap` -> `getdir`.
    InvokeUntrap { obj: ItemId },
    /// artifact.c `invoke_charge_obj` -> `getobj("charge")`.
    InvokeCharge { obj: ItemId },
    /// read.c `do_genocide`: the kind, as typed; `tries` already made.
    GenocideSpecies { how: i32, tries: u8 },
    /// read.c `do_class_genocide`: the class, as typed.
    GenocideClass { tries: u8 },
    /// eat.c `lesshungry`: "Continue eating?".
    ContinueEating,
    /// eat.c `edibility_prompts`: whether to eat `food` anyway.
    MealWarning { food: ItemId },
    /// eat.c `consume_tin`: "Eat it?" of a tin of variety `way`.
    TinEat { tin: ItemId, way: i8 },
    /// eat.c `floorfood`: of what is here, `step`; `kit` is the tinning kit,
    /// or the tin opener, `None` to eat.
    Floor {
        kit: Option<ItemId>,
        step: FloorStep,
    },
    /// eat.c `floorfood` -> `getobj("eat")` or `getobj("tin")`.
    FloorPick { kit: Option<ItemId> },
    /// read.c `seffect_destroy_armor`, blessed -> `getobj("destroy")`.
    DestroyArmor { scroll: ItemId },
    /// read.c `seffect_fire`, blessed -> `getpos`; `dam` is already drawn.
    ExplodeWhere { dam: i32 },
    /// detect.c `use_crystal_ball`: the symbol to look for.
    CrystalBall { obj: ItemId },
    /// cmd.c `doterrain`: "View which?".
    Terrain,
    /// apply.c `use_grease` -> `getobj("grease")`.
    GreaseWhat { can: ItemId },
    /// apply.c `use_stone` -> `getobj("rub on the stone")`.
    StoneWhat { stone: ItemId },
    /// apply.c `use_royal_jelly` -> `getobj("rub the royal jelly on")`. The
    /// one lump `jelly` is out of the pack while she is asked; `split_from`
    /// is the stack it was split off: such a lump a refusal loses, as C does.
    JellyWhat {
        jelly: ItemId,
        split_from: Option<ItemId>,
    },
    /// apply.c `use_trap`, mounted and unskilled: "Continue your attempt?";
    /// `chance` is drawn before it.
    TrapContinue { trap: ItemId, chance: i32 },
    /// eat.c `use_tin_opener`: "Really wield" of a known cursed opener.
    WieldOpener { opener: ItemId },
    /// cmd.c `domonability`: "Hide [h] or spin a web [s]?" (`hsq`).
    HideOrWeb,
    /// polyself.c `dogaze`: "Really confuse X?" of a peaceful monster;
    /// `rest` are the monsters still to look at. It begins with `target`
    /// itself when she has looked at one before it (C's `looked`).
    GazeAt { target: ActorId, rest: Vec<ActorId> },
    /// pickup.c `loot_mon`: whether to take the saddle off `mon`.
    RemoveSaddle { mon: ActorId },
    /// apply.c `use_pole` -> `getpos`; the cursor starts at `from`.
    PoleWhere { pole: ItemId, from: Coord },
    /// apply.c `use_grapple` -> `getpos`.
    GrappleWhere { hook: ItemId, from: Coord },
    /// apply.c `use_grapple`, skilled: "Aim for what?" at `at`; `tohit` is
    /// drawn before it.
    GrappleMenu { hook: ItemId, at: Coord, tohit: u8 },
}

/// A question of an item or a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemsQuestion {
    pub ask: ItemsAsk,
    /// C's `qbuf`, or the menu's title.
    pub prompt: String,
    /// A menu's rows. Of the other kinds only the answer sees them: one row,
    /// the object it comes back to (the scroll of a genocide, the armor that
    /// is destroyed if none is named).
    pub rows: Vec<QuestionRow>,
    /// Energy the command spent before it asked.
    #[serde(default)]
    pub spent: u32,
}

impl ItemsAsk {
    fn kind(&self) -> QuestionKind {
        use ItemsAsk as A;
        match self {
            A::InvokePortal { .. } | A::Terrain | A::GrappleMenu { .. } => QuestionKind::Menu,
            A::InvokeDirection { .. }
            | A::InvokeUntrap { .. }
            | A::InvokeCharge { .. }
            | A::GenocideSpecies { .. }
            | A::GenocideClass { .. }
            | A::FloorPick { .. }
            | A::DestroyArmor { .. }
            | A::CrystalBall { .. }
            | A::GreaseWhat { .. }
            | A::StoneWhat { .. }
            | A::JellyWhat { .. }
            | A::HideOrWeb => QuestionKind::Text,
            A::ContinueEating
            | A::MealWarning { .. }
            | A::TinEat { .. }
            | A::TrapContinue { .. }
            | A::GazeAt { .. } => QuestionKind::YesNo,
            A::Floor { .. } | A::WieldOpener { .. } | A::RemoveSaddle { .. } => {
                QuestionKind::YesNoQuit
            }
            A::ExplodeWhere { .. } | A::PoleWhere { .. } | A::GrappleWhere { .. } => {
                QuestionKind::Position
            }
        }
    }

    /// Whether the line it waits for is the one key of C `getdir`.
    pub fn asks_direction(&self) -> bool {
        matches!(
            self,
            ItemsAsk::InvokeDirection { .. } | ItemsAsk::InvokeUntrap { .. }
        )
    }

    /// Whether `reply` answers a question of this kind.
    fn takes(&self, reply: &Reply) -> bool {
        matches!(
            (self.kind(), reply),
            (_, Reply::Quit)
                | (QuestionKind::Text, Reply::Text(_))
                | (QuestionKind::Position, Reply::Position(_))
                | (QuestionKind::Menu, Reply::Picks(_))
                | (
                    QuestionKind::YesNo | QuestionKind::YesNoQuit,
                    Reply::Yes | Reply::No
                )
        )
    }
}

impl ItemsQuestion {
    pub(crate) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: self.ask.kind(),
            rows: match self.ask.kind() {
                QuestionKind::Menu => self.rows.clone(),
                _ => Vec::new(), // the object the answer needs
            },
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// Asks `ask` with C's words `prompt` and, for a menu, its `rows`.
    pub fn ask_items(&mut self, ask: ItemsAsk, prompt: String, rows: Vec<QuestionRow>) {
        debug_assert!(self.pending.is_none(), "a question waits already");
        self.pending = Some(PendingQuestion::Items(ItemsQuestion {
            ask,
            prompt,
            rows,
            spent: 0,
        }));
    }

    /// The answer: a wrong kind of reply shows the question again.
    pub(crate) fn answer_items(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Items(q)) = self.pending.take() else {
            return events;
        };
        if !q.ask.takes(&reply) || !self.give_answer(&q, &reply, &mut events) {
            say(&mut events, &q.prompt);
            self.pending = Some(PendingQuestion::Items(q));
            return events;
        }
        if q.spent > 0 {
            self.scheduler.hero_act(q.spent);
        }
        events
    }
}
