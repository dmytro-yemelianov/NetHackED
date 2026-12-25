//! Turn scheduling ticks (C allmain.c moveloop_core, the monsters' side)
//! and hunger (C eat.c gethungry); the hero's steps are in `moveloop.rs`.

use nethacked_core::energy::hero_movement_gain;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::{carnivorous, herbivorous, metallivorous};
use nethacked_data::props::intrinsic::FROMFORM;
use nethacked_data::{Prop, WornMask};

use crate::events::GameEvent;
use crate::turn_rest::TurnStage;
use crate::wear::Slips;
use crate::world::SimulationWorld;

/// The place after a whole pass of `movemon` that returned `can_move`.
fn all_moved(can_move: bool) -> TurnStage {
    TurnStage::Monsters {
        left: Vec::new(),
        can_move,
    }
}

impl SimulationWorld {
    /// C `moveloop_core` after a hero's action that took time: the
    /// monsters move while one of them has a move left and the hero has not;
    /// when nobody has, a new turn. Then what follows each hero's action.
    /// `owed` is what C's `u.umovement` is below zero. `resumed`: the `somebody_can_move` of
    /// the pass that a monster's question cut short, which its answer has
    /// finished ([`Self::answer_monster`]). A monster's question stops the
    /// loop where C waits in it.
    // not modelled: what is owed when a monster's question stops the loop (M7c)
    // C: allmain.c moveloop_core
    pub(crate) fn turn_loop(
        &mut self,
        mut resumed: Option<bool>,
        moved: bool,
        mut owed: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let mut speed = self.scheduler.hero_speed;
        self.moveloop.asked_before = self.pending.is_some() && !self.turn_waits();
        // hero can't move this turn loop
        while !self.hero_gone() {
            let mut monscanmove = match resumed.take() {
                Some(can_move) => can_move,
                None => {
                    self.encumber_msg(events);
                    self.attack.mon_moving = true; // allmain.c:210
                    self.movemon(events)
                }
            };
            self.prorate_movement(&mut speed);
            self.attack.mon_moving = true;
            while monscanmove
                && !self.hero_gone()
                && !self.scheduler.hero_can_act()
                && !self.turn_stops(all_moved(true))
            {
                monscanmove = self.movemon(events);
                self.prorate_movement(&mut speed);
            }
            self.attack.mon_moving = false; // allmain.c:216
            if self.loop_stops(all_moved(monscanmove), moved, owed) {
                return;
            }
            if self.hero_gone() || self.scheduler.hero_can_act() {
                break;
            }
            // both hero and monsters are out of steam this round
            self.new_turn(moved, std::mem::take(&mut owed), events);
            self.prorate_movement(&mut speed);
            if self.loop_stops(TurnStage::Done, moved, owed) {
                return;
            }
            if self.scheduler.hero_can_act() {
                break;
            }
        }
        if !self.hero_gone() {
            self.after_hero_turns(moved, events);
        }
    }

    /// The rest of the turn that the question of a vault's guard cut short,
    /// then the loop goes on.
    // C: allmain.c moveloop_core
    pub(crate) fn turn_after_invault(&mut self, moved: bool, events: &mut Vec<GameEvent>) {
        let speed = self.scheduler.hero_speed;
        self.hero_turn_after_invault(events);
        self.end_new_turn(events);
        self.finish_turn(moved, speed, events);
    }

    /// The loop goes on after a turn that a question had cut short; `speed`
    /// is what it was when the answer had been taken.
    // C: allmain.c moveloop_core
    pub(crate) fn finish_turn(&mut self, moved: bool, mut speed: u32, events: &mut Vec<GameEvent>) {
        self.prorate_movement(&mut speed);
        if self.loop_stops(TurnStage::Done, moved, 0) || self.hero_gone() {
            return;
        }
        if self.scheduler.hero_can_act() {
            self.after_hero_turns(moved, events);
        } else {
            self.turn_loop(None, moved, 0, events);
        }
    }

    pub(crate) fn hero_gone(&self) -> bool {
        self.ending.game.is_some()
            || self
                .arena
                .actors
                .get(self.player_id)
                .is_none_or(|hero| hero.is_dead || hero.hp == 0)
    }

