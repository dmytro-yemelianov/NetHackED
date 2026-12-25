//! A monster's armor: what it picks from its pack and puts on, and the armor
//! class that gives (C worn.c).

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, MSpeed};
use nethacked_core::ac::{ArmorSlot, AC_MAX};
use nethacked_data::mondata::{is_animal, mindless, nohands, slithy, verysmall};
use nethacked_data::monsters::{MonsterSize, MonsterSpeciesId as Pm};
use nethacked_data::{ItemKindId as K, Material, WornMask};
use nethacked_types::ItemClass;

use super::species::{cantweararm, has_horns, wrapping_allowed};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// The slots C's `m_dowear_type` fills with armor, and the `oc_armcat` of each.
fn slot_of(flag: WornMask) -> Option<ArmorSlot> {
    Some(match flag {
        WornMask::W_ARMU => ArmorSlot::Shirt,
        WornMask::W_ARMC => ArmorSlot::Cloak,
        WornMask::W_ARMH => ArmorSlot::Helmet,
        WornMask::W_ARMS => ArmorSlot::Shield,
        WornMask::W_ARMG => ArmorSlot::Gloves,
        WornMask::W_ARMF => ArmorSlot::Boots,
        WornMask::W_ARM => ArmorSlot::Suit,
        _ => return None,
    })
}

impl SimulationWorld {
    /// C `find_mac(mon)`: the armor class of `mon` with what it wears.
    // C: worn.c find_mac
    pub fn find_mac(&self, mon: ActorId) -> i32 {
        let m = &self.arena.actors[mon];
        let mut base = self.ruleset.monster_for_actor(m).map_or(m.ac, |d| d.ac);
        let mwflags = m.mon.misc_worn_check;
        for obj in self.minvent(mon) {
            if self.arena.items[obj].obj.owornmask & mwflags != 0 {
                if self.otyp(obj) == Some(K::AMULET_OF_GUARDING) {
                    base -= 2; // fixed amount, not impacted by erosion
                } else {
                    base -= self.arm_bonus_of(obj);
                }
                // since ARM_BONUS is positive, subtracting it increases AC
            }
        }
        // same cap as for hero
        if base.abs() > AC_MAX {
            base = base.signum() * AC_MAX;
        }
        base
    }

    /// C `which_armor(mon, flag)`: the object `mon` wears in the slot `flag`.
    // C: worn.c which_armor
    pub fn which_armor(&self, mon: ActorId, flag: WornMask) -> Option<ItemId> {
        if mon == self.player_id {
            return self.worn.slot(flag);
        }
        let worn = |id: &ItemId| self.arena.items[*id].obj.owornmask & flag.bits() != 0;
        self.minvent(mon).into_iter().find(worn)
    }

