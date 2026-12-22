//! What each class of monsters carries (C makemon.c `m_initinv`): one
//! function for each case of the switch, in C's order of draws.

use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_types::BranchId;

use super::outfit::Outfit;
use crate::ObjectTimerTarget;

impl Outfit<'_> {
    // C: makemon.c m_initinv, S_HUMAN
    pub(super) fn human_things(&mut self) {
        if mondata::is_mercenary(self.def) {
            self.uniform();
            self.rations();
        } else if self.is(M::SHOPKEEPER) {
            self.get(K::SKELETON_KEY);
            let goods = [
                K::WAN_MAGIC_MISSILE,
                K::POT_EXTRA_HEALING,
                K::POT_HEALING,
                K::WAN_STRIKING,
            ];
            let first = self.rn2(4) as usize;
            for kind in &goods[first..] {
                self.get(*kind);
            }
        } else if self.is_priest() {
            let cloak = if self.rn2(7) != 0 {
                K::ROBE
            } else {
                self.one_of(3, K::CLOAK_OF_PROTECTION, K::CLOAK_OF_MAGIC_RESISTANCE)
            };
            self.get(cloak);
            self.get(K::SMALL_SHIELD);
            let amount = self.w.rn1(10, 20) as u32;
            self.purse(amount);
        } else if self.represents_role("Monk") {
            self.get_one(11, K::ROBE, K::CLOAK_OF_MAGIC_RESISTANCE);
        }
    }

    /// The armor of a soldier, piece by piece until it approximates the
    /// armor class of the rank: each round asks how much is still missing.
    // C: makemon.c m_initinv, is_mercenary
    fn uniform(&mut self) {
        let mut mac = match self.def.id {
            Some(M::SOLDIER | M::WATCHMAN) => 3,
            Some(M::GUARD) => -1,
            Some(M::LIEUTENANT | M::WATCH_CAPTAIN) => -2,
            Some(M::CAPTAIN) => -3,
            _ => 0, // PM_SERGEANT
        };
        // round 1: give them body armor
        let body = if mac < -1 && self.rn2(5) != 0 {
            self.one_of(5, K::PLATE_MAIL, K::CRYSTAL_PLATE_MAIL)
        } else if mac < 3 && self.rn2(5) != 0 {
            self.one_of(3, K::SPLINT_MAIL, K::BANDED_MAIL)
        } else if self.rn2(5) != 0 {
            self.one_of(3, K::RING_MAIL, K::STUDDED_LEATHER_ARMOR)
        } else {
            K::LEATHER_ARMOR
        };
        mac += self.arms(body);
        // rounds 2 to 5: helmets, shields, boots, gloves or a cloak
        for (a, b) in [
            (K::HELMET, K::DENTED_POT),
            (K::SMALL_SHIELD, K::LARGE_SHIELD),
            (K::LOW_BOOTS, K::HIGH_BOOTS),
            (K::LEATHER_GLOVES, K::LEATHER_CLOAK),
        ] {
            if mac < 10 && self.rn2(3) != 0 {
                mac += self.arms(a);
            } else if mac < 10 && self.rn2(2) != 0 {
                mac += self.arms(b);
            }
        }
    }

    /// One piece of armor, and what it gives (C `ARM_BONUS`).
    // C: makemon.c m_initinv, add_ac
    fn arms(&mut self, otyp: K) -> i32 {
        let otmp = self.w.mongets(self.mon, otyp, self.events);
        otmp.map_or(0, |id| self.w.arm_bonus_of(id))
    }

    // C: makemon.c m_initinv, is_mercenary
    fn rations(&mut self) {
        match self.def.id {
            Some(M::WATCH_CAPTAIN) => {} // better weapon rather than extra gear here
            Some(M::WATCHMAN) => self.get_mostly(3, K::TIN_WHISTLE),
            Some(M::GUARD) => {
                // a shrill whistle is heard when the hero leaves a vault
                // while its guard is there: it is the cursed one
                let whistle = self.w.mksobj(K::TIN_WHISTLE, true, false);
                self.w.curse(whistle);
                self.take(whistle);
            }
            _ => {
                self.get_sometimes(3, K::K_RATION);
                self.get_sometimes(2, K::C_RATION);
                if !self.is(M::SOLDIER) {
                    self.get_sometimes(3, K::BUGLE);
                }
            }
        }
    }

    /// A minotaur's wand, or the gems of a giant.
    // C: makemon.c m_initinv, S_GIANT
    pub(super) fn giant_things(&mut self) {
        if self.is(M::MINOTAUR) {
            // not modelled: one made on the Plane of Earth always has it (M6c)
            self.get_sometimes(8, K::WAN_DIGGING);
        } else if mondata::is_giant(self.def) {
            let level = self.w.arena.actors[self.mon].level;
            for _ in 0..self.rn2(level / 2) {
                // up to LUCKSTONE - 1
                let gem = K::WORTHLESS_VIOLET_GLASS;
                let gem = self.w.rnd_class(K::DILITHIUM_CRYSTAL, gem);
                let gem = self.w.mksobj(gem, false, false);
                let quan = self.w.rn1(2, 3) as u32;
                self.w.arena.items[gem].quantity = quan;
                self.w.set_own_weight(gem);
                self.take(gem);
            }
        }
    }

    // C: makemon.c m_initinv, S_LICH
    pub(super) fn lich_things(&mut self) {
        if self.is(M::MASTER_LICH) && self.rn2(13) == 0 {
            self.get_one(7, K::ATHAME, K::WAN_NOTHING);
        } else if self.is(M::ARCH_LICH) && self.rn2(3) == 0 {
            let typ = self.one_of(3, K::ATHAME, K::QUARTERSTAFF);
            let artif = self.rn2(13) == 0;
            let otmp = self.w.mksobj(typ, true, artif);
            if self.w.arena.items[otmp].enchantment < 2 {
                self.w.arena.items[otmp].enchantment = self.w.rnd(3) as i8;
            }
            if self.rn2(4) == 0 {
                self.w.arena.items[otmp].proofed = true;
            }
            self.take(otmp);
        }
    }

    /// One time in twenty a quantum mechanic has the box with a cat in it.
    // C: makemon.c m_initinv, S_QUANTMECH
    pub(super) fn schroedingers_box(&mut self) {
        if self.rn2(20) != 0 || !self.is(M::QUANTUM_MECHANIC) {
            return;
        }
        let w = &mut *self.w;
        let place = w.birthplace();
        let cat = w.species_index(M::HOUSECAT);
        let bx = w.mksobj(K::LARGE_BOX, false, false);
        let corpse = w.mksobj(K::CORPSE, true, false);
        w.arena.items[bx].enchantment = 1; // flag for special SchroedingersBox
        w.set_corpsenm(corpse, cat, place);
        w.cancel_object_timers(ObjectTimerTarget::Active(corpse)); // it won't rot
        w.add_to_container(bx, corpse);
        w.set_own_weight(bx);
        self.take(bx);
    }

    /// Moved here from `m_initweap` because these don't have AT_WEAP.
    // C: makemon.c m_initinv, S_DEMON
    pub(super) fn demon_things(&mut self) {
        if self.is(M::ICE_DEVIL) {
            self.get_sometimes(4, K::SPEAR);
        } else if self.is(M::ASMODEUS) {
            self.get(K::WAN_COLD);
            self.get(K::WAN_FIRE);
        }
    }

    /// The candle of a gnome, more often in the Mines, lit in the dark.
    // not modelled: the candle that burns down (begin_burn's timer, M7)
    // C: makemon.c m_initinv, S_GNOME
    pub(super) fn gnome_candle(&mut self) {
        let mines = self.w.current_branch == BranchId::GnomishMines && self.w.in_mklev;
        if self.rn2(if mines { 20 } else { 60 }) != 0 {
            return;
        }
        let typ = self.one_of(4, K::TALLOW_CANDLE, K::WAX_CANDLE);
        let candle = self.w.mksobj(typ, true, false);
        self.w.arena.items[candle].quantity = 1;
        self.w.set_own_weight(candle);
        let at = self.w.arena.actors[self.mon].coord;
        if !self.take(candle) && !self.w.level.lit_at(at) {
            self.w.arena.items[candle].obj.lamplit = true;
        }
    }

    /// Something to save itself with, something to grow stronger with, and
    /// gold for those who like it.
    // C: makemon.c m_initinv
    pub(super) fn magic_and_gold(&mut self) {
        if self.beats(50) {
            if let Some(otyp) = self.w.rnd_defensive_item(self.mon) {
                self.get(otyp);
            }
        }
        if self.beats(100) {
            if let Some(otyp) = self.w.rnd_misc_item(self.mon) {
                self.get(otyp);
            }
        }
        let pack = self.w.arena.items_carried_by(self.mon);
        let has_gold = pack.iter().any(|i| self.w.otyp(*i) == Some(K::GOLD_PIECE));
        if mondata::likes_gold(self.def) && !has_gold && self.rn2(5) == 0 {
            let depth = self.w.hero_level_difficulty();
            let amount = self.w.d(depth as u32, if pack.is_empty() { 10 } else { 5 });
            self.purse(amount);
        }
    }
}
