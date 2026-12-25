//! A monster's question to the hero (C2): minion.c `bribe`'s `getlin`,
//! mhitu.c `doseduce`'s and `mayberem`'s `y_n`, vault.c `invault`'s `getlin`.
//!
//! C asks in the middle of the monster's move and waits there. The engine
//! cannot wait inside a call, so the function that asks stores its stage
//! here and returns; each caller up to `turn_loop` sees
//! [`SimulationWorld::monster_asks`], keeps what its own C frame still needs
//! in [`Resume`] and returns. The answer finishes the function from its
//! stage, then the rest of that monster's `dochug` and `dochugw`, the rest of
//! `movemon`'s pass and the rest of `moveloop_core`'s loop. Nothing else
//! happens in between: C reads nothing else and no time passes.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::vault::GuardAsk;
use crate::world::{is_zero_u32, say, SimulationWorld};

/// The question a monster asks, and where its turn stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonsterQuestion {
    pub prompt: String,
    /// `Text` for `getlin`, `YesNo` for `y_n`.
    pub kind: QuestionKind,
    /// The monster that asks.
    pub mon: ActorId,
    /// The function that asked, and how far it got.
    pub stage: MonsterStage,
    /// What its callers had in their locals.
    pub resume: Resume,
}

/// The function that asked and its locals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonsterStage {
    /// minion.c `demon_talk`, in `bribe`: the demand (the offer is the answer).
    Bribe { demand: i64 },
    /// mhitu.c `doseduce`'s loop over the rings of adornment at `ring`;
    /// `gloves`: the question is `mayberem`'s about the gloves before it.
    SeduceRing {
        ring: ItemId,
        gloves: bool,
        seduction: Seduction,
    },
    /// mhitu.c `doseduce`'s `mayberem` of the piece worn in `slot`.
    SeduceArmor { slot: Undress, seduction: Seduction },
    /// vault.c `invault`: the guard asks her name, `tries` more times (C
    /// `trycount`). No monster moves: the turn's own things wait.
    Guard { ask: GuardAsk, tries: u8 },
}

/// The locals of mhitu.c `doseduce` that outlive a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seduction {
    /// A succubus, not an incubus.
    pub fem: bool,
    /// C `tried_gloves`: she tried the gloves, or a welded weapon keeps them on.
    pub tried_gloves: bool,
    /// C `Who`: her name, or "She" or "He" when she is not seen.
    pub who: String,
    /// C `seewho`: the hero saw her when it began.
    pub seewho: bool,
}

/// The `mayberem` calls of `doseduce`, in C's order (mhitu.c:2119-2128).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Undress {
    Cloak,
    Suit,
    Boots,
    Gloves,
    Shield,
    Helm,
    Shirt,
}

impl Undress {
    /// The calls in order.
    pub const ALL: [Undress; 7] = [
        Undress::Cloak,
        Undress::Suit,
        Undress::Boots,
        Undress::Gloves,
        Undress::Shield,
        Undress::Helm,
        Undress::Shirt,
    ];
}

/// The locals of the C frames above the asking function.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resume {
    /// `dochug`'s `distfleeck` (`inrange`, `nearby`, `scared`), which the
    /// rest of its turn reads after the blackmail.
    pub reach: Option<(bool, bool, bool)>,
    /// `dochugw`'s square of the monster before its turn and whether the
    /// hero saw it then.
    pub chugw: Option<(Coord, bool)>,
    /// `movemon`'s `somebody_can_move` so far in its pass.
    pub somebody_can_move: bool,
    /// `u.umoved` of the hero's move.
    pub umoved: bool,
    /// What `u.umovement` is below zero.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub owed: u32,
}

impl MonsterQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: self.kind,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

/// An answer that C's prompt does not take: it asks again.
fn fits(kind: QuestionKind, reply: &Reply) -> bool {
    match kind {
        QuestionKind::Text => !matches!(reply, Reply::Yes | Reply::No | Reply::Picks(_)),
        _ => !matches!(reply, Reply::Text(_) | Reply::Picks(_)),
    }
}