    /// Both sides are out of movement: allot it again and run the turn
    /// (C allmain.c moveloop_core, "once-per-turn things").
    fn new_turn(&mut self, moved: bool, owed: u32, events: &mut Vec<GameEvent>) {
        // C mvl_wtcap: the burden after the monsters moved, for the turn.
        let wtcap = self.hero_encumbrance();
        self.allot_movement(wtcap, moved, owed, events);
        self.scheduler.turn += 1;
        self.marks.hero_seq = (self.scheduler.turn as i64) << 3; // allmain.c:260
        self.age_corpses();
        events.push(GameEvent::TurnAdvanced {
            turn: self.scheduler.turn,
        });

        let slips = match self.glib() {
            true => self.glibr(events),
            false => Slips::default(),
        };
        self.turn_from_slips(slips, wtcap, moved, events);
    }

    /// The rest of a new turn from what slides out of slippery fingers.
    // C: allmain.c moveloop_core
    pub(crate) fn turn_from_slips(
        &mut self,
        slips: Slips,
        wtcap: EncumbranceTier,
        moved: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.slide_off(slips, wtcap, events) {
            self.nh_timeout_props(wtcap, moved, events);
            self.turn_after_timeouts(wtcap, moved, events);
        }
    }

    /// The rest of a new turn after `nh_timeout`'s properties.
    // C: allmain.c moveloop_core
    pub(crate) fn turn_after_timeouts(
        &mut self,
        wtcap: EncumbranceTier,
        moved: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.turn_waits() || self.hero_gone() {
            return;
        }
        // C nh_timeout drains object timers after afflictions
        // (timeout.c:947-948), but for a hero at prayer; then her steps up
        // to the wipe.
        if !self.gods.uinvulnerable {
            events.extend(self.run_object_timers());
        }
        self.run_regions(events); // allmain.c:274
        if self.hero_gone() {
            return;
        }
        self.hero_turn(wtcap, moved, events);
        self.end_new_turn(events);
    }

    /// The last of the once-per-turn things, unless the turn has stopped in a
    /// question.
    // C: allmain.c moveloop_core
    pub(crate) fn end_new_turn(&mut self, events: &mut Vec<GameEvent>) {
        if self.turn_waits() || self.hero_gone() {
            return;
        }
        // C allmain.c:379-387: negative multi advances last, once per turn.
        let helpless = self.hero_helpless();
        self.advance_multi(events);
        let free = helpless && !self.hero_helpless();
        if !self.turn_stops(TurnStage::Unmul { free }) {
            self.end_after_unmul(free, events);
        }
    }

    // C: part of allmain.c moveloop_core
    pub(crate) fn end_after_unmul(&mut self, free: bool, events: &mut Vec<GameEvent>) {
        if free {
            self.goto_if_scheduled(events); // C allmain.c:385, unmul
        }
        self.tick_dressing(events);
    }

    /// C's set-up of a new turn: `mcalcdistress`, then movement for every
    /// monster (`mcalcmove` with its `rn2(12)`), perhaps a new monster, which
    /// has no movement yet, the hero's movement and her track.
    // C: allmain.c moveloop_core
    fn allot_movement(
        &mut self,
        wtcap: nethacked_core::inventory::EncumbranceTier,
        moved: bool,
        owed: u32,
        events: &mut Vec<GameEvent>,
    ) {
        self.mcalcdistress(events); // adjust monsters' trap, blind, etc
                                    // reallocate movement rations to monsters; no need to skip
                                    // the dead: one that died in mcalcdistress draws its rn2(12)
        for id in self.fmon() {
            let gain = self.mcalcmove(id, true);
            let actor = &mut self.arena.actors[id];
            actor.movement += gain as i32;
        }
        self.maybe_generate_rnd_mon(events);
        let gain = self.u_calc_moveamt(wtcap, moved);
        self.scheduler.hero_energy = (self.scheduler.hero_energy + gain).saturating_sub(owed);
        self.settrack(); // C allmain.c:242, after u_calc_moveamt
    }

    /// C `u_calc_moveamt(wtcap)`: the hero's movement of a turn; `moved` is
    /// C `u.umoved`.
    // C: allmain.c u_calc_moveamt
    fn u_calc_moveamt(&mut self, wtcap: EncumbranceTier, moved: bool) -> u32 {
        // her speed doesn't augment her steed's
        let (speed, fast, very_fast) = match self.usteed().filter(|_| moved) {
            Some(steed) => (self.mcalcmove(steed, true), false, false),
            None => (self.scheduler.hero_speed, self.fast(), self.very_fast()),
        };
        hero_movement_gain(speed, fast, very_fast, wtcap, |bound| self.rn2(bound))
    }

