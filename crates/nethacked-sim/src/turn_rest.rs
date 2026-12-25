//! A question asked inside the turn, and the rest of the turn it stops.
//!
//! C waits in the question with its frames on the stack. The engine cannot
//! wait inside a call: a caller of a step that may ask looks at
//! [`SimulationWorld::turn_stops`] after it, which keeps the place, and
//! returns; so do its callers up to `turn_loop`. The answer finishes the
//! function that asked, then the prayer it was asked in, then the turn from
//! the place kept. Nothing happens in between: C reads nothing else. A
//! monster's own question keeps its frames in `question/monster.rs`.

use nethacked_arena::ActorId;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_core::Reply;
use nethacked_types::{Alignment, Coord};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::wear::Slips;
use crate::world::SimulationWorld;

/// Where in the turn the question was asked: what C had still to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnStage {
    /// mon.c `movemon`: the monsters of its pass that have not moved, and
    /// its `somebody_can_move`.
    // not modelled: the rest of the asking monster's own `dochug`, which
    // runs before the answer: `mattacku` would need its frames kept (M8)
    Monsters { left: Vec<ActorId>, can_move: bool },
    /// do_wear.c `glibr`: what has still to slide off, then `nh_timeout`.
    Slips { rest: Slips, wtcap: EncumbranceTier },
    /// timeout.c `nh_timeout`: its `u.uprops[]` loop from property `next`.
    /// `wtcap` is C's `mvl_wtcap`.
    Timeouts { next: usize, wtcap: EncumbranceTier },
    /// allmain.c `moveloop_core`, after the `tele` of teleportitis from `from`.
    Teleported { from: Coord },
    /// allmain.c `moveloop_core`, after the change of form.
    FormChanged,
    /// allmain.c `moveloop_core`, after `unmul`; whether she can move again.
    Unmul { free: bool },
    /// The turn's own things are done.
    Done,
}

/// The rest of the turn while a question waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnRest {
    pub stage: TurnStage,
    /// C `u.umoved`.
    pub moved: bool,
    /// What `u.umovement` is below zero, until a new turn allots more.
    pub owed: u32,
}

/// The locals of pray.c `pleased` while a trouble it mends asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrayerRest {
    /// C `g_align`.
    pub god: Alignment,
    pub action: i32,
    pub tryct: i32,
}

impl SimulationWorld {
    /// A question asked inside this turn waits for its answer.
    pub(crate) fn turn_asks(&self) -> bool {
        self.pending.is_some() && !self.moveloop.asked_before
    }

    /// The turn has stopped in a question, and its place is kept.
    pub(crate) fn turn_waits(&self) -> bool {
        self.monster_asks() || self.moveloop.turn_rest.is_some()
    }

    /// Whether the turn stops here: a question waits, and the rest of the
    /// turn is `stage` unless a callee has kept its own place.
    pub(crate) fn turn_stops(&mut self, stage: TurnStage) -> bool {
        if !self.turn_waits() {
            if !self.turn_asks() {
                return false;
            }
            self.moveloop.turn_rest = Some(TurnRest {
                stage,
                moved: false,
                owed: 0,
            });
        }
        true
    }

    /// [`Self::turn_stops`] of `turn_loop`, which adds its own locals.
    pub(crate) fn loop_stops(&mut self, stage: TurnStage, moved: bool, owed: u32) -> bool {
        if !self.turn_stops(stage) {
            return false;
        }
        if let Some(r) = self.monster_resume() {
            (r.umoved, r.owed) = (moved, owed);
        } else if let Some(r) = &mut self.moveloop.turn_rest {
            (r.moved, r.owed) = (moved, owed);
        }
        true
    }

    /// The answer to the pending question, then the prayer and the turn that
    /// waited for it. One that asks again leaves them waiting.
    pub(crate) fn handle_answer(&mut self, reply: Reply) -> Vec<GameEvent> {
        self.moveloop.asked_before = false;
        let rest = self.moveloop.turn_rest.take();
        let mut speed = self.scheduler.hero_speed;
        if let Some(TurnStage::Monsters { .. }) = rest.as_ref().map(|r| &r.stage) {
            self.attack.mon_moving = true;
        }
        let mut events = self.take_answer(reply);
        if self.pending.is_none() && !self.hero_gone() {
            if let Some(prayer) = self.moveloop.prayer_rest.take() {
                self.mend_troubles(prayer, None, &mut events);
            }
        }
        let Some(rest) = rest else {
            return events;
        };
        self.attack.mon_moving = false;
        self.prorate_movement(&mut speed);
        if self.pending.is_some() {
            self.moveloop.turn_rest = Some(rest);
        } else if !self.hero_gone() {
            self.turn_goes_on(rest, &mut events);
            self.update_memory(); // the map as she sees it after the turn
        }
        events
    }

    /// The rest of `hero_turn` from the change of form.
    // C: allmain.c moveloop_core
    pub(crate) fn hero_turn_after_tele(&mut self, events: &mut Vec<GameEvent>) {
        self.change_form(events);
        if !self.turn_stops(TurnStage::FormChanged) {
            self.hero_turn_after_form(events);
        }
    }

    /// The turn from the place where the question stopped it.
    // C: allmain.c moveloop_core
    fn turn_goes_on(&mut self, rest: TurnRest, events: &mut Vec<GameEvent>) {
        let (speed, moved) = (self.scheduler.hero_speed, rest.moved);
        match rest.stage {
            TurnStage::Monsters { left, can_move } => {
                self.attack.mon_moving = true;
                let can_move = self.movemon_pass(left, can_move, events);
                self.attack.mon_moving = false;
                return self.turn_loop(Some(can_move), moved, rest.owed, events);
            }
            TurnStage::Slips { rest, wtcap } => {
                self.turn_from_slips(rest, wtcap, moved, events);
            }
            TurnStage::Timeouts { next, wtcap } => {
                self.props_time_out(next, (wtcap, moved), events);
                self.turn_after_timeouts(wtcap, moved, events);
            }
            TurnStage::Teleported { from } => {
                self.teleported_from(from, events);
                self.hero_turn_after_tele(events);
                self.end_new_turn(events);
            }
            TurnStage::FormChanged => {
                self.hero_turn_after_form(events);
                self.end_new_turn(events);
            }
            TurnStage::Unmul { free } => self.end_after_unmul(free, events),
            TurnStage::Done => {}
        }
        self.finish_turn(moved, speed, events);
    }
}
