//! Turn scheduling ticks (C allmain.c moveloop_core, the monsters' side)
//! and hunger (C eat.c gethungry); the hero's steps are in `moveloop.rs`.

use nethacked_core::energy::{hero_movement_gain, monster_movement_gain, NORMAL_SPEED};
use nethacked_core::inventory::EncumbranceTier;

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use rand::Rng;

impl SimulationWorld {
    pub(crate) fn process_turn_ticks(&mut self, spent_time: bool, moved: bool) -> Vec<GameEvent> {
        let mut events = Vec::new();

        if !spent_time {
            return events;
        }
        // C reports a burden change at the top of each pass of its loop.
        let mut new_pass = true;
        loop {
            if self.hero_gone() {
                break;
            }
            if std::mem::take(&mut new_pass) {
                self.encumber_msg(&mut events);
            }
            // C always takes one snapshot pass after a time-spent hero action.
            events.extend(self.step_monsters());
            if self.hero_gone() || self.scheduler.hero_can_act() {
                break;
            }
            if self.a_monster_can_move() {
                continue;
            }
            self.new_turn(moved, &mut events);
            new_pass = true;

            // Replenishment returns directly to a ready hero (no extra pass).
            if self.scheduler.hero_can_act() {
                break;
            }
        }
        if !self.hero_gone() {
            self.after_hero_turns(&mut events);
        }
        events
    }

    fn hero_gone(&self) -> bool {
        self.ending.game.is_some()
            || self
                .arena
                .actors
                .get(self.player_id)
                .is_none_or(|hero| hero.is_dead || hero.hp == 0)
    }

    fn a_monster_can_move(&self) -> bool {
        self.arena.actors.iter().any(|(_, actor)| {
            !actor.is_player && !actor.is_dead && actor.hp > 0 && actor.movement >= NORMAL_SPEED
        })
    }

    /// Both sides are out of movement: allot it again and run the turn
    /// (C allmain.c moveloop_core, "once-per-turn things").
    fn new_turn(&mut self, moved: bool, events: &mut Vec<GameEvent>) {
        // C mvl_wtcap: the burden after the monsters moved, for the turn.
        let wtcap = self.hero_encumbrance();
        self.allot_movement(wtcap);
        self.scheduler.turn += 1;
        self.age_corpses();
        events.push(GameEvent::TurnAdvanced {
            turn: self.scheduler.turn,
        });

        let affliction_result = self.tick_timeouts(events);

        if let Some(message) =
            crate::passive_afflictions::fatal_message(&affliction_result, self.locale)
        {
            events.push(message);
            events.extend(self.end_by_affliction(&affliction_result));
        }
        if self.hero_gone() {
            return;
        }
        self.nh_timeout_props(moved, events);
        if self.hero_gone() {
            return;
        }
        // C nh_timeout drains object timers after afflictions
        // (timeout.c:947-948); then the hero's steps up to the wipe.
        events.extend(self.run_object_timers());
        self.hero_turn(wtcap, moved, events);
        if self.hero_gone() {
            return;
        }
        // C allmain.c:379-387: negative multi advances last, once per turn.
        self.advance_multi(events);
        self.tick_dressing(events);
    }

    /// Once-round distress, movement for the monsters, the random monster,
    /// then the hero's movement (C mcalcdistress, mcalcmove,
    /// maybe_generate_rnd_mon, u_calc_moveamt).
    fn allot_movement(&mut self, wtcap: nethacked_core::inventory::EncumbranceTier) {
        // Once-round distress precedes allocation, never once per action.
        for (_, actor) in self.arena.actors.iter_mut() {
            if !actor.is_player && !actor.is_dead && actor.hp > 0 {
                actor.mspec_used = actor.mspec_used.saturating_sub(1);
            }
        }
        for (_, actor) in self.arena.actors.iter_mut() {
            if !actor.is_player && !actor.is_dead && actor.hp > 0 {
                let gain =
                    monster_movement_gain(actor.speed, |bound| self.rng.random_range(0..bound));
                actor.movement = actor.movement.saturating_add(gain);
            }
        }
        self.maybe_generate_rnd_mon();
        let (fast, very_fast) = (self.fast(), self.very_fast());
        // C: allmain.c u_calc_moveamt
        let gain = hero_movement_gain(self.scheduler.hero_speed, fast, very_fast, wtcap, |bound| {
            self.rn2(bound)
        });
        self.scheduler.hero_energy = self.scheduler.hero_energy.saturating_add(gain);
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

    /// C `gethungry` each turn: a point of nutrition (asleep or fainted,
    /// only on `!rn2(10)`), then by `rn2(20)`: odd, one more when Stressed
    /// or worse; 8, one for a worn amulet (not the plastic imitation); 16,
    /// one for carrying the Amulet. Then `newuhs`. Rings, Regeneration,
    /// Hunger, Conflict, Slow digestion and forms that do not eat are not
    /// modelled.
    // C: eat.c gethungry
    pub(crate) fn gethungry(&mut self, events: &mut Vec<GameEvent>) {
        if self.moveloop.debug_hunger {
            return;
        }
        let old = self.player_nutrition;
        // C: asleep or fainted, a point only one turn in ten.
        let mut uhunger = old - i32::from(!self.unaware() || self.rn2(10) == 0);
        let accessorytime = self.rn2(20);
        let extra = match accessorytime {
            t if t % 2 == 1 => self.hero_encumbrance() > EncumbranceTier::Burdened,
            8 => self.equipment.worn_amulet().is_some_and(|id| {
                let fake = "cheap plastic imitation of the Amulet of Yendor";
                self.arena.items.get(id).is_some_and(|it| it.name != fake)
            }),
            16 => self.hero_has_amulet(),
            _ => false,
        };
        uhunger -= i32::from(extra);
        self.player_nutrition = uhunger;
        self.newuhs(old, true, events);
    }

    /// The legacy owner runtime's hunger step: one point, no draw.
    #[cfg(all(test, feature = "owner-runtime"))]
    pub(crate) fn tick_passive_metabolism(&mut self, events: &mut Vec<GameEvent>) {
        let n = self.player_nutrition;
        self.player_nutrition = n.saturating_sub(1);
        self.newuhs(n, true, events);
    }

    /// The legacy owner runtime's HP step.
    #[cfg(all(test, feature = "owner-runtime"))]
    pub(crate) fn regenerate_natural_hero_hp(&mut self, moved: bool) {
        let wtcap = self.hero_encumbrance();
        self.regen_hp(wtcap, moved, &mut Vec::new());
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
