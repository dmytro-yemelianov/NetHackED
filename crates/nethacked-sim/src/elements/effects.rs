//! What the handlers of the elements share: mon.c `golemeffects`, do_wear.c
//! `some_armor` and zap.c `drain_item`.

use nethacked_arena::{ActorId, ItemId, MSpeed};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::{item_skill_id, ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{DamageType, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `golemeffects(mon, damtype, dam)` (mon.c:5680): fire, cold and
    /// shock slow or heal a flesh or an iron golem.
    // C: mon.c golemeffects
    pub(crate) fn golemeffects(
        &mut self,
        mon: ActorId,
        damtype: DamageType,
        dam: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let species = self.mdat(mon).and_then(|d| d.id);
        let (heal, slow) = match (species, damtype) {
            (Some(Pm::FLESH_GOLEM), DamageType::Elec) => ((dam + 5) / 6, false),
            (Some(Pm::FLESH_GOLEM), DamageType::Fire | DamageType::Cold) => (0, true),
            (Some(Pm::IRON_GOLEM), DamageType::Elec) => (0, true),
            (Some(Pm::IRON_GOLEM), DamageType::Fire) => (dam, false),
            _ => return,
        };
        if slow && self.arena.actors[mon].mon.mspeed != MSpeed::Slow {
            self.mon_adjust_speed(mon, -1, None, events);
        }
        if heal != 0 && self.healmon(mon, heal, 0) != 0 {
            let at = self.arena.actors[mon].coord;
            if self.cansee(at) {
                let view = self.monster_view(mon);
                say(events, &Messages::seems_healthier(&view, self.locale));
            }
        }
    }

    /// C `some_armor(victim)` (do_wear.c:2630): the outermost body armor, or
    /// now and then a helmet, gloves, boots or shield instead.
    // C: do_wear.c some_armor
    pub(crate) fn some_armor(&mut self, victim: ActorId) -> Option<ItemId> {
        let mut otmph = [WornMask::W_ARMC, WornMask::W_ARM, WornMask::W_ARMU]
            .into_iter()
            .find_map(|m| self.which_armor(victim, m));
        for mask in [
            WornMask::W_ARMH,
            WornMask::W_ARMG,
            WornMask::W_ARMF,
            WornMask::W_ARMS,
        ] {
            let otmp = self.which_armor(victim, mask);
            if otmp.is_some() && (otmph.is_none() || self.rn2(4) == 0) {
                otmph = otmp;
            }
        }
        otmph
    }

    /// C `drain_item(obj, by_you)` (zap.c:1382): a charged or enchanted
    /// object loses one point, and what the hero wears with it.
    // C: zap.c drain_item
    pub fn drain_item(
        &mut self,
        obj: Option<ItemId>,
        by_you: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(obj) = obj else { return false };
        let otyp = self.otyp(obj);
        let item = &self.arena.items[obj];
        let charged_kind = self.oc_charged(otyp)
            || matches!(item.class, ItemClass::Weapon | ItemClass::Armor)
            || is_weptool(item.class, otyp.and_then(item_skill_id));
        if !charged_kind || item.enchantment <= 0 {
            return false;
        }
        if self.defends(DamageType::DrainLife, obj)
            || self.defends_when_carried(DamageType::DrainLife, obj)
            || self.obj_resists(obj, 10, 90)
        {
            return false;
        }
        // Charge for the cost of the object
        if by_you {
            self.costly_alteration(obj, crate::shk::COST_DRAIN, events);
        }
        self.arena.items[obj].enchantment -= 1;
        let mask = self.arena.items[obj].obj.owornmask;
        let ring = mask & WornMask::W_RING.bits() != 0
            && (self.worn.uleft == Some(obj) || self.worn.uright == Some(obj));
        let abon = |w: &mut Self, a: Attr| w.progress.abon[a.index()] -= 1;
        match otyp {
            Some(K::RIN_GAIN_STRENGTH) if ring => abon(self, Attr::Str),
            Some(K::RIN_GAIN_CONSTITUTION) if ring => abon(self, Attr::Con),
            Some(K::RIN_ADORNMENT) if ring => abon(self, Attr::Cha),
            Some(K::RIN_INCREASE_ACCURACY) if ring => self.progress.uhitinc -= 1,
            Some(K::RIN_INCREASE_DAMAGE) if ring => self.progress.udaminc -= 1,
            Some(K::HELM_OF_BRILLIANCE) if self.worn.uarmh == Some(obj) => {
                abon(self, Attr::Int);
                abon(self, Attr::Wis);
            }
            Some(K::GAUNTLETS_OF_DEXTERITY) if self.worn.uarmg == Some(obj) => {
                abon(self, Attr::Dex);
            }
            // RIN_PROTECTION: u.uac waits for the move loop's find_ac, as for
            // armor (zap.c:1430-1433)
            _ => {}
        }
        // not modelled: bot() and update_inventory, frontends draw every step (M3)
        true
    }
}
