//! A monster engulfs or gazes at another (C mhitm.c `gulpmm`, `gazemm`).

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{flaming, perceives};
use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_i18n::monnam::{x_monnam, Article, MonsterView};
use nethacked_i18n::monnam::{SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_NAME};
use nethacked_i18n::{EngulfLine, Messages};
use nethacked_types::{Attack, DamageType};

use super::engulfer_kind;
use crate::events::GameEvent;
use crate::mdeath::NO_NC_FLAGS;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::{MAttk, MTrap, MmFlags};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `gulpmm(magr, mdef, mattk)`: `magr` takes `mdef` in on `mdef`'s
    /// square; it hurts it there, then lets it out or keeps the square.
    // not modelled: newsym (display, M8)
    // C: mhitm.c gulpmm
    pub fn gulpmm(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        if !self.engulf_target(magr, mdef) {
            return MAttk::MISS;
        }
        let how = engulfer_kind(self.mdat(magr).expect("an engulfer has a form"));
        if self.attack.vis {
            let (a, d) = (self.monster_view(magr), self.monster_view(mdef));
            say(events, &Messages::engulfs_mon(&a, &d, how, self.locale));
        }
        self.gulp_snuffs_lights(magr, mdef, events);
        if self.is_vampshifter(mdef) {
            let cham = self.cham_of(mdef);
            if self.newcham(mdef, cham, NO_NC_FLAGS, true, events) {
                self.gulp_vampire_out(magr, mdef, events);
                return MAttk::HIT;
            }
        }
        let a = self.arena.actors[magr].coord;
        let d = self.arena.actors[mdef].coord;
        // leave the defender in the chain but off the map; the engulfer
        // takes its square
        self.attack.off_map = Some(mdef);
        self.place_monster(magr, d); // remove_monster of both
        self.attack.mswallower = Some(magr); // match gulpmu() above
        let mut status = self.mdamagem(magr, mdef, mattk, None, 0, events);
        self.attack.mswallower = None;
        let both = MAttk::AGR_DIED | MAttk::DEF_DIED;
        if status.contains(both) {
            // both died -- do nothing
        } else if status.contains(MAttk::DEF_DIED) {
            // an engulfer that took in a defender on an inhospitable spot
            // goes back to its own
            let good = self.goodpos_mon(d, magr, MmFlags::IGNOREWATER);
            self.place_monster(magr, if good { d } else { a });
            self.attack.off_map = None;
            let here = self.arena.actors[magr].coord;
            if self.minliquid(magr, true, events)
                || (self.trap_at(here).is_some() && self.mintrap(magr, 0, events) == MTrap::Killed)
            {
                status = status | MAttk::AGR_DIED;
            }
        } else if status.contains(MAttk::AGR_DIED) {
            self.attack.off_map = None; // the defender back on its square
        } else {
            if self.cansee(d) {
                let view = self.monster_view(mdef);
                say(events, &Messages::mon_is_expelled(&view, how, self.locale));
            }
            self.attack.off_map = None;
            self.place_monster(magr, a);
        }
        status
    }

    /// C `gulpmm`: the lights of `mdef` go out, but not in a flaming engulfer.
    // C: part of mhitm.c gulpmm
    pub(crate) fn gulp_snuffs_lights(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.mdat(magr).is_some_and(flaming) {
            for obj in self.minvent(mdef) {
                self.snuff_lit(obj, events);
            }
        }
    }

    /// C `gulpmm`'s vampire that changed back as it was taken in.
    // C: part of mhitm.c gulpmm
    fn gulp_vampire_out(&mut self, magr: ActorId, mdef: ActorId, events: &mut Vec<GameEvent>) {
        if !self.attack.vis {
            return;
        }
        // 'it' -- previous form, no longer available and using that would be excessively verbose
        let spotted = self.canspotmon(&self.arena.actors[mdef]);
        let view = self.monster_view(magr);
        say(events, &Messages::expels_it(&view, spotted, self.locale));
        if spotted {
            let flags = SUPPRESS_NAME | SUPPRESS_IT | SUPPRESS_INVISIBLE;
            let view = self.monster_view(mdef);
            let a_name = x_monnam(&view, Article::A, None, flags, false, self.locale);
            say(events, &Messages::it_turns_into(&a_name, self.locale));
        }
    }

    /// C `gazemm(magr, mdef, mattk)`: `magr` gazes at `mdef`; Medusa's gaze
    /// may come back from what reflects, an Archon's blinds and stuns.
    // C: mhitm.c gazemm
    pub fn gazemm(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let pa = self.mdat(magr).and_then(|d| d.id);
        let archon = pa == Some(Pm::ARCHON) && mattk.ad == DamageType::Blind;
        let altmesg = archon && !self.arena.actors[magr].mon.mcansee;
        let mimic = self.mdat(mdef).is_some_and(|d| d.glyph == 'm'); // S_MIMIC
        if mimic && self.arena.actors[mdef].mon.m_ap_type != MApType::Nothing {
            self.seemimic(mdef, events);
        }
        self.arena.actors[mdef].mon.mundetected = false;
        let spotted = |w: &Self| w.canspotmon(&w.arena.actors[mdef]);
        if self.attack.vis {
            let a = self.monster_view(magr);
            let d = spotted(self).then(|| self.monster_view(mdef));
            say(
                events,
                &Messages::gazes_at(&a, altmesg, d.as_ref(), self.locale),
            );
        }
        let (ra, rd) = (&self.arena.actors[magr], &self.arena.actors[mdef]);
        let sees_not = if archon {
            self.resists_blnd_mon(mdef)
        } else {
            !ra.mon.mcansee
        };
        let pd = self.mdat(mdef);
        if ra.is_cancelled
            || !rd.mon.mcansee
            || sees_not
            || (ra.mon.minvis && !pd.is_some_and(perceives))
            || rd.mon.msleeping
        {
            if self.attack.vis && spotted(self) {
                say(
                    events,
                    Messages::engulf_line(EngulfLine::NothingHappens, self.locale),
                );
            }
            return MAttk::MISS;
        }
        // call mon_reflects 2x, first test, then, if visible, print message
        if pa == Some(Pm::MEDUSA) && self.mon_reflects(mdef).is_some() {
            if let Some(ret) = self.gaze_comes_back(magr, mdef, events) {
                return ret;
            }
        } else if archon {
            let mut mhm = MhitmData::default();
            self.mhitm_ad_blnd(magr, mattk, mdef, &mut mhm, events);
            // an Archon's gaze affects target even if Archon itself is blinded
            if self.rn2(2) != 0 {
                self.arena.actors[mdef].mon.mstun = true;
            }
        }
        self.mdamagem(magr, mdef, mattk, None, 0, events)
    }

    /// C `gazemm`'s Medusa whose gaze `mdef` reflects: `Some` of what
    /// `gazemm` answers when it comes back to her.
    // C: part of mhitm.c gazemm
    fn gaze_comes_back(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        let away =
            |o: &MonsterView, what: &str, loc| Messages::gaze_reflected_away(o, what, false, loc);
        if self.canseemon(&self.arena.actors[mdef]) {
            self.mon_reflects_say(mdef, away, events);
        }
        if !self.arena.actors[mdef].mon.mcansee {
            return None;
        }
        let seen = |w: &Self| w.canseemon(&w.arena.actors[magr]);
        if self.mon_reflects(magr).is_some() {
            if seen(self) {
                self.mon_reflects_say(magr, away, events);
            }
            return Some(MAttk::MISS);
        }
        let pa = self.mdat(magr);
        if self.arena.actors[mdef].mon.minvis && !pa.is_some_and(perceives) {
            if seen(self) {
                let (view, his) = (self.monster_view(magr), self.mhis(magr));
                say(
                    events,
                    &Messages::didnt_notice_reflection(&view, his, self.locale),
                );
            }
            return Some(MAttk::MISS);
        }
        if seen(self) {
            let view = self.monster_view(magr);
            say(events, &Messages::turned_to_stone(&view, self.locale));
        }
        self.monstone(magr, events);
        let dead = self.deadmonster(magr);
        Some(if dead { MAttk::AGR_DIED } else { MAttk::MISS })
    }
}
