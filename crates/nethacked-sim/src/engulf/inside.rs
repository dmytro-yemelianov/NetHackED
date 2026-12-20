//! The hero inside an engulfer or held, in her own commands: the
//! engulfer's name and inside, `u_stuck_cannot_go` of the stairs, what the
//! hero drops into an engulfer (`dropz`, `engulfer_digests_food`) and her
//! search inside one.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{digests, touch_petrifies};
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSpeciesId as Pm};
use nethacked_i18n::{Inside, Kept, Messages};

use crate::events::GameEvent;
use crate::mdeath::{sticks, NC_SHOW_MSG, NO_NC_FLAGS};
use crate::mkobj::kinds::is_pudding;
use crate::world::{say, SimulationWorld};

/// C `mbodypart(mon, STOMACH)` of an engulfer (polyself.c:1972): the
/// "interior" of `vortex_parts[]` for a vortex or an elemental, else the
/// "stomach" that ends the part table of every other engulfing class.
pub(crate) fn engulfer_stomach(ptr: &MonsterDef) -> Inside {
    match ptr.glyph {
        'v' | 'E' => Inside::Interior,
        _ => Inside::Stomach,
    }
}

impl SimulationWorld {
    /// C `u.ustuck` when `u.uswallow`: the engulfer the hero is inside.
    pub fn engulfer(&self) -> Option<ActorId> {
        self.plight.ustuck.filter(|_| self.plight.uswallow)
    }

    /// C's word for how the hero is kept: "being held" when not swallowed,
    /// "swallowed" by one that digests, else "engulfed" (do.c:1115-1116).
    fn kept(&self, mon: ActorId) -> Kept {
        match (self.plight.uswallow, self.mdat(mon).is_some_and(digests)) {
            (false, _) => Kept::Held,
            (true, true) => Kept::Swallowed,
            (true, false) => Kept::Engulfed,
        }
    }

    /// The engulfer's name with `inside` after it: "the purple worm's
    /// entrails".
    pub(crate) fn engulfer_inside(&self, mon: ActorId, inside: Inside) -> String {
        Messages::engulfer_inside(&self.monster_view(mon), inside, self.locale)
    }

    /// C `mon_nam(mon)`, or `s_suffix` of it and " entrails" for one that
    /// digests (dothrow.c:2671-2676).
    pub(crate) fn engulfer_entrails(&self, mon: ActorId) -> String {
        let inside = match self.mdat(mon).is_some_and(digests) {
            true => Inside::Entrails,
            false => Inside::Bare,
        };
        self.engulfer_inside(mon, inside)
    }

    /// C `s_suffix(mon_nam(mon))` and `mbodypart(mon, STOMACH)`.
    pub fn engulfer_stomach_name(&self, mon: ActorId) -> String {
        let inside = self.mdat(mon).map_or(Inside::Stomach, engulfer_stomach);
        self.engulfer_inside(mon, inside)
    }

    /// C `u_stuck_cannot_go(updn)`: a hero held or engulfed stays where she
    /// is (true); one who holds a monster lets it go.
    // C: do.c u_stuck_cannot_go
    pub(crate) fn u_stuck_cannot_go(&mut self, up: bool, events: &mut Vec<GameEvent>) -> bool {
        let Some(mon) = self.plight.ustuck else {
            return false;
        };
        if self.plight.uswallow || !self.youmonst_data().is_some_and(sticks) {
            let line = Messages::stuck_cannot_go(self.kept(mon), up, self.locale);
            say(events, &line);
            return true;
        }
        let view = self.monster_view(mon);
        self.set_ustuck(None);
        say(events, &Messages::you_release(&view, self.locale));
        false
    }

