//! An object that becomes another (C zap.c `poly_obj`).

use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M, WornMask};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, ItemClass};

use crate::events::GameEvent;
use crate::identify::is_box;
use crate::mkobj::kinds::oc_merge;
use crate::mkobj::species::Mndx;
use crate::world::{say, SimulationWorld};

/// C `MAX_SPELL_STUDY` (spell.h).
pub(crate) const MAX_SPELL_STUDY: u32 = 3;

impl SimulationWorld {
    /// C `obj_unpolyable(obj)`: an object that polymorph does not change.
    // C: zap.c obj_unpolyable
    pub(crate) fn obj_unpolyable(&mut self, obj: ItemId) -> bool {
        matches!(
            self.otyp(obj),
            Some(K::WAN_POLYMORPH | K::SPE_POLYMORPH | K::POT_POLYMORPH | K::AMULET_OF_UNCHANGING)
        ) || [self.worn.uball, self.worn.uskin].contains(&Some(obj))
            || self.obj_resists(obj, 5, 95)
    }

    /// C `poly_obj(obj, id)`: `obj` becomes one of type `id`, or with `None`
    /// (`STRANGE_OBJECT`) a random one of its class. The new object, which
    /// takes the old one's place wherever that is; C's null is the id of an
    /// object that is gone, an amulet of change she wore.
    // C: zap.c poly_obj
    pub(crate) fn poly_obj(
        &mut self,
        obj: ItemId,
        id: Option<K>,
        events: &mut Vec<GameEvent>,
    ) -> ItemId {
        if self.otyp(obj) == Some(K::BOULDER) {
            self.sokoban_guilt(events);
        }
        let otmp = match id {
            None => self.poly_random(obj, events),
            Some(id) => self.poly_to(obj, id),
        };
        self.poly_keeps(obj, otmp);
        if id.is_none() {
            self.poly_crocodile(obj, otmp);
        }
        // a leash stays tied if it is still a leash
        if self.leash_in_use(obj) && self.otyp(otmp) != Some(K::LEASH) {
            self.o_unleash(obj);
        } else if self.leash_in_use(obj) {
            let leashmon = std::mem::take(&mut self.arena.items[obj].obj.leashmon);
            self.arena.items[otmp].obj.leashmon = leashmon;
        }
        if self.has_contents(otmp) {
            self.delete_contents(otmp); // no box contents --KAA
        }
        // 'n' merged objects may be fused into 1 object
        let quan = self.arena.items[otmp].quantity;
        let merges = oc_merge(self.arena.items[otmp].class, self.otyp(otmp));
        if quan > 1 && (!merges || (id.is_none() && quan > self.rn2(1000))) {
            self.arena.items[otmp].quantity = 1;
        }
        self.poly_adjusts(obj, otmp);
        self.set_own_weight(otmp);

        let place = self.arena.items[obj].location.clone();
        let at = self.obj_location_contained(obj);
        let otmp = match place {
            ItemLocation::CarriedBy(who) if who == self.player_id => {
                self.poly_in_pack(obj, otmp, events)
            }
            ItemLocation::Floor(at) => {
                self.replace_object(obj, otmp);
                self.poly_boulder(obj, otmp, at, events);
                otmp
            }
            _ => {
                self.replace_object(obj, otmp);
                otmp
            }
        };
        if let Some(at) = at {
            self.poly_in_shop(obj, otmp, at, events);
        }
        self.delobj(obj, events);
        otmp
    }

    /// A random object of `obj`'s class: up to 3 tries to make it magical or
    /// not, as the old one is.
    // C: zap.c poly_obj
    fn poly_random(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        let magic = |w: &Self, id: ItemId| w.otyp(id).is_some_and(|k| w.oc_magic(k));
        // C degraded_horn: the horn of a revived unicorn becomes no magic
        let degraded_horn =
            self.otyp(obj) == Some(K::UNICORN_HORN) && self.arena.items[obj].obj.obroken;
        let magic_obj = magic(self, obj) && !degraded_horn;
        let oclass = self.arena.items[obj].class;
        for _ in 0..2 {
            let otmp = self.mkobj(Some(oclass), false);
            if magic(self, otmp) == magic_obj {
                return otmp;
            }
            self.delobj(otmp, events);
        }
        self.mkobj(Some(oclass), false)
    }

