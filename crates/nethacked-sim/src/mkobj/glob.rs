//! The globs of the puddings run together (C `mkobj.c` `obj_nexto`,
//! `obj_nexto_xy`, `obj_absorb`, `obj_meld`, `pudding_merge_message`).
// not modelled: the merging of globs
// picked up or dropped (M7)

use nethacked_arena::{HowLost, ItemId, ItemLocation};
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::Coord;

use super::kinds::is_pudding;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `obj_nexto(otmp)`: an object that `obj`, on the floor, would merge
    /// with, on its own square or next to it.
    // C: mkobj.c obj_nexto
    pub(crate) fn obj_nexto(&mut self, obj: ItemId) -> Option<ItemId> {
        let ItemLocation::Floor(at) = self.arena.items.get(obj)?.location else {
            return None; // C reads ox, oy, which only a floor object keeps
        };
        self.obj_nexto_xy(obj, at, true)
    }

    /// C `obj_nexto_xy(obj, x, y, recurs)`: an object of `obj`'s type that
    /// it merges with at `at`, then (`recurs`) on the squares around it,
    /// searched in a random order.
    // C: mkobj.c obj_nexto_xy
    pub(crate) fn obj_nexto_xy(&mut self, obj: ItemId, at: Coord, recurs: bool) -> Option<ItemId> {
        let otyp = self.otyp(obj);
        // check under our "feet" first; don't be clever and find ourselves
        let mut here = self.arena.items_at_floor(at).into_iter();
        let found = here.find(|&o| o != obj && self.otyp(o) == otyp && self.glob_mergable(o, obj));
        if found.is_some() || !recurs {
            return found;
        }
        // search in a random order
        let dx = if self.rn2(2) != 0 { -1 } else { 1 };
        let dy = if self.rn2(2) != 0 { -1 } else { 1 };
        let (x, y) = (at.x as i32, at.y as i32);
        let (ex, ey) = (x - dx, y - dy);
        for fx in (0..3).map(|i| ex + i * dx) {
            for fy in (0..3).map(|j| ey + j * dy) {
                // 0, 0 was checked above
                let Some(c) = isok(fx, fy).filter(|_| (fx, fy) != (x, y)) else {
                    continue;
                };
                if let Some(otmp) = self.obj_nexto_xy(obj, c, false) {
                    return Some(otmp);
                }
            }
        }
        None
    }

    /// C `mergable(otmp, obj)`, where a glob merges with any glob of its
    /// kind: the tests before C's `if (obj->globby) return TRUE`. Any other
    /// object asks [`Self::mergable`].
    // C: invent.c mergable
    fn glob_mergable(&self, otmp: ItemId, obj: ItemId) -> bool {
        let otyp = self.otyp(obj);
        if !is_pudding(otyp) {
            return self.mergable(otmp, obj);
        }
        let (a, b) = (&self.arena.items[otmp], &self.arena.items[obj]);
        if otmp == obj || self.otyp(otmp) != otyp || a.obj.nomerge || b.obj.nomerge {
            return false;
        }
        let exploding = |h: HowLost| h == HowLost::Exploding;
        if a.buc != b.buc || exploding(a.obj.how_lost) || exploding(b.obj.how_lost) {
            return false;
        }
        a.obj.how_lost == HowLost::None || a.obj.how_lost == b.obj.how_lost
    }

    /// C `obj_absorb(&obj1, &obj2)`: `obj1` takes in `obj2`, its weight and
    /// its age (weighted by the weights); what one knows and the other does
    /// not is known of neither. `obj2` is gone; `obj1` is returned.
    // C: mkobj.c obj_absorb
    pub(crate) fn obj_absorb(
        &mut self,
        obj1: ItemId,
        obj2: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> ItemId {
        if obj1 == obj2 {
            return obj1; // C impossible(): not two objects
        }
        self.globby_bill_fixup(obj1, obj2, events);
        let moves = self.scheduler.turn as i64;
        let b = self.arena.items[obj2].obj.clone();
        let b_wt = self.arena.items[obj2].weight;
        let rotten = self.arena.items[obj2].erosion;
        let a = &mut self.arena.items[obj1];
        a.obj.bknown &= b.bknown;
        a.obj.rknown &= b.rknown;
        a.obj.greased &= b.greased;
        a.erosion |= rotten; // C orotten, the other name of oeroded
        let o1wt = if a.obj.oeaten != 0 {
            a.obj.oeaten
        } else {
            a.weight
        };
        let o2wt = if b.oeaten != 0 { b.oeaten } else { b_wt };
        // averaging the relative ages is less likely to overflow than
        // averaging the absolute ages directly
        let weighed = (moves - a.obj.age) * i64::from(o1wt) + (moves - b.age) * i64::from(o2wt);
        let agetmp = weighed / i64::from((o1wt + o2wt).max(1));
        // convert relative age back to absolute age
        a.obj.age = moves - agetmp;
        a.weight += o2wt;
        if a.obj.oeaten != 0 || b.oeaten != 0 {
            a.obj.oeaten = o1wt + o2wt;
        }
        a.quantity = 1;
        // the average of the two globs' timers, which is never below 1
        let mut left = |glob| {
            let glob = ObjectTimerTarget::Active(glob);
            let tm = self.stop_object_timer(glob, ObjectTimerKind::ShrinkGlob);
            tm.filter(|tm| *tm != 0).map_or(25, |tm| tm as i64)
        };
        let when = (left(obj1) + left(obj2) + 1) / 2;
        self.start_glob_timeout(obj1, when);
        // get rid of second glob, return augmented first one
        self.dealloc_obj(obj2);
        obj1
    }

    /// C `obj_meld(&obj1, &obj2)`: the heavier glob takes in the lighter
    /// (`rn2(2)` decides when they weigh the same), but one on the floor
    /// always takes in a free one. The glob that is left.
    // C: mkobj.c obj_meld
    pub(crate) fn obj_meld(
        &mut self,
        obj1: ItemId,
        obj2: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        if obj1 == obj2 {
            return None;
        }
        let (a, b) = (&self.arena.items[obj1], &self.arena.items[obj2]);
        let floor_first =
            matches!(b.location, ItemLocation::Floor(_)) && a.location == ItemLocation::Limbo;
        let (w1, w2) = (a.weight, b.weight);
        let first = !floor_first && (w1 > w2 || (w1 == w2 && self.rn2(2) != 0));
        let (keep, gone) = if first { (obj1, obj2) } else { (obj2, obj1) };
        let spot = match self.arena.items[gone].location {
            ItemLocation::Floor(c) => Some(c),
            _ => None,
        };
        let result = self.obj_absorb(keep, gone, events);
        // newsym; a hides-under monster might be hiding under the glob that
        // went away; if there's nothing else there to hide under, force it
        // out of hiding
        if let Some(c) = spot {
            self.maybe_unhide_at(c, events);
        }
        Some(result)
    }

    /// C `pudding_merge_message(otmp, otmp2)`: what the hero notices of two
    /// globs that merge, seen, in her pack, or heard.
    // C: mkobj.c pudding_merge_message
    pub(crate) fn pudding_merge_message(
        &mut self,
        otmp: ItemId,
        otmp2: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let hero = self.hero_coord();
        let (p1, p2) = (self.glob_spot(otmp), self.glob_spot(otmp2));
        let visible = [p1, p2].iter().flatten().any(|&c| self.cansee(c));
        let floor = |id: ItemId| matches!(self.arena.items[id].location, ItemLocation::Floor(_));
        let onfloor = floor(otmp) || floor(otmp2);
        let mine =
            |id: ItemId| self.arena.items[id].location == ItemLocation::CarriedBy(self.player_id);
        let inpack = mine(otmp) || mine(otmp2);
        // the player will know something happened inside his own inventory
        if !((!self.blind() && visible) || inpack) {
            // not modelled: Soundeffect(se_faint_sloshing) (sound)
            if self.you_hear().is_some() {
                say(
                    events,
                    &Messages::faint_sloshing(self.hearing(), self.locale),
                );
            }
        } else if self.hallucination() {
            if onfloor {
                say(events, Messages::floor_melting(self.locale));
            } else if inpack {
                say(events, Messages::pack_grabs_something(self.locale));
            }
        } else if onfloor || inpack {
            let adj = p1 != Some(hero) && p2 != Some(hero);
            let globs = self
                .obj_idx(otmp)
                .map(|i| makeplural(&self.obj_typename(i)));
            let line = Messages::globs_coalesce(
                onfloor && adj,
                &globs.unwrap_or_default(),
                inpack,
                self.locale,
            );
            say(events, &line);
        }
    }

    /// C's `obj->ox, obj->oy` of a glob: its square on the floor, the
    /// hero's when she carries it.
    // C: mkobj.c pudding_merge_message
    fn glob_spot(&self, obj: ItemId) -> Option<Coord> {
        match self.arena.items[obj].location {
            ItemLocation::Floor(c) => Some(c),
            ItemLocation::CarriedBy(who) if who == self.player_id => Some(self.hero_coord()),
            _ => None,
        }
    }
}