    /// Corpses age on this level and on the stored ones.
    fn age_corpses(&mut self) {
        self.arena.advance_corpse_ages();
        // Cached records retain original handles for ancestry lookup.
        for (_, stored) in &mut self.stored_levels {
            let advancing: Vec<_> = stored
                .items
                .iter()
                .enumerate()
                .filter_map(|(index, (_, item))| {
                    (item.is_corpse()
                        && !nethacked_arena::frozen_in_ice_box(item, |parent| {
                            stored
                                .items
                                .iter()
                                .find(|(id, _)| *id == parent)
                                .map(|(_, item)| item)
                        }))
                    .then_some(index)
                })
                .collect();
            for index in advancing {
                stored.items[index].1.corpse_age =
                    stored.items[index].1.corpse_age.saturating_add(1);
            }
        }
    }

    /// C `gethungry` each turn: a point of nutrition unless Slow_digestion
    /// (asleep or fainted, only on `!rn2(10)`), then by `rn2(20)`: odd, one
    /// for Regeneration not from a form or an artifact and one when
    /// Stressed or worse; even, one for Hunger and one for Conflict not
    /// from an artifact, then the accessory's own point
    /// ([`Self::accessory_hunger`]). Then `newuhs`. A form that does not eat
    /// has no food of its own to burn.
    // C: eat.c gethungry
    pub(crate) fn gethungry(&mut self, events: &mut Vec<GameEvent>) {
        if self.gods.uinvulnerable || self.moveloop.debug_hunger {
            return;
        }
        let mut uhunger = self.player_nutrition;
        // C: asleep or fainted, a point only one turn in ten.
        let burns = !self.unaware() || self.rn2(10) == 0;
        let eats = |d| carnivorous(d) || herbivorous(d) || metallivorous(d);
        if burns && self.youmonst_data().is_none_or(eats) && !self.slow_digestion() {
            uhunger -= 1;
        }
        let accessorytime = self.rn2(20);
        if accessorytime % 2 == 1 {
            let regen = self.uprop(Prop::Regeneration);
            let not_art = !(WornMask::W_ARTI.0 | WornMask::W_WEP.0);
            if regen.intrinsic & !FROMFORM != 0 || regen.extrinsic & not_art != 0 {
                uhunger -= 1;
            }
            if self.hero_encumbrance() > EncumbranceTier::Burdened {
                uhunger -= 1;
            }
        } else {
            if self.hunger() {
                uhunger -= 1;
            }
            let conflict = self.uprop(Prop::Conflict);
            if conflict.intrinsic != 0 || conflict.extrinsic & !WornMask::W_ARTI.0 != 0 {
                uhunger -= 1;
            }
            uhunger -= i32::from(self.accessory_hunger(accessorytime));
        }
        self.player_nutrition = uhunger;
        self.newuhs(true, events);
    }
}

/// C `heal = (u.ulevel + ACURR(A_CON)) > rn2(100)`; the natural path
/// always draws once when eligible, even when the sum guarantees healing.
pub(crate) fn natural_hp_heal(level: u32, con: i32, mut rn2: impl FnMut(u32) -> u32) -> u32 {
    crate::passive_regeneration::heal(level, con, rn2(100))
}

#[cfg(test)]
mod natural_hp_tests {
    use super::natural_hp_heal;

    #[test]
    fn released_c_prescribed_draw_boundaries() {
        // Literal source-derived expectations, including equality (strict >),
        // minimum/maximum draw, and level/CON thresholds independently.
        for (level, con, draw, heal) in [
            (1, 3, 0, 1),
            (1, 3, 3, 1),
            (1, 3, 4, 0),
            (1, 3, 99, 0),
            (9, 12, 20, 1),
            (9, 12, 21, 0),
            (10, 12, 21, 1),
            (10, 12, 22, 0),
            (10, 13, 22, 1),
            (10, 13, 23, 0),
            (30, 25, 54, 1),
            (30, 25, 55, 0),
            (75, 25, 99, 1),
        ] {
            let mut draws = Vec::new();
            assert_eq!(
                natural_hp_heal(level, con, |bound| {
                    draws.push(bound);
                    draw
                }),
                heal
            );
            assert_eq!(draws, [100]);
        }
    }
}
