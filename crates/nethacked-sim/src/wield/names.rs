//! What the wielding and throwing lines read of an object: its view for
//! `xname` and `doname`, its inventory letter and its worn phrase for
//! `prinv` (C `objnam.c doname`, `invent.c prinv`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::objnam::{ObjView, Whose};
use nethacked_i18n::{Messages, WornPhrase};
use nethacked_types::{ItemClass, Skill};

use crate::invent::letters::GOLD_SYM;
use crate::trap::parts::Part;
use crate::weapon::{is_ammo, is_missile, is_weptool, WeaponObj};
use crate::world::SimulationWorld;

/// An object's naming facts, owned.
#[derive(Debug, Clone)]
pub(crate) struct Named {
    view: ObjView,
    whose: Whose,
}

impl Named {
    pub(crate) fn obj(&self) -> &ObjView {
        &self.view
    }

    /// Who has it, for "your" or "the" and for the verb.
    pub(crate) fn whose(&self) -> Whose {
        self.whose
    }
}

impl SimulationWorld {
    /// The naming facts of `id`: the object as the hero knows it once C's
    /// naming observed it.
    pub(crate) fn obj_name(&self, id: ItemId) -> Named {
        Named {
            view: self.obj_view(id),
            whose: self.whose(id),
        }
    }

    /// `obj_name` for a message whose C text calls `xname` (or `doname`, or a
    /// form built on them): the object is observed first, as `xname_flags`
    /// does (objnam.c:619-630).
    // C: objnam.c xname_flags
    pub(crate) fn obj_name_observe(&mut self, id: ItemId) -> Named {
        self.observe_for_name(id);
        self.obj_name(id)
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
            left: self.lefty(),
            twoweap: twoweap_primary,
            tethered: obj.otyp == Some(K::AKLYS),
            hand: self.body_part(self.player_id, Part::Hand),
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
                WornPhrase::OffHand {
                    left: !self.lefty(),
                    hand: self.body_part(self.player_id, Part::Hand),
                }
            } else {
                WornPhrase::Alternate
            }
        } else if mask.intersects(WornMask::W_QUIVER) {
            WornPhrase::Quiver(quiver_type(&obj))
        } else {
            WornPhrase::None
        }
    }

    /// C `prinv(prefix, obj, quan)`: the inventory line of `quan` of `id` (0:
    /// the whole stack), with `phrase` in place of its own (`None`: the slots
    /// it fills). A part is named as a stack of `quan`, its slot's phrase too,
    /// and tells the stack's total. `doname` observes the object.
    // not modelled: xprname's cost column (`currency`), for the cost that
    // only the lists of unpaid objects (`dounpaid`, `Iu`) give (M8)
    // C: invent.c prinv, xprname
    pub(crate) fn prinv(
        &mut self,
        prefix: Option<&str>,
        id: ItemId,
        phrase: Option<WornPhrase>,
        quan: u32,
    ) -> String {
        self.observe_for_name(id);
        let letter = self.inv_letter(id);
        let mut view = self.obj_view(id);
        let total = view.quan;
        if quan != 0 {
            view.quan = quan;
            if let Some(wep) = self.weapon_obj(id).filter(|_| self.uwep() == Some(id)) {
                view.worn = self.wep_phrase(&WeaponObj { quan, ..wep });
            }
        }
        if let Some(phrase) = phrase {
            view.worn = phrase;
        }
        let total = (view.quan < total).then_some(total);
        Messages::prinv(prefix, letter, &view, total, self.locale)
    }

    /// [`Self::prinv`] of `quan` coins of the purse, C's `$` stack.
    // C: invent.c prinv
    pub(crate) fn prinv_gold(&self, prefix: Option<&str>, quan: u32) -> String {
        let total = (quan < self.player_gold).then_some(self.player_gold);
        let view = self.gold_view(quan);
        Messages::prinv(prefix, GOLD_SYM, &view, total, self.locale)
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
