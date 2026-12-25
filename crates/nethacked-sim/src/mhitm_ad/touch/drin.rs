//! C uhitm.c `mhitm_ad_drin`: a mind flayer's tentacles; and
//! `m_slips_free`, the hero's grab on a greased garment.

use nethacked_arena::ActorId;
use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId, WornMask};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::{monnam_cap, Sex};
use nethacked_i18n::{Messages, MonGender};
use nethacked_types::{Attack, Buc, DamageType};

use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `mhis(mon)`: `pronoun_gender(mon, PRONOUN_HALLU)`'s "his".
    pub(crate) fn mhis(&mut self, mon: ActorId) -> &'static str {
        self.pronoun_sex(mon).his(self.locale)
    }

    /// C `mhe(mon)`: "he".
    pub(crate) fn mhe(&mut self, mon: ActorId) -> &'static str {
        self.pronoun_sex(mon).he(self.locale)
    }

    pub(crate) fn pronoun_sex(&mut self, mon: ActorId) -> Sex {
        match self.mon_gender(mon) {
            MonGender::Male => Sex::Male,
            MonGender::Female => Sex::Female,
            MonGender::Neuter => Sex::Neuter,
            MonGender::Group => Sex::Group,
        }
    }

    /// Whether `mdef` wears an amulet of life saving.
    fn wears_lifesaver(&self, mdef: ActorId) -> bool {
        let amu = self.which_armor(mdef, WornMask::W_AMUL);
        self.otyp(amu) == Some(K::AMULET_OF_LIFE_SAVING)
    }

    /// C `mhitm_ad_drin(magr, mattk, mdef, mhm)`: a tentacle reaches for
    /// the brain. No head, a greased helmet or a helmet seven times in
    /// eight stops it; else `eat_brains`, and on the hero the loss of
    /// Intelligence, spells and skills.
    // C: uhitm.c mhitm_ad_drin
    pub fn mhitm_ad_drin(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            self.drin_uhitm(mattk, mdef, mhm, events);
        } else if mdef == self.player_id {
            // mhitu
            self.handler_hitmsg(magr, mattk, events);
            let warded = (self.uwep()).is_some_and(|w| self.defends(DamageType::DrainInt, w));
            if warded || !self.youmonst_data().is_some_and(mondata::has_head) {
                say(events, &Messages::touch_fails(None, 2, self.locale));
                // attacker should skip remaining AT_TENT+AD_DRIN attacks
                self.attack.skipdrin = true;
                return; // Not clear what to do for green slimes
            }
            if self.u_slip_free(magr, mattk, events) {
                return;
            }
            if let Some(helm) = self.worn.uarmh.filter(|_| self.rn2(8) != 0) {
                // not body_part(HEAD)
                let name = self.helm_simple_name(helm);
                say(
                    events,
                    &Messages::helmet_blocks(None, None, (name, ""), self.locale),
                );
                return;
            }
            self.drin_mhitu(magr, mdef, mhm, events);
        } else {
            self.drin_mhitm(magr, mdef, mhm, events);
        }
    }

    /// uhitm.c:3183-3216: the hero's tentacles.
    fn drin_uhitm(
        &mut self,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let pd = self.mdat(mdef).cloned();
        if self.attack.notonhead || !pd.as_ref().is_some_and(mondata::has_head) {
            let who = monnam_cap(&self.monster_view(mdef), loc);
            say(events, &Messages::touch_fails(Some(&who), 2, loc));
            // hero should skip remaining AT_TENT+AD_DRIN attacks
            self.attack.skipdrin = true;
            mhm.damage = 0;
            let slime = pd.and_then(|d| d.id) == Some(MonsterSpeciesId::GREEN_SLIME);
            if !self.unchanging() && slime && self.hero.afflictions.sliming.is_none() {
                say(events, Messages::suck_in_slime(loc));
                self.make_slimed(10, None, events);
            }
            return;
        }
        if self.m_slips_free(mdef, mattk, events) {
            return;
        }
        if let Some(helmet) = self.which_armor(mdef, WornMask::W_ARMH) {
            if self.rn2(8) != 0 {
                let whose = s_suffix(&monnam_cap(&self.monster_view(mdef), loc));
                let helm = self.helm_simple_name(helmet);
                let his = self.mhis(mdef);
                say(
                    events,
                    &Messages::helmet_blocks(Some(&whose), None, (helm, his), loc),
                );
                return;
            }
        }
        let lifsav = self.wears_lifesaver(mdef);
        let mut damage = mhm.damage;
        let _ = self.eat_brains(self.player_id, mdef, true, Some(&mut damage), events);
        mhm.damage = damage;
        // skip further AD_DRIN if amulet of life-saving got used up
        if lifsav && self.which_armor(mdef, WornMask::W_AMUL).is_none() {
            self.attack.skipdrin = true;
        }
    }

    /// uhitm.c:3236-3271: the brain of the hero, then her Intelligence,
    /// spells and skills.
    fn drin_mhitu(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        // negative armor class doesn't reduce this damage
        if self.half_physical_damage() {
            mhm.damage = (mhm.damage + 1) / 2;
        }
        self.mdamageu(magr, mhm.damage, events);
        mhm.damage = 0; // don't inflict a second dose below
        let dunce = self.otyp(self.worn.uarmh) == Some(K::DUNCE_CAP);
        if !dunce {
            let oldmort = self.ending.umortality;
            let mhitu = self.eat_brains(magr, mdef, true, None, events);
            // skip further AD_DRIN if hero's number of deaths went up
            if self.ending.umortality > oldmort {
                self.attack.skipdrin = true;
            }
            if mhitu == MAttk::MISS {
                return; // academic: the hero keeps her mind in any shape
            }
        }
        // adjattrib gives dunce cap message when appropriate
        let n = self.rnd(2) as i32;
        self.adjattrib_into(Attr::Int, -n, 0, events);
        if self.rn2(5) == 0 {
            self.losespells(events);
            self.attack.skipdrin = true;
        }
        if self.rn2(5) == 0 {
            let n = self.rnd(2) as i32;
            self.drain_weapon_skill(n, events);
            self.attack.skipdrin = true;
        }
    }

    /// uhitm.c:3272-3301: a tentacle on another monster.
    fn drin_mhitm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let vis = self.attack.vis;
        if self.attack.notonhead || !self.mdat(mdef).is_some_and(mondata::has_head) {
            if vis && self.canspotmon(&self.arena.actors[mdef]) {
                // not modelled: pline_mon's highlight of mdef (M8)
                let who = monnam_cap(&self.monster_view(mdef), loc);
                say(events, &Messages::touch_fails(Some(&who), 2, loc));
            }
            // Not clear what to do for green slimes
            mhm.damage = 0;
            self.attack.skipdrin = true; // affects mattackm()'s attack loop
            return;
        }
        let helmeted = self.arena.actors[mdef].mon.misc_worn_check & WornMask::W_ARMH.bits() != 0;
        if helmeted && self.rn2(8) != 0 {
            let (a, d) = (&self.arena.actors[magr], &self.arena.actors[mdef]);
            if vis && self.canspotmon(a) && self.canseemon(d) {
                let buf = s_suffix(&monnam_cap(&self.monster_view(mdef), loc));
                let whose = s_suffix(&self.mon_nam(&self.arena.actors[magr]));
                let his = self.mhis(mdef);
                say(
                    events,
                    &Messages::helmet_blocks(Some(&buf), Some(&whose), ("", his), loc),
                );
            }
            return;
        }
        let lifsav = self.wears_lifesaver(mdef);
        let mut damage = mhm.damage;
        mhm.hitflags = self.eat_brains(magr, mdef, vis, Some(&mut damage), events);
        mhm.damage = damage;
        // skip further AD_DRIN if amulet of life-saving got used up
        if lifsav && self.which_armor(mdef, WornMask::W_AMUL).is_none() {
            self.attack.skipdrin = true;
        }
    }

    /// C `m_slips_free(mdef, mattk)`: the hero's grab slips off a monster's
    /// greased or oilskin garment (the helmet for a brain drain, else the
    /// cloak, suit or shirt); a cursed one holds a third of the time.
    // C: uhitm.c m_slips_free
    pub(crate) fn m_slips_free(
        &mut self,
        mdef: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let obj = if mattk.ad == DamageType::DrainInt {
            // intelligence drain attacks the head
            self.which_armor(mdef, WornMask::W_ARMH)
        } else {
            // grabbing attacks the body: cloak, suit, shirt
            let slots = [WornMask::W_ARMC, WornMask::W_ARM, WornMask::W_ARMU];
            slots.into_iter().find_map(|w| self.which_armor(mdef, w))
        };
        let Some(obj) = obj else { return false };
        let greased = self.arena.items[obj].obj.greased;
        let otyp = self.otyp(Some(obj));
        if !(greased || otyp == Some(K::OILSKIN_CLOAK)) {
            return false;
        }
        if self.arena.items[obj].buc == Buc::Cursed && self.rn2(3) == 0 {
            return false;
        }
        let loc = self.locale;
        let whose = s_suffix(&self.mon_nam(&self.arena.actors[mdef]));
        // avoid "slippery slippery cloak" for undiscovered oilskin cloak
        let what = match greased || otyp.is_some_and(|o| self.oc_name_known(o)) {
            true => self.xname(obj),
            false => self.cloak_simple_name(Some(obj)).to_string(),
        };
        let wrap = mattk.ad == DamageType::Wrap;
        say(
            events,
            &Messages::you_slip_free(wrap, &whose, greased, &what, loc),
        );
        if greased && self.rn2(2) == 0 {
            say(events, Messages::grease_wears_off(loc));
            self.arena.items[obj].obj.greased = false;
        }
        true
    }
}
