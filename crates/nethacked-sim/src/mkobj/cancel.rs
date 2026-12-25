//! What is left of a thing that was cancelled (zap.c `cancel_item`,
//! `blank_novel`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::is_rider;
use nethacked_data::{objclass, ItemKindId as K, WornMask};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::shk::{COST_CANCEL, COST_UNBLSS, COST_UNCURS};
use crate::weapon::is_weptool;
use crate::world::SimulationWorld;
use crate::{ObjectTimerKind, ObjectTimerTarget};

impl SimulationWorld {
    /// C `cancel_item(obj)`: the object's magic goes, wherever it is, and
    /// what it gave the hero who wears it.
    // not modelled: disp.botl, the status line is drawn every step (M8)
    // C: zap.c cancel_item
    pub(crate) fn cancel_item(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        if self.is_carried(obj) {
            self.cancel_worn(obj, otyp);
        }
        if self.is_cancellable(obj, otyp) {
            self.cancel_charge(obj, otyp, events);
            self.cancel_kind(obj, otyp, events);
        }
        self.cancel_revival(obj);
        self.buc_of_lit(obj, Self::unbless, events);
        self.buc_of_lit(obj, Self::uncurse, events);
    }

    /// The bonus of a worn ring, of the gauntlets and of the helm.
    // C: part of zap.c cancel_item
    fn cancel_worn(&mut self, obj: ItemId, otyp: K) {
        let spe = self.spe(obj);
        let worn = self.owornmask(obj);
        let on = |mask: WornMask| worn.0 & mask.0 != 0;
        let (ring, p) = (on(WornMask::W_RING), &mut self.progress);
        match otyp {
            K::RIN_GAIN_STRENGTH if ring => p.abon[Attr::Str.index()] -= spe,
            K::RIN_GAIN_CONSTITUTION if ring => p.abon[Attr::Con.index()] -= spe,
            K::RIN_ADORNMENT if ring => p.abon[Attr::Cha.index()] -= spe,
            K::RIN_INCREASE_ACCURACY if ring => p.uhitinc -= spe,
            K::RIN_INCREASE_DAMAGE if ring => p.udaminc -= spe,
            K::GAUNTLETS_OF_DEXTERITY if on(WornMask::W_ARMG) => {
                p.abon[Attr::Dex.index()] -= spe;
            }
            K::HELM_OF_BRILLIANCE if on(WornMask::W_ARMH) => {
                p.abon[Attr::Int.index()] -= spe;
                p.abon[Attr::Wis.index()] -= spe;
            }
            _ => {}
        }
    }

    /// Whether `cancel_item` has something to take from the object.
    // C: part of zap.c cancel_item
    fn is_cancellable(&self, obj: ItemId, otyp: K) -> bool {
        let item = &self.arena.items[obj];
        let weptool = self
            .weapon_obj(obj)
            .is_some_and(|o| is_weptool(o.class, o.skill));
        let enchanted = item.enchantment != 0
            && (matches!(item.class, ItemClass::Armor | ItemClass::Weapon) || weptool);
        objclass(otyp.obj_index()).magic
            || enchanted
            || matches!(otyp, K::POT_ACID | K::POT_SICKNESS)
            || (otyp == K::POT_WATER && item.buc != Buc::Uncursed)
            || otyp == K::SPE_NOVEL // not magic; cancels to blank spellbook
    }

    // C: part of zap.c cancel_item
    fn cancel_charge(&mut self, obj: ItemId, otyp: K, events: &mut Vec<GameEvent>) {
        let wand = self.arena.items[obj].class == ItemClass::Wand;
        let cancelled_spe = if wand || otyp == K::CRYSTAL_BALL {
            -1
        } else {
            0
        };
        // can't cancel cancellation; cancelling doesn't remove djinni
        let keeps = matches!(
            otyp,
            K::WAN_CANCELLATION | K::MAGIC_LAMP | K::CANDELABRUM_OF_INVOCATION
        );
        if self.arena.items[obj].enchantment != cancelled_spe && !keeps {
            self.costly_alteration(obj, COST_CANCEL, events);
            self.arena.items[obj].enchantment = cancelled_spe;
        }
    }

    /// The scroll, the book or the potion that the object becomes.
    // C: part of zap.c cancel_item
    fn cancel_kind(&mut self, obj: ItemId, otyp: K, events: &mut Vec<GameEvent>) {
        match self.arena.items[obj].class {
            ItemClass::Scroll => {
                self.costly_alteration(obj, COST_CANCEL, events);
                self.set_otyp(obj, K::SCR_BLANK_PAPER);
                self.arena.items[obj].enchantment = 0;
            }
            ItemClass::Spellbook
                if !matches!(otyp, K::SPE_CANCELLATION | K::SPE_BOOK_OF_THE_DEAD) =>
            {
                self.costly_alteration(obj, COST_CANCEL, events);
                self.set_otyp(obj, K::SPE_BLANK_PAPER);
                // cancelling a novel is more involved than a spellbook
                if otyp == K::SPE_NOVEL {
                    self.blank_novel(obj, events);
                }
            }
            ItemClass::Potion => {
                let cost = match self.arena.items[obj].buc {
                    _ if otyp != K::POT_WATER => COST_CANCEL,
                    Buc::Cursed => COST_UNCURS,
                    _ => COST_UNBLSS,
                };
                self.costly_alteration(obj, cost, events);
                if matches!(otyp, K::POT_SICKNESS | K::POT_SEE_INVISIBLE) {
                    // both are fruit juice with something in it
                    self.set_otyp(obj, K::POT_FRUIT_JUICE);
                } else {
                    self.set_otyp(obj, K::POT_WATER);
                    self.arena.items[obj].obj.odiluted = false; // same as any other water
                }
            }
            _ => {}
        }
    }

    /// Cancelling a troll's corpse prevents it from reviving on its own.
    // C: part of zap.c cancel_item
    fn cancel_revival(&mut self, obj: ItemId) {
        let rider = { self.corpsenm(obj) }.is_some_and(|m| is_rider(&self.ruleset.monsters[m]));
        if !self.arena.items[obj].is_corpse() || rider {
            return;
        }
        let target = ObjectTimerTarget::Active(obj);
        // C starts the new timer with the old one's deadline, not with the
        // turns that are left
        let timout = self.peek_timer(ObjectTimerKind::ReviveMonster, target);
        if timout != 0 {
            self.stop_object_timer(target, ObjectTimerKind::ReviveMonster);
            let _ = self.start_object_timer(target, ObjectTimerKind::RotCorpse, timout);
        }
    }

    /// C `blank_novel(obj)`: the title of what was a novel goes, and a blank
    /// book weighs more. The caller changed its type.
    // C: zap.c blank_novel
    #[allow(clippy::ptr_arg)] // one shape for every port of the C zap
    pub(crate) fn blank_novel(&mut self, obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.arena.items[obj].obj.oname = None;
        self.container_weight(obj);
    }
}
