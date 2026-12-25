//! Ice that melts, and what lies on it (C zap.c `melt_ice`,
//! `start_melt_ice_timeout`, `melt_ice_away`; mkobj.c `obj_ice_effects`,
//! `obj_timer_checks`; trap.c `trap_ice_effects`; hack.c
//! `slippery_ice_fumbling`), card W1.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::mondata::{is_clinger, is_floater, is_whirly};
use nethacked_data::props::intrinsic::{FROMOUTSIDE, TIMEOUT};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::{FloorLine, Messages};
use nethacked_types::{Coord, DbUnder, Tile, TrapType};

use crate::events::GameEvent;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::trap::undestroyable_trap;
use crate::world::{say, SimulationWorld};

/// C `MIN_ICE_TIME` (zap.c:5080).
const MIN_ICE_TIME: i64 = 50;
/// C `MAX_ICE_TIME` (zap.c:5081).
const MAX_ICE_TIME: i64 = 2000;
/// C `ROT_ICE_ADJUSTMENT` (mkobj.c:2391): rotting on ice takes 2 times as long.
const ROT_ICE_ADJUSTMENT: u64 = 2;

impl SimulationWorld {
    /// C `melt_ice(x, y, msg)`: the ice at `at` is water again.
    // C: zap.c melt_ice
    pub(crate) fn melt_ice(&mut self, at: Coord, msg: Option<&str>, events: &mut Vec<GameEvent>) {
        let msg = msg.unwrap_or_else(|| FloorLine::IceCracklesMelts.text(self.locale));
        match *self.level.get_tile(at) {
            Tile::Drawbridge {
                under: DbUnder::Ice,
                ..
            } => self.set_db_under(at, DbUnder::Moat),
            Tile::Ice { was_moat: true } => self.level.set_tile(at, Tile::Moat),
            Tile::Ice { was_moat: false } => self.level.set_tile(at, Tile::Pool),
            _ => {}
        }
        self.spot_stop_timers(at, ObjectTimerKind::MeltIceAway); // no more ice to melt away
        self.trap_ice_effects(at, true, events);
        self.obj_ice_effects(at, false);
        self.unearth_objs(at, events);
        if self.plight.uinwater {
            self.vision_recalc();
        }
        let here = at == self.hero_coord();
        if self.cansee(at) || here {
            self.norep(events, msg);
        }
        self.boulders_settle(at, events);
        if here {
            self.spoteffects_here(true, events); // possibly drown, notice objects
        } else if self.is_pool(at) {
            if let Some(mtmp) = self.m_at(at) {
                self.minliquid(mtmp, self.attack.mon_moving, events);
            }
        }
    }

    /// `melt_ice`: the boulders on the ice go into the water, until one of
    /// them fills it.
    // C: zap.c melt_ice
    fn boulders_settle(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Some(first) = self.floor_boulder_at(at) else {
            return;
        };
        if self.cansee(at) {
            let boulder = self.xname_observe(first);
            say(
                events,
                &Messages::boulder_settles_as_ice_melts(&boulder, self.locale),
            );
        }
        while let Some(otmp) = self.floor_boulder_at(at).filter(|_| self.is_pool(at)) {
            self.obj_extract_self(otmp);
            self.boulder_hits_pool(otmp, at, false, events);
        }
    }

    /// C `start_melt_ice_timeout(x, y, min_time)`: usually starts a timer
    /// that melts the ice at `at`; sometimes the ice stays. `min_time` is what
    /// the square's old timer had left.
    // C: zap.c start_melt_ice_timeout
    pub(crate) fn start_melt_ice_timeout(&mut self, at: Coord, min_time: i64) {
        let mut when = min_time.max(MIN_ICE_TIME - 1) + 1;
        // random timeout; surrounding ice locations ought to be a factor...
        while when <= MAX_ICE_TIME {
            if self.rn2((MAX_ICE_TIME - when + MIN_ICE_TIME) as u32) == 0 {
                break;
            }
            when += 1;
        }
        if when <= MAX_ICE_TIME {
            let spot = ObjectTimerTarget::Spot(at);
            let kind = ObjectTimerKind::MeltIceAway;
            // C start_timer refuses a second timer of the square; the
            // callers have stopped the old one
            let _ = self.start_object_timer(spot, kind, when as u64);
        }
    }

    /// C `melt_ice_away(arg, timeout)`: the timer of the ice at `at` is due.
    // C: zap.c melt_ice_away
    pub(crate) fn melt_ice_away(&mut self, at: Coord, _timeout: i64, events: &mut Vec<GameEvent>) {
        // melt_ice -> minliquid -> mondead|xkilled shouldn't credit or blame
        // the hero: she isn't causing this ice to melt
        let save_mon_moving = std::mem::replace(&mut self.attack.mon_moving, true);
        let msg = FloorLine::IceMeltsAway.text(self.locale);
        self.melt_ice(at, Some(msg), events);
        self.attack.mon_moving = save_mon_moving;
    }

