//! What a monster carries: what comes into its pack and what leaves it (C
//! steal.c `mpickobj`, mkobj.c `add_to_minv`, worn.c `extract_from_minvent`,
//! do.c `obj_no_longer_held`).

use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use nethacked_arena::{ActorId, HowLost, ItemId, ItemLocation};
use nethacked_data::props::intrinsic::I_SPECIAL;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, Buc};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mpickobj(mtmp, otmp)`: the monster takes `otmp`, which the caller
    /// has taken from where it was. If no pet takes it and the hero does not
    /// see that, she loses track of what she knew of it. True when the object
    /// merged into a stack the monster carries (and is gone).
    // C: steal.c mpickobj
    pub fn mpickobj(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        // gt.thrownobj and gk.kickedobj: the throw reads what this returns.
        // An unpaid item can be on the floor; if a monster picks it up, take
        // it off the shop bill.
        self.mpickobj_off_bill(mon, obj);
        // don't want hidden light source inside the monster; assumes that
        // engulfers won't have external inventories; whirly monsters cause the
        // light to be extinguished rather than letting it shine through
        let engulfer = self
            .ruleset
            .monster_for_actor(&self.arena.actors[mon])
            .is_some_and(|d| d.attacks.iter().any(|a| a.at == AttackType::Engulf));
        let snuff_otmp = engulfer && self.obj_sheds_light(obj);
        if snuff_otmp && self.engulfing_u(mon) && !self.blind() {
            // this is probably a burning object that you dropped or threw
            let view = self.observed_view(obj);
            say(
                events,
                &Messages::goes_out(&view, self.whose(obj), self.locale),
            );
        }
        self.arena.items[obj].obj.no_charge = false;
        // some object handling is only done if mtmp isn't a pet
        if !self.arena.actors[mon].is_tame {
            // one who holds or engulfs her she feels
            if !self.canseemon(&self.arena.actors[mon]) && self.plight.ustuck != Some(mon) {
                self.unknow_object(obj);
            }
            // if thrown, now stolen; if previously stolen, stays stolen; if
            // previously dropped, now forgotten
            let item = &mut self.arena.items[obj];
            item.obj.how_lost = match item.obj.how_lost {
                HowLost::Thrown => HowLost::Stolen,
                HowLost::Dropped => HowLost::None,
                other => other,
            };
        }
        // Must do carrying effects on object prior to add_to_minv()
        self.carry_obj_effects(obj);
        let freed_otmp = self.add_to_minv(mon, obj, events);
        // and we had to defer this until object is in mtmp's inventory
        if snuff_otmp {
            self.snuff_light_source(self.arena.actors[mon].coord, events);
        }
        freed_otmp
    }

    /// `mpickobj`'s bill (steal.c:641): an unpaid object, or one with unpaid
    /// contents, leaves the bill of the shopkeeper who owns it where it was
    /// (C `otmp->ox`, `oy`: its floor square, else the monster's).
    // C: steal.c mpickobj
    fn mpickobj_off_bill(&mut self, mon: ActorId, obj: ItemId) {
        let contents = self.arena.items_in_container(obj);
        if self.is_unpaid(obj) || (!contents.is_empty() && self.count_unpaid(&contents) != 0) {
            let at = match self.arena.items[obj].location {
                ItemLocation::Floor(c) => c,
                _ => self.arena.actors[mon].coord,
            };
            let shkp = self.find_objowner(obj, at);
            self.subfrombill_of(obj, shkp);
        }
    }

    /// C `subfrombill(otmp, shop_keeper(*u.ushops))`: the unpaid `otmp` the
    /// hero loses leaves the bill of the shop she is in.
    // C: steal.c steal
    #[allow(clippy::ptr_arg)] // C's `events` vector, kept where nothing is said yet
    pub(crate) fn subfrombill_ushops(&mut self, otmp: ItemId, _events: &mut Vec<GameEvent>) {
        let shkp = self.shop_keeper(self.hero_rooms.ushops[0]);
        self.subfrombill_of(otmp, shkp);
    }

    /// C `carry_obj_effects(obj)`: cursed figurines can spontaneously
    /// transform when carried.
    // C: invent.c carry_obj_effects
    pub fn carry_obj_effects(&mut self, obj: ItemId) {
        let cursed = self.arena.items[obj].buc == Buc::Cursed;
        if self.otyp(obj) != Some(K::FIGURINE) || !cursed {
            return;
        }
        if self
            .corpsenm(obj)
            .is_some_and(|m| !self.dead_species(m, true))
        {
            self.attach_fig_transform_timeout(obj);
        }
    }

    /// C `attach_fig_transform_timeout(figurine)`: the figurine will
    /// transform `rnd(9000) + 200` turns from now.
    // C: timeout.c attach_fig_transform_timeout
    pub(crate) fn attach_fig_transform_timeout(&mut self, figurine: ItemId) {
        let (target, kind) = (
            ObjectTimerTarget::Active(figurine),
            ObjectTimerKind::FigTransform,
        );
        self.stop_object_timer(target, kind); // any previous one
        let when = u64::from(self.rnd(9000)) + 200;
        // a turn count that cannot be kept is past any game
        let _ = self.start_object_timer(target, kind, when);
    }

    /// C `stop_timer(FIG_TRANSFORM, obj)`, which only a figurine can have.
    // C: part of mkobj.c bless, uncurse; invent.c freeinv_core
    pub(crate) fn stop_fig_transform(&mut self, obj: ItemId) {
        let target = ObjectTimerTarget::Active(obj);
        self.stop_object_timer(target, ObjectTimerKind::FigTransform);
    }

    /// C's test of `curse` and `set_corpsenm` before the figurine's timer: a
    /// species still alive, and the hero or a monster carries it.
    pub(crate) fn held_figurine_transforms(&mut self, obj: ItemId) {
        let held = matches!(self.arena.items[obj].location, ItemLocation::CarriedBy(_));
        if held
            && self
                .corpsenm(obj)
                .is_some_and(|m| !self.dead_species(m, true))
        {
            self.attach_fig_transform_timeout(obj);
        }
    }

    /// C `add_to_minv(mon, obj)`: into a stack the monster carries (true, and
    /// `obj` is gone) or to the head of its pack.
    // C: mkobj.c add_to_minv
    pub fn add_to_minv(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if matches!(self.arena.items[obj].location, ItemLocation::Floor(_)) {
            self.arena.items[obj].location = ItemLocation::Limbo; // obj_extract_self
        }
        self.obj_timer_checks(obj); // C: mkobj.c remove_object, off the ice
                                    // merge if possible
        for otmp in self.minvent(mon) {
            if self.merged(otmp, obj, events) {
                return true; // obj merged and then free'd
            }
        }
        // else insert; don't bother forcing it to end of chain
        self.arena.set_location(obj, ItemLocation::CarriedBy(mon));
        false
    }

    /// C `extract_from_minvent(mon, obj, do_extrinsics, silently)`: `obj`
    /// leaves the pack, and the hand or the slot it was in; it is free
    /// (`Limbo`) and the caller places it.
    // C: worn.c extract_from_minvent
    pub fn extract_from_minvent(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        do_extrinsics: bool,
        silently: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let unwornmask = self.arena.items[obj].obj.owornmask;
        if self.arena.items[obj].location != ItemLocation::CarriedBy(mon) {
            // C: impossible
            debug_assert!(false, "extract_from_minvent: object not in minvent");
            return;
        }
        // handle gold dragon scales (lit when worn) before clearing owornmask
        // because artifact_light() expects that to be W_ARM
        let lit = self.arena.items[obj].obj.lamplit && self.artifact_light(obj);
        if unwornmask & WornMask::W_ARM.bits() != 0 && lit {
            self.end_burn(obj, false);
        }
        // C: obj_extract_self; owornmask goes with it
        self.arena.set_location(obj, ItemLocation::Limbo);
        if unwornmask != 0 {
            let m = &self.arena.actors[mon];
            if !m.is_dead && m.hp > 0 && do_extrinsics {
                self.update_mon_extrinsics(mon, obj, false, silently, events);
            }
            self.arena.actors[mon].mon.misc_worn_check &= !unwornmask;
            // give monster a chance to wear other equipment on its next move
            // instead of waiting until it picks something up
            self.check_gear_next_turn(mon);
        }
        self.obj_no_longer_held(obj, events);
        if unwornmask & WornMask::W_WEP.bits() != 0 {
            self.mwepgone(mon, events); // unwields and sets weapon_check to NEED_WEAPON
        }
    }

    /// C `m_lose_armor(mon, obj, polyspot)`: `mon` takes off a piece of armor
    /// and drops it.
    // C: worn.c m_lose_armor
    pub fn m_lose_armor(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        polyspot: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.extract_from_minvent(mon, obj, true, false, events);
        self.place_object_with(obj, self.arena.actors[mon].coord, events);
        if polyspot {
            self.bypass_obj(obj, events);
        }
        // not modelled: newsym, the map is drawn every step (M8)
    }

    /// C `check_gear_next_turn(mon)`: `I_SPECIAL` in `misc_worn_check` tells
    /// `mon` to look at its gear again at the start of its next move.
    // C: mon.c check_gear_next_turn
    pub fn check_gear_next_turn(&mut self, mon: ActorId) {
        self.arena.actors[mon].mon.misc_worn_check |= I_SPECIAL;
    }

    /// C `obj_no_longer_held(obj)`: a crysknife that nobody holds becomes a
    /// worm tooth; a fixed one does so one time in ten.
    // C: do.c obj_no_longer_held
    pub fn obj_no_longer_held(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        for inner in self.arena.items_in_container(obj) {
            self.obj_no_longer_held(inner, events);
        }
        if self.otyp(obj) != Some(K::CRYSKNIFE) {
            return;
        }
        if !self.arena.items[obj].proofed || self.rn2(10) == 0 {
            // if monsters aren't moving, assume player is responsible
            if !self.attack.mon_moving && self.ending.game.is_none() {
                self.costly_alteration(obj, crate::shk::COST_DEGRD, events);
            }
            self.set_otyp(obj, K::WORM_TOOTH);
            self.arena.items[obj].proofed = false;
        }
    }
}
