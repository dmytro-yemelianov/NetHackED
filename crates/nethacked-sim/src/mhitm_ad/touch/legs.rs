//! C uhitm.c `mhitm_ad_legs`: a leg attack (a spider's bite, a jackalwere's
//! scratch on the shin).

use nethacked_arena::ActorId;
use nethacked_data::{mondata, ItemKindId as K};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::Attack;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_legs(magr, mattk, mdef, mhm)`: on the hero, a right or
    /// left leg out of reach of a walker, nuzzled by a cancelled attacker,
    /// or pricked (through boots one time in five, past low boots and iron
    /// shoes one in two) and wounded; other defenders take a physical hit.
    // C: uhitm.c mhitm_ad_legs
    pub fn mhitm_ad_legs(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            // uhitm; C's `u.ucancelled` check is #if 0
            self.mhitm_ad_phys(magr, mattk, mdef, mhm, events);
        } else if mdef == self.player_id {
            self.legs_mhitu(magr, mhm, events);
        } else if self.arena.actors[magr].is_cancelled {
            mhm.damage = 0;
        } else {
            self.mhitm_ad_phys(magr, mattk, mdef, mhm, events);
        }
    }

    /// uhitm.c:4441-4480: a leg attack on the hero.
    fn legs_mhitu(&mut self, magr: ActorId, mhm: &mut MhitmData, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let right = self.rn2(2) != 0;
        let sidestr = if right { "right" } else { "left" };
        let name = monnam_cap(&self.monster_view(magr), loc);
        // not modelled: body_part(LEG) of a polymorphed form (M7)
        let leg = "leg";
        let line = |how| Messages::leg_hit(how, &name, (sidestr, leg), loc);
        let flyer = self.mdat(magr).is_some_and(mondata::is_flyer);
        let up = self.hero.mount.is_some() || self.levitation() || self.flying();
        if up && !flyer {
            say(events, &line(0));
            mhm.damage = 0;
            return;
        } else if self.arena.actors[magr].is_cancelled {
            // not modelled: pline_mon's highlight of magr (M8); C names
            // magr a second time here (Monnam, not Monst_name)
            let again = monnam_cap(&self.monster_view(magr), loc);
            say(events, &Messages::leg_hit(1, &again, (sidestr, leg), loc));
            mhm.damage = 0;
            return;
        }
        if let Some(boots) = self.worn.uarmf {
            let low = matches!(self.otyp(Some(boots)), Some(K::LOW_BOOTS | K::IRON_SHOES));
            if self.rn2(2) != 0 && low {
                say(events, &line(2));
            } else if self.rn2(5) == 0 {
                say(events, &line(3));
            } else {
                say(events, &line(4));
                mhm.damage = 0;
                return;
            }
        } else {
            say(events, &line(5));
        }
        let dex = self.hero_attr(crate::progress::A_DEX);
        let _timex = self.rnd((60 - dex) as u32);
        // not modelled: set_wounded_legs(side, timex), do.c's; no card of
        // M5b ports it, and nothing would end the timeout: no heal_legs (M7)
        self.exercise(Attr::Str, false, events);
        self.exercise(Attr::Dex, false, events);
    }
}
