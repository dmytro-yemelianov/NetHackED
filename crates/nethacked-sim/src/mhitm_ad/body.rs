//! Handlers of D2: what happens to the body (C mhitu.c `u_slow_down`, the
//! `mdef == &gy.youmonst` branches of uhitm.c `mhitm_ad_slow` and `mhitm_ad_ston`).

use nethacked_data::{MonsterSpeciesId, Prop};
use nethacked_i18n::Messages;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `u_slow_down`: intrinsic speed is gone; "You slow down.", or
    /// with speed left from worn items "Your quickness feels less
    /// natural."; Dex is abused.
    // C: mhitu.c u_slow_down
    pub(crate) fn u_slow_down(&mut self, events: &mut Vec<GameEvent>) {
        self.hero_props.get_mut(Prop::Fast).intrinsic = 0; // C HFast = 0L
        say(events, Messages::slow_down(self.fast(), self.locale));
        self.exercise(Attr::Dex, false, events);
    }

    /// C `Upolyd && touch_petrifies(youmonst.data)`.
    pub(crate) fn hero_touch_petrifies(&self) -> bool {
        self.hero.polymorph.is_some()
            && self.youmonst_data().is_some_and(|d| {
                matches!(
                    d.id,
                    Some(MonsterSpeciesId::COCKATRICE | MonsterSpeciesId::CHICKATRICE)
                )
            })
    }
}