    /// Literally replaces `obj` with a new `id`.
    // C: zap.c poly_obj
    fn poly_to(&mut self, obj: ItemId, id: K) -> ItemId {
        let otmp = self.mksobj(id, false, false);
        let uses_corpsenm = |k: Option<K>| matches!(k, Some(K::CORPSE | K::STATUE | K::FIGURINE));
        if uses_corpsenm(self.otyp(obj)) && uses_corpsenm(Some(id)) {
            let (species, place) = (self.corpsenm(obj), self.birthplace());
            self.set_corpsenm(otmp, species, place);
        }
        otmp
    }

    /// What the new `otmp` keeps of `obj`.
    // C: zap.c poly_obj
    fn poly_keeps(&mut self, obj: ItemId, otmp: ItemId) {
        let old = self.arena.items[obj].clone();
        let new = &mut self.arena.items[otmp];
        new.quantity = old.quantity;
        // preserve the shopkeeper's (lack of) interest
        new.obj.no_charge = old.obj.no_charge;
        if old.location == ItemLocation::CarriedBy(self.player_id) {
            new.obj.invlet = old.obj.invlet;
        }
        let otyp = self.otyp(obj);
        // you can't send yourself 100 mail messages and then polymorph them
        // into useful scrolls
        if otyp == Some(K::SCR_MAIL) {
            self.set_otyp(otmp, K::SCR_MAIL);
            self.arena.items[otmp].enchantment = 1;
        }
        if otyp == Some(K::EGG) && old.enchantment != 0 {
            self.poly_laid_egg(otmp);
        }
        let new_otyp = self.otyp(otmp);
        let class = self.arena.items[otmp].class;
        let prone = self.damageable(class, new_otyp);
        let matters = self.erosion_matters(class, new_otyp);
        let skill = new_otyp.and_then(nethacked_data::item_skill_id);
        let poisonable = self.is_poisonable(&self.arena.items[otmp], skill);
        let new = &mut self.arena.items[otmp];
        // keep special fields (including charges on wands)
        if matches!(
            class,
            ItemClass::Wand | ItemClass::Weapon | ItemClass::Armor
        ) {
            new.enchantment = old.enchantment;
        }
        new.recharged = old.recharged;
        new.buc = old.buc;
        if matters {
            let first = prone.flammable || prone.rustprone || prone.crackable;
            let second = prone.corrodeable || prone.rottable;
            if first {
                new.erosion = old.erosion;
            }
            if second {
                new.obj.oeroded2 = old.obj.oeroded2;
            }
            if first || second {
                new.proofed = old.proofed;
            }
        }
        // keep chest/box traps and poisoned ammo if we may
        if old.trapped && new_otyp.is_some_and(is_box) {
            new.trapped = true;
        }
        if old.poisoned && poisonable {
            new.poisoned = true;
        }
    }

    /// Avoids abusing eggs laid by her: `otmp` is an egg of another kind that
    /// she laid, or a generic one.
    // C: zap.c poly_obj
    fn poly_laid_egg(&mut self, otmp: ItemId) {
        // first, turn into a generic egg
        if self.otyp(otmp) == Some(K::EGG) {
            self.kill_egg(otmp);
        } else {
            self.set_otyp(otmp, K::EGG);
        }
        self.put_corpsenm(otmp, None);
        self.arena.items[otmp].enchantment = 0;
        self.set_own_weight(otmp);
        // now change it into something laid by the hero
        for _ in 0..100 {
            let m = self.random_monster();
            let hatched = m.and_then(|m| self.can_be_hatched(m));
            if let Some(m) = hatched.filter(|&m| !self.dead_species(m, true)) {
                self.arena.items[otmp].enchantment = 1; // laid by hero
                let place = self.birthplace();
                self.set_corpsenm(otmp, Some(m), place); // also sets hatch timer
                return;
            }
        }
    }

    /// C `random_monster(rn2)`: any species, the unique ones too.
    // C: display.h random_monster
    fn random_monster(&mut self) -> Option<Mndx> {
        let m = self.rn2(M::all().count() as u32);
        self.species_index(M(m as u16))
    }

    /// C `kill_egg(egg)`: it does not hatch.
    // C: timeout.c kill_egg
    pub(crate) fn kill_egg(&mut self, egg: ItemId) {
        let body = ObjectTimerTarget::Active(egg);
        self.stop_object_timer(body, ObjectTimerKind::HatchEgg);
    }

