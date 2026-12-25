//! An object's list price (`getprice`), what a shopkeeper offers for it
//! (`set_cost`) and what a use of an unpaid one costs (`cost_per_charge`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::unique_corpstat;
use nethacked_data::{ItemKindId as K, Material, Prop, RoleId};
use nethacked_types::{Buc, ItemClass, MAXULEV};

use super::scaled;
use crate::mgear::intrinsic_possible;
use crate::world::SimulationWorld;

/// The two real gems one of which a glass gem is priced as, from
/// `FIRST_GLASS_GEM` on (white, blue, red, yellowish brown, orange, yellow,
/// black, green, violet).
// C: shk.c get_cost
const PASSES_FOR: [[K; 2]; 9] = [
    [K::DIAMOND, K::OPAL],
    [K::SAPPHIRE, K::AQUAMARINE],
    [K::RUBY, K::JASPER],
    [K::AMBER, K::TOPAZ],
    [K::JACINTH, K::AGATE],
    [K::CITRINE, K::CHRYSOBERYL],
    [K::BLACK_OPAL, K::JET],
    [K::EMERALD, K::JADE],
    [K::AMETHYST, K::FLUORITE],
];

/// `corpsenm_price_adj`'s `icost[]`: what each intrinsic a corpse may give
/// adds to its price.
// C: shk.c corpsenm_price_adj
const ICOST: [(Prop, i64); 11] = [
    (Prop::FireRes, 2),
    (Prop::SleepRes, 3),
    (Prop::ColdRes, 2),
    (Prop::DisintRes, 5),
    (Prop::ShockRes, 4),
    (Prop::PoisonRes, 2),
    (Prop::AcidRes, 1),
    (Prop::StoneRes, 3),
    (Prop::Teleport, 2),
    (Prop::TeleportControl, 3),
    (Prop::Telepat, 5),
];

impl SimulationWorld {
    /// C `objects[otyp].oc_cost`.
    pub(crate) fn oc_cost(&self, otyp: Option<K>) -> i64 {
        let def = otyp.and_then(|k| self.ruleset.item_by_id(k));
        def.map_or(0, |d| i64::from(d.cost))
    }

    /// The type of `obj` while the hero does not know it (C
    /// `!obj->dknown || !objects[obj->otyp].oc_name_known`).
    pub(crate) fn unknown_type(&self, obj: ItemId) -> Option<K> {
        let otyp = self.otyp(obj)?;
        (!self.dknown(obj) || !self.oc_name_known(otyp)).then_some(otyp)
    }

    /// C `Role_if(PM_TOURIST) && u.ulevel < (MAXULEV / 2)`, or a visible
    /// shirt (`uarmu && !uarm && !uarmc`): the hero looks a tourist.
    // C: shk.c get_cost
    pub(crate) fn touristy(&self) -> bool {
        let shirt = self.worn_in(ArmorSlot::Shirt).is_some()
            && self.worn_in(ArmorSlot::Suit).is_none()
            && self.worn_in(ArmorSlot::Cloak).is_none();
        (self.role_is(RoleId::Tourist) && self.hero_level() < MAXULEV / 2) || shirt
    }

    /// What C charges for a glass gem the hero does not know: the price of a
    /// real one, the same for a whole game. C takes it from `ubirthday`,
    /// which the engine has not; its own number of a game is the seed.
    // C: shk.c get_cost
    pub(super) fn glass_price(&self, otyp: K) -> i64 {
        let first = K::WORTHLESS_WHITE_GLASS.obj_index().0;
        let row = otyp.obj_index().0.checked_sub(first);
        let Some(&[one, other]) = row.and_then(|r| PASSES_FOR.get(usize::from(r))) else {
            return 0; // impossible("bad glass gem %d?"): STRANGE_OBJECT
        };
        let n = u64::from(otyp.obj_index().c_otyp());
        let pseudorand = self.seed % n >= n / 2;
        self.oc_cost(Some(if pseudorand { one } else { other }))
    }

    /// C `arti_cost(otmp)`: an artifact's price in `artilist[]`, else 100
    /// times its type's.
    // C: artifact.c arti_cost
    pub(crate) fn arti_cost(&self, obj: ItemId) -> i64 {
        let item = &self.arena.items[obj];
        let art = item.artifact_id.as_deref();
        let Some(a) = art.and_then(|id| self.ruleset.artifacts.iter().find(|a| a.id == id)) else {
            return self.oc_cost(self.otyp(obj));
        };
        match self.oc_cost(Some(a.item)) {
            0 => 100 * self.oc_cost(Some(a.base)),
            cost => cost,
        }
    }

    /// C `getprice(obj, shk_buying)`: the list price of one of `obj`.
    // C: shk.c getprice
    pub(crate) fn getprice(&self, obj: ItemId, shk_buying: bool) -> i64 {
        let otyp = self.otyp(obj);
        let mut tmp = self.oc_cost(otyp);
        let item = &self.arena.items[obj];
        if item.artifact_id.is_some() {
            tmp = self.arti_cost(obj);
            if shk_buying {
                tmp /= 4;
            }
        }
        let spe = i64::from(item.enchantment);
        match item.class {
            ItemClass::Food => {
                tmp += self.corpsenm_price_adj(obj);
                // simpler hunger check, (2-4)*cost
                let uhs = self.u_uhs();
                if uhs >= 2 && !shk_buying {
                    tmp *= uhs;
                }
                if item.obj.oeaten != 0 {
                    tmp = 0;
                }
            }
            ItemClass::Wand if spe == -1 => tmp = 0,
            ItemClass::Potion if otyp == Some(K::POT_WATER) && item.buc == Buc::Uncursed => {
                tmp = 0;
            }
            ItemClass::Armor | ItemClass::Weapon if spe > 0 => tmp += 10 * spe,
            ItemClass::Tool if self.partly_used_candle(obj) => tmp /= 2,
            _ => {}
        }
        tmp
    }

