//! `nh_timeout`'s cases of what a meal gives for a time: acid and stoning
//! resistance, invisibility and displacement.

use nethacked_data::Prop;
use nethacked_i18n::{MealLine, Messages};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The case of `p`; the others have none here.
    // C: part of timeout.c nh_timeout
    pub(super) fn brief_gift_timed_out(&mut self, p: Prop, events: &mut Vec<GameEvent>) {
        match p {
            Prop::Invis => {
                if !self.invis() && self.uprop(p).blocked == 0 && !self.blind() {
                    let sees = self.see_invisible();
                    say(events, Messages::invisible_no_more(sees, self.locale));
                    self.stop_occupation(events);
                }
            }
            Prop::Displaced if !self.displaced() => {
                self.toggle_displacement(None, 0, false, events);
            }
            Prop::AcidRes if !self.acid_resistance() => {
                self.unsafe_again(p, MealLine::UnsafeFromAcid, events);
            }
            Prop::StoneRes if !self.stone_resistance() => {
                if self.unsafe_again(p, MealLine::UnsafeFromStoning, events) {
                    // no-op if not wielding a cockatrice corpse
                    self.wielding_corpse(self.worn.uwep, None, false, events);
                    self.wielding_corpse(self.worn.uswapwep, None, false, events);
                }
            }
            _ => {}
        }
    }

    /// The resistance `p` ends, unless she is in the midst of eating the very
    /// corpse it protects her from: then it lasts a turn more, until the meal
    /// is finished or interrupted.
    // C: part of timeout.c nh_timeout
    fn unsafe_again(&mut self, p: Prop, line: MealLine, events: &mut Vec<GameEvent>) -> bool {
        if self.eating_dangerous_corpse(p) {
            self.set_itimeout(p, 1);
            return false;
        }
        if !self.unaware() {
            say(events, line.text(self.locale));
        }
        true
    }
}
