//! C zap.c `destroy_items`, `maybe_destroy_item`, `destroyable`,
//! `u_adtyp_resistance_obj` and `inventory_resistance_check`: fire boils
//! potions and burns scrolls, cold freezes potions, shock blows up rings and
//! wands, in the hero's pack or a monster's.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::attack_tables::DESTROY_STRINGS;
use nethacked_data::{ItemKindId as K, Material, Prop, WornMask};
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::{Buc, DamageType, ItemClass};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `DMG_DESTROY_SCALE` (zap.c:5957): damage per object destroyed.
const DMG_DESTROY_SCALE: i32 = 5;
/// C `MAX_ITEMS_DESTROYED` (zap.c:5959).
const MAX_ITEMS_DESTROYED: i32 = 20;

/// What `maybe_destroy_item` works out for a stack (zap.c:5803-5885).
#[derive(Default)]
struct Ruin {
    quan: u32,
    dmg: i32,
    dindx: usize,
    xresist: bool,
    skip: bool,
    chargeit: bool,
}

impl SimulationWorld {
    /// C `u_adtyp_resistance_obj(dmgtyp)` (zap.c:5676): the percentage a worn
    /// or wielded resistance protects the pack with.
    // C: zap.c u_adtyp_resistance_obj
    pub(crate) fn u_adtyp_resistance_obj(&self, dmgtyp: DamageType) -> i32 {
        // C: zap.c adtyp_to_prop
        let prop = match dmgtyp {
            DamageType::Cold => Prop::ColdRes,
            DamageType::Fire => Prop::FireRes,
            DamageType::Elec => Prop::ShockRes,
            DamageType::Acid => Prop::AcidRes,
            DamageType::Disintegrate => Prop::DisintRes,
            _ => return 0,
        };
        let worn = WornMask::W_ARMOR | WornMask::W_ACCESSORY | WornMask::W_WEP | WornMask::W_ART;
        if self.uprop(prop).extrinsic & worn.bits() != 0 {
            return 99;
        }
        let cloak = self.otyp(self.worn.uarmc) == Some(K::DWARVISH_CLOAK);
        if cloak && matches!(dmgtyp, DamageType::Cold | DamageType::Fire) {
            return 90;
        }
        0
    }

    /// C `inventory_resistance_check(dmgtyp)` (zap.c:5710): 1 when what the
    /// hero wears saves the object this time.
    // C: zap.c inventory_resistance_check
    pub fn inventory_resistance_check(&mut self, dmgtyp: DamageType) -> i32 {
        let prob = self.u_adtyp_resistance_obj(dmgtyp);
        if prob == 0 {
            return 0;
        }
        i32::from(self.rn2(100) < prob as u32)
    }

    /// C `destroyable(obj, adtyp)` (zap.c:5613).
    // C: zap.c destroyable
    fn destroyable(&self, obj: ItemId, adtyp: DamageType) -> bool {
        let item = &self.arena.items[obj];
        // or not available for destroying
        if item.artifact_id.is_some() || (item.obj.in_use && item.quantity == 1) {
            return false;
        }
        let otyp = self.otyp(obj);
        let class = item.class;
        match adtyp {
            DamageType::Fire => {
                !matches!(otyp, Some(K::SCR_FIRE | K::SPE_FIREBALL))
                    && (otyp == Some(K::GLOB_OF_GREEN_SLIME)
                        || matches!(
                            class,
                            ItemClass::Potion | ItemClass::Scroll | ItemClass::Spellbook
                        ))
            }
            DamageType::Cold => class == ItemClass::Potion && otyp != Some(K::POT_OIL),
            DamageType::Elec => {
                matches!(class, ItemClass::Ring | ItemClass::Wand)
                    && !matches!(otyp, Some(K::RIN_SHOCK_RESISTANCE | K::WAN_LIGHTNING))
            }
            _ => false,
        }
    }