    /// C `Is_candle(obj) && obj->age < 20L * objects[obj->otyp].oc_cost`.
    pub(crate) fn partly_used_candle(&self, obj: ItemId) -> bool {
        self.burnt_down(self.otyp(obj), self.arena.items[obj].obj.age)
    }

    /// A candle with less than its `full_burn_time` left.
    // C: part of `get_cost` (shk.c) and `doname_base` (objnam.c)
    pub(crate) fn burnt_down(&self, otyp: Option<K>, turns_left: i64) -> bool {
        let candle = matches!(otyp, Some(K::TALLOW_CANDLE | K::WAX_CANDLE));
        candle && turns_left < 20 * self.oc_cost(otyp)
    }

    /// C `corpsenm_price_adj(obj)`: what the monster of a tin, an egg or a
    /// corpse adds to its price.
    // C: shk.c corpsenm_price_adj
    pub(crate) fn corpsenm_price_adj(&self, obj: ItemId) -> i64 {
        let otyp = self.otyp(obj);
        if !matches!(otyp, Some(K::TIN | K::EGG | K::CORPSE)) {
            return 0;
        }
        let Some(ptr) = self
            .corpsenm(obj)
            .and_then(|m| self.ruleset.monsters.get(m))
        else {
            return 0;
        };
        let mut tmp = 1;
        for (trinsic, cost) in ICOST {
            if intrinsic_possible(trinsic, ptr) {
                tmp += cost;
            }
        }
        if unique_corpstat(ptr) {
            tmp += 50;
        }
        let mut val = ((i64::from(ptr.level) - 1) * 2).max(1);
        if otyp == Some(K::CORPSE) {
            val += (i64::from(ptr.corpse_nutrition) / 30).max(1);
        }
        val * tmp
    }

    /// C `set_cost(obj, shkp)`: what `shkp` offers for `obj`.
    // C: shk.c set_cost
    pub fn set_cost(&self, obj: ItemId, shkp: ActorId) -> i64 {
        let unit_price = self.getprice(obj, true);
        let (mut multiplier, mut divisor) = (1, 1);
        let mut tmp = self.get_pricing_units(obj) * unit_price;
        divisor *= if self.wears_dunce_cap() || self.touristy() {
            3
        } else {
            2
        };
        // shopkeeper may notice if the player isn't very knowledgeable -
        // especially when gem prices are concerned
        if let Some(otyp) = self.unknown_type(obj) {
            let m_id = i64::from(self.arena.actors[shkp].mon.m_id);
            let item = &self.arena.items[obj];
            if item.class == ItemClass::Gem {
                if matches!(self.oc_material(otyp), Material::Gemstone | Material::Glass) {
                    let first = i64::from(K::DILITHIUM_CRYSTAL.obj_index().0);
                    tmp = (i64::from(otyp.obj_index().0) - first) % (6 - m_id % 3);
                    tmp = (tmp + 3) * i64::from(item.quantity);
                    divisor = 1;
                }
            } else if tmp > 1 && m_id % 4 == 0 {
                multiplier *= 3;
                divisor *= 4;
            }
        }
        if tmp >= 1 {
            tmp = scaled(tmp, multiplier, divisor).max(1);
        }
        tmp
    }

    /// C `cost_per_charge(shkp, otmp, altusage)`: what one use of the unpaid
    /// `otmp` costs, more in all than buying it.
    // C: shk.c cost_per_charge
    pub(crate) fn cost_per_charge(
        &self,
        shkp: Option<ActorId>,
        otmp: ItemId,
        altusage: bool,
    ) -> i64 {
        let Some(shkp) = shkp.filter(|&m| self.inhishop(m)) else {
            return 0; // insurance
        };
        let mut tmp = self.get_cost(otmp, shkp);
        let otyp = self.otyp(otmp);
        let item = &self.arena.items[otmp];
        let instrument = otyp.is_some_and(|k| {
            (K::MAGIC_FLUTE.obj_index()..=K::DRUM_OF_EARTHQUAKE.obj_index())
                .contains(&k.obj_index())
        });
        match otyp {
            Some(K::MAGIC_LAMP) if !altusage => tmp = self.oc_cost(Some(K::OIL_LAMP)),
            Some(K::MAGIC_LAMP) => tmp += tmp / 3, // djinni is being released
            Some(K::MAGIC_MARKER) => tmp /= 2,
            Some(K::BAG_OF_TRICKS | K::HORN_OF_PLENTY) if !altusage => tmp /= 5,
            Some(K::BAG_OF_TRICKS | K::HORN_OF_PLENTY) => {}
            Some(K::CRYSTAL_BALL | K::OIL_LAMP | K::BRASS_LANTERN) if item.enchantment > 1 => {
                tmp /= 4;
            }
            Some(K::CRYSTAL_BALL | K::OIL_LAMP | K::BRASS_LANTERN) => {}
            _ if instrument || item.class == ItemClass::Wand => {
                if item.enchantment > 1 {
                    tmp /= 4;
                }
            }
            _ if item.class == ItemClass::Spellbook => tmp -= tmp / 5,
            Some(K::CAN_OF_GREASE | K::TINNING_KIT | K::EXPENSIVE_CAMERA) => tmp /= 10,
            Some(K::POT_OIL) => tmp /= 5,
            _ => {}
        }
        tmp
    }
}
