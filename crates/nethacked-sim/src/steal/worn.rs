//! C `steal`'s worn object (steal.c:497-584): it comes off before the thief
//! takes it; armor that takes time comes off over turns (`stealarm`).

use nethacked_arena::ItemId;
use nethacked_data::WornMask;
use nethacked_i18n::monnam::{adjmonnam_cap, monnam_cap};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass};

use super::take::Theft;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// steal.c:505-584: a worn object comes off: an accessory or armor
    /// (`worn_item_removal`, or the charmed hero takes it off), a weapon.
    /// `Some(ret)` when `steal` returns `ret` here.
    pub(super) fn steal_worn(
        &mut self,
        t: &mut Theft,
        otmp: ItemId,
        was_doffing: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let mask = self.owornmask(otmp);
        if mask.intersects(WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0)) {
            match self.arena.items[otmp].class {
                ItemClass::Tool | ItemClass::Amulet | ItemClass::Ring | ItemClass::Food => {
                    self.worn_item_removal(t.mtmp, otmp, events);
                }
                ItemClass::Armor => {
                    if let Some(ret) = self.steal_armor(t, otmp, was_doffing, events) {
                        return Some(ret);
                    }
                }
                _ => {} // C impossible("Tried to steal a strange worn thing.")
            }
            // hero's blindfold might have just been stolen
            if !t.seen && self.canspotmon(&self.arena.actors[t.mtmp]) {
                t.monnambuf = monnam_cap(&self.monster_view(t.mtmp), self.locale);
            }
        } else if mask.bits() != 0 {
            // weapon or ball&chain; the chain yields a more accurate message
            let ball = self.worn.uball == Some(otmp);
            let item = self.worn.uchain.filter(|_| ball).unwrap_or(otmp);
            self.worn_item_removal(t.mtmp, item, events);
            if self.owornmask(otmp).intersects(WornMask::W_WEAPONS) {
                self.remove_worn_item(otmp, false, events);
            }
        }
        None
    }

    /// steal.c:513-553: armor. An animal or an unresponsive hero: it is pulled
    /// off, unless it takes time (9 in 10 she gives up). Else she charms the
    /// hero, who takes it off, cursed or not; with a delay the thief waits
    /// for it (`afternmv = stealarm`, C's 0).
    fn steal_armor(
        &mut self,
        t: &mut Theft,
        otmp: ItemId,
        was_doffing: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let olddelay = 0; // C stop_donning's result, -multi after cancel_don cleared it
        let def = self.otyp(otmp).and_then(|k| self.ruleset.item_by_id(k));
        let mut armordelay = def.map_or(0, |d| d.oc_delay) as i32;
        if olddelay > 0 && olddelay < armordelay {
            armordelay = olddelay;
        }
        if t.monkey || self.unresponsive() {
            if armordelay >= 1 && olddelay == 0 && self.rn2(10) != 0 {
                return Some(self.cant_take(t, otmp, events));
            }
            self.worn_item_removal(t.mtmp, otmp, events);
            return None;
        }
        let curssv = self.arena.items[otmp].buc;
        let cursed = curssv == Buc::Cursed;
        if cursed {
            self.arena.items[otmp].buc = Buc::Uncursed;
        }
        let slowly = armordelay >= 1 || self.hero_helpless();
        self.charmed_line(t, otmp, (cursed, slowly, was_doffing), events);
        t.named = true;
        // the following is to set multi for later on
        self.nomul_wake(armordelay as u32, true);
        self.moveloop.multi_reason = Some(MultiReason::TakingOffClothes);
        self.remove_worn_item(otmp, true, events);
        self.arena.items[otmp].buc = curssv;
        if self.hero_helpless() {
            self.attack.stealoid = self.arena.items[otmp].obj.o_id;
            self.attack.stealmid = self.arena.actors[t.mtmp].mon.m_id;
            // not modelled: ga.afternmv as a function; stealarm() runs
            // from theft_afternmv by stealoid and stealmid (M8)
            return Some(0);
        }
        None
    }

    /// steal.c:530-546: "<She> charms you.  You gladly ..." to a female hero,
    /// "<She> seduces you and ..." to a male one.
    fn charmed_line(
        &mut self,
        t: &Theft,
        otmp: ItemId,
        how: (bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let armor = self.armor_simple_name(otmp);
        let line = if self.hero_female() {
            let who = t.seen.then_some(t.monnambuf.as_str());
            Messages::charms_you(who, how, armor, loc)
        } else {
            let beautiful = adjmonnam_cap(&self.monster_view(t.mtmp), "beautiful", loc);
            Messages::seduces_you(t.seen.then_some(beautiful.as_str()), how, armor, loc)
        };
        say(events, &line); // urgent_pline
    }
}