    /// C `float_down`'s line of a hero still inside (trap.c:4067).
    pub(crate) fn float_down_still(&self, mon: ActorId) -> &'static str {
        Messages::float_down_still(self.kept(mon), self.locale)
    }

    /// C `dropz` of a hero inside an engulfer: what she drops goes into it,
    /// unless it digests the food at once. Not modelled: `stolen_value` of
    /// an unpaid object (M5c).
    // C: do.c dropz
    pub(crate) fn dropz_inside(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.sellobj(obj, self.hero_coord(), events);
        let _ = self.stolen_value(obj, self.hero_coord(), false, false, events);
        // not modelled: uball, which the engulfer does not take (M7)
        if !self.engulfer_digests_food(mon, obj, events) {
            self.mpickobj(mon, obj, events);
        }
    }

    /// C `engulfer_digests_food(obj)`: a purple worm eats a corpse, a glob or
    /// meat at once, and its effect comes with it. True when it is used up.
    // C: do.c engulfer_digests_food
    fn engulfer_digests_food(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let otyp = self.otyp(obj);
        let meat = matches!(
            otyp,
            Some(K::CORPSE | K::MEATBALL | K::ENORMOUS_MEATBALL | K::MEAT_RING | K::MEAT_STICK)
        );
        if !self.mdat(mon).is_some_and(digests) || !(meat || is_pudding(otyp)) {
            return false;
        }
        let corpse = self.corpsenm(obj).filter(|_| otyp == Some(K::CORPSE));
        let pm = corpse.and_then(|m| self.ruleset.monsters[m].id);
        let could_petrify = corpse.is_some_and(|m| touch_petrifies(&self.ruleset.monsters[m]));
        let could_poly = corpse.is_some() && self.polyfood(obj);
        let could_slime = otyp == Some(K::GLOB_OF_GREEN_SLIME);
        // see or feel the effect
        let view = self.observed_view(obj);
        let line = Messages::instantly_digested(&view, self.whose(obj), self.locale);
        say(events, &line);
        if could_poly || could_slime {
            let to = could_slime
                .then(|| self.species_index(Pm::GREEN_SLIME))
                .flatten();
            let flags = if could_slime {
                NC_SHOW_MSG
            } else {
                NO_NC_FLAGS
            };
            self.newcham(mon, to, flags, false, events);
        } else if could_petrify {
            self.minstapetrify(mon, true, events);
        } else if pm == Some(Pm::WRAITH) {
            self.grow_up(mon, None, events);
        } else if pm == Some(Pm::NURSE) {
            let max = self.arena.actors[mon].max_hp;
            self.healmon(mon, max as i32, 0);
            // C mcureblindness(u.ustuck, FALSE): not seen from inside
            let m = &mut self.arena.actors[mon].mon;
            (m.mcansee, m.mblinded) = (true, 0);
        }
        self.delobj(obj, events); // always used up
        true
    }

    /// C `pickup_checks` inside an engulfer with nothing in it: its tongue,
    /// or nothing to see or feel. It takes time.
    // C: hack.c pickup_checks
    pub(crate) fn nothing_inside_to_pick_up(&self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.mdat(mon).is_some_and(digests) {
            let view = self.monster_view(mon);
            say(events, &Messages::pick_up_tongue(&view, self.locale));
            say(events, Messages::tongue_is_slimy(self.locale));
        } else {
            let line = Messages::nothing_in_here_to_pick_up(self.blind(), self.locale);
            say(events, line);
        }
    }

    /// "You can't pick <it> up.": what the engulfer the hero is inside
    /// wears stays on it (pickup.c:1184-1188, 1822-1825).
    // C: pickup.c pickup_object
    pub(crate) fn worn_by_engulfer(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let item = &self.arena.items[obj];
        let ItemLocation::CarriedBy(mon) = item.location else {
            return false;
        };
        if item.obj.owornmask == 0 || !self.engulfing_u(mon) {
            return false;
        }
        let what = self.ysimple_name(obj);
        say(events, &Messages::cant_pick_up(&what, self.locale));
        true
    }

    /// C `dosearch0` of a swallowed hero: "What are you looking for?  The
    /// exit?", which autosearch does not say. True when she is inside.
    // C: detect.c dosearch0
    pub(crate) fn search_inside(&self, aflag: bool, events: &mut Vec<GameEvent>) -> bool {
        if !self.plight.uswallow {
            return false;
        }
        if !aflag {
            self.norep(events, Messages::looking_for_the_exit(self.locale));
        }
        true
    }
}
