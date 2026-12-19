//! Death's touch on the hero (C uhitm.c mhitm_ad_deth, the mhitu branch,
//! and mcastu.c touch_of_death).

use nethacked_arena::ActorId;
use nethacked_data::mondata::is_undead;
use nethacked_i18n::Messages;

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_deth`'s mhitu branch: no negation.
    // C: uhitm.c mhitm_ad_deth
    pub(crate) fn deth_hits_hero(
        &mut self,
        magr: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let rec = self.arena.actors[magr].clone();
        let who = self.mon_nam(&rec);
        say(events, &Messages::deadly_touch(&who, self.locale));
        if self.youmonst_data().is_some_and(is_undead) {
            // still does some damage
            mhm.damage = (mhm.damage + 1) / 2;
            say(events, Messages::touch_of_death_doubt(self.locale));
            return;
        }
        match self.rn2(20) {
            17..=19 if !self.antimagic() => {
                self.touch_of_death(magr, events);
                mhm.damage = 0;
            }
            5..=19 => {
                say(events, Messages::life_force_draining(self.locale));
                mhm.permdmg = true; // actual damage done by caller
            }
            _ => {
                // not modelled: shieldeff(u.ux, u.uy) when Antimagic, a display effect (M8)
                say(events, Messages::death_touch_failed(self.locale));
                mhm.damage = 0;
            }
        }
    }

    /// C `touch_of_death(mtmp)` (mcastu.c:324): unlike the finger of death
    /// spell, it only attacks the hero (who is neither magic resistant nor
    /// an undead or demon).
    // C: mcastu.c touch_of_death
    pub(crate) fn touch_of_death(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let dmg = 50 + self.d(8, 6) as i32;
        let drain = dmg / 2;
        say(events, Messages::feel_drained(self.locale));
        let kbuf = self.death_inflicted_by("the touch of death", Some(mtmp));
        let (olduhp, uhpmax) = self.uhp();
        if self.hero.polymorph.is_some() {
            // not modelled: u.mh = 0 and rehumanize() (M7)
        } else if drain >= uhpmax {
            events.extend(self.end_game(EndHow::Died, Killer::by(kbuf)));
        } else {
            // HP manipulation similar to poisoned(attrib.c)
            let uhpmin = self.minuhpmax(3);
            self.setuhpmax((uhpmax - drain).max(uhpmin), false);
            // reduce pending damage if uhp has already been reduced due to
            // drop in uhpmax
            let dmg = self.adjuhploss(dmg, olduhp);
            self.losehp(dmg, Killer::by(kbuf), events);
        }
    }
}
