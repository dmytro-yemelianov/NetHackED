//! C uhitm.c `mhitm_ad_tlpt`: a quantum mechanic's touch teleports.

use nethacked_arena::ActorId;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::Attack;

use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::mtravel::RLOC_NOMSG;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_tlpt(magr, mattk, mdef, mhm)`: the touch teleports the
    /// defender unless magic negates it; the damage left is never fatal.
    // C: uhitm.c mhitm_ad_tlpt
    pub fn mhitm_ad_tlpt(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            self.tlpt_uhitm(magr, mdef, mhm, events);
        } else if mdef == self.player_id {
            // mhitu
            self.handler_hitmsg(magr, mattk, events);
            if self.mhitm_mgc_atk_negated(magr, mdef, false, events) {
                say(events, &Messages::touch_fails(None, 0, self.locale));
                return;
            }
            // flags.verbose, which is on
            let tc = self.teleport_control();
            let very = !(tc && !self.stunned() && !self.unconscious());
            say(events, &Messages::position_uncertain(very, self.locale));
            self.tele(events);
            self.tlpt_not_fatal(mhm);
        } else {
            self.tlpt_mhitm(magr, mdef, mhm, events);
        }
    }

    /// C `Stunned`.
    pub(crate) fn stunned(&self) -> bool {
        self.hero.afflictions.transient.stunned > 0
    }

    /// uhitm.c:2864-2885: the hero's touch.
    fn tlpt_uhitm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        // uhitm
        if mhm.damage <= 0 {
            mhm.damage = 1;
        }
        let loc = self.locale;
        if self.mhitm_mgc_atk_negated(magr, mdef, true, events) {
            let who = monnam_cap(&self.monster_view(mdef), loc);
            say(events, &Messages::touch_fails(Some(&who), 0, loc));
            return;
        }
        let seen = |w: &Self| w.canseemon(&w.arena.actors[mdef]) || w.engulfing_u(mdef);
        let u_saw_mon = seen(self);
        // record the name before losing sight of monster
        let nambuf = monnam_cap(&self.monster_view(mdef), loc);
        if self.u_teleport_mon(mdef, false, events) && u_saw_mon && !seen(self) {
            say(events, &Messages::suddenly_disappears(&nambuf, loc));
        }
        self.tlpt_spare_monster(mdef, mhm);
    }

    /// uhitm.c:2880-2884 (see hitmu(mhitu.c)): damage that would kill
    /// leaves the monster one hit point.
    fn tlpt_spare_monster(&mut self, mdef: ActorId, mhm: &mut MhitmData) {
        let m = &mut self.arena.actors[mdef];
        if mhm.damage >= m.hp as i32 {
            if m.hp == 1 {
                m.hp += 1;
            }
            mhm.damage = m.hp as i32 - 1;
        }
    }

    /// uhitm.c:2900-2929: the damage after the teleport is never fatal.
    fn tlpt_not_fatal(&mut self, mhm: &mut MhitmData) {
        let half = self.half_physical_damage();
        let dealt = if half {
            (mhm.damage - 1) / 2
        } else {
            mhm.damage
        };
        // Upolyd ? u.mh : u.uhp, the player actor's HP
        let tmphp = self.arena.actors[self.player_id].hp as i32;
        if dealt < tmphp {
            return;
        }
        mhm.damage = tmphp - 1;
        if half {
            mhm.damage *= 2; // doesn't actually increase damage
        }
        if mhm.damage < 1 {
            // implies (tmphp <= 1)
            mhm.damage = 1;
            // ++u.mh or ++u.uhp when 1, reduced at once by the caller
            if tmphp == 1 {
                self.arena.actors[self.player_id].hp += 1;
                if self.hero.upolyd() {
                    self.hero.mh += 1;
                } else {
                    self.hero.base_hp += 1;
                }
            }
        }
    }

    /// uhitm.c:2931-2956: a monster's touch on another.
    fn tlpt_mhitm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        if self.arena.actors[magr].is_cancelled
            || mhm.damage >= self.arena.actors[mdef].hp as i32
            || self.tele_restrict(mdef, events)
        {
            // no negation message
        } else if self.mhitm_mgc_atk_negated(magr, mdef, true, events) {
            if self.attack.vis {
                // not modelled: pline_mon's highlight of mdef (M8)
                let who = monnam_cap(&self.monster_view(mdef), loc);
                say(events, &Messages::touch_fails(Some(&who), 0, loc));
            }
        } else {
            let wasseen = self.canspotmon(&self.arena.actors[mdef]);
            let vis = self.attack.vis;
            // save the name before monster teleports
            let name = (vis && wasseen).then(|| monnam_cap(&self.monster_view(mdef), loc));
            self.stop_waiting(mdef);
            self.rloc(mdef, RLOC_NOMSG, events);
            if let Some(name) = name.filter(|_| !self.canspotmon(&self.arena.actors[mdef])) {
                if !self.is_usteed(mdef) {
                    say(events, &Messages::suddenly_disappears(&name, loc));
                }
            }
            self.tlpt_spare_monster(mdef, mhm);
        }
    }
}
