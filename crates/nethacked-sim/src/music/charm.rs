//! What the hero's music does to the monsters near her (music.c).

use nethacked_arena::ActorId;
use nethacked_data::ItemClass;
use nethacked_i18n::Messages;

use crate::afflict::NOTELL;
use crate::events::GameEvent;
use crate::mtravel::STRAT_WAITMASK;
use crate::props::effects::dist2;
use crate::ray::c_oclass;
use crate::world::{say, SimulationWorld};

/// C `S_SNAKE` and `S_NYMPH`.
const S_SNAKE: char = 'S';
const S_NYMPH: char = 'n';

impl SimulationWorld {
    /// The living monsters of the level in C's order, each with its `mdistu`
    /// taken when its turn comes, for `f`.
    fn each_by_distance(&mut self, mut f: impl FnMut(&mut Self, ActorId, i64)) {
        for mon in self.fmon() {
            if !self.deadmonster(mon) {
                let distm = dist2(self.hero_coord(), self.arena.actors[mon].coord);
                f(self, mon, distm);
            }
        }
    }

    /// C `awaken_monsters(distance)`: wakes every monster in range, and
    /// scares some.
    // C: music.c awaken_monsters
    pub(super) fn awaken_monsters(&mut self, distance: i64, events: &mut Vec<GameEvent>) {
        self.each_by_distance(|w, mon, distm| {
            if distm < distance {
                w.awaken_scare(mon, distm < distance / 3, events);
            }
        });
    }

    /// C `put_monsters_to_sleep(distance)`.
    // C: music.c put_monsters_to_sleep
    pub(super) fn put_monsters_to_sleep(&mut self, distance: i64, events: &mut Vec<GameEvent>) {
        self.each_by_distance(|w, mon, distm| {
            if distm >= distance {
                return;
            }
            let amt = w.d(10, 10) as i32;
            if w.sleep_monst(mon, amt, c_oclass(ItemClass::Tool), events) {
                w.arena.actors[mon].mon.msleeping = true;
                w.slept_monst(mon, events);
            }
        });
    }

    /// Whether `mon` is of the class `glyph`, can move and is in range.
    fn hears_the_charm(&self, mon: ActorId, glyph: char, near: bool) -> bool {
        near && self.arena.actors[mon].mon.mcanmove
            && self.mdat(mon).is_some_and(|d| d.glyph == glyph)
    }

    /// The charmed one is at peace and waits for nothing; whether it was.
    fn pacified_by_music(&mut self, mon: ActorId) -> bool {
        let rec = &mut self.arena.actors[mon];
        let was_peaceful = std::mem::replace(&mut rec.is_peaceful, true);
        rec.mon.mavenge = false;
        rec.mon.mstrategy &= !STRAT_WAITMASK;
        was_peaceful
    }

    /// C `charm_snakes(distance)`: the snakes in range calm down.
    // C: music.c charm_snakes
    pub(super) fn charm_snakes(&mut self, distance: i64, events: &mut Vec<GameEvent>) {
        self.each_by_distance(|w, mon, distm| {
            if !w.hears_the_charm(mon, S_SNAKE, distm < distance) {
                return;
            }
            let was_peaceful = w.pacified_by_music(mon);
            let could_see = w.canseemon(&w.arena.actors[mon]);
            w.arena.actors[mon].mon.mundetected = false;
            w.shows_up(mon);
            if w.canseemon(&w.arena.actors[mon]) {
                let view = w.monster_view(mon);
                let line = Messages::snake_sways(&view, !could_see, !was_peaceful, w.locale);
                say(events, &line);
            }
        });
    }

    /// C `calm_nymphs(distance)`: the nymphs in range calm down.
    // C: music.c calm_nymphs
    pub(super) fn calm_nymphs(&mut self, distance: i64, events: &mut Vec<GameEvent>) {
        self.each_by_distance(|w, mon, distm| {
            if !w.hears_the_charm(mon, S_NYMPH, distm < distance) {
                return;
            }
            w.arena.actors[mon].mon.msleeping = false;
            w.pacified_by_music(mon);
            if w.canseemon(&w.arena.actors[mon]) {
                let view = w.monster_view(mon);
                say(events, &Messages::nymph_listens(&view, w.locale));
            }
        });
    }

    /// C `charm_monsters(distance)`: a magic harp tames what does not resist;
    /// of an engulfed hero's, only the engulfer hears it.
    // C: music.c charm_monsters
    pub(super) fn charm_monsters(&mut self, distance: i64, events: &mut Vec<GameEvent>) {
        let distance = if self.plight.uswallow { 0 } else { distance };
        self.each_by_distance(|w, mon, distm| {
            if distm > distance {
                return;
            }
            // a shopkeeper can't be tamed but tamedog() pacifies an angry one
            if !w.resist(mon, c_oclass(ItemClass::Tool), 0, NOTELL, events)
                || w.arena.actors[mon].mon.isshk
            {
                w.tamedog(mon, None, true, events);
            }
        });
    }
}
