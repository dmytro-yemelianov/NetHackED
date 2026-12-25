//! What passes through a shade (C uhitm.c `shade_miss`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{Locale, Messages};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `shade_miss(magr, mdef, obj, thrown, verbose)`: whether `mdef` is a
    /// shade that `obj` (`None`: a body's blow) passes through, and what is
    /// seen of it.
    // C: uhitm.c shade_miss
    pub(crate) fn shade_miss(
        &mut self,
        (magr, mdef): (ActorId, ActorId),
        obj: Option<ItemId>,
        thrown: bool,
        verbose: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let target = self.weapon_target(mdef);
        if !target.shade {
            return false;
        }
        let wobj = obj.and_then(|o| self.weapon_obj(o));
        // we're using dmgval() for zero/not-zero, not for actual damage amount
        if wobj.as_ref().is_some_and(|o| self.dmgval(o, &target) != 0) {
            return false;
        }
        let youagr = magr == self.player_id;
        let m = &self.arena.actors[mdef];
        let felt = self.cansee(m.coord) || self.sensemon(m);
        if verbose && (felt || (youagr && self.m_next2u(mdef))) {
            let what = match wobj.filter(|o| !Self::shade_aware(o)) {
                Some(o) => self.cxname_observe(o.id),
                None => Messages::blow_at_shade(self.locale).to_string(),
            };
            let whose = match (thrown, youagr, self.locale) {
                (true, ..) => None,
                (_, true, Locale::En) => Some("Your".to_string()),
                (_, true, Locale::Uk) => Some("Ваш".to_string()),
                (_, false, l) => {
                    let who = monnam_cap(&self.monster_view(magr), l);
                    Some(nethacked_i18n::grammar::s_suffix(&who))
                }
            };
            let whom = self.mon_nam(&self.arena.actors[mdef]);
            let line = Messages::passes_through_shade(whose.as_deref(), &what, &whom, self.locale);
            say(events, &line);
            if !self.canspotmon(&self.arena.actors[mdef]) {
                self.map_invisible(self.arena.actors[mdef].coord);
            }
        }
        self.arena.actors[mdef].mon.msleeping = false;
        true
    }
}
