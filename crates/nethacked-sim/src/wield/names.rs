//! What the wielding and throwing lines read of an object: its name and
//! count for `xname`, its inventory letter and its worn phrase for
//! `prinv` (C `objnam.c doname`, `invent.c prinv`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::{Messages, ObjName, WornPhrase};
use nethacked_types::{ItemClass, Skill};

use crate::weapon::{is_ammo, is_missile, is_weptool, WeaponObj};
use crate::world::SimulationWorld;

/// An object's naming facts, owned.
#[derive(Debug, Clone, Default)]
pub(crate) struct Named {
    name: String,
    quan: u32,
    spe: Option<i32>,
}

impl Named {
    pub(crate) fn obj(&self) -> ObjName<'_> {
        ObjName {
            name: &self.name,
            quan: self.quan,
            spe: self.spe,
        }
    }
}

/// C's inventory letters: `a`-`z`, `A`-`Z`, then `#` (C `NOINVSYM`); the
/// engine's letter is the carried index.
fn invlet(index: usize) -> char {
    match index {
        0..=25 => (b'a' + index as u8) as char,
        26..=51 => (b'A' + (index - 26) as u8) as char,
        _ => '#',
    }
}

impl SimulationWorld {
    /// The naming facts of `id`: its name, count and, for a weapon, a
    /// weapon-tool or armor, its enchantment.
    pub(crate) fn obj_name(&self, id: ItemId) -> Named {
        let Some(item) = self.arena.items.get(id) else {
            return Named::default();
        };
        let tool = self
            .weapon_obj(id)
            .is_some_and(|o| is_weptool(o.class, o.skill));
        let shows_spe = matches!(item.class, ItemClass::Weapon | ItemClass::Armor) || tool;
        // C xname: a corpse is named by its species (corpse_xname)
        let name = match self.corpse_def(item) {
            Some(m) if item.corpse_species.is_some() => format!("{} corpse", m.name),
            _ => item.name.clone(),
        };
        Named {
            name,
            quan: item.quantity,
            spe: shows_spe.then_some(i32::from(item.enchantment)),
        }
    }

    /// C `killer_xname(obj)`: `xname` (a corpse by its species), with
    /// `an()` for one: "a cockatrice corpse". Not modelled: "the" for a
    /// unique or named object (artifacts, M7).
    // C: objnam.c killer_xname
    pub(crate) fn killer_xname(&self, id: ItemId) -> String {
        let named = self.obj_name(id);
        let o = named.obj();
        if o.quan == 1 {
            nethacked_i18n::an(o.name)
        } else {
            nethacked_i18n::makeplural(o.name)
        }
    }

    /// `doname`'s phrase for a wielded `obj` (objnam.c:1561-1606), as if
    /// it filled `W_WEP` (`ready_weapon` prints before `setuwep`).
    pub(crate) fn wep_phrase(&self, obj: &WeaponObj) -> WornPhrase {
        let twoweap_primary = Some(obj.id) == self.uwep() && self.worn().twoweap();
        let odd = if obj.class == ItemClass::Weapon {
            is_ammo(obj.class, obj.skill) || is_missile(obj.class, obj.skill)
        } else {
            !is_weptool(obj.class, obj.skill)
        };
        if (obj.quan != 1 || odd) && !twoweap_primary {
            return WornPhrase::Wielded;
        }
        WornPhrase::InHand {
            hands: obj.bimanual,
            twoweap: twoweap_primary,
            tethered: obj.otyp == Some(K::AKLYS),
        }
    }

    /// `doname`'s phrase for the slots `id` fills now.
    pub(crate) fn worn_phrase(&self, id: ItemId) -> WornPhrase {
        let mask = self.owornmask(id);
        let Some(obj) = self.weapon_obj(id) else {
            return WornPhrase::None;
        };
        if mask.intersects(WornMask::W_WEP) {
            self.wep_phrase(&obj)
        } else if mask.intersects(WornMask::W_SWAPWEP) {
            if self.worn().twoweap() {
                WornPhrase::LeftHand
            } else {
                WornPhrase::Alternate
            }
        } else if mask.intersects(WornMask::W_QUIVER) {
            WornPhrase::Quiver(quiver_type(&obj))
        } else {
            WornPhrase::None
        }
    }

    /// C `prinv(prefix, obj, 0)`: the inventory line of `id`, with `phrase`
    /// in place of its own (`None`: the slots it fills).
    pub(crate) fn prinv(
        &self,
        prefix: Option<&str>,
        id: ItemId,
        phrase: Option<WornPhrase>,
    ) -> String {
        let carried = self.arena.items_carried_by(self.player_id);
        let letter = carried.iter().position(|c| *c == id).map_or('#', invlet);
        let phrase = phrase.unwrap_or_else(|| self.worn_phrase(id));
        let named = self.obj_name(id);
        Messages::prinv(prefix, letter, named.obj(), phrase, self.locale)
    }
}

/// `doname`'s quiver phrase (objnam.c:1621-1640): 1 "in quiver" for bow
/// ammunition, 2 "in quiver pouch" for other ammunition and small
/// things, 3 "at the ready".
fn quiver_type(obj: &WeaponObj) -> u8 {
    match obj.class {
        ItemClass::Weapon if !is_ammo(obj.class, obj.skill) => 3,
        ItemClass::Weapon if obj.skill != Some((Skill::Bow, true)) => 2,
        ItemClass::Weapon => 1,
        ItemClass::Ring | ItemClass::Amulet | ItemClass::Wand | ItemClass::Coin => 2,
        ItemClass::Gem => 2,
        _ => 3,
    }
}
