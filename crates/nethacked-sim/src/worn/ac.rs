//! The hero's armor class and the magic cancellation of the hero or a
//! monster from what is worn (C do_wear.c `find_ac`, mhitu.c `magic_negation`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::ac::{arm_bonus, armor_base_ac, AC_MAX};
use nethacked_data::mondata::is_minion;
use nethacked_data::props::intrinsic::INTRINSIC;
use nethacked_data::{item_skill_id, ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_types::ItemClass;

use crate::actions::equipment::resolve_item_def;
use crate::weapon::is_weptool;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `ARM_BONUS(obj)` (hack.h): the worn armor's `a_ac + spe` less its
    /// erosion (at most `a_ac`).
    pub(crate) fn arm_bonus_of(&self, id: ItemId) -> i32 {
        let Some(item) = self.arena.items.get(id) else {
            return 0;
        };
        let def = resolve_item_def(item, &self.ruleset);
        let a_ac = def
            .and_then(|d| d.armor.as_ref())
            .map_or_else(|| armor_base_ac(&item.name), |a| a.base_ac);
        arm_bonus(a_ac, i32::from(item.enchantment), self.greatest_erosion(id))
    }

    /// The `otyp` of the item in slot `mask`, with its `spe`.
    fn slot_otyp(&self, mask: WornMask) -> Option<(K, i32)> {
        let item = self.arena.items.get(self.worn.slot(mask)?)?;
        let otyp = resolve_item_def(item, &self.ruleset)?.id?;
        Some((otyp, i32::from(item.enchantment)))
    }

    /// C `find_ac`'s armor class (`u.uac`) without storing it.
    // C: do_wear.c find_ac
    pub fn compute_hero_ac(&self) -> i32 {
        // base armor class for the current form
        let mut uac = self.youmonst_data().map_or(10, |form| form.ac);
        let order = [
            WornMask::W_ARM,
            WornMask::W_ARMC,
            WornMask::W_ARMH,
            WornMask::W_ARMF,
            WornMask::W_ARMS,
            WornMask::W_ARMG,
            WornMask::W_ARMU,
        ];
        for mask in order {
            if let Some(id) = self.worn.slot(mask) {
                uac -= self.arm_bonus_of(id);
            }
        }
        for ring in [WornMask::W_RINGL, WornMask::W_RINGR] {
            if let Some((K::RIN_PROTECTION, spe)) = self.slot_otyp(ring) {
                uac -= spe;
            }
        }
        if let Some((K::AMULET_OF_GUARDING, _)) = self.slot_otyp(WornMask::W_AMUL) {
            uac -= 2;
        }
        if self.uprop(Prop::Protection).intrinsic & INTRINSIC != 0 {
            uac -= self.divine_protection as i32;
        }
        uac -= self.progress.uspellprot as i32;
        if uac.abs() > AC_MAX {
            uac = uac.signum() * AC_MAX;
        }
        uac
    }

    /// C `find_ac`: stores the armor class as `u.uac`.
    // C: do_wear.c find_ac
    pub fn find_ac(&mut self) {
        let uac = self.compute_hero_ac();
        if let Some(player) = self.arena.actors.get_mut(self.player_id) {
            player.ac = uac;
        }
        // not modelled: disp.botl, the status line is drawn every step (M3)
    }

    /// C `find_ac`, under the engine's older name.
    pub fn recompute_hero_ac(&mut self) {
        self.find_ac();
    }

    /// C `magic_negation(mon)`: the magic cancellation of the hero or of a
    /// monster, 0..=3: the best `a_can` of what it wears, one more for
    /// extrinsic Protection (two for an amulet of guarding), at least 1 for
    /// intrinsic Protection.
    // C: mhitu.c magic_negation
    pub fn magic_negation(&self, mon: ActorId) -> u32 {
        let is_you = mon == self.player_id;
        let data = if is_you {
            self.youmonst_data()
        } else {
            self.mon_data(mon)
        };
        let gotprot = if is_you {
            self.uprop(Prop::Protection).extrinsic != 0
        } else {
            data.is_some_and(|d| d.id == Some(M::HIGH_CLERIC)) // high priests' innate protection
        };
        let (mut mc, via_amul, gotprot) = self.mc_of_pack(mon, gotprot);
        if gotprot {
            mc += if via_amul { 2 } else { 1 };
            mc = mc.min(3);
        } else if mc < 1 {
            let hprot = self.uprop(Prop::Protection).intrinsic != 0;
            let yours = (hprot && self.divine_protection > 0) || self.progress.uspellprot > 0;
            let innate = data.is_some_and(|d| d.id == Some(M::ALIGNED_CLERIC) || is_minion(d));
            if (is_you && yours) || innate {
                mc = 1;
            }
        }
        mc
    }

    /// The loop of C `magic_negation` over `mon`'s pack (the hero's
    /// `invent`): the best `a_can` of its worn armor, whether its amulet is
    /// one of guarding, and `gotprot` once something it has protects it.
    fn mc_of_pack(&self, mon: ActorId, mut gotprot: bool) -> (u32, bool, bool) {
        let is_you = mon == self.player_id;
        let (mut mc, mut via_amul) = (0, false);
        for o in self.minvent(mon) {
            let worn = match is_you {
                true => self.worn.owornmask(o),
                false => WornMask(self.arena.items[o].obj.owornmask),
            };
            let def = resolve_item_def(&self.arena.items[o], &self.ruleset);
            if worn.intersects(WornMask::W_ARMOR) {
                let armpro = def.and_then(|d| d.armor.as_ref());
                mc = mc.max(armpro.map_or(0, |a| a.magic_cancellation));
            } else if worn.intersects(WornMask::W_AMUL) {
                via_amul = self.otyp(o) == Some(K::AMULET_OF_GUARDING);
            }
            if is_you || gotprot {
                continue;
            }
            // omit W_SWAPWEP+W_QUIVER; W_ART+W_ARTI are protects()'s
            let mut wearmask = WornMask::W_ARMOR | WornMask::W_ACCESSORY;
            let skill = def.and_then(|d| d.id).and_then(item_skill_id);
            let class = self.arena.items[o].class;
            if class == ItemClass::Weapon || is_weptool(class, skill) {
                wearmask = wearmask | WornMask::W_WEP;
            }
            if self.protects(o, worn.intersects(wearmask)) {
                gotprot = true;
            }
        }
        (mc, via_amul, gotprot)
    }

    /// C `protects(otmp, being_worn)`: a worn object whose `oc_oprop` is
    /// Protection.
    // C: artifact.c protects
    fn protects(&self, o: ItemId, being_worn: bool) -> bool {
        // not modelled: get_artifact's SPFX_PROTECT, the artifacts' powers (M7b)
        being_worn && self.oc_oprop(o) == Some(Prop::Protection)
    }
}
