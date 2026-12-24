//! The wands and the spells that need no direction (zap.c `zapnodir`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::WishGiver;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `zapnodir(obj)`. The wish of its wand waits for its answer, and
    /// `wish_is_over` does then what C does after `makewish`.
    // C: zap.c zapnodir
    pub(crate) fn zapnodir(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let known = match self.otyp(obj) {
            Some(K::WAN_LIGHT | K::SPE_LIGHT) => {
                let sees = !self.blind();
                self.litroom(true, Some(obj), events);
                self.lightdamage(obj, true, 5, events);
                sees
            }
            Some(K::WAN_SECRET_DOOR_DETECTION | K::SPE_DETECT_UNSEEN) => {
                self.findit(events);
                true
            }
            Some(K::WAN_STASIS) => {
                // for multiple zaps, keep the longest duration
                let until = self.scheduler.turn as i64 + i64::from(self.rn1(21, 10));
                let flags = &mut self.level.flags;
                flags.stasis_until = flags.stasis_until.max(until);
                false
            }
            Some(K::WAN_CREATE_MONSTER) => {
                let cnt = match self.rn2(23) {
                    0 => self.rn1(7, 2) as u32,
                    _ => 1,
                };
                self.create_critters(cnt, None, events)
            }
            Some(K::WAN_WISHING) => {
                if self.luck() + (self.rn2(5) as i32) < 0 {
                    say(events, Messages::unfortunately_nothing(self.locale));
                } else {
                    self.makewish(WishGiver::Wand(obj), events);
                }
                false
            }
            Some(K::WAN_ENLIGHTENMENT) => {
                self.do_enlightenment_effect(events);
                true
            }
            _ => false,
        };
        if known && self.ending.game.is_none() {
            self.zapnodir_learns(obj);
        }
    }

    /// C `do_enlightenment_effect()`.
    // not modelled: the window of enlightenment() (M8)
    // C: zap.c do_enlightenment_effect
    pub(crate) fn do_enlightenment_effect(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let line = Messages::self_knowledgeable(self.you_feel(), loc);
        say(events, &line);
        say(events, Messages::feeling_subsides(loc));
        self.exercise(Attr::Wis, true, events);
    }
}