impl SimulationWorld {
    /// A monster's question waits for the hero: the monsters' turn stops.
    pub fn monster_asks(&self) -> bool {
        matches!(self.pending, Some(PendingQuestion::Monster(_)))
    }

    /// The question of the monster that asks, for its callers' locals.
    pub(crate) fn monster_resume(&mut self) -> Option<&mut Resume> {
        match &mut self.pending {
            Some(PendingQuestion::Monster(q)) => Some(&mut q.resume),
            _ => None,
        }
    }

    /// `mon` asks `prompt` at `stage`. `None`: the question waits. The engine
    /// holds one question: while the hero's own is pending the monster's
    /// gets C's default answer at once (`y_n`'s `n`, `getlin`'s Escape).
    // not modelled: a monster's question while the hero's own waits (gap)
    pub(crate) fn ask_monster(
        &mut self,
        mon: ActorId,
        prompt: String,
        kind: QuestionKind,
        stage: MonsterStage,
    ) -> Option<Reply> {
        if self.pending.is_some() {
            return Some(Reply::Quit);
        }
        let resume = Resume::default();
        let q = MonsterQuestion {
            prompt,
            kind,
            mon,
            stage,
            resume,
        };
        self.pending = Some(PendingQuestion::Monster(q));
        None
    }

    /// The asking function goes on from its stage with `reply`: its result
    /// (`demon_talk`'s or `doseduce`'s), or `None` when it asked again (an
    /// answer of another kind, or its next question).
    pub fn finish_monster_question(
        &mut self,
        reply: Reply,
        events: &mut Vec<GameEvent>,
    ) -> Option<i64> {
        let Some(PendingQuestion::Monster(q)) = self.pending.take() else {
            return None;
        };
        if !fits(q.kind, &reply) {
            say(events, &q.prompt);
            self.pending = Some(PendingQuestion::Monster(q));
            return None;
        }
        let ret = match q.stage {
            MonsterStage::Bribe { demand } => self.bribe_answered(q.mon, demand, &reply, events),
            MonsterStage::Guard { ask, tries } => {
                self.guard_named(ask, tries, &reply, events);
                0
            }
            stage => {
                let yes = reply == Reply::Yes;
                i64::from(self.seduce_answered(q.mon, stage, yes, events))
            }
        };
        (!self.monster_asks()).then_some(ret)
    }

    /// The answer: the function, the rest of the monster's turn, then the
    /// monsters that have not moved and the rest of the turn's loop.
    // C: monmove.c dochug, mon.c movemon, allmain.c moveloop_core
    pub(crate) fn answer_monster(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Monster(q)) = self.pending.clone() else {
            return events;
        };
        if matches!(q.stage, MonsterStage::Guard { .. }) {
            if self.finish_monster_question(reply, &mut events).is_some() {
                self.turn_after_invault(q.resume.umoved, &mut events);
                self.update_memory();
            } else if let Some(r) = self.monster_resume() {
                *r = q.resume; // he asks again
            }
            return events;
        }
        let rest = self.movemon_rest_of_pass(q.mon);
        self.attack.mon_moving = true;
        let Some(ret) = self.finish_monster_question(reply, &mut events) else {
            self.attack.mon_moving = false;
            return events;
        };
        let died = self.dochug_resume(q.mon, &q.stage, q.resume.reach, ret, &mut events);
        if let Some(r) = self.monster_resume() {
            // not modelled: a question in the rest of its turn, whose dochugw
            // test is lost; no monster that asks does so twice in a turn
            (r.somebody_can_move, r.umoved) = (q.resume.somebody_can_move, q.resume.umoved);
            r.owed = q.resume.owed;
            self.attack.mon_moving = false;
            return events;
        }
        if let Some((from, already_saw)) = q.resume.chugw {
            self.dochugw_after(q.mon, from, already_saw, died, &mut events);
        }
        let can_move = self.movemon_pass(rest, q.resume.somebody_can_move, &mut events);
        self.attack.mon_moving = false;
        self.turn_loop(Some(can_move), q.resume.umoved, q.resume.owed, &mut events);
        self.update_memory(); // the map as she sees it after the monsters move
        events
    }
}
