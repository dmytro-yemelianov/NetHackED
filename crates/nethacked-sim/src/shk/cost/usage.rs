//! The fee for a use of an unpaid object (C shk.c `check_unpaid_usage`),
//! on the shopkeeper's `debit`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, UsageFee};
use nethacked_types::ItemClass;

use crate::actions::wand::ports::UnpaidUsage;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `muteshk(shkp)` (shk.c:58): helpless, or a shopkeeper who makes
    /// an animal's noise.
    // C: shk.c muteshk
    pub(crate) fn muteshk(&self, shkp: ActorId) -> bool {
        self.mon_helpless(shkp) || self.mdat(shkp).is_some_and(|d| d.msound.is_animal_noise())
    }

    /// The shopkeeper of the hero's shop who charges for a use of the
    /// unpaid `otmp` (C `check_unpaid_usage`'s first tests).
    // C: shk.c check_unpaid_usage
    fn usage_shk(&mut self, otmp: ItemId) -> Option<ActorId> {
        let item = &self.arena.items[otmp];
        let ushops = self.hero_rooms.ushops[0];
        let spent = item.enchantment <= 0 && self.oc_charged(self.otyp(otmp));
        if !item.obj.unpaid || ushops == 0 || spent {
            return None;
        }
        self.shop_keeper(ushops).filter(|&m| self.inhishop(m))
    }

    /// C `check_unpaid_usage(otmp, altusage)`: a use of the unpaid `otmp`
    /// costs `cost_per_charge`, said by the shopkeeper and added to his
    /// `debit`.
    // C: shk.c check_unpaid_usage
    pub fn check_unpaid_usage(
        &mut self,
        otmp: ItemId,
        altusage: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(shkp) = self.usage_shk(otmp) else {
            return;
        };
        let tmp = self.cost_per_charge(Some(shkp), otmp, altusage);
        if tmp == 0 {
            return;
        }
        let otyp = self.otyp(otmp);
        let line = if self.arena.items[otmp].class == ItemClass::Spellbook {
            let cad = self.cad(false);
            let shown = self.rn2(2) != 0;
            let additional = self.eshk(shkp).is_some_and(|e| e.debit > 0);
            UsageFee::Library {
                cad: shown.then_some(cad),
                additional,
            }
        } else if otyp == Some(K::POT_OIL) {
            UsageFee::FuelTax
        } else if altusage && matches!(otyp, Some(K::BAG_OF_TRICKS | K::HORN_OF_PLENTY)) {
            let mut arg1 = None;
            if self.rn2(3) == 0 {
                arg1 = Some(false);
            }
            if self.rn2(3) == 0 {
                arg1 = Some(true);
            }
            UsageFee::Emptying(arg1)
        } else {
            let hey = self.rn2(3) == 0;
            let ahem = self.rn2(3) == 0;
            UsageFee::Usage { hey, ahem }
        };
        if !self.deaf() && !self.muteshk(shkp) {
            let unit = self.currency(tmp);
            say(events, &Messages::usage_fee(line, tmp, &unit, self.locale));
            self.exercise(Attr::Wis, true, events); // you just got info
        }
        if let Some(e) = self.arena.actors[shkp].mon.eshk.as_mut() {
            e.debit += tmp;
        }
    }

    /// The usage fee of each unpaid wand the hero carries, for the zap's
    /// own `check_unpaid_usage` (actions/wand/usage_fee.rs), which runs
    /// without the world.
    // C: shk.c check_unpaid_usage
    pub(crate) fn wand_usages(&mut self) -> Vec<(ItemId, UnpaidUsage)> {
        let wands = self.invent();
        let wands = wands
            .into_iter()
            .filter(|&id| self.arena.items[id].class == ItemClass::Wand);
        let mut out = Vec::new();
        for wand in wands.collect::<Vec<_>>() {
            let Some(shopkeeper) = self.usage_shk(wand) else {
                continue;
            };
            out.push((
                wand,
                UnpaidUsage {
                    shopkeeper,
                    fee: self.cost_per_charge(Some(shopkeeper), wand, false),
                    speaks: !self.deaf() && !self.muteshk(shopkeeper),
                },
            ));
        }
        out
    }
}