    /// C `destroy_items(mon, dmgtyp, dmg_in)` (zap.c:5965): one object in
    /// five points of damage, at most twenty, chosen at random among the
    /// stacks that can be destroyed; each goes to `maybe_destroy_item`, the
    /// ones that would drop the hero from the air or cure her last. Returns
    /// the damage the destroyed objects deal.
    // C: zap.c destroy_items
    pub fn destroy_items(
        &mut self,
        mon: ActorId,
        dmgtyp: DamageType,
        dmg_in: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let u_carry = mon == self.player_id;
        let mut limit = dmg_in / DMG_DESTROY_SCALE;
        if dmg_in % DMG_DESTROY_SCALE > self.rn2(DMG_DESTROY_SCALE as u32) as i32 {
            limit += 1;
        }
        limit = limit.min(MAX_ITEMS_DESTROYED);
        if limit < 1 {
            return 0;
        }
        let chain = if u_carry {
            self.invent()
        } else {
            self.minvent(mon)
        };
        self.clear_marks_of(&chain);
        let mut chosen: Vec<Option<(ItemId, u32, bool)>> = vec![None; limit as usize];
        let mut elig_stacks = 0;
        for obj in chain {
            if !self.destroyable(obj, dmgtyp) {
                continue;
            }
            let i = if elig_stacks < limit {
                elig_stacks
            } else {
                self.rn2(elig_stacks as u32) as i32
            };
            elig_stacks += 1;
            if i < 0 || i >= limit {
                continue;
            }
            let deferred = u_carry && self.destroy_last(obj);
            chosen[i as usize] = Some((obj, self.arena.items[obj].obj.o_id, deferred));
        }
        let mut dmg_out = 0;
        for defer in [false, true] {
            for slot in chosen.iter_mut().take(elig_stacks.min(limit) as usize) {
                // the object is still there, in the same pack
                let Some((obj, o_id, deferred)) = *slot else {
                    continue;
                };
                let here = self.arena.items.get(obj).is_some_and(|it| {
                    it.obj.o_id == o_id
                        && it.location == nethacked_arena::ItemLocation::CarriedBy(mon)
                });
                if here && deferred == defer {
                    dmg_out += self.maybe_destroy_item(mon, obj, dmgtyp, events);
                    *slot = None;
                }
            }
        }
        dmg_out
    }

    /// C's `bypass_objlist` clears the marks; `nxt_unbypassed_obj` then marks
    /// each object in turn, and the last clearing leaves the flag up.
    // C: part of zap.c destroy_items
    fn clear_marks_of(&mut self, chain: &[ItemId]) {
        for &obj in chain {
            self.arena.items[obj].obj.bypass = false;
            self.zapping.bypasses = true;
        }
    }

    /// C destroy_items (zap.c:6063-6071): a worn levitation or flying item,
    /// or the holy (unholy) water that cures her lycanthropy, goes last.
    fn destroy_last(&self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        let lift = item.obj.owornmask != 0
            && matches!(self.oc_oprop(obj), Some(Prop::Levitation | Prop::Flying));
        let water = self.otyp(obj) == Some(K::POT_WATER)
            && self.plight.ulycn.is_some()
            && match self.hero.upolyd() {
                true => item.buc == nethacked_types::Buc::Blessed,
                false => item.buc == nethacked_types::Buc::Cursed,
            };
        lift || water
    }

    /// C maybe_destroy_item (zap.c:5819-5885): what the damage does to `obj`.
    fn ruin_of(&mut self, carrier: ActorId, obj: ItemId, dmgtyp: DamageType) -> Ruin {
        let quan = self.arena.items[obj].quantity;
        let mut r = Ruin {
            quan,
            ..Ruin::default()
        };
        match dmgtyp {
            DamageType::Cold => r.dmg = self.rnd(4) as i32,
            DamageType::Fire => self.ruin_by_fire(carrier, obj, &mut r),
            DamageType::Elec => self.ruin_by_shock(carrier, obj, &mut r),
            _ => r.skip = true, // C: impossible()
        }
        r
    }

    /// C maybe_destroy_item's `AD_FIRE` (zap.c:5824-5859).
    fn ruin_by_fire(&mut self, carrier: ActorId, obj: ItemId, r: &mut Ruin) {
        let (otyp, class) = (self.otyp(obj), self.arena.items[obj].class);
        let resists = match carrier == self.player_id {
            true => self.fire_resistance(),
            false => self.resists_elem(carrier, Prop::FireRes),
        };
        r.xresist = class != ItemClass::Potion && otyp != Some(K::GLOB_OF_GREEN_SLIME) && resists;
        if otyp == Some(K::SPE_BOOK_OF_THE_DEAD) {
            (r.skip, r.quan) = (true, 0);
            return;
        }
        (r.dindx, r.dmg) = match class {
            ItemClass::Potion => (
                if otyp != Some(K::POT_OIL) { 1 } else { 2 },
                self.rnd(6) as i32,
            ),
            ItemClass::Scroll => (3, 1),
            ItemClass::Spellbook => (4, 1),
            // only GLOB_OF_GREEN_SLIME: boil and explode
            ItemClass::Food => (1, (self.arena.items[obj].weight as i32 + 19) / 20),
            _ => (0, 0),
        };
    }

    /// C maybe_destroy_item's `AD_ELEC` (zap.c:5860-5880): a ring under
    /// gloves that are not metal is safe; a charged one may only lose its charge.
    fn ruin_by_shock(&mut self, carrier: ActorId, obj: ItemId, r: &mut Ruin) {
        let (otyp, class) = (self.otyp(obj), self.arena.items[obj].class);
        let resists = match carrier == self.player_id {
            true => self.shock_resistance(),
            false => self.resists_elem(carrier, Prop::ShockRes),
        };
        r.xresist = class != ItemClass::Ring && resists;
        (r.dindx, r.dmg) = match class {
            ItemClass::Ring => {
                let worn_ring = self.arena.items[obj].obj.owornmask & WornMask::W_RING.bits() != 0;
                let metal = |w: &Self, g: ItemId| {
                    (Material::Iron..=Material::Mithril).contains(&w.material(g))
                };
                let gloves = self.worn.uarmg.filter(|g| !metal(self, *g));
                if (worn_ring && gloves.is_some()) || otyp == Some(K::RIN_SHOCK_RESISTANCE) {
                    r.skip = true;
                    return;
                } else if self.oc_charged(otyp) && self.rn2(3) != 0 {
                    r.chargeit = true;
                    return;
                }
                (5, 0)
            }
            ItemClass::Wand => (6, self.rnd(10) as i32),
            _ => (0, 0),
        };
    }

