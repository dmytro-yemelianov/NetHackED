//! The hero's worn and wielded things: C's slots `uarm` .. `uquiver` and
//! `u.twoweap` (worn.c `worn[]`), kept by `setworn` and `setnotworn` with the
//! extrinsic properties they confer, `welded`, and the armor class and magic
//! cancellation they give (C `find_ac`, `magic_negation`). The weapons code
//! reads and sets them only through these accessors.

use nethacked_arena::{ItemId, ItemLocation, ItemRecord, ItemStorage};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{item_skill_id, ItemDef, ItemKindId as K, Prop, RoleId, Ruleset, WornMask};
use nethacked_types::ItemClass;
use serde::{Deserialize, Serialize};

use crate::actions::equipment::{resolve_item_def, Dressing};
use crate::props::HeroProps;
use crate::world::SimulationWorld;

mod ac;
mod access;
mod artifact;
mod slot;
mod takeoff;

pub(crate) use takeoff::Takeoff;

/// C's worn slots (worn.c `worn[]`; the ball and chain are not modelled),
/// `u.twoweap`, and the armor being put on or taken off.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Worn {
    pub(crate) uarm: Option<ItemId>,
    /// C `uskin`: dragon scales merged into a polymorphed hero's skin; no
    /// slot of `worn[]`, so they confer nothing through `setworn`.
    // C: decl.h:96
    pub(crate) uskin: Option<ItemId>,
    pub(crate) uarmc: Option<ItemId>,
    pub(crate) uarmh: Option<ItemId>,
    pub(crate) uarms: Option<ItemId>,
    pub(crate) uarmg: Option<ItemId>,
    pub(crate) uarmf: Option<ItemId>,
    pub(crate) uarmu: Option<ItemId>,
    pub(crate) uleft: Option<ItemId>,
    pub(crate) uright: Option<ItemId>,
    pub(crate) uwep: Option<ItemId>,
    pub(crate) uswapwep: Option<ItemId>,
    pub(crate) uquiver: Option<ItemId>,
    pub(crate) uamul: Option<ItemId>,
    pub(crate) ublindf: Option<ItemId>,
    /// C `uball` (`W_BALL`) and `uchain` (`W_CHAIN`): the punished hero's.
    pub(crate) uball: Option<ItemId>,
    pub(crate) uchain: Option<ItemId>,
    /// C `u.twoweap`.
    pub(crate) twoweap: bool,
    /// The armor whose `oc_delay` runs (C `afternmv` set to `Armor_on`,
    /// `Armor_off` and the like).
    pub(crate) dressing: Option<Dressing>,
    /// C `svc.context.takeoff`.
    pub(crate) takeoff: Takeoff,
}

/// C `worn[]`'s masks, in its order.
const SLOTS: [WornMask; 16] = [
    WornMask::W_ARM,
    WornMask::W_ARMC,
    WornMask::W_ARMH,
    WornMask::W_ARMS,
    WornMask::W_ARMG,
    WornMask::W_ARMF,
    WornMask::W_ARMU,
    WornMask::W_RINGL,
    WornMask::W_RINGR,
    WornMask::W_WEP,
    WornMask::W_SWAPWEP,
    WornMask::W_QUIVER,
    WornMask::W_AMUL,
    WornMask::W_TOOL,
    WornMask::W_BALL,
    WornMask::W_CHAIN,
];

/// Every slot of `worn[]`: `setworn(None, ALL_WORN)` empties them all.
pub const ALL_WORN: WornMask = WornMask(
    WornMask::W_ARMOR.0
        | WornMask::W_WEAPONS.0
        | WornMask::W_ACCESSORY.0
        | WornMask::W_BALL.0
        | WornMask::W_CHAIN.0,
);

/// The `W_ARM*` mask of an armor category (C `oc_armcat` to `wearslot`).
pub fn armor_mask(slot: ArmorSlot) -> WornMask {
    match slot {
        ArmorSlot::Suit => WornMask::W_ARM,
        ArmorSlot::Cloak => WornMask::W_ARMC,
        ArmorSlot::Helmet => WornMask::W_ARMH,
        ArmorSlot::Shield => WornMask::W_ARMS,
        ArmorSlot::Gloves => WornMask::W_ARMG,
        ArmorSlot::Boots => WornMask::W_ARMF,
        ArmorSlot::Shirt => WornMask::W_ARMU,
    }
}

