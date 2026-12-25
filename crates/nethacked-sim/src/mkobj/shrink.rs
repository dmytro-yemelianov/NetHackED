//! A pudding's glob shrinks by a unit of weight every 25 turns or so, until
//! nothing is left of it.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_i18n::{GlobLine, Messages};

use super::kinds::is_pudding;
use crate::actions::equipment::resolve_item_def;
use crate::events::GameEvent;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::{say, SimulationWorld};

/// What C's `item_on_ice` returns.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OnIce {
    Not,
    Set,
    BuriedUnder,
}

impl SimulationWorld {
    /// C `item_on_ice(item)`: is the object, or the outermost container it is
    /// in, on or under ice?
    // C: mkobj.c item_on_ice
    fn item_on_ice(&self, item: ItemId) -> OnIce {
        let ice = |at| self.level.get_tile(at).is_ice();
        match self.outermost_location(item) {
            ItemLocation::Floor(at) if ice(at) => OnIce::Set,
            ItemLocation::Buried(at) if ice(at) => OnIce::BuriedUnder,
            _ => OnIce::Not,
        }
    }

    /// C `start_glob_timeout(obj, when)`: the glob shrinks in `when` turns, or
    /// in 25, give or take two, for a `when` below 1.
    // C: mkobj.c start_glob_timeout
    pub(crate) fn start_glob_timeout(&mut self, obj: ItemId, when: i64) {
        let (glob, kind) = (ObjectTimerTarget::Active(obj), ObjectTimerKind::ShrinkGlob);
        self.stop_object_timer(glob, kind); // sanity precaution
        let when = match when {
            ..1 => 25 + i64::from(self.rn2(5)) - 2,
            when => when,
        };
        let started = self.start_object_timer_signed(glob, kind, when);
        debug_assert!(started.is_ok(), "a glob's timer: {started:?}");
    }

    /// C `check_glob(obj, mesg)`, whose complaint is `insane_object`'s
    /// `impossible`.
    // C: mkobj.c check_glob, insane_object
    fn check_glob(&self, obj: ItemId) {
        let glob = &self.arena.items[obj];
        let sane = glob.quantity == 1 && glob.weight != 0 && is_pudding(self.otyp(obj));
        debug_assert!(sane, "shrink {}", glob.name);
    }

    /// C `shrink_glob(glob, expire_time)`, the callback of `SHRINK_GLOB`: the
    /// glob loses a unit of weight, or what it would have lost while the hero
    /// was on another level.
    // C: mkobj.c shrink_glob
    pub(crate) fn shrink_glob(
        &mut self,
        obj: ItemId,
        expire_time: i64,
        events: &mut Vec<GameEvent>,
    ) {
        let globloc = self.item_on_ice(obj);
        self.check_glob(obj);
        let moves = self.scheduler.turn as i64;
        if expire_time < moves && globloc != OnIce::BuriedUnder {
            return self.shrink_for_lost_time(obj, moves - expire_time, globloc, events);
        }
        // when on ice, only shrink every third try; a glob that is being
        // eaten does not shrink
        if self.eating_glob(obj)
            || globloc == OnIce::BuriedUnder
            || (globloc == OnIce::Set && moves % 3 == 1)
        {
            return self.start_glob_timeout(obj, 0); // schedule next shrink attempt
        }
        let name = self.glob_yname2(obj);
        let top = self.outermost_container(obj);
        let old_top_owt = top.map_or(0, |top| self.weight(top));
        let shrink = self.glob_loses_one(obj);
        let gone = self.arena.items[obj].weight == 0;
        let ininv = self.in_pack(obj);
        if ininv && (shrink || gone) {
            let line = GlobLine::Shrinks { gone };
            say(events, &Messages::glob_line(&name, line, self.locale));
        }
        let topinv = top.filter(|top| self.in_pack(*top));
        if let Some(top) = topinv {
            self.container_gets_lighter(top, old_top_owt, shrink, gone, events);
        }
        if gone {
            self.glob_fades_away(obj, &name, events);
        } else {
            self.start_glob_timeout(obj, 0); // next shrink ~25 turns from now
        }
        if ininv || topinv.is_some() {
            self.encumber_msg(events);
        }
    }

