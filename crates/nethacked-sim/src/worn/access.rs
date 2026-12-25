//! The hero's worn slots as the world answers for them.

use super::*;
use crate::events::GameEvent;
use nethacked_types::Handedness;

impl SimulationWorld {
    /// The hero's worn and wielded things.
    pub fn worn(&self) -> &Worn {
        &self.worn
    }

    /// C `ULEFTY`.
    // C: you.h ULEFTY
    pub fn lefty(&self) -> bool {
        self.hero.uhandedness == Handedness::Left
    }

    /// C `RING_ON_PRIMARY`: `ULEFTY ? uleft : uright`.
    pub(crate) fn ring_on_primary(&self) -> Option<ItemId> {
        match self.hero.uhandedness {
            Handedness::Left => self.worn.uleft,
            Handedness::Right => self.worn.uright,
        }
    }

    /// C `RING_ON_SECONDARY`: the other ring.
    pub(crate) fn ring_on_secondary(&self) -> Option<ItemId> {
        match self.hero.uhandedness {
            Handedness::Left => self.worn.uright,
            Handedness::Right => self.worn.uleft,
        }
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

    /// [`Self::setworn_said`] where nothing is to be said: the start of a game,
    /// a restored one, the ball and chain, and tests.
    // C: worn.c setworn
    pub fn setworn(&mut self, obj: Option<ItemId>, mask: WornMask) {
        self.setworn_said(obj, mask, &mut Vec::new());
    }

    /// C `setworn(obj, mask)`; `setworn(None, ALL_WORN)` empties every slot.
    /// An artifact may say what its powers change.
    // C: worn.c setworn
    pub(crate) fn setworn_said(
        &mut self,
        obj: Option<ItemId>,
        mask: WornMask,
        events: &mut Vec<GameEvent>,
    ) {
        for wp in SLOTS.into_iter().filter(|wp| wp.intersects(mask)) {
            let oobj = self.worn.slot(wp);
            // monstunseesu_prop(p) after the whole removal: only w_blocks
            // comes between in C, and it changes no sight
            if let Some(p) = self.worn_parts().unwear_slot(wp, mask) {
                self.monstunseesu_prop(p);
            }
            let confers = wp.bits() & !NOT_CONFERRED != 0;
            if let Some(oobj) = oobj {
                if confers {
                    self.set_artifact_intrinsic(oobj, false, mask, events);
                }
                self.worn.cancel_doff(oobj, wp);
            }
            self.worn_parts().wear_slot(obj, wp, mask);
            if let Some(obj) = obj.filter(|_| confers) {
                self.set_artifact_intrinsic(obj, true, mask, events);
            }
        }
        // not modelled: u.uroleplay.nudist and iflags.tux_penalty, which the
        // enlightenment alone reads (M8)
        // not modelled: disp.botl and update_inventory, frontends draw every step (M3)
        self.apply_cancel_don();
    }

    /// [`Self::setnotworn_said`] where nothing is to be said.
    // C: worn.c setnotworn
    pub fn setnotworn(&mut self, obj: ItemId) {
        self.setnotworn_said(obj, &mut Vec::new());
    }

    /// C `setnotworn(obj)`: `obj` leaves every slot it fills, e.g. when it
    /// is destroyed.
    // C: worn.c setnotworn
    pub(crate) fn setnotworn_said(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let both = [self.worn.uwep, self.worn.uswapwep];
        if self.worn.twoweap && both.contains(&Some(obj)) {
            self.worn.set_twoweap(false);
        }
        for wp in SLOTS {
            if self.worn.slot(wp) != Some(obj) {
                continue;
            }
            if let Some(p) = self.worn_parts().leave_slot(obj, wp) {
                self.monstunseesu_prop(p);
            }
            self.set_artifact_intrinsic(obj, false, wp, events);
            self.worn_parts().unblock(obj, wp);
        }
        // not modelled: iflags.tux_penalty (M8); disp.botl, update_inventory (M3)
        self.apply_cancel_don();
    }

    /// C `wearmask_to_obj(wornmask)`: what fills the first slot of the mask.
    // C: worn.c wearmask_to_obj
    pub(crate) fn wearmask_to_obj(&self, wornmask: WornMask) -> Option<ItemId> {
        let mut slots = SLOTS.into_iter();
        let wp = slots.find(|wp| wp.intersects(wornmask))?;
        self.worn.slot(wp)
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
        if obj == self.uwep() {
            return;
        }
        self.setworn(obj, WornMask::W_WEP);
        self.remember_unweapon(obj);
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
            if mask.intersects(WornMask::W_WEAPONS | WornMask::W_BALL | WornMask::W_CHAIN) {
                // The weapon slots leave through their own drop paths; the
                // ball and the chain lie on the floor.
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

// The counts of what the hero wears.
impl SimulationWorld {
    /// C `count_worn_stuff`: the worn pieces of armor, of cloak, suit and shirt
    /// only the outermost, and the worn accessories.
    // C: do_wear.c count_worn_stuff
    pub fn count_worn_stuff(&self) -> (Vec<ItemId>, Vec<ItemId>) {
        let worn = &self.worn;
        let outer = worn.uarmc.or(worn.uarm).or(worn.uarmu);
        let armor = [worn.uarmh, worn.uarms, worn.uarmg, worn.uarmf, outer];
        let accessories = [worn.uleft, worn.uright, worn.uamul, worn.ublindf];
        let list = |of: &[Option<ItemId>]| of.iter().copied().flatten().collect();
        (list(&armor), list(&accessories))
    }

    /// C `count_worn_armor()`: every worn piece.
    // C: do_wear.c count_worn_armor
    pub(crate) fn count_worn_armor(&self) -> usize {
        let w = &self.worn;
        let all = [w.uarm, w.uarmc, w.uarmh, w.uarms, w.uarmg, w.uarmf, w.uarmu];
        all.iter().flatten().count()
    }
}