impl Worn {
    /// The object in `worn[]`'s slot `mask` (one bit).
    pub fn slot(&self, mask: WornMask) -> Option<ItemId> {
        match mask {
            WornMask::W_ARM => self.uarm,
            WornMask::W_ARMC => self.uarmc,
            WornMask::W_ARMH => self.uarmh,
            WornMask::W_ARMS => self.uarms,
            WornMask::W_ARMG => self.uarmg,
            WornMask::W_ARMF => self.uarmf,
            WornMask::W_ARMU => self.uarmu,
            WornMask::W_RINGL => self.uleft,
            WornMask::W_RINGR => self.uright,
            WornMask::W_WEP => self.uwep,
            WornMask::W_SWAPWEP => self.uswapwep,
            WornMask::W_QUIVER => self.uquiver,
            WornMask::W_AMUL => self.uamul,
            WornMask::W_TOOL => self.ublindf,
            WornMask::W_BALL => self.uball,
            WornMask::W_CHAIN => self.uchain,
            _ => None,
        }
    }

    fn slot_mut(&mut self, mask: WornMask) -> &mut Option<ItemId> {
        match mask {
            WornMask::W_ARM => &mut self.uarm,
            WornMask::W_ARMC => &mut self.uarmc,
            WornMask::W_ARMH => &mut self.uarmh,
            WornMask::W_ARMS => &mut self.uarms,
            WornMask::W_ARMG => &mut self.uarmg,
            WornMask::W_ARMF => &mut self.uarmf,
            WornMask::W_ARMU => &mut self.uarmu,
            WornMask::W_RINGL => &mut self.uleft,
            WornMask::W_RINGR => &mut self.uright,
            WornMask::W_WEP => &mut self.uwep,
            WornMask::W_SWAPWEP => &mut self.uswapwep,
            WornMask::W_QUIVER => &mut self.uquiver,
            WornMask::W_AMUL => &mut self.uamul,
            WornMask::W_BALL => &mut self.uball,
            WornMask::W_CHAIN => &mut self.uchain,
            _ => &mut self.ublindf,
        }
    }

    /// C `obj->owornmask`: the masks of every slot `id` fills.
    pub fn owornmask(&self, id: ItemId) -> WornMask {
        let bits = SLOTS
            .iter()
            .filter(|m| self.slot(**m) == Some(id))
            .fold(0, |b, m| b | m.bits());
        // embedded scales owornmask is W_ARM|I_SPECIAL
        let bits = match self.uskin == Some(id) {
            true => bits | WornMask::W_ARM.bits(),
            false => bits,
        };
        WornMask(bits)
    }

    /// The armor worn in `slot`.
    pub fn worn_in(&self, slot: ArmorSlot) -> Option<ItemId> {
        self.slot(armor_mask(slot))
    }

    /// The filled armor slots, in `worn[]`'s order.
    pub fn armor(&self) -> impl Iterator<Item = (WornMask, ItemId)> + '_ {
        SLOTS[..7]
            .iter()
            .filter_map(|m| self.slot(*m).map(|id| (*m, id)))
    }

    /// C `u.twoweap`.
    pub fn twoweap(&self) -> bool {
        self.twoweap
    }

    /// The armor being put on or taken off.
    pub fn dressing(&self) -> Option<&Dressing> {
        self.dressing.as_ref()
    }

    /// C `set_twoweap`.
    // C: wield.c set_twoweap
    pub(crate) fn set_twoweap(&mut self, on_off: bool) {
        if on_off != self.twoweap {
            self.twoweap = on_off;
            // not modelled: flags.weaponstatus's disp.botl, the status line is drawn every step (M3)
        }
    }
}

/// What `setworn` and `setnotworn` read and change, borrowed apart so that a
/// caller holding the world's fields split can use them.
pub(crate) struct WornParts<'a> {
    pub(crate) worn: &'a mut Worn,
    pub(crate) props: &'a mut HeroProps,
    pub(crate) items: &'a ItemStorage,
    pub(crate) rules: &'a Ruleset,
    /// C `Role_if(PM_WIZARD)`, for `w_blocks`.
    pub(crate) wizard: bool,
}

fn def_of<'a>(items: &ItemStorage, rules: &'a Ruleset, id: ItemId) -> Option<&'a ItemDef> {
    items.get(id).and_then(|item| resolve_item_def(item, rules))
}

/// C `is_weptool(o)`.
fn is_weptool(item: &ItemRecord, def: Option<&ItemDef>) -> bool {
    item.class == ItemClass::Tool && def.and_then(|d| d.id).and_then(item_skill_id).is_some()
}

/// The slots that confer nothing (C's `W_SWAPWEP | W_QUIVER` in `setworn`).
const NOT_CONFERRED: u32 = WornMask::W_SWAPWEP.0 | WornMask::W_QUIVER.0;

fn clear(word: &mut u32, mask: WornMask) {
    *word &= !mask.bits();
}

