//! The time a monster spent away from the hero (V1; C dog.c
//! `mon_catchup_elapsed_time`, and its call in restore.c `getlev`).

use std::collections::HashSet;

use nethacked_arena::ActorId;
use nethacked_data::mondata::{carnivorous, herbivorous, hides_under, regenerates};
use nethacked_types::LARGEST_INT;

use crate::world::SimulationWorld;

/// C's countdown that ends one turn short, for `movemon` to take the last.
fn shorten(left: &mut u8, imv: i32) {
    if *left != 0 {
        *left = if imv >= i32::from(*left) {
            1
        } else {
            *left - imv as u8
        };
    }
}

impl SimulationWorld {
    /// C restore.c `getlev` (restore.c:1196-1221): each monster of a level
    /// the hero comes back to, in the order of `fmon`: a hider stays under
    /// its object, it catches up with the turns it was left alone, and a
    /// hider may hide when they were more than `rnd(10)`. Each remembers the
    /// turn the level was stored (`update_mlstmv`), C's `omoves`. The hero
    /// sees nothing of the level yet (do.c `vision_recalc(2)`).
    // not modelled: the bones of another game (`ghostly`), with `deltrap` of
    // their dangling portals and the stairs `mazexy` places below Medusa (M8)
    // C: restore.c getlev
    pub(crate) fn catch_up_restored(&mut self, restored: impl Iterator<Item = ActorId>) {
        let restored: HashSet<ActorId> = restored.collect();
        let now = self.scheduler.turn as i64;
        let mut events = Vec::new();
        for mon in self.fmon().into_iter().filter(|m| restored.contains(m)) {
            self.set_residency(mon, false);
            self.pet_times_stood_still(mon, now);
            let m = &self.arena.actors[mon];
            if m.mon.mundetected && self.mdat(mon).is_some_and(hides_under) {
                self.hideunder_seen(mon, false, &mut events);
            }
            let elapsed = now - self.arena.actors[mon].mon.mlstmv;
            if elapsed > 0 {
                // its hunger counts on now; account for the time away
                if let Some(edog) = self.arena.actors[mon].mon.edog.as_mut() {
                    edog.hungrytime -= elapsed;
                }
                self.mon_catchup_elapsed_time(mon, elapsed);
            }
            // update shape-changers in case protection against them is
            // different now than when the level was saved
            self.restore_cham(mon, &mut events);
            if elapsed > 0 && elapsed > i64::from(self.rnd(10)) {
                self.hide_monst(mon, &mut events);
            }
        }
    }

    /// A level is stored with its pets' times relative to the move it was left on: they stand
    /// still while the hero is away.
    // C: restore.c restmon, relative_time_to_moves; save.c savemon, moves_to_relative_time
    fn pet_times_stood_still(&mut self, mon: ActorId, now: i64) {
        let m = &mut self.arena.actors[mon].mon;
        let away = (now - m.mlstmv).max(0);
        if let Some(dog) = &mut m.edog {
            dog.droptime += away;
            dog.hungrytime += away;
            dog.apport = dog.apport.max(1); // to prevent rn2(0)
        }
    }

    /// C `mon_catchup_elapsed_time(mtmp, nmv)` (dog.c:627): `mon` was away
    /// for `nmv` turns. Blindness, paralysis and flight end one turn short; a
    /// trap, confusion and stun each end by `rn2(nmv + 1)`; a meal ends; a
    /// pet is one less tame for each 150 turns, and then wild or hostile by
    /// `rn2`; a starved pet is hostile; it heals, one point in 20 turns
    /// unless it regenerates.
    // not modelled: a leash (M7)
    // C: dog.c mon_catchup_elapsed_time
    pub fn mon_catchup_elapsed_time(&mut self, mon: ActorId, nmv: i64) {
        let imv = nmv.min(i64::from(LARGEST_INT) - 1) as i32;
        let m = &mut self.arena.actors[mon].mon;
        shorten(&mut m.mblinded, imv);
        shorten(&mut m.mfrozen, imv);
        shorten(&mut m.mfleetim, imv);
        if self.arena.actors[mon].mon.mtrapped && self.rn2((imv + 1) as u32) > 40 / 2 {
            self.arena.actors[mon].mon.mtrapped = false;
        }
        if self.arena.actors[mon].mon.mconf && self.rn2((imv + 1) as u32) > 50 / 2 {
            self.arena.actors[mon].mon.mconf = false;
        }
        if self.arena.actors[mon].mon.mstun && self.rn2((imv + 1) as u32) > 10 / 2 {
            self.arena.actors[mon].mon.mstun = false;
        }
        let meating = self.arena.actors[mon].mon.meating;
        if meating != 0 {
            if imv > meating {
                self.finish_meating(mon);
            } else {
                self.arena.actors[mon].mon.meating -= imv;
            }
        }
        let m = &mut self.arena.actors[mon];
        m.mspec_used = (i32::from(m.mspec_used) - imv).max(0) as u8;
        self.catch_up_tameness(mon, imv);
        let regen = self.mdat(mon).is_some_and(regenerates);
        self.healmon(mon, if regen { imv } else { imv / 20 }, 0);
        self.set_mon_lastmove(mon);
    }

    /// The tameness of `mon_catchup_elapsed_time`.
    // C: dog.c mon_catchup_elapsed_time
    fn catch_up_tameness(&mut self, mon: ActorId, imv: i32) {
        let tame = self.arena.actors[mon].tameness;
        if tame > 0 {
            let wilder = ((imv + 75) / 150) as u32;
            if tame > wilder {
                self.arena.actors[mon].tameness -= wilder;
            } else if tame > self.rn2(wilder) {
                self.untame(mon, false);
            } else {
                self.untame(mon, true);
            }
        }
        let m = &self.arena.actors[mon];
        let eats = self
            .mdat(mon)
            .is_some_and(|d| carnivorous(d) || herbivorous(d));
        if m.tameness > 0 && !m.mon.isminion && eats {
            let moves = self.scheduler.turn as i64;
            let hungry = m.mon.edog.as_ref().map_or(moves, |e| e.hungrytime);
            if (moves > hungry + 500 && m.hp < 3) || moves > hungry + 750 {
                self.untame(mon, true);
            }
        }
    }

    /// C `mtmp->mtame = 0`, and `mpeaceful = 0` too when it is `hostile`.
    fn untame(&mut self, mon: ActorId, hostile: bool) {
        let m = &mut self.arena.actors[mon];
        (m.tameness, m.is_tame) = (0, false);
        if hostile {
            m.is_peaceful = false;
        }
    }
}