    fn in_pack(&self, obj: ItemId) -> bool {
        self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id)
    }

    /// The outermost of the containers `obj` is in.
    fn outermost_container(&self, obj: ItemId) -> Option<ItemId> {
        let mut top = None;
        while let ItemLocation::InContainer(box_) = self.arena.items[top.unwrap_or(obj)].location {
            top = Some(box_);
        }
        top
    }

    /// `shrink_glob` when its turn passed while the hero was on another level,
    /// `late` turns ago.
    // C: part of mkobj.c shrink_glob
    fn shrink_for_lost_time(
        &mut self,
        obj: ItemId,
        late: i64,
        globloc: OnIce,
        events: &mut Vec<GameEvent>,
    ) {
        // number of units of weight to remove, and the leftover amount to use
        // for the new timer
        let delta = (late + 24) / 25;
        let moddelta = 25 - (delta % 25);
        let delta = match globloc {
            OnIce::Set => (delta + 2) / 3,
            _ => delta,
        };
        let owt = i64::from(self.arena.items[obj].weight);
        if delta >= owt {
            self.shrinking_glob_gone(obj, events);
        } else {
            // the containers around it weigh what is in them (`weight`)
            self.arena.items[obj].weight = (owt - delta) as u32;
            self.start_glob_timeout(obj, moddelta); // resume regular shrinking
        }
    }

    /// The glob weighs one less; true at the two weights that are told.
    // C: part of mkobj.c shrink_glob
    fn glob_loses_one(&mut self, obj: ItemId) -> bool {
        let def = resolve_item_def(&self.arena.items[obj], &self.ruleset);
        let basewt = def.map_or(0, |d| d.weight); // 20
        let msgwt = basewt.max(1).div_ceil(2); // 10
        let glob = &mut self.arena.items[obj];
        let shrink = glob.weight % msgwt == 0;
        glob.weight = glob.weight.saturating_sub(1);
        if glob.obj.oeaten > 1 {
            glob.obj.oeaten -= 1; // not all the way to 0: that is untouched
        }
        shrink
    }

    /// The container in the pack that has the glob, `old` its weight before.
    // C: part of mkobj.c shrink_glob
    fn container_gets_lighter(
        &mut self,
        top: ItemId,
        old: u32,
        shrink: bool,
        gone: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let becomes = self.weight(top) != old;
        let burden = self.hero_encumbrance() != self.progress.last_reported_encumbrance;
        if gone || (shrink && becomes) || burden {
            let name = self.yname2_observe(top);
            let line = GlobLine::Lighter { becomes, gone };
            say(events, &Messages::glob_line(&name, line, self.locale));
        }
    }

    /// Nothing is left of the glob that was `name`, and she may see it go.
    // C: part of mkobj.c shrink_glob
    fn glob_fades_away(&mut self, obj: ItemId, name: &str, events: &mut Vec<GameEvent>) {
        let floor = match self.arena.items[obj].location {
            ItemLocation::Floor(at) if self.cansee(at) => Some(at),
            _ => None,
        };
        self.shrinking_glob_gone(obj, events);
        if let Some(at) = floor {
            let here = at == self.hero_coord();
            let line = GlobLine::FadesAway { here };
            say(events, &Messages::glob_line(name, line, self.locale));
        }
    }

    /// C `shrinking_glob_gone(obj)`: the glob is taken from where it is, and
    /// deleted.
    // C: mkobj.c shrinking_glob_gone
    fn shrinking_glob_gone(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.in_pack(obj) {
            if self.worn.owornmask(obj).bits() != 0 {
                self.remove_worn_item(obj, false, events);
                self.stop_occupation(events);
            }
            return self.useupall(obj);
        }
        let owhere = self.arena.items[obj].location.clone();
        if let ItemLocation::CarriedBy(mon) = owhere {
            // monsters don't wield globs so this isn't strictly needed
            if self.arena.actors[mon].mon.mw == Some(obj) {
                self.setmnotwielded(mon, obj, events);
            }
        }
        self.obj_extract_self(obj);
        if let ItemLocation::Floor(at) = owhere {
            self.maybe_unhide_at(at, events);
        }
        self.obfree(obj);
    }
}
