//! `A`, taking off several things: C do_wear.c `doddoremarm`,
//! `menu_remarm`, `take_off` (an occupation, one item at a time in
//! `takeoff_order`) and `do_takeoff`.

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::I_SPECIAL;
use nethacked_data::WornMask;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::occupation::Occupation;
use crate::world::{say, SimulationWorld};

/// C `takeoff_order[]`.
const TAKEOFF_ORDER: [WornMask; 14] = [
    WornMask::W_TOOL,
    WornMask::W_WEP,
    WornMask::W_ARMS,
    WornMask::W_ARMG,
    WornMask::W_RINGL,
    WornMask::W_RINGR,
    WornMask::W_ARMC,
    WornMask::W_ARMH,
    WornMask::W_AMUL,
    WornMask::W_ARM,
    WornMask::W_ARMU,
    WornMask::W_ARMF,
    WornMask::W_SWAPWEP,
    WornMask::W_QUIVER,
];

impl SimulationWorld {
    /// C `doddoremarm` with `picked` as `menu_remarm`'s choice: each goes
    /// through `select_off`, then the taking off starts (no time passes;
    /// it is an occupation).
    // C: do_wear.c doddoremarm, menu_remarm
    pub(crate) fn doddoremarm(&mut self, picked: &[ItemId], events: &mut Vec<GameEvent>) {
        if self.takeoff_under_way() {
            let disarming = self.worn.takeoff.disarming;
            say(
                events,
                &Messages::taking_off_all("continue", disarming, self.locale),
            );
            self.moveloop.occupation = Some(self.taking_off());
            return;
        }
        let w = &self.worn;
        let things = [
            w.uwep, w.uswapwep, w.uquiver, w.uamul, w.ublindf, w.uleft, w.uright,
        ];
        if things.iter().all(Option::is_none) && w.armor().next().is_none() {
            say(events, Messages::not_wearing_anything(self.locale));
            return;
        }
        // not modelled: the menus (query_category, query_objlist); the agent picks what is worn (A1)
        for obj in picked {
            if self.worn.owornmask(*obj).bits() != 0 {
                self.select_off(*obj, events);
            }
        }
        let mask = self.worn.takeoff.mask;
        if mask != 0 {
            self.worn.takeoff.disarming = mask & !WornMask::W_WEAPONS.bits() == 0;
            self.take_off_step(events);
        }
    }

    /// C `context.takeoff.what || context.takeoff.mask`: an `A` list was
    /// stopped part way, so the next `A` says "You continue disrobing."
    /// (or "disarming") and asks nothing.
    // C: do_wear.c doddoremarm
    pub fn takeoff_under_way(&self) -> bool {
        let t = &self.worn.takeoff;
        t.what != 0 || t.mask != 0
    }

    /// C `set_occupation(take_off, disrobing, 0)`'s occupation.
    fn taking_off(&self) -> Occupation {
        Occupation::TakingOff {
            disarming: self.worn.takeoff.disarming,
        }
    }

    /// C `take_off()`, once per move: the item under way comes off when its
    /// delay ran out, then the next in `takeoff_order` starts; "You finish
    /// disrobing." at the end. `false` ends the occupation.
    // C: do_wear.c take_off
    pub(crate) fn take_off_step(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.worn.takeoff.what != 0 {
            if self.worn.takeoff.delay > 0 {
                self.worn.takeoff.delay -= 1;
                return true;
            }
            if let Some(otmp) = self.do_takeoff(events) {
                self.off_msg(otmp, events);
            }
            let t = &mut self.worn.takeoff;
            t.mask &= !t.what;
            t.what = 0;
        }
        let mask = self.worn.takeoff.mask;
        let next = TAKEOFF_ORDER.into_iter().find(|m| mask & m.bits() != 0);
        self.worn.takeoff.delay = 0;
        let Some(what) = next else {
            let disarming = self.worn.takeoff.disarming;
            say(
                events,
                &Messages::taking_off_all("finish", disarming, self.locale),
            );
            return false;
        };
        self.worn.takeoff.what = what.bits();
        let delay = self.takeoff_delay(what);
        self.worn.takeoff.delay = delay.saturating_sub(1);
        self.moveloop.occupation = Some(self.taking_off());
        true
    }

    /// `take_off`'s delay for the slot `what`: one for weapons and
    /// accessories, the armor's `oc_delay` and, under a cloak or a suit,
    /// twice theirs.
    fn takeoff_delay(&self, what: WornMask) -> u32 {
        let w = &self.worn;
        let twice_cloak = w.uarmc.map_or(0, |c| 2 * self.oc_delay(c) + 1);
        let (base, otmp) = match what {
            WornMask::W_ARM => (twice_cloak, w.uarm),
            WornMask::W_ARMU => {
                let twice_suit = w.uarm.map_or(0, |a| 2 * self.oc_delay(a));
                (twice_suit + twice_cloak, w.uarmu)
            }
            m if m.intersects(WornMask::W_ARMOR) => (0, w.slot(m)),
            _ => (1, None),
        };
        base + otmp.map_or(0, |o| self.oc_delay(o))
    }

    /// C `do_takeoff()`: the item in `takeoff.what` comes off unless cursed;
    /// the armor or accessory, for `off_msg`.
    // C: do_wear.c do_takeoff
    fn do_takeoff(&mut self, events: &mut Vec<GameEvent>) -> Option<ItemId> {
        let was_twoweap = self.worn.twoweap;
        self.worn.takeoff.mask |= I_SPECIAL;
        let what = WornMask(self.worn.takeoff.what);
        let otmp = self.worn.slot(what);
        let loc = self.locale;
        let mut res = None;
        match what {
            WornMask::W_WEP => {
                if otmp.is_some_and(|o| !self.cursed(o, events)) {
                    self.set_uwep(None);
                    let gloves = self.worn.uarmg.is_some();
                    say(events, Messages::unwielded(was_twoweap, gloves, loc));
                }
            }
            WornMask::W_SWAPWEP => {
                self.set_uswapwep(None);
                say(events, Messages::swapwep_off(was_twoweap, loc));
            }
            WornMask::W_QUIVER => {
                self.set_uquiver(None);
                say(events, Messages::quiver_off(loc));
            }
            WornMask::W_TOOL => {
                if otmp.is_some_and(|o| !self.cursed(o, events)) {
                    self.blindf_off(otmp, events);
                }
            }
            _ => {
                res = otmp;
                if let Some(o) = otmp.filter(|o| !self.cursed(*o, events)) {
                    self.takeoff_one(what, o, events);
                }
            }
        }
        self.worn.takeoff.mask &= !I_SPECIAL;
        res
    }

    /// `do_takeoff`'s armor, amulet or ring: its `_off`.
    fn takeoff_one(&mut self, what: WornMask, o: ItemId, events: &mut Vec<GameEvent>) {
        if what == WornMask::W_AMUL {
            self.amulet_off(events);
        } else if what.intersects(WornMask::W_RING) {
            self.ring_off(o, events);
        } else if let Some(slot) = self.armcat(o) {
            self.slot_off(slot, events);
        }
    }
}
