//! An object that falls to the level below: `ship_object` and what leaves
//! with it (dokick.c, mkobj.c), card D2.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemClass, ItemKindId as K, Material};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{capitalize_first, GateStr, Messages, Muffled};
use nethacked_types::Coord;

use crate::carry_over::{migr, MigratingObj};
use crate::events::GameEvent;
use crate::identify::is_container;
use crate::shk::cstr;
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `add_to_migration(obj)`: `obj` heads `migrating_objs`; the caller
    /// gives its entry a level and a place.
    pub(crate) fn add_to_migration(&mut self, obj: ItemId) {
        self.arena.items[obj].obj.no_charge = false; // only relevant in a shop
        if self.otyp(obj).is_some_and(is_container) {
            self.maybe_reset_pick(Some(obj)); // stale if it's for this object
        }
        self.arena.set_location(obj, ItemLocation::Migrating);
        let uz = self.u_uz();
        let entry = MigratingObj {
            item: obj,
            dst: (0, 0),
            from: (uz.dnum, uz.dlevel),
            flags: migr::RANDOM,
            place: None,
            species: None,
        };
        self.carry.migrating_objs.insert(0, entry);
    }

    /// `add_to_migration` and C's `ox`, `oy` and `owornmask` of its callers:
    /// the level and the `MIGR_*` place.
    pub(crate) fn migrate_object(&mut self, obj: ItemId, dst: (i16, i16), toloc: u32) {
        self.add_to_migration(obj);
        let entry = &mut self.carry.migrating_objs[0];
        (entry.dst, entry.flags) = (dst, toloc);
    }

    /// C `ship_object(otmp, x, y, shop_floor_obj)`: `obj`, which is nowhere,
    /// comes to `at` and falls down the stairs or the hole there. Whether it
    /// is gone from the level.
    // C: dokick.c ship_object
    pub(crate) fn ship_object(
        &mut self,
        obj: ItemId,
        at: Coord,
        shop_floor_obj: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let toloc = self.down_gate(at);
        let Some((branch, dlevel)) = self.drop_to(toloc, at) else {
            return false;
        };
        // objects other than attached iron ball always fall down ladder, but
        // have a chance of staying otherwise
        let stays = self.is_bc(obj);
        let nodrop = stays || (toloc as u32 != migr::LADDER_UP && self.rn2(3) != 0);
        let unpaid = self.is_unpaid(obj);
        let n = self.others_on(at, obj);
        let chain = self.worn.uchain;
        let chainthere = chain.is_some_and(|c| self.floor_of(c) == Some(at));
        // boulders never fall through trap doors, but they might knock other
        // things down before plugging the hole
        let hole = self.level.traps.get(&at).map(|t| t.trap_type);
        if self.otyp(obj) == Some(K::BOULDER) && hole.is_some_and(is_hole) {
            if n != 0 {
                self.impact_drop(Some(obj), at, 0, events);
            }
            return false; // let caller finish the drop
        }
        if self.cansee(at) {
            let gate = self.gate_str(at).filter(|_| !nodrop);
            self.otransit_msg(obj, gate, (n, chainthere), events);
        }
        if nodrop {
            if n != 0 {
                self.impact_drop(Some(obj), at, 0, events);
                self.maybe_unhide_at(at, events);
            }
            return false;
        }
        if unpaid || shop_floor_obj {
            self.charge_for_shipped(obj, unpaid, events);
        }
        if self.worn.owornmask(obj).bits() != 0 {
            self.remove_worn_item(obj, true, events);
        }
        // some things break rather than ship
        if self.breaktest(obj) {
            self.breaks_out_of_sight(obj, events);
            return true;
        }
        self.migrate_object(obj, (branch as i16, dlevel as i16), toloc as u32);
        // boulder from rolling boulder trap, no longer part of the trap
        self.arena.items[obj].trapped &= self.otyp(obj) != Some(K::BOULDER);
        if n != 0 {
            // the objs impacted may be in a shop other than the one in which
            // the hero is located
            self.impact_drop(Some(obj), at, 0, events);
        }
        true
    }

    /// `throwit`: a shopkeeper takes the pick, or the missile falls down.
    // C: dothrow.c throwit
    pub(crate) fn snatched_or_shipped(
        &mut self,
        mon: Option<ActorId>,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        match mon {
            Some(m) if self.shk_snatches_pick(m, obj, at, events) => true,
            _ => {
                self.snuff_candle(obj, events);
                mon.is_none() && self.ship_object(obj, at, false, events)
            }
        }
    }

    /// `ship_object`'s `n`: how many objects but `obj` lie on `at`.
    // C: dokick.c ship_object
    fn others_on(&self, at: Coord, obj: ItemId) -> i64 {
        let pile = self.arena.items_at_floor(at);
        let others = pile
            .iter()
            .filter(|&&o| o != obj && self.worn.uchain != Some(o));
        let quan = |o: &ItemId| i64::from(self.arena.items[*o].quantity);
        others.map(quan).sum()
    }

    /// `ship_object`: the hero pays for what she lets fall.
    // C: dokick.c ship_object
    fn charge_for_shipped(&mut self, obj: ItemId, unpaid: bool, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        if unpaid {
            let _ = self.stolen_value(obj, here, true, false, events);
        } else {
            // C's otmp->ox, oy: where it lay before
            let from = self.get_obj_location(obj).unwrap_or(here);
            let rmno = self.in_rooms(from, SHOPBASE).first().copied().unwrap_or(0);
            let inside = self.costly_spot(here) && cstr(&self.hero_rooms.urooms).contains(&rmno);
            let _ = self.stolen_value(obj, from, inside, false, events);
        }
        // set otmp->no_charge to 0
        if self.has_contents(obj) {
            self.picked_container(obj); // happens to do the right thing
        }
        if self.arena.items[obj].class != ItemClass::Coin {
            self.arena.items[obj].obj.no_charge = false;
        }
    }

    /// `ship_object`: something fragile breaks on the way.
    // C: dokick.c ship_object
    fn breaks_out_of_sight(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let otyp = self.otyp(obj);
        let glass = self.material(obj) == Material::Glass;
        let what = if glass || otyp == Some(K::EXPENSIVE_CAMERA) {
            if otyp == Some(K::MIRROR) {
                self.change_luck(-2);
            }
            Muffled::Crash
        } else {
            // penalty for breaking eggs laid by you
            if self.is_her_egg(obj) {
                self.change_luck(-(self.arena.items[obj].quantity.min(5) as i32));
            }
            Muffled::Splat
        };
        if let Some(hears) = self.you_hear() {
            say(events, &Messages::hears_muffled(hears, what, self.locale));
        }
        self.obj_extract_self(obj);
        self.obfree(obj);
    }

    /// C's `otmp->otyp == EGG && otmp->spe && ismnum(otmp->corpsenm)`.
    fn is_her_egg(&self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        let laid = item.enchantment != 0 && item.obj.corpsenm.is_some();
        self.otyp(obj) == Some(K::EGG) && laid
    }

    /// C `otransit_msg(otmp, nodrop, chainthere, num)`: `obj` hits `num.0` other
    /// objects, or rattles her chain (`num.1`), and, with a `gate`, falls.
    // C: dokick.c otransit_msg
    fn otransit_msg(
        &mut self,
        obj: ItemId,
        gate: Option<GateStr>,
        num: (i64, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let name = if self.otyp(obj) == Some(K::CORPSE) {
            // we want more specific "The newt corpse" or "Medusa's corpse"
            let the = Cxn {
                pfx_the: true,
                ..Cxn::default()
            };
            capitalize_first(&self.corpse_xname(obj, "", the))
        } else {
            self.tobjnam_observe(obj, None)
        };
        let plural = self.is_plural(obj);
        let line = Messages::object_in_transit(&name, plural, num, gate, self.locale);
        if let Some(line) = line {
            say(events, &line);
        }
    }

    /// C `container_impact_dmg(obj, x, y)`: a box comes down hard, and what is
    /// fragile in it breaks; `at` is where it was before.
    // C: dokick.c container_impact_dmg
    pub(crate) fn container_impact_dmg(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        // only consider normal containers
        let otyp = self.otyp(obj);
        let mbag = matches!(otyp, Some(K::BAG_OF_HOLDING | K::BAG_OF_TRICKS));
        if !otyp.is_some_and(is_container) || !self.has_contents(obj) || mbag {
            return;
        }
        let room = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let shkp = self.shop_keeper(room).filter(|_| self.costly_spot(at));
        let ushop = self.hero_rooms.ushops[0];
        let insider = ushop != 0 && self.inside_shop(self.hero_coord()) != 0 && room == ushop;
        // if dropped or thrown, shop ownership flags are set on this obj
        let frominv = self.attack.kickedobj != Some(obj);
        let (mut loss, mut wchange) = (0i64, false);
        for held in self.arena.items_in_container(obj) {
            let Some(what) = self.breaks_in_a_box(held) else {
                continue;
            };
            if let Some(hears) = self.you_hear() {
                say(events, &Messages::hears_muffled(hears, what, self.locale));
            }
            if let Some(shkp) = shkp {
                if frominv && !self.arena.items[held].obj.unpaid {
                    self.arena.items[held].obj.no_charge = true;
                }
                let peaceful = self.arena.actors[shkp].is_peaceful;
                loss += self.stolen_value(held, at, peaceful, true, events);
            }
            if self.arena.items[held].quantity > 1 {
                self.useup(held);
            } else {
                self.obj_extract_self(held);
                self.obfree(held);
            }
            // contents of this container are no longer known
            self.arena.items[obj].obj.cknown = false;
            wchange = true;
        }
        if wchange {
            self.set_own_weight(obj);
        }
        let Some(shkp) = shkp.filter(|_| loss != 0) else {
            return;
        };
        let unit = self.currency(loss);
        if insider {
            let shk = self.shkname(shkp);
            let line = Messages::you_owe_for_destroyed(&shk, loss, &unit, self.locale);
            return say(events, &line);
        }
        let line = Messages::you_caused_damage(loss, &unit, self.locale);
        say(events, &line);
        self.make_angry_shk(shkp, at, events);
    }

    /// `container_impact_dmg`: whether `held` breaks in its box, and the luck
    /// it costs.
    // C: dokick.c container_impact_dmg
    fn breaks_in_a_box(&mut self, held: ItemId) -> Option<Muffled> {
        let otyp = self.otyp(held);
        let glass = self.material(held) == Material::Glass;
        let gem = self.arena.items[held].class == ItemClass::Gem;
        let result = if glass && !gem && !self.obj_resists(held, 33, 100) {
            Muffled::Shatter
        } else if otyp == Some(K::EGG) && self.rn2(3) == 0 {
            Muffled::Cracking
        } else {
            return None;
        };
        if otyp == Some(K::MIRROR) {
            self.change_luck(-2);
        }
        // eggs laid by you: it's always exactly 1 that breaks
        if self.is_her_egg(held) {
            self.change_luck(-1);
        }
        Some(result)
    }
}
