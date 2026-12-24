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
    /// C `u.twoweap`.
    pub(crate) twoweap: bool,
    /// The armor whose `oc_delay` runs (C `afternmv` set to `Armor_on`,
    /// `Armor_off` and the like).
    pub(crate) dressing: Option<Dressing>,
    /// C `svc.context.takeoff`.
    pub(crate) takeoff: Takeoff,
}

/// C `worn[]`'s masks, in its order.
const SLOTS: [WornMask; 14] = [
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
];

/// Every slot of `worn[]`: `setworn(None, ALL_WORN)` empties them all.
pub const ALL_WORN: WornMask =
    WornMask(WornMask::W_ARMOR.0 | WornMask::W_WEAPONS.0 | WornMask::W_ACCESSORY.0);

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
            _ => &mut self.ublindf,
        }
    }

    /// C `obj->owornmask`: the masks of every slot `id` fills.
    pub fn owornmask(&self, id: ItemId) -> WornMask {
        let bits = SLOTS
            .iter()
            .filter(|m| self.slot(**m) == Some(id))
            .fold(0, |b, m| b | m.bits());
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

impl SimulationWorld {
    /// The hero's worn and wielded things.
    pub fn worn(&self) -> &Worn {
        &self.worn
    }

    pub(crate) fn worn_parts(&mut self) -> WornParts<'_> {
        WornParts {
            worn: &mut self.worn,
            props: &mut self.hero_props,
            items: &self.arena.items,
            rules: &self.ruleset,
            wizard: self.role_id == Some(RoleId::Wizard),
        }
    }

    /// C `setworn(obj, mask)`; `setworn(None, ALL_WORN)` empties every slot.
    // C: worn.c setworn
    pub fn setworn(&mut self, obj: Option<ItemId>, mask: WornMask) {
        // not modelled: (mask & (W_ARM | I_SPECIAL)) restoring uskin, a polymorphed dragon's scales (C1)
        for wp in SLOTS.into_iter().filter(|wp| wp.intersects(mask)) {
            // monstunseesu_prop(p) after the whole removal: only w_blocks and
            // cancel_doff come between in C, and they change no sight
            if let Some(p) = self.worn_parts().unwear_slot(wp, mask) {
                self.monstunseesu_prop(p);
            }
            self.worn_parts().wear_slot(obj, wp, mask);
        }
        // not modelled: u.uroleplay.nudist (M8); iflags.tux_penalty, a Monk's spell armor (M7)
        // not modelled: disp.botl and update_inventory, frontends draw every step (M3)
        // not modelled: recalc_telepat_range (M7)
        self.apply_cancel_don();
    }

    /// C `setnotworn(obj)`.
    // C: worn.c setnotworn
    pub fn setnotworn(&mut self, obj: ItemId) {
        for p in self.worn_parts().setnotworn(obj) {
            self.monstunseesu_prop(p);
        }
        self.apply_cancel_don();
    }

    /// C `obj->owornmask`.
    pub fn owornmask(&self, id: ItemId) -> WornMask {
        self.worn.owornmask(id)
    }

    /// C `uwep`: the wielded weapon, if any.
    pub fn uwep(&self) -> Option<ItemId> {
        self.worn.uwep
    }

    /// Wields `obj`: C `setuwep`'s `setworn(obj, W_WEP)`.
    // C: wield.c setuwep
    pub fn set_uwep(&mut self, obj: Option<ItemId>) {
        self.setworn(obj, WornMask::W_WEP);
    }

    /// C `uquiver`: the readied missiles or ammunition, if any.
    pub fn uquiver(&self) -> Option<ItemId> {
        self.worn.uquiver
    }

    /// Sets the quiver.
    // C: wield.c setuqwep
    pub fn set_uquiver(&mut self, obj: Option<ItemId>) {
        self.setworn(obj, WornMask::W_QUIVER);
    }

    /// C `uswapwep`: the alternate weapon, if any.
    pub fn uswapwep(&self) -> Option<ItemId> {
        self.worn.uswapwep
    }

    /// Sets the alternate weapon.
    // C: wield.c setuswapwep
    pub fn set_uswapwep(&mut self, obj: Option<ItemId>) {
        self.setworn(obj, WornMask::W_SWAPWEP);
    }

    /// The armor worn in `slot` (C `uarm`, `uarmc`, ..).
    pub fn worn_in(&self, slot: ArmorSlot) -> Option<ItemId> {
        self.worn.worn_in(slot)
    }

    /// C `uamul`.
    pub fn uamul(&self) -> Option<ItemId> {
        self.worn.uamul
    }

    /// The armor being put on or taken off.
    pub fn dressing(&self) -> Option<&Dressing> {
        self.worn.dressing()
    }

    /// Stages the dressing as C's `accessory_or_armor_on` or `armoroff`
    /// leave it (`afternmv`, `nomul(-turns_left)`, `multi_reason` and
    /// `nomovemsg`), without its messages or AC; `None` is `cancel_don`.
    /// For tests and tools.
    pub fn set_dressing(&mut self, dressing: Option<Dressing>) {
        match dressing {
            Some(d) => self.start_dressing(d.item, d.putting_on, d.turns_left),
            None if self.worn.dressing.is_some() => {
                self.worn.cancel_don();
                self.apply_cancel_don();
            }
            None => {}
        }
    }

    /// C `set_twoweap(on_off)`.
    // C: wield.c set_twoweap
    pub fn set_twoweap(&mut self, on_off: bool) {
        self.worn.set_twoweap(on_off);
    }

    /// C `bimanual(obj)`: a two-handed weapon or weapon-tool.
    pub fn bimanual(&self, obj: Option<ItemId>) -> bool {
        let item = obj.and_then(|id| self.arena.items.get(id));
        let def = item.and_then(|i| resolve_item_def(i, &self.ruleset));
        def.is_some_and(ItemDef::bimanual)
    }

    /// C `welded(obj)` for a command the hero tries: a weld that stops it
    /// makes the curse known.
    // C: wield.c welded
    pub(crate) fn welded_learn(&mut self, obj: Option<ItemId>) -> bool {
        let welds = self.welded(obj);
        if let Some(id) = obj.filter(|_| welds) {
            self.set_bknown(id, true);
        }
        welds
    }

    /// C `welded(obj)`'s answer alone, for queries: the wielded `obj` is
    /// cursed and welds (C `will_weld`). `Self::welded_learn` also sets
    /// `bknown`.
    // C: wield.c welded
    pub fn welded(&self, obj: Option<ItemId>) -> bool {
        let Some(id) = obj.filter(|id| Some(*id) == self.worn.uwep) else {
            return false;
        };
        let Some(item) = self.arena.items.get(id) else {
            return false;
        };
        // C will_weld (wield.c:68) and erodeable_wep (wield.c:63)
        let def = resolve_item_def(item, &self.ruleset);
        let otyp = def.and_then(|d| d.id);
        let erodeable = item.class == ItemClass::Weapon
            || is_weptool(item, def)
            || matches!(otyp, Some(K::HEAVY_IRON_BALL | K::IRON_CHAIN));
        item.buc == nethacked_types::Buc::Cursed && (erodeable || otyp == Some(K::TIN_OPENER))
    }

    /// Takes a vanished item out of its slot, and a worn accessory or armor
    /// that left the hero's inventory or no longer fits its slot (C
    /// `setnotworn`, which C's `freeinv` paths call first); drops a dressing
    /// with no helplessness left to run it.
    pub(crate) fn reconcile_worn(&mut self) {
        self.apply_cancel_don();
        let player = self.player_id;
        let gone = |w: &Self, mask: WornMask, id: ItemId| {
            let Some(item) = w.arena.items.get(id) else {
                return true;
            };
            if mask.intersects(WornMask::W_WEAPONS) {
                // The weapon slots leave through their own drop paths.
                return false;
            }
            item.location != ItemLocation::CarriedBy(player) || !w.wearslot(id).intersects(mask)
        };
        let stale: Vec<ItemId> = SLOTS
            .iter()
            .filter_map(|m| self.worn.slot(*m).filter(|id| gone(self, *m, *id)))
            .collect();
        for id in stale {
            self.setnotworn(id);
        }
        // An `afternmv` outlives its helplessness only when staged so.
        if self.hero.afflictions.transient.helpless == 0 {
            self.worn.dressing = None;
        }
    }
}