    /// Turns crocodile corpses into shoes.
    // C: zap.c poly_obj
    fn poly_crocodile(&mut self, obj: ItemId, otmp: ItemId) {
        let species = self.species_of(obj).and_then(|d| d.id);
        if self.otyp(obj) != Some(K::CORPSE) || species != Some(M::CROCODILE) {
            return;
        }
        self.set_otyp(otmp, K::LOW_BOOTS);
        let new = &mut self.arena.items[otmp];
        new.enchantment = 0;
        new.erosion = 0;
        new.proofed = true;
        new.quantity = 1;
        if new.buc == Buc::Cursed {
            new.buc = Buc::Uncursed;
        }
    }

    /// What `poly_obj` does by the class of the new `otmp`.
    // C: zap.c poly_obj
    fn poly_adjusts(&mut self, obj: ItemId, otmp: ItemId) {
        match self.arena.items[otmp].class {
            ItemClass::Tool => match self.otyp(otmp) {
                Some(K::MAGIC_LAMP) => {
                    self.set_otyp(otmp, K::OIL_LAMP);
                    self.arena.items[otmp].obj.age = 1500; // "best" oil lamp possible
                }
                // degraded quality
                Some(K::MAGIC_MARKER) => self.arena.items[otmp].recharged = 1,
                _ => {}
            },
            ItemClass::Wand => {
                while matches!(self.otyp(otmp), Some(K::WAN_WISHING | K::WAN_POLYMORPH)) {
                    let otyp = self.rnd_class(K::WAN_LIGHT, K::WAN_LIGHTNING);
                    self.set_otyp(otmp, otyp);
                }
                // altering the object tends to degrade its quality
                if u32::from(self.arena.items[otmp].recharged) < self.rn2(7) {
                    self.arena.items[otmp].recharged += 1;
                }
            }
            ItemClass::Potion => {
                while self.otyp(otmp) == Some(K::POT_POLYMORPH) {
                    let otyp = self.rnd_class(K::POT_GAIN_ABILITY, K::POT_WATER);
                    self.set_otyp(otmp, otyp);
                }
                // oil uses obj->age field differently from other potions
                if [self.otyp(otmp), self.otyp(obj)].contains(&Some(K::POT_OIL)) {
                    self.fixup_oil(otmp, Some(obj));
                }
            }
            ItemClass::Spellbook => self.poly_book(obj, otmp),
            ItemClass::Gem => self.poly_gem(obj, otmp),
            _ => {}
        }
    }

    /// Non-blank books degrade.
    // C: zap.c poly_obj
    fn poly_book(&mut self, obj: ItemId, otmp: ItemId) {
        while self.otyp(otmp) == Some(K::SPE_POLYMORPH) {
            let otyp = self.rnd_class(K::SPE_DIG, K::SPE_BLANK_PAPER); // from bases[SPBOOK_CLASS]
            self.set_otyp(otmp, otyp);
        }
        if matches!(self.otyp(otmp), Some(K::SPE_BLANK_PAPER | K::SPE_NOVEL)) {
            return;
        }
        let studied = self.arena.items[obj].obj.spestudied + 1;
        self.arena.items[otmp].obj.spestudied = studied;
        if studied > MAX_SPELL_STUDY {
            self.set_otyp(otmp, K::SPE_BLANK_PAPER);
            // re-polymorphing this one as-is may or may not get something
            // non-blank
            self.arena.items[otmp].obj.spestudied = self.rn2(studied);
        }
    }

    // C: zap.c poly_obj
    fn poly_gem(&mut self, obj: ItemId, otmp: ItemId) {
        let mineral = |w: &Self, id| {
            w.otyp(id)
                .is_some_and(|k| w.oc_material(k) == Material::Mineral)
        };
        let quan = self.arena.items[otmp].quantity;
        if quan > self.rnd(4) && mineral(self, obj) && !mineral(self, otmp) {
            self.set_otyp(otmp, K::ROCK); // transmutation backfired
            self.arena.items[otmp].quantity = quan / 2; // some material has been lost
        }
    }

    /// C `replace_object(obj, otmp)`: `otmp` takes the place of `obj` in its
    /// list, and `obj` is on none.
    // C: mkobj.c replace_object
    pub(crate) fn replace_object(&mut self, obj: ItemId, otmp: ItemId) {
        let old = &self.arena.items[obj];
        let (place, link) = (old.location.clone(), old.link);
        self.obj_extract_self(obj);
        let new = &mut self.arena.items[otmp];
        new.location = place;
        new.link = link;
    }