impl WornParts<'_> {
    /// C `objects[obj->otyp].oc_oprop`.
    fn oprop(&self, id: ItemId) -> Option<Prop> {
        def_of(self.items, self.rules, id).and_then(|d| d.oprop)
    }

    /// C `w_blocks(o, m)`: the property a worn item blocks.
    // C: worn.c w_blocks
    fn w_blocks(&self, id: ItemId, m: WornMask) -> Option<Prop> {
        let otyp = def_of(self.items, self.rules, id).and_then(|d| d.id);
        let eyes = self.items.get(id).and_then(|i| i.artifact_id.as_deref())
            == Some("ART_EYES_OF_THE_OVERWORLD");
        if otyp == Some(K::MUMMY_WRAPPING) && m.intersects(WornMask::W_ARMC) {
            Some(Prop::Invis)
        } else if otyp == Some(K::CORNUTHAUM) && m.intersects(WornMask::W_ARMH) && !self.wizard {
            Some(Prop::Clairvoyant)
        } else if eyes && m.intersects(WornMask::W_TOOL) {
            Some(Prop::Blinded)
        } else {
            None
        }
    }

    /// An item already gone from storage (a raw removal skipped C's
    /// `freeinv`) has no `oc_oprop` to read: its slot bit leaves every word.
    fn forget_vanished(&mut self, obj: ItemId, wp: WornMask) {
        if self.items.get(obj).is_none() {
            for w in self.props.words_mut() {
                clear(&mut w.extrinsic, wp);
                clear(&mut w.blocked, wp);
            }
        }
    }

    /// The first half of C `setworn`'s loop for slot `wp`: the item in it
    /// loses the slot and what the slot conferred. Returns the property it
    /// conferred, for `monstunseesu_prop`.
    fn unwear_slot(&mut self, wp: WornMask, mask: WornMask) -> Option<Prop> {
        // not modelled: impossible("Setworn: mask=0x%08lx."), owornmask is read from the slots (none)
        let oobj = self.worn.slot(wp)?;
        let both = WornMask::W_WEP | WornMask::W_SWAPWEP;
        if self.worn.twoweap && self.worn.owornmask(oobj).intersects(both) {
            self.worn.set_twoweap(false);
        }
        let mut lost = None;
        if wp.bits() & !NOT_CONFERRED != 0 {
            self.forget_vanished(oobj, wp);
            lost = self.oprop(oobj);
            if let Some(p) = lost {
                clear(&mut self.props.get_mut(p).extrinsic, wp);
            }
            if let Some(p) = self.w_blocks(oobj, mask) {
                clear(&mut self.props.get_mut(p).blocked, wp);
            }
            self.set_artifact_intrinsic(oobj, false, mask);
        }
        self.worn.cancel_doff(oobj, wp);
        lost
    }

    /// The second half of C `setworn`'s loop: `obj` fills slot `wp` and
    /// confers what it does.
    fn wear_slot(&mut self, obj: Option<ItemId>, wp: WornMask, mask: WornMask) {
        *self.worn.slot_mut(wp) = obj;
        let Some(obj) = obj else { return };
        if wp.bits() & !NOT_CONFERRED != 0 {
            let Some(item) = self.items.get(obj) else {
                return;
            };
            let def = resolve_item_def(item, self.rules);
            if item.class == ItemClass::Weapon || is_weptool(item, def) || mask != WornMask::W_WEP {
                if let Some(p) = self.oprop(obj) {
                    self.props.get_mut(p).extrinsic |= wp.bits();
                }
                if let Some(p) = self.w_blocks(obj, mask) {
                    self.props.get_mut(p).blocked |= wp.bits();
                }
            }
            self.set_artifact_intrinsic(obj, true, mask);
        }
    }

    /// C `setnotworn(obj)`: `obj` leaves every slot it fills, e.g. when it
    /// is destroyed.
    // C: worn.c setnotworn
    pub(crate) fn setnotworn(&mut self, obj: ItemId) -> Vec<Prop> {
        let mut lost = Vec::new();
        let both = [self.worn.uwep, self.worn.uswapwep];
        if self.worn.twoweap && both.contains(&Some(obj)) {
            self.worn.set_twoweap(false);
        }
        for wp in SLOTS {
            if self.worn.slot(wp) != Some(obj) {
                continue;
            }
            self.worn.cancel_doff(obj, wp);
            *self.worn.slot_mut(wp) = None;
            self.forget_vanished(obj, wp);
            if let Some(p) = self.oprop(obj) {
                clear(&mut self.props.get_mut(p).extrinsic, wp);
                lost.push(p); // the caller's monstunseesu_prop(p)
            }
            self.set_artifact_intrinsic(obj, false, wp);
            if let Some(p) = self.w_blocks(obj, wp) {
                clear(&mut self.props.get_mut(p).blocked, wp);
            }
        }
        // not modelled: iflags.tux_penalty (M7); disp.botl, update_inventory (M3); recalc_telepat_range (M7)
        lost
    }
}
