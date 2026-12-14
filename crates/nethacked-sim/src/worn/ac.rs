//! The hero's armor class and magic cancellation from what is worn (C
//! do_wear.c `find_ac`, mhitu.c `magic_negation`).

use nethacked_arena::ItemId;
use nethacked_core::ac::{arm_bonus, armor_base_ac, AC_MAX};
use nethacked_data::props::intrinsic::INTRINSIC;
use nethacked_data::{ItemKindId as K, Prop, WornMask};

use crate::actions::equipment::resolve_item_def;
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
        // not modelled: a polymorphed form's mons[u.umonnum].ac (M7); every form is 10
        let mut uac = 10;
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

    /// C `magic_negation(&youmonst)`: the hero's magic cancellation, 0..=3.
    // C: mhitu.c magic_negation
    pub fn magic_negation(&self) -> u32 {
        let mut mc = 0;
        let mut via_amul = false;
        let gotprot = self.uprop(Prop::Protection).extrinsic != 0;
        // the hero's invent, as the worn slots: only worn armor and the amulet count
        for (_, id) in self.worn.armor() {
            let item = self.arena.items.get(id);
            let def = item.and_then(|i| resolve_item_def(i, &self.ruleset));
            let armpro = def
                .and_then(|d| d.armor.as_ref())
                .map_or(0, |a| a.magic_cancellation);
            mc = mc.max(armpro);
        }
        if self.worn.uamul.is_some() {
            via_amul = matches!(
                self.slot_otyp(WornMask::W_AMUL),
                Some((K::AMULET_OF_GUARDING, _))
            );
        }
        // not modelled: a monster's minvent, protects() and the high/aligned clerics and minions (M5b)
        if gotprot {
            mc += if via_amul { 2 } else { 1 };
            mc = mc.min(3);
        } else if mc < 1 {
            let hprot = self.uprop(Prop::Protection).intrinsic != 0;
            if (hprot && self.divine_protection > 0) || self.progress.uspellprot > 0 {
                mc = 1;
            }
        }
        mc
    }
}