    /// `poly_obj` of an object in her pack: what she wore she wears, if she
    /// can.
    // C: zap.c poly_obj
    fn poly_in_pack(&mut self, obj: ItemId, otmp: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        let old_wornmask = self.worn.owornmask(obj);
        self.replace_object(obj, otmp);
        self.freeinv_core(obj, events);
        self.addinv_core1(otmp, events);
        self.addinv_core2(otmp, events);
        if old_wornmask.bits() == 0 {
            return otmp;
        }
        let was_twohanded = self.bimanual(Some(obj));
        let was_twoweap = self.worn.twoweap;
        // wearslot() may give both hands for a ring
        let new_wornmask = match old_wornmask.intersects(WornMask::W_WEAPONS) {
            true => old_wornmask,
            false => WornMask(self.wearslot(otmp).0 & old_wornmask.0),
        };
        self.remove_worn_item(obj, true, events);
        // if the new form can be worn in the same slot, make it so
        let two_handed = self.bimanual(Some(otmp));
        if new_wornmask.intersects(WornMask::W_WEP) {
            if was_twohanded || !two_handed || self.worn.uarms.is_none() {
                self.setuwep(Some(otmp), events);
            }
            if was_twoweap && self.uwep().is_some() && !self.bimanual(self.uwep()) {
                self.set_twoweap(true);
            }
        } else if new_wornmask.intersects(WornMask::W_SWAPWEP) {
            if was_twohanded || !two_handed {
                self.set_uswapwep(Some(otmp));
            }
            if was_twoweap && self.uswapwep().is_some() {
                self.set_twoweap(true);
            }
        } else if new_wornmask.intersects(WornMask::W_QUIVER) {
            self.set_uquiver(Some(otmp));
        } else if new_wornmask.bits() != 0 {
            self.setworn_said(Some(otmp), new_wornmask, events);
            // an amulet that became one of change is used up as it is worn
            self.set_wear(Some(otmp), events);
            return self.wearmask_to_obj(new_wornmask).unwrap_or(otmp);
        }
        otmp
    }

    /// A boulder that came or went on the floor at `at`.
    // C: zap.c poly_obj
    fn poly_boulder(&mut self, obj: ItemId, otmp: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let boulder = |w: &Self, id| w.otyp(id) == Some(K::BOULDER);
        match (boulder(self, obj), boulder(self, otmp)) {
            (true, false) if !self.does_block(at) => self.unblock_point(at),
            (false, true) => {
                // a boulder does not lie in liquid
                if self.is_pool_or_lava(at) {
                    self.fracture_rock(otmp, events);
                }
                if self.does_block(at) {
                    self.block_point(at);
                }
            }
            _ => {}
        }
    }

    /// The keeper of the shop at `at` minds that his `obj` became `otmp`.
    // C: zap.c poly_obj
    fn poly_in_shop(&mut self, obj: ItemId, otmp: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        // if otmp is gone, billing for it was handled by useup()
        let here = self.arena.items.contains_key(otmp) && !self.obj_carried(otmp);
        if !(here || self.arena.items[obj].obj.unpaid) || !self.costly_spot(at) {
            return;
        }
        let rooms = self.in_rooms(at, SHOPBASE);
        let Some(shkp) = self.shop_keeper(rooms.first().copied().unwrap_or(0)) else {
            return;
        };
        let priced = !self.arena.items[obj].obj.no_charge
            || (self.has_contents(obj) && self.contained_cost(obj, shkp, 0, false, false) != 0);
        if !priced || !self.inhishop(shkp) {
            return;
        }
        let shk = self.shknam_cap(shkp);
        if !self.arena.actors[shkp].is_peaceful {
            let line = Messages::shk_gets_angry(&shk, true, self.locale);
            return self.norep(events, &line);
        }
        let (hero, his) = (self.hero_coord(), self.arena.actors[shkp].coord);
        let room = |w: &Self, c| w.in_rooms(c, 0).first().copied();
        let in_shop = self.hero_rooms.ushops[0] != 0;
        if in_shop && room(self, hero) == room(self, his) && !self.costly_spot(hero) {
            self.make_angry_shk(shkp, at, events);
        } else {
            say(events, &Messages::shk_gets_angry(&shk, false, self.locale));
            self.hot_pursuit(shkp, events);
        }
    }
}
