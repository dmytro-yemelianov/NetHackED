//! The gold that changes hands (card P1): C shk.c `money2mon`, `money2u` and `pay`.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::invent::INVLET_BASIC;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `money2mon(mon, amount)`: `amount` of the hero's gold goes to
    /// `mon`. What it paid.
    // C: shk.c money2mon
    pub(crate) fn money2mon(
        &mut self,
        mon: ActorId,
        amount: i64,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        // C: impossible() for no payment, or more than she has
        if amount <= 0 || self.money_cnt() < amount {
            return 0;
        }
        // not modelled: `remove_worn_item` of quivered gold, as the purse is
        // no object that a slot can hold (M7)
        let ygold = self.purse_coins(amount as u32);
        self.add_to_minv(mon, ygold, events);
        amount
    }

    /// C `money2u(mon, amount)`: `amount` of `mon`'s gold goes to the hero, or to the floor when
    /// her pack has no room for it.
    // not modelled: `a_monnam` in its impossible() line (M8)
    // C: shk.c money2u
    pub fn money2u(&mut self, mon: ActorId, amount: i64, events: &mut Vec<GameEvent>) {
        // C: impossible() for no payment, or more than it has
        let Some(mut mongold) = self.findgold(mon).filter(|_| amount > 0) else {
            return;
        };
        let quan = i64::from(self.arena.items[mongold].quantity);
        if quan < amount {
            return;
        }
        if quan > amount {
            mongold = self.splitobj(mongold, amount as u32);
        }
        self.arena.set_location(mongold, ItemLocation::Limbo);
        // C merge_choice: the purse is C's `$` stack, which takes any gold
        let room = self.player_gold > 0 || self.merge_choice(mongold).is_some();
        if !room && self.inv_cnt(false) >= INVLET_BASIC {
            say(events, Messages::no_room_for_the_gold(self.locale));
            self.dropy(mongold, events);
        } else {
            self.addinv(mongold, events);
        }
    }

    /// C `pay(tmp, shkp)`: the hero pays `tmp`, from her credit first, or is paid `-tmp`; it
    /// makes up for what was stolen.
    // C: shk.c pay
    pub(crate) fn pay(&mut self, tmp: i64, shkp: ActorId, events: &mut Vec<GameEvent>) {
        let robbed = self.eshk(shkp).map_or(0, |e| e.robbed);
        let balance = if tmp <= 0 {
            tmp
        } else {
            self.check_credit(tmp, shkp, events)
        };
        if balance > 0 {
            self.money2mon(shkp, balance, events);
        } else if balance < 0 {
            self.money2u(shkp, -balance, events);
        }
        if robbed != 0 {
            if let Some(eshkp) = self.eshk_mut(shkp) {
                eshkp.robbed = (robbed - tmp).max(0);
            }
        }
    }
}