    /// C `m_dowear(mon, creation)`: `mon` puts on what is better than what it
    /// wears; `creation` makes it instant and silent.
    // C: worn.c m_dowear
    pub fn m_dowear(&mut self, mon: ActorId, creation: bool, events: &mut Vec<GameEvent>) {
        let rules = Arc::clone(&self.ruleset);
        let Some(data) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return;
        };
        // The restrictions here are the same as in dowear in do_wear.c except
        // for the additional one on intelligence.
        if verysmall(data) || nohands(data) || is_animal(data) {
            return;
        }
        // give mummies a chance to wear their wrappings and let skeletons wear
        // their initial armor
        let dressed = data.glyph == 'M' || data.id == Some(Pm::SKELETON); // S_MUMMY
        if mindless(data) && (!creation || !dressed) {
            return;
        }
        self.m_dowear_type(mon, WornMask::W_AMUL, creation, false, events);
        let can_wear_armor = !cantweararm(data); // for suit, cloak, shirt
                                                 // can't put on shirt if already wearing suit
        let suit = self.arena.actors[mon].mon.misc_worn_check & WornMask::W_ARM.bits() != 0;
        if can_wear_armor && !suit {
            self.m_dowear_type(mon, WornMask::W_ARMU, creation, false, events);
        }
        // treating small as a special case allows hobbits, gnomes, and kobolds
        // to wear all cloaks; large and huge allows giants and such to wear
        // mummy wrappings but not other cloaks
        if can_wear_armor || wrapping_allowed(data) {
            self.m_dowear_type(mon, WornMask::W_ARMC, creation, false, events);
        }
        self.m_dowear_type(mon, WornMask::W_ARMH, creation, false, events);
        // C: !MON_WEP(mon) || !bimanual(MON_WEP(mon))
        if !self.bimanual(self.arena.actors[mon].mon.mw) {
            self.m_dowear_type(mon, WornMask::W_ARMS, creation, false, events);
        }
        self.m_dowear_type(mon, WornMask::W_ARMG, creation, false, events);
        if !slithy(data) && data.glyph != 'C' {
            // S_CENTAUR
            self.m_dowear_type(mon, WornMask::W_ARMF, creation, false, events);
        }
        // small monsters that are allowed for player races (gnomes) can wear suits
        let race_exception = !can_wear_armor;
        self.m_dowear_type(mon, WornMask::W_ARM, creation, race_exception, events);
    }

    /// C `m_dowear_type(mon, flag, creation, racialexception)`: one slot.
    // C: worn.c m_dowear_type
    fn m_dowear_type(
        &mut self,
        mon: ActorId,
        flag: WornMask,
        creation: bool,
        racialexception: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors[mon].mon.mfrozen != 0 {
            return; // probably putting previous item on
        }
        // the name and the sight from before its visibility changes; nothing
        // is said of a new monster
        let before = (!creation).then(|| self.seen_before_wearing(mon));
        let old = self.which_armor(mon, flag);
        // no amulet better than life-saving or reflection
        let keeps = |old: ItemId| {
            let guarding = self.otyp(old) == Some(K::AMULET_OF_GUARDING);
            self.is_cursed(old) || (flag == WornMask::W_AMUL && !guarding)
        };
        if old.is_some_and(keeps) {
            return;
        }
        let best = self.best_armor(mon, flag, old, creation, racialexception);
        let Some(best) = best.filter(|_| best != old) else {
            return;
        };
        // same auto-cursing behavior as for hero
        let cursing = [K::HELM_OF_OPPOSITE_ALIGNMENT, K::DUNCE_CAP].map(Some);
        let autocurse = cursing.contains(&self.otyp(best)) && !self.is_cursed(best);
        // "(being worn)" is not to be in old's name
        let oldmask = old.map(|o| std::mem::take(&mut self.arena.items[o].obj.owornmask));
        if let Some(before) = &before {
            if before.sawmon {
                self.mon_puts_on(&before.mon, old, best, autocurse, events);
            }
            self.busy_wearing(mon, flag, old, best);
        }
        if let (Some(old), Some(oldmask)) = (old, oldmask) {
            self.took_off(mon, old, oldmask, creation, events);
        }
        self.arena.actors[mon].mon.misc_worn_check |= flag.bits();
        self.arena.items[best].obj.owornmask |= flag.bits();
        if autocurse {
            self.curse(best);
        }
        if self.artifact_light(best) && !self.arena.items[best].obj.lamplit {
            self.begin_burn(best, false, events);
            self.vision_recalc();
            if let Some(before) = &before {
                self.mon_armor_shines(mon, best, before, events);
            }
        }
        self.update_mon_extrinsics(mon, best, true, creation, events);
        if let Some(before) = &before {
            self.mon_vanished(mon, best, before, events);
        }
    }

    /// `old`, whose `owornmask` was `oldmask`, no longer gives `mon` anything.
    // C: part of m_dowear_type (worn.c)
    fn took_off(
        &mut self,
        mon: ActorId,
        old: ItemId,
        oldmask: u32,
        creation: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.update_mon_extrinsics(mon, old, false, creation, events);
        // owornmask was cleared above but artifact_light() expects it
        self.arena.items[old].obj.owornmask = oldmask;
        if self.arena.items[old].obj.lamplit && self.artifact_light(old) {
            self.end_burn(old, false);
        }
        self.arena.items[old].obj.owornmask = 0;
    }

    /// C's `m_delay`: `mon` is busy for what `old` takes to come off, `best`
    /// to go on, and the cloak over a suit or a shirt both ways.
    // C: part of m_dowear_type (worn.c)
    fn busy_wearing(&mut self, mon: ActorId, flag: WornMask, old: Option<ItemId>, best: ItemId) {
        let mut m_delay = 0;
        let cloak = self.arena.actors[mon].mon.misc_worn_check & WornMask::W_ARMC.bits() != 0;
        if (flag == WornMask::W_ARM || flag == WornMask::W_ARMU) && cloak {
            m_delay += 2;
        }
        m_delay += old.map_or(0, |o| self.oc_delay(o));
        m_delay += self.oc_delay(best);
        let m = &mut self.arena.actors[mon].mon;
        m.mfrozen = m_delay as u8;
        if m.mfrozen != 0 {
            m.mcanmove = false;
        }
    }

    /// The loop of C `m_dowear_type` over the pack: the best object for the
    /// slot `flag`, which may be `old`.
    // C: part of m_dowear_type (worn.c)
    fn best_armor(
        &self,
        mon: ActorId,
        flag: WornMask,
        old: Option<ItemId>,
        creation: bool,
        racialexception: bool,
    ) -> Option<ItemId> {
        let mut best = old;
        for obj in self.minvent(mon) {
            if flag == WornMask::W_AMUL {
                match self
                    .otyp(obj)
                    .filter(|_| self.oclass(obj) == Some(ItemClass::Amulet))
                {
                    // life-saving or reflection; use it
                    Some(K::AMULET_OF_LIFE_SAVING | K::AMULET_OF_REFLECTION) => return Some(obj),
                    // for 'best' to be non-Null, it must be an amulet of
                    // guarding, and other ones can't be any better
                    Some(K::AMULET_OF_GUARDING) => best = best.or(Some(obj)),
                    _ => {}
                }
                continue;
            }
            if !self.may_wear(mon, obj, flag, creation)
                || (racialexception && self.racial_exception(mon, obj) < 1)
                || self.arena.items[obj].obj.owornmask != 0
            {
                continue;
            }
            // the monster knows obj->spe, or it would keep switching forever
            // between two -2 caps
            let worth = |o: ItemId| self.arm_bonus_of(o) + self.extra_pref(mon, o);
            if best.is_some_and(|best| worth(best) >= worth(obj)) {
                continue;
            }
            best = Some(obj);
        }
        best
    }

    /// The switch of C `m_dowear_type`: `obj` goes in the slot `flag` and
    /// `mon` can and would wear it.
    // C: part of m_dowear_type (worn.c)
    fn may_wear(&self, mon: ActorId, obj: ItemId, flag: WornMask, creation: bool) -> bool {
        if slot_of(flag).is_none() || self.armcat(obj) != slot_of(flag) {
            return false;
        }
        let m = &self.arena.actors[mon];
        let Some(data) = self.ruleset.monster_for_actor(m) else {
            return false;
        };
        let otyp = self.otyp(obj);
        match flag {
            WornMask::W_ARMC => {
                let wrapping = otyp == Some(K::MUMMY_WRAPPING);
                // mummy wrapping is only cloak allowed when bigger than human
                if data.size > MonsterSize::Medium && !wrapping {
                    return false;
                }
                // avoid mummy wrapping if it will allow hero to see mon (unless
                // this is a new mummy). C: w_blocks(obj, W_ARMC) == INVIS
                let shows_it = m.mon.minvis && wrapping && !self.see_invisible();
                !shows_it || creation
            }
            WornMask::W_ARMH => {
                // changing alignment is not implemented for monsters; priests
                // and minions could change alignment but wouldn't want to
                let faithful = m.mon.ispriest || m.mon.isminion;
                if otyp == Some(K::HELM_OF_OPPOSITE_ALIGNMENT) && faithful {
                    return false;
                }
                // (flimsy exception matches polyself handling)
                !has_horns(data) || self.is_flimsy(obj)
            }
            _ => true,
        }
    }

    /// C `is_flimsy(otmp)`.
    // C: obj.h is_flimsy
    pub(crate) fn is_flimsy(&self, obj: ItemId) -> bool {
        self.material(obj) <= Material::Leather || self.otyp(obj) == Some(K::RUBBER_HOSE)
    }

    /// C `extra_pref(mon, obj)`: the bias towards armor with a benefit.
    // C: worn.c extra_pref
    fn extra_pref(&self, mon: ActorId, obj: ItemId) -> i32 {
        // currently only does speed boots
        let fast = self.arena.actors[mon].mon.permspeed == MSpeed::Fast;
        if self.otyp(obj) == Some(K::SPEED_BOOTS) && !fast {
            return 20;
        }
        0
    }

    /// C `racial_exception(mon, obj)`: 1 if the race may have the object
    /// against the normal rules, 0 if they apply.
    // C: worn.c racial_exception
    pub fn racial_exception(&self, mon: ActorId, obj: ItemId) -> i32 {
        // C: raceptr(mon); not modelled: the hero's race (do_wear.c's own call, M7)
        let ptr = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        // Acceptable Exceptions: allow hobbits to wear elven armor - LoTR
        let hobbit = ptr.is_some_and(|p| p.id == Some(Pm::HOBBIT));
        // C: is_elven_armor(obj)
        let elven = matches!(
            self.otyp(obj),
            Some(
                K::ELVEN_LEATHER_HELM
                    | K::ELVEN_MITHRIL_COAT
                    | K::ELVEN_CLOAK
                    | K::ELVEN_SHIELD
                    | K::ELVEN_BOOTS
            )
        );
        i32::from(hobbit && elven)
    }
}
