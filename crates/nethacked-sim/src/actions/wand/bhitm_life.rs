//! Whom a zap heals, puts to sleep, turns to flesh or drains (zap.c
//! `bhitm`), and `release_hold`.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{digests, nohands};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, ObjIdx, RoleId};
use nethacked_i18n::monnam::{mon_nam, monnam_cap};
use nethacked_i18n::Messages;

use crate::afflict::{NOTELL, TELL};
use crate::end::more_experienced;
use crate::events::GameEvent;
use crate::mdeath::{sticks, NO_NC_FLAGS};
use crate::peace::alignment_type;
use crate::ray::c_oclass;
use crate::world::{say, SimulationWorld};

use super::bhitm::Zap;
use super::mimics::is_stone_shape;

impl SimulationWorld {
    /// C `mimic_hit_msg(mtmp, otyp)` of a healing: what poses as an object
    /// looks more vivid.
    // C: mon.c mimic_hit_msg
    fn mimic_hit_msg(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let mon = &self.arena.actors[mtmp].mon;
        let idx = u16::try_from(mon.mappearance).ok();
        let idx = idx.and_then(ObjIdx::from_c_otyp);
        if let Some(ap) = idx.filter(|_| mon.m_ap_type == MApType::Object) {
            let what = self.simple_typename(ap);
            let color = u32::from(self.oc_color_at(ap));
            let line = Messages::mimic_more_vivid(&what, color, self.locale);
            say(events, &line);
        }
    }

    /// `bhitm` of healing.
    // C: part of zap.c bhitm
    pub(super) fn bhitm_healing(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let (mtmp, extra) = (z.mtmp, z.otyp == K::SPE_EXTRA_HEALING);
        let healamt = self.d(6, if extra { 8 } else { 4 }) as i32;
        z.reveal_invis = true;
        if self.monsndx(mtmp) == self.species_index(M::PESTILENCE) {
            // Pestilence will always resist; damage is half of (healamt/2)
            self.resist(mtmp, z.oclass, healamt / 2, TELL, events);
            return;
        }
        let m = &self.arena.actors[mtmp];
        let delta = m.max_hp as i32 - m.hp as i32;
        z.wake = false; // wakeup() makes the target angry
        self.healmon(mtmp, healamt, 0);
        let blessed = self.arena.items[z.otmp].buc == nethacked_types::Buc::Blessed;
        if blessed || extra {
            self.mcureblindness(mtmp, events);
        }
        if self.canseemon(&self.arena.actors[mtmp]) {
            let mon = &self.arena.actors[mtmp].mon;
            if !z.disguised {
                let who = monnam_cap(&self.monster_view(mtmp), self.locale);
                say(
                    events,
                    &Messages::mon_looks_better(&who, extra, self.locale),
                );
            } else if mon.m_ap_type == MApType::Object && mon.mappearance == 0 {
                self.set_mimic_sym(mtmp); // it can do better now
            } else {
                self.mimic_hit_msg(mtmp, events);
            }
        }
        let (tame, peaceful) = {
            let m = &self.arena.actors[mtmp];
            (m.is_tame, m.is_peaceful)
        };
        let healer = self.role_is(RoleId::Healer);
        if tame && healer && delta > 0 {
            more_experienced(&mut self.progress, delta.min(healamt) as u64, 0);
            self.newexplevel(events);
        }
        if tame || peaceful {
            let sign = if healer {
                1
            } else {
                i32::from(crate::minion::sgn(
                    alignment_type(self.hero_alignment()) as i8
                ))
            };
            self.adjalign_now(sign);
        }
    }

    /// `bhitm` of a wand of sleep broken beside it.
    // C: part of zap.c bhitm
    pub(super) fn bhitm_sleep(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        z.reveal_invis = true;
        let dice = 1 + i32::from(self.arena.items[z.otmp].enchantment);
        let amt = self.d(dice.max(0) as u32, 12) as i32;
        if self.sleep_monst(
            z.mtmp,
            amt,
            c_oclass(nethacked_data::ItemClass::Wand),
            events,
        ) {
            self.slept_monst(z.mtmp, events);
        }
        z.learn_it |= !self.blind();
    }