    /// C `trap_ice_effects(x, y, ice_is_melting)`: the trap on ice that melts
    /// lets go; one set on top of it falls into the water, another is gone.
    // C: trap.c trap_ice_effects
    pub(crate) fn trap_ice_effects(
        &mut self,
        at: Coord,
        ice_is_melting: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(ttyp) = self.trap_at(at).filter(|_| ice_is_melting) else {
            return;
        };
        if let Some(mtmp) = self.m_at(at) {
            self.arena.actors[mtmp].mon.mtrapped = false;
        }
        let otyp = match ttyp {
            TrapType::Landmine => Some(K::LAND_MINE),
            TrapType::BearTrap => Some(K::BEARTRAP),
            _ => None,
        };
        match otyp {
            Some(otyp) => self.cnv_trap_obj(i32::from(otyp.obj_index().0), 1, at, true, events),
            None if !undestroyable_trap(ttyp) => self.deltrap(at, events),
            None => {}
        }
    }

    /// C `obj_ice_effects(x, y, do_buried)`: corrects the corpses that ice at
    /// `at` affected, or now affects.
    // C: mkobj.c obj_ice_effects
    pub(crate) fn obj_ice_effects(&mut self, at: Coord, do_buried: bool) {
        let mut there = self.arena.items_at_floor(at);
        if do_buried {
            let buried = self.arena.items.iter();
            let buried = buried.filter(|(_, i)| i.location == ItemLocation::Buried(at));
            there.extend(buried.map(|(id, _)| id));
        }
        for otmp in there {
            self.obj_timer_checks(otmp);
        }
    }

    /// C `obj_timer_checks(otmp, x, y, 0)`: a corpse that came onto ice rots
    /// and revives half as fast, one that left it as fast as before. C's
    /// `on_ice` is `recharged` (obj.h:103).
    // C's argument `force` is left out: every caller of 5.0 passes 0
    // C: mkobj.c obj_timer_checks
    pub(crate) fn obj_timer_checks(&mut self, otmp: ItemId) {
        if self.otyp(otmp) != Some(K::CORPSE) {
            return;
        }
        let item = &self.arena.items[otmp];
        let on_ice = match item.location {
            ItemLocation::Floor(at) | ItemLocation::Buried(at) => self.level.get_tile(at).is_ice(),
            _ => false,
        };
        if !on_ice && item.recharged == 0 {
            return;
        }
        let target = ObjectTimerTarget::Active(otmp);
        let mut action = ObjectTimerKind::RotCorpse;
        let mut tleft = self.stop_object_timer(target, action).unwrap_or(0);
        if tleft == 0 {
            action = ObjectTimerKind::ReviveMonster;
            tleft = self.stop_object_timer(target, action).unwrap_or(0);
        }
        if tleft == 0 {
            return;
        }
        let moves = self.scheduler.turn as i64;
        let item = &mut self.arena.items[otmp];
        item.recharged = u8::from(on_ice);
        let age = moves - item.obj.age;
        if on_ice {
            tleft *= ROT_ICE_ADJUSTMENT;
            // the time spent off ice counts as if it had been on it
            item.obj.age = moves - age * ROT_ICE_ADJUSTMENT as i64;
            item.corpse_age = item.corpse_age.saturating_mul(ROT_ICE_ADJUSTMENT as u32);
        } else {
            tleft /= ROT_ICE_ADJUSTMENT;
            item.obj.age += age / ROT_ICE_ADJUSTMENT as i64;
            item.corpse_age -= item.corpse_age / ROT_ICE_ADJUSTMENT as u32;
        }
        let _ = self.start_object_timer(target, action, tleft);
    }

    /// The turns a corpse has lain, as C's `moves -
    /// peek_at_iced_corpse_age(otmp)` counts them: on ice, half.
    // C: mkobj.c peek_at_iced_corpse_age
    pub(crate) fn iced_corpse_turns(&self, otmp: ItemId) -> u32 {
        let item = &self.arena.items[otmp];
        match self.otyp(otmp) == Some(K::CORPSE) && item.recharged != 0 {
            true => item.corpse_age - item.corpse_age / ROT_ICE_ADJUSTMENT as u32,
            false => item.corpse_age,
        }
    }

    /// C `slippery_ice_fumbling()`: the hero on ice may slip on her next
    /// move, unless something keeps her feet.
    // C: hack.c slippery_ice_fumbling
    #[allow(clippy::ptr_arg)] // C has a line to come here
    pub(crate) fn slippery_ice_fumbling(&mut self, _events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let mut on_ice = !self.levitation() && self.level.get_tile(here).is_ice();
        if on_ice {
            let snow = self
                .worn
                .uarmf
                .is_some_and(|b| self.objdescr_is(b, "snow boots"));
            let steed = self.usteed();
            let cold = self.h_or_e(Prop::ColdRes);
            let skater_cold = steed.map_or(cold, |s| self.resists_elem(s, Prop::ColdRes));
            let skater = steed.map_or_else(|| self.youmonst_data(), |s| self.mdat(s));
            let sure = |d: &_| is_floater(d) || is_clinger(d) || is_whirly(d);
            if snow || skater_cold || self.flying() || skater.is_some_and(sure) {
                on_ice = false;
            } else if self.rn2(if cold { 3 } else { 2 }) == 0 {
                self.set_intrinsic(Prop::Fumbling, FROMOUTSIDE);
                self.clear_intrinsic(Prop::Fumbling, TIMEOUT);
                self.incr_itimeout(Prop::Fumbling, 1); // slip on next move
            }
        }
        if !on_ice {
            self.clear_intrinsic(Prop::Fumbling, FROMOUTSIDE);
        }
    }
}
