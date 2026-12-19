//! The handlers of C's `mhitm_ad_*` of card G1 (uhitm.c): a thief's hit, on
//! a monster (C's uhitm), on the hero (mhitu) or monster on monster (mhitm).

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{mondata, Prop};
use nethacked_i18n::monnam::{adjmonnam_cap, monnam_cap, x_monnam, Article};
use nethacked_i18n::Messages;
use nethacked_types::{Attack, Buc, DamageType};

use crate::events::GameEvent;
use crate::invent::INVLET_BASIC;
use crate::makemon::STRAT_WAITFORU;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::monmove::gait::gait;
use crate::monmove::resist::dmgtype;
use crate::mtravel::{RLOC_MSG, RLOC_NOMSG};
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// Where `mattk` sits in the attacker's attacks, C's pointer into
    /// `mattk[]` that `hitmsg` compares: the slot after the last hit's when
    /// it holds this attack, else the first one that does.
    pub(crate) fn mattk_slot(&self, mtmp: ActorId, mattk: &Attack) -> Option<usize> {
        let attacks = &self.mdat(mtmp)?.attacks;
        let m_id = self.arena.actors[mtmp].mon.m_id;
        let prev = self
            .attack
            .hitmsg_prev
            .filter(|_| self.attack.hitmsg_mid == m_id);
        let next = prev
            .map(|(p, _)| p + 1)
            .filter(|n| attacks.get(*n) == Some(mattk));
        next.or_else(|| attacks.iter().position(|a| a == mattk))
    }

    /// C `hitmsg(magr, mattk)` from a handler, with the slot of `mattk`.
    pub(crate) fn handler_hitmsg(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) {
        let slot = self.mattk_slot(magr, mattk);
        self.hitmsg(magr, mattk, slot, events);
    }

    /// C `mhitm_ad_sgld(magr, mattk, mdef, mhm)`: the hero grabs a monster's
    /// gold; a monster steals the hero's (`stealgold`) unless they are of a
    /// kind, or another monster's and teleports.
    // C: uhitm.c mhitm_ad_sgld
    pub fn mhitm_ad_sgld(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            // uhitm
            if let Some(mongold) = self.findgold(mdef) {
                self.arena.set_location(mongold, ItemLocation::Limbo);
                // C merge_choice: the purse is C's `$` stack, which takes any gold
                let room = self.player_gold > 0 || self.merge_choice(mongold).is_some();
                if room || self.inv_cnt(false) < INVLET_BASIC {
                    self.addinv(mongold, events);
                    say(events, Messages::purse_heavier(self.locale));
                } else {
                    let who = self.mon_nam(&self.arena.actors[mdef]);
                    say(events, &Messages::no_room_for_gold(&who, self.locale));
                    self.dropy(mongold, events);
                }
            }
            self.exercise(Attr::Dex, true, events);
            mhm.damage = 0;
        } else if mdef == self.player_id {
            // mhitu
            self.handler_hitmsg(magr, mattk, events);
            let pa = self.mdat(magr).map(|d| d.glyph);
            if self.youmonst_data().map(|d| d.glyph) == pa {
                return;
            }
            if !self.arena.actors[magr].is_cancelled {
                self.stealgold(magr, events);
            }
        } else {
            self.sgld_mhitm(magr, mdef, mhm, events);
        }
    }

    /// uhitm.c:2822-2853: a monster takes another's gold and teleports.
    fn sgld_mhitm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        mhm.damage = 0;
        if self.arena.actors[magr].is_cancelled {
            return;
        }
        // technically incorrect; no check for stealing gold from between mdef's feet
        let Some(gold) = self.findgold(mdef) else {
            return;
        };
        self.arena.set_location(gold, ItemLocation::Limbo);
        self.add_to_minv(magr, gold, events);
        self.arena.actors[mdef].mon.mstrategy &= !STRAT_WAITFORU;
        let buf = monnam_cap(&self.monster_view(magr), self.locale);
        if self.attack.vis && self.canseemon(&self.arena.actors[mdef]) {
            let victim = self.mon_nam(&self.arena.actors[mdef]);
            say(
                events,
                &Messages::steals_some_gold(&buf, &victim, self.locale),
            );
        }
        self.thief_vanishes(magr, &buf, mhm, events);
    }

    /// uhitm.c:2845-2853, 4734-4744: the thief teleports unless the level
    /// forbids it; "<Mon> suddenly disappears!" if the hero loses sight of it.
    fn thief_vanishes(
        &mut self,
        magr: ActorId,
        buf: &str,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.tele_restrict(magr, events) {
            return;
        }
        let couldspot = self.canspotmon(&self.arena.actors[magr]);
        mhm.hitflags = MAttk::AGR_DONE;
        self.rloc(magr, RLOC_NOMSG, events);
        if self.attack.vis && couldspot && !self.canspotmon(&self.arena.actors[magr]) {
            say(events, &Messages::suddenly_disappears(buf, self.locale));
        }
    }

    /// C `mhitm_ad_sedu(magr, mattk, mdef, mhm)` (also `AD_SITM`): a thief
    /// takes an object from the hero (`steal`) or from a monster.
    // C: uhitm.c mhitm_ad_sedu
    pub fn mhitm_ad_sedu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            // uhitm; not modelled: steal_it, the hero's theft (M7)
            mhm.damage = 0;
        } else if mdef == self.player_id {
            self.sedu_mhitu(magr, mattk, mhm, events);
        } else {
            self.sedu_mhitm(magr, mdef, mhm, events);
        }
    }

    /// uhitm.c:4633-4697: an animal hits first; a seducer whom the hero
    /// would seduce brags and teleports; a cancelled one may give up; then
    /// `steal`, after which the thief teleports (an animal runs) and flees.
    fn sedu_mhitu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let animal = self.mdat(magr).is_some_and(mondata::is_animal);
        let mcan = self.arena.actors[magr].is_cancelled;
        let seducer = |d| dmgtype(d, DamageType::Seduce) || dmgtype(d, DamageType::SeduceSex);
        if animal {
            self.handler_hitmsg(magr, mattk, events);
            if mcan {
                return;
            }
        } else if self.youmonst_data().is_some_and(seducer) {
            let who = monnam_cap(&self.monster_view(magr), self.locale);
            let goods = !self.minvent(magr).is_empty();
            let deaf = self.h_or_e(Prop::Deaf);
            say(
                events,
                &Messages::theft_remark(&who, deaf, goods, self.locale),
            );
            return self.seducer_leaves(magr, mhm, events);
        } else if mcan {
            if !self.blind() {
                let plain = adjmonnam_cap(&self.monster_view(magr), "plain", self.locale);
                let line = Messages::plain_seducer(&plain, self.hero_female(), self.locale);
                say(events, &line);
            }
            if self.rn2(3) != 0 {
                self.seducer_leaves(magr, mhm, events);
            }
            return;
        }
        let mut buf = String::new();
        match self.steal(magr, Some(&mut buf), events) {
            -1 => (mhm.hitflags, mhm.done) = (MAttk::AGR_DIED, true),
            0 => {}
            _ => self.thief_flees(magr, animal, &buf, mhm, events),
        }
    }

    /// uhitm.c:4652-4656, 4662-4666: the seducer teleports if it can and is
    /// done (C's "return 3???").
    fn seducer_leaves(&mut self, magr: ActorId, mhm: &mut MhitmData, events: &mut Vec<GameEvent>) {
        if !self.tele_restrict(magr, events) {
            self.rloc(magr, RLOC_MSG, events);
        }
        (mhm.hitflags, mhm.done) = (MAttk::AGR_DONE, true);
    }

    /// uhitm.c:4680-4695: after a theft the thief teleports, or an animal
    /// tries to run away with `buf`; it flees.
    fn thief_flees(
        &mut self,
        magr: ActorId,
        animal: bool,
        buf: &str,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if !animal && !self.tele_restrict(magr, events) {
            self.rloc(magr, RLOC_MSG, events);
        }
        if animal && !buf.is_empty() && self.canseemon(&self.arena.actors[magr]) {
            let who = monnam_cap(&self.monster_view(magr), self.locale);
            let verb = self.mdat(magr).map_or_else(
                || "run".to_string(),
                |d| Messages::locomotion(gait(d), "run", self.locale),
            );
            say(
                events,
                &Messages::runs_away_with(&who, &verb, buf, self.locale),
            );
        }
        self.monflee(magr, 0, false, false, events);
        (mhm.hitflags, mhm.done) = (MAttk::AGR_DONE, true);
    }

    /// uhitm.c:4698-4747: a monster takes the first object of another's pack
    /// (not a cursed one for a pet); a nymph then teleports.
    // not modelled: dismount_steed when a steed's saddle is taken (M7);
    // mselftouch, a cockatrice corpse the victim now wields (M7)
    fn sedu_mhitm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors[magr].is_cancelled {
            return;
        }
        let tame = self.arena.actors[magr].is_tame;
        let mut pack = self.minvent(mdef).into_iter();
        if let Some(obj) = pack.find(|o| !tame || self.arena.items[*o].buc != Buc::Cursed) {
            let loc = self.locale;
            let mdefnambuf = x_monnam(&self.monster_view(mdef), Article::The, None, 0, false, loc);
            self.extract_from_minvent(mdef, obj, true, false, events);
            let vis = self.attack.vis;
            let onambuf = if vis {
                self.doname_observe(obj)
            } else {
                String::new()
            };
            self.add_to_minv(magr, obj, events);
            let buf = monnam_cap(&self.monster_view(magr), loc);
            if vis && self.canseemon(&self.arena.actors[mdef]) {
                say(
                    events,
                    &Messages::steals_from(&buf, &onambuf, &mdefnambuf, loc),
                );
            }
            self.possibly_unwield(mdef, false, events);
            self.arena.actors[mdef].mon.mstrategy &= !STRAT_WAITFORU;
            if self.arena.actors[mdef].hp == 0 {
                let grew = self.grow_up(magr, Some(mdef), events).is_some();
                let agr = if grew { MAttk::MISS } else { MAttk::AGR_DIED };
                (mhm.hitflags, mhm.done) = (MAttk::DEF_DIED | agr, true);
                return;
            }
            if self.mdat(magr).is_some_and(|d| d.glyph == 'n') {
                self.thief_vanishes(magr, &buf, mhm, events); // S_NYMPH
            }
        }
        mhm.damage = 0;
    }

    /// C `mhitm_ad_samu(magr, mattk, mdef, mhm)`: the Wizard or a quest
    /// nemesis hits, and 1 in 20 takes the Amulet or a quest artifact.
    // C: uhitm.c mhitm_ad_samu
    pub fn mhitm_ad_samu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            mhm.damage = 0; // uhitm
        } else if mdef == self.player_id {
            // mhitu
            self.handler_hitmsg(magr, mattk, events);
            if self.rn2(20) == 0 {
                self.stealamulet(magr, events);
            }
        } else {
            mhm.damage = 0; // mhitm
        }
    }

    /// C `mhitm_ad_ssex(magr, mattk, mdef, mhm)`: a foocubus seduces the hero
    /// (`doseduce`, C's `SYSOPT_SEDUCE` being on), else steals as `sedu`.
    // C: uhitm.c mhitm_ad_ssex
    pub fn mhitm_ad_ssex(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if mdef != self.player_id {
            // uhitm, mhitm
            return self.mhitm_ad_sedu(magr, mattk, mdef, mhm, events);
        }
        // mhitu; SYSOPT_SEDUCE: sys.c leaves sysopt.seduce on
        let mcan = self.arena.actors[magr].is_cancelled;
        if self.could_seduce(magr, mdef, Some(mattk)) == 1 && !mcan {
            // C doseduce's result: 0 after its headache or dismay line
            // (mhitu.c:1994-2003); the stub (C2) returns nothing
            let refused = self.arena.actors[magr].mspec_used != 0 || self.unresponsive();
            self.doseduce(magr, events);
            if !refused {
                (mhm.hitflags, mhm.done) = (MAttk::AGR_DONE, true);
            }
        }
    }
}
