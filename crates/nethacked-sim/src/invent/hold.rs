//! What enters and leaves the hero's pack (C `invent.c`): `addinv`, the gift
//! she may not be able to hold (`hold_another_object`), `freeinv`, `useup`.

use nethacked_arena::{HowLost, ItemId, ItemLocation};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Species, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use super::letters::INVLET_BASIC;
use crate::events::GameEvent;
use crate::throw::throwing_weapon;
use crate::weapon::is_ammo;
use crate::world::{say, SimulationWorld};

/// C `flags.pickup_burden`, the load past which a lift is asked about: the
/// engine has no options, so C's default (options.c:7207).
pub(crate) const PICKUP_BURDEN: EncumbranceTier = EncumbranceTier::Stressed;

impl SimulationWorld {
    /// Adds `obj` to the hero's inventory: it merges with what it can, or gets
    /// a letter. Returns the object that holds it. Coins go into the purse
    /// (`player_gold`), which is C's `$` stack: `obj` is gone then, and the
    /// id that is returned names nothing.
    // C: invent.c addinv
    pub fn addinv(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        self.addinv_core0(obj, events)
    }

    /// `addinv` that merges with nothing: the return value is always `obj`.
    /// The purse is one number, so coins join it all the same.
    // C: invent.c addinv_nomerge
    pub fn addinv_nomerge(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        let save_nomerge = std::mem::replace(&mut self.arena.items[obj].obj.nomerge, true);
        let result = self.addinv(obj, events);
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.obj.nomerge = save_nomerge;
        }
        result
    }

    /// `obj` joins the pack: [`Self::addinv`] without its own name. An object
    /// that exploded has `LOST_EXPLODING`, which none has.
    // not modelled: `other_obj` and `addinv_before`, for the option fixinv
    // turned off (M8)
    // C: invent.c addinv_core0
    pub(crate) fn addinv_core0(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        self.arena.items[obj].obj.no_charge = false;
        self.picked_container(obj);
        if std::mem::take(&mut self.moveloop.loot_reset_justpicked) {
            self.reset_justpicked();
        }
        let item = &mut self.arena.items[obj];
        item.location = ItemLocation::Limbo;
        if item.class == ItemClass::Coin {
            self.fill_purse(obj);
            self.progress.purse_picked = true;
            return obj;
        }
        let obj_was_thrown = item.obj.how_lost == HowLost::Thrown;
        self.obj_timer_checks(obj); // C: mkobj.c remove_object, off the ice
        self.addinv_core1(obj, events);
        // merge with quiver in preference to any other inventory slot
        let pack = self.uquiver().into_iter().chain(self.invent());
        let held = match pack
            .into_iter()
            .find(|&otmp| self.merged(otmp, obj, events))
        {
            Some(otmp) => otmp,
            None => {
                self.assigninvlet(obj);
                self.arena
                    .set_location(obj, ItemLocation::CarriedBy(self.player_id));
                // C flags.pickup_thrown, on by default
                if obj_was_thrown && self.uquiver().is_none() && self.refills_quiver(obj) {
                    self.set_uquiver(Some(obj));
                }
                obj
            }
        };
        let item = &mut self.arena.items[held];
        item.obj.how_lost = HowLost::None; // after merged(), which looks at it
        item.obj.pickup_prev = true;
        self.addinv_core2(held, events);
        self.carry_obj_effects(held); // carrying affects the obj
        held
    }

    /// Whether a thrown object that comes back fills an empty quiver: what is
    /// thrown or shot, but for Mjollnir and the aklys, which must be wielded
    /// to be thrown again.
    // C: invent.c addinv_core0
    fn refills_quiver(&self, obj: ItemId) -> bool {
        // if Mjollnir is thrown and fails to return, we want to auto-pick it
        // up, and that is wielded to be thrown again
        !self.is_art(Some(obj), "ART_MJOLLNIR")
            && self.weapon_obj(obj).is_some_and(|o| {
                o.otyp != Some(K::AKLYS) && (throwing_weapon(&o) || is_ammo(o.class, o.skill))
            })
    }

    /// The side effects of `obj` before it joins the pack. `u.uhave` is read
    /// from the pack itself.
    // not modelled: record_achievement, the achievements (M8)
    // C: invent.c addinv_core1
    pub(crate) fn addinv_core1(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.is_quest_artifact(obj) {
            self.artitouch(obj, events);
        }
        self.set_artifact_intrinsic(obj, true, WornMask::W_ART, events);
        if self.is_achievement_prize(obj) {
            let oid = self.arena.items[obj].obj.o_id;
            let prize = &mut self.achieveo;
            for slot in [&mut prize.mines_prize_oid, &mut prize.soko_prize_oid] {
                if *slot == oid {
                    *slot = 0; // done with its o_id
                }
            }
            self.arena.items[obj].obj.nomerge = false;
        }
    }

    /// The side effects of `obj` once it is in the pack.
    // C: invent.c addinv_core2
    pub(crate) fn addinv_core2(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.confers_luck(obj) {
            // new luckstone must be in inventory by this point for correct
            // calculation
            self.set_moreluck();
        }
        // Archeologists can decipher the writing on a scroll label to work
        // out what they are (exception: unlabeled scrolls don't have a label
        // to decipher)
        let otyp = self.otyp(obj);
        let scroll = self.arena.items[obj].class == ItemClass::Scroll;
        let known = self
            .obj_idx(obj)
            .is_some_and(|idx| self.oc_name_known_at(idx));
        if self.role_is(nethacked_data::RoleId::Archaeologist)
            && scroll
            && otyp != Some(K::SCR_BLANK_PAPER)
            && !self.blind()
            && !known
        {
            self.observe_object(obj);
            let name = self.yname_observe(obj);
            say(events, &Messages::decipher_the_label(&name, self.locale));
            if let Some(otyp) = otyp {
                self.makeknown(otyp);
            }
            // conduct: this is avoidable via not picking up / wishing for
            // scrolls
            nethacked_core::conducts::record_read(&mut self.conducts);
        }
    }

    /// C `reset_justpicked(olist)`: nothing in the pack was just picked up.
    // C: pickup.c reset_justpicked
    pub(crate) fn reset_justpicked(&mut self) {
        for id in self.invent() {
            self.arena.items[id].obj.pickup_prev = false;
        }
        self.progress.purse_picked = false;
    }

    /// The hero tries to hold `obj`, which she got by a wish, a gift or a
    /// theft. `drop_line` is said if she cannot and it falls (`None` is
    /// returned); else its inventory line follows `hold_msg`. C shows that
    /// line when it has either of the two. Coins that she holds are in the
    /// purse, and the id returned for them names nothing ([`Self::addinv`]).
    // C: invent.c hold_another_object
    pub fn hold_another_object(
        &mut self,
        obj: ItemId,
        drop_line: Option<String>,
        hold_msg: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        self.hold_with_burden(obj, drop_line, hold_msg, PICKUP_BURDEN, events)
    }

    /// [`Self::hold_another_object`] with C's `flags.pickup_burden` at
    /// `burden` or, if that is more, as it is.
    // C: invent.c hold_another_object
    pub(crate) fn hold_with_burden(
        &mut self,
        obj: ItemId,
        drop_line: Option<String>,
        hold_msg: Option<&str>,
        burden: EncumbranceTier,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        if !self.blind() {
            self.observe_object(obj); // maximize mergeability
        }
        if self.arena.items[obj].artifact_id.is_some()
            && !self.artifact_in_hand(obj, drop_line.as_deref(), events)
        {
            return Some(obj);
        }
        let fumbling = self.uprop(Prop::Fumbling);
        let fumbling = fumbling.intrinsic != 0 || fumbling.extrinsic != 0;
        if self.arena.items[obj].class == ItemClass::Coin {
            return self.hold_gold(obj, fumbling, (drop_line, hold_msg), events);
        }
        if fumbling {
            self.arena.items[obj].obj.nomerge = true;
            let obj = self.addinv_core0(obj, events);
            self.drop_held(obj, drop_line, events);
            return None;
        }
        let fatal = !self.u_safe_from_fatal_corpse(obj);
        if fatal && std::mem::take(&mut self.arena.items[obj].obj.wishedfor) {
            let obj = self.addinv_core0(obj, events);
            self.drop_held(obj, drop_line, events);
            return None;
        }
        let oquan = self.arena.items[obj].quantity;
        // encumbrance limit is max( current_state, pickup_burden )
        let prev_encumbr = (self.hero_encumbrance().max(PICKUP_BURDEN)).max(burden);
        let obj = self.addinv_core0(obj, events);
        let cursed = self.arena.items[obj].buc == nethacked_types::Buc::Cursed;
        let stuck = cursed && self.otyp(obj) == Some(K::LOADSTONE);
        let too_much = !stuck && self.hero_encumbrance() > prev_encumbr;
        if self.inv_cnt(false) > INVLET_BASIC || too_much {
            // undo any merge which took place
            let whole = self.arena.items[obj].quantity <= oquan;
            let obj = if whole {
                obj
            } else {
                self.splitobj(obj, oquan)
            };
            self.drop_held(obj, drop_line, events);
            return None;
        }
        // not modelled: flags.autoquiver's `setuqwep`, an option off by
        // default (M8)
        if hold_msg.is_some() || drop_line.is_some() {
            let line = self.prinv(hold_msg, obj, None, oquan);
            say(events, &line);
        }
        self.encumber_msg(events);
        Some(obj)
    }

    /// `hold_another_object`'s touch of an artifact, on the floor in case it
    /// turns out to be fatal. `false`: it fell there.
    // C: invent.c hold_another_object
    fn artifact_in_hand(
        &mut self,
        obj: ItemId,
        drop_line: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // place_object may change these
        let was = self.arena.items[obj].clone();
        let was_upolyd = self.hero.upolyd();
        self.place_object_with(obj, self.hero_coord(), events);
        let held = self.touch_artifact(obj, events);
        // lose your grip if you revert your form
        let reverted = held && was_upolyd && !self.hero.upolyd();
        if let Some(line) = drop_line.filter(|_| reverted) {
            say(events, line);
        }
        self.obj_extract_self(obj); // remove it from the floor
        if !held || reverted {
            self.dropy(obj, events); // now put it back again :-)
            return false;
        }
        if self.otyp_of(&was) == Some(K::CRYSKNIFE) {
            self.set_otyp(obj, K::CRYSKNIFE);
            self.arena.items[obj].proofed = was.proofed;
        }
        true
    }

    /// [`Self::hold_another_object`] of coins, with its two `lines`. The purse
    /// is no object, so what falls is taken out of it again; fumbling hands
    /// let the coins fall before they are in it (C's `nomerge`).
    // C: invent.c hold_another_object
    fn hold_gold(
        &mut self,
        gold: ItemId,
        fumbling: bool,
        lines: (Option<String>, Option<&str>),
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        let (drop_line, hold_msg) = lines;
        if fumbling {
            self.drop_held(gold, drop_line, events);
            return None;
        }
        let coins = self.arena.items[gold].clone();
        let quan = coins.quantity;
        let prev_encumbr = self.hero_encumbrance().max(PICKUP_BURDEN);
        let held = self.addinv(gold, events);
        if self.inv_cnt(false) > INVLET_BASIC || self.hero_encumbrance() > prev_encumbr {
            let gold = self.out_of_purse(coins);
            self.drop_held(gold, drop_line, events);
            return None;
        }
        if hold_msg.is_some() || drop_line.is_some() {
            let line = self.prinv_gold(hold_msg, quan);
            say(events, &line);
        }
        self.encumber_msg(events);
        Some(held)
    }

    /// `hold_another_object`'s `drop_it:` label.
    // C: invent.c hold_another_object
    fn drop_held(&mut self, obj: ItemId, line: Option<String>, events: &mut Vec<GameEvent>) {
        if let Some(line) = line {
            say(events, &line);
        }
        self.arena.items[obj].obj.nomerge = false;
        if self.can_reach_floor(true) || self.plight.uswallow {
            self.dropx(obj, events);
        } else {
            self.freeinv(obj, events);
            self.hitfloor(obj, false, events);
        }
    }

    /// Whether feeling around for `obj` touches a cockatrice corpse: the hero is
    /// blind (or `force_touch`), with bare hands and no resistance.
    // C: invent.c will_feel_cockatrice
    pub fn will_feel_cockatrice(&self, obj: ItemId, force_touch: bool) -> bool {
        (self.blind() || force_touch) && !self.u_safe_from_fatal_corpse(obj)
    }

    /// The hero touches a cockatrice corpse she feels for, and turns to stone.
    /// Not modelled: `body_part(HAND)` of a form that has no hands (M7).
    // C: invent.c feel_cockatrice
    pub fn feel_cockatrice(&mut self, obj: ItemId, force_touch: bool, events: &mut Vec<GameEvent>) {
        if !self.will_feel_cockatrice(obj, force_touch) {
            return;
        }
        let pfx_the = nethacked_i18n::objnam::Cxn {
            pfx_the: true,
            ..Default::default()
        };
        let kbuf = self.corpse_xname(obj, "", pfx_the);
        let golem = self.u_poly_when_stoned();
        say(
            events,
            &Messages::touched_cockatrice(&kbuf, golem, self.locale),
        );
        let killer = format!("touching {} bare-handed", self.killer_xname_observe(obj));
        self.instapetrify(&killer, events);
    }

    /// C `poly_when_stoned(gy.youmonst.data)`: the hero's form turns into a
    /// stone golem rather than to stone.
    pub fn u_poly_when_stoned(&self) -> bool {
        self.poly_when_stoned_ptr(self.youmonst_data())
    }

    /// C `u_safe_from_fatal_corpse(obj, st_all)`: gloves, no corpse, one that
    /// does not petrify, or resistance.
    // C: pickup.c u_safe_from_fatal_corpse
    pub(crate) fn u_safe_from_fatal_corpse(&self, obj: ItemId) -> bool {
        let species = self.corpsenm(obj);
        let petrifies = species.and_then(|m| self.ruleset.monsters[m].id);
        self.worn_in(nethacked_core::ac::ArmorSlot::Gloves)
            .is_some()
            || self.otyp(obj) != Some(K::CORPSE)
            || !matches!(petrifies, Some(Species::COCKATRICE | Species::CHICKATRICE))
            || self.stone_resistance()
    }

    /// Takes `obj` out of the pack; it is nowhere (C `OBJ_FREE`) and the
    /// caller places it. It keeps its letter and its slots, which the caller
    /// empties.
    // C: invent.c freeinv
    pub(crate) fn freeinv(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let item = &mut self.arena.items[obj];
        item.location = ItemLocation::Limbo;
        item.obj.pickup_prev = false;
        self.freeinv_core(obj, events);
    }

    /// What the hero loses with `obj`. `u.uhave` is read from the pack.
    // not modelled: the figurine's timer (M7)
    // C: invent.c freeinv_core
    pub(crate) fn freeinv_core(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.set_artifact_intrinsic(obj, false, WornMask::W_ART, events);
        self.tin_leaves(obj);
        if self.otyp(obj) == Some(K::LOADSTONE) {
            self.curse(obj);
        } else if self.confers_luck(obj) {
            self.set_moreluck();
        }
    }

    /// Uses up one of a stack.
    // C: invent.c useup
    pub(crate) fn useup(&mut self, obj: ItemId) {
        match self.arena.items.get_mut(obj) {
            Some(item) if item.quantity > 1 => {
                item.obj.in_use = false; // no longer in use
                item.quantity -= 1;
                self.set_own_weight(obj);
            }
            Some(_) => self.useupall(obj),
            None => {}
        }
    }

    /// Uses up the whole stack.
    /// Nothing that is used up says anything as it goes.
    // C: invent.c useupall
    pub(crate) fn useupall(&mut self, obj: ItemId) {
        self.setnotworn(obj);
        self.freeinv(obj, &mut Vec::new());
        self.obfree(obj); // deletes contents also
    }
}

impl SimulationWorld {
    /// C `u_carried_gloves()`: the gloves she wears, else the first she
    /// carries.
    // C: invent.c u_carried_gloves
    pub(crate) fn u_carried_gloves(&self) -> Option<ItemId> {
        let gloves = |id: &ItemId| self.armcat(*id) == Some(nethacked_core::ac::ArmorSlot::Gloves);
        self.worn
            .uarmg
            .or_else(|| self.invent().into_iter().find(gloves))
    }
}