    /// C `maybe_destroy_item(carrier, obj, dmgtyp)` (zap.c:5798): each of the
    /// stack goes one time in three; the hero is hurt by what explodes.
    // C: zap.c maybe_destroy_item
    fn maybe_destroy_item(
        &mut self,
        carrier: ActorId,
        obj: ItemId,
        dmgtyp: DamageType,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let u_carry = carrier == self.player_id;
        let vis = !u_carry && self.canseemon(&self.arena.actors[carrier]);
        if u_carry && self.inventory_resistance_check(dmgtyp) != 0 {
            return 0;
        }
        let r = self.ruin_of(carrier, obj, dmgtyp);
        let book = dmgtyp == DamageType::Fire && self.otyp(obj) == Some(K::SPE_BOOK_OF_THE_DEAD);
        if book && if u_carry { !self.blind() } else { vis } {
            // not modelled: hcolor of a hallucinating hero (M8); distant_name's far look
            let name = self.xname_observe(obj);
            say(events, &Messages::glows_dark_red(&name, self.locale));
        }
        if r.chargeit {
            if u_carry {
                self.recharge(obj, Buc::Uncursed, events);
            }
            return r.dmg;
        } else if r.skip {
            return r.dmg;
        }
        // one of an `in_use` stack will be used up elsewhere
        let spared = i64::from(self.arena.items[obj].obj.in_use);
        let cnt = (0..i64::from(r.quan) - spared)
            .filter(|_| self.rn2(3) == 0)
            .count() as u32;
        if cnt == 0 {
            return 0;
        }
        if u_carry || vis {
            self.say_destroyed(obj, cnt, r.quan, r.dindx, events);
        }
        let osym = self.arena.items[obj].class;
        if u_carry {
            self.unwear_destroyed(obj, osym, dmgtyp, events);
        }
        for _ in 0..cnt {
            match u_carry {
                true => self.useup(obj),
                false => self.m_useup(carrier, obj, events),
            }
        }
        if r.dmg != 0 && !u_carry {
            return if r.xresist { 0 } else { r.dmg };
        } else if r.dmg != 0 {
            self.hurt_by_ruin(
                &r,
                cnt,
                osym == ItemClass::Food && dmgtyp == DamageType::Fire,
                events,
            );
        }
        r.dmg
    }

    /// C maybe_destroy_item (zap.c:5939-5950): what explodes hurts the hero.
    fn hurt_by_ruin(&mut self, r: &Ruin, cnt: u32, glob: bool, events: &mut Vec<GameEvent>) {
        if r.xresist {
            say(events, Messages::you_arent_hurt(self.locale));
            return;
        }
        let how = match glob {
            true => "exploding glob of slime",
            false => DESTROY_STRINGS[r.dindx][2],
        };
        let killer = if cnt == 1 {
            Killer::an(how)
        } else {
            Killer::by(makeplural(how))
        };
        self.losehp(r.dmg, killer, events);
        self.exercise(Attr::Str, false, events);
    }

    /// C maybe_destroy_item (zap.c:5903-5911): "Some of your potions boil and explode!"
    fn say_destroyed(
        &mut self,
        obj: ItemId,
        cnt: u32,
        quan: u32,
        dindx: usize,
        events: &mut Vec<GameEvent>,
    ) {
        let name = match cnt == 1 && quan == 1 {
            true => self.yname2_observe(obj),
            false => self.yname_observe(obj),
        };
        let how = DESTROY_STRINGS[dindx][usize::from(cnt > 1)];
        say(
            events,
            &Messages::items_destroyed(cnt, quan, &name, dindx, how, self.locale),
        );
    }

    /// C maybe_destroy_item (zap.c:5913-5928): the hero breathes the vapors,
    /// and what she wore leaves its slot.
    fn unwear_destroyed(
        &mut self,
        obj: ItemId,
        osym: ItemClass,
        dmgtyp: DamageType,
        events: &mut Vec<GameEvent>,
    ) {
        if osym == ItemClass::Potion && dmgtyp != DamageType::Cold && self.takes_vapors() {
            self.potionbreathe(obj, events);
        }
        let mask = self.arena.items[obj].obj.owornmask;
        if mask != 0 {
            match mask & WornMask::W_RING.bits() != 0 {
                true => self.ring_gone(obj, events),
                false => self.setnotworn_said(obj, events),
            }
        }
        if self.attack.current_wand == Some(obj) {
            self.attack.current_wand = None;
        }
    }
}
