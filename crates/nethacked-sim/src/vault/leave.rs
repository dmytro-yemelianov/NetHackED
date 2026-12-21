//! What the guard does on his way (C vault.c): he moves a monster off his
//! path, picks up the gold in his corridor, lets the hero know he is angry,
//! and leaves the map once his work is done.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::monnam::{noit_mon_nam, some_monnam_cap, x_monnam, Article};
use nethacked_i18n::{GuardSays, Messages};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mtravel::RLOC_MSG;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `gd_mv_monaway(grd, nx, ny)`: a monster on the guard's next square
    /// is sent away.
    // not modelled: RLOC_ERR, an impossible() when it finds no place (the
    // interface, M8)
    // C: vault.c gd_mv_monaway
    pub(super) fn gd_mv_monaway(&mut self, grd: ActorId, n: Coord, events: &mut Vec<GameEvent>) {
        let Some(mtmp) = self.m_at(n).filter(|&m| m != grd) else {
            return;
        };
        self.gd_say_unless_deaf(GuardSays::OutOfMyWay, events);
        if !self.rloc(mtmp, RLOC_MSG, events) || self.m_at(n).is_some() {
            self.m_into_limbo(mtmp, events);
        }
        self.recalc_block_point(n);
    }

    /// C `gd_pick_corridor_gold(grd, goldx, goldy)`: the guard picks up the
    /// gold in his corridor, stepping to it (and back) if the hero sees it.
    // not modelled: newsym of the squares (display, M8)
    // C: vault.c gd_pick_corridor_gold
    pub(super) fn gd_pick_corridor_gold(
        &mut self,
        grd: ActorId,
        gold_at: Coord,
        ev: &mut Vec<GameEvent>,
    ) {
        let guard_at = self.arena.actors[grd].coord;
        let under_u = self.hero_coord() == gold_at;
        let see_it = self.cansee(gold_at);
        if under_u {
            // Grab the gold from between the hero's feet.
            let Some(gold) = self.g_at(gold_at) else {
                // not modelled: impossible("vault guard: no gold at hero's
                // feet?") (the interface, M8)
                return;
            };
            // If guard is two or more steps away; bring him closer first.
            if dist2(guard_at, gold_at) > 2 && see_it {
                self.gd_step_near(grd, gold_at);
            }
            self.arena.set_location(gold, ItemLocation::Limbo);
            let _ = self.add_to_minv(grd, gold, ev);
        } else if gold_at == guard_at {
            // guard is already at gold's location
            self.mpickgold(grd, ev);
        } else {
            // gold is at some third spot, neither guard's nor hero's
            self.gd_mv_monaway(grd, gold_at, ev); // make room for guard
            if see_it {
                // skip if player won't see the message
                self.place_monster(grd, gold_at);
            }
            self.mpickgold(grd, ev);
        }
        if see_it {
            let rec = &self.arena.actors[grd];
            let calms = rec.is_peaceful && self.egd(grd).is_some_and(|e| e.warncnt > 5);
            let who = some_monnam_cap(&self.monster_view(grd), self.locale);
            say(
                ev,
                &Messages::guard_picks_gold(&who, calms, under_u, self.locale),
            );
        }
        // if guard was moved to get the gold, move him back
        if self.arena.actors[grd].coord != guard_at {
            self.place_monster(grd, guard_at);
        }
    }

    /// `gd_pick_corridor_gold`: the guard steps to the free square nearest
    /// the hero, and of those the nearest him, if it is nearer her.
    // C: vault.c gd_pick_corridor_gold
    fn gd_step_near(&mut self, grd: ActorId, hero: Coord) {
        let guard_at = self.arena.actors[grd].coord;
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[grd]) else {
            return;
        };
        let gdelta = dist2(guard_at, hero);
        let (mut bestdelta, mut bestcc) = (gdelta, guard_at);
        // pick an available spot nearest the hero and also try to find the
        // one meeting that criterium which is nearest the guard's current
        // location
        for _ in 0..10 {
            let Some(newcc) = self.enexto(hero, mdat) else {
                continue;
            };
            let newdelta = dist2(newcc, hero);
            let nearer = dist2(newcc, guard_at) < dist2(bestcc, guard_at);
            if newdelta < bestdelta || (newdelta == bestdelta && nearer) {
                (bestdelta, bestcc) = (newdelta, newcc);
            }
        }
        if bestdelta < gdelta {
            self.place_monster(grd, bestcc);
        }
    }

    /// C `gd_move_cleanup(grd, semi_dead, disappear_msg_seen)`: the guard,
    /// his work done, leaves the map for <0,0>, mends the vault and takes
    /// his corridor away as far as he can. 1: he moved, -2: he died.
    // not modelled: debugpline2 (the interface, M8)
    // C: vault.c gd_move_cleanup
    pub(super) fn gd_move_cleanup(
        &mut self,
        grd: ActorId,
        semi_dead: bool,
        disappear_msg_seen: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        // The following is a kludge. We need to keep the guard around in
        // order to be able to make the fake corridor disappear as the player
        // moves out of it, but we also need the guard out of the way. We
        // send the guard to never-never land. At the end of the process, the
        // guard is killed in restfakecorr().
        let at = self.arena.actors[grd].coord;
        let see_guard = self.canspotmon(&self.arena.actors[grd]);
        self.parkguard(grd); // move to <0,0>
        self.wallify_vault(grd, events);
        self.restfakecorr(grd, events);
        let hero = self.hero_coord();
        if !semi_dead && (self.in_fcorridor(grd, hero) || self.cansee(at)) {
            if !disappear_msg_seen && see_guard {
                let who = noit_mon_nam(&self.monster_view(grd), self.locale);
                say(
                    events,
                    &Messages::guard_suddenly_disappears(&who, self.locale),
                );
            }
            return 1;
        }
        -2
    }

    /// C `gd_letknow(grd)`: the hero hears the guard's whistle or shouting,
    /// or sees the angry guard come.
    // C: vault.c gd_letknow
    pub(super) fn gd_letknow(&mut self, grd: ActorId, events: &mut Vec<GameEvent>) {
        let rec = &self.arena.actors[grd];
        let at = rec.coord;
        if !self.cansee(at) || !self.mon_visible(rec) {
            if let Some(you) = self.you_hear() {
                let whistle = self.m_carrying(grd, K::TIN_WHISTLE).is_some();
                say(events, &Messages::guard_heard(you, whistle, self.locale));
            }
            return;
        }
        // "an angry guard"
        let view = self.monster_view(grd);
        let who = x_monnam(&view, Article::A, Some("angry"), 0, false, self.locale);
        let far = self.gd_um_dist(at, 2);
        say(events, &Messages::guard_comes(&who, far, self.locale));
    }
}