    /// `bhitm` of stone to flesh.
    // C: part of zap.c bhitm
    pub(super) fn bhitm_stone_to_flesh(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        use nethacked_i18n::Fleshier;
        let mtmp = z.mtmp;
        let glyph = self.mdat(mtmp).map(|d| d.glyph);
        if glyph == Some('\'') {
            let who = monnam_cap(&self.monster_view(mtmp), self.locale); // before possible polymorph
            let flesh = self.species_index(M::FLESH_GOLEM);
            let is = |w: &Self, m| w.monsndx(mtmp) == w.species_index(m);
            let how = if is(self, M::STONE_GOLEM)
                && self.newcham(mtmp, flesh, NO_NC_FLAGS, false, events)
            {
                Fleshier::Turns
            } else if is(self, M::FLESH_GOLEM) {
                Fleshier::Fleshier
            } else {
                Fleshier::Moment
            };
            if self.canseemon(&self.arena.actors[mtmp]) {
                say(events, &Messages::golem_fleshier(&who, how, self.locale));
            }
        } else if glyph == Some('m') && is_stone_shape(&self.arena.actors[mtmp].mon) {
            if self.cansee(self.arena.actors[mtmp].coord) {
                self.that_is_a_mimic(mtmp, true, true, events);
            }
        } else {
            z.wake = false;
        }
    }

    /// `bhitm` of drain life.
    // not modelled: shieldeff_mon (M8)
    // C: part of zap.c bhitm
    pub(super) fn bhitm_drain_life(&mut self, z: &mut Zap, events: &mut Vec<GameEvent>) {
        let mtmp = z.mtmp;
        self.reveal_mimic(z, events);
        let dmg = self.monhp_per_lvl(mtmp) as i32;
        let dmg = self.zap_damage(z, dmg);
        if self.resists_drli(mtmp)
            || self.resist(mtmp, z.oclass, dmg, NOTELL, events)
            || self.deadmonster(mtmp)
        {
            return;
        }
        let m = &mut self.arena.actors[mtmp];
        m.hp = m.hp.saturating_sub(dmg as u32);
        m.max_hp = m.max_hp.saturating_sub(dmg as u32);
        // die if already level 0, regardless of hit points
        if m.hp == 0 || m.max_hp == 0 || m.level < 1 {
            self.killed(mtmp, events);
            return;
        }
        m.level -= 1;
        if self.canseemon(&self.arena.actors[mtmp]) {
            let who = monnam_cap(&self.monster_view(mtmp), self.locale);
            say(events, &Messages::suddenly_weaker(&who, self.locale));
        }
    }

    /// C `release_hold()`: she is held by a monster, engulfed or holding one,
    /// and zapped opening at it or at herself.
    // C: zap.c release_hold
    pub(crate) fn release_hold(&mut self, events: &mut Vec<GameEvent>) {
        let Some(mtmp) = self.plight.ustuck else {
            return;
        };
        let (view, loc) = (self.monster_view(mtmp), self.locale);
        if self.plight.uswallow {
            // possible for a sticky hero to be swallowed
            if self.mdat(mtmp).is_some_and(digests) {
                let line = Messages::engulfer_opens_mouth(&view, self.blind(), loc);
                say(events, &line);
            }
            // gives "you get regurgitated" or "you get expelled from <mon>"
            self.expels(mtmp, None, true, events);
        } else if self.youmonst_data().is_some_and(sticks) {
            self.set_ustuck(None);
            say(events, &Messages::you_release(&view, loc));
        } else {
            // held but not swallowed
            self.unstuck(mtmp, events);
            let hands = !self.mdat(mtmp).is_some_and(nohands);
            let who = mon_nam(&view, loc);
            let whose = match hands {
                true => nethacked_i18n::grammar::s_suffix(&who),
                false => who,
            };
            say(events, &Messages::you_are_released(&whose, hands, loc));
        }
    }
}
